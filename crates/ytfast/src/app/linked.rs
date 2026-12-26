//! One Radar on the listener's computers, the window's side
//! (`crate::records` reads and writes them): this computer's own record
//! ([`App::own`]) apart from the joined one Radar reads
//! ([`App::listening`], [`ytfast_core::together`]); and Radar's songs saved
//! as a playlist, for the phone.

use std::time::{Duration, Instant};

use ytfast_core::radar::{self, Listening};
use ytfast_core::station::Station;

use super::{App, Dialog, Request};
use crate::records::{Ask, How, Told};

/// Between two looks at the other computers' records.
const EVERY: Duration = Duration::from_secs(600);
/// The songs of Radar's playlist, and its name.
const PLAYLIST_SONGS: usize = 50;
pub const PLAYLIST: &str = "YTFast Radar";

/// What the window setting up the shared Radar holds.
#[derive(Clone, Default)]
pub struct Linking {
    /// Another computer has it already: its code is asked for.
    pub second: bool,
    pub address: String,
    pub token: String,
    pub code: String,
    pub waiting: bool,
    pub problem: Option<String>,
}

/// (The token and the code are secrets.)
impl std::fmt::Debug for Linking {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Linking(hidden)")
    }
}

/// Where the shared Radar stands.
#[derive(Default)]
pub struct Linked {
    /// This computer's own record, while it is linked: what is noted goes
    /// into it and into the joined one.
    pub(super) own: Option<Listening>,
    /// The others', as last read.
    others: Vec<Listening>,
    /// It changed since it was last written there.
    changed: bool,
    asked: Option<Instant>,
    waiting: bool,
    /// When they last were in step, and what went wrong since.
    pub last: Option<Instant>,
    pub problem: Option<String>,
}

impl App {
    /// Notes something in Radar's record: this computer's own, and the
    /// joined one it reads.
    pub(super) fn note<T>(&mut self, note: impl Fn(&mut Listening) -> T) -> T {
        if let Some(own) = &mut self.linked.own {
            note(own);
        }
        self.linked.changed = true;
        self.listening_changed = true;
        note(&mut self.listening)
    }

    /// The record of this computer, to be kept in its file.
    pub(super) fn own_record(&self) -> &Listening {
        self.linked.own.as_ref().unwrap_or(&self.listening)
    }

    /// At the start: the others' records as last read.
    pub(super) fn take_up_linked(&mut self, others: Vec<Listening>) {
        if self.settings.linked {
            // (A file that could not be read must not take the place of the
            // good record there.)
            self.linked.changed = !self.listening.is_empty() || self.listening.forgotten() > 0;
            self.join_records(others);
        }
    }

    fn join_records(&mut self, others: Vec<Listening>) {
        let mut own = self.own_record().clone();
        // Forgotten on another computer since: here too.
        if let Some(at) = others.iter().map(Listening::forgotten).max()
            && at > own.forgotten()
        {
            own.forget_before(at);
            self.linked.changed = true;
        }
        self.listening = own.together(&others);
        self.linked.own = Some(own);
        self.linked.others = others;
        self.listening_changed = true;
        self.show_radar_again();
    }

    fn ask_records(&mut self, ask: Ask) {
        self.linked.waiting = true;
        self.linked.asked = Some(Instant::now());
        let computer = self.settings.computer.clone();
        self.backend.send(Request::Records { computer, ask });
    }

    /// Now and then: this computer's record sent when it changed, and the
    /// others' read.
    pub(super) fn keep_in_step(&mut self) {
        let due = self.linked.asked.is_none_or(|at| at.elapsed() >= EVERY);
        if self.settings.linked && !self.linked.waiting && due {
            self.sync_records();
        }
    }

    pub(super) fn sync_records(&mut self) {
        let changed = std::mem::take(&mut self.linked.changed);
        let record = self.linked.own.clone().filter(|_| changed).map(Box::new);
        self.ask_records(Ask::Sync { record });
    }

    /// As YTFast quits: what was played since goes to the others.
    pub(super) fn last_records(&mut self) {
        if self.settings.linked
            && self.linked.changed
            && let Some(own) = &self.linked.own
        {
            let computer = self.settings.computer.clone();
            self.backend.records_before_closing(computer, own.clone());
        }
    }

    /// The setup window's button.
    pub(super) fn link(&mut self) {
        let Some(Dialog::Linking(form)) = self.dialog.get_mut() else {
            return;
        };
        if form.waiting {
            return;
        }
        form.waiting = true;
        form.problem = None;
        let how = if form.second {
            How::Code(std::mem::take(&mut form.code))
        } else {
            How::Database {
                address: form.address.clone(),
                token: std::mem::take(&mut form.token),
            }
        };
        if self.settings.computer.is_empty() {
            // (Kept with the record too: with another number, this computer
            // would be two there.)
            let new = format!("{:032x}", rand::random::<u128>());
            let files = self.radar_files.as_ref();
            self.settings.computer = files.map_or(new.clone(), |files| files.computer(new));
        }
        let record = Box::new(self.own_record().clone());
        self.linked.changed = false;
        self.ask_records(Ask::Link { how, record });
    }

    pub(super) fn unlink(&mut self) {
        self.ask_records(Ask::Unlink);
    }

    pub(super) fn copy_link_code(&mut self) {
        self.ask_records(Ask::Code);
    }

    pub(super) fn records_told(&mut self, told: Told) {
        self.linked.waiting = false;
        let setting_up = matches!(self.dialog.get_mut(), Some(Dialog::Linking(_)));
        match told {
            Told::Records { others, wrote } => {
                if !self.settings.linked {
                    if !wrote {
                        return;
                    }
                    self.settings.linked = true;
                    // (Forgotten there before this one joined: nothing here
                    // is forgotten for it.)
                    let at = others.iter().map(Listening::forgotten).max();
                    let mut own = self.own_record().clone();
                    own.joins_at(at.unwrap_or(0));
                    self.linked.own = Some(own);
                    self.linked.others.clear();
                    // (Saved at once: a date from before, read at the next
                    // start, would make the others forget.)
                    self.listening_changed = true;
                    self.save_listening(true);
                    if setting_up {
                        *self.dialog.get_mut() = None;
                    }
                    self.notify("Radar is now shared between your computers");
                }
                self.linked.last = Some(Instant::now());
                self.linked.problem = None;
                if others != self.linked.others {
                    self.join_records(others);
                }
            }
            Told::Failed(why) => {
                // (What was not written goes the next time.)
                self.linked.changed = true;
                if let Some(Dialog::Linking(form)) = self.dialog.get_mut() {
                    form.waiting = false;
                    form.problem = Some(why);
                } else if self.settings.linked {
                    self.linked.problem = Some(why);
                } else {
                    self.notify(why);
                }
            }
            Told::NotDone(why) => self.notify(why),
            Told::Unlinked { removed } => {
                self.settings.linked = false;
                let linked = std::mem::take(&mut self.linked);
                if let Some(own) = linked.own {
                    self.listening = own;
                }
                self.listening_changed = true;
                self.show_radar_again();
                self.notify(if removed {
                    "This computer\u{2019}s Radar is its own again"
                } else {
                    "Stopped, but Turso could not be reached: its record is still there"
                });
            }
            Told::Code(code) => {
                self.copy_next = Some(code);
                self.notify("Link code copied. Paste it in YTFast on your other computer.");
            }
        }
    }

    /// The others' records to keep in a file, for the next start.
    pub(super) fn others(&self) -> &[Listening] {
        &self.linked.others
    }

    /// Fifty songs of today's Radar into a private playlist of the
    /// account's, the same one each time.
    pub(super) fn save_radar_playlist(&mut self) {
        let Some(made) = &self.radar else {
            return;
        };
        if self.radar_saving {
            return;
        }
        let now = radar::now();
        let mut station = Station::new(made, &self.listening, &self.liked_music, now, now);
        let songs: Vec<String> = station
            .pick(&self.listening, PLAYLIST_SONGS)
            .into_iter()
            .map(|track| track.video_id)
            .collect();
        if songs.is_empty() {
            self.notify(super::RADAR_NOTHING_NEW);
            return;
        }
        // (Made on another computer, it is found by its name; so the
        // playlists must be there, or a second one would be made.)
        let kept = self.settings.radar_playlist.clone();
        let library = self.pages.get(&super::Route::Library);
        if kept.is_none() && !matches!(library, Some(super::Loadable::Ready(_))) {
            if !matches!(library, Some(super::Loadable::Loading)) {
                self.load(super::Route::Library);
            }
            self.notify("Your playlists are still loading. Try again in a moment.");
            return;
        }
        let named = || {
            let own = self.own_playlists().into_iter();
            own.filter(|(_, title)| title == PLAYLIST)
                .map(|(id, _)| id)
                .next()
        };
        let by_name = kept.is_none();
        let playlist_id = kept.or_else(named);
        self.radar_saving = true;
        self.notify("Saving Radar to your playlist\u{2026}");
        self.send_to_account(Request::RadarPlaylist {
            playlist_id,
            named: by_name,
            songs,
        });
    }

    pub(super) fn radar_playlist_saved(&mut self, result: Result<String, String>) {
        self.radar_saving = false;
        match result {
            Ok(playlist_id) => {
                self.reload_playlist(&playlist_id);
                self.settings.radar_playlist = Some(playlist_id);
                self.refresh_library();
                self.notify(format!(
                    "Saved as \u{201c}{PLAYLIST}\u{201d}, on your phone too"
                ));
            }
            Err(why) => self.notify(why),
        }
    }
}
