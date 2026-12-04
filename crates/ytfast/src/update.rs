//! Updates: YTFast looks at its GitHub releases a minute after it starts
//! and once a day by the calendar (`Schedule`: soon after the computer
//! wakes, when a day has gone by), downloads a newer version in the
//! background (with "Download updates automatically" on), checks it (the
//! release's checksums, signed with the publisher key this build carries,
//! and the program's own `--version`), and installs it when the listener
//! restarts ("Restart to update") or when YTFast quits. The work is
//! fastframe-update's, as in Spotifast: a helper swaps the program while
//! YTFast is closed, starts the new one, and puts the old one back if the
//! new one does not start. Releases are made with `ytfast-release`
//! (docs/releasing.md).
//!
//! A version downloaded and never installed is thrown away: the next run
//! downloads it again. So a listener who never pressed "Restart to update"
//! never got a new version (the owner's copy stayed five versions behind).
//! As YTFast quits, a version that is ready is therefore handed to the
//! helper too ([`Updates::closing`]), which starts the new version with
//! [`STAY_CLOSED`]: that run tells the helper that it works and ends,
//! with no window, as nobody asked for one. And a YTFast that never quits
//! (it runs on without a window until the computer is shut down) gets it
//! while it rests: no window for [`HIDDEN_QUIET`] and nothing sounding
//! ([`Updates::restart_hidden`], asked by `App::update_while_hidden`); it
//! comes back without a window, its queue where it was. One version is
//! tried in these two ways at most [`CLOSING_TRIES`] times in all; after
//! that only "Restart to update" installs it, which says what went wrong.
//!
//! On Windows any copy can update itself. One installed by the installer
//! (`packaging/windows/ytfast.iss`, which puts `ytfast-installer.txt` beside
//! it) runs the next release's installer silently; any other is a portable
//! copy, the program swapped in place (the `ytfast-portable.txt` marker
//! beside it says so, and YTFast writes it there). On a Mac,
//! fastframe-update installs only apps signed by Apple, which YTFast's are
//! not: YTFast takes the same steps itself there (`update_mac`), for a copy
//! in a folder it may write in (Applications).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use fastframe_update::{MacConfig, MacTarget, Prepared, Release, Source, UpdateConfig, Updater};

/// Where the releases are, each looked at every time; the newest version
/// either has wins ([`newest`]). Until 1.18.1 YTFast looked only at
/// `Likheet/YTFast`, which GitHub hides while that account is suspended:
/// copies that old find nothing there, so each must be installed by hand
/// once. Looking at both, the releases can move back to `Likheet` (its
/// appeal answered) or stay, and no copy from 1.18.2 on loses its updates.
/// Every release must be signed with the same key wherever it is.
const REPOSITORIES: [&str; 2] = ["likheetshetty/YTFast", "Likheet/YTFast"];
/// The key every release's `checksums.txt` is signed with (its public half).
const PUBLISHER_KEY: &str = include_str!("../assets/update-public-key.hex");

/// How YTFast's releases on `repository` are found and checked.
const fn config_for(repository: &'static str) -> UpdateConfig {
    UpdateConfig {
        publisher_key: Some(PUBLISHER_KEY),
        macos: MacConfig {
            bundle_ids: &["io.github.likheet.ytfast"],
            executable_names: &[],
            legacy_bundle_names: &[],
        },
        mac_target: MacTarget::Arm64Only,
        ..UpdateConfig::new(repository, "YTFast", "ytfast", env!("CARGO_PKG_VERSION"))
    }
}

/// How YTFast's releases are found and checked, on the first repository
/// (the helpers' launches read it: the same on each).
pub const CONFIG: UpdateConfig = config_for(REPOSITORIES[0]);

/// The newest release among the repositories' answers, with the place of
/// the answer it came from. A repository that cannot be reached (one
/// GitHub hides answers 404) is left out while another answered; only
/// when none did is the look a failure.
fn newest<E>(answers: Vec<Result<Option<Release>, E>>) -> Result<Option<(usize, Release)>, E> {
    let mut best: Option<(usize, Release)> = None;
    let mut failure = None;
    let mut answered = false;
    for (place, answer) in answers.into_iter().enumerate() {
        match answer {
            Ok(release) => {
                answered = true;
                if let Some(release) = release
                    && best.as_ref().is_none_or(|(_, b)| {
                        fastframe_update::is_newer(&release.version, &b.version)
                    })
                {
                    best = Some((place, release));
                }
            }
            Err(e) => {
                failure.get_or_insert(e);
            }
        }
    }
    match failure {
        Some(e) if !answered => Err(e),
        _ => Ok(best),
    }
}

/// Every repository asked ([`newest`]); a repository's failure is written
/// to the log only with `--verbose` while another answered.
fn look(updaters: &[Updater]) -> anyhow::Result<Option<(usize, Release)>> {
    let answers = updaters
        .iter()
        .map(|updater| {
            updater.check().inspect_err(|e| {
                log::info!(
                    "updates: {} did not answer: {e:#}",
                    updater.config().repository
                );
            })
        })
        .collect();
    newest(answers)
}

/// The newest release's page, where a Mac copy gets a new version.
pub const DOWNLOAD_PAGE: &str = "https://github.com/likheetshetty/YTFast/releases/latest";

/// The first look after starting: not while the window opens.
const FIRST_LOOK: Duration = Duration::from_secs(60);

/// The next look after one that failed: an hour, not a day, as a look just
/// after the computer wakes often finds the network not back yet. A failed
/// download still waits a day, so a broken release is not fetched hourly.
const AFTER_FAILURE: Duration = Duration::from_secs(60 * 60);

/// How often the thread reads the clock while it waits for the next look.
/// A wait stops while the computer sleeps (on a Mac at least), so a look
/// due by the calendar is found by reading the clock, at most this long
/// after the computer wakes. Reading it sends nothing.
const GLANCE: Duration = Duration::from_secs(5 * 60);

/// What the helper starts YTFast with after an update put in as YTFast
/// quit: that run tells the helper that the new version works and ends at
/// once, with no window (so does the old version, started again when the
/// new one could not be put in). Never rename it: the version that hands
/// an update over and the version started with this word are two versions.
pub const STAY_CLOSED: &str = "--stay-closed";

/// How often one version is tried by itself: as YTFast quits, or while
/// it runs without a window. A try that fails says nothing to the listener
/// (no window is open), and one made while YTFast runs on would be made
/// again and again, each with its download; so after these only "Restart
/// to update" installs that version, which says what went wrong.
const CLOSING_TRIES: u32 = 3;

/// How long YTFast must have run without a window, nothing sounding,
/// before a version that is ready goes in by itself: whoever closed the
/// window or paused a song a moment ago may be back at once, and for the
/// few seconds it takes YTFast is not there (its icon, the media keys).
const HIDDEN_QUIET: Duration = Duration::from_secs(10 * 60);

/// How long YTFast waits, as it ends, for the helper to say that it
/// watches: the helper is a copy of this program, made and started first
/// (1.3 s when it was rehearsed).
const CLOSING_WAIT: Duration = Duration::from_secs(20);

/// When the next look is due, by the computer's clock rather than by the
/// time YTFast was awake: counted in time awake, a day can take two or
/// three for a laptop asleep every night.
struct Schedule {
    next: SystemTime,
}

impl Schedule {
    fn after(wait: Duration, now: SystemTime) -> Self {
        Self { next: now + wait }
    }

    fn due(&self, now: SystemTime) -> bool {
        now >= self.next
    }

    /// How long to wait before reading the clock again (nothing when the
    /// look is due).
    fn wait(&mut self, now: SystemTime) -> Duration {
        let Ok(left) = self.next.duration_since(now) else {
            return Duration::ZERO;
        };
        // The clock was put back: still at most a day from now.
        if left > fastframe_update::CHECK_INTERVAL {
            self.next = now + fastframe_update::CHECK_INTERVAL;
        }
        left.min(GLANCE)
    }
}

/// What the updater is doing, for Settings and the banner.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Not looked yet.
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A newer version, not downloaded: automatic installs are off, or
    /// this copy cannot install it (`note` says why).
    Available {
        version: String,
        note: Option<String>,
    },
    Downloading {
        version: String,
        /// Bytes so far, and in all (0 while unknown).
        received: u64,
        total: u64,
    },
    /// Downloaded and checked: a restart installs it, and so does quitting
    /// YTFast.
    Ready {
        version: String,
    },
    /// The helper is waiting for YTFast to close.
    Restarting,
    Failed(String),
}

enum Command {
    Check,
    Install,
    /// "Restart to update": the helper starts the new version with these
    /// words (the demo's, in the demo).
    Restart(Vec<String>),
    /// A version put in while YTFast runs without a window: the helper
    /// starts the new version with these words, which keep it so.
    RestartHidden(Vec<String>),
    /// YTFast is quitting: a version that is ready is handed to the
    /// helper, and the sender hears once the helper watches (or nothing
    /// was ready).
    Closing(Sender<()>),
}

/// A new version downloaded and checked, waiting for "Restart to update"
/// or for YTFast to quit: fastframe-update's (Windows), or YTFast's own on
/// a Mac.
enum Pending {
    Library(Prepared),
    Mac(crate::update_mac::Staged),
}

impl Pending {
    fn version(&self) -> String {
        match self {
            Self::Library(ready) => ready.version().to_string(),
            Self::Mac(staged) => staged.version.clone(),
        }
    }
}

/// Where the updater looks and what it keeps: YTFast's releases on GitHub,
/// or, for a rehearsal ([`Updates::rehearsal`]), a feed on this computer.
struct Feed {
    /// One for each repository looked at ([`REPOSITORIES`]).
    configs: Vec<UpdateConfig>,
    source: Source,
    /// The first look after starting.
    first_look: Duration,
    /// The file that counts a version's tries by itself
    /// ([`note_closing_try`]).
    tries: Option<PathBuf>,
}

/// The updater's thread, and what it is doing.
pub struct Updates {
    commands: Sender<Command>,
    state: Arc<Mutex<State>>,
    automatic: Arc<AtomicBool>,
    /// How long YTFast rests without a window before a version that is
    /// ready goes in ([`HIDDEN_QUIET`]; a rehearsal's is seconds).
    quiet: Duration,
}

/// What YTFast is to be once the helper has put a version in.
enum After {
    /// Open, as "Restart to update" wants; started with these words.
    Open(Vec<String>),
    /// Running without a window, as it was; started with these words.
    Hidden(Vec<String>),
    /// Closed, as the listener left it.
    Closed,
}

impl Updates {
    /// Starts looking for updates (`automatic`: downloading them too);
    /// `wake` draws the window again when something changed.
    pub fn start(automatic: bool, wake: impl Fn() + Send + 'static) -> Self {
        mark_portable();
        let feed = Feed {
            configs: REPOSITORIES.map(config_for).to_vec(),
            source: Source::github(),
            first_look: FIRST_LOOK,
            tries: closing_tries_file(false),
        };
        Self::start_with(feed, automatic, HIDDEN_QUIET, wake)
    }

    /// The updater rehearsed without GitHub, in a debug build's demo: with
    /// `YTFAST_UPDATE_REHEARSAL` naming a feed on this computer
    /// (`http://127.0.0.1:<port>`, fastframe-update's local source) and
    /// `YTFAST_UPDATE_REHEARSAL_KEY` the public key its checksums are
    /// signed with, the demo looks there two seconds after it starts,
    /// downloads, checks and installs as YTFast does (without a window, it
    /// rests five seconds before a version goes in, not ten minutes). For
    /// trying the whole path on one computer before a release carries it
    /// (`tools/update/rehearse.ps1`). Never in a release build: these two
    /// words would let anyone who can set them choose what is installed.
    #[cfg(debug_assertions)]
    pub fn rehearsal(wake: impl Fn() + Send + 'static) -> Option<Self> {
        let address = std::env::var("YTFAST_UPDATE_REHEARSAL").ok()?;
        let key = std::env::var("YTFAST_UPDATE_REHEARSAL_KEY").ok()?;
        let source = match Source::local(&address) {
            Ok(source) => source,
            Err(e) => {
                log::warn!("updates: no rehearsal: {e:#}");
                return None;
            }
        };
        log::warn!("updates: a rehearsal, from this computer's own feed");
        let feed = Feed {
            configs: vec![UpdateConfig {
                // Kept for the whole run, as the real key is.
                publisher_key: Some(Box::leak(key.into_boxed_str())),
                ..CONFIG
            }],
            source,
            first_look: Duration::from_secs(2),
            tries: closing_tries_file(true),
        };
        Some(Self::start_with(feed, true, Duration::from_secs(5), wake))
    }

    fn start_with(
        feed: Feed,
        automatic: bool,
        quiet: Duration,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (commands, receiver) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::Idle));
        let automatic = Arc::new(AtomicBool::new(automatic));
        let (shared, auto) = (Arc::clone(&state), Arc::clone(&automatic));
        let started = std::thread::Builder::new()
            .name("ytfast-updates".into())
            .spawn(move || {
                clear_finished_updates();
                if let Some(said) = feed
                    .tries
                    .as_deref()
                    .and_then(|file| closing_tries_at_start(file, CONFIG.current_version))
                {
                    log::warn!("updates: {said}");
                }
                run(&receiver, &shared, &auto, &wake, feed);
            });
        if let Err(e) = started {
            log::warn!("updates: could not start: {e}");
        }
        Self {
            commands,
            state,
            automatic,
            quiet,
        }
    }

    /// An updater that only shows `state`, for the demo's pictures of the
    /// update badge and window (`YTFAST_DEMO_UPDATE`): nothing is looked
    /// for or downloaded.
    pub fn sample(state: State) -> Self {
        let (commands, _) = mpsc::channel();
        Self {
            commands,
            state: Arc::new(Mutex::new(state)),
            automatic: Arc::new(AtomicBool::new(true)),
            quiet: HIDDEN_QUIET,
        }
    }

    pub fn state(&self) -> State {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Looks now (Settings' "Check for updates").
    pub fn check(&self) {
        let _ = self.commands.send(Command::Check);
    }

    /// Downloads the version found, when it was only shown.
    pub fn install(&self) {
        let _ = self.commands.send(Command::Install);
    }

    /// Hands the downloaded version to the helper; the window then closes
    /// (`State::Restarting`), and the new version opens, started with
    /// `words` (the demo's `--demo`: without it the helper would open the
    /// real YTFast in the demo's place).
    pub fn restart(&self, words: Vec<String>) {
        let _ = self.commands.send(Command::Restart(words));
    }

    /// How long YTFast rests without a window before a version that is
    /// ready goes in by itself.
    pub fn quiet(&self) -> Duration {
        self.quiet
    }

    /// YTFast runs without a window and rests: the downloaded version is
    /// handed to the helper, YTFast then ends (`State::Restarting`), and
    /// the new version is started with `words`, which keep it without a
    /// window. Nothing happens once this version was tried
    /// [`CLOSING_TRIES`] times: it stays ready for "Restart to update".
    pub fn restart_hidden(&self, words: Vec<String>) {
        let _ = self.commands.send(Command::RestartHidden(words));
    }

    /// YTFast is quitting: a version downloaded and checked is handed to
    /// the helper, which puts it in once YTFast has ended and leaves YTFast
    /// closed. Returns once the helper watches, or at once when nothing is
    /// ready; the caller then ends YTFast (the helper waits a minute for
    /// that).
    pub fn closing(&self) {
        if !matches!(self.state(), State::Ready { .. }) {
            return;
        }
        let (done, heard) = mpsc::channel();
        if self.commands.send(Command::Closing(done)).is_ok() {
            // An updater's thread that has ended answers at once too: its
            // end lets go of the sender.
            let _ = heard.recv_timeout(CLOSING_WAIT);
        }
    }

    /// An updater that shows `state` and answers as the thread would, for
    /// the tests: the handle gives what it was told, in words ("closing",
    /// "restart --demo", "restart hidden --hidden"), once the updater is
    /// let go of. Told to restart, it says [`State::Restarting`], as the
    /// thread does once the helper watches.
    #[cfg(test)]
    pub fn for_tests(state: State) -> (Self, std::thread::JoinHandle<Vec<String>>) {
        let (commands, receiver) = mpsc::channel();
        let state = Arc::new(Mutex::new(state));
        let shown = Arc::clone(&state);
        let answering = std::thread::spawn(move || {
            let mut told = Vec::new();
            let restarting = || {
                *shown.lock().unwrap_or_else(PoisonError::into_inner) = State::Restarting;
            };
            while let Ok(command) = receiver.recv() {
                match command {
                    Command::Check => told.push("check".to_string()),
                    Command::Install => told.push("install".to_string()),
                    Command::Restart(words) => {
                        told.push(
                            ["restart".to_string()]
                                .into_iter()
                                .chain(words)
                                .collect::<Vec<_>>()
                                .join(" "),
                        );
                        restarting();
                    }
                    Command::RestartHidden(words) => {
                        told.push(
                            ["restart hidden".to_string()]
                                .into_iter()
                                .chain(words)
                                .collect::<Vec<_>>()
                                .join(" "),
                        );
                        restarting();
                    }
                    Command::Closing(done) => {
                        told.push("closing".to_string());
                        let _ = done.send(());
                    }
                }
            }
            told
        });
        let updates = Self {
            commands,
            state,
            automatic: Arc::new(AtomicBool::new(true)),
            quiet: HIDDEN_QUIET,
        };
        (updates, answering)
    }

    pub fn set_automatic(&self, on: bool) {
        self.automatic.store(on, Ordering::Relaxed);
    }
}

fn run(
    commands: &Receiver<Command>,
    state: &Mutex<State>,
    automatic: &AtomicBool,
    wake: &(impl Fn() + Send),
    feed: Feed,
) {
    let set = |next: State| {
        let mut now = state.lock().unwrap_or_else(PoisonError::into_inner);
        if *now != next {
            *now = next;
            wake();
        }
    };
    let agent = format!(
        "YTFast/{} (+https://github.com/likheetshetty/YTFast)",
        env!("CARGO_PKG_VERSION")
    );
    // The Mac's own downloads (`update_mac`).
    let mac_client = reqwest::blocking::Client::builder()
        .user_agent(agent.clone())
        .connect_timeout(Duration::from_secs(20))
        .build()
        .ok();
    let client = reqwest::blocking::Client::builder().user_agent(agent);
    let updaters: Vec<Updater> = match fastframe_update::ReqwestTransport::new(client) {
        Ok(transport) => feed
            .configs
            .into_iter()
            .map(|config| Updater::new(config, transport.clone()).with_source(feed.source.clone()))
            .collect(),
        Err(e) => {
            log::warn!("updates: {e}");
            set(State::Failed(
                "Updates cannot be checked on this computer.".into(),
            ));
            return;
        }
    };
    let mut found: Option<Release> = None;
    // The repository `found` came from, whose updater downloads it.
    let mut chosen = 0;
    let mut prepared: Option<Pending> = None;
    let mut next_look = Schedule::after(feed.first_look, SystemTime::now());
    loop {
        let command = match commands.recv_timeout(next_look.wait(SystemTime::now())) {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) if next_look.due(SystemTime::now()) => None,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match command {
            None | Some(Command::Check) => {
                next_look = Schedule::after(fastframe_update::CHECK_INTERVAL, SystemTime::now());
                // A version waiting for a restart is not looked for again.
                if prepared.is_some() {
                    continue;
                }
                set(State::Checking);
                match look(&updaters) {
                    Ok(None) => set(State::UpToDate),
                    Ok(Some((place, release))) => {
                        log::warn!(
                            "updates: YTFast {} is out, on {}",
                            release.version,
                            REPOSITORIES.get(place).unwrap_or(&"this computer")
                        );
                        let version = release.version.clone();
                        found = Some(release);
                        chosen = place;
                        let updater = &updaters[chosen];
                        match installable(updater) {
                            Err(note) => set(State::Available {
                                version,
                                note: Some(note),
                            }),
                            Ok(()) if !automatic.load(Ordering::Relaxed) => {
                                set(State::Available {
                                    version,
                                    note: None,
                                });
                            }
                            Ok(()) => {
                                prepared =
                                    download(updater, mac_client.as_ref(), found.as_ref(), &set);
                            }
                        }
                    }
                    Err(e) => {
                        log::warn!("updates: could not look: {e:#}");
                        next_look = Schedule::after(AFTER_FAILURE, SystemTime::now());
                        set(State::Failed(
                            "Could not look for a new version. YTFast tries again in an hour."
                                .into(),
                        ));
                    }
                }
            }
            // Download now (also "Retry download"): after looking again
            // when the last look failed.
            Some(Command::Install) => {
                if prepared.is_none() {
                    if found.is_none() {
                        set(State::Checking);
                        if let Some((place, release)) = look(&updaters).ok().flatten() {
                            found = Some(release);
                            chosen = place;
                        }
                    }
                    let updater = &updaters[chosen];
                    match (found.as_ref(), installable(updater)) {
                        (None, _) => set(State::Failed(
                            "Could not look for a new version. Try again later.".into(),
                        )),
                        (Some(release), Err(note)) => set(State::Available {
                            version: release.version.clone(),
                            note: Some(note),
                        }),
                        (Some(_), Ok(())) => {
                            prepared = download(updater, mac_client.as_ref(), found.as_ref(), &set);
                        }
                    }
                }
            }
            Some(Command::Restart(words)) => {
                if let Some(ready) = prepared.take() {
                    match hand_over(&updaters[chosen], ready, After::Open(words)) {
                        Ok(()) => set(State::Restarting),
                        Err(e) => {
                            log::warn!("updates: could not hand over: {e}");
                            set(State::Failed(
                                "The new version could not be installed. Try again later.".into(),
                            ));
                        }
                    }
                }
            }
            // YTFast runs without a window and rests: the version goes in
            // now, and YTFast comes back as it was. Tried too often
            // already, the version stays ready for "Restart to update".
            Some(Command::RestartHidden(words)) => {
                if let Some(ready) = prepared.take() {
                    let version = ready.version();
                    if !may_try_by_itself(feed.tries.as_deref(), &version) {
                        prepared = Some(ready);
                        continue;
                    }
                    match hand_over(&updaters[chosen], ready, After::Hidden(words)) {
                        Ok(()) => {
                            log::warn!(
                                "updates: YTFast {version} goes in while YTFast rests without a window"
                            );
                            set(State::Restarting);
                        }
                        Err(e) => {
                            log::warn!("updates: could not hand over: {e}");
                            set(State::Failed(
                                "The new version could not be installed. Try again later.".into(),
                            ));
                        }
                    }
                }
            }
            Some(Command::Closing(done)) => {
                if let Some(ready) = prepared.take() {
                    install_as_closing(&updaters[chosen], ready, feed.tries.as_deref());
                }
                // YTFast ends now: whoever waits may go on.
                let _ = done.send(());
                break;
            }
        }
    }
}

/// YTFast is quitting with a new version downloaded and checked: the
/// helper is given it, to put it in once YTFast has ended, and YTFast then
/// stays closed ([`STAY_CLOSED`]; a Mac's helper is told not to open it).
/// Nothing is said to the listener, who is closing YTFast: what happens
/// goes to the log, and `tries` counts how often this version was tried
/// ([`note_closing_try`]).
fn install_as_closing(updater: &Updater, ready: Pending, tries: Option<&Path>) {
    let version = ready.version();
    if !may_try_by_itself(tries, &version) {
        return;
    }
    match hand_over(updater, ready, After::Closed) {
        Ok(()) => log::warn!("updates: YTFast {version} goes in now that YTFast quits"),
        Err(e) => log::warn!("updates: YTFast {version} could not be handed over: {e}"),
    }
}

/// Whether `version` may be tried by itself once more (as YTFast quits, or
/// while it runs without a window), noting the try (`tries`:
/// [`note_closing_try`]); the log says so when it may not.
fn may_try_by_itself(tries: Option<&Path>, version: &str) -> bool {
    let may = tries.is_none_or(|file| note_closing_try(file, version));
    if !may {
        log::warn!(
            "updates: YTFast {version} did not go in by itself, {CLOSING_TRIES} times: \
             only Restart to update installs it now"
        );
    }
    may
}

/// Hands a version that is ready to the helper, which puts it in once
/// YTFast has ended and then leaves YTFast as `after` says.
fn hand_over(updater: &Updater, ready: Pending, after: After) -> Result<(), String> {
    match ready {
        Pending::Library(ready) => {
            let words = match after {
                After::Open(words) | After::Hidden(words) => words,
                After::Closed => vec![STAY_CLOSED.to_string()],
            };
            updater.handoff(ready, words).map_err(|e| format!("{e:#}"))
        }
        // A Mac's helper is told how to open the app, not with what.
        Pending::Mac(staged) => {
            let reopen = match after {
                After::Open(_) => crate::update_mac::Reopen::Shown,
                After::Hidden(_) => crate::update_mac::Reopen::Hidden,
                After::Closed => crate::update_mac::Reopen::No,
            };
            crate::update_mac::hand_over(&staged, reopen)
        }
    }
}

/// The file that counts a version's tries by itself (as YTFast quits, or
/// while it runs without a window), in YtFast's cache folder; a rehearsal
/// in the demo keeps one of its own. Its name is from 1.15.1, when a
/// version went in by itself only as YTFast quit.
fn closing_tries_file(demo: bool) -> Option<PathBuf> {
    let name = if demo {
        "demo-update-on-close.txt"
    } else {
        "update-on-close.txt"
    };
    directories::ProjectDirs::from("", "", "YtFast").map(|dirs| dirs.cache_dir().join(name))
}

/// What the file says: the version tried by itself, and how often.
fn closing_tries(file: &Path) -> Option<(String, u32)> {
    let text = std::fs::read_to_string(file).ok()?;
    let (version, count) = text.trim().split_once(' ')?;
    Some((version.to_string(), count.parse().ok()?))
}

/// Notes one more try of `version` by itself, when it may be tried: false
/// once it was tried [`CLOSING_TRIES`] times. Another version starts its
/// own count.
fn note_closing_try(file: &Path, version: &str) -> bool {
    let tried = closing_tries(file)
        .filter(|(noted, _)| noted == version)
        .map_or(0, |(_, count)| count);
    if tried >= CLOSING_TRIES {
        return false;
    }
    if let Err(e) = std::fs::write(file, format!("{version} {}\n", tried + 1)) {
        log::warn!("updates: could not write {}: {e}", file.display());
    }
    true
}

/// As YTFast starts: when the version tried by itself is this one (or an
/// older one), it is in, and the count goes. A newer one did not go in:
/// the words for the log (its helper's own are in its folder beside the
/// program, and go to the log when that folder is removed).
fn closing_tries_at_start(file: &Path, current: &str) -> Option<String> {
    let (version, count) = closing_tries(file)?;
    if fastframe_update::is_newer(&version, current) {
        return Some(format!(
            "YTFast {version} was handed over by itself and is not in \
             ({count} of {CLOSING_TRIES} tries)"
        ));
    }
    let _ = std::fs::remove_file(file);
    None
}

/// As YTFast starts, before its updater does: what an update put in as
/// YTFast last quit has to say, once. Nobody saw it go in, so the listener
/// is told that it did.
pub fn installed_as_closing(demo: bool) -> Option<String> {
    installed_at(&closing_tries_file(demo)?, env!("CARGO_PKG_VERSION"))
}

/// "YTFast was updated to 1.16.0." when the version tried as YTFast quit
/// (`file`) is the one running; the count of tries goes with it.
fn installed_at(file: &Path, current: &str) -> Option<String> {
    let (version, _) = closing_tries(file)?;
    if version != current {
        return None;
    }
    let _ = std::fs::remove_file(file);
    Some(format!("YTFast was updated to {version}."))
}

/// A run the helper started with [`STAY_CLOSED`], after an update put in
/// as YTFast quit: the new version tells the helper that it runs, which
/// keeps it (else the helper puts the old version back); the old version,
/// started again after a failure, has nothing to tell. This run has no log
/// (a YTFast opened meanwhile keeps its own), so its exit code says
/// whether the helper was told.
pub fn confirm_closed(receipt: Option<&fastframe_update::Receipt>) -> i32 {
    match receipt.map(fastframe_update::Receipt::acknowledge) {
        Some(Err(_)) => 1,
        Some(Ok(())) | None => 0,
    }
}

/// Whether this copy can install updates itself; the words for why not.
fn installable(updater: &Updater) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        return crate::update_mac::bundle().map(|_| ()).map_err(|note| {
            log::warn!("updates: this copy cannot install them: {note}");
            note
        });
    }
    updater.installation().map(|_| ()).map_err(|reason| {
        log::warn!("updates: this copy cannot install them: {reason}");
        format!("This copy cannot install it itself: {reason}")
    })
}

/// Downloads and checks `release` (on a Mac, YTFast's own way, with
/// `mac_client`); ready to install, or why not.
fn download(
    updater: &Updater,
    mac_client: Option<&reqwest::blocking::Client>,
    release: Option<&Release>,
    set: &impl Fn(State),
) -> Option<Pending> {
    let release = release?;
    let version = release.version.clone();
    set(State::Downloading {
        version: version.clone(),
        received: 0,
        total: 0,
    });
    let mut last = None;
    let progress = |received: u64, total: u64| {
        let percent = received.saturating_mul(100).checked_div(total).unwrap_or(0);
        // A step of 2% at a time (and the end), not at every chunk.
        if last.is_none_or(|before| percent >= before + 2 || received == total) {
            last = Some(percent);
            set(State::Downloading {
                version: version.clone(),
                received,
                total,
            });
        }
    };
    let done = if cfg!(target_os = "macos") {
        match mac_client {
            Some(client) => crate::update_mac::prepare(
                client,
                updater.config().repository,
                PUBLISHER_KEY,
                &version,
                progress,
            )
            .map(Pending::Mac),
            None => Err("no connection could be made".into()),
        }
    } else {
        updater
            .download(release, progress)
            .map(Pending::Library)
            .map_err(|e| format!("{e:#}"))
    };
    match done {
        Ok(prepared) => {
            log::warn!("updates: YTFast {version} is ready to install");
            set(State::Ready { version });
            Some(prepared)
        }
        Err(e) => {
            log::warn!("updates: the download failed: {e}");
            set(State::Failed(format!(
                "YTFast {version} could not be downloaded. YTFast tries again tomorrow."
            )));
            None
        }
    }
}

/// On Windows, says beside the program that this copy may update itself
/// (fastframe-update's `ytfast-portable.txt`): a copy anywhere but where
/// the installer put it is a portable one. Not for an installed copy
/// (`ytfast-installer.txt` beside it: it updates by the next installer),
/// programs under Program Files or the Store's folder, nor for development
/// builds.
fn mark_portable() {
    if !cfg!(windows) || cfg!(debug_assertions) {
        return;
    }
    let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
    else {
        return;
    };
    let lower = folder.to_string_lossy().to_lowercase();
    if lower.contains("\\program files")
        || lower.contains("\\windowsapps")
        || folder.join("ytfast-installer.txt").exists()
    {
        return;
    }
    let marker = folder.join("ytfast-portable.txt");
    if !marker.exists()
        && let Err(e) = std::fs::write(&marker, "ytfast-portable-v1\n")
    {
        log::warn!("updates: could not write {}: {e}", marker.display());
    }
}

/// How long the helper's last word (`result.txt`) must be on disk before
/// its folder goes: it writes it just before it ends.
const FINISHED_FOR: Duration = Duration::from_secs(10 * 60);

/// How long after it was handed over an update with no last word is given
/// up: its helper waits a minute for YTFast to end and a minute for the new
/// version to start, so one a day old has long ended (the computer was
/// shut down under it, say).
const GIVEN_UP_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// On Windows each update stages in a folder of its own beside the program
/// (fastframe-update's `.ytfast-update-` and 16 hex digits), never used
/// again and never removed: about 45 MB each, the old program among them
/// (the owner's Downloads held 9, 411 MB). As YTFast starts, before it
/// looks for a new version, it lets go of those it no longer needs.
fn clear_finished_updates() {
    if !cfg!(windows) {
        return;
    }
    let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
    else {
        return;
    };
    for name in clear_finished(&folder, SystemTime::now()) {
        log::info!("updates: removed {name}, a finished update's folder");
    }
}

/// Removes the update folders in `folder` that nothing needs any more, and
/// returns their names:
/// - an update that finished, its helper's `result.txt` (written last,
///   "Updated to ..." or why it was undone) at least [`FINISHED_FOR`] old;
/// - a download an earlier run never installed (no `handoff.json`): this
///   run's own come after (it looks a minute after starting), and a new
///   download always gets a new folder;
/// - an update handed over at least [`GIVEN_UP_AFTER`] ago that never
///   finished: its helper has long ended.
///
/// Kept: an update handed over lately and not finished (this very run may
/// be the version it started, before it confirms that it opened: the helper
/// reads the folder until then), one finished just now, and anything else.
///
/// An update that finished without going in says why in the log, as its
/// folder goes: one tried as YTFast quit could tell nobody.
fn clear_finished(folder: &std::path::Path, now: SystemTime) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let staged = name
            .strip_prefix(".ytfast-update-")
            .is_some_and(|id| id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        // A folder itself: never one reached through a link.
        let real_folder = entry
            .file_type()
            .is_ok_and(|kind| kind.is_dir() && !kind.is_symlink());
        if !staged || !real_folder {
            continue;
        }
        let path = entry.path();
        let finished = std::fs::metadata(path.join("result.txt"))
            .and_then(|result| result.modified())
            .is_ok_and(|written| {
                now.duration_since(written)
                    .is_ok_and(|age| age >= FINISHED_FOR)
            });
        let handed_over = path.join("handoff.json");
        let never_handed_over = !handed_over.exists();
        let given_up = std::fs::metadata(&handed_over)
            .and_then(|job| job.modified())
            .is_ok_and(|at| {
                now.duration_since(at)
                    .is_ok_and(|age| age >= GIVEN_UP_AFTER)
            });
        if !(finished || never_handed_over || given_up) {
            continue;
        }
        if finished
            && let Ok(said) = std::fs::read_to_string(path.join("result.txt"))
            && !said.starts_with("Updated to")
        {
            log::warn!("updates: an update did not go in: {}", said.trim());
        }
        match std::fs::remove_dir_all(&path) {
            Ok(()) => removed.push(name),
            Err(e) => log::warn!("updates: could not remove {name}: {e}"),
        }
    }
    removed
}

/// `--update-dry-run`: looks for the newest release as if this were the
/// oldest version, downloads and checks it as an update would (signature,
/// checksum, its `--version`), says what happened, and installs nothing.
/// For checking a release once it is published.
pub fn dry_run() -> i32 {
    let client = reqwest::blocking::Client::builder();
    let updaters: Vec<Updater> = match fastframe_update::ReqwestTransport::new(client) {
        Ok(transport) => REPOSITORIES
            .iter()
            .map(|&repository| {
                let config = UpdateConfig {
                    current_version: "0.0.1",
                    ..config_for(repository)
                };
                Updater::new(config, transport.clone())
            })
            .collect(),
        Err(e) => {
            println!("no client: {e}");
            return 1;
        }
    };
    let (updater, release) = match look(&updaters) {
        Ok(Some((place, release))) => (&updaters[place], release),
        Ok(None) => {
            println!("no release found");
            return 1;
        }
        Err(e) => {
            println!("could not look: {e:#}");
            return 1;
        }
    };
    let repository = updater.config().repository;
    println!(
        "found YTFast {} on {repository} ({})",
        release.version, release.url
    );
    // A Mac: YTFast's own way (`update_mac`), the app put nowhere.
    if cfg!(target_os = "macos") {
        let client = match reqwest::blocking::Client::builder().build() {
            Ok(client) => client,
            Err(e) => {
                println!("no client: {e}");
                return 1;
            }
        };
        return match crate::update_mac::prepare(
            &client,
            repository,
            PUBLISHER_KEY,
            &release.version,
            |_, _| {},
        ) {
            Ok(staged) => {
                println!(
                    "downloaded and checked YTFast {}: signature, checksum, the app's signature and --version all good",
                    staged.version
                );
                crate::update_mac::discard(staged);
                0
            }
            Err(e) => {
                println!("the download failed its checks: {e}");
                1
            }
        };
    }
    if let Err(reason) = updater.installation() {
        println!("this copy cannot install it: {reason}");
        return 1;
    }
    match updater.download(&release, |_, _| {}) {
        Ok(prepared) => {
            println!(
                "downloaded and checked YTFast {}: signature, checksum and --version all good",
                prepared.version()
            );
            prepared.discard();
            0
        }
        Err(e) => {
            println!("the download failed its checks: {e:#}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_download_page_is_the_releases_own() {
        assert_eq!(
            DOWNLOAD_PAGE,
            format!("https://github.com/{}/releases/latest", REPOSITORIES[0])
        );
    }

    fn out(version: &str) -> Result<Option<Release>, &'static str> {
        Ok(Some(Release {
            version: version.into(),
            url: String::new(),
        }))
    }

    #[test]
    fn the_newest_version_wins_wherever_it_is() {
        // Releases moved back to `Likheet` once its appeal was answered.
        let found = newest(vec![out("1.18.2"), out("1.19.0")]).unwrap().unwrap();
        assert_eq!((found.0, found.1.version.as_str()), (1, "1.19.0"));
        // Or kept on `likheetshetty`, `Likheet` left behind.
        let found = newest(vec![out("1.20.0"), out("1.19.0")]).unwrap().unwrap();
        assert_eq!((found.0, found.1.version.as_str()), (0, "1.20.0"));
        // The same version on both: the first repository's.
        let found = newest(vec![out("1.19.0"), out("1.19.0")]).unwrap().unwrap();
        assert_eq!(found.0, 0);
    }

    #[test]
    fn a_hidden_repository_does_not_fail_the_look() {
        // `Likheet` suspended: GitHub answers 404 for it.
        let found = newest(vec![out("1.19.0"), Err("404")]).unwrap().unwrap();
        assert_eq!((found.0, found.1.version.as_str()), (0, "1.19.0"));
        let found = newest(vec![Err("404"), out("1.19.0")]).unwrap().unwrap();
        assert_eq!(found.0, 1);
        // Up to date on one, hidden on the other: up to date.
        assert_eq!(newest(vec![Ok(None), Err("404")]), Ok(None));
        // Only when neither answered is the look a failure.
        assert_eq!(newest(vec![Err("offline"), Err("404")]), Err("offline"));
        assert_eq!(newest::<&str>(vec![Ok(None), Ok(None)]), Ok(None));
    }

    #[test]
    fn both_repositories_are_looked_at_with_one_key() {
        assert_eq!(REPOSITORIES, ["likheetshetty/YTFast", "Likheet/YTFast"]);
        for repository in REPOSITORIES {
            let config = config_for(repository);
            config.validate().unwrap();
            assert_eq!(config.repository, repository);
            assert_eq!(config.publisher_key, CONFIG.publisher_key);
        }
    }

    #[test]
    fn the_update_settings_are_valid() {
        CONFIG.validate().unwrap();
        assert_eq!(CONFIG.current_version, env!("CARGO_PKG_VERSION"));
    }

    const HOUR: Duration = Duration::from_secs(60 * 60);

    #[test]
    fn the_next_look_is_due_a_day_later_by_the_clock() {
        let looked = SystemTime::UNIX_EPOCH + 1000 * 24 * HOUR;
        let mut next = Schedule::after(fastframe_update::CHECK_INTERVAL, looked);
        // Never a wait longer than a glance: the clock is read again soon
        // after a sleep, however long the sleep was.
        assert_eq!(next.wait(looked), GLANCE);
        assert!(!next.due(looked + 23 * HOUR));
        assert_eq!(next.wait(looked + 24 * HOUR - HOUR / 60), HOUR / 60);
        // A day by the clock, with no time awake counted: the computer
        // slept through it.
        assert!(next.due(looked + 24 * HOUR));
        assert_eq!(next.wait(looked + 24 * HOUR), Duration::ZERO);
        assert!(next.due(looked + 72 * HOUR));
        assert_eq!(next.wait(looked + 72 * HOUR), Duration::ZERO);
    }

    #[test]
    fn a_clock_put_back_waits_no_more_than_a_day() {
        let looked = SystemTime::UNIX_EPOCH + 1000 * 24 * HOUR;
        let mut next = Schedule::after(fastframe_update::CHECK_INTERVAL, looked);
        let put_back = looked - 365 * 24 * HOUR;
        assert_eq!(next.wait(put_back), GLANCE);
        assert!(!next.due(put_back + 23 * HOUR));
        assert!(next.due(put_back + 24 * HOUR));
    }

    /// The update folders beside the program that nothing needs go, and
    /// nothing else: in a folder of the test's own.
    #[test]
    fn finished_updates_folders_are_let_go_of() {
        let beside = tempfile::tempdir().unwrap();
        let folder = |id: &str, files: &[&str]| {
            let path = beside.path().join(format!(".ytfast-update-{id}"));
            std::fs::create_dir(&path).unwrap();
            for file in files {
                std::fs::write(path.join(file), b"x").unwrap();
            }
        };
        let done = [
            "handoff.json",
            "helper.exe",
            "helper.log",
            "previous",
            "ready",
            "started",
            "result.txt",
        ];
        // Updated (or undone): the helper has ended.
        folder("33bfc1294b0636a9", &done);
        // Downloaded by an earlier run and never installed.
        folder("0123456789abcdef", &["ytfast.exe"]);
        // Handed over, not finished: this run may be the version it started.
        folder(
            "aa88eedcdb942873",
            &["handoff.json", "helper.exe", "ready", "previous"],
        );
        // Not fastframe-update's, or not a folder.
        folder("not-hex-digits00", &done);
        std::fs::write(beside.path().join(".ytfast-update-778e8edf6746a522"), b"x").unwrap();
        std::fs::create_dir(beside.path().join(".sample-update-0000000000000000")).unwrap();
        std::fs::write(beside.path().join("YTFast.exe"), b"the program").unwrap();
        std::fs::write(beside.path().join("ytfast-portable.txt"), b"x").unwrap();

        // Just finished: the helper may still be ending.
        let now = SystemTime::now();
        let mut removed = clear_finished(beside.path(), now);
        assert_eq!(removed, [".ytfast-update-0123456789abcdef"]);
        // Ten minutes on, the finished one goes too.
        removed = clear_finished(beside.path(), now + FINISHED_FOR);
        assert_eq!(removed, [".ytfast-update-33bfc1294b0636a9"]);
        let mut left: Vec<String> = std::fs::read_dir(beside.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                ".sample-update-0000000000000000",
                ".ytfast-update-778e8edf6746a522",
                ".ytfast-update-aa88eedcdb942873",
                ".ytfast-update-not-hex-digits00",
                "YTFast.exe",
                "ytfast-portable.txt",
            ]
        );
        // A folder that cannot be read lets nothing go.
        assert!(clear_finished(&beside.path().join("missing"), now).is_empty());
        // A day on, the update handed over that never finished is given up:
        // its helper has long ended.
        removed = clear_finished(beside.path(), now + GIVEN_UP_AFTER);
        assert_eq!(removed, [".ytfast-update-aa88eedcdb942873"]);
    }

    /// As YTFast quits, only a version that is ready is handed over: the
    /// updater's thread is told, and YTFast waits for its answer. Nothing
    /// is asked while it looks, downloads or restarts.
    #[test]
    fn quitting_hands_over_only_a_version_that_is_ready() {
        let version = || "9.9.9".to_string();
        for (state, told) in [
            (State::Ready { version: version() }, 1),
            (State::Idle, 0),
            (State::Checking, 0),
            (State::UpToDate, 0),
            (
                State::Available {
                    version: version(),
                    note: None,
                },
                0,
            ),
            (
                State::Downloading {
                    version: version(),
                    received: 1,
                    total: 2,
                },
                0,
            ),
            // "Restart to update" handed it over already.
            (State::Restarting, 0),
            (State::Failed("no".into()), 0),
        ] {
            let (updates, answering) = Updates::for_tests(state.clone());
            let since = std::time::Instant::now();
            updates.closing();
            assert!(since.elapsed() < CLOSING_WAIT / 2, "{state:?}");
            drop(updates);
            let heard = answering.join().unwrap();
            assert_eq!(heard, vec!["closing"; told], "{state:?}");
        }
        // The demo's updater, which only shows a state, has no thread:
        // quitting waits for nobody.
        let since = std::time::Instant::now();
        Updates::sample(State::Ready { version: version() }).closing();
        assert!(since.elapsed() < CLOSING_WAIT / 2);
    }

    /// One version is tried three times as YTFast quits, then no more;
    /// another version starts its own count. The next start lets the count
    /// go when that version is the one running, and says so when it is not.
    #[test]
    fn a_version_is_tried_three_times_as_ytfast_quits() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("update-on-close.txt");
        assert_eq!(closing_tries(&file), None);
        for count in 1..=CLOSING_TRIES {
            assert!(note_closing_try(&file, "1.16.0"));
            assert_eq!(closing_tries(&file), Some(("1.16.0".to_string(), count)));
        }
        assert!(!note_closing_try(&file, "1.16.0"));
        assert_eq!(
            closing_tries(&file),
            Some(("1.16.0".to_string(), CLOSING_TRIES))
        );
        // Started again as the older version: it did not go in, and the
        // count stays.
        let said = closing_tries_at_start(&file, "1.15.1").unwrap();
        assert!(said.contains("1.16.0") && said.contains("3 of 3"), "{said}");
        assert!(!note_closing_try(&file, "1.16.0"));
        // A newer version is tried from one again.
        assert!(note_closing_try(&file, "1.16.1"));
        assert_eq!(closing_tries(&file), Some(("1.16.1".to_string(), 1)));
        // Started as that version: it is in, and the count goes. As a
        // version newer still, too.
        assert_eq!(closing_tries_at_start(&file, "1.16.1"), None);
        assert!(!file.exists());
        assert!(note_closing_try(&file, "1.16.1"));
        assert_eq!(closing_tries_at_start(&file, "1.17.0"), None);
        assert!(!file.exists());
        // A file that says nothing counts as no try.
        std::fs::write(&file, "nonsense").unwrap();
        assert_eq!(closing_tries(&file), None);
        assert_eq!(closing_tries_at_start(&file, "1.16.1"), None);
        assert!(note_closing_try(&file, "1.16.2"));
        assert_eq!(closing_tries(&file), Some(("1.16.2".to_string(), 1)));
    }

    /// The start after an update put in as YTFast quit says so, once; a
    /// start as the old version (it did not go in) says nothing here, and
    /// keeps the count of tries.
    #[test]
    fn the_next_start_says_that_an_update_went_in() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("update-on-close.txt");
        assert_eq!(installed_at(&file, "1.16.0"), None);
        assert!(note_closing_try(&file, "1.16.0"));
        assert_eq!(installed_at(&file, "1.15.1"), None);
        assert_eq!(closing_tries(&file), Some(("1.16.0".to_string(), 1)));
        assert_eq!(
            installed_at(&file, "1.16.0").as_deref(),
            Some("YTFast was updated to 1.16.0.")
        );
        assert!(!file.exists());
        assert_eq!(installed_at(&file, "1.16.0"), None, "said once");
    }

    /// A run the helper started after an update put in as YTFast quit has
    /// something to tell only with a receipt: started again as the old
    /// version, it ends well with none.
    #[test]
    fn a_run_that_stays_closed_ends_well_without_a_receipt() {
        assert_eq!(confirm_closed(None), 0);
    }
}
