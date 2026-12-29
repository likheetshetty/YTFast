//! The app's state, and what every click does. Views (in `views/`) draw
//! from a shared borrow of [`App`] and push [`Action`]s; the actions are
//! applied after drawing, so nothing changes under a view mid-frame.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use fastframe_now_playing as now_playing;
use serde::{Deserialize, Serialize};
use ytfast_core::comeback::{Kind as RadarKind, Likes};
use ytfast_core::library::Privacy;
use ytfast_core::playreport::PlayReport;
use ytfast_core::radar;
use ytfast_core::read::{
    Card, Item, Page, PlayerInfo, Section, SortOrder, Target, Track, TrackKind, VideoPair,
};
use ytfast_core::station::{Reaction, Station};
use ytfast_core::ytdlp::Browser;

use crate::audio_thread::{Audio, Command, Status};
use crate::backend::{Backend, Change, Edit, Event, Request, Route};
use crate::images::Images;
use crate::queue::{Entry, Queue};
use crate::views;

pub mod guide;
mod linked;
mod sharing;
mod tune;

pub use linked::{Linked, Linking, PLAYLIST as RADAR_PLAYLIST};
pub use sharing::{FormTab, ShareAction, Sharing};
pub use tune::{Asked, Clip, Tune};

/// What the app remembers between runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The browser whose YouTube sign-in YtFast uses (its name).
    pub browser: Option<String>,
    /// The listener signed out, and has not signed in since: the next
    /// start waits for them at the sign-in screen, and does not sign in
    /// by itself (`App::sign_in_alone`).
    pub signed_out: bool,
    pub volume: f32,
    pub repeat: Repeat,
    /// When the queue ends, carry on with songs like the last one.
    pub autoplay: bool,
    /// Turn loud songs down, as YouTube Music does.
    pub even_loudness: bool,
    /// The menu on the left is closed to its icons.
    pub mini_guide: bool,
    /// Shuffle is on: every queue plays its songs to come in a random
    /// order, as YouTube Music's shuffle.
    pub shuffle: bool,
    /// The order chosen for each of the Library's tabs: its page ID, and
    /// its sort button's `params` for that order.
    pub library_order: BTreeMap<String, String>,
    /// The look the window wears (Settings, Theme).
    #[serde(serialize_with = "crate::dynamic::save_theme")]
    pub theme: crate::theme::Theme,
    /// The Dynamic Background theme's colours move while a song plays
    /// (off: they stay still).
    pub moving_background: bool,
    /// The Dynamic Background theme is worn. It is saved here, `theme`
    /// saying YouTube Music meanwhile, so that a build without that theme
    /// still reads these settings (it skips what it does not know) instead
    /// of forgetting them all. Set when saved; read by [`Settings::loaded`].
    pub dynamic_background: bool,
    /// A look from Better Lyrics' theme store is worn: its ID there
    /// (`Theme::store_id`). Saved as `dynamic_background` is, `theme`
    /// saying YouTube Music, so a build without these looks still reads
    /// the settings. Set when saved; read by [`Settings::loaded`].
    pub store_look: Option<String>,
    /// Only validated values, never the stylesheet or its path.
    pub imported_style: Option<crate::import_theme::Style>,
    pub use_import: bool,
    pub catalog_style: Option<String>,
    /// Download new versions in the background and install them on a
    /// restart (`update`).
    pub auto_update: bool,
    /// Disliking the song playing moves on to the next, as YouTube Music
    /// does.
    pub skip_disliked: bool,
    /// Closing the window while a song plays asks first
    /// ([`Dialog::ConfirmClose`]). Only with `keep_running` off: on, closing
    /// stops nothing.
    pub confirm_close: bool,
    /// Lyrics show each line in English too, and in Latin letters when
    /// written in another script (the Lyrics tab's Translate).
    pub translate_lyrics: bool,
    /// Closing the window leaves YTFast running, the music playing, its
    /// icon by the clock (`tray`), whose menu quits. Off: closing quits.
    pub keep_running: bool,
    /// YTFast opens when the user signs in to the computer, without its
    /// window (`login`).
    pub open_at_login: bool,
    /// Seconds each song fades into the next (0: none, at most 12). Songs
    /// of one album never fade: they follow on with nothing between, as
    /// every song does without a crossfade.
    pub crossfade: u8,
    /// The equalizer: on or off, and its ten bands.
    pub equalizer: ytfast_core::eq::Equalizer,
    /// The user's Discord profile shows the song playing (`discord`).
    pub discord: bool,
    /// Songs play as songs where YouTube names their music video, and what
    /// has no song stays out of the lists YouTube fills.
    pub songs_first: bool,
    /// Songs put in the queue by hand stay when something else is played,
    /// and play after it, as Spotify's do; off, that asks first
    /// ([`asks_first`]) and replaces them.
    pub keep_queue: bool,
    /// The menus' entries: their order, and those left out (`menus`).
    pub menus: crate::menus::Menus,
    /// Other people's playlists the account joined (their IDs), which Save
    /// to playlist offers beside its own.
    pub joined: Vec<String>,
    /// Radar is shared with the listener's other computers (`app/linked.rs`),
    /// which know this one by `computer`, a number made at random.
    pub linked: bool,
    pub computer: String,
    /// Radar's playlist, for the phone.
    pub radar_playlist: Option<String>,
    /// The lyrics stage's style (`stage_style` until 1.27.0, let go so that
    /// everyone saw the new ones once), and its light round the window.
    pub stage_kind: crate::views::stage::Style,
    pub stage_light: bool,
}

impl Settings {
    /// The settings as read from disk, with the Dynamic Background theme
    /// back in `theme` when it was the one worn. A look no longer offered
    /// (`Theme::OFFERED`) gives way to YouTube Music's.
    pub fn loaded(mut self) -> Self {
        if self.dynamic_background {
            self.theme = crate::theme::Theme::DynamicBackground;
        }
        if let Some(look) = self
            .store_look
            .as_deref()
            .and_then(crate::theme::Theme::from_store_id)
        {
            self.theme = look;
        }
        if let Some(look) = self
            .catalog_style
            .as_deref()
            .and_then(crate::theme::Theme::from_store_id)
        {
            self.theme = look;
            self.catalog_style = None;
        }
        if !crate::theme::Theme::OFFERED.contains(&self.theme) {
            self.theme = crate::theme::Theme::default();
        }
        self
    }

    /// Ready to save: `dynamic_background` and `store_look` say which of
    /// those looks is worn.
    pub(crate) fn for_saving(&mut self) -> &Self {
        self.dynamic_background = self.theme == crate::theme::Theme::DynamicBackground;
        self.store_look = self.theme.store_id().map(str::to_owned);
        self
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            browser: None,
            signed_out: false,
            volume: 0.8,
            repeat: Repeat::Off,
            autoplay: true,
            even_loudness: true,
            mini_guide: false,
            shuffle: false,
            library_order: BTreeMap::new(),
            theme: crate::theme::Theme::default(),
            moving_background: true,
            dynamic_background: false,
            store_look: None,
            imported_style: None,
            use_import: false,
            catalog_style: None,
            auto_update: true,
            skip_disliked: true,
            confirm_close: true,
            translate_lyrics: false,
            keep_running: true,
            open_at_login: false,
            crossfade: 0,
            equalizer: ytfast_core::eq::Equalizer::default(),
            discord: false,
            songs_first: true,
            keep_queue: true,
            menus: crate::menus::Menus::default(),
            joined: Vec::new(),
            linked: false,
            computer: String::new(),
            radar_playlist: None,
            stage_kind: Default::default(),
            stage_light: true,
        }
    }
}

/// The longest crossfade, in seconds.
pub const MOST_CROSSFADE: u8 = 12;

/// What the updater left for this run: what it has to say (why an update
/// was undone, or that one went in as YTFast last quit), and the receipt a
/// freshly installed version gives back once its window is up.
pub struct Startup {
    pub update_error: Option<String>,
    pub receipt: Option<fastframe_update::Receipt>,
}

/// What the sign-in screen goes by, beside the sign-in's own state: the
/// kind of computer, and the browsers found on it whose sign-in can be
/// read there. Made up in the tests and for the demo's pictures of the
/// screen (`YTFAST_DEMO_SIGNIN`), so each kind can be drawn on any computer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    /// Only Firefox's sign-in can be read (Windows: the other browsers
    /// lock theirs). Elsewhere any browser's can.
    pub only_firefox: bool,
    /// The browsers found on the computer, of those that can be read.
    pub found: Vec<Browser>,
    /// A Mac that warns before it gives an app Full Disk Access, and lists
    /// no app that was not added by hand (macOS 27.3 and later).
    pub warns: bool,
}

impl Machine {
    /// This computer.
    pub fn here() -> Self {
        Self {
            only_firefox: cfg!(windows),
            found: Browser::ALL
                .into_iter()
                .filter(|browser| browser.problem_here().is_none() && browser.found_here())
                .collect(),
            warns: cfg!(target_os = "macos")
                && std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
                    .is_ok_and(|about| mac_warns(&about)),
        }
    }

    /// The browsers the sign-in screen offers first: those found, or, with
    /// none found, every one that can be read (Firefox alone where only
    /// Firefox can).
    pub fn offered(&self) -> Vec<Browser> {
        if !self.found.is_empty() {
            self.found.clone()
        } else if self.only_firefox {
            vec![Browser::Firefox]
        } else {
            Browser::ALL.to_vec()
        }
    }
}

/// Whether the macOS that `about` (its SystemVersion.plist) describes is one
/// that [`Machine::warns`].
fn mac_warns(about: &str) -> bool {
    let version = about
        .split_once("<key>ProductVersion</key>")
        .and_then(|(_, after)| after.split_once("<string>"))
        .and_then(|(_, after)| after.split_once("</string>"))
        .map(|(version, _)| version);
    let mut parts = version.unwrap_or_default().split('.').map(str::parse);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), minor) => {
            (major, minor.and_then(Result::ok).unwrap_or(0)) >= (27_u32, 3_u32)
        }
        _ => false,
    }
}

pub enum Auth {
    Choosing {
        browser: Browser,
    },
    Working {
        browser: Browser,
        progress: String,
    },
    SignedIn {
        name: String,
        /// "@handle", and the account's photo's address.
        handle: Option<String>,
        photo: Option<String>,
    },
    Failed {
        browser: Browser,
        message: String,
    },
}

// A page's header is a few hundred bytes, and at most 24 pages are kept:
// boxing it would save nothing worth the indirection.
#[allow(clippy::large_enum_variant)]
pub enum Loadable {
    Loading,
    Ready(Page),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayState {
    Idle,
    /// Finding and downloading the song.
    Preparing,
    Playing,
    /// The queue ran out; waiting for more songs (radio).
    WaitingForMore,
    Failed(String),
    /// The song playing when YTFast was last closed ([`LeftOff`]), kept
    /// at its second (`Playback::start_at`): nothing is asked of YouTube
    /// until Play starts it there.
    LeftOff,
}

/// The queue as YTFast was last closed (the owner's word, 11 October
/// 2026): its songs around the one playing (at most [`LEFT_OFF_BEFORE`]
/// before it and [`LEFT_OFF_AFTER`] after), which of them played, and the
/// second it was at. Saved by eframe beside the settings, under
/// [`LEFT_OFF_KEY`] (not in the demo), and taken up at the first sign-in,
/// paused there ([`PlayState::LeftOff`]).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LeftOff {
    pub tracks: Vec<Track>,
    /// Which of `tracks` played.
    pub current: usize,
    /// Those of `tracks` put in the queue by hand.
    pub lined_up: Vec<usize>,
    /// Where in it, in seconds of the song (a video's moment is saved as
    /// its song's).
    pub at: f64,
    /// What Up next says it plays from, and where more songs come from.
    pub title: Option<String>,
    pub source: Option<String>,
    /// When it was Radar's station: why each of its songs plays, by ID.
    pub radar: Vec<(String, RadarKind, String)>,
}

/// The key the queue is saved under, beside the settings' "ytfast".
const LEFT_OFF_KEY: &str = "ytfast-queue";
/// The most songs kept before the one playing, and after it.
const LEFT_OFF_BEFORE: usize = 20;
const LEFT_OFF_AFTER: usize = 200;

/// The song being prepared or played.
pub struct Playback {
    pub entry: Option<Entry>,
    pub state: PlayState,
    pub format: String,
    pub report: Option<PlayReport>,
    /// What YouTube said about the song, for reporting a repeat.
    pub info: Option<PlayerInfo>,
    /// The video an Up next request was last sent for (asked once).
    pub asked_more_for: Option<String>,
    /// The stretches of the song listened to, from and to (in seconds),
    /// before the last jump; and where the one now playing began. They are
    /// what the listening report says (YouTube's player does the same).
    pub listened: Vec<(f64, f64)>,
    pub listening_from: f64,
    /// The ID being got ready or played: the song's own, or in the video
    /// mode its video's (see [`App::version_of`]); `None` while the video
    /// mode waits to hear whether it has one.
    pub version: Option<String>,
    /// Where it plays from, in seconds: its start, or where the other
    /// version was when the video mode was turned on or off.
    pub start_at: f64,
    /// It starts paused there: the other version of a song that was paused
    /// when the video mode was turned on or off (the owner found the switch
    /// playing it).
    pub start_paused: bool,
    /// The song's length as the player was given it, in seconds.
    pub length: f64,
    /// The next song, ready and given to the player to follow this one
    /// ([`App::ready_ahead`]), until it is heard.
    pub ahead: Option<Ahead>,
    /// How it stops, as Radar notes it ([`App::note_play`]): set just
    /// before (its end, Next pressed); else it was stopped.
    pub ending: radar::Ending,
    /// Why Radar's station plays it, when it does ([`App::play_radar`]).
    pub radar: Option<RadarKind>,
    /// This hearing of it was noted ([`App::note_play`]); and it goes on
    /// from one noted (after a restart, or as its video): the same hearing,
    /// for Radar.
    pub noted: bool,
    pub goes_on: bool,
    /// It is a clip, to tune Radar by ([`Tune`]): no play, for Radar.
    pub clip: bool,
}

/// The song after the one playing, made ready ahead and given to the
/// player to follow it ([`Command::Next`]): nothing between the two, or the
/// one fading into the other. It is taken up once heard
/// ([`App::moved_on`]).
pub struct Ahead {
    pub entry: u64,
    /// The ID it was made ready as (its own: in the video mode songs start
    /// the usual way, each with its picture).
    pub version: String,
    pub ready: crate::backend::Ready,
    /// The crossfade it was given, in seconds.
    pub fade: f64,
}

/// The video mode's picture for the song playing (a queue entry).
pub struct VideoShow {
    pub entry: u64,
    pub state: VideoState,
}

/// Where the video mode's picture is.
pub enum VideoState {
    /// Waiting to hear whether the song has a video (its details).
    Finding,
    /// The video's sound is getting ready; its picture is asked for once
    /// it plays.
    Coming,
    /// The picture is on its way.
    Loading,
    /// Showing: the pictures, and the one last put on screen (its time,
    /// and the texture holding it).
    Playing {
        video: Box<ytfast_core::video::Video>,
        shown: RefCell<Option<(f64, egui::TextureHandle)>>,
    },
    /// The demo's stand-in for a video.
    Demo,
    /// The song has no video: its cover shows.
    Missing,
    Failed(String),
}

/// What happens at the end of a song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    /// The next song; more like it when the queue runs out.
    #[default]
    Off,
    /// The whole queue, again and again.
    All,
    /// This song, again and again.
    One,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            entry: None,
            state: PlayState::Idle,
            format: String::new(),
            report: None,
            info: None,
            asked_more_for: None,
            listened: Vec::new(),
            listening_from: 0.0,
            version: None,
            start_at: 0.0,
            start_paused: false,
            length: 0.0,
            ahead: None,
            ending: radar::Ending::Stopped,
            radar: None,
            noted: false,
            goes_on: false,
            clip: false,
        }
    }
}

/// What to do with a playlist's songs once they arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueMode {
    Play,
    Shuffle,
    Next,
    End,
}

/// A switch on the Settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Autoplay,
    EvenLoudness,
    MovingBackground,
    AutoUpdate,
    SkipDisliked,
    ConfirmClose,
    TranslateLyrics,
    KeepRunning,
    OpenAtLogin,
    Equalizer,
    Discord,
    SongsFirst,
    KeepQueue,
}

/// A small window asking one thing.
#[derive(Clone, Debug)]
pub enum Dialog {
    /// A new playlist's name, description and privacy; `songs` are added
    /// to it when made.
    NewPlaylist {
        name: String,
        description: String,
        privacy: Privacy,
        songs: Vec<String>,
        /// Every song of this album or playlist goes in too.
        source: Option<String>,
        /// It is shared once made: its invite link shows.
        collaborate: bool,
    },
    /// Editing one of the account's own playlists (YouTube Music's Edit
    /// playlist).
    Rename {
        playlist_id: String,
        name: String,
        description: String,
        privacy: Privacy,
        /// Its voting, and its Collaborate tab.
        sharing: Box<Sharing>,
    },
    /// The people who make a playlist together; on the account's own
    /// (`own`), just made, its invite link too.
    People {
        playlist_id: String,
        title: String,
        own: bool,
        sharing: Box<Sharing>,
    },
    /// "Join this playlist?", after a friend's invite link was pasted.
    Join {
        playlist_id: String,
        invite: ytfast_core::invite::InviteToken,
        waiting: bool,
        problem: Option<String>,
    },
    /// "Leave this playlist?"
    Leave {
        playlist_id: String,
        title: String,
    },
    Delete {
        playlist_id: String,
        title: String,
    },
    /// "Save to playlist": the account's playlists, to add songs to one
    /// (and every song of `source`, an album or playlist), or a new
    /// playlist.
    SaveToPlaylist {
        video_ids: Vec<String>,
        source: Option<String>,
    },
    /// A song's credits ("View song credits"): their page, and them once
    /// they arrive.
    Credits {
        page: String,
        credits: Option<Result<ytfast_core::read::Credits, String>>,
    },
    /// An album's or playlist's whole description.
    Description {
        title: String,
        text: String,
    },
    /// The keyboard's shortcuts ("?").
    Shortcuts,
    /// The update window: the new version, its download, and Restart to
    /// update (as Spotifast's).
    Update,
    /// "Do you really want to close? There's a song playing.", with "Do
    /// not ask again" (ticked as it opens).
    ConfirmClose {
        dont_ask: bool,
    },
    /// A Mac's YTFast opened from its disk image offers to move itself to
    /// Applications (`update_mac::move_to_applications`).
    MoveToApplications,
    /// "Replace your queue?": `then` would remove the `lined_up` songs the
    /// user put in the queue by hand ([`asks_first`]).
    ReplaceQueue {
        lined_up: usize,
        then: Box<Action>,
    },
    /// "Tune Radar": a few songs, one at a time ([`App::tune`]).
    Tune,
    /// Sharing Radar between the listener's computers.
    Linking(Box<Linking>),
    /// "Forget what Radar learned?" (Settings).
    ForgetListening,
}

/// The player page's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpTab {
    UpNext,
    Lyrics,
    Related,
}

/// What the account thinks of a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LikeState {
    Liked,
    Disliked,
    Neutral,
}

/// Everything a view can ask for.
#[derive(Clone, Debug)]
pub enum Action {
    Navigate(Route),
    Back,
    Forward,
    Search(String),
    Retry(Route),
    /// Play these songs, from `start`. `source` is the playlist they came
    /// from, for more songs when they run out.
    PlayTracks {
        tracks: Vec<Track>,
        start: usize,
        source: Option<String>,
    },
    /// Play these songs in a random order, from `first` when it is one
    /// of them (a Shuffle button's song, found ahead).
    Shuffle {
        tracks: Vec<Track>,
        source: Option<String>,
        first: Option<String>,
    },
    /// A card or header target: open a page, or play.
    Open(Target, Option<Track>),
    Play(Target, Option<Track>),
    TogglePause,
    Next,
    Previous,
    Seek(f64),
    SetVolume(f32),
    /// Silence, or back to the volume before it.
    ToggleMute,
    /// Seconds each song fades into the next (Settings; 0: none).
    SetCrossfade(u8),
    /// The equalizer's bands, as dragged or chosen from its presets.
    SetEqualizer(ytfast_core::eq::Equalizer),
    /// "Not interested", on the Radar page: never suggested again.
    NotInterested(radar::Unwanted),
    /// Radar's button: its station plays new songs, one after another.
    PlayRadar,
    /// The period "Your stats" shows (its chips).
    StatsPeriod(ytfast_core::stats::Period),
    /// "Tune Radar" opens; what the listener says of the song it shows
    /// (`None`: nothing); and it closes, Radar's station playing next when
    /// wanted.
    OpenTune,
    TuneSay(Option<ytfast_core::tune::Said>),
    CloseTune {
        play: bool,
    },
    /// Radar forgets what it noted (Settings, after asking).
    ForgetListening,
    /// The shared Radar: set up as its window says, ended, its code copied.
    Link,
    Unlink,
    CopyLinkCode,
    /// Today's Radar saved as a playlist.
    SaveRadar,
    JumpTo(u64),
    /// Put a song right after the one playing now.
    PlayNext(Track),
    /// Put a song at the end of the queue.
    AddToQueue(Track),
    /// A short message above the player bar.
    Notify(String),
    /// Tick a song's box on a page, or untick it.
    ToggleSelected(Track),
    /// Untick every song.
    ClearSelected,
    /// The songs ticked, after the current one, in their order.
    PlayNextAll(Vec<Track>),
    /// The songs ticked, at the end of the queue.
    AddToQueueAll(Vec<Track>),
    /// A playlist's songs in another order (its Sort menu); `None` is
    /// its own order, as YouTube keeps it.
    SortPlaylist(Route, Option<PlaylistSort>),
    /// The radio playing tuned by one of its chips over Up next (the
    /// chip's playlist): its songs still to come are replaced.
    TuneRadio(String),
    /// Add songs to one of the account's playlists.
    AddToPlaylist {
        playlist_id: String,
        title: String,
        video_ids: Vec<String>,
        source: Option<String>,
    },
    /// Any other change to the account.
    Edit(Edit),
    /// Pins a song, album, playlist or artist (`key`: its ID) to Listen
    /// again, or unpins it, by its menu's token.
    Pin {
        key: String,
        token: String,
        pin: bool,
    },
    /// Saves a song to the library, or removes it, by its menu's token.
    SaveSong {
        video_id: String,
        token: String,
        save: bool,
    },
    /// Takes a song or card (`key`) off the page showing, by its menu's
    /// token (History's "Remove from history", Home's "Not interested"),
    /// saying `said`.
    Hide {
        key: String,
        token: String,
        said: String,
    },
    /// "View song credits": the credits' page.
    ShowCredits(String),
    /// Up next's "Dismiss queue": the queue emptied, the music stopped.
    DismissQueue,
    /// A playlist card's "Edit playlist": its page opens, and the form with
    /// it once loaded.
    EditPlaylist(String),
    /// Ask for search suggestions (with nothing typed, the past searches).
    Suggest(String),
    /// The end of a search of one kind is in view: its next results.
    MoreResults(Route),
    /// Show a Library tab in another order (one its sort button offers).
    SortLibrary(SortOrder),
    /// Remove a past search from the account's search history: its words,
    /// and the token its suggestion carried.
    ForgetSearch {
        words: String,
        token: String,
    },
    /// A playlist's or album's songs: play, shuffle, or queue them.
    QueuePlaylist(String, QueueMode),
    Toggle(Setting),
    /// A menu's entries put in another order, or left out (Settings).
    ArrangeMenu(crate::menus::Kind, crate::menus::Change),
    /// Wear another look (Settings, Theme).
    SetTheme(crate::theme::Theme),
    ImportStyle(crate::import_theme::Style),
    CatalogStyle(&'static str),
    UseImport(bool),
    /// Look for a new version now (Settings).
    CheckForUpdates,
    /// Download the new version found (when installs are not automatic).
    InstallUpdate,
    /// Install the downloaded version: the window closes and the new
    /// version opens.
    RestartToUpdate,
    /// Open the update window (the top bar's update badge).
    ShowUpdate,
    /// Close the window after all (the close question's Yes); with
    /// `dont_ask`, never ask again (Settings can ask again).
    ConfirmClose {
        dont_ask: bool,
    },
    /// A Mac's YTFast moves itself from its disk image to Applications,
    /// closes, and opens there.
    MoveToApplications,
    OpenDialog(Dialog),
    RenamePlaylist {
        playlist_id: String,
        name: String,
        description: String,
        privacy: Privacy,
        /// Who may vote for its songs, when that changed.
        voting: Option<ytfast_core::library::VotePermission>,
    },
    /// What a playlist made with other people adds.
    Share(ShareAction),
    DeletePlaylist(String),
    /// Take a row out of the playlist shown (by its own row ID).
    /// Take songs out of a playlist: each its song ID and its row's own
    /// (`set_video_id`).
    RemoveFromPlaylist {
        playlist_id: String,
        songs: Vec<(String, String)>,
    },
    /// Save an album or playlist to the library, or take it out.
    ToggleSave {
        playlist_id: String,
        save: bool,
    },
    ToggleSubscribe {
        channel_id: String,
        subscribe: bool,
    },
    OpenLogFolder,
    /// Open System Settings at Full Disk Access (on a Mac).
    OpenFullDiskAccess,
    /// The sign-in card's helps: Firefox's own page (to get it, where only
    /// Firefox can give the sign-in), and music.youtube.com opened in the
    /// browser chosen (to sign in there).
    GetFirefox,
    OpenMusicIn(Browser),
    /// The guide's close button.
    CloseGuide,
    /// Open the newest release's page in the browser, where a Mac copy
    /// gets a new version (it cannot install one itself).
    OpenDownloadPage,
    /// Queue edits, by entry. `MoveInQueue` puts it at a place (a row of
    /// Up next dragged there).
    RemoveFromQueue(u64),
    MoveInQueue(u64, usize),
    MoveNextInQueue(u64),
    /// Open the menu on the left, or close it to its icons.
    ToggleGuide,
    /// Open or close the player page.
    ToggleNowPlaying,
    /// The window to the whole screen with the player page, larger (F),
    /// or back.
    ToggleFullscreen,
    /// The lyrics stage: opened or left, its style, its light.
    ToggleStage,
    StageStyle(crate::views::stage::Style),
    StageLight,
    CloseNowPlaying,
    NowPlayingTab(NpTab),
    /// Like, dislike, or neither.
    Rate(String, LikeState),
    /// Shuffle on or off (a mode): on, the songs after the current one in
    /// a random order; off, back in the queue's own.
    ShuffleQueue,
    /// Repeat off, the queue, this song.
    CycleRepeat,
    /// The player page's Song and Video switch: the video mode on (the
    /// queue's songs play as their music videos) or off.
    VideoMode(bool),
    ChooseBrowser(Browser),
    SignIn,
    SignOut,
    /// An action the user was asked about and said yes to: it replaces
    /// songs they lined up.
    Confirmed(Box<Action>),
}

/// From how many lined-up songs an action that would remove them asks
/// first (the owner's choice: two Play nexts mean a queue being set up).
const ASK_FROM: usize = 2;

/// Whether `action` asks before it runs: it puts a new queue in place of
/// one with `lined_up` songs the user put in by hand, which a stray click
/// would lose.
fn asks_first(action: &Action, lined_up: usize) -> bool {
    lined_up >= ASK_FROM
        && matches!(
            action,
            Action::PlayTracks { .. }
                | Action::Shuffle { .. }
                | Action::Open(Target::Watch { .. }, _)
                | Action::Play(Target::Watch { .. }, _)
                | Action::QueuePlaylist(_, QueueMode::Play | QueueMode::Shuffle)
                | Action::PlayRadar
        )
}

/// Songs Radar's station keeps queued after the one playing (Up next shows
/// them; the next is made ready ahead).
const STATION_AHEAD: usize = 3;
/// Songs played before YTFast asked for genres whose genre is asked for
/// each time Radar is made (a day), the best liked first.
const GENRES_A_DAY: usize = 12;
/// The playing songs' menus kept ([`App::song_menus`]).
const SONG_MENUS: usize = 32;

/// What a card is known by, for its pin and for taking it off a page: the
/// page it opens (an album, a playlist, an artist), else the song it plays.
pub fn card_key(card: &Card) -> Option<String> {
    match (&card.open, &card.play) {
        (Some(Target::Browse { id, .. }), _) => Some(id.clone()),
        (
            Some(Target::Watch {
                video_id: Some(id), ..
            }),
            _,
        )
        | (
            _,
            Some(Target::Watch {
                video_id: Some(id), ..
            }),
        ) => Some(id.clone()),
        _ => None,
    }
}

/// What an item of a page is known by ([`card_key`], a song's ID).
fn item_key(item: &Item) -> Option<String> {
    match item {
        Item::Track(track) => Some(track.video_id.clone()),
        Item::Card(card) => card_key(card),
    }
}
/// Heard this long (in seconds), a song is worth asking its genre for.
const GENRE_AFTER: f64 = 30.0;
/// What Radar says when its station has nothing new left.
const RADAR_NOTHING_NEW: &str =
    "Radar has no more new songs for now. Play more music, and it finds more.";

/// What "Your stats" were counted from: the period, the record's plays
/// (how many, the last one's time), ratings and songs, and the minute.
type StatsKey = (ytfast_core::stats::Period, usize, u64, usize, usize, u64);

/// What it says after two new songs skipped early in a row.
const RADAR_NOT_NOW: &str = "Nothing new for now: a few songs you know";

/// Radar's station while its queue plays ([`App::play_radar`]).
struct StationRun {
    station: Station,
    /// The queue it fills ([`crate::queue::Queue::generation`]): another
    /// queue ends it.
    generation: u64,
    /// Its number, given with its radios' answers.
    number: u64,
}

/// A song's length, in seconds: as its audio says, else as its row did.
fn song_length(ready: &crate::backend::Ready, track: &Track) -> f64 {
    ready
        .length
        .or(track.duration_seconds.map(f64::from))
        .unwrap_or(0.0)
}

/// Two songs of one album: by its page when both name one, else by its
/// name.
fn same_album(a: &Track, b: &Track) -> bool {
    match (&a.album_id, &b.album_id) {
        (Some(one), Some(other)) => one == other,
        _ => a
            .album
            .as_deref()
            .is_some_and(|album| !album.is_empty() && b.album.as_deref() == Some(album)),
    }
}

/// The orders a playlist's Sort menu offers besides its own. (YouTube
/// Music's also offers newest and oldest added first, which YTFast cannot
/// tell.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistSort {
    Title,
    Artist,
    Album,
}

impl PlaylistSort {
    pub const ALL: [Self; 3] = [Self::Title, Self::Artist, Self::Album];

    pub fn words(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Album => "Album",
        }
    }

    /// Puts `page`'s songs in this order (A to Z, as YouTube Music's).
    fn apply(self, page: &mut Page) {
        let key = |item: &Item| match item {
            Item::Track(t) => match self {
                Self::Title => t.title.to_lowercase(),
                Self::Artist => t.artists.to_lowercase(),
                Self::Album => t.album.clone().unwrap_or_default().to_lowercase(),
            },
            Item::Card(_) => String::new(),
        };
        for section in &mut page.sections {
            if section.items.iter().any(|i| matches!(i, Item::Track(_))) {
                section.items.sort_by_cached_key(key);
            }
        }
    }
}

pub struct App {
    pub backend: Backend,
    pub audio: Audio,
    /// The theme egui's own colours were last set for.
    styled: Option<crate::theme::Theme>,
    pub images: RefCell<Images>,
    /// A Better Lyrics look's background, made by the backend and not yet
    /// handed to the window (`better_lyrics::paint` takes it).
    pub store_backdrop: RefCell<Option<(String, crate::theme::Theme, Option<egui::ColorImage>)>>,
    pub scrolling: fastframe_scroll::Scrolling,
    /// A sideways swipe going Back or Forward (`swipe.rs`).
    pub swipe: RefCell<crate::swipe::Swipe>,
    /// The queue saved when YTFast was last closed, until it is taken up
    /// at the first sign-in ([`LeftOff`]).
    pub left_off: Option<LeftOff>,
    pub controls: Option<now_playing::NowPlaying>,
    pub demo: bool,
    /// The demo opened out of the way ([`demo_away`]).
    pub away: bool,
    /// What presses its buttons by name then (`driver.rs`).
    driver: Option<crate::driver::Shared>,
    /// The updater (none in the demo).
    pub updates: Option<crate::update::Updates>,
    /// The newer version known this run (the top bar's update badge shows
    /// while there is one), and what the updater said last.
    pub update_found: Option<String>,
    update_seen: crate::update::State,
    /// "Check for updates" was pressed: its answer is said, even "up to
    /// date".
    update_manual: bool,
    /// A freshly installed version's receipt, given back after the first
    /// frame (else the helper puts the old version back).
    receipt: Option<fastframe_update::Receipt>,
    /// What the updater has to say as YTFast starts ([`Startup`]), until
    /// it can be read ([`App::say_at_start`]).
    start_notice: Option<String>,
    /// The window was asked to close for an update.
    restarting: bool,
    /// The close question was answered Yes: the window closes (once
    /// `close_now` has asked it to), without asking again.
    closing: bool,
    close_now: bool,
    /// Draws whichever window is open again, or wakes YTFast running
    /// without one (fastframe-shell): what the threads and the icon hold.
    pub waker: fastframe_shell::Waker,
    /// The icon by the clock (`tray`); none in the tests, or where it
    /// cannot be made.
    tray: Option<fastframe_tray::Tray>,
    /// What the icon's menu and tooltip say now.
    tray_shown: crate::tray::Shown,
    /// The Discord status, once it was wanted ([`App::show_on_discord`]).
    discord: Option<crate::discord::Discord>,
    /// What the listener did, for Radar: noted on the computer only.
    pub listening: radar::Listening,
    /// The last Radar made, shown until the next (made each day).
    pub radar: Option<radar::Radar>,
    /// Numbers Radar's makings: an answer for an older one is dropped.
    radar_build: u64,
    /// A making under way.
    radar_making: bool,
    /// Where Radar's files are kept (none in the demo and the tests), and
    /// whether `listening` changed since they were written, and when.
    radar_files: Option<crate::radar_files::RadarFiles>,
    /// Liked Music as its page last loaded, for Radar's old songs; what of
    /// it the loading under way brought so far; and whether it changed
    /// since it was written.
    liked_music: Likes,
    liked_reading: Option<Vec<Track>>,
    liked_changed: bool,
    listening_changed: bool,
    pub linked: Linked,
    /// Words to put on the clipboard with the next frame.
    copy_next: Option<String>,
    radar_saving: bool,
    listening_written: Option<Instant>,
    /// What Radar's page says of the listener's genres ("This week you
    /// played mostly ..."), once enough is known.
    pub radar_line: Option<String>,
    /// The period "Your stats" shows, and its numbers as last counted
    /// (counted again when the record or the minute changes).
    pub stats_period: ytfast_core::stats::Period,
    stats_counted: RefCell<Option<(StatsKey, std::rc::Rc<ytfast_core::stats::Stats>)>>,
    /// "Tune Radar", while its window is open; and the answers for the
    /// queue its clips stand in for, taken in once that is back.
    pub tune: Option<Tune>,
    for_later: Vec<Event>,
    /// Radar's station, while its queue plays, and how many there were.
    station: Option<StationRun>,
    stations: u64,
    /// Radar's button was pressed before a Radar was made: the station
    /// plays once one is, unless the listener started or lined up
    /// something else meanwhile. Kept: the queue's generation at the
    /// press, and how many songs were lined up by hand then.
    station_wanted: Option<(u64, usize)>,
    /// Songs whose genre was asked for in this run (each once), and
    /// genres that came for songs not yet noted (the song playing).
    genres_asked: HashSet<String>,
    genres_waiting: HashMap<String, Option<String>>,
    /// The icon is shown, so a window closed can leave YTFast running.
    pub has_tray: bool,
    /// The kind of computer and its browsers, for the sign-in screen.
    pub machine: Machine,
    /// Whether YTFast has a Mac's Full Disk Access
    /// ([`ytfast_core::cookies::full_disk_access`]; the demo and the tests
    /// answer for themselves).
    pub full_disk: fn() -> Option<bool>,
    /// What shows how to allow what signing in needs, in a small window.
    pub guide: Option<guide::Guide>,
    /// A window is open; none while YTFast runs on, closed (or started
    /// with the computer).
    pub window_open: bool,
    /// The window is closing and YTFast runs on without it.
    hide_intent: bool,
    /// A window is wanted (the icon, the Dock, another launch).
    wants_show: bool,
    /// Since when YTFast has rested without a window (no song sounding):
    /// a version that is ready goes in once that has lasted
    /// ([`App::update_while_hidden`]).
    rests_since: Option<Instant>,
    /// A version was handed over while YTFast ran without a window: asked
    /// once in a run (one tried too often stays ready, and is not asked
    /// for again).
    hidden_update_asked: bool,
    /// YTFast is quitting: the icon's Quit, the close question's Yes, an
    /// update, or with "Keep playing when closed" off, the window's close.
    quit_requested: bool,
    /// What other launches asked for (`instance`).
    asked: std::sync::Arc<crate::instance::Asked>,
    /// Where the settings and the queue are saved while no window is open
    /// (eframe saves them while one is); none in the tests.
    store: Option<crate::store::Store>,
    /// The window's place and size as eframe last saved them while it was
    /// not minimised (the text under `store::WINDOW_KEY`): kept in the
    /// place of a minimised window's (`App::keep_window`).
    window_kept: Option<String>,
    /// What was saved while no window was open, last, and when.
    saved_headless: Option<(Instant, Vec<(&'static str, String)>)>,
    pub settings: Settings,
    pub auth: Auth,
    pub route: Route,
    back: Vec<Route>,
    forward: Vec<Route>,
    pub pages: HashMap<Route, Loadable>,
    /// Pages in the order they were shown, the latest last.
    visited: Vec<Route>,
    pub queue: Queue,
    pub playback: Playback,
    /// Songs skipped in a row because they could not play (see
    /// [`App::song_failed`]).
    skipped_in_a_row: usize,
    /// The last playlist asked for to play: its songs play when they
    /// arrive, unless something else was chosen since.
    wanted_playlist: Option<u64>,
    /// Numbers the playlists asked for.
    tickets: u64,
    /// The audio thread's latest status, read once per frame.
    pub audio_status: Status,
    /// A short message shown above the player bar.
    pub notice: Option<(String, Instant)>,
    pub actions: RefCell<Vec<Action>>,
    /// Songs already asked for ahead of time.
    warmed: RefCell<HashSet<String>>,
    /// The song row under the pointer (see [`App::resting_on`]).
    pointed: RefCell<Option<Pointed>>,
    /// The player page is open, and on which tab.
    pub now_playing: bool,
    pub np_tab: NpTab,
    /// The video mode: the queue's songs play as their music videos, shown
    /// on the player page. A song started anywhere but the queue turns it
    /// off (see [`App::play_tracks`]).
    pub video_mode: bool,
    /// The picture for the song playing, in the video mode.
    pub video: Option<VideoShow>,
    /// Songs' videos as their details said ([`Event::SongVideo`]).
    song_videos: HashMap<String, Option<VideoPair>>,
    /// The songs of music videos, by the video's ID, as Up next, an album's
    /// playlist or the video's details said ([`Event::SongOf`]); `None` for
    /// one that has none. With songs first on, the song takes the video's
    /// place in the queue ([`App::song_for`]).
    songs_of: HashMap<String, Option<Track>>,
    /// Videos whose song is being asked for.
    songs_asked: HashSet<String>,
    /// Videos that play as themselves the next time they play: their song
    /// could not be asked for, or its place for a moment left off in the
    /// video is not known.
    play_as_video: HashSet<String>,
    /// The song started by its ID alone (an artist's Mix, a top result's
    /// button), of which nothing says whether it is a music video: it is
    /// asked for its song before it plays, as one is.
    started_by_id: Option<String>,
    /// A radio waits to hear the song of the video it is to be asked from.
    radio_waits: Option<RadioWait>,
    /// Songs known to be explicit, from every answer so far, for the rows
    /// that do not say (a music video's, your stats'); see
    /// [`App::explicit`].
    explicit: HashSet<String>,
    /// The player page drew the video this frame; otherwise its decoding
    /// rests.
    pub video_drawn: std::cell::Cell<bool>,
    /// The window fills the screen with the player page (F): no top bar or
    /// menu, the cover or video larger. Leaving the player page leaves it.
    pub fullscreen: bool,
    /// The lyrics stage shows ([`crate::views::stage`]), in full screen;
    /// and the player page was in full screen before it.
    pub stage: bool,
    fullscreen_before_stage: bool,
    /// Full screen to ask the window for, and when it last was (egui's
    /// clock): the window's own word on it is believed only a while after.
    fullscreen_wanted: Option<bool>,
    fullscreen_asked: f64,
    /// The window was maximized when full screen began, and is maximized
    /// again when it ends (Windows).
    maximized_before_fullscreen: bool,
    /// Lyrics and related pages, by song.
    pub lyrics: HashMap<String, crate::lyrics::State>,
    /// Lyrics translated, by song.
    pub translations: HashMap<String, crate::lyrics::Translation>,
    pub related: HashMap<String, Loadable>,
    /// What the account thinks of songs, as known.
    pub likes: HashMap<String, LikeState>,
    /// Library saves and subscriptions changed in this run.
    pub saved: HashMap<String, bool>,
    pub subscribed: HashMap<String, bool>,
    /// Pins to Listen again (by song or list) and songs saved to the
    /// library, changed in this run: over what their menus said.
    pub pinned: HashMap<String, bool>,
    pub songs_saved: HashMap<String, bool>,
    /// The playing songs' menus, from their details, for the player's menu
    /// when the song came without one (at most [`SONG_MENUS`]).
    pub song_menus: HashMap<String, Box<ytfast_core::read::Menu>>,
    /// The playlist whose "Edit playlist" was chosen on its card: its form
    /// opens once its page has loaded, on this tab.
    edit_on_open: Option<(String, FormTab)>,
    /// Playlists made with other people, as this run knows them.
    together: sharing::Together,
    pub dialog: RefCell<Option<Dialog>>,
    /// Search suggestions, for the text they were asked for.
    pub suggestions: (String, ytfast_core::read::Suggestions),
    /// The songs ticked on the page shown, in the order they were ticked.
    pub selected: Vec<Track>,
    /// The order chosen for playlists in this run (their Sort menu).
    pub playlist_sort: HashMap<Route, PlaylistSort>,
    /// The radio's chips over Up next ("All", "Popular", "Deep cuts"...),
    /// for the queue they came with ([`crate::queue::Queue::generation`]).
    pub radio_chips: Option<(u64, Vec<ytfast_core::read::QueueChip>)>,
    /// Counts the chips chosen: only the answer for the last one is
    /// taken.
    tuning: u64,
    /// Past searches removed in this run (lowercase), kept out of answers
    /// asked for before the removal reached YouTube. One per click on a
    /// suggestion's bin, so it stays small.
    forgotten_searches: HashSet<String>,
    /// The fonts for other scripts, added once some words need them.
    script_fonts: crate::theme::ScriptFonts,
    /// The volume before muting, which unmuting goes back to.
    loud_volume: f32,
    /// Changes to the account on their way to YouTube, by what they change
    /// (see [`App::edit_answered`]).
    edits_in_flight: HashMap<String, usize>,
    /// What a song's like was before the changes on their way, to go back
    /// to if YouTube refuses them.
    like_before: HashMap<String, Option<LikeState>>,
    /// The window's size has been looked at (see
    /// [`App::mend_window_size`]).
    window_checked: bool,
    /// The latest loading of each page: its answers carry that number
    /// ([`Request::Page`]), and an older loading's are dropped.
    page_loads: HashMap<Route, u64>,
    /// Until when Home is new ([`HOME_FRESH`] after it arrived, or was
    /// asked for again): opened anew after that, it is loaded again
    /// ([`App::renew_home`]).
    home_new_until: Option<Instant>,
    /// Pages whose next part (a search of one kind's results, Home's
    /// shelves) is on its way (true) or has all arrived (false); one entry
    /// per such page shown.
    pub more_results: HashMap<Route, bool>,
    /// Pages asked for and not answered yet: what a page shows meanwhile is
    /// an older loading's, and its next part is not to be asked for.
    pages_asked: HashSet<Route>,
    /// Home as YouTube has it now, while the one before it is in use
    /// ([`App::show_new_home`]).
    new_home: Option<NewHome>,
    /// The listener is busy on Home, as of the last frame drawn.
    home_in_use: bool,
    /// The window shows what the last run saw ([`crate::opening`]) while
    /// this browser's sign-in is read. `auth` is the last run's account
    /// then.
    returning: Option<Browser>,
    /// Since when, to say so when it takes long ([`App::say_still_signing_in`]).
    returning_since: Instant,
    /// Pages that are still the last run's.
    last_runs: HashSet<Route>,
    /// Whose pages these are.
    account: Option<crate::opening::Account>,
    /// Changes to the account made while `returning`: they go once YouTube
    /// has said that it is the same account ([`App::send_to_account`]).
    held: Vec<Request>,
    /// Home as this run first got it, for the next start.
    home_to_keep: Option<Page>,
    /// Numbers the page loadings.
    loads: u64,
    /// The text search suggestions were last asked for.
    suggesting: String,
    /// A jump asked for in the song playing (its entry, the second): the
    /// seek line shows it until the player gets there.
    pub seeking: Option<(u64, f64, Instant)>,
    /// The page shown was opened anew (not by Back or Forward): it starts
    /// at its top.
    pub fresh_page: std::cell::Cell<bool>,
    /// Another Home took the place of the one showing: it fades in, where
    /// the look moves.
    pub home_changed: std::cell::Cell<bool>,
    /// The page is scrolled down from its top (as the page saw it last
    /// frame): the top bar then turns solid, as YouTube Music's does.
    pub page_scrolled: std::cell::Cell<bool>,
    /// How far the page is scrolled (as the page saw it last frame): an
    /// album's background moves up with its songs.
    pub page_offset: std::cell::Cell<f32>,
    /// A dialog just opened: its first field takes the keyboard.
    pub dialog_fresh: std::cell::Cell<bool>,
    /// Where this frame's album background goes: kept under the bars and
    /// the menu (`backdrop::paint`).
    pub backdrop_slot: std::cell::Cell<Option<egui::layers::ShapeIdx>>,
    /// The page drawn this frame has a background of its own (an album's
    /// cover, an artist's picture), so Premium's ambient colours stay off.
    pub page_backdrop: std::cell::Cell<bool>,
    /// How much of the page's own background lies under the page's top
    /// edge this frame, 0 to 1 (an artist's picture, until it has scrolled
    /// away): Apple Music Refine dissolves the page into the song's
    /// background there only as far as that is what lies behind.
    pub backdrop_at_top: std::cell::Cell<f32>,
    /// The page drawn is the one just left, standing in while the page
    /// wanted loads (`page::stand_in`): its mood buttons light the one
    /// wanted, not their own.
    pub standing_in: std::cell::Cell<bool>,
    /// How far below its place the player page is drawn this frame, as it
    /// slides up or down.
    pub page_slide: std::cell::Cell<f32>,
    /// The cover behind an album's or playlist's page: its address, its
    /// middle band shrunk to a few pixels (drawn stretched, a blur), and
    /// when it was made (it fades in).
    pub page_cover: RefCell<Option<(String, egui::TextureHandle, f64)>>,
    /// Premium's wash of the playing song's cover (`listening_wash`).
    listening_wash: RefCell<Option<(String, egui::TextureHandle)>>,
    /// "/" just opened the search box: its character, arriving in the next
    /// frame, is not typed there.
    drop_slash: bool,
    /// What the lyrics stage's letters are for now: its style and the song
    /// (`None` off the stage), and how much narrower their picture is.
    letters_for: Option<(crate::views::stage::Style, Option<u64>)>,
    letters_side: usize,
    /// The widest picture there may be, said once, as the window opens
    /// (`None` until then, and with no window).
    widest: Option<usize>,
    /// When "g" was pressed (egui's clock): the next key goes to a page
    /// (h Home, e Explore, l Library, "," Settings), as YouTube Music's.
    go_to: Option<f64>,
}

/// See [`App::new_home`].
struct NewHome {
    page: Page,
    /// Its shelves stand after those of the Home in use.
    joined: bool,
}

/// How long the sign-in of a start may take before it is said.
const SIGN_IN_SLOW: Duration = Duration::from_secs(8);

/// How long the pointer rests before the page under it may change.
const POINTER_RESTS: f32 = 1.5;

/// A radio not asked for yet, because the song of the video it is asked
/// from is not known ([`App::ask_for_radio`]).
struct RadioWait {
    /// The queue it is for, and the video.
    queue: u64,
    video_id: String,
    /// The queue's own playlist has played to its end, and the radio
    /// follows it.
    after_list: bool,
}

/// What a radio is asked from ([`App::radio_seed`]).
enum Seed {
    /// The song with this ID.
    From(String),
    /// The song of this music video, once it is known.
    Asking(String),
}

/// The songs of a list YouTube filled (a radio), without its videos: fans'
/// uploads, videos that have no song, podcasts' episodes. A list with fewer
/// than [`ENOUGH_SONGS`] keeps the artists' own videos too, which may each
/// turn out to have a song. A row whose kind is not known stays.
fn youtube_picks(mut tracks: Vec<Track>) -> Vec<Track> {
    let songs = tracks.iter().filter(|t| !t.is_video()).count();
    let few = songs < ENOUGH_SONGS;
    tracks.retain(|t| !t.is_video() || (few && t.may_have_song()));
    tracks
}

/// See [`youtube_picks`].
const ENOUGH_SONGS: usize = 10;

/// The most songs kept as known to be explicit ([`App::explicit`]): more
/// than a long list has, in well under a megabyte or two.
const MAX_EXPLICIT: usize = 20_000;

/// Whether YouTube fills the list `playlist_id` by itself (a song's radio,
/// a mix, an artist's Shuffle): not a playlist somebody made, YouTube's
/// own (`RDCLAK...`) among them.
fn filled_by_youtube(playlist_id: Option<&str>) -> bool {
    playlist_id.is_none_or(|id| id.starts_with("RD") && !id.starts_with("RDCLAK"))
}

/// The song row under the pointer, and since when.
struct Pointed {
    video_id: String,
    /// When it came under the pointer (egui's clock).
    since: f64,
    /// The frame it was last seen under the pointer in.
    frame: u64,
}

pub(crate) fn default_browser() -> Browser {
    if cfg!(windows) {
        Browser::Firefox
    } else {
        Browser::Chrome
    }
}

/// The demo's word for its pictures of the sign-in screen: `loading`,
/// `windows`, `windows-no-firefox`, `windows-failed`, `mac` or
/// `mac-failed` (`App::sign_in_for_pictures`).
const DEMO_SIGN_IN: &str = "YTFAST_DEMO_SIGNIN";

impl App {
    /// The app, before any window: it may run without one from the start
    /// (with the computer). Its settings and queue come from `store`, as
    /// eframe kept them; `waker` wakes it, with or without a window.
    pub fn new(
        waker: &fastframe_shell::Waker,
        demo: bool,
        startup: Startup,
        store: Option<crate::store::Store>,
        asked: std::sync::Arc<crate::instance::Asked>,
    ) -> Self {
        let settings: Settings = store
            .as_ref()
            .and_then(|s| s.get::<Settings>("ytfast"))
            .map(Settings::loaded)
            .unwrap_or_default();

        let wake = {
            let waker = waker.clone();
            move || waker.wake()
        };
        let backend = Backend::start(wake.clone(), demo).expect("YtFast's folders can be made");
        let audio = Audio::start(wake.clone(), demo);

        // Out of the way, the demo leaves the keyboard's media keys to
        // whatever the listener plays.
        let away = demo_away(demo);
        let controls = (!away).then(|| {
            let mut info = now_playing::App::new("ytfast", "YTFast");
            info.can_raise = true;
            now_playing::NowPlaying::start(info, wake.clone())
        });
        let tray = crate::tray::spawn(demo, wake.clone());
        let updates = if demo {
            // The demo looks for nothing; `YTFAST_DEMO_UPDATE` (downloading
            // or ready) shows the update badge and window as they would be.
            let sample = || {
                std::env::var("YTFAST_DEMO_UPDATE").ok().map(|kind| {
                    let version = "0.6.1".to_string();
                    crate::update::Updates::sample(if kind == "downloading" {
                        crate::update::State::Downloading {
                            version,
                            received: 9_400_000,
                            total: 20_100_000,
                        }
                    } else {
                        crate::update::State::Ready { version }
                    })
                })
            };
            // A debug build's demo can rehearse the updater for real, from
            // a feed on this computer (`Updates::rehearsal`).
            #[cfg(debug_assertions)]
            let updates = crate::update::Updates::rehearsal(wake).or_else(sample);
            #[cfg(not(debug_assertions))]
            let updates = sample();
            updates
        } else {
            Some(crate::update::Updates::start(settings.auto_update, wake))
        };
        // This copy starts with the computer while the setting is on.
        if !demo {
            crate::login::set(settings.open_at_login);
        }
        let fonts = crate::theme::ScriptFonts::new();
        let mut app = Self::with(backend, audio, controls, fonts, settings, demo);
        // Where the music was when YTFast was last closed: taken up once
        // signed in. And what Radar noted and last made.
        if !demo {
            app.left_off = store
                .as_ref()
                .and_then(|s| s.get::<Option<LeftOff>>(LEFT_OFF_KEY))
                .flatten();
            if let Some(files) = crate::radar_files::RadarFiles::open() {
                app.liked_music = files.likes();
                app.listening = files.listening();
                app.radar = files.radar();
                app.take_up_linked(files.others());
                app.radar_files = Some(files);
            }
        } else {
            // A made-up listener, so the demo's Radar has genres to tell.
            app.listening = crate::demo::listening(radar::now());
        }
        // A Mac's YTFast opened from its disk image offers to move itself.
        if !demo && crate::update_mac::from_disk_image() {
            *app.dialog.get_mut() = Some(Dialog::MoveToApplications);
        }
        // The browsers on this computer; where one alone can give the
        // sign-in and it is there, a first start uses it with no question.
        if demo {
            if let Ok(state) = std::env::var(DEMO_SIGN_IN) {
                app.sign_in_for_pictures(&state);
            }
            // The demo saves no settings, so it starts in YouTube Music's
            // look; `YTFAST_DEMO_LOOK` names another, as Settings does
            // ("Premium", "Glassy Blur"...), for pictures of what shows
            // before Settings can be reached.
            if let Ok(name) = std::env::var("YTFAST_DEMO_LOOK")
                && let Some(look) = crate::theme::Theme::ALL
                    .into_iter()
                    .find(|look| look.words().0.eq_ignore_ascii_case(name.trim()))
            {
                app.settings.theme = look;
            }
        } else {
            app.machine = Machine::here();
            app.full_disk = ytfast_core::cookies::full_disk_access;
            app.sign_in_alone();
        }
        // Home and the menu as the last run saw them, at once.
        let seen = if demo {
            std::env::var_os(crate::opening::DEMO_OPENING).map(|_| crate::demo::seen())
        } else {
            let opening = crate::opening::Opening::open();
            // (Signed out as YTFast ended: it may not have been deleted.)
            if app.settings.signed_out
                && let Some(opening) = &opening
            {
                opening.forget();
            }
            opening.and_then(|opening| opening.seen())
        };
        if let Some(seen) = seen {
            app.open_as_last_seen(seen);
        }
        app.away = away;
        app.driver = away.then(crate::driver::Shared::default);
        app.waker = waker.clone();
        app.has_tray = tray.as_ref().is_some_and(fastframe_tray::Tray::is_shown);
        app.tray = tray;
        app.asked = asked;
        // The window as the last run left it, unless that was minimised.
        app.window_kept = store
            .as_ref()
            .and_then(|store| store.text_of(crate::store::WINDOW_KEY))
            .filter(|window| !crate::store::minimised(window));
        app.store = store;
        app.updates = updates;
        app.receipt = startup.receipt;
        app.start_notice = startup.update_error;
        app
    }

    /// A first start (no browser remembered) on a computer where one
    /// browser alone can give the sign-in, and it is there: Firefox on
    /// Windows. YTFast uses it at once, with no question to answer; the
    /// screen shows the sign-in's progress, not a list of browsers that
    /// cannot work. Elsewhere the browser shown chosen is one that is
    /// there. Not after Sign out (`Settings::signed_out`): the listener
    /// asked YTFast to let the sign-in go, so the next start waits for
    /// their Continue.
    fn sign_in_alone(&mut self) {
        let Auth::Choosing { browser } = &mut self.auth else {
            return;
        };
        let offered = self.machine.offered();
        if !offered.contains(browser) {
            *browser = offered[0];
        }
        if self.demo
            || self.settings.signed_out
            || !self.machine.only_firefox
            || !self.machine.found.contains(&Browser::Firefox)
        {
            return;
        }
        self.backend.send(Request::SignIn(Browser::Firefox));
        self.auth = Auth::Working {
            browser: Browser::Firefox,
            progress: "Looking for your sign-in in Firefox...".into(),
        };
    }

    /// Shows what the last run saw while the browser's sign-in is read: the
    /// window opens whole, not on the sign-in screen. Home and the menu's
    /// playlists are asked for at once, and what is pressed meanwhile too:
    /// the backend answers once it has the sign-in (`Shared::preparer`).
    fn open_as_last_seen(&mut self, seen: crate::opening::Seen) {
        let Auth::Working { browser, .. } = self.auth else {
            return;
        };
        if seen.home.sections.is_empty() {
            return;
        }
        let account = seen.account;
        self.script_fonts.want_for(&account.name);
        self.auth = Auth::SignedIn {
            name: account.name.clone(),
            handle: account.handle.clone(),
            photo: account.photo.clone(),
        };
        self.returning = Some(browser);
        self.returning_since = Instant::now();
        self.account = Some(account);
        for (route, page) in [(Route::Home, seen.home), (Route::Library, seen.library)] {
            // Taken in as YouTube's answers are.
            let seen = Event::Page(route, 0, Ok(page));
            for word in words(&seen) {
                self.script_fonts.want_for(word);
            }
            self.learn_explicit(&seen);
            if let Event::Page(route, _, Ok(page)) = seen {
                self.touch(&route);
                self.pages.insert(route.clone(), Loadable::Ready(page));
                self.last_runs.insert(route.clone());
                self.ask_for_page(route);
            }
        }
        // Where the music was when YTFast was last closed.
        self.pick_up();
    }

    /// The last run's Home shows and the sign-in takes long (a slow
    /// network): said for as long as it does, or a song pressed would only
    /// seem not to play.
    fn say_still_signing_in(&mut self, ctx: &egui::Context) {
        const SAID: &str = "Still signing in to YouTube Music...";
        if self.returning.is_none() {
            return;
        }
        let left = SIGN_IN_SLOW.saturating_sub(self.returning_since.elapsed());
        if !left.is_zero() {
            ctx.request_repaint_after(left);
            return;
        }
        // Another message has its time first; this one, once in, stays in.
        let stays = Duration::from_secs(2);
        match &mut self.notice {
            Some((said, at)) if said == SAID => {
                if at.elapsed() > stays
                    && let Some(earlier) = Instant::now().checked_sub(Duration::from_secs(1))
                {
                    *at = earlier;
                }
            }
            Some(_) => {}
            None => self.notify(SAID),
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// Keeps what a start shows, once this run has it from YouTube: Home as
    /// it first came, the menu's playlists and the account.
    fn keep_seen(&self) {
        if let (None, Some(account), Some(home), Some(Loadable::Ready(library))) = (
            &self.returning,
            &self.account,
            &self.home_to_keep,
            self.pages.get(&Route::Library),
        ) && matches!(self.auth, Auth::SignedIn { .. })
            && !self.pages_asked.contains(&Route::Library)
            && !self.demo
        {
            let seen = crate::opening::Seen::new(account.clone(), home, library);
            self.backend.send(Request::KeepSeen(Box::new(seen)));
        }
    }

    /// Keeps the covers a start shows, once they have come.
    fn keep_covers(&self) {
        let pictures = self.opening_pictures();
        if !pictures.is_empty() && !self.demo {
            self.backend.send(Request::KeepCovers {
                pictures,
                done: None,
            });
        }
    }

    /// The pictures a start shows: Home's, the account's, and the cover of
    /// the song playing.
    fn opening_pictures(&self) -> Vec<String> {
        let Some(home) = &self.home_to_keep else {
            return Vec::new();
        };
        let playing = self
            .playback
            .entry
            .as_ref()
            .and_then(|entry| entry.track.thumbnail.as_ref());
        let account = self.account.as_ref().and_then(|a| a.photo.as_deref());
        playing
            .map(|thumb| thumb.url.as_str())
            .into_iter()
            .chain(account)
            .map(|url| crate::opening::picture(url).to_string())
            .chain(crate::opening::pictures(home))
            .collect()
    }

    /// Sends a change to the account (or a report of a song played): once
    /// YouTube has said whose account it is, while the window shows the last
    /// run's or a sign-in that ended is made again.
    fn send_to_account(&mut self, request: Request) {
        let known = !matches!(self.auth, Auth::Failed { .. } | Auth::Working { .. });
        if self.returning.is_some() || !known {
            self.held.push(request);
        } else {
            self.backend.send(request);
        }
    }

    /// Lets go of what the account's own was: the next one's is its own.
    fn forget_account(&mut self) {
        self.pages.clear();
        self.visited.clear();
        self.new_home = None;
        self.home_to_keep = None;
        self.account = None;
        self.held.clear();
        self.last_runs.clear();
        // Radar was made from this account's YouTube (one being made is
        // dropped).
        self.radar = None;
        self.radar_build += 1;
        self.radar_making = false;
        // (What still loads for it is dropped as it comes.)
        self.page_loads.clear();
        self.pages_asked.clear();
        self.liked_music = Likes::default();
        self.liked_reading = None;
        self.liked_changed = false;
        self.close_tune(false);
        self.for_later.clear();
        // Its queue plays on, as any.
        self.station = None;
        self.station_wanted = None;
        if let Some(files) = &self.radar_files {
            files.save_radar(None);
            files.save_likes(&self.liked_music);
        }
        self.likes.clear();
        self.saved.clear();
        self.subscribed.clear();
        self.pinned.clear();
        self.songs_saved.clear();
        self.song_menus.clear();
        self.edits_in_flight.clear();
        self.like_before.clear();
        self.together = sharing::Together::default();
        self.settings.joined.clear();
        self.settings.radar_playlist = None;
        self.radar_saving = false;
    }

    /// Home as YouTube has it now arrived while the one before it shows: it
    /// takes its place when that disturbs nobody. While the pointer moves
    /// (a card about to be pressed must not turn into another), a menu is
    /// open or Home is scrolled down, it waits. Scrolled down, its shelves
    /// not there yet come after those there, so the page goes on.
    fn show_new_home(&mut self, ctx: &egui::Context) {
        let here = self.route == Route::Home && !self.now_playing;
        let scrolled = here && !self.fresh_page.get() && self.page_offset.get() > 0.5;
        let (rested, pressed) = ctx.input(|i| {
            let pointer = &i.pointer;
            let rested = if pointer.has_pointer() {
                pointer.time_since_last_movement()
            } else {
                f32::INFINITY
            };
            // (The frame a button is let go in is the press's still: egui
            // gives the click to whatever stands there.)
            (rested, pointer.any_down() || pointer.any_released())
        });
        let moving = rested < POINTER_RESTS;
        let open = egui::Popup::is_any_open(ctx) || self.dialog.get_mut().is_some();
        self.home_in_use = here && (scrolled || moving || pressed || open);
        if !self.home_in_use {
            self.put_new_home();
            return;
        }
        let Some(new) = &mut self.new_home else {
            return;
        };
        if scrolled {
            if !std::mem::replace(&mut new.joined, true)
                && let Some(Loadable::Ready(home)) = self.pages.get_mut(&Route::Home)
            {
                join_shelves(home, new.page.sections.clone());
            }
        } else if moving {
            ctx.request_repaint_after(Duration::from_secs_f32(POINTER_RESTS - rested));
        }
    }

    /// The Home that waited ([`App::show_new_home`]) takes its place.
    fn put_new_home(&mut self) {
        if let Some(new) = self.new_home.take() {
            self.home_changed.set(true);
            self.pages.insert(Route::Home, Loadable::Ready(new.page));
        }
    }

    /// The demo's pictures of the sign-in screen (`YTFAST_DEMO_SIGNIN`):
    /// one of its states on a made-up computer, kept until the demo ends
    /// (no sign-in is asked for).
    fn sign_in_for_pictures(&mut self, state: &str) {
        let windows = |found: &[Browser]| Machine {
            only_firefox: true,
            found: found.to_vec(),
            ..Machine::default()
        };
        let mac = || Machine {
            only_firefox: false,
            found: vec![Browser::Chrome, Browser::Firefox, Browser::Safari],
            warns: true,
        };
        let (machine, auth) = match state {
            "windows" => (
                windows(&[Browser::Firefox]),
                Auth::Choosing {
                    browser: Browser::Firefox,
                },
            ),
            "windows-no-firefox" => (
                windows(&[]),
                Auth::Choosing {
                    browser: Browser::Firefox,
                },
            ),
            "windows-failed" => (
                windows(&[Browser::Firefox]),
                Auth::Failed {
                    browser: Browser::Firefox,
                    message: "Firefox has YouTube data but is not signed in. Open \
                              music.youtube.com there, sign in, then try again."
                        .into(),
                },
            ),
            "mac" => (
                mac(),
                Auth::Choosing {
                    browser: Browser::Chrome,
                },
            ),
            "mac-failed" => (
                mac(),
                Auth::Failed {
                    browser: Browser::Safari,
                    message: "Full Disk Access is not given, so YTFast cannot read Safari's \
                              sign-in. In System Settings, Privacy & Security, Full Disk \
                              Access, turn on YTFast (if it is not in the list, click + and \
                              choose it in Applications), then let your Mac reopen it."
                        .into(),
                },
            ),
            // Safari's way, and the guide at each of its steps (inside the
            // window, as the demo out of the way has no second one).
            "mac-safari" | "guide-disk" => {
                self.full_disk = || Some(false);
                if state == "guide-disk" {
                    self.guide_to(guide::Step::FullDisk);
                }
                (
                    mac(),
                    Auth::Choosing {
                        browser: Browser::Safari,
                    },
                )
            }
            "guide-browser" => {
                self.guide_to(guide::Step::Browser(Browser::Chrome));
                (
                    mac(),
                    Auth::Choosing {
                        browser: Browser::Chrome,
                    },
                )
            }
            "guide-password" => {
                self.guide_to(guide::Step::Password(Browser::Chrome));
                (
                    mac(),
                    Auth::Working {
                        browser: Browser::Chrome,
                        progress: crate::backend::reading(Browser::Chrome),
                    },
                )
            }
            "mac-loading" => (
                mac(),
                Auth::Working {
                    browser: Browser::Chrome,
                    progress: "Reading your sign-in from Google Chrome...".into(),
                },
            ),
            _ => (
                windows(&[Browser::Firefox]),
                Auth::Working {
                    browser: Browser::Firefox,
                    progress: "Reading your sign-in from Firefox...".into(),
                },
            ),
        };
        self.machine = machine;
        self.auth = auth;
    }

    /// A window opened (the first, or one asked for after YTFast ran on
    /// without one): what egui needs in it, set up again, as the window
    /// before took all it held.
    pub fn attach(&mut self, ctx: &egui::Context) {
        // The look's font from the first frame: set only as the window drew
        // (until 1.20.0), the first one showed in Roboto and changed.
        self.wear_look();
        ctx.add_plugin(views::guide::OneSheet);
        crate::theme::install_in(ctx, &mut self.script_fonts);
        // Out of the way, the demo's buttons are pressed by name from
        // outside: egui names them each frame, as for a screen reader.
        if let Some(driver) = &self.driver {
            ctx.enable_accesskit();
            ctx.add_plugin(crate::driver::Plugin(std::sync::Arc::clone(driver)));
            // The guide inside the window: eframe takes no picture of a
            // second one, and that would open on somebody's screen.
            ctx.set_embed_viewports(true);
        }
        // The demo laid out as on another screen (`YTFAST_DEMO_ZOOM`): 0.67
        // shows a laptop's window as a 2560 wide screen's, smaller, for
        // pictures of large screens on a small one. Set every time, as the
        // demo's saved window state would otherwise keep the last one.
        if self.demo {
            let zoom = std::env::var("YTFAST_DEMO_ZOOM")
                .ok()
                .and_then(|z| z.parse::<f32>().ok())
                .filter(|z| (0.25..=4.0).contains(z))
                .unwrap_or(1.0);
            ctx.set_zoom_factor(zoom);
        }
        // egui's colours and the look's fonts, set for this window.
        self.styled = None;
        self.window_checked = false;
        self.window_open = true;
        self.hide_intent = false;
        self.wants_show = false;
        // A Mac's menu bar item is made with the first window, and each
        // window brings YTFast forward.
        if let Some(tray) = &mut self.tray {
            tray.attach();
        }
        // A window opened on a Home loaded long ago (YTFast ran on without
        // one, or was started with the computer): Home as it is now.
        self.renew_home();
        // Its covers come only now that a window shows them.
        self.keep_covers();
    }

    /// The look chosen in Settings, for what is drawn from here on, and its
    /// font.
    fn wear_look(&mut self) {
        crate::theme::set(self.settings.theme);
        let custom = self
            .settings
            .imported_style
            .filter(|_| self.settings.use_import)
            .or_else(|| {
                self.settings
                    .catalog_style
                    .as_deref()
                    .and_then(crate::catalog::find)
                    .and_then(|item| item.style)
            });
        crate::import_theme::set(custom);
        // Dynamic Background sets everything in Inter, the Better Lyrics
        // looks in SF Pro.
        self.script_fonts
            .set_face(custom.unwrap_or_default().font(self.settings.theme.face()));
    }

    /// Home as YouTube has it now, when the one kept is [`HOME_FRESH`] old.
    /// Home is kept for the whole run (`App::trim_pages`), so a YTFast that
    /// runs for days (started with the computer, its window opened in the
    /// evening) showed the Home of its first minute. Asked as Home is
    /// opened anew, where it shows from its top: from another page
    /// (`App::navigate`), or as a window opens on it (`App::attach`). Never
    /// on the way back to it, which returns to where it was left, nor by
    /// itself. What Home showed stays until the new one arrives; one
    /// request, as YouTube Music's own makes each time Home is opened.
    fn renew_home(&mut self) {
        let old = self
            .home_new_until
            .is_some_and(|until| Instant::now() >= until);
        if old
            && self.route == Route::Home
            && matches!(self.auth, Auth::SignedIn { .. })
            && matches!(self.pages.get(&Route::Home), Some(Loadable::Ready(_)))
        {
            // Asked once: the answer, or half an hour, sets the next.
            self.home_new_until = Some(Instant::now() + HOME_FRESH);
            self.refresh(Route::Home);
        }
        // The menu's playlists, when a start did not get them.
        if self.route == Route::Home
            && self.returning.is_none()
            && matches!(self.auth, Auth::SignedIn { .. })
            && self.last_runs.contains(&Route::Library)
            && !self.pages_asked.contains(&Route::Library)
        {
            self.refresh(Route::Library);
        }
    }

    /// The app around a backend and a player already started (stand-ins,
    /// in the tests).
    fn with(
        backend: Backend,
        audio: Audio,
        controls: Option<now_playing::NowPlaying>,
        script_fonts: crate::theme::ScriptFonts,
        settings: Settings,
        demo: bool,
    ) -> Self {
        audio.send(Command::Volume(settings.volume));
        audio.send(Command::Crossfade(f64::from(settings.crossfade)));
        audio.send(Command::Equalizer(settings.equalizer));
        backend.send(Request::SongsFirst(settings.songs_first));

        let remembered = settings.browser.as_deref().and_then(Browser::parse);
        let auth = match (demo, remembered) {
            // The demo's pictures of the sign-in screen: it stays there
            // (`App::sign_in_for_pictures` sets the state asked for).
            (true, _) if std::env::var_os(DEMO_SIGN_IN).is_some() => Auth::Choosing {
                browser: default_browser(),
            },
            (true, _) => {
                backend.send(Request::SignIn(Browser::Firefox));
                Auth::Working {
                    browser: Browser::Firefox,
                    progress: "Opening the demo...".into(),
                }
            }
            (false, Some(browser)) if browser.problem_here().is_none() => {
                backend.send(Request::SignIn(browser));
                Auth::Working {
                    browser,
                    progress: "Signing in...".into(),
                }
            }
            _ => Auth::Choosing {
                browser: default_browser(),
            },
        };
        let loud_volume = if settings.volume > 0.001 {
            settings.volume
        } else {
            Settings::default().volume
        };

        Self {
            backend,
            audio,
            images: RefCell::new(Images::default()),
            store_backdrop: RefCell::new(None),
            scrolling: fastframe_scroll::Scrolling::default(),
            swipe: RefCell::default(),
            left_off: None,
            controls,
            demo,
            away: false,
            driver: None,
            updates: None,
            update_found: None,
            update_seen: crate::update::State::Idle,
            update_manual: false,
            receipt: None,
            start_notice: None,
            restarting: false,
            closing: false,
            close_now: false,
            waker: fastframe_shell::Waker::default(),
            tray: None,
            tray_shown: crate::tray::Shown::default(),
            discord: None,
            listening: radar::Listening::default(),
            radar: None,
            radar_build: 0,
            radar_making: false,
            radar_files: None,
            listening_changed: false,
            linked: Linked::default(),
            copy_next: None,
            radar_saving: false,
            liked_music: Likes::default(),
            liked_reading: None,
            liked_changed: false,
            listening_written: None,
            radar_line: None,
            stats_period: ytfast_core::stats::Period::default(),
            stats_counted: RefCell::new(None),
            tune: None,
            for_later: Vec::new(),
            station: None,
            stations: 0,
            station_wanted: None,
            genres_asked: HashSet::new(),
            genres_waiting: HashMap::new(),
            has_tray: false,
            // Nothing found, any browser readable: the tests' computer.
            machine: Machine::default(),
            full_disk: || None,
            guide: None,
            // The tests' window; from the first window on, the shell's.
            window_open: true,
            hide_intent: false,
            wants_show: false,
            rests_since: None,
            hidden_update_asked: false,
            quit_requested: false,
            asked: std::sync::Arc::default(),
            store: None,
            window_kept: None,
            saved_headless: None,
            settings,
            auth,
            route: Route::Home,
            back: Vec::new(),
            forward: Vec::new(),
            pages: HashMap::new(),
            visited: Vec::new(),
            queue: Queue::default(),
            playback: Playback::default(),
            skipped_in_a_row: 0,
            wanted_playlist: None,
            tickets: 0,
            audio_status: Status::default(),
            notice: None,
            actions: RefCell::new(Vec::new()),
            warmed: RefCell::new(HashSet::new()),
            pointed: RefCell::new(None),
            now_playing: false,
            np_tab: NpTab::UpNext,
            video_mode: false,
            video: None,
            song_videos: HashMap::new(),
            songs_of: HashMap::new(),
            songs_asked: HashSet::new(),
            started_by_id: None,
            play_as_video: HashSet::new(),
            radio_waits: None,
            explicit: HashSet::new(),
            video_drawn: std::cell::Cell::new(false),
            fullscreen: false,
            stage: false,
            fullscreen_before_stage: false,
            fullscreen_wanted: None,
            fullscreen_asked: f64::NEG_INFINITY,
            maximized_before_fullscreen: false,
            lyrics: HashMap::new(),
            translations: HashMap::new(),
            related: HashMap::new(),
            likes: HashMap::new(),
            saved: HashMap::new(),
            subscribed: HashMap::new(),
            pinned: HashMap::new(),
            songs_saved: HashMap::new(),
            song_menus: HashMap::new(),
            edit_on_open: None,
            together: sharing::Together::default(),
            dialog: RefCell::new(None),
            suggestions: (String::new(), Default::default()),
            selected: Vec::new(),
            playlist_sort: HashMap::new(),
            radio_chips: None,
            tuning: 0,
            forgotten_searches: HashSet::new(),
            script_fonts,
            styled: None,
            loud_volume,
            edits_in_flight: HashMap::new(),
            like_before: HashMap::new(),
            window_checked: false,
            page_loads: HashMap::new(),
            home_new_until: None,
            more_results: HashMap::new(),
            pages_asked: HashSet::new(),
            new_home: None,
            home_in_use: false,
            returning: None,
            returning_since: Instant::now(),
            last_runs: HashSet::new(),
            account: None,
            held: Vec::new(),
            home_to_keep: None,
            loads: 0,
            suggesting: String::new(),
            seeking: None,
            fresh_page: std::cell::Cell::new(false),
            home_changed: std::cell::Cell::new(false),
            page_scrolled: std::cell::Cell::new(false),
            page_offset: std::cell::Cell::new(0.0),
            dialog_fresh: std::cell::Cell::new(false),
            backdrop_slot: std::cell::Cell::new(None),
            page_backdrop: std::cell::Cell::new(false),
            backdrop_at_top: std::cell::Cell::new(0.0),
            standing_in: std::cell::Cell::new(false),
            page_slide: std::cell::Cell::new(0.0),
            page_cover: RefCell::new(None),
            listening_wash: RefCell::new(None),
            drop_slash: false,
            letters_for: None,
            letters_side: 0,
            widest: None,
            go_to: None,
        }
    }

    /// Queues an action for after this frame.
    pub fn act(&self, action: Action) {
        self.actions.borrow_mut().push(action);
    }

    /// A window closed while minimised opens again the size of a minimised
    /// one, in a corner (eframe keeps the size it had then, and the least
    /// size does not hold at opening): it goes back to its first size.
    /// Looked at once, when the window first has a size.
    fn mend_window_size(&mut self, ctx: &egui::Context) {
        if self.window_checked {
            return;
        }
        let Some(inner) = ctx.input(|i| i.viewport().inner_rect) else {
            return;
        };
        self.window_checked = true;
        let [least_width, least_height] = MIN_WINDOW_SIZE;
        if inner.width() < least_width || inner.height() < least_height {
            log::info!(
                "the window opened {:.0} by {:.0}; back to its first size",
                inner.width(),
                inner.height()
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(WINDOW_SIZE.into()));
        }
    }

    /// Does what the views and the media keys asked for.
    fn apply_actions(&mut self) {
        let actions = std::mem::take(self.actions.get_mut());
        for action in actions {
            self.apply_or_ask(action);
        }
        // Full screen is the player page's: leaving it leaves full screen.
        if self.fullscreen && !self.now_playing {
            self.set_fullscreen(false);
        }
        // (Nothing plays any more, or full screen was left.)
        if self.stage && (!self.fullscreen || self.playback.entry.is_none()) {
            self.set_stage(false);
        }
    }

    fn set_stage(&mut self, on: bool) {
        if on == self.stage || on && self.playback.entry.is_none() {
            return;
        }
        self.stage = on;
        if on {
            self.fullscreen_before_stage = self.fullscreen;
            self.script_fonts.want_heavy();
            self.set_fullscreen(true);
            self.notify("Press Esc to leave the stage");
        } else if !self.fullscreen_before_stage {
            self.set_fullscreen(false);
        }
    }

    /// Full screen on (the player page with it) or off.
    fn set_fullscreen(&mut self, on: bool) {
        if on == self.fullscreen {
            return;
        }
        self.fullscreen = on;
        self.fullscreen_wanted = Some(on);
        if on {
            self.now_playing = true;
            self.notify("Full screen: press F or Esc to leave");
        }
    }

    /// Asks the window for full screen when it was chosen; and when the
    /// window left it by itself (a Mac's own Esc or green button), the
    /// page is laid out as before.
    ///
    /// On Windows a maximized window leaves maximized first, and is
    /// maximized again after: the window library keeps a maximized window
    /// of YTFast's own frame to the screen less the taskbar, in full screen
    /// too, and the taskbar's strip showed black under the player bar (the
    /// owner's picture, 11 October 2026).
    fn sync_fullscreen(&mut self, ctx: &egui::Context) {
        use egui::ViewportCommand;
        // Out of the way, the demo only lays full screen out, inside its
        // window: a window that fills a screen would show on it.
        if self.away {
            self.fullscreen_wanted = None;
            return;
        }
        let now = ctx.input(|i| i.time);
        if let Some(on) = self.fullscreen_wanted.take() {
            if on && cfg!(windows) {
                self.maximized_before_fullscreen =
                    ctx.input(|i| i.viewport().maximized == Some(true));
                if self.maximized_before_fullscreen {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                }
            }
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
            if !on && std::mem::take(&mut self.maximized_before_fullscreen) {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
            self.fullscreen_asked = now;
            return;
        }
        let actual = ctx.input(|i| i.viewport().fullscreen);
        if self.fullscreen && actual == Some(false) && now - self.fullscreen_asked > 1.5 {
            self.fullscreen = false;
        }
    }

    /// The account's playlists (ID without `VL`, title), from the
    /// Library, for "Add to playlist". The Library also holds playlists
    /// saved from other people, which YouTube does not let the account
    /// change: a playlist's line under its name begins with whose it is, so
    /// those naming the account are kept. If none does (a channel named
    /// unlike the account), all are.
    pub fn own_playlists(&self) -> Vec<(String, String)> {
        self.own_playlist_cards()
            .into_iter()
            .map(|(id, card)| (id, card.title))
            .collect()
    }

    /// The same playlists with their cards (cover, the line under the
    /// name), for "Save to playlist".
    pub fn own_playlist_cards(&self) -> Vec<(String, ytfast_core::read::Card)> {
        let Some(Loadable::Ready(page)) = self.pages.get(&Route::Library) else {
            return Vec::new();
        };
        let playlists: Vec<&ytfast_core::read::Card> = page
            .sections
            .iter()
            .flat_map(|s| &s.items)
            .filter_map(|item| match item {
                Item::Card(card) => match &card.open {
                    Some(Target::Browse { id, .. }) => {
                        let id = id.strip_prefix("VL")?;
                        // Liked Music and Episodes are not edited this way.
                        (id != "LM" && id != "SE").then_some(card)
                    }
                    _ => None,
                },
                Item::Track(_) => None,
            })
            .collect();
        let account = match &self.auth {
            Auth::SignedIn { name, .. } if !name.is_empty() => Some(name.as_str()),
            _ => None,
        };
        let whose = |card: &&ytfast_core::read::Card| {
            account.is_some_and(|name| card.subtitle.split(" \u{2022} ").any(|part| part == name))
        };
        let own: Vec<&ytfast_core::read::Card> = playlists.iter().copied().filter(whose).collect();
        let chosen = if own.is_empty() { playlists } else { own };
        chosen
            .into_iter()
            .filter_map(|card| match &card.open {
                Some(Target::Browse { id, .. }) => {
                    Some((id.strip_prefix("VL")?.to_string(), card.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// The playlist shown, when the account can change it: its ID without
    /// `VL`.
    pub fn editable_playlist(&self) -> Option<String> {
        let Route::Browse { id, .. } = &self.route else {
            return None;
        };
        match self.pages.get(&self.route) {
            Some(Loadable::Ready(Page {
                header: Some(header),
                ..
            })) if header.editable => Some(id.trim_start_matches("VL").to_string()),
            _ => None,
        }
    }

    /// "Edit playlist" chosen on a playlist's card: once its page shows,
    /// its form opens with its name, description and privacy (a card has
    /// only its name). Another page shown first lets it go.
    fn edit_when_open(&mut self) {
        let Some((wanted, tab)) = self.edit_on_open.clone() else {
            return;
        };
        if self.route != Route::browse(format!("VL{wanted}"), None) {
            self.edit_on_open = None;
            return;
        }
        let Some(Loadable::Ready(Page {
            header: Some(header),
            ..
        })) = self.pages.get(&self.route)
        else {
            return;
        };
        self.edit_on_open = None;
        if !header.editable {
            return;
        }
        let form = self.playlist_form(wanted, header, tab);
        *self.dialog.get_mut() = Some(form);
        self.dialog_fresh.set(true);
        self.want_people();
    }

    /// What a song's menu offers that needs YouTube's tokens: its row's,
    /// else what its details said while it played.
    pub fn menu_for<'a>(&'a self, track: &'a Track) -> Option<&'a ytfast_core::read::Menu> {
        track
            .menu()
            .or_else(|| self.song_menus.get(&track.video_id).map(|m| &**m))
    }

    /// Loads a playlist again, as YouTube now has it.
    fn reload_playlist(&mut self, playlist_id: &str) {
        let route = Route::browse(format!("VL{playlist_id}"), None);
        self.pages.remove(&route);
        if self.route == route {
            self.show_current();
        }
    }

    /// Asks for what the player page shows of the playing song (lyrics,
    /// related), once per song, when the page is open. Its lyrics are
    /// asked for whichever tab shows, so Lyrics opens at once. While
    /// Lyrics shows, the next song's lyrics are asked for too, so they
    /// show as it starts, and with Translate on, both are translated.
    fn want_song_extras(&mut self) {
        if !self.now_playing {
            return;
        }
        let Some(entry) = &self.playback.entry else {
            return;
        };
        let track = &entry.track;
        // A music video about to give way to its song: the song's own.
        if self.playback.state == PlayState::Preparing && self.version_of(track).is_none() {
            return;
        }
        let next = self
            .queue
            .peek_next()
            .map(|next| &next.track)
            .filter(|next| !self.song_unknown(next));
        let lyrics_shown = self.np_tab == NpTab::Lyrics || self.stage;
        let mut wanted = Vec::new();
        if !self.lyrics.contains_key(&track.video_id) {
            // The player's length is this song's only once it plays it
            // (until then it is the last song's), as itself (not its
            // video, in the video mode).
            let playing_it = self.audio_status.entry == Some(entry.id)
                && self.playback.version.as_deref() == Some(track.video_id.as_str());
            let duration = if playing_it && self.audio_status.length > 0.0 {
                Some(self.audio_status.length)
            } else {
                track.duration_seconds.map(f64::from)
            };
            // LRCLIB and Musixmatch match on the length: without one from
            // YouTube, wait for the song to start.
            let starting = matches!(
                self.playback.state,
                PlayState::Preparing | PlayState::Playing
            );
            if duration.is_some() || playing_it || !starting {
                wanted.push(lyrics_request(track, duration));
            }
        } else if lyrics_shown
            && !matches!(
                self.lyrics.get(&track.video_id),
                Some(crate::lyrics::State::Loading)
            )
            && let Some(next) = next
            && !self.lyrics.contains_key(&next.video_id)
            && let Some(seconds) = next.duration_seconds
        {
            wanted.push(lyrics_request(next, Some(f64::from(seconds))));
        }
        if lyrics_shown && self.settings.translate_lyrics {
            let songs = std::iter::once(&track.video_id).chain(next.map(|n| &n.video_id));
            for video_id in songs {
                if let Some(crate::lyrics::State::Ready(lyrics)) = self.lyrics.get(video_id)
                    && !self.translations.contains_key(video_id)
                {
                    wanted.push(Request::Translate {
                        video_id: video_id.clone(),
                        lines: lyrics.texts(),
                        musixmatch: lyrics.musixmatch.clone(),
                    });
                }
            }
        }
        if self.np_tab == NpTab::Related && !self.related.contains_key(&track.video_id) {
            wanted.push(Request::Related(track.video_id.clone()));
        }
        // What the page shows stays when a store is full.
        let keep: Vec<String> = std::iter::once(track.video_id.clone())
            .chain(next.map(|n| n.video_id.clone()))
            .collect();
        for request in wanted {
            match &request {
                Request::Lyrics { video_id, .. } => {
                    keep_only(&mut self.lyrics, MAX_LYRICS, &keep);
                    self.lyrics
                        .insert(video_id.clone(), crate::lyrics::State::Loading);
                }
                Request::Translate { video_id, .. } => {
                    keep_only(&mut self.translations, MAX_LYRICS, &keep);
                    self.translations
                        .insert(video_id.clone(), crate::lyrics::Translation::Loading);
                }
                Request::Related(video_id) => {
                    keep_only(&mut self.related, MAX_RELATED, &keep);
                    self.related.insert(video_id.clone(), Loadable::Loading);
                }
                _ => {}
            }
            self.backend.send(request);
        }
    }

    /// How long, in seconds, the pointer has rested on the song row
    /// `video_id` (drawn this frame under the pointer): since the pointer
    /// last moved, and since the row came under it. A list scrolled with
    /// the wheel moves rows under a still pointer, and those only pass.
    pub fn resting_on(&self, ctx: &egui::Context, video_id: &str) -> f32 {
        let (now, still) = ctx.input(|i| (i.time, i.pointer.time_since_last_movement()));
        let frame = ctx.cumulative_frame_nr();
        let mut pointed = self.pointed.borrow_mut();
        let since = match pointed.as_mut() {
            // Under the pointer last frame too.
            Some(p) if p.video_id == video_id && p.frame + 1 >= frame => {
                p.frame = frame;
                p.since
            }
            _ => {
                *pointed = Some(Pointed {
                    video_id: video_id.to_string(),
                    since: now,
                    frame,
                });
                now
            }
        };
        still.min((now - since) as f32)
    }

    /// Finds a song's audio ahead of time, so it starts at once if played
    /// (it was pointed at, or is the top search result). Once per song. A
    /// music video that gives way to its song is not what plays: the song
    /// is found when it is known, else nothing is asked.
    pub fn warm(&self, video_id: &str, kind: &TrackKind) {
        let track = Track {
            video_id: video_id.to_string(),
            kind: kind.clone(),
            ..Track::default()
        };
        if self.settings.songs_first
            && !self.songs_of.contains_key(video_id)
            && track.may_have_song()
        {
            return;
        }
        let video_id = self
            .song_for(&track)
            .map_or(video_id, |song| song.video_id.as_str());
        let mut warmed = self.warmed.borrow_mut();
        if warmed.len() > 300 {
            warmed.clear();
        }
        if warmed.insert(video_id.to_string()) {
            self.backend.send(Request::Warm(video_id.to_string()));
        }
    }

    /// Where the song playing is, for the seek line and the time: a jump
    /// asked for shows at once, before the player gets there.
    pub fn shown_position(&self) -> f64 {
        // Waiting for Play (where YTFast was last closed, or a song that
        // could not go on): where it will start.
        if self.waits_for_play() {
            return self.playback.start_at;
        }
        match self.seeking {
            Some((entry, to, _)) if self.audio_status.entry == Some(entry) => to,
            _ => self.audio_status.position,
        }
    }

    /// The song's length for the player bar: the player's, or before it
    /// plays (where YTFast was last closed) its row's.
    pub fn shown_length(&self) -> f64 {
        match &self.playback.entry {
            Some(entry) if self.waits_for_play() => {
                entry.track.duration_seconds.map_or(0.0, f64::from)
            }
            _ => self.audio_status.length,
        }
    }

    /// A song waits for Play where it is to start (`Playback::start_at`):
    /// the one YTFast was last closed on, or one that could not go on.
    /// The player holds nothing of it meanwhile.
    fn waits_for_play(&self) -> bool {
        matches!(
            self.playback.state,
            PlayState::LeftOff | PlayState::Failed(_)
        )
    }

    /// What to save of the queue ([`LeftOff`]): the songs around the one
    /// playing, and where it is, a video's moment as its song's. `None`
    /// with nothing in the queue.
    pub fn left_off(&self) -> Option<LeftOff> {
        // (While clips play: what they stand in for.)
        if let Some(aside) = self.tune.as_ref().and_then(Tune::left_off) {
            return aside;
        }
        let entries = self.queue.entries();
        let current = self.queue.current_index()?;
        let at = match self.playback.state {
            PlayState::Playing => self.shown_position(),
            PlayState::Idle | PlayState::WaitingForMore => 0.0,
            _ => self.playback.start_at,
        };
        let at = match &self.playback.entry {
            Some(entry) if self.playing_video_map().is_some() => {
                self.moment_in(entry, at, &entry.track.video_id)
            }
            _ => at,
        };
        let from = current.saturating_sub(LEFT_OFF_BEFORE);
        let to = (current + LEFT_OFF_AFTER + 1).min(entries.len());
        // Each with what the account thinks of it now (this run's choices
        // too), so it shows the same next time.
        let kept = |entry: &Entry| {
            let mut track = Track {
                like: self.known_like(&entry.track).map(crate::backend::rating),
                ..entry.track.clone()
            };
            // The mark other answers brought, too.
            if self.explicit(&track) && !track.explicit() {
                track.more.get_or_insert_default().explicit = true;
            }
            track
        };
        Some(LeftOff {
            tracks: entries[from..to].iter().map(kept).collect(),
            current: current - from,
            lined_up: (0..to - from)
                .filter(|i| entries[from + i].lined_up)
                .collect(),
            at: at.max(0.0),
            title: self.queue.title.clone(),
            source: self.queue.source.clone(),
            radar: self.station_playing().map_or_else(Vec::new, |run| {
                entries[from..to]
                    .iter()
                    .filter_map(|entry| {
                        let id = &entry.track.video_id;
                        let (kind, why) = run.station.why(id)?;
                        Some((id.clone(), kind, why.to_string()))
                    })
                    .collect()
            }),
        })
    }

    /// Takes up the queue saved when YTFast was last closed ([`LeftOff`]),
    /// once, while nothing plays: paused at its second, nothing asked of
    /// YouTube until Play.
    fn pick_up(&mut self) {
        let Some(left) = self.left_off.take() else {
            return;
        };
        if left.tracks.is_empty() || self.playback.entry.is_some() || self.queue.current().is_some()
        {
            return;
        }
        let current = left.current.min(left.tracks.len() - 1);
        let queued: Vec<(Track, RadarKind, String)> = left
            .radar
            .into_iter()
            .filter_map(|(id, kind, why)| {
                let track = left.tracks.iter().find(|t| t.video_id == id)?;
                Some((track.clone(), kind, why))
            })
            .collect();
        let Some(entry) = self
            .queue
            .replace(left.tracks, current, left.source)
            .cloned()
        else {
            return;
        };
        self.queue.title = left.title;
        self.queue.set_lined_up(&left.lined_up);
        // Radar's station goes on where it was.
        if !queued.is_empty() {
            let now = radar::now();
            let made = self.radar.clone().unwrap_or_default();
            let mut station = Station::new(&made, &self.listening, &self.liked_music, now, now);
            station.take_up(queued);
            self.run_station(station);
        }
        let at = left.at.max(0.0);
        // A Mac's media keys reach only an app that has played since it
        // started: this one claims them for the song kept (nothing
        // elsewhere).
        if let Some(controls) = &mut self.controls {
            controls.claim(&entry.id.to_string(), Duration::from_secs_f64(at));
        }
        self.wait_at(at);
    }

    /// The queue's song waits for Play at `at` seconds, nothing of it asked
    /// for yet.
    fn wait_at(&mut self, at: f64) {
        let Some(entry) = self.queue.current().cloned() else {
            self.playback = Playback::default();
            return;
        };
        self.playback = Playback {
            entry: Some(entry),
            state: PlayState::LeftOff,
            start_at: at,
            listening_from: at,
            // (As much of it as is noted was heard before.)
            goes_on: at > 2.0,
            ..Playback::default()
        };
        self.playback.radar = self.radar_kind();
    }

    /// The cover at `url` at 24 × 24, once it has arrived.
    pub fn soft_cover(&self, url: &str) -> Option<egui::ColorImage> {
        self.images.borrow_mut().soft(url, &self.backend)
    }

    /// The pixels of the cover at `url`, when it has arrived.
    pub fn cover_pixels(&self, url: &str) -> Option<egui::ColorImage> {
        self.images.borrow_mut().pixels(url, &self.backend)
    }

    /// The cover texture for a picture address, when it has arrived.
    pub fn picture(&self, url: &str) -> Option<egui::TextureHandle> {
        self.images.borrow_mut().get(url, &self.backend)
    }

    /// Whether the picture at `url` did not load.
    pub fn picture_failed(&self, url: &str) -> bool {
        self.images.borrow_mut().failed(url)
    }

    /// What the account thinks of `track`, when known: as chosen in this
    /// run, or as YouTube said of the song playing ([`Event::Liked`]), on
    /// top of what its row said (`Track::like`).
    pub fn known_like(&self, track: &Track) -> Option<LikeState> {
        self.likes
            .get(&track.video_id)
            .copied()
            .or_else(|| track.like.map(crate::backend::like_state))
    }

    /// [`App::known_like`], neither liked nor disliked when not known.
    pub fn like_of(&self, track: &Track) -> LikeState {
        self.known_like(track).unwrap_or(LikeState::Neutral)
    }

    /// The cover `url` behind an album's or playlist's page, once it has
    /// arrived: its middle band (the rows a wide window shows of a square
    /// cover, a third to two thirds down), shrunk to a few pixels, and when
    /// it was first shown.
    pub fn page_cover(&self, ctx: &egui::Context, url: &str) -> Option<(egui::TextureId, f64)> {
        let mut cover = self.page_cover.borrow_mut();
        if let Some((made_for, texture, since)) = cover.as_ref()
            && made_for == url
        {
            return Some((texture.id(), *since));
        }
        let summary = self.images.borrow_mut().summary(url, &self.backend)?;
        let tiny = &summary.tiny;
        let [width, height] = tiny.size;
        let band: Vec<egui::Color32> = (height / 3..height - height / 3)
            .flat_map(|row| tiny.pixels[row * width..(row + 1) * width].iter().copied())
            .collect();
        let rows = band.len() / width.max(1);
        let image = egui::ColorImage::new([width, rows], band);
        let texture = ctx.load_texture(
            format!("page cover {url}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        let since = ctx.input(|i| i.time);
        let id = texture.id();
        *cover = Some((url.to_string(), texture, since));
        Some((id, since))
    }

    /// The playing song's cover as Premium's player page wears it behind
    /// the whole window (`colors::wash`), once the cover has arrived. One
    /// is kept, for the song playing.
    pub fn listening_wash(&self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let thumb = self.playback.entry.as_ref()?.track.thumbnail.as_ref()?;
        let url = thumb.sized(120);
        let mut wash = self.listening_wash.borrow_mut();
        if let Some((made_for, texture)) = wash.as_ref()
            && *made_for == url
        {
            return Some(texture.id());
        }
        let summary = self.images.borrow_mut().summary(&url, &self.backend)?;
        let texture = ctx.load_texture(
            format!("listening wash {url}"),
            crate::colors::wash(&summary.small),
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        *wash = Some((url, texture));
        Some(id)
    }

    /// Says what the updater found, as Spotifast does: "YTFast 0.6.1 is
    /// available" once per version (the badge then stays in the top bar),
    /// and after "Check for updates", that YTFast is up to date or could
    /// not look.
    fn watch_updates(&mut self) {
        use crate::update::State;
        let Some(state) = self.updates.as_ref().map(crate::update::Updates::state) else {
            return;
        };
        if state == self.update_seen {
            return;
        }
        self.update_seen = state.clone();
        match state {
            State::Available { version, .. }
            | State::Downloading { version, .. }
            | State::Ready { version } => {
                if self.update_found.as_deref() != Some(version.as_str()) {
                    self.notify(format!("YTFast {version} is available"));
                    self.update_found = Some(version);
                }
            }
            State::UpToDate => {
                self.update_found = None;
                if std::mem::take(&mut self.update_manual) {
                    self.notify("YTFast is up to date");
                }
            }
            State::Failed(message) => {
                if std::mem::take(&mut self.update_manual) {
                    self.notify(message);
                }
            }
            State::Idle | State::Checking | State::Restarting => {}
        }
    }

    fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// Sends a change to the account (already shown), counting it until
    /// YouTube answers.
    fn send_edit(&mut self, change: Edit) {
        *self
            .edits_in_flight
            .entry(change.item().to_string())
            .or_default() += 1;
        self.send_to_account(Request::Edit(change));
    }

    /// YouTube answered a change to the account. True when it was the last
    /// change to that song, playlist or channel on its way: a refusal of
    /// an older one then undoes nothing, since the newer choice stands.
    fn edit_answered(&mut self, change: &Edit) -> bool {
        let item = &*change.item();
        match self.edits_in_flight.get_mut(item) {
            Some(count) if *count > 1 => {
                *count -= 1;
                false
            }
            _ => {
                self.edits_in_flight.remove(item);
                true
            }
        }
    }

    // ---- Events from the backend and the audio thread ----

    fn handle_events(&mut self) {
        self.watch_tune();
        let mut waited = if self.clips_play() {
            Vec::new()
        } else {
            std::mem::take(&mut self.for_later)
        }
        .into_iter();
        while let Some(event) = waited.next().or_else(|| self.backend.try_recv()) {
            if self.waits_for_clips(&event) {
                self.for_later.push(event);
                continue;
            }
            for word in words(&event) {
                self.script_fonts.want_for(word);
            }
            self.learn_explicit(&event);
            match event {
                Event::Progress(line) => {
                    self.guide_through(&line);
                    if let Auth::Working { progress, .. } = &mut self.auth {
                        *progress = line;
                    }
                }
                Event::Installing(line) => {
                    // A minute's wait is said, not left to wonder about.
                    if let Some(browser) = self.returning.take() {
                        self.auth = Auth::Working {
                            browser,
                            progress: line,
                        };
                    } else if let Auth::Working { progress, .. } = &mut self.auth {
                        *progress = line;
                    }
                }
                // Signed out as it came: nobody waits for it.
                Event::SignedIn { .. } | Event::SignInFailed(_)
                    if self.settings.signed_out && matches!(self.auth, Auth::Choosing { .. }) => {}
                Event::SignedIn {
                    name,
                    handle,
                    photo,
                    id,
                } => {
                    self.guide = None;
                    if let Auth::Working { browser, .. } = &self.auth
                        && !self.demo
                    {
                        self.settings.browser = Some(browser.label().to_string());
                        self.settings.signed_out = false;
                    }
                    let account = crate::opening::Account {
                        name,
                        handle,
                        photo,
                        id,
                    }
                    .named_as(self.account.as_ref());
                    let same = self
                        .account
                        .as_ref()
                        .is_none_or(|before| before.same(&account));
                    if !same {
                        self.forget_account();
                        *self.dialog.get_mut() = None;
                    }
                    self.auth = Auth::SignedIn {
                        name: account.name.clone(),
                        handle: account.handle.clone(),
                        photo: account.photo.clone(),
                    };
                    self.account = Some(account);
                    // The pages of a start are on their way already.
                    if self.returning.take().is_none() || !same {
                        self.pages.clear();
                        self.visited.clear();
                        self.new_home = None;
                        self.last_runs.clear();
                        self.load(Route::Home);
                        self.load(Route::Library);
                        // The page that was open (after signing in again).
                        self.show_current();
                        // Where the music was when YTFast was last closed.
                        self.pick_up();
                    }
                    for request in std::mem::take(&mut self.held) {
                        self.backend.send(request);
                    }
                    self.keep_seen();
                }
                Event::SignInFailed(message) => {
                    self.guide = None;
                    let working = match &self.auth {
                        Auth::Working { browser, .. } => Some(*browser),
                        _ => None,
                    };
                    let browser = self.returning.take().or(working);
                    let browser = browser.unwrap_or_else(default_browser);
                    self.auth = Auth::Failed { browser, message };
                }
                Event::SignedOut => {
                    // (While a start's sign-in is read, its own answer says
                    // so.)
                    if self.returning.is_none() && matches!(self.auth, Auth::SignedIn { .. }) {
                        let browser = self
                            .settings
                            .browser
                            .as_deref()
                            .and_then(Browser::parse)
                            .unwrap_or_else(default_browser);
                        self.auth = Auth::Failed {
                            browser,
                            message: "YouTube signed this session out. Check you are signed in to music.youtube.com in your browser, then sign in again.".into(),
                        };
                    }
                }
                Event::Page(route, load, result) => {
                    // An older loading of the page, or one let go while it
                    // loaded: not wanted any more.
                    if self.page_loads.get(&route) != Some(&load) {
                        continue;
                    }
                    self.pages_asked.remove(&route);
                    // The top search result is the likeliest song to be
                    // played next.
                    if let (Route::Search(_), Ok(page)) = (&route, &result)
                        && let Some(top) = page.tracks().first()
                    {
                        self.warm(&top.video_id, &top.kind);
                    }
                    let loaded = match result {
                        Ok(mut page) => {
                            if route == Route::Liked {
                                self.liked_reading = Some(Vec::new());
                                self.read_likes(page.tracks());
                            }
                            // In the order chosen for it.
                            if let Some(order) = self.playlist_sort.get(&route) {
                                order.apply(&mut page);
                            }
                            Loadable::Ready(page)
                        }
                        // A refresh that failed keeps what was shown.
                        // (The order it was asked for in was not reached.)
                        Err(_) if matches!(self.pages.get(&route), Some(Loadable::Ready(_))) => {
                            self.order_not_reached(&route);
                            // The last run's stays, and is asked for again
                            // as Home is opened anew, as one that failed is.
                            if route == Route::Home && self.last_runs.contains(&route) {
                                self.home_new_until = Some(Instant::now());
                                self.notify("Home did not load: this is the one from last time");
                            }
                            continue;
                        }
                        Err(message) => Loadable::Failed(message),
                    };
                    if route == Route::Home && matches!(loaded, Loadable::Ready(_)) {
                        self.home_new_until = Some(Instant::now() + HOME_FRESH);
                    }
                    let arrived = matches!(loaded, Loadable::Ready(_));
                    self.last_runs.remove(&route);
                    match (loaded, self.pages.get_mut(&route)) {
                        (Loadable::Ready(page), Some(slot)) if route == Route::Home => {
                            self.home_to_keep = Some(crate::opening::first_shelves(&page));
                            let differs =
                                matches!(slot, Loadable::Ready(old) if !looks_same(old, &page));
                            let waits = self.home_in_use && differs;
                            self.new_home = None;
                            if waits {
                                self.new_home = Some(NewHome {
                                    page,
                                    joined: false,
                                });
                            } else {
                                self.home_changed.set(differs);
                                *slot = Loadable::Ready(page);
                            }
                        }
                        (loaded, Some(slot)) => *slot = loaded,
                        (_, None) => {}
                    }
                    if arrived && matches!(route, Route::Home | Route::Library) {
                        self.keep_seen();
                    }
                    if arrived && route == Route::Home {
                        self.keep_covers();
                    }
                    self.playlist_page_arrived(&route);
                }
                Event::Prepared {
                    entry,
                    video_id,
                    result,
                } => self.prepared(entry, &video_id, result),
                Event::ReadyAhead {
                    entry,
                    video_id,
                    ready,
                } => self.ready_ahead(entry, &video_id, ready),
                Event::Radar { build, result } => self.radar_made(build, result),
                Event::Genre {
                    video_id,
                    genre,
                    settled,
                } => self.genre_arrived(video_id, genre, settled),
                Event::Records(told) => self.records_told(told),
                Event::RadarPlaylist(result) => self.radar_playlist_saved(result),
                Event::StationRadio {
                    station,
                    video_id,
                    result,
                } => self.station_radio(station, &video_id, result),
                Event::UpNext {
                    video_id,
                    playlist_id,
                    queue,
                    result,
                } => self.more_arrived(video_id, playlist_id, queue, result),
                Event::QueueChips { queue, chips } => {
                    // The first for its queue: later answers carry the same
                    // chips, and the one chosen since must stay chosen.
                    let kept = matches!(&self.radio_chips, Some((shown, _)) if *shown == queue);
                    if queue == self.queue.generation() && !kept {
                        self.radio_chips = Some((queue, chips));
                    }
                }
                Event::RadioTuned {
                    queue,
                    ticket,
                    playlist_id,
                    result,
                } => self.radio_tuned(queue, ticket, playlist_id, result),
                Event::PlaylistQueue {
                    playlist_id,
                    mode,
                    ticket,
                    result,
                } => self.playlist_arrived(playlist_id, mode, ticket, result),
                // Only for what was last typed: an answer for older text,
                // arriving late, would replace the right one.
                Event::Suggestions(text, mut found) if text == self.suggesting => {
                    let forgotten = &self.forgotten_searches;
                    found.words.retain(|w| {
                        w.forget.is_none() || !forgotten.contains(&w.text.to_lowercase())
                    });
                    self.suggestions = (text, found);
                }
                Event::Suggestions(..) => {}
                Event::Lyrics(video_id, lyrics) => {
                    let state = match lyrics {
                        Some(lyrics) if !lyrics.lines.is_empty() => {
                            crate::lyrics::State::Ready(lyrics)
                        }
                        _ => crate::lyrics::State::Missing,
                    };
                    self.lyrics.insert(video_id, state);
                }
                Event::LyricsHeard(video_id, lyrics) => {
                    // (The same lines: a translation still fits them.)
                    if let Some(state @ crate::lyrics::State::Ready(_)) =
                        self.lyrics.get_mut(&video_id)
                    {
                        *state = crate::lyrics::State::Ready(lyrics);
                    }
                }
                Event::Translated(video_id, result) => {
                    let state = match result {
                        Ok(translated) => crate::lyrics::Translation::Ready(translated),
                        Err(_) => crate::lyrics::Translation::Missing,
                    };
                    self.translations.insert(video_id, state);
                }
                Event::Related(video_id, result) => {
                    let loaded = match result {
                        Ok(page) => Loadable::Ready(page),
                        Err(message) => Loadable::Failed(message),
                    };
                    self.related.insert(video_id, loaded);
                }
                Event::Liked(video_id, like) => {
                    // What the user just chose wins over a late answer.
                    self.likes.entry(video_id).or_insert(like);
                }
                Event::SongMenu(video_id, menu) => {
                    if self.song_menus.len() >= SONG_MENUS {
                        self.song_menus.clear();
                    }
                    self.song_menus.insert(video_id, menu);
                }
                Event::Credits(page, result) => {
                    if let Some(Dialog::Credits {
                        page: shown,
                        credits,
                    }) = self.dialog.get_mut()
                        && *shown == page
                    {
                        *credits = Some(result);
                    }
                }
                Event::Collaborators {
                    playlist_id,
                    result,
                } => self.people_arrived(&playlist_id, result),
                Event::Unlisted(playlist_id) => self.left_private(&playlist_id),
                Event::Shared {
                    playlist_id,
                    change,
                    result,
                } => self.sharing_changed(&playlist_id, change, result),
                Event::MadeToShare { playlist_id, title } => {
                    self.made_to_share(playlist_id, title);
                }
                Event::Joined {
                    playlist_id,
                    result,
                } => self.joined(&playlist_id, result),
                Event::EditFailed(change, message) => {
                    if !self.edit_answered(&change) {
                        // A newer change to the same thing is on its way.
                        log::warn!("a change to the account was refused: {message}");
                        continue;
                    }
                    match &change {
                        // Back to what it was before.
                        Edit::Rate { video_id, .. } => {
                            match self.like_before.remove(video_id).flatten() {
                                Some(before) => self.likes.insert(video_id.clone(), before),
                                None => self.likes.remove(video_id),
                            };
                        }
                        Edit::Save { playlist_id, .. } => {
                            self.saved.remove(playlist_id);
                        }
                        Edit::Subscribe { channel_id, .. } => {
                            self.subscribed.remove(channel_id);
                        }
                        // It shows again the next time it is suggested.
                        Edit::ForgetSearch { words, .. } => {
                            self.forgotten_searches.remove(&words.to_lowercase());
                        }
                        Edit::Feedback { change, .. } => match change {
                            Change::Pin { key, pin } => {
                                self.pinned.insert(key.clone(), !pin);
                            }
                            Change::SaveSong { video_id, save } => {
                                self.songs_saved.insert(video_id.clone(), !save);
                            }
                            // Back on the page, as YouTube has it.
                            Change::Hide { route, .. } => {
                                if self.pages.contains_key(route) {
                                    self.refresh(route.clone());
                                }
                            }
                            Change::Vote {
                                playlist_id, row, ..
                            } => self.vote_refused(playlist_id, row),
                        },
                        // Show the playlist as it really is.
                        Edit::RemoveFromPlaylist { playlist_id, .. }
                        | Edit::RenamePlaylist { playlist_id, .. }
                        | Edit::Voting { playlist_id, .. } => {
                            self.reload_playlist(playlist_id);
                        }
                        _ => {}
                    }
                    self.notify(format!("That did not work: {message}"));
                }
                Event::Edited(change) => {
                    self.vote_taken(&change);
                    // A newer change to the same thing is on its way: its
                    // answer is the one that counts.
                    if !self.edit_answered(&change) {
                        continue;
                    }
                    match change {
                        // The library and the changed playlist show the
                        // change.
                        Edit::CreatePlaylist { title, .. } => {
                            self.notify(format!("Made the playlist {title}"));
                            self.refresh_library();
                        }
                        Edit::RenamePlaylist { .. } | Edit::DeletePlaylist { .. } => {
                            self.refresh_library();
                        }
                        // An album saved shows in Library > Albums and its
                        // songs in Library > Songs too.
                        Edit::Save { .. } => {
                            for route in [
                                Route::Library,
                                Route::LibraryRecent,
                                Route::LibraryAlbums,
                                Route::LibrarySongs,
                            ] {
                                if self.pages.contains_key(&route) {
                                    self.refresh(route);
                                }
                            }
                        }
                        Edit::AddToPlaylist { playlist_id, .. } => {
                            self.reload_playlist(&playlist_id);
                        }
                        // Its rows' votes come or go, or its songs stand in
                        // another order.
                        Edit::Voting { playlist_id, .. } | Edit::KeepOrder { playlist_id, .. } => {
                            let route = sharing::page_of(&playlist_id);
                            if self.pages.contains_key(&route) {
                                self.refresh(route);
                            }
                        }
                        // Home's Listen again and Library > Songs show it
                        // the next time they open (not under the user).
                        Edit::Feedback {
                            change: Change::Pin { .. },
                            ..
                        } => {
                            if self.route != Route::Home {
                                self.pages.remove(&Route::Home);
                            }
                        }
                        Edit::Feedback {
                            change: Change::SaveSong { .. },
                            ..
                        } => {
                            if self.route != Route::LibrarySongs {
                                self.pages.remove(&Route::LibrarySongs);
                            }
                        }
                        // Taken: nothing to go back to any more. Liked
                        // Music shows the change the next time it opens
                        // (not under the user while they look at it).
                        Edit::Rate { video_id, .. } => {
                            self.like_before.remove(&video_id);
                            if self.route != Route::Liked {
                                self.pages.remove(&Route::Liked);
                            }
                        }
                        _ => {}
                    }
                }
                Event::MoreResults {
                    route,
                    load,
                    items,
                    done,
                } => {
                    if self.page_loads.get(&route) != Some(&load) {
                        continue;
                    }
                    if let Some(Loadable::Ready(page)) = self.pages.get_mut(&route) {
                        page.extend_list(items);
                    }
                    // Asked for again when the list's new end comes into
                    // view, unless that was all.
                    if done {
                        self.more_results.insert(route, false);
                    } else {
                        self.more_results.remove(&route);
                    }
                }
                Event::MoreSections {
                    route,
                    load,
                    sections,
                    done,
                } => {
                    if self.page_loads.get(&route) != Some(&load) {
                        continue;
                    }
                    let new = self.new_home.as_mut().filter(|_| route == Route::Home);
                    match (self.pages.get_mut(&route), new) {
                        (Some(Loadable::Ready(page)), Some(new)) => {
                            join_shelves(page, sections.clone());
                            new.page.sections.extend(sections);
                        }
                        (Some(Loadable::Ready(page)), None) => page.sections.extend(sections),
                        _ => {}
                    }
                    if done {
                        self.more_results.insert(route, false);
                    } else {
                        self.more_results.remove(&route);
                    }
                }
                Event::MoreRows {
                    route,
                    load,
                    tracks,
                } => {
                    if self.page_loads.get(&route) != Some(&load) {
                        continue;
                    }
                    if route == Route::Liked {
                        self.read_likes(tracks.clone());
                    }
                    // A long list playing from its first songs gets the
                    // rest as they arrive: at its end, or, played in a
                    // random order (its Shuffle button, or shuffle on in
                    // the player bar), among the songs to come. With
                    // shuffle on they went to the end, in the list's own
                    // order: only the list's first batch was shuffled.
                    if route.playlist().is_some() && route.playlist() == self.queue.source {
                        let playable: Vec<Track> =
                            tracks.iter().filter(|t| t.playable).cloned().collect();
                        let playable = self.as_songs(playable);
                        let added = if self.settings.shuffle || self.queue.shuffled() {
                            self.queue.insert_shuffled(playable)
                        } else {
                            self.queue.append(playable)
                        };
                        if added > 0 {
                            self.queue_grew();
                        }
                    }
                    if let Some(Loadable::Ready(page)) = self.pages.get_mut(&route) {
                        add_rows(page, tracks);
                        if let Some(order) = self.playlist_sort.get(&route) {
                            order.apply(page);
                        }
                    }
                }
                Event::SongVideo(song, found) => self.song_video(song, found),
                Event::SongOf(video, found) => self.song_of(video, found),
                Event::AlbumSongs { route, load, songs } => self.album_songs(&route, load, songs),
                Event::Explicit(video_id) => self.note_explicit(&video_id),
                Event::Video { entry, result } => {
                    let Some(show) = self
                        .video
                        .as_mut()
                        .filter(|v| v.entry == entry && matches!(v.state, VideoState::Loading))
                    else {
                        continue;
                    };
                    show.state = match result {
                        Ok(Some(data)) => VideoState::Playing {
                            video: Box::new(ytfast_core::video::Video::start(data)),
                            shown: RefCell::new(None),
                        },
                        Ok(None) => VideoState::Demo,
                        Err(message) => {
                            log::warn!("the video did not load: {message}");
                            VideoState::Failed(message)
                        }
                    };
                }
                Event::Image(url, picture) => self.images.borrow_mut().arrived(url, picture),
                Event::ImageSkipped(url) => self.images.borrow_mut().skipped(&url),
                Event::Backdrop { url, look, image } => {
                    *self.store_backdrop.borrow_mut() = Some((url, look, image));
                }
            }
        }

        self.audio_status = self.audio.status();
        // A jump shown until the player gets there (or a minute passes).
        if let Some((entry, to, asked)) = self.seeking
            && (self.audio_status.entry != Some(entry)
                || (self.audio_status.position - to).abs() < 1.0
                || asked.elapsed() > Duration::from_secs(60))
        {
            self.seeking = None;
        }
        // Before an end: the song that ends may be the one moved on to.
        if let Some(moved) = self.audio.take_moved_on() {
            self.moved_on(moved);
        }
        if let Some(ended) = self.audio.take_ended()
            && self.playback.entry.as_ref().is_some_and(|e| e.id == ended)
        {
            self.playback.ending = radar::Ending::Finished;
            if self.settings.repeat == Repeat::One && !self.playback.clip {
                self.play_again();
            } else {
                self.next();
            }
        }
        if let Some(failure) = self.audio.take_failed()
            && let Some(entry) = self
                .playback
                .entry
                .clone()
                .filter(|e| e.id == failure.entry)
        {
            self.song_failed(&entry.track.title, failure.message, failure.song_only);
        }
        self.keep_ahead();
        // A playlist's form asked for on its card, once its page is here.
        self.edit_when_open();
    }

    // ---- Radar's station ----

    /// Radar's button: its station plays new songs, one after another,
    /// and what the listener does with each steers what comes next. With
    /// no Radar yet (or one made by an older YTFast), one is made first,
    /// and the station plays when it arrives.
    fn play_radar(&mut self) {
        let made = self
            .radar
            .as_ref()
            .filter(|r| r.version == radar::RADAR_VERSION);
        let Some(made) = made else {
            self.station_wanted = Some((self.queue.generation(), self.queue.lined_up()));
            self.make_radar();
            self.notify("Radar is finding songs for you\u{2026}");
            return;
        };
        let now = radar::now();
        let mut station = Station::new(made, &self.listening, &self.liked_music, now, now);
        let first = station.pick(&self.listening, STATION_AHEAD + 1);
        if first.is_empty() {
            self.notify(RADAR_NOTHING_NEW);
            return;
        }
        self.play_tracks(first, 0, None);
        self.queue.title = Some("Radar".into());
        self.run_station(station);
        self.playback.radar = self.radar_kind();
    }

    /// `station` fills the queue as it now is, until another takes its
    /// place.
    fn run_station(&mut self, station: Station) {
        self.stations += 1;
        self.station = Some(StationRun {
            station,
            generation: self.queue.generation(),
            number: self.stations,
        });
    }

    /// Why Radar's station plays the song playing, when it does.
    fn radar_kind(&self) -> Option<RadarKind> {
        let entry = self.playback.entry.as_ref()?;
        let run = self.station_playing()?;
        run.station.why(&entry.track.video_id).map(|(kind, _)| kind)
    }

    /// The line that says why Radar's station plays `track` ("One of your
    /// older likes"), while its queue is the one playing.
    pub fn radar_why(&self, track: &Track) -> Option<&str> {
        let run = self.station_playing()?;
        run.station.why(&track.video_id).map(|(_, words)| words)
    }

    /// The listener's numbers for "Your stats", over the period chosen:
    /// counted again only when the record changed, or a minute on.
    pub fn stats(&self) -> std::rc::Rc<ytfast_core::stats::Stats> {
        let now = radar::now();
        let log = self.listening.log();
        let key: StatsKey = (
            self.stats_period,
            log.len(),
            log.last().map_or(0, |p| p.at),
            self.listening.ratings().len(),
            self.listening.songs().len(),
            now / 60,
        );
        let mut counted = self.stats_counted.borrow_mut();
        if let Some((kept, stats)) = counted.as_ref()
            && *kept == key
        {
            return std::rc::Rc::clone(stats);
        }
        let stats = std::rc::Rc::new(ytfast_core::stats::stats(
            &self.listening,
            self.stats_period,
            now,
        ));
        *counted = Some((key, std::rc::Rc::clone(&stats)));
        stats
    }

    /// Radar's station, while its queue is the one playing.
    fn station_playing(&self) -> Option<&StationRun> {
        self.station
            .as_ref()
            .filter(|run| run.generation == self.queue.generation())
    }

    /// More of the station's songs at the end of the queue, as it runs
    /// out; and, when few are left, a radio to refill it.
    fn station_more(&mut self) {
        let generation = self.queue.generation();
        let Some(run) = self
            .station
            .as_mut()
            .filter(|run| run.generation == generation)
        else {
            return;
        };
        let picks = run.station.pick(&self.listening, STATION_AHEAD);
        let ask = run.station.wants_radio(&self.listening);
        let number = run.number;
        if let Some(video_id) = ask.clone() {
            self.backend.send(Request::StationRadio {
                station: number,
                video_id,
            });
        }
        if picks.is_empty() {
            if ask.is_none() && self.playback.state == PlayState::WaitingForMore {
                self.notify(RADAR_NOTHING_NEW);
            }
            return;
        }
        self.queue.append(picks);
        self.queue_grew();
    }

    /// The listener took a song the station played this way: the station
    /// leans toward it or away (asking for a liked song's radio), and
    /// chooses its songs still to come again, unless it was only heard to
    /// its end (that leans the station, and the songs to come stay: one
    /// made ready ahead is not let go of for so little).
    fn steer_station(&mut self, track: &Track, reaction: Reaction) {
        let generation = self.queue.generation();
        let Some(run) = self
            .station
            .as_mut()
            .filter(|run| run.generation == generation && run.station.owns(&track.video_id))
        else {
            return;
        };
        let known = run.station.only_known();
        let ask = run.station.react(track, reaction);
        let only_known = !known && run.station.only_known();
        let number = run.number;
        if let Some(video_id) = ask {
            self.backend.send(Request::StationRadio {
                station: number,
                video_id,
            });
        }
        if reaction != Reaction::Finished {
            self.choose_again();
        }
        // (Said only when there was one left that they know.)
        let next = self.queue.peek_next().map(|entry| &entry.track.video_id);
        if only_known
            && let Some(run) = self.station_playing()
            && let Some((kind, _)) = next.and_then(|id| run.station.why(id))
            && kind.is_known()
        {
            self.notify(RADAR_NOT_NOW);
        }
    }

    /// The station's songs still to come, chosen again (after it was
    /// steered, or a radio arrived): those it queued go back, and its best
    /// now take their places. Songs put in the queue by hand stay where
    /// they are.
    fn choose_again(&mut self) {
        let generation = self.queue.generation();
        let Some(run) = self
            .station
            .as_mut()
            .filter(|run| run.generation == generation)
        else {
            return;
        };
        let taken = self
            .queue
            .take_coming(|track| run.station.owns(&track.video_id));
        run.station.give_back(&taken);
        let picks = run.station.pick(&self.listening, STATION_AHEAD);
        self.queue.append(picks);
        self.queue_grew();
    }

    /// The radio of a song played in the station arrived: its new songs
    /// join the station, and may come next.
    fn station_radio(&mut self, number: u64, video_id: &str, result: Result<Vec<Track>, String>) {
        let tracks = match result {
            Ok(tracks) => tracks,
            Err(e) => {
                log::info!("Radar's station: a radio did not load: {e}");
                return;
            }
        };
        let seed = self.track_named(video_id);
        let generation = self.queue.generation();
        let Some(run) = self
            .station
            .as_mut()
            .filter(|run| run.generation == generation && run.number == number)
        else {
            return;
        };
        if run.station.add_radio(&seed, &tracks, &self.listening) > 0 {
            self.choose_again();
        }
    }

    /// More of Liked Music arrived for its page: noted for Radar, whose old
    /// songs come from it too. Only as YouTube orders it (newest first).
    fn read_likes(&mut self, more: Vec<Track>) {
        if self.demo || self.order_of(&Route::Liked).is_some() {
            return;
        }
        // (`None`: let go of since the loading began.)
        if let Some(reading) = &mut self.liked_reading {
            reading.extend(more);
            self.liked_changed |= self.liked_music.read(reading);
        }
    }

    // ---- Genres, for Radar ----

    /// A song's genre arrived (asked for, or with its lyrics): Radar
    /// keeps it. One for a song not noted yet (the song playing) waits
    /// until it is. One that could not be asked may be asked again.
    fn genre_arrived(&mut self, video_id: String, genre: Option<String>, settled: bool) {
        if !settled {
            self.genres_asked.remove(&video_id);
            return;
        }
        if self.note(|l| l.set_genre(&video_id, genre.clone())) {
            self.radar_line = self.listening.tastes(radar::now()).map(|t| t.line());
        } else if !self.listening.knows(&video_id) {
            if self.genres_waiting.len() >= 64 {
                self.genres_waiting.clear();
            }
            self.genres_waiting.insert(video_id, genre);
        }
    }

    /// Asks for the genre of a song just noted, once: heard long enough to
    /// count, and not known yet.
    fn want_genre(&mut self, track: &Track) {
        let id = &track.video_id;
        if let Some(genre) = self.genres_waiting.remove(id) {
            self.note(|l| l.set_genre(id, genre.clone()));
            return;
        }
        if self.listening.wants_genre(id) && self.genres_asked.insert(id.clone()) {
            self.backend.send(Request::Genre(track.clone()));
        }
    }

    fn prepared(
        &mut self,
        entry: u64,
        video_id: &str,
        result: Result<crate::backend::Ready, crate::backend::Failure>,
    ) {
        // An answer about a song no longer wanted, or a second one about the
        // song playing (it was asked for twice): it must not start again.
        // Nor may the music video's, asked for before its song was known,
        // pass for the song's: its sound would play under the song's name.
        let preparing = self.playback.state == PlayState::Preparing
            && self.playback.version.as_deref() == Some(video_id);
        let Some(current) = self
            .playback
            .entry
            .clone()
            .filter(|e| e.id == entry && preparing)
        else {
            return;
        };
        // The video mode was turned on or off while it got ready, or its
        // video or its song became known: the version now wanted instead.
        // (In the video mode, one still unknown takes what is ready; it
        // changes once known. Out of it, a music video waits for its song.)
        let changed = match self.version_of(&current.track) {
            Some(wanted) => self.playback.version.as_ref() != Some(&wanted),
            None => !self.video_mode,
        };
        if changed {
            let (from, paused) = (self.playback.start_at, self.playback.start_paused);
            self.start_from(current, from);
            self.playback.start_paused = paused;
            return;
        }
        match result {
            Ok(ready) => self.began(current, ready, true),
            Err(failure) => {
                self.song_failed(&current.track.title, failure.message, failure.song_only);
            }
        }
    }

    /// `current` (the playback's entry) plays, ready as `ready`: the player
    /// is given it (with `play`; a song that followed on plays already),
    /// and what comes with a song starting is done: its details, its play
    /// reported, the next song made ready.
    fn began(&mut self, current: Entry, ready: crate::backend::Ready, play: bool) {
        let own = self.playback.version.as_deref() == Some(current.track.video_id.as_str());
        // A video played as itself did so this once.
        self.play_as_video.remove(&current.track.video_id);
        // The player's answer names the song, for one started by its ID
        // alone (its cover comes with Up next).
        let info = &ready.info;
        let heard = Track {
            video_id: current.track.video_id.clone(),
            title: info.title.clone().unwrap_or_default(),
            artists: info
                .author
                .as_deref()
                .map(|a| a.trim_end_matches(" - Topic").to_string())
                .unwrap_or_default(),
            duration_seconds: info.length_seconds,
            kind: info.kind.clone(),
            ..Track::default()
        };
        // (Its video's answer names the video.)
        if own {
            self.fill_in(&heard);
        }
        let length = song_length(&ready, &current.track);
        self.playback.length = length;
        if play {
            self.audio.send(Command::Play {
                entry: current.id,
                data: std::sync::Arc::clone(&ready.data),
                gain: self.gain_of(&ready),
                length,
                from: self.playback.start_at,
                paused: self.playback.start_paused,
            });
        }
        self.backend
            .send(Request::Details(current.track.video_id.clone()));
        // Lyrics or Related that did not load last time it played (the
        // network, a slow answer) are asked for again.
        let video_id = &current.track.video_id;
        if matches!(
            self.lyrics.get(video_id),
            Some(crate::lyrics::State::Missing)
        ) {
            self.lyrics.remove(video_id);
        }
        if matches!(self.related.get(video_id), Some(Loadable::Failed(_))) {
            self.related.remove(video_id);
        }
        if matches!(
            self.translations.get(video_id),
            Some(crate::lyrics::Translation::Missing)
        ) {
            self.translations.remove(video_id);
        }
        let report = PlayReport::new(&ready.info);
        if let Some(url) = report.started(self.playback.start_at) {
            self.send_to_account(Request::Report(url));
        }
        self.playback.report = Some(report);
        self.playback.info = Some(ready.info);
        let quality = if ready.premium {
            format!("Premium audio: {}", ready.format)
        } else {
            ready.format
        };
        let way = if ready.direct { "fast way" } else { "yt-dlp" };
        self.playback.format = format!(
            "{quality}\nFound in {:.1} s ({way}), started {:.1} s later",
            ready.find_time.as_secs_f64(),
            ready.start_time.as_secs_f64()
        );
        log::info!("song ready: {}", self.playback.format.replace('\n', "; "));
        self.playback.state = PlayState::Playing;
        self.skipped_in_a_row = 0;
        // In the video mode, its picture.
        self.ask_for_picture();
        // Get the next song ready while this one plays.
        self.prepare_next();
        // With the queue on repeat, it plays again instead.
        if self.queue.own_remaining() <= 1 && self.settings.repeat != Repeat::All {
            self.ask_for_more();
        }
    }

    /// How loud `ready` plays: turned down as YouTube Music turns it, with
    /// Settings' "Even out loudness".
    fn gain_of(&self, ready: &crate::backend::Ready) -> f32 {
        if self.settings.even_loudness {
            ready.gain
        } else {
            1.0
        }
    }

    /// The next song is ready ahead: the player is given it, to follow the
    /// song playing with nothing between them, or fading into it
    /// (Settings' crossfade). Only while the song before it plays, and not
    /// once it was given.
    fn ready_ahead(&mut self, entry: u64, video_id: &str, ready: crate::backend::Ready) {
        let given = self
            .playback
            .ahead
            .as_ref()
            .is_some_and(|a| a.entry == entry && a.version == video_id);
        if given || !self.may_follow_on(entry) {
            return;
        }
        let Some(next) = self.queue.peek_next() else {
            return;
        };
        // Made ready as another version (the video mode changed since).
        if next.track.video_id != video_id {
            return;
        }
        let fade = self.fade_into(next);
        let length = song_length(&ready, &next.track);
        self.audio.send(Command::Next {
            entry,
            data: std::sync::Arc::clone(&ready.data),
            gain: self.gain_of(&ready),
            length,
            fade,
        });
        self.playback.ahead = Some(Ahead {
            entry,
            version: video_id.to_string(),
            ready,
            fade,
        });
    }

    /// Whether `entry` may follow the song playing on the player's own:
    /// it comes next in the queue, after a song that plays, and neither
    /// one song repeats nor the video mode is on (its picture starts with
    /// each song, the usual way).
    fn may_follow_on(&self, entry: u64) -> bool {
        let playing = self.playback.state == PlayState::Playing
            && self.playback.entry.as_ref().map(|e| e.id) == self.queue.current().map(|e| e.id);
        // (A clip begins past its song's start.)
        playing
            && !self.playback.clip
            && !self.video_mode
            && self.settings.repeat != Repeat::One
            && self.queue.peek_next().is_some_and(|next| next.id == entry)
    }

    /// How long the song playing fades into `next`, in seconds: Settings'
    /// crossfade, but none within one album (its songs are meant to run
    /// into each other, as a live album's do).
    fn fade_into(&self, next: &Entry) -> f64 {
        match &self.playback.entry {
            Some(current) if !same_album(&current.track, &next.track) => {
                f64::from(self.settings.crossfade.min(MOST_CROSSFADE))
            }
            _ => 0.0,
        }
    }

    /// The song given to the player to follow is let go once it no longer
    /// comes next (the queue changed, one song repeats, the video mode is
    /// on) or was given as another version (a music video whose song took
    /// its place), and given again when the crossfade it should have
    /// changed.
    fn keep_ahead(&mut self) {
        let Some(ahead) = &self.playback.ahead else {
            return;
        };
        let next = self
            .queue
            .peek_next()
            .filter(|next| self.version_of(&next.track).as_ref() == Some(&ahead.version));
        let Some(next) = next.filter(|_| self.may_follow_on(ahead.entry)) else {
            self.audio.send(Command::Unqueue);
            self.playback.ahead = None;
            return;
        };
        let fade = self.fade_into(next);
        if fade != ahead.fade {
            let length = song_length(&ahead.ready, &next.track);
            self.audio.send(Command::Next {
                entry: ahead.entry,
                data: std::sync::Arc::clone(&ahead.ready.data),
                gain: self.gain_of(&ahead.ready),
                length,
                fade,
            });
            if let Some(ahead) = &mut self.playback.ahead {
                ahead.fade = fade;
            }
        }
    }

    /// The song given to follow is heard: the queue moves on to it, as
    /// `next` does, but the player plays on (nothing to stop or start).
    fn moved_on(&mut self, entry: u64) {
        let ahead = self.playback.ahead.take();
        // (As the version now wanted: its song may have become known since
        // the player was given its video.)
        let wanted = self.queue.peek_next().is_some_and(|next| {
            next.id == entry
                && self.version_of(&next.track) == ahead.as_ref().map(|a| a.version.clone())
        });
        let Some(ahead) = ahead.filter(|ahead| ahead.entry == entry && wanted) else {
            // Let go of the moment it began (the queue changed then): what
            // the queue says comes next plays, the usual way.
            if self.playback.state == PlayState::Playing {
                self.next();
            }
            return;
        };
        // The song before played to its end (or faded out there).
        let end = self.playback.length;
        self.playback.ending = radar::Ending::Finished;
        self.finish_report_at(end);
        let Some(current) = self.queue.advance().cloned() else {
            return;
        };
        self.video = None;
        self.playback = Playback {
            entry: Some(current.clone()),
            state: PlayState::Preparing,
            asked_more_for: self.playback.asked_more_for.take(),
            version: Some(ahead.version),
            ..Playback::default()
        };
        self.playback.radar = self.radar_kind();
        self.began(current, ahead.ready, false);
    }

    /// A song could not be played. Only a problem with the song itself
    /// moves on to the next, and only a few songs in a row: something that
    /// hits every song (YouTube refusing, a broken yt-dlp, no network)
    /// stops and waits for Play, rather than running through the queue and
    /// asking YouTube for each song.
    fn song_failed(&mut self, title: &str, message: String, song_only: bool) {
        if song_only && self.skipped_in_a_row < MAX_SKIPS {
            self.skipped_in_a_row += 1;
            self.notify(format!("Skipped \"{title}\": {message}"));
            self.next();
            return;
        }
        let message = if song_only {
            format!(
                "{} songs in a row could not play. {message}",
                self.skipped_in_a_row + 1
            )
        } else {
            message
        };
        self.skipped_in_a_row = 0;
        // Play starts it again where it stopped (its download broke off
        // part way), or where it was to start: until 1.17.1, at its start.
        let stopped_at = self.stopped_at();
        self.finish_report();
        self.audio.send(Command::Stop);
        self.video = None;
        self.playback.start_at = stopped_at;
        self.playback.state = PlayState::Failed(message);
    }

    /// Where the song that cannot go on was: the player's place in it while
    /// it played, else where it was to start (it was still being got ready,
    /// or waited to start partway).
    fn stopped_at(&self) -> f64 {
        let playing = self.playback.entry.as_ref().map(|entry| entry.id);
        if self.playback.state == PlayState::Playing
            && playing.is_some()
            && self.audio_status.entry == playing
        {
            self.audio_status.position
        } else {
            self.playback.start_at
        }
    }

    fn more_arrived(
        &mut self,
        video_id: String,
        playlist_id: Option<String>,
        queue: u64,
        result: Result<(Vec<Track>, Option<String>), String>,
    ) {
        // Asked for a queue that has been replaced since.
        if queue != self.queue.generation() {
            return;
        }
        let tracks = match result {
            Ok((tracks, title)) => {
                // A radio is named by its first answer ("Yellow Mix").
                if self.queue.title.is_none() {
                    self.queue.title = title;
                }
                // Up next lists the song playing too, in full: a song
                // started by its ID alone gets its name and cover here.
                self.learn_pairs(&tracks);
                for track in &tracks {
                    self.fill_in(track);
                }
                tracks
            }
            Err(e) => {
                log::warn!("Up next for {video_id} failed: {e}");
                // Asked again the next time the queue runs out.
                self.playback.asked_more_for = None;
                if self.playback.state == PlayState::WaitingForMore {
                    self.notify("Could not get more songs to play.");
                }
                return;
            }
        };
        let came = tracks.len();
        let mut tracks = tracks;
        if self.settings.songs_first {
            if filled_by_youtube(playlist_id.as_deref()) {
                let episode = self
                    .queue
                    .entries()
                    .iter()
                    .any(|e| e.track.video_id == video_id && e.track.is_episode());
                if !episode && !self.video_mode {
                    tracks = youtube_picks(tracks);
                }
            } else if playlist_id == self.queue.source {
                // The playlist's own rows, from its first: those queued are
                // known by their places in it too, whatever version of the
                // song each names.
                tracks.retain(|t| {
                    t.set_video_id
                        .as_deref()
                        .is_none_or(|row| !self.queue.holds_row(row))
                });
            }
        }
        let left_out = tracks.len() < came;
        let tracks = self.as_songs(tracks);
        if self.queue.append(tracks) > 0 {
            self.queue_grew();
        } else if playlist_id.is_some() && self.settings.autoplay {
            // The playlist or album has played to its end: carry on with
            // songs like its last one, as autoplay does.
            if self.settings.songs_first {
                self.ask_for_radio(true);
            } else {
                self.backend.send(Request::UpNext {
                    video_id,
                    playlist_id: None,
                    queue,
                });
            }
        } else if left_out && self.playback.state == PlayState::WaitingForMore {
            self.notify("Could not get more songs to play.");
        }
    }

    /// One of the radio's chips chosen: shown chosen at once, and the
    /// radio's list tuned so asked for from the song playing (YouTube
    /// Music's `queueUpdateCommand`).
    fn tune_radio(&mut self, playlist_id: &str) {
        let generation = self.queue.generation();
        let Some(current) = self.queue.current() else {
            return;
        };
        // From the song, not its music video, whose radio is all videos.
        let video_id = match self.radio_seed(self.queue.current_index()) {
            Seed::From(id) => id,
            Seed::Asking(_) => current.track.video_id.clone(),
        };
        let Some((_, chips)) = self
            .radio_chips
            .as_mut()
            .filter(|(queue, _)| *queue == generation)
        else {
            return;
        };
        let Some(chip) = chips
            .iter()
            .find(|c| c.playlist_id == playlist_id && !c.selected)
            .cloned()
        else {
            return;
        };
        for c in chips.iter_mut() {
            c.selected = c.playlist_id == playlist_id;
        }
        self.tuning += 1;
        self.backend.send(Request::TuneRadio {
            video_id,
            playlist_id: chip.playlist_id,
            params: chip.params,
            queue: generation,
            ticket: self.tuning,
        });
    }

    /// A tuned radio's songs arrived: they take the place of the songs
    /// still to come (those lined up by hand stay; songs already in the
    /// queue are not added again), and more come from the tuned radio as
    /// they run out. A failure chooses the chip playing before again.
    fn radio_tuned(
        &mut self,
        queue: u64,
        ticket: u64,
        playlist_id: String,
        result: Result<Vec<Track>, String>,
    ) {
        if queue != self.queue.generation() || ticket != self.tuning {
            return;
        }
        match result {
            Ok(tracks) if !tracks.is_empty() => {
                self.learn_pairs(&tracks);
                for track in &tracks {
                    self.fill_in(track);
                }
                let tracks = if self.settings.songs_first && !self.video_mode {
                    youtube_picks(tracks)
                } else {
                    tracks
                };
                let tracks = self.as_songs(tracks);
                self.queue.take_coming(|_| true);
                self.queue.source = Some(playlist_id);
                self.playback.asked_more_for = None;
                self.queue.append(tracks);
                self.queue_grew();
            }
            failed => {
                if let Err(e) = failed {
                    log::warn!("tuning the radio failed: {e}");
                }
                let before = self.queue.source.clone();
                if let Some((_, chips)) = self.radio_chips.as_mut() {
                    let first = chips.first().map(|c| c.playlist_id.clone());
                    let chosen = before.or(first);
                    for c in chips.iter_mut() {
                        c.selected = Some(&c.playlist_id) == chosen.as_ref();
                    }
                }
                self.notify("Could not change the radio.");
            }
        }
    }

    /// A playlist's or album's songs arrived, to play or queue.
    fn playlist_arrived(
        &mut self,
        playlist_id: String,
        mode: QueueMode,
        ticket: u64,
        result: Result<Vec<Track>, String>,
    ) {
        // Something else was chosen to play while it loaded.
        if matches!(mode, QueueMode::Play | QueueMode::Shuffle)
            && self.wanted_playlist != Some(ticket)
        {
            return;
        }
        let result = result.map(|tracks| self.list_as_songs(&playlist_id, mode, tracks));
        match result {
            Ok(tracks) if !tracks.is_empty() => match mode {
                QueueMode::Play => self.play_tracks(tracks, 0, Some(playlist_id)),
                QueueMode::Shuffle => self.apply(Action::Shuffle {
                    tracks,
                    source: Some(playlist_id),
                    first: None,
                }),
                QueueMode::Next => {
                    let count = tracks.len();
                    self.queue.play_next_all(tracks);
                    self.notify(format!("{count} songs play next"));
                    self.queue_grew();
                }
                QueueMode::End => {
                    let count = tracks.len();
                    for track in tracks {
                        self.queue.add_to_end(track);
                    }
                    self.notify(format!("Added {count} songs to the queue"));
                    self.queue_grew();
                }
            },
            Ok(_) => self.notify("That playlist has no songs that can play."),
            Err(e) => self.notify(format!("Could not play that: {e}")),
        }
    }

    /// Asks for a playlist's or album's songs, to play or queue them.
    fn ask_for_playlist(&mut self, playlist_id: String, mode: QueueMode) {
        self.tickets += 1;
        if matches!(mode, QueueMode::Play | QueueMode::Shuffle) {
            self.wanted_playlist = Some(self.tickets);
        }
        self.backend.send(Request::PlaylistQueue {
            playlist_id,
            mode,
            ticket: self.tickets,
        });
    }

    // ---- Playing ----

    fn play_tracks(&mut self, tracks: Vec<Track>, start: usize, source: Option<String>) {
        // Songs YouTube no longer offers stay on their page but do not play.
        if tracks.get(start).is_some_and(|t| !t.playable) {
            self.notify(UNAVAILABLE);
            return;
        }
        let start = tracks.iter().take(start).filter(|t| t.playable).count();
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| t.playable).collect();
        // What the user chose last plays: not a playlist still loading.
        self.wanted_playlist = None;
        // A new queue asks again for songs that could not be asked for.
        self.play_as_video.clear();
        self.radio_waits = None;
        let tracks = self.as_songs(tracks);
        let title = self.list_title(source.as_deref());
        let kept = if self.settings.keep_queue {
            self.queue.coming_lined_up()
        } else {
            Vec::new()
        };
        if let Some(entry) = self.queue.replace(tracks, start, source).cloned() {
            self.queue.title = title;
            // Shuffle stays on from one queue to the next.
            if self.settings.shuffle {
                self.queue.shuffle_on();
            }
            self.queue.keep(kept);
            self.playback.asked_more_for = None;
            // Chosen anywhere but the queue: a song again, not its video.
            self.video_mode = false;
            self.start(entry);
        }
    }

    /// What a queue started now plays from, for Up next's "Playing from":
    /// the playlist `source`'s page when one is kept, else the open page's
    /// own title (an album's), unless the player page is in front of it.
    fn list_title(&self, source: Option<&str>) -> Option<String> {
        let title = |page: &Page| {
            page.header
                .as_ref()
                .map(|h| h.title.clone())
                .filter(|t| !t.is_empty())
        };
        if let Some(source) = source {
            return self.pages.iter().find_map(|(route, page)| match page {
                Loadable::Ready(page)
                    if route.playlist().as_deref() == Some(source)
                        || page.header.as_ref().and_then(|h| h.library_id.as_deref())
                            == Some(source) =>
                {
                    title(page)
                }
                _ => None,
            });
        }
        match self.pages.get(&self.route) {
            Some(Loadable::Ready(page)) if !self.now_playing => title(page),
            _ => None,
        }
    }

    /// Fills in what the queue's songs, and the one playing, lack from
    /// another answer about the same song (see [`crate::queue::fill_in`]).
    fn fill_in(&mut self, track: &Track) {
        let mut changed = self.queue.fill_in(track);
        if let Some(entry) = &mut self.playback.entry {
            changed |= crate::queue::fill_in(&mut entry.track, track);
        }
        if changed {
            self.script_fonts.want_for(&track.title);
            self.script_fonts.want_for(&track.artists);
        }
    }

    /// Starts preparing `entry`; it plays when ready.
    fn start(&mut self, entry: Entry) {
        self.start_from(entry, 0.0);
    }

    /// Starts preparing `entry` to play from `from` seconds, as the
    /// version the video mode wants; it plays when ready. In the video
    /// mode a song whose video is not known yet waits for its details; out
    /// of it, a music video waits to hear of its song, which plays in its
    /// place (Settings, "Songs instead of music videos").
    fn start_from(&mut self, entry: Entry, from: f64) {
        self.finish_report();
        // (A queue's last song begun again is another hearing.)
        let goes_on = (self.playback.noted || self.playback.goes_on)
            && !matches!(
                self.playback.state,
                PlayState::Idle | PlayState::WaitingForMore
            )
            && self
                .playback
                .entry
                .as_ref()
                .is_some_and(|e| e.id == entry.id);
        self.audio.send(Command::Stop);
        let (entry, from) = self.in_its_songs_place(entry, from);
        let version = self.version_of(&entry.track);
        match &version {
            Some(version) => self.backend.send(Request::Prepare {
                entry: entry.id,
                video_id: version.clone(),
                play: true,
            }),
            None => self.ask_what_plays(&entry.track.video_id),
        }
        self.video = self.video_mode.then(|| VideoShow {
            entry: entry.id,
            state: self.video_state(&entry.track),
        });
        self.playback = Playback {
            entry: Some(entry),
            state: PlayState::Preparing,
            asked_more_for: self.playback.asked_more_for.take(),
            version,
            start_at: from,
            listening_from: from,
            goes_on,
            clip: self.clips_play(),
            ..Playback::default()
        };
        self.playback.radar = self.radar_kind();
    }

    /// The video `track` shows in the video mode: itself for a video, else
    /// its music video, as Up next or its details said, with YouTube's map
    /// of the song in it. `Some(None)` when it has none, `None` while that
    /// is not known.
    pub fn pair_of(&self, track: &Track) -> Option<Option<VideoPair>> {
        let told = self.song_videos.get(&track.video_id);
        if track.is_video() {
            let video = track.video_id.clone();
            let segments = told
                .and_then(Option::as_ref)
                .filter(|pair| pair.video == video)
                .map(|pair| pair.segments.clone())
                .unwrap_or_default();
            return Some(Some(VideoPair { video, segments }));
        }
        if let Some(more) = &track.more
            && let Some(video) = &more.counterpart
        {
            // The map its details know, when its row came without one (an
            // album's).
            let segments = match told {
                Some(Some(pair)) if more.segments.is_empty() && pair.video == *video => {
                    &pair.segments
                }
                _ => &more.segments,
            };
            return Some(Some(VideoPair {
                video: video.clone(),
                segments: segments.clone(),
            }));
        }
        told.cloned()
    }

    /// The ID of the video `track` shows in the video mode (see
    /// [`App::pair_of`]).
    fn video_of(&self, track: &Track) -> Option<Option<String>> {
        self.pair_of(track).map(|pair| pair.map(|pair| pair.video))
    }

    /// Where the song playing should start as `to` (the other version),
    /// from `at` in the version playing: the same music, by YouTube's map
    /// of the song in its video (a video with an intro of its own starts
    /// the song later in it).
    fn moment_in(&self, entry: &Entry, at: f64, to: &str) -> f64 {
        let Some(Some(pair)) = self.pair_of(&entry.track) else {
            return at;
        };
        let song = entry.track.video_id.as_str();
        let from = self.playback.version.as_deref().unwrap_or(song);
        if from == song && to == pair.video {
            ytfast_core::read::song_to_video(&pair.segments, at)
        } else if from == pair.video && to == song {
            ytfast_core::read::video_to_song_or_next(&pair.segments, at)
        } else {
            at
        }
    }

    /// The song playing's map of its music in the version playing, when
    /// that is its music video (not the song itself).
    fn playing_video_map(&self) -> Option<Vec<ytfast_core::read::Segment>> {
        let entry = self.playback.entry.as_ref()?;
        let version = self.playback.version.as_deref()?;
        let pair = self.pair_of(&entry.track)??;
        (version != entry.track.video_id && version == pair.video).then_some(pair.segments)
    }

    /// Where the song playing is for its lyrics, which are timed to the
    /// song: while its music video plays, the video's moment as the song's
    /// (by YouTube's map); `None` in the video's own intro. In a scene of
    /// the video's own later on, and after the song, where the song
    /// stopped: the lyrics wait there, rather than going back to their top.
    pub fn lyrics_clock(&self) -> Option<f64> {
        // Carried on between the player's reports (ten a second), so words
        // light smoothly.
        let position = self.clock();
        match self.playing_video_map() {
            Some(map) => ytfast_core::read::video_to_song_so_far(&map, position),
            None => Some(position),
        }
    }

    /// The moment in what plays for `song` seconds of the song (a line of
    /// its lyrics chosen).
    pub fn lyrics_moment(&self, song: f64) -> f64 {
        match self.playing_video_map() {
            Some(map) => ytfast_core::read::song_to_video(&map, song),
            None => song,
        }
    }

    /// Whether the song playing has a video: `None` while that is not
    /// known (the Song and Video switch then offers it).
    pub fn has_video(&self) -> Option<bool> {
        let entry = self.playback.entry.as_ref()?;
        self.pair_of(&entry.track).map(|pair| pair.is_some())
    }

    /// What `track` plays as: itself (a music video as its song, with songs
    /// first on), or in the video mode its video (a song without one,
    /// itself). `None` while that is not known.
    fn version_of(&self, track: &Track) -> Option<String> {
        if !self.video_mode {
            if self.song_unknown(track) {
                return None;
            }
            let plays = self.song_for(track).unwrap_or(track);
            return Some(plays.video_id.clone());
        }
        match self.video_of(track) {
            Some(Some(video)) => Some(video),
            Some(None) => Some(track.video_id.clone()),
            None => None,
        }
    }

    /// What the player page shows for `track` in the video mode while it
    /// gets ready.
    fn video_state(&self, track: &Track) -> VideoState {
        match self.video_of(track) {
            Some(Some(_)) => VideoState::Coming,
            Some(None) => VideoState::Missing,
            None => VideoState::Finding,
        }
    }

    /// In the video mode, once the song plays as its video: the picture is
    /// asked for (a song without one keeps its cover).
    fn ask_for_picture(&mut self) {
        let Some(entry) = &self.playback.entry else {
            return;
        };
        let id = entry.id;
        let video = self.video_of(&entry.track);
        let playing = self.playback.state == PlayState::Playing;
        let version = self.playback.version.clone();
        let Some(show) = self.video.as_mut().filter(|v| v.entry == id) else {
            return;
        };
        if !matches!(show.state, VideoState::Finding | VideoState::Coming) {
            return;
        }
        match video {
            Some(Some(video)) if playing && version.as_ref() == Some(&video) => {
                show.state = VideoState::Loading;
                self.backend.send(Request::Video {
                    entry: id,
                    video_id: video,
                });
            }
            Some(Some(_)) => show.state = VideoState::Coming,
            Some(None) => show.state = VideoState::Missing,
            None => {}
        }
    }

    /// A song's details said what its video is (or did not load).
    fn song_video(&mut self, song: String, found: Result<Option<VideoPair>, String>) {
        let known = match found {
            Ok(video) => {
                if self.song_videos.len() >= MAX_SONG_VIDEOS {
                    self.song_videos.clear();
                }
                self.song_videos.insert(song.clone(), video);
                true
            }
            Err(e) => {
                log::info!("whether a song has a video is not known: {e}");
                false
            }
        };
        if !self.video_mode {
            return;
        }
        // The next song gets ready as its video.
        if known
            && self
                .queue
                .peek_next()
                .is_some_and(|next| next.track.video_id == song)
        {
            self.prepare_next();
        }
        let Some(entry) = self
            .playback
            .entry
            .clone()
            .filter(|e| e.track.video_id == song)
        else {
            return;
        };
        let waiting = self.playback.version.is_none();
        match (&self.playback.state, self.version_of(&entry.track)) {
            // It waited to know: it plays now, as its video if it has one.
            (PlayState::Preparing, Some(_)) if waiting => {
                let from = self.playback.start_at;
                self.start_from(entry, from);
            }
            // Its details did not load: it plays as itself.
            (PlayState::Preparing, None) if waiting => {
                let version = entry.track.video_id.clone();
                self.backend.send(Request::Prepare {
                    entry: entry.id,
                    video_id: version.clone(),
                    play: true,
                });
                self.playback.version = Some(version);
                if let Some(show) = &mut self.video {
                    show.state = VideoState::Failed("This song's video could not be found.".into());
                }
            }
            // Playing as itself, and it has a video: the video plays on
            // from here.
            (PlayState::Playing, Some(wanted))
                if self.playback.version.as_ref() != Some(&wanted) =>
            {
                let at = self.moment_in(&entry, self.clock(), &wanted);
                self.start_from(entry, at);
            }
            // (While it gets ready, `prepared` changes the version.)
            _ => self.ask_for_picture(),
        }
    }

    /// The Song and Video switch.
    fn set_video_mode(&mut self, on: bool) {
        if on == self.video_mode {
            return;
        }
        self.video_mode = on;
        let Some(mut entry) = self.playback.entry.clone() else {
            return;
        };
        // Back to songs: a music video plays on as its song, when known.
        if !on && let Some(song) = self.song_for(&entry.track) {
            entry.track = entry.track.as_song(song);
            self.queue.put(&entry);
        }
        let wanted = self.version_of(&entry.track);
        match self.playback.state {
            // The other version plays on from the same music.
            PlayState::Playing
                if wanted
                    .as_ref()
                    .is_some_and(|w| self.playback.version.as_ref() != Some(w)) =>
            {
                let to = wanted.as_deref().unwrap_or_default();
                let at = self.moment_in(&entry, self.clock(), to);
                // Paused, the other version waits there, paused too.
                let paused = self.audio_status.paused;
                self.start_from(entry, at);
                self.playback.start_paused = paused;
            }
            // The same sound (a video plays its own): only the picture
            // comes or goes. Whether a song has a video is asked when it
            // is not known (its details are kept, so this costs nothing
            // when they have loaded).
            PlayState::Playing => {
                self.video = on.then(|| VideoShow {
                    entry: entry.id,
                    state: self.video_state(&entry.track),
                });
                if on && wanted.is_none() {
                    self.backend
                        .send(Request::Details(entry.track.video_id.clone()));
                }
                self.ask_for_picture();
            }
            // Waiting to hear about its video: as itself, at once.
            PlayState::Preparing if self.playback.version.is_none() => {
                let (from, paused) = (self.playback.start_at, self.playback.start_paused);
                self.start_from(entry, from);
                self.playback.start_paused = paused;
            }
            // Getting ready: `prepared` changes the version once it is.
            PlayState::Preparing => {
                self.video = on.then(|| VideoShow {
                    entry: entry.id,
                    state: self.video_state(&entry.track),
                });
            }
            _ => self.video = None,
        }
        self.prepare_next();
    }

    /// Where the song playing is, in seconds, finer than the player's
    /// reports: for the video's pictures, and where the other version
    /// plays from when the video mode changes.
    pub fn clock(&self) -> f64 {
        let Some(entry) = &self.playback.entry else {
            return 0.0;
        };
        match self.seeking {
            Some((seeking, to, _)) if seeking == entry.id => to,
            _ if self.audio_status.entry == Some(entry.id) => self.audio_status.clock(),
            _ => self.playback.start_at,
        }
    }

    /// Reports how long the current song was listened to.
    fn finish_report(&mut self) {
        let at = self.audio_status.position;
        self.finish_report_at(at);
    }

    /// Reports how long the current song was listened to, up to `at`
    /// seconds into it.
    fn finish_report_at(&mut self, at: f64) {
        if let Some(url) = self.listened_report_at(at) {
            self.send_to_account(Request::Report(url));
        }
    }

    /// The report of how long the current song was listened to (its
    /// stretches, see [`Playback::listened`]), once.
    fn listened_report(&mut self) -> Option<String> {
        let at = self.audio_status.position;
        self.listened_report_at(at)
    }

    /// [`App::listened_report`], the last stretch ending at `at`.
    fn listened_report_at(&mut self, at: f64) -> Option<String> {
        let report = self.playback.report.take()?;
        // YouTube lists a clip that played, however short.
        if self.playback.clip
            && let Some(entry) = &self.playback.entry
        {
            let (track, now) = (entry.track.clone(), radar::now());
            self.note(|l| l.clip_heard(&track, now));
        }
        let mut stretches = std::mem::take(&mut self.playback.listened);
        if at > self.playback.listening_from || stretches.is_empty() {
            stretches.push((self.playback.listening_from, at));
        }
        self.note_play(&stretches);
        report.listened_to(&stretches)
    }

    /// The song `video_id` as the window knows it (playing, queued, or on a
    /// page kept), for its artist; only its ID when it is nowhere.
    fn track_named(&self, video_id: &str) -> Track {
        let playing = self.playback.entry.as_ref().map(|e| &e.track);
        let queued = self.queue.entries().iter().map(|e| &e.track);
        let on_pages = self.pages.values().filter_map(|page| match page {
            Loadable::Ready(page) => Some(page),
            _ => None,
        });
        playing
            .into_iter()
            .chain(queued)
            .find(|t| t.video_id == video_id)
            .cloned()
            .or_else(|| {
                on_pages
                    .flat_map(Page::tracks)
                    .find(|t| t.video_id == video_id)
            })
            .unwrap_or_else(|| Track {
                video_id: video_id.to_string(),
                ..Track::default()
            })
    }

    /// Radar notes how the song playing went: how long it was heard (its
    /// `stretches`), and how it stopped ([`Playback::ending`]).
    fn note_play(&mut self, stretches: &[(f64, f64)]) {
        let ending = std::mem::take(&mut self.playback.ending);
        let Some(entry) = self.playback.entry.as_ref().filter(|_| !self.playback.clip) else {
            return;
        };
        let heard: f64 = stretches
            .iter()
            .map(|(from, to)| (to - from).max(0.0))
            .sum();
        let track = entry.track.clone();
        let (length, now) = (self.playback.length, radar::now());
        let (kind, goes_on) = (self.playback.radar, self.playback.goes_on);
        let run = self.station.as_ref().filter(|_| kind.is_some());
        let genre = run.and_then(|run| run.station.genre_of(&track.video_id));
        let genre = genre.map(String::from);
        let outcome = self.note(|listening| {
            let outcome = match kind {
                _ if goes_on && listening.met().contains_key(&track.video_id) => {
                    listening.played_on(&track, heard, length, ending, now)
                }
                Some(kind) => listening.played_by_radar(&track, kind, heard, length, ending, now),
                None => listening.played(&track, heard, length, ending, now),
            };
            listening.met_for(&track.video_id, genre.clone());
            outcome
        });
        let listening = &self.listening;
        // Liked as it played for the first time: in "Your finds" now. (Not
        // where that would move the page's other rows, unasked: a row of
        // more than a column keeps its height.)
        let looking = self.route == Route::Radar && !self.now_playing;
        let found = self.playback.radar.is_some_and(|kind| !kind.is_known())
            && listening
                .songs()
                .get(&track.video_id)
                .and_then(|s| s.rating)
                == Some(ytfast_core::read::Rating::Like);
        if found && (!looking || listening.finds().len() > 5) {
            self.show_radar_again();
        }
        self.playback.noted |= outcome.is_some();
        self.listening_changed = true;
        if outcome == Some(radar::Outcome::Finished) || heard >= GENRE_AFTER {
            self.want_genre(&track);
        }
        // Heard to its end in Radar's station: it leans that way. (An
        // early skip steered it already, as Next was pressed.)
        if outcome == Some(radar::Outcome::Finished) {
            self.steer_station(&track, Reaction::Finished);
        }
    }

    /// Radar's record written to its file, when it changed: at most every
    /// [`HEADLESS_SAVE`], and at once as YTFast quits (`now`).
    fn save_listening(&mut self, now: bool) {
        let recent = self
            .listening_written
            .is_some_and(|at| at.elapsed() < HEADLESS_SAVE);
        if !(self.listening_changed || self.liked_changed) || (recent && !now) {
            return;
        }
        if let Some(files) = &self.radar_files {
            if self.listening_changed {
                files.save_listening(self.own_record());
                files.save_others(self.others());
            }
            if self.liked_changed {
                files.save_likes(&self.liked_music);
            }
        }
        self.listening_changed = false;
        self.liked_changed = false;
        self.listening_written = Some(Instant::now());
    }

    /// Jumps to `to` seconds in the song playing: the stretch listened to
    /// so far ends here, and the seek line shows `to` until the player gets
    /// there.
    fn jump(&mut self, to: f64) {
        let at = self.audio_status.position;
        if at > self.playback.listening_from {
            let from = self.playback.listening_from;
            self.playback.listened.push((from, at));
        }
        self.playback.listening_from = to;
        if let Some(entry) = &self.playback.entry {
            self.seeking = Some((entry.id, to, Instant::now()));
        }
        self.audio.send(Command::Seek(to));
    }

    fn next(&mut self) {
        // A clip's end, or Next on the keyboard: nothing said of it.
        if self.clips_play() {
            self.tune_say(None);
            return;
        }
        match self.queue.advance().cloned() {
            Some(entry) => self.start(entry),
            // A queue of one song, on repeat, that played: no need to fetch
            // it again. (One that could not play is fetched again below.)
            None if self.settings.repeat == Repeat::All
                && self.queue.entries().len() == 1
                && self.playback.state == PlayState::Playing =>
            {
                self.play_again();
            }
            None if self.settings.repeat == Repeat::All => {
                let first = self.queue.entries().first().map(|e| e.id);
                if let Some(entry) = first.and_then(|id| self.queue.jump(id)).cloned() {
                    self.start(entry);
                }
            }
            None => {
                self.finish_report();
                self.audio.send(Command::Stop);
                self.video = None;
                self.playback.state = PlayState::WaitingForMore;
                self.ask_for_more();
            }
        }
    }

    /// Plays the current song again from the start, as a new play.
    fn play_again(&mut self) {
        self.finish_report();
        self.playback.noted = false;
        self.playback.goes_on = false;
        self.playback.listened.clear();
        self.playback.listening_from = 0.0;
        if let Some(info) = &self.playback.info {
            let report = PlayReport::new(info);
            if let Some(url) = report.started(0.0) {
                self.send_to_account(Request::Report(url));
            }
            self.playback.report = Some(report);
        }
        self.audio.send(Command::Seek(0.0));
    }

    /// Gets the next song ready ahead, after the queue changed: in the
    /// video mode as its video, once its details say what that is.
    fn prepare_next(&mut self) {
        if self.playback.state == PlayState::Playing
            && let Some(next) = self.queue.peek_next()
        {
            match self.version_of(&next.track) {
                Some(version) => self.backend.send(Request::Prepare {
                    entry: next.id,
                    video_id: version,
                    play: false,
                }),
                // `App::song_video` or `App::song_of` gets it ready once
                // that has come.
                None => {
                    let video_id = next.track.video_id.clone();
                    self.ask_what_plays(&video_id);
                }
            }
        }
    }

    fn previous(&mut self) {
        if self.clips_play() {
            if self.playback.clip {
                self.jump(self.playback.start_at);
            }
            return;
        }
        if self.audio_status.position > 3.0 {
            self.jump(0.0);
            return;
        }
        let current = self.queue.current().map(|e| e.id);
        match self.queue.back().cloned() {
            // The first song: back to its start (not fetched again).
            Some(entry) if Some(entry.id) == current => self.jump(0.0),
            Some(entry) => self.start(entry),
            None => {}
        }
    }

    /// Asks for what plays after the last song in the queue, once per song.
    /// Without autoplay, only a playlist's or album's own songs follow.
    fn ask_for_more(&mut self) {
        // (Nothing follows the clips Radar is tuned by.)
        if self.clips_play() {
            return;
        }
        // Radar's station chooses its own.
        if self.station_playing().is_some() {
            self.station_more();
            return;
        }
        if !self.settings.autoplay && self.queue.source.is_none() {
            return;
        }
        let Some(last) = self.queue.last_own() else {
            return;
        };
        let video_id = last.track.video_id.clone();
        if self.playback.asked_more_for.as_deref() == Some(video_id.as_str()) {
            return;
        }
        if self.settings.songs_first && !self.video_mode && !self.radio_of_a_song() {
            return;
        }
        if self.queue.source.is_none() {
            self.ask_for_radio(false);
            return;
        }
        self.playback.asked_more_for = Some(video_id.clone());
        self.backend.send(Request::UpNext {
            video_id,
            playlist_id: self.queue.source.clone(),
            queue: self.queue.generation(),
        });
    }

    /// Asks for songs like the queue's own last one: its radio. A music
    /// video's radio is all videos, so with songs first on it is asked from
    /// the video's song; while that is not known, the radio waits for it
    /// ([`App::song_of`]). `after_list`: see [`RadioWait`].
    fn ask_for_radio(&mut self, after_list: bool) {
        let last = self.queue.last_own();
        let place = last.and_then(|last| self.queue.entries().iter().position(|e| e.id == last.id));
        match self.radio_seed(place) {
            Seed::From(video_id) => {
                self.playback.asked_more_for = last.map(|last| last.track.video_id.clone());
                self.backend.send(Request::UpNext {
                    video_id,
                    playlist_id: None,
                    queue: self.queue.generation(),
                });
            }
            Seed::Asking(video_id) => {
                self.radio_waits = Some(RadioWait {
                    queue: self.queue.generation(),
                    video_id: video_id.clone(),
                    after_list,
                });
                self.ask_what_plays(&video_id);
            }
        }
    }

    /// The queue's own source, when it is the radio of one music video
    /// (`RDAMVM` and its ID, as a video's card names it), becomes the radio
    /// of the video's song. False while that song is not known: asked for,
    /// and [`App::song_of`] asks for more once it is.
    fn radio_of_a_song(&mut self) -> bool {
        let Some(video_id) = self
            .queue
            .source
            .as_deref()
            .and_then(|source| source.strip_prefix("RDAMVM"))
            .map(str::to_string)
        else {
            return true;
        };
        if let Some(Some(song)) = self.songs_of.get(&video_id) {
            self.queue.source = Some(format!("RDAMVM{}", song.video_id));
            return true;
        }
        let asking = self
            .queue
            .entries()
            .iter()
            .any(|e| e.track.video_id == video_id && self.song_unknown(&e.track));
        if asking {
            self.radio_waits = Some(RadioWait {
                queue: self.queue.generation(),
                video_id: video_id.clone(),
                after_list: false,
            });
            self.ask_what_plays(&video_id);
        }
        !asking
    }

    /// What a radio like the queue's song at `place` is asked from: the
    /// song itself; with songs first on, a music video's song, and for a
    /// video that has none, the nearest song before it (a video's radio is
    /// all videos).
    fn radio_seed(&self, place: Option<usize>) -> Seed {
        let entries = self.queue.entries();
        let Some(track) = place.and_then(|i| entries.get(i)).map(|e| &e.track) else {
            return Seed::From(String::new());
        };
        let itself = Seed::From(track.video_id.clone());
        if !self.settings.songs_first || self.video_mode {
            return itself;
        }
        if self.song_unknown(track) {
            return Seed::Asking(track.video_id.clone());
        }
        if let Some(song) = self.song_for(track) {
            return Seed::From(song.video_id.clone());
        }
        let no_song = track.is_video()
            && !track.is_episode()
            && !self.play_as_video.contains(&track.video_id);
        if !no_song {
            return itself;
        }
        entries[..place.unwrap_or(0)]
            .iter()
            .rev()
            .find(|e| e.track.kind == TrackKind::Song)
            .map_or(itself, |e| Seed::From(e.track.video_id.clone()))
    }

    // ---- Songs, not their music videos ----

    /// The song that plays in the place of `track`, a music video whose
    /// song is known (with songs first on, `Settings::songs_first`).
    fn song_for(&self, track: &Track) -> Option<&Track> {
        if !self.settings.songs_first || self.play_as_video.contains(&track.video_id) {
            return None;
        }
        self.songs_of.get(&track.video_id)?.as_ref()
    }

    /// Whether `track` is a music video that may have a song not heard of
    /// yet: it is asked for before the video plays. Never in the video
    /// mode, which plays the video.
    fn song_unknown(&self, track: &Track) -> bool {
        self.settings.songs_first
            && !self.video_mode
            && (track.may_have_song() || self.started_by_id.as_deref() == Some(&track.video_id))
            && !self.play_as_video.contains(&track.video_id)
            && !self.songs_of.contains_key(&track.video_id)
    }

    /// `tracks` with each music video whose song is known as that song.
    fn as_songs(&self, tracks: Vec<Track>) -> Vec<Track> {
        tracks.into_iter().map(|t| self.as_song(t)).collect()
    }

    /// `track`, or its song when it is a music video whose song is known.
    fn as_song(&self, track: Track) -> Track {
        match self.song_for(&track) {
            Some(song) => track.as_song(song),
            None => track,
        }
    }

    /// The songs of a playlist to play or queue, as the queue takes them: a
    /// list YouTube fills keeps its songs only (unless it has none, or the
    /// video mode stays on).
    fn list_as_songs(
        &mut self,
        playlist_id: &str,
        mode: QueueMode,
        tracks: Vec<Track>,
    ) -> Vec<Track> {
        if !self.settings.songs_first {
            return tracks;
        }
        self.learn_pairs(&tracks);
        let as_songs = matches!(mode, QueueMode::Play | QueueMode::Shuffle) || !self.video_mode;
        let tracks = if as_songs && filled_by_youtube(Some(playlist_id)) {
            let songs = youtube_picks(tracks.clone());
            if songs.is_empty() { tracks } else { songs }
        } else {
            tracks
        };
        self.as_songs(tracks)
    }

    /// Asks what the song `video_id` plays as: in the video mode its video,
    /// else, for a music video, its song. Once, while it is on its way.
    fn ask_what_plays(&mut self, video_id: &str) {
        if self.video_mode {
            self.backend.send(Request::Details(video_id.to_string()));
        } else if self.songs_asked.insert(video_id.to_string()) {
            self.backend.send(Request::SongOf(video_id.to_string()));
        }
    }

    /// `entry` as it is to start from `from` seconds: a music video whose
    /// song is known as the song, there and in the queue, from the same
    /// music. Where a moment of the video is in the song is known only by
    /// YouTube's map: without it, the video plays on this once.
    fn in_its_songs_place(&mut self, mut entry: Entry, from: f64) -> (Entry, f64) {
        if self.video_mode {
            return (entry, from);
        }
        let Some(song) = self.song_for(&entry.track) else {
            return (entry, from);
        };
        let song = entry.track.as_song(song);
        let video = entry.track.video_id.clone();
        // From where in the song, when the video is left partway.
        let of_video = self.playback.version.as_deref().is_none_or(|v| v == video);
        let map = match self.pair_of(&song) {
            Some(Some(pair)) if pair.video == video => pair.segments,
            _ => Vec::new(),
        };
        let from = if from <= 0.0 || !of_video {
            from
        } else if map.is_empty() {
            self.play_as_video.insert(video);
            return (entry, from);
        } else {
            ytfast_core::read::video_to_song_or_next(&map, from)
        };
        entry.track = song;
        self.queue.put(&entry);
        (entry, from)
    }

    /// The song of the music video `video` (`None`: it has none), kept, and
    /// put in the video's place in the queue; but not in the place of the
    /// one playing, which changes only when it next starts.
    fn learn_song(&mut self, video: String, song: Option<Track>) {
        if self.songs_of.len() >= MAX_SONG_VIDEOS && !self.songs_of.contains_key(&video) {
            self.songs_of.clear();
        }
        let known = song.is_some();
        // "None" from its own details takes nothing back that its album's
        // playlist said.
        if known || !matches!(self.songs_of.get(&video), Some(Some(_))) {
            self.songs_of.insert(video, song);
        }
        if known && self.settings.songs_first {
            self.queue_as_songs();
        }
    }

    /// The queue's music videos whose songs are known, but the one playing,
    /// as those songs.
    fn queue_as_songs(&mut self) {
        let playing = self.playback.entry.as_ref().map(|e| e.id);
        let mut queue = std::mem::take(&mut self.queue);
        queue.exchange(playing, |track| {
            self.song_for(track).map(|song| track.as_song(song))
        });
        self.queue = queue;
    }

    /// Up next's rows name the songs of the videos they are paired with.
    fn learn_pairs(&mut self, tracks: &[Track]) {
        if !self.settings.songs_first {
            return;
        }
        let mut found = false;
        for track in tracks {
            let Some(video) = track.more.as_ref().and_then(|m| m.counterpart.clone()) else {
                continue;
            };
            // (A full store takes no more: these only save asking.)
            if track.kind == TrackKind::Song && self.songs_of.len() < MAX_SONG_VIDEOS {
                self.songs_of.insert(video, Some(track.clone()));
                found = true;
            }
        }
        if found {
            let next = |app: &Self| app.queue.peek_next().map(|e| e.track.video_id.clone());
            let before = next(self);
            self.queue_as_songs();
            // One started by its ID alone, still getting ready.
            self.start_as_song();
            if next(self) != before {
                self.prepare_next();
            }
        }
    }

    /// The song being got ready turns out to be another version (a music
    /// video whose song is now known, or known to have none): that one is
    /// got ready, from the same place, and paused if it was to be.
    fn start_as_song(&mut self) {
        let Some(entry) = self.playback.entry.clone() else {
            return;
        };
        let wanted = self.version_of(&entry.track);
        if self.video_mode
            || self.playback.state != PlayState::Preparing
            || wanted.is_none()
            || wanted == self.playback.version
        {
            return;
        }
        let (from, paused) = (self.playback.start_at, self.playback.start_paused);
        self.start_from(entry, from);
        self.playback.start_paused = paused;
    }

    /// The song of a music video, asked for as it was about to play (or in
    /// its details as it played): what waited for it goes on.
    fn song_of(&mut self, video: String, found: Result<Option<Track>, String>) {
        self.songs_asked.remove(&video);
        let comes_next = self
            .queue
            .peek_next()
            .is_some_and(|next| next.track.video_id == video);
        match found {
            Ok(song) => self.learn_song(video.clone(), song),
            Err(e) => {
                log::info!("a music video's song is not known: {e}");
                self.play_as_video.insert(video.clone());
            }
        }
        self.start_as_song();
        if comes_next {
            self.prepare_next();
        }
        if let Some(wait) = self.radio_waits.take_if(|wait| wait.video_id == video)
            && wait.queue == self.queue.generation()
        {
            if wait.after_list {
                self.ask_for_radio(true);
            } else {
                self.ask_for_more();
            }
        }
    }

    /// The songs of an album whose page came with music videos: they take
    /// the videos' places on the page, among the ticked rows and in the
    /// queue.
    fn album_songs(&mut self, route: &Route, load: u64, songs: Vec<(String, Track)>) {
        if self.page_loads.get(route) != Some(&load) || !self.settings.songs_first {
            return;
        }
        let song = |track: &Track| {
            songs.iter().find_map(|(video, song)| {
                (*video == track.video_id && song.set_video_id == track.set_video_id)
                    .then(|| song.clone())
            })
        };
        if let Some(Loadable::Ready(page)) = self.pages.get_mut(route) {
            for item in page.sections.iter_mut().flat_map(|s| &mut s.items) {
                if let Item::Track(track) = item
                    && let Some(song) = song(track)
                {
                    *track = song;
                }
            }
        }
        for track in &mut self.selected {
            if let Some(song) = song(track) {
                *track = song;
            }
        }
        for (video, song) in songs {
            self.learn_song(video, Some(song));
        }
        self.start_as_song();
        self.prepare_next();
    }

    /// Whether `track` is the song playing, for the mark in its row: also
    /// where a page names it by its music video.
    pub fn plays_row(&self, track: &Track) -> bool {
        let Some(playing) = self.playback.entry.as_ref().map(|e| &e.track) else {
            return false;
        };
        if !self.settings.songs_first {
            return playing.video_id == track.video_id;
        }
        playing.same_song(track)
            || self
                .song_for(track)
                .is_some_and(|song| song.video_id == playing.video_id)
    }

    // ---- The explicit mark ----

    /// Whether `track` is explicit: as its row says, or as any other answer
    /// about the same song (or its other version) said in this run.
    pub fn explicit(&self, track: &Track) -> bool {
        track.explicit() || self.explicit_id(&track.video_id)
    }

    /// [`App::explicit`] for a song known by its ID alone.
    pub fn explicit_id(&self, video_id: &str) -> bool {
        self.explicit.contains(video_id)
    }

    fn note_explicit(&mut self, video_id: &str) {
        if self.explicit.len() < MAX_EXPLICIT && !self.explicit.contains(video_id) {
            self.explicit.insert(video_id.to_string());
        }
    }

    /// Notes which songs an answer marks explicit. The mark is a song's
    /// own, by its ID: a clean edition of the same name has another.
    fn learn_explicit(&mut self, event: &Event) {
        let mut marked: Vec<String> = Vec::new();
        let mut note = |track: &Track| {
            if track.explicit() {
                marked.push(track.video_id.clone());
                marked.extend(track.more.as_ref().and_then(|m| m.counterpart.clone()));
            }
        };
        let item = |item: &Item, note: &mut dyn FnMut(&Track)| match item {
            Item::Track(track) => note(track),
            Item::Card(card) if card.look.explicit => {
                if let Some(track) = card.song() {
                    note(&track);
                }
            }
            Item::Card(_) => {}
        };
        match event {
            Event::Page(_, _, Ok(page)) | Event::Related(_, Ok(page)) => page
                .sections
                .iter()
                .flat_map(|s| &s.items)
                .for_each(|i| item(i, &mut note)),
            Event::MoreSections { sections, .. } => sections
                .iter()
                .flat_map(|s| &s.items)
                .for_each(|i| item(i, &mut note)),
            Event::MoreResults { items, .. } => items.iter().for_each(|i| item(i, &mut note)),
            Event::Suggestions(_, found) => found.items.iter().for_each(|i| item(i, &mut note)),
            Event::MoreRows { tracks, .. }
            | Event::UpNext {
                result: Ok((tracks, _)),
                ..
            }
            | Event::RadioTuned {
                result: Ok(tracks), ..
            }
            | Event::PlaylistQueue {
                result: Ok(tracks), ..
            }
            | Event::StationRadio {
                result: Ok(tracks), ..
            } => tracks.iter().for_each(&mut note),
            Event::AlbumSongs { songs, .. } => songs.iter().for_each(|(_, song)| note(song)),
            Event::SongOf(_, Ok(Some(song))) => note(song),
            _ => {}
        }
        for video_id in marked {
            self.note_explicit(&video_id);
        }
    }

    /// After songs were put in the queue: play them if nothing is playing,
    /// and get the next one ready.
    fn queue_grew(&mut self) {
        match self.playback.state {
            PlayState::Idle => {
                if let Some(entry) = self.queue.current().cloned() {
                    self.start(entry);
                }
            }
            PlayState::WaitingForMore => self.next(),
            _ => self.prepare_next(),
        }
    }

    fn toggle_pause(&mut self) {
        match self.playback.state {
            PlayState::Playing if self.audio_status.paused => self.audio.send(Command::Resume),
            PlayState::Playing => self.audio.send(Command::Pause),
            // Getting ready to start paused (the switch moved while
            // paused): Play starts it playing.
            PlayState::Preparing if self.playback.start_paused => {
                self.playback.start_paused = false;
            }
            // (A clip's cover is a button named Pause from the first.)
            PlayState::Preparing if self.playback.clip => self.playback.start_paused = true,
            // A song that could not go on, and the song from where YTFast
            // was last closed: each starts where it was.
            PlayState::Failed(_) | PlayState::LeftOff => {
                if let Some(entry) = self.playback.entry.clone() {
                    // Its song is asked for again, if that failed.
                    self.play_as_video.remove(&entry.track.video_id);
                    let at = self.playback.start_at;
                    self.start_from(entry, at);
                }
            }
            // The queue ran out and nothing more came: Play starts its last
            // song again.
            PlayState::WaitingForMore => {
                if let Some(entry) = self.queue.current().cloned() {
                    self.start(entry);
                }
            }
            _ => {}
        }
    }

    // ---- Pages ----

    pub fn load(&mut self, route: Route) {
        self.touch(&route);
        self.pages.insert(route.clone(), Loadable::Loading);
        self.ask_for_page(route);
        self.trim_pages();
    }

    /// Loads a page again, as YouTube now has it, while what it showed
    /// stays on screen until the new one arrives (no spinner under the
    /// user, and menus built from it keep working).
    fn refresh(&mut self, route: Route) {
        if matches!(self.pages.get(&route), Some(Loadable::Ready(_))) {
            self.ask_for_page(route);
        } else {
            self.load(route);
        }
    }

    /// Asks for a page, as a new loading of it: answers for older ones are
    /// dropped.
    fn ask_for_page(&mut self, route: Route) {
        // Radar's is made, not loaded.
        if route == Route::Radar {
            self.make_radar();
            return;
        }
        self.loads += 1;
        self.page_loads.insert(route.clone(), self.loads);
        self.pages_asked.insert(route.clone());
        // A fresh loading has its own next results.
        self.more_results.remove(&route);
        // A Library tab in the order chosen for it.
        let order = route
            .library_tab()
            .and_then(|tab| self.settings.library_order.get(tab.browse_id()).cloned())
            // A playlist in one of YouTube's orders for it.
            .or_else(|| self.order_of(&route).map(|order| order.params.clone()));
        self.backend.send(Request::Page {
            route,
            load: self.loads,
            order,
        });
    }

    /// The Library's playlists again (the menu's list comes from them),
    /// and its front page if it was loaded.
    fn refresh_library(&mut self) {
        self.refresh(Route::Library);
        if self.pages.contains_key(&Route::LibraryRecent) {
            self.refresh(Route::LibraryRecent);
        }
    }

    /// Marks a page as just shown, for [`App::trim_pages`].
    fn touch(&mut self, route: &Route) {
        self.visited.retain(|r| r != route);
        self.visited.push(route.clone());
    }

    /// Lets go of the pages shown longest ago, beyond [`MAX_PAGES`]. The
    /// page on screen and the sidebar's pages stay.
    fn trim_pages(&mut self) {
        while self.pages.len() > MAX_PAGES {
            let current = &self.route;
            let keep = |r: &Route| {
                r == current || matches!(r, Route::Home | Route::Library | Route::Liked)
            };
            let Some(index) = self.visited.iter().position(|r| !keep(r)) else {
                break;
            };
            let old = self.visited.remove(index);
            self.pages.remove(&old);
        }
    }

    /// Shows the page for the current route, loading it when it is not
    /// here (never loaded, let go, or failed). History grows as songs play:
    /// it is loaded again each time it is shown.
    fn show_current(&mut self) {
        let route = self.route.clone();
        if route.is_local() {
            return;
        }
        if route == Route::Radar {
            self.open_radar();
            return;
        }
        match self.pages.get(&route) {
            None | Some(Loadable::Failed(_)) => self.load(route),
            Some(Loadable::Ready(_)) if route == Route::History => {
                self.touch(&route);
                self.refresh(route);
            }
            Some(_) => self.touch(&route),
        }
    }

    /// Shows Radar: the last one made, drawn again from what is noted now
    /// (songs played since and what was marked Not interested left out),
    /// and a new one made when it is a day old; with none yet, a spinner
    /// while the first is made.
    fn open_radar(&mut self) {
        self.touch(&Route::Radar);
        self.radar_line = self.listening.tastes(radar::now()).map(|t| t.line());
        match &self.radar {
            Some(made) => {
                let page = made.page(&self.listening);
                let stale = !made.fresh(radar::now());
                // Kept from an earlier run: its words' fonts are wanted
                // here (a new one's come with its answer).
                for section in &page.sections {
                    self.script_fonts.want_for(&section.strapline);
                    for item in &section.items {
                        let (title, more) = match item {
                            Item::Track(t) => (&t.title, &t.artists),
                            Item::Card(c) => (&c.title, &c.subtitle),
                        };
                        self.script_fonts.want_for(title);
                        self.script_fonts.want_for(more);
                    }
                }
                self.pages.insert(Route::Radar, Loadable::Ready(page));
                if stale {
                    self.make_radar();
                }
            }
            None => {
                self.pages.insert(Route::Radar, Loadable::Loading);
                self.make_radar();
            }
        }
        self.trim_pages();
    }

    /// Asks for a new Radar, unless one is being made.
    fn make_radar(&mut self) {
        if self.radar_making {
            return;
        }
        self.radar_making = true;
        self.radar_build += 1;
        self.backend.send(Request::Radar {
            build: self.radar_build,
            listening: Box::new(self.listening.clone()),
        });
    }

    /// A new Radar, made: kept (and saved), and shown if its page is. One
    /// that could not be made leaves the last in place, or says why.
    fn radar_made(&mut self, build: u64, result: Result<radar::Radar, String>) {
        if build != self.radar_build {
            return;
        }
        self.radar_making = false;
        match result {
            Ok(mut made) => {
                // What the account said of the listening on every device
                // (the phone too) goes into the record, as it went into
                // the one this Radar was made from.
                let account = std::mem::take(&mut made.account);
                let now = radar::now();
                self.note(|l| l.take_account(&account, now));
                self.liked_changed |= self.liked_music.read_newest(&account.liked);
                if let Some(before) = &self.radar {
                    made.take_over(before, &self.listening);
                }
                if let Some(files) = &self.radar_files {
                    files.save_radar(Some(&made));
                }
                self.radar = Some(made);
                self.show_radar_again();
                // The genres of songs played before YTFast asked for them,
                // a few each day, the best liked first.
                let missing: Vec<Track> = self
                    .own_record()
                    .missing_genres(GENRES_A_DAY * 2, radar::now())
                    .into_iter()
                    .filter(|t| !self.genres_asked.contains(&t.video_id))
                    .take(GENRES_A_DAY)
                    .collect();
                if !missing.is_empty() {
                    self.genres_asked
                        .extend(missing.iter().map(|t| t.video_id.clone()));
                    self.backend.send(Request::Genres(missing));
                }
                if self.station_still_wanted() {
                    self.play_radar();
                }
            }
            Err(message) if self.radar.is_none() => {
                self.station_wanted = None;
                if self.pages.contains_key(&Route::Radar) {
                    self.pages.insert(Route::Radar, Loadable::Failed(message));
                }
            }
            Err(message) => {
                log::info!("Radar: a new one could not be made: {message}");
                // The one kept plays.
                if self.station_still_wanted() {
                    self.play_radar_kept();
                }
            }
        }
    }

    /// Whether Radar's station, asked for before a Radar was made, plays
    /// now that one is here (the wish is taken: asked once). Not when the
    /// listener started another queue meanwhile, or lined more songs up by
    /// hand: the station would take their place with no question, where
    /// the button itself asks first (`asks_first`). Radar is said to be
    /// ready instead. (Until 1.17.1 the station took their place: a Radar
    /// takes some seconds to make, time enough to start a song.)
    fn station_still_wanted(&mut self) -> bool {
        let Some((queue, lined_up)) = self.station_wanted.take() else {
            return false;
        };
        if self.queue.generation() == queue && self.queue.lined_up() <= lined_up {
            return true;
        }
        self.notify("Radar is ready. Press its Play button to start it.");
        false
    }

    /// Radar's station from the Radar kept, whatever made it (a new one
    /// could not be made).
    fn play_radar_kept(&mut self) {
        if let Some(made) = &mut self.radar {
            made.version = radar::RADAR_VERSION;
        }
        if self.radar.is_some() {
            self.play_radar();
        }
    }

    /// Radar's page drawn again from the Radar kept, when it is kept (a
    /// new Radar, something marked Not interested).
    fn show_radar_again(&mut self) {
        self.radar_line = self.listening.tastes(radar::now()).map(|t| t.line());
        if let Some(made) = &self.radar
            && self.pages.contains_key(&Route::Radar)
        {
            let page = made.page(&self.listening);
            self.pages.insert(Route::Radar, Loadable::Ready(page));
        }
    }

    fn navigate(&mut self, route: Route) {
        // Going to a page shows it: the player page steps aside.
        self.now_playing = false;
        if route == self.route {
            return;
        }
        let old = std::mem::replace(&mut self.route, route);
        self.back.push(old);
        self.forward.clear();
        // Songs ticked belong to the page they were ticked on.
        self.selected.clear();
        // A page opened anew starts at its top (Back and Forward return to
        // where it was left).
        self.fresh_page.set(true);
        self.show_current();
        self.renew_home();
        self.renew_shared();
    }

    /// The page shown before this one, if any.
    pub fn came_from(&self) -> Option<&Route> {
        self.back.last()
    }

    pub fn can_go_back(&self) -> bool {
        self.now_playing || !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// Opening a card: a page, or playing it.
    fn open(&mut self, target: Target, track: Option<Track>) {
        match target {
            Target::Browse { id, params, .. } => self.navigate(Route::browse(id, params)),
            watch @ Target::Watch { .. } => self.play(watch, track),
            Target::Search { query, params } => self.navigate(match params {
                Some(params) => Route::SearchOnly(query, params),
                None => Route::Search(query),
            }),
        }
    }

    fn play(&mut self, target: Target, track: Option<Track>) {
        match target {
            Target::Watch {
                video_id: Some(video_id),
                playlist_id,
            } => {
                // Only the song's ID is known (an artist's Shuffle or Mix,
                // Start mix): its name, artists and cover are filled in from
                // the player's answer and Up next's (`App::fill_in`).
                self.started_by_id = track.is_none().then(|| video_id.clone());
                let track = track.unwrap_or_else(|| Track {
                    video_id: video_id.clone(),
                    set_video_id: None,
                    title: crate::queue::UNNAMED.into(),
                    artists: String::new(),
                    album: None,
                    duration_seconds: None,
                    kind: TrackKind::Unknown,
                    thumbnail: None,
                    ..Track::default()
                });
                self.play_tracks(vec![track], 0, playlist_id);
                self.ask_for_more();
            }
            Target::Watch {
                video_id: None,
                playlist_id: Some(playlist_id),
            } => {
                self.notify("Getting the songs...");
                self.ask_for_playlist(playlist_id, QueueMode::Play);
            }
            Target::Watch { .. } => {}
            other @ (Target::Browse { .. } | Target::Search { .. }) => self.open(other, None),
        }
    }

    /// Applies an action from a view. One that would remove songs the user
    /// lined up (they are not kept: [`Settings::keep_queue`]) asks first
    /// ([`Dialog::ReplaceQueue`]).
    fn apply_or_ask(&mut self, action: Action) {
        let lined_up = self.queue.lined_up();
        if !self.settings.keep_queue && asks_first(&action, lined_up) {
            self.apply(Action::OpenDialog(Dialog::ReplaceQueue {
                lined_up,
                then: Box::new(action),
            }));
        } else {
            self.apply(action);
        }
    }

    fn apply(&mut self, action: Action) {
        self.apply_one(action);
        // The queue or the settings may have changed what follows.
        self.keep_ahead();
    }

    fn apply_one(&mut self, action: Action) {
        match action {
            Action::Navigate(route) => self.navigate(route),
            Action::Back => {
                // With the player page open, Back closes it.
                if self.now_playing {
                    self.now_playing = false;
                } else if let Some(route) = self.back.pop() {
                    let old = std::mem::replace(&mut self.route, route);
                    self.forward.push(old);
                    self.selected.clear();
                    self.show_current();
                }
            }
            Action::Forward => {
                self.now_playing = false;
                if let Some(route) = self.forward.pop() {
                    let old = std::mem::replace(&mut self.route, route);
                    self.back.push(old);
                    self.selected.clear();
                    self.show_current();
                }
            }
            Action::Search(query) => {
                if let Some(link) = ytfast_core::invite::playlist_link(&query) {
                    self.open_link(link);
                    return;
                }
                self.script_fonts.want_for(&query);
                let query = query.trim().to_string();
                if !query.is_empty() {
                    let route = Route::Search(query);
                    self.navigate(route.clone());
                    if !matches!(self.pages.get(&route), Some(Loadable::Loading)) {
                        self.load(route);
                    }
                }
            }
            Action::Retry(route) => self.load(route),
            Action::PlayTracks {
                tracks,
                start,
                source,
            } => {
                let single = tracks.len() == 1;
                self.play_tracks(tracks, start, source);
                if single {
                    self.ask_for_more();
                }
            }
            Action::Shuffle {
                mut tracks,
                source,
                first,
            } => {
                use rand::seq::SliceRandom;
                tracks.retain(|t| t.playable);
                tracks.shuffle(&mut rand::rng());
                if let Some(at) = first.and_then(|v| tracks.iter().position(|t| t.video_id == v)) {
                    tracks.swap(0, at);
                }
                self.play_tracks(tracks, 0, source);
                self.queue.set_shuffled();
            }
            Action::Open(target, track) => self.open(target, track),
            Action::Play(target, track) => self.play(target, track),
            Action::TogglePause => self.toggle_pause(),
            Action::Next => {
                // The listener's own Next: Radar notes an early one as a
                // skip, and its station turns away before the next song.
                self.playback.ending = radar::Ending::Skipped;
                let early = self.audio_status.position < radar::early(self.playback.length);
                if early
                    && self.playback.state == PlayState::Playing
                    && let Some(entry) = self.playback.entry.clone()
                {
                    self.steer_station(&entry.track, Reaction::Skipped);
                }
                self.next();
            }
            Action::PlayRadar => self.play_radar(),
            Action::OpenTune => self.open_tune(),
            Action::TuneSay(said) => self.tune_say(said),
            Action::CloseTune { play } => self.close_tune(play),
            Action::StatsPeriod(period) => self.stats_period = period,
            Action::Previous => self.previous(),
            // A jump before Play moves where the song starts.
            Action::Seek(to) if self.waits_for_play() => {
                self.playback.start_at = to.max(0.0);
            }
            Action::Seek(to) => {
                self.jump(to);
                if let Some(controls) = &self.controls {
                    controls.seeked(Duration::from_secs_f64(to.max(0.0)));
                }
            }
            Action::SetVolume(volume) => {
                self.settings.volume = volume;
                if volume > 0.001 {
                    self.loud_volume = volume;
                }
                self.audio.send(Command::Volume(volume));
            }
            Action::ToggleMute => {
                let to = if self.settings.volume <= 0.001 {
                    self.loud_volume
                } else {
                    0.0
                };
                self.apply(Action::SetVolume(to));
            }
            Action::SetCrossfade(seconds) => {
                let seconds = seconds.min(MOST_CROSSFADE);
                self.settings.crossfade = seconds;
                self.audio.send(Command::Crossfade(f64::from(seconds)));
            }
            Action::SetEqualizer(settings) => {
                self.settings.equalizer = settings.clamped();
                self.audio.send(Command::Equalizer(self.settings.equalizer));
            }
            Action::NotInterested(what) => {
                let now = radar::now();
                self.note(|l| l.not_interested(&what, now));
                self.show_radar_again();
                self.notify("Radar won\u{2019}t suggest that again");
            }
            Action::Link => self.link(),
            Action::Unlink => self.unlink(),
            Action::CopyLinkCode => self.copy_link_code(),
            Action::SaveRadar => self.save_radar_playlist(),
            Action::ForgetListening => {
                let now = radar::now();
                self.note(|l| l.forget(now));
                if self.settings.linked {
                    self.sync_records();
                }
                self.liked_music = Likes::default();
                self.liked_reading = None;
                self.liked_changed = true;
                self.radar = None;
                if let Some(files) = &self.radar_files {
                    files.save_radar(None);
                }
                self.pages.remove(&Route::Radar);
                if self.route == Route::Radar {
                    self.open_radar();
                }
                self.notify("Radar forgot what you played");
            }
            // The song playing, chosen in Up next: pause or play it, rather
            // than start it over (and count another play).
            Action::JumpTo(id) if self.playback.entry.as_ref().is_some_and(|e| e.id == id) => {
                self.toggle_pause();
            }
            Action::JumpTo(id) => {
                if let Some(entry) = self.queue.jump(id).cloned() {
                    self.start(entry);
                }
            }
            Action::ToggleFullscreen => self.set_fullscreen(!self.fullscreen),
            Action::ToggleStage => self.set_stage(!self.stage),
            Action::StageStyle(style) => self.settings.stage_kind = style,
            Action::StageLight => self.settings.stage_light = !self.settings.stage_light,
            Action::VideoMode(on) => self.set_video_mode(on),
            Action::PlayNext(track) | Action::AddToQueue(track) if !track.playable => {
                self.notify(UNAVAILABLE);
            }
            Action::PlayNext(track) => {
                self.notify(format!("\u{201c}{}\u{201d} plays next", track.title));
                self.queue.play_next(self.as_song(track));
                self.queue_grew();
            }
            Action::AddToQueue(track) => {
                self.notify(format!(
                    "Added \u{201c}{}\u{201d} to the queue",
                    track.title
                ));
                self.queue.add_to_end(self.as_song(track));
                self.queue_grew();
            }
            Action::Notify(text) => self.notify(text),
            Action::ToggleSelected(track) => {
                let same = |t: &Track| {
                    t.video_id == track.video_id && t.set_video_id == track.set_video_id
                };
                if self.selected.iter().any(same) {
                    self.selected.retain(|t| !same(t));
                } else {
                    self.selected.push(track);
                }
            }
            Action::ClearSelected => self.selected.clear(),
            Action::PlayNextAll(tracks) => {
                let count = tracks.len();
                // Each put right after the current one: the last first.
                for track in self.as_songs(tracks).into_iter().rev() {
                    self.queue.play_next(track);
                }
                self.notify(format!("{count} songs play next"));
                self.queue_grew();
                self.selected.clear();
            }
            Action::AddToQueueAll(tracks) => {
                let count = tracks.len();
                for track in self.as_songs(tracks) {
                    self.queue.add_to_end(track);
                }
                self.notify(format!("{count} songs added to the queue"));
                self.queue_grew();
                self.selected.clear();
            }
            Action::TuneRadio(playlist_id) => self.tune_radio(&playlist_id),
            Action::SortPlaylist(route, order) => match order {
                Some(order) => {
                    self.playlist_sort.insert(route.clone(), order);
                    if let Some(Loadable::Ready(page)) = self.pages.get_mut(&route) {
                        order.apply(page);
                    }
                }
                // Its own order again, as YouTube has it.
                None => {
                    if self.playlist_sort.remove(&route).is_some() {
                        self.refresh(route);
                    }
                }
            },
            Action::RemoveFromQueue(id) => {
                self.queue.remove(id);
                self.prepare_next();
            }
            Action::MoveInQueue(id, to) => {
                self.queue.move_to(id, to);
                self.prepare_next();
            }
            Action::MoveNextInQueue(id) => {
                self.queue.move_next(id);
                self.prepare_next();
            }
            Action::ToggleGuide => self.settings.mini_guide = !self.settings.mini_guide,
            Action::ToggleNowPlaying => self.now_playing = !self.now_playing,
            Action::CloseNowPlaying => self.now_playing = false,
            Action::NowPlayingTab(tab) => self.np_tab = tab,
            Action::Rate(video_id, like) => {
                // Shown at once; YouTube is told in the background. What
                // it was before the first change on its way, should
                // YouTube refuse.
                if !self.edits_in_flight.contains_key(&video_id) {
                    let before = self.likes.get(&video_id).copied();
                    self.like_before.insert(video_id.clone(), before);
                }
                self.likes.insert(video_id.clone(), like);
                // Radar notes it: a song disliked is never suggested.
                let rating = match like {
                    LikeState::Liked => ytfast_core::read::Rating::Like,
                    LikeState::Disliked => ytfast_core::read::Rating::Dislike,
                    LikeState::Neutral => ytfast_core::read::Rating::Indifferent,
                };
                let track = self.track_named(&video_id);
                let now = radar::now();
                self.note(|l| l.rated(&track, rating, now));
                // "Your finds" holds what is liked.
                if self.listening.met().contains_key(&video_id) {
                    self.show_radar_again();
                }
                self.liked_changed |= self.liked_music.rated(&track, rating);
                // A song of Radar's station: what comes next changes.
                match like {
                    LikeState::Liked => self.steer_station(&track, Reaction::Liked),
                    LikeState::Disliked => self.steer_station(&track, Reaction::Disliked),
                    LikeState::Neutral => {}
                }
                // The song playing, disliked: the next one, as YouTube
                // Music does (Settings can keep it playing).
                let skip = like == LikeState::Disliked
                    && self.settings.skip_disliked
                    && self
                        .playback
                        .entry
                        .as_ref()
                        .is_some_and(|e| e.track.video_id == video_id);
                self.send_edit(Edit::Rate { video_id, like });
                if like == LikeState::Liked {
                    self.notify("Added to Liked Music");
                }
                if skip {
                    self.next();
                }
            }
            Action::AddToPlaylist {
                playlist_id,
                title,
                video_ids,
                source,
            } => {
                self.notify(format!("Added to {title}"));
                self.send_edit(Edit::AddToPlaylist {
                    theirs: self.is_member(&playlist_id),
                    playlist_id,
                    video_ids,
                    source,
                });
            }
            Action::Pin { key, token, pin } => {
                self.pinned.insert(key.clone(), pin);
                self.notify(if pin {
                    "Pinned to Listen again"
                } else {
                    "Unpinned from Listen again"
                });
                self.send_edit(Edit::Feedback {
                    token,
                    change: Change::Pin { key, pin },
                });
            }
            Action::SaveSong {
                video_id,
                token,
                save,
            } => {
                self.songs_saved.insert(video_id.clone(), save);
                self.notify(if save {
                    "Saved to your library"
                } else {
                    "Removed from your library"
                });
                self.send_edit(Edit::Feedback {
                    token,
                    change: Change::SaveSong { video_id, save },
                });
            }
            Action::Hide { key, token, said } => {
                let route = self.route.clone();
                let shown = match self.pages.get_mut(&route) {
                    Some(Loadable::Ready(page)) => Some(page),
                    _ => None,
                };
                // From the Home that waits, too.
                let waiting = self.new_home.as_mut().map(|new| &mut new.page);
                // And from the one a start shows.
                let kept = self.home_to_keep.as_mut();
                let waiting = waiting.into_iter().chain(kept);
                let waiting = waiting.filter(|_| route == Route::Home);
                for page in shown.into_iter().chain(waiting) {
                    for section in &mut page.sections {
                        section
                            .items
                            .retain(|item| item_key(item).as_deref() != Some(&key));
                    }
                    page.sections.retain(|section| !section.items.is_empty());
                }
                if route == Route::Home {
                    self.keep_seen();
                }
                self.notify(said);
                self.send_edit(Edit::Feedback {
                    token,
                    change: Change::Hide { route, key },
                });
            }
            Action::ShowCredits(page) => {
                *self.dialog.get_mut() = Some(Dialog::Credits {
                    page: page.clone(),
                    credits: None,
                });
                self.dialog_fresh.set(true);
                self.backend.send(Request::Credits(page));
            }
            Action::DismissQueue => {
                // As YouTube Music's: the queue goes, and the music with it.
                self.finish_report();
                self.audio.send(Command::Stop);
                self.queue.clear();
                self.playback = Playback::default();
                self.station = None;
                self.now_playing = false;
            }
            Action::EditPlaylist(playlist_id) => self.open_form(&playlist_id, FormTab::General),
            Action::Share(action) => self.share(action),
            Action::Edit(change) => self.send_edit(change),
            Action::Suggest(text) => {
                // Words being typed show in their own script at once.
                self.script_fonts.want_for(&text);
                self.suggesting.clone_from(&text);
                // A pasted link is no search, and an invite's opens its
                // playlist to whoever has it: it goes nowhere.
                if ytfast_core::invite::playlist_link(&text).is_none() {
                    self.backend.send(Request::Suggest(text));
                }
            }
            Action::SortLibrary(order) => {
                // The tab loads again in that order; what it showed stays
                // until then, under the new order's name.
                let tab = Route::LIBRARY.into_iter().find(|r| {
                    r.library_tab()
                        .is_some_and(|t| t.browse_id() == order.browse_id)
                });
                self.settings
                    .library_order
                    .insert(order.browse_id, order.params);
                if let Some(route) = tab {
                    self.refresh(route);
                }
            }
            Action::MoreResults(route) => {
                // One request at a time, and none once all have come. Nor
                // while the page is an older loading's: where the next part
                // comes from arrives with the new one.
                let older = self.pages_asked.contains(&route)
                    || (route == Route::Home
                        && self.new_home.as_ref().is_some_and(|new| !new.joined));
                if !older
                    && !self.more_results.contains_key(&route)
                    && let Some(load) = self.page_loads.get(&route).copied()
                {
                    let pages = &self.pages;
                    self.more_results.retain(|r, _| pages.contains_key(r));
                    self.more_results.insert(route.clone(), true);
                    self.backend.send(Request::MoreResults { route, load });
                }
            }
            Action::ForgetSearch { words, token } => {
                // Gone at once, as on YouTube Music, with its words.
                self.suggestions
                    .1
                    .words
                    .retain(|w| w.forget.as_deref() != Some(token.as_str()));
                self.forgotten_searches.insert(words.to_lowercase());
                self.notify("This item has been removed from your history.");
                self.send_edit(Edit::ForgetSearch { words, token });
            }
            Action::QueuePlaylist(playlist_id, mode) => self.ask_for_playlist(playlist_id, mode),
            Action::ArrangeMenu(kind, change) => self.settings.menus.change(kind, change),
            Action::Toggle(which) => {
                let s = &mut self.settings;
                match which {
                    Setting::Autoplay => s.autoplay = !s.autoplay,
                    Setting::EvenLoudness => s.even_loudness = !s.even_loudness,
                    Setting::MovingBackground => s.moving_background = !s.moving_background,
                    Setting::SkipDisliked => s.skip_disliked = !s.skip_disliked,
                    Setting::ConfirmClose => s.confirm_close = !s.confirm_close,
                    Setting::TranslateLyrics => s.translate_lyrics = !s.translate_lyrics,
                    Setting::KeepRunning => s.keep_running = !s.keep_running,
                    Setting::OpenAtLogin => {
                        s.open_at_login = !s.open_at_login;
                        if !self.demo {
                            crate::login::set(s.open_at_login);
                        }
                    }
                    Setting::AutoUpdate => {
                        s.auto_update = !s.auto_update;
                        if let Some(updates) = &self.updates {
                            updates.set_automatic(s.auto_update);
                        }
                    }
                    Setting::Equalizer => {
                        s.equalizer.on = !s.equalizer.on;
                        self.audio.send(Command::Equalizer(s.equalizer));
                    }
                    Setting::Discord => s.discord = !s.discord,
                    Setting::KeepQueue => s.keep_queue = !s.keep_queue,
                    Setting::SongsFirst => {
                        s.songs_first = !s.songs_first;
                        self.backend.send(Request::SongsFirst(s.songs_first));
                        // The songs to come; the one playing plays on.
                        self.queue_as_songs();
                        self.start_as_song();
                        self.prepare_next();
                    }
                }
            }
            Action::CheckForUpdates => {
                if let Some(updates) = &self.updates {
                    self.update_manual = true;
                    updates.check();
                }
            }
            Action::InstallUpdate => {
                if let Some(updates) = &self.updates {
                    updates.install();
                }
            }
            Action::RestartToUpdate => {
                if let Some(updates) = &self.updates {
                    updates.restart(self.relaunch_words(false));
                }
            }
            Action::ShowUpdate => {
                *self.dialog.get_mut() = Some(Dialog::Update);
                self.dialog_fresh.set(true);
            }
            Action::SetTheme(theme) => {
                self.settings.theme = theme;
                self.settings.catalog_style = None;
                self.settings.use_import = false;
                self.styled = None;
            }
            Action::CatalogStyle(id) => {
                if let Some(item) = crate::catalog::find(id)
                    && item.style.is_some()
                {
                    self.settings.catalog_style = Some(id.to_owned());
                    self.settings.use_import = false;
                    self.styled = None;
                    self.notify(format!("Applied {} details", item.title));
                }
            }
            Action::ImportStyle(style) => {
                self.settings.catalog_style = None;
                self.settings.imported_style = Some(style);
                self.settings.use_import = true;
                self.styled = None;
                self.notify("Theme applied");
            }
            Action::UseImport(on) => {
                self.settings.catalog_style = None;
                self.settings.use_import = on;
                self.styled = None;
            }
            Action::OpenDialog(dialog) => {
                *self.dialog.get_mut() = Some(dialog);
                self.dialog_fresh.set(true);
                self.want_people();
            }
            Action::ConfirmClose { dont_ask } => {
                if dont_ask {
                    self.settings.confirm_close = false;
                }
                self.closing = true;
                self.close_now = true;
                self.quit_requested = true;
            }
            Action::MoveToApplications => match crate::update_mac::move_to_applications() {
                // The helper waits for YTFast to end, then opens the copy.
                Ok(()) => {
                    self.quit_requested = true;
                    self.close_now = true;
                }
                Err(e) => self.notify(e),
            },
            Action::RenamePlaylist {
                playlist_id,
                name,
                description,
                privacy,
                voting,
            } => {
                self.notify("Saved the playlist");
                self.leaves_private(&playlist_id, privacy);
                let route = Route::browse(format!("VL{playlist_id}"), None);
                if let Some(Loadable::Ready(Page {
                    header: Some(header),
                    ..
                })) = self.pages.get_mut(&route)
                {
                    header.title = name.clone();
                    header.description = description.clone();
                    sharing::show_privacy(header, privacy);
                    if let (Some(shared), Some(_)) = (&mut header.shared, voting) {
                        shared.voting = voting;
                    }
                }
                self.send_edit(Edit::RenamePlaylist {
                    playlist_id: playlist_id.clone(),
                    name,
                    description,
                    privacy,
                });
                // On its own: refused, it undoes nothing of the rest.
                if let Some(voting) = voting {
                    self.send_edit(Edit::Voting {
                        playlist_id,
                        voting,
                    });
                }
            }
            Action::DeletePlaylist(playlist_id) => {
                self.notify("Deleted the playlist");
                // Away from its page.
                if matches!(&self.route, Route::Browse { id, .. } if id.trim_start_matches("VL") == playlist_id)
                {
                    self.route = Route::Library;
                    self.show_current();
                }
                self.send_edit(Edit::DeletePlaylist { playlist_id });
            }
            Action::RemoveFromPlaylist { playlist_id, songs } => {
                let route = Route::browse(format!("VL{playlist_id}"), None);
                let gone = |t: &Track| {
                    songs
                        .iter()
                        .any(|(_, row)| t.set_video_id.as_deref() == Some(row.as_str()))
                };
                if let Some(Loadable::Ready(page)) = self.pages.get_mut(&route) {
                    for section in &mut page.sections {
                        section
                            .items
                            .retain(|item| !matches!(item, Item::Track(t) if gone(t)));
                    }
                }
                self.notify(if songs.len() == 1 {
                    "Removed from the playlist".to_string()
                } else {
                    format!("{} songs removed from the playlist", songs.len())
                });
                self.send_edit(Edit::RemoveFromPlaylist {
                    theirs: self.is_member(&playlist_id),
                    playlist_id,
                    songs,
                });
            }
            Action::ToggleSave { playlist_id, save } => {
                self.saved.insert(playlist_id.clone(), save);
                let left = !save && self.leaves(&playlist_id);
                self.notify(if save {
                    "Saved to your library"
                } else if left {
                    "You left the playlist"
                } else {
                    "Removed from your library"
                });
                self.send_edit(Edit::Save { playlist_id, save });
            }
            Action::ToggleSubscribe {
                channel_id,
                subscribe,
            } => {
                self.subscribed.insert(channel_id.clone(), subscribe);
                self.send_edit(Edit::Subscribe {
                    channel_id,
                    subscribe,
                });
            }
            Action::OpenLogFolder => {
                if let Some(dirs) = directories::ProjectDirs::from("", "", "YtFast") {
                    open_folder(dirs.cache_dir());
                }
            }
            Action::OpenFullDiskAccess => {
                self.guide_to(guide::Step::FullDisk);
                if !self.demo && !cfg!(test) {
                    open_full_disk_access();
                }
            }
            Action::CloseGuide => self.guide = None,
            // Never from the demo or a test: they open nothing outside.
            Action::GetFirefox if !self.demo && !cfg!(test) => open_link(FIREFOX_PAGE),
            Action::GetFirefox => {}
            Action::OpenMusicIn(browser) => {
                self.guide_to(guide::Step::Browser(browser));
                if !self.demo && !cfg!(test) {
                    open_in(browser, MUSIC_PAGE);
                }
            }
            Action::OpenDownloadPage => open_link(crate::update::DOWNLOAD_PAGE),
            Action::ShuffleQueue => {
                self.settings.shuffle = !self.settings.shuffle;
                if self.settings.shuffle {
                    self.queue.shuffle_on();
                } else {
                    self.queue.shuffle_off();
                }
                self.prepare_next();
            }
            Action::CycleRepeat => {
                self.settings.repeat = match self.settings.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
                // Repeating one song no more: the next follows it again.
                if self.settings.repeat == Repeat::Off {
                    self.prepare_next();
                }
            }
            Action::ChooseBrowser(browser) => {
                self.guide = None;
                match &mut self.auth {
                    Auth::Choosing { browser: chosen } => *chosen = browser,
                    // Another browser after a failed sign-in: the old error
                    // was that browser's, and goes.
                    Auth::Failed {
                        browser: chosen, ..
                    } if *chosen != browser => self.auth = Auth::Choosing { browser },
                    _ => {}
                }
            }
            Action::SignIn => {
                let browser = match &self.auth {
                    Auth::Choosing { browser } | Auth::Failed { browser, .. } => *browser,
                    _ => return,
                };
                if self.needs_full_disk(browser) {
                    self.apply(Action::OpenFullDiskAccess);
                    return;
                }
                self.guide = None;
                self.backend.send(Request::SignIn(browser));
                self.auth = Auth::Working {
                    browser,
                    progress: "Signing in...".into(),
                };
            }
            Action::SignOut => {
                // The last song's listening time goes with the sign-out, so
                // it is sent before the sign-in is let go.
                let last_report = self.listened_report();
                self.audio.send(Command::Stop);
                self.queue.clear();
                self.playback = Playback::default();
                self.forget_account();
                self.returning = None;
                self.settings.browser = None;
                // The next start waits at the sign-in screen: signing in
                // again by itself would undo this.
                self.settings.signed_out = true;
                self.backend.send(Request::SignOut { last_report });
                self.auth = Auth::Choosing {
                    browser: self.machine.offered()[0],
                };
            }
            Action::Confirmed(action) => self.apply(*action),
        }
    }

    /// Space plays and pauses; "/" and Ctrl+F (Cmd+F on a Mac) go to the
    /// search box. Taken before the views run, so a focused button does
    /// not also take the Space.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if !matches!(self.auth, Auth::SignedIn { .. }) {
            return;
        }
        // Typing in a text box (the search box, a dialog's name): its keys
        // are its own. (egui's `egui_wants_keyboard_input` is true for any
        // widget with the focus, a button too.)
        let typing = ctx.text_edit_focused();
        // Escape closes a menu or a dialog (or leaves the search box)
        // first, then full screen, then the player page.
        let menu_open = egui::Popup::is_any_open(ctx);
        if self.fullscreen
            && !typing
            && !menu_open
            && self.dialog.get_mut().is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.act(if self.stage {
                Action::ToggleStage
            } else {
                Action::ToggleFullscreen
            });
        }
        if self.now_playing
            && !typing
            && !menu_open
            && self.dialog.get_mut().is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.act(Action::CloseNowPlaying);
        }
        // Back and Forward as in a browser: the mouse's side buttons, and
        // Alt+Left/Right (Cmd+[ and Cmd+] on a Mac).
        let (back, forward) = ctx.input_mut(|i| {
            use egui::{Key, Modifiers, PointerButton};
            let mac = cfg!(target_os = "macos");
            let back = i.pointer.button_pressed(PointerButton::Extra1)
                || (!mac && pressed_now(i, Modifiers::ALT, Key::ArrowLeft))
                || (mac && pressed_now(i, Modifiers::COMMAND, Key::OpenBracket));
            let forward = i.pointer.button_pressed(PointerButton::Extra2)
                || (!mac && pressed_now(i, Modifiers::ALT, Key::ArrowRight))
                || (mac && pressed_now(i, Modifiers::COMMAND, Key::CloseBracket));
            (back, forward)
        });
        if back && self.can_go_back() {
            self.act(Action::Back);
        }
        if forward && self.can_go_forward() {
            self.act(Action::Forward);
        }
        // A button the keyboard has moved to takes Space (to press it) and
        // the arrow keys (to move on), as in a browser.
        let focused = ctx.memory(|m| m.focused().is_some());
        let (play, slash, search) = ctx.input_mut(|i| {
            let play =
                !typing && !focused && pressed_now(i, egui::Modifiers::NONE, egui::Key::Space);
            let slash = !typing && i.consume_key(egui::Modifiers::NONE, egui::Key::Slash);
            if slash {
                // The key's "/" would land in the search box it opens.
                i.events
                    .retain(|e| !matches!(e, egui::Event::Text(text) if text == "/"));
            }
            let search = slash || i.consume_key(egui::Modifiers::COMMAND, egui::Key::F);
            (play, slash, search)
        });
        // The "/" may come a frame after its key, too.
        self.drop_slash = slash;
        if play {
            self.act(Action::TogglePause);
        }
        if !typing && self.dialog.get_mut().is_none() {
            self.youtube_keys(ctx, focused);
        }
        if search {
            ctx.memory_mut(|m| m.request_focus(views::SEARCH_BOX.into()));
        }
    }

    /// YouTube Music's own keys (its list opens with "?"), and YTFast's
    /// arrows: ←/→ 10 s, ↑/↓ the volume, unless a button has the keyboard.
    /// egui ignores an extra Shift when matching, so the keys with Shift
    /// are asked about first.
    ///
    /// A key held down sends itself again, some thirty times a second.
    /// Only jumping in the song and the volume go on while their key is
    /// held (`held`); every other key acts once for a press (`pressed`): a
    /// held J asked YouTube for one song after another, and a held "+"
    /// changed the account as often.
    fn youtube_keys(&mut self, ctx: &egui::Context, focused: bool) {
        use egui::{Key, Modifiers};
        let pressed = |key, modifiers| ctx.input_mut(|i| pressed_now(i, modifiers, key));
        let held = |key, modifiers| ctx.input_mut(|i| i.consume_key(modifiers, key));
        // Some key is held in this frame: what it types again does not
        // count either (read before any key is taken out of the frame).
        let repeating = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            })
        });
        // A character with no key of its own in egui ("_"), typed now.
        let typed = |text: &str| {
            ctx.input_mut(|i| {
                let found = i
                    .events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Text(t) if t == text));
                if found {
                    i.events
                        .retain(|e| !matches!(e, egui::Event::Text(t) if t == text));
                }
                found && !repeating
            })
        };
        let position = self.shown_position();
        let volume = self.settings.volume;
        let now = ctx.input(|i| i.time);

        // "g", then where to go.
        if let Some(since) = self.go_to {
            let target = if now - since > 1.5 {
                None
            } else if pressed(Key::H, Modifiers::NONE) {
                Some(Route::Home)
            } else if pressed(Key::E, Modifiers::NONE) {
                Some(Route::Explore)
            } else if pressed(Key::L, Modifiers::NONE) {
                Some(Route::LibraryRecent)
            } else if pressed(Key::R, Modifiers::NONE) {
                Some(Route::Radar)
            } else if pressed(Key::Comma, Modifiers::NONE) {
                Some(Route::Settings)
            } else {
                None
            };
            if let Some(route) = target {
                self.go_to = None;
                self.now_playing = false;
                self.act(Action::Navigate(route));
                return;
            }
            if now - since > 1.5 {
                self.go_to = None;
            }
        }
        if pressed(Key::G, Modifiers::NONE) {
            self.go_to = Some(now);
            return;
        }
        // YTFast's own: full screen, with the player page.
        if pressed(Key::F, Modifiers::NONE) {
            self.act(Action::ToggleFullscreen);
        }

        if pressed(Key::V, Modifiers::NONE) {
            self.act(Action::ToggleStage);
        }

        let seek = |by: f64| Action::Seek((position + by).max(0.0));
        // One second: Shift+L / Shift+H, Ctrl+Shift+→ / ←.
        if held(Key::L, Modifiers::SHIFT)
            || held(Key::ArrowRight, Modifiers::COMMAND | Modifiers::SHIFT)
        {
            self.act(seek(1.0));
        }
        if held(Key::H, Modifiers::SHIFT)
            || held(Key::ArrowLeft, Modifiers::COMMAND | Modifiers::SHIFT)
        {
            self.act(seek(-1.0));
        }
        if pressed(Key::N, Modifiers::SHIFT) || pressed(Key::J, Modifiers::NONE) {
            self.act(Action::Next);
        }
        if pressed(Key::P, Modifiers::SHIFT) || pressed(Key::K, Modifiers::NONE) {
            self.act(Action::Previous);
        }
        // Ten seconds: l / h, Shift+→ / ← (and the arrows alone, YTFast's).
        let arrows = !focused;
        if held(Key::L, Modifiers::NONE) || (arrows && held(Key::ArrowRight, Modifiers::NONE)) {
            self.act(seek(10.0));
        }
        if held(Key::H, Modifiers::NONE) || (arrows && held(Key::ArrowLeft, Modifiers::NONE)) {
            self.act(seek(-10.0));
        }
        if pressed(Key::Semicolon, Modifiers::NONE) {
            self.act(Action::TogglePause);
        }
        if held(Key::Equals, Modifiers::NONE) || (arrows && held(Key::ArrowUp, Modifiers::NONE)) {
            self.act(Action::SetVolume((volume + 0.1).min(1.0)));
        }
        // "_" (dislike, below) has no key of its own in egui: a keyboard
        // types it with Shift and "-", and it comes as that "-". Taken out
        // first, or the dislike turned the volume down too.
        let _ = held(Key::Minus, Modifiers::SHIFT);
        if held(Key::Minus, Modifiers::NONE) || (arrows && held(Key::ArrowDown, Modifiers::NONE)) {
            self.act(Action::SetVolume((volume - 0.1).max(0.0)));
        }
        if pressed(Key::M, Modifiers::NONE) {
            self.act(Action::ToggleMute);
        }
        if pressed(Key::S, Modifiers::NONE) {
            self.act(Action::ShuffleQueue);
        }
        if pressed(Key::R, Modifiers::NONE) {
            self.act(Action::CycleRepeat);
        }
        if pressed(Key::Q, Modifiers::NONE) {
            self.act(Action::ToggleNowPlaying);
        }
        if pressed(Key::Questionmark, Modifiers::NONE) {
            self.act(Action::OpenDialog(Dialog::Shortcuts));
        }
        // "+" likes and "_" dislikes the song playing (again: neither).
        let rate = if pressed(Key::Plus, Modifiers::NONE) {
            Some(LikeState::Liked)
        } else if typed("_") {
            Some(LikeState::Disliked)
        } else {
            None
        };
        if let (Some(wanted), Some(entry)) = (rate, &self.playback.entry) {
            let id = entry.track.video_id.clone();
            let next = if self.like_of(&entry.track) == wanted {
                LikeState::Neutral
            } else {
                wanted
            };
            self.act(Action::Rate(id, next));
        }
    }

    /// The window asked to close (its ×, Alt+F4, the taskbar, a Mac's red
    /// button). With "Keep playing when closed" on, it closes and YTFast
    /// runs on without it, its icon by the clock (`hide_intent`, which the
    /// shell reads). Otherwise, while a song plays, it stays and asks first
    /// ([`Dialog::ConfirmClose`]), unless Settings says not to. Quitting
    /// (the icon's Quit, the question answered Yes, an update) closes it
    /// for good. Read in `logic`, which eframe also runs for a minimized
    /// window (closed from the taskbar).
    fn ask_before_closing(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.close_now) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.quit_requested || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.keeps_running() {
            self.hide_intent = true;
            return;
        }
        let sounding = self.playback.state == PlayState::Playing && !self.audio_status.paused;
        let ask = self.settings.confirm_close && sounding && !self.closing && !self.restarting;
        if !ask {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        // Closed from the taskbar while minimised: the question shows.
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        if !matches!(*self.dialog.get_mut(), Some(Dialog::ConfirmClose { .. })) {
            self.apply(Action::OpenDialog(Dialog::ConfirmClose { dont_ask: true }));
        }
    }

    /// Closing the window leaves YTFast running: the setting is on, and
    /// the icon is there to bring the window back and to quit.
    pub fn keeps_running(&self) -> bool {
        self.settings.keep_running && self.has_tray
    }

    /// What keeps YTFast going, with a window or none: the backend's and
    /// the player's news, the updater, the media keys, the icon by the
    /// clock and other launches, and what they asked for.
    fn background(&mut self, ctx: &egui::Context) {
        self.script_fonts.add_when_read();
        self.handle_events();
        self.tend_guide(Instant::now());
        self.watch_updates();
        self.media_controls();
        self.tray_and_launches(ctx);
        // A media key pressed while the window is hidden acts at once.
        self.apply_actions();
        self.show_in_tray();
        self.show_on_discord();
        self.save_listening(false);
        self.keep_in_step();
        if let Some(words) = self.copy_next.take() {
            ctx.copy_text(words);
        }
    }

    /// The Discord status (Settings' switch): the song playing, while it
    /// sounds; nothing while it is paused or stopped, or with the switch
    /// off. Its thread starts the first time the status is wanted, never
    /// in the demo (its songs are made up) nor in the tests.
    fn show_on_discord(&mut self) {
        let wanted = (self.settings.discord && !crate::discord::APPLICATION_ID.is_empty())
            .then(|| self.discord_activity())
            .flatten();
        if self.demo || cfg!(test) || (wanted.is_none() && self.discord.is_none()) {
            return;
        }
        self.discord
            .get_or_insert_with(crate::discord::Discord::start)
            .show(wanted);
    }

    /// What Discord shows of the song sounding now: its name, artists,
    /// album and cover, and when it began and ends (Discord's bar).
    fn discord_activity(&self) -> Option<crate::discord::Activity> {
        let entry = self.playback.entry.as_ref()?;
        let status = &self.audio_status;
        let sounding = self.playback.state == PlayState::Playing
            && status.entry == Some(entry.id)
            && status.running;
        if !sounding {
            return None;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        let now_ms = i64::try_from(now.as_millis()).ok()?;
        let start_ms = now_ms - (status.clock() * 1000.0) as i64;
        let track = &entry.track;
        Some(crate::discord::Activity {
            title: track.title.clone(),
            artists: track.artists.clone(),
            album: track.album.clone(),
            cover: track.thumbnail.as_ref().map(|thumb| thumb.sized(512)),
            video_id: track.video_id.clone(),
            start_ms,
            end_ms: (status.length > 0.0).then(|| start_ms + (status.length * 1000.0) as i64),
        })
    }

    /// The icon's clicks (`tray`), and what other launches asked for
    /// (`instance`).
    fn tray_and_launches(&mut self, ctx: &egui::Context) {
        let events = self
            .tray
            .as_ref()
            .map(fastframe_tray::Tray::events)
            .unwrap_or_default();
        for event in events {
            self.tray_event(event, ctx);
        }
        if self.asked.take_show() {
            self.show_window(ctx);
        }
        if self.asked.take_quit() {
            self.quit(ctx);
        }
        // The demo out of the way: the buttons a script asked to press,
        // and the pictures, lists of names and steps of the made-up
        // pointer it asked for.
        if let Some(driver) = &self.driver {
            let presses = self.asked.take_presses();
            let others = self.asked.take_driver();
            if !presses.is_empty() || !others.is_empty() {
                if let Ok(mut driver) = driver.lock() {
                    presses.into_iter().for_each(|name| driver.press(name));
                    others.iter().for_each(|other| driver.ask(other));
                }
                ctx.request_repaint();
            }
        }
        if let Some(tray) = &self.tray {
            self.has_tray = tray.is_shown();
        }
    }

    /// A click on the icon, or one of its menu's entries.
    fn tray_event(&mut self, event: fastframe_tray::Event, ctx: &egui::Context) {
        use fastframe_tray::Event;
        match event {
            // Windows' click and a Mac's Dock: the window; a Mac's click
            // on its menu bar item too.
            Event::Show | Event::Toggle | Event::Menu(crate::tray::SHOW) => self.show_window(ctx),
            Event::Menu(crate::tray::PLAY_PAUSE) => self.act(Action::TogglePause),
            Event::Menu(crate::tray::NEXT) => self.act(Action::Next),
            Event::Menu(crate::tray::PREVIOUS) => self.act(Action::Previous),
            Event::Menu(crate::tray::QUIT) => self.quit(ctx),
            Event::Menu(_) => {}
        }
    }

    /// Brings the window back: a new one when none is open (the shell
    /// makes it), else the one open, from the taskbar or the Dock too.
    fn show_window(&mut self, ctx: &egui::Context) {
        if self.window_open {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            self.wants_show = true;
        }
    }

    /// Quits YTFast (the icon's Quit, `--quit`), without asking: the
    /// window closes for good, or YTFast ends without one.
    fn quit(&mut self, ctx: &egui::Context) {
        self.quit_requested = true;
        if self.window_open {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The icon's menu (Play or Pause, what can be chosen) and its tooltip
    /// (the song), told what changed.
    fn show_in_tray(&mut self) {
        let Some(tray) = &mut self.tray else {
            return;
        };
        let entry = self.playback.entry.as_ref();
        let shown = crate::tray::Shown {
            sounding: self.playback.state == PlayState::Playing && !self.audio_status.paused,
            song: entry.is_some(),
            tooltip: crate::tray::tooltip(
                crate::tray::name(self.demo),
                entry.map(|e| (e.track.title.as_str(), e.track.artists.as_str())),
            ),
        };
        if shown != self.tray_shown {
            shown.apply(&self.tray_shown, tray);
            self.tray_shown = shown;
        }
    }

    /// The window closed and YTFast runs on: what the window held (its
    /// pictures on the graphics card, its fonts, a question it asked) went
    /// with it, and the next window starts afresh. Covers come back from
    /// the backend's memory, not from YouTube.
    fn window_gone(&mut self) {
        self.window_open = false;
        self.hide_intent = false;
        self.wants_show = false;
        self.home_in_use = false;
        self.put_new_home();
        *self.images.get_mut() = Images::default();
        *self.page_cover.get_mut() = None;
        *self.listening_wash.get_mut() = None;
        if let Some(VideoShow {
            state: VideoState::Playing { video, shown },
            ..
        }) = &mut self.video
        {
            *shown.get_mut() = None;
            video.rest();
        }
        self.video_drawn.set(false);
        self.script_fonts.detach();
        self.widest = None;
        self.fullscreen = false;
        self.fullscreen_wanted = None;
        *self.dialog.get_mut() = None;
        *self.pointed.get_mut() = None;
        // Whoever closed the window may be back at once: the rest that
        // lets an update in starts now.
        self.rests_since = None;
        // eframe saved everything as the window closed.
        self.saved_headless = Some((Instant::now(), Vec::new()));
    }

    /// The words YTFast is started with again after an update, so that it
    /// comes back as it was: the demo as the demo (without `--demo` the
    /// helper would open the real YTFast in its place), and a YTFast
    /// without a window without one.
    fn relaunch_words(&self, hidden: bool) -> Vec<String> {
        let mut words = Vec::new();
        if self.demo {
            words.push("--demo".to_string());
        }
        if hidden {
            words.push(crate::login::HIDDEN.to_string());
        }
        words
    }

    /// Nothing sounds, and nothing is about to: no song, the one YTFast
    /// was left on, one that failed, or one paused (kept at its second
    /// through a restart, as through any quit: [`LeftOff`]).
    fn rests(&self) -> bool {
        match self.playback.state {
            PlayState::Idle | PlayState::LeftOff | PlayState::Failed(_) => true,
            PlayState::Playing => self.audio_status.paused,
            PlayState::Preparing | PlayState::WaitingForMore => false,
        }
    }

    /// YTFast runs without a window (started with the computer, or its
    /// window closed with "Keep playing when closed" on). Such a copy
    /// never quits, so a version downloaded would never go in as it quits.
    /// Once it has rested for a while (`Updates::quiet`: no window, no
    /// song sounding), the version is handed to the updater's helper;
    /// YTFast ends when the helper watches, and the new version comes back
    /// without a window, the queue where it was. Asked once in a run.
    /// Returns how long until the version may go in, for the wait between
    /// two looks without a window (`now`: the moment of this look).
    fn update_while_hidden(&mut self, now: Instant) -> Option<Duration> {
        use crate::update::State;
        let state = self.updates.as_ref().map(crate::update::Updates::state)?;
        // The helper watches: YTFast ends, for it to put the version in.
        if state == State::Restarting {
            if !self.restarting {
                self.restarting = true;
                self.quit_requested = true;
            }
            return None;
        }
        if self.window_open || self.wants_show || self.quit_requested || !self.rests() {
            self.rests_since = None;
            return None;
        }
        let since = *self.rests_since.get_or_insert(now);
        if self.hidden_update_asked || !matches!(state, State::Ready { .. }) {
            return None;
        }
        let quiet = self.updates.as_ref().map(crate::update::Updates::quiet)?;
        let rested = now.saturating_duration_since(since);
        if rested < quiet {
            return Some(quiet - rested);
        }
        self.hidden_update_asked = true;
        let words = self.relaunch_words(true);
        if let Some(updates) = &self.updates {
            updates.restart_hidden(words);
        }
        None
    }

    /// With no window open, eframe saves nothing: the settings and the
    /// queue are saved here when they changed, at most every
    /// [`HEADLESS_SAVE`] (eframe's own pace), and at once as YTFast quits
    /// (`now`).
    fn save_headless(&mut self, now: bool) {
        if self.store.is_none() || self.demo {
            return;
        }
        let recent = self
            .saved_headless
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < HEADLESS_SAVE);
        if recent && !now {
            return;
        }
        let left_off = self.left_off.clone().or_else(|| self.left_off());
        let values: Vec<(&'static str, String)> = [
            ("ytfast", crate::store::text(self.settings.for_saving())),
            (LEFT_OFF_KEY, crate::store::text(&left_off)),
        ]
        .into_iter()
        .filter_map(|(key, value)| Some((key, value?)))
        .collect();
        if self
            .saved_headless
            .as_ref()
            .is_some_and(|(_, saved)| *saved == values)
        {
            return;
        }
        if let Some(store) = &self.store {
            store.set(&values);
        }
        self.saved_headless = Some((Instant::now(), values));
    }

    /// What the updater has to say as YTFast starts ("YTFast was updated
    /// to 1.16.0.", or why an update was undone) shows once the signed-in
    /// page does: a notice is drawn only there, for three seconds. Said as
    /// YTFast started, it was gone before the sign-in was read.
    fn say_at_start(&mut self) {
        if matches!(self.auth, Auth::SignedIn { .. })
            && let Some(said) = self.start_notice.take()
        {
            self.notify(said);
        }
    }

    /// A freshly installed version is up: its receipt tells the helper to
    /// keep it (else it puts the old version back).
    fn acknowledge_update(&mut self) {
        if let Some(receipt) = self.receipt.take() {
            std::thread::spawn(move || {
                if let Err(e) = receipt.acknowledge() {
                    log::warn!("updates: could not confirm the new version: {e:#}");
                }
            });
        }
    }

    /// YTFast ends: the last song's report goes to YouTube, and the
    /// sign-in's copy goes. Quit with no window open, the settings and the
    /// queue are saved here (eframe saved them as a window closed). Last,
    /// a new version downloaded and not yet installed is handed to the
    /// updater's helper, which puts it in once YTFast has ended and leaves
    /// YTFast closed (`Updates::closing`): a listener who never presses
    /// "Restart to update" gets new versions all the same.
    fn shutdown(&mut self) {
        if !self.window_open {
            self.save_headless(true);
        }
        if let Some(url) = self.listened_report() {
            self.backend.report_before_closing(url);
        }
        self.last_records();
        self.save_listening(true);
        let pictures = self.opening_pictures();
        if !pictures.is_empty() && !self.demo {
            self.backend.keep_covers_before_closing(pictures);
        }
        self.backend.forget_sign_in();
        if let Some(updates) = &self.updates {
            updates.closing();
        }
    }

    /// The desktop's media keys and Now Playing panel.
    fn media_controls(&mut self) {
        let Some(commands) = self.controls.as_ref().map(|c| c.commands()) else {
            return;
        };
        let sounding = self.playback.state == PlayState::Playing && !self.audio_status.paused;
        let current = self.playback.entry.as_ref().map(|e| e.id.to_string());
        for command in commands {
            let action = match command {
                // "Play" while playing, or "Pause" while paused, changes
                // nothing.
                now_playing::Command::Play => (!sounding).then_some(Action::TogglePause),
                now_playing::Command::Pause | now_playing::Command::Stop => {
                    sounding.then_some(Action::TogglePause)
                }
                now_playing::Command::PlayPause => Some(Action::TogglePause),
                now_playing::Command::Next => Some(Action::Next),
                now_playing::Command::Previous => Some(Action::Previous),
                now_playing::Command::SeekBy(ms) => {
                    Some(Action::Seek(self.shown_position() + ms as f64 / 1000.0))
                }
                now_playing::Command::SetPosition { track_id, position } => {
                    // Only for the song playing now.
                    let here = current.as_deref() == Some(track_id.as_str());
                    here.then_some(Action::Seek(position.as_secs_f64()))
                }
                now_playing::Command::SetVolume(v) => Some(Action::SetVolume(v as f32)),
                _ => None,
            };
            if let Some(action) = action {
                self.act(action);
            }
        }
        let playing = self.playback.state == PlayState::Playing;
        let track = self.playback.entry.as_ref().map(|e| now_playing::Track {
            id: format!("{}", e.id),
            title: e.track.title.clone(),
            artists: vec![e.track.artists.clone()],
            album: e.track.album.clone().unwrap_or_default(),
            duration: Some(Duration::from_secs_f64(self.audio_status.length.max(0.0))),
            art_url: e.track.thumbnail.as_ref().map(|t| t.sized(544)),
            ..now_playing::Track::default()
        });
        let state = now_playing::State {
            playback: match (playing, self.audio_status.paused) {
                (true, false) => now_playing::Playback::Playing,
                (true, true) => now_playing::Playback::Paused,
                _ => now_playing::Playback::Stopped,
            },
            track,
            position: Duration::from_secs_f64(self.shown_position().max(0.0)),
            volume: Some(f64::from(self.settings.volume)),
            ..now_playing::State::default()
        };
        if let Some(controls) = &mut self.controls {
            controls.update(state);
        }
    }
}

/// The words an event brings to the screen (titles, names, lyrics), to
/// know which fonts they need.
fn words(event: &Event) -> Vec<&str> {
    fn track<'a>(track: &'a Track, words: &mut Vec<&'a str>) {
        words.extend([track.title.as_str(), track.artists.as_str()]);
        words.extend(track.album.as_deref());
    }
    fn page<'a>(page: &'a Page, words: &mut Vec<&'a str>) {
        if let Some(header) = &page.header {
            words.extend([
                header.title.as_str(),
                header.subtitle.as_str(),
                header.owner.as_str(),
            ]);
        }
        for section in &page.sections {
            words.push(&section.title);
            for item in &section.items {
                match item {
                    Item::Track(t) => track(t, words),
                    Item::Card(card) => words.extend([card.title.as_str(), card.subtitle.as_str()]),
                }
            }
        }
    }
    let mut words = Vec::new();
    match event {
        Event::SignedIn { name, .. } => words.push(name.as_str()),
        Event::Page(_, _, Ok(found)) | Event::Related(_, Ok(found)) => page(found, &mut words),
        Event::MoreRows { tracks, .. }
        | Event::UpNext {
            result: Ok((tracks, _)),
            ..
        }
        | Event::RadioTuned {
            result: Ok(tracks), ..
        }
        | Event::PlaylistQueue {
            result: Ok(tracks), ..
        } => {
            for t in tracks {
                track(t, &mut words);
            }
        }
        Event::Collaborators {
            result: Ok(Some(found)),
            ..
        } => words.extend(found.people.iter().map(|person| person.name.as_str())),
        Event::QueueChips { chips, .. } => {
            words.extend(chips.iter().map(|chip| chip.title.as_str()));
        }
        Event::Lyrics(_, Some(lyrics)) => {
            words.extend(lyrics.lines.iter().map(|line| line.text.as_str()));
        }
        Event::Radar {
            result: Ok(made), ..
        } => {
            for pick in &made.pool {
                track(&pick.track, &mut words);
            }
            for t in made.account.tracks() {
                track(t, &mut words);
            }
            words.extend(made.artists.iter().map(|a| a.name.as_str()));
            words.extend(made.releases.iter().map(|r| r.title.as_str()));
            words.extend(made.like.iter().map(String::as_str));
        }
        Event::StationRadio {
            result: Ok(tracks), ..
        } => {
            for t in tracks {
                track(t, &mut words);
            }
        }
        Event::Translated(_, Ok(translated)) => {
            words.extend(
                translated
                    .lines
                    .iter()
                    .chain(&translated.latin)
                    .flatten()
                    .map(String::as_str),
            );
        }
        Event::MoreResults { items, .. } => {
            for item in items {
                match item {
                    Item::Track(t) => track(t, &mut words),
                    Item::Card(c) => words.extend([c.title.as_str(), c.subtitle.as_str()]),
                }
            }
        }
        Event::MoreSections { sections, .. } => {
            for section in sections {
                words.push(section.title.as_str());
                for item in &section.items {
                    match item {
                        Item::Track(t) => track(t, &mut words),
                        Item::Card(c) => words.extend([c.title.as_str(), c.subtitle.as_str()]),
                    }
                }
            }
        }
        Event::Suggestions(_, found) => {
            words.extend(found.words.iter().map(|w| w.text.as_str()));
            for item in &found.items {
                match item {
                    Item::Track(t) => track(t, &mut words),
                    Item::Card(c) => words.extend([c.title.as_str(), c.subtitle.as_str()]),
                }
            }
        }
        _ => {}
    }
    words
}

/// Puts those of `shelves` that `page` does not have after its own.
fn join_shelves(page: &mut Page, shelves: Vec<Section>) {
    for shelf in shelves {
        let here = |s: &Section| s.title == shelf.title && s.strapline == shelf.strapline;
        if !page.sections.iter().any(here) {
            page.sections.push(shelf);
        }
    }
}

/// Whether two loadings of a page show the same: the same shelves of the
/// same names and pictures (what their menus hold does not show).
fn looks_same(a: &Page, b: &Page) -> bool {
    fn shown(item: &Item) -> (&str, &str, Option<&str>) {
        match item {
            Item::Track(t) => (
                &t.title,
                &t.artists,
                t.thumbnail.as_ref().map(|t| t.url.as_str()),
            ),
            Item::Card(c) => (
                &c.title,
                &c.subtitle,
                c.thumbnail.as_ref().map(|t| t.url.as_str()),
            ),
        }
    }
    a.sections.len() == b.sections.len()
        && a.sections.iter().zip(&b.sections).all(|(a, b)| {
            a.title == b.title
                && a.strapline == b.strapline
                && a.items.iter().map(shown).eq(b.items.iter().map(shown))
        })
}

/// Adds a long list's later songs after its first ones.
fn add_rows(page: &mut Page, tracks: Vec<Track>) {
    // The list is the untitled section of songs (others have titles).
    let has_songs = |s: &Section| s.items.iter().any(|i| matches!(i, Item::Track(_)));
    let index = page
        .sections
        .iter()
        .position(|s| s.title.is_empty() && has_songs(s))
        .or_else(|| page.sections.iter().position(has_songs));
    if let Some(section) = index.map(|i| &mut page.sections[i]) {
        section.items.extend(tracks.into_iter().map(Item::Track));
    }
}

/// The most pages kept in memory; one shown again after being let go
/// loads again.
const MAX_PAGES: usize = 24;

/// How long Home stays as it was loaded: opened anew after that, it is
/// loaded again ([`App::renew_home`]).
const HOME_FRESH: Duration = Duration::from_secs(30 * 60);

/// The most songs whose lyrics (and their translations) are kept.
const MAX_LYRICS: usize = 30;
/// The most songs whose related pages are kept.
const MAX_RELATED: usize = 10;

/// A song's lyrics, asked for: its length, as the player or YouTube says,
/// tells it from other versions.
fn lyrics_request(track: &Track, duration: Option<f64>) -> Request {
    Request::Lyrics {
        video_id: track.video_id.clone(),
        title: track.title.clone(),
        artist: track.artists.clone(),
        album: track.album.clone(),
        duration,
    }
}

/// Makes room in a store of songs' things that holds `most`: when full,
/// it keeps only those of `keep` (what the page shows).
fn keep_only<V>(store: &mut HashMap<String, V>, most: usize, keep: &[String]) {
    if store.len() >= most {
        store.retain(|video_id, _| keep.contains(video_id));
    }
}

/// The most songs whose videos are remembered (see [`App::video_of`]).
const MAX_SONG_VIDEOS: usize = 500;

/// The most songs skipped in a row for problems of their own before the
/// queue stops: a few removed songs together are skipped, but a problem
/// every song has cannot run through the queue.
const MAX_SKIPS: usize = 5;

/// How long a notice shows: 3 s, as YouTube Music's, and 0.3 s to go.
const NOTICE_TIME: Duration = Duration::from_millis(3300);

/// The most often the settings and the queue are saved while no window is
/// open: as often as eframe saves them with one (every 30 s).
const HEADLESS_SAVE: Duration = Duration::from_secs(30);

/// How often YTFast, running without a window, looks at the song playing
/// (for the media overlay's time, and the queue to save). The player says
/// itself when a song ends, and media keys and the icon wake it at once.
const HEADLESS_PLAYING: Duration = Duration::from_secs(1);

/// The widest texture egui makes (see `raw_input_hook`). The covers are
/// far smaller.
const MAX_TEXTURE_SIDE: usize = 4096;

/// "YTFast 0.4.0 (abc1234)": the version, and the commit it was built from
/// ("+" when built with changes not yet committed).
pub const VERSION: &str = concat!(
    "YTFast ",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("YTFAST_COMMIT"),
    ")"
);

/// What choosing a song YouTube no longer offers says.
const UNAVAILABLE: &str = "This song is not available.";

/// The window's first size, and the least it can be made, in points.
/// Whether this is the demo opened out of the way (`YTFAST_DEMO_AWAY`,
/// which `tools/look/demo.ps1` sets), for whoever uses the computer
/// meanwhile: its window opens far left of every screen, is never given
/// the keyboard and has no button on the taskbar; its place is neither
/// read nor saved; the keyboard's media keys are left alone; and full
/// screen is only laid out, inside the window. Only the demo's icon by the
/// clock shows.
pub fn demo_away(demo: bool) -> bool {
    demo && std::env::var_os("YTFAST_DEMO_AWAY").is_some()
}

/// Where the demo's window opens out of the way: left of every screen.
pub const AWAY: [f32; 2] = [-12000.0, 0.0];

pub const WINDOW_SIZE: [f32; 2] = [1280.0, 820.0];
pub const MIN_WINDOW_SIZE: [f32; 2] = [960.0, 600.0];

/// Whether `key` went down in this frame. Its presses are taken out of the
/// frame's input, as egui's `consume_key` does, but those a key held down
/// sends again are not counted (`consume_key` counts them, some thirty a
/// second), so what asks this acts once for each press.
fn pressed_now(input: &mut egui::InputState, modifiers: egui::Modifiers, key: egui::Key) -> bool {
    let mut fresh = false;
    input.events.retain(|event| match event {
        egui::Event::Key {
            key: found,
            modifiers: with,
            pressed: true,
            repeat,
            ..
        } if *found == key && with.matches_logically(modifiers) => {
            fresh |= !*repeat;
            false
        }
        _ => true,
    });
    fresh
}

impl eframe::App for App {
    /// Runs before every frame, and also while the window is minimised or
    /// hidden, when eframe draws nothing: what keeps the music going (the
    /// next song, the media keys) must not wait for the window to show.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.background(ctx);
        self.ask_before_closing(ctx);
        // Keep the progress bar moving, and hear when the song ends, while
        // a song plays.
        if self.playback.state == PlayState::Playing && !self.audio_status.paused {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // The look chosen in Settings: egui's own colours follow it.
        self.wear_look();
        if self.styled != Some(self.settings.theme) {
            crate::theme::restyle(&ctx);
            self.styled = Some(self.settings.theme);
        }
        // A freshly installed version is up, its window drawn.
        self.acknowledge_update();
        self.say_at_start();
        // The helper waits for YTFast to end to install the update.
        if !self.restarting
            && self.updates.as_ref().map(crate::update::Updates::state)
                == Some(crate::update::State::Restarting)
        {
            self.restarting = true;
            self.quit_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.scrolling.apply(&ctx);
        self.mend_window_size(&ctx);
        self.script_fonts.check();
        self.images.get_mut().begin_frame(&ctx);
        self.shortcuts(&ctx);
        self.show_new_home(&ctx);
        self.say_still_signing_in(&ctx);
        self.want_song_extras();
        // Dynamic Background (and Glassy Blur) and Apple Music Refine: the
        // song's cover, blurred and slowly moving, behind everything, in
        // each look's colours (`dynamic::Wash`).
        if crate::theme::dynamic()
            || crate::theme::apple_refine()
            || (crate::theme::catalog_player() && self.now_playing)
        {
            crate::dynamic::paint(self, ui);
        }

        views::show(self, ui);
        views::guide::show(self, &ctx);
        self.apply_actions();
        self.sync_fullscreen(&ctx);
        // The player page is closed, or shows no video: its decoding rests.
        if !self.video_drawn.replace(false)
            && let Some(VideoShow {
                state: VideoState::Playing { video, .. },
                ..
            }) = &self.video
        {
            video.rest();
        }

        // A notice shows for a few seconds.
        if let Some((_, at)) = &self.notice {
            let left = NOTICE_TIME.saturating_sub(at.elapsed());
            if left.is_zero() {
                self.notice = None;
            } else {
                ctx.request_repaint_after(left);
            }
        }
    }

    /// egui sizes its text atlas (in memory and on the graphics card) as
    /// wide as the card allows, 16384 pixels on most: 4096 is plenty for
    /// one window's text and keeps it small.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // The stage's letters are large, and each style and each song has its
        // own: egui kept them all (300 MB after a round of the styles, more
        // with each song). A new width has it begin its picture anew.
        let song = self.playback.entry.as_ref().map(|entry| entry.id);
        let now = self.stage.then_some((self.settings.stage_kind, song));
        if now != self.letters_for {
            self.letters_for = now;
            self.letters_side ^= 16;
        }
        // eframe says it with a window's first frame only. What stands there
        // later is this one's own answer: behind another window eframe hands
        // each frame's input on to the next.
        if self.widest.is_none() {
            self.widest = raw_input
                .max_texture_side
                .map(|side| side.min(MAX_TEXTURE_SIDE));
        }
        raw_input.max_texture_side = self.widest.map(|side| side - self.letters_side);
        if std::mem::take(&mut self.drop_slash) {
            raw_input
                .events
                .retain(|e| !matches!(e, egui::Event::Text(text) if text == "/"));
        }
    }

    /// Where pages were scrolled to is not kept for the next run: a page
    /// opens at its top, as on YouTube Music.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.keep_window(storage);
        // What is changed in the demo is not kept: it is for trying things.
        if !self.demo {
            eframe::set_value(storage, "ytfast", self.settings.for_saving());
            // Where the music is, for the next run; one not yet taken up
            // (before signing in) is kept as it was.
            let left_off = self.left_off.clone().or_else(|| self.left_off());
            eframe::set_value(storage, LEFT_OFF_KEY, &left_off);
        }
    }
}

impl App {
    /// eframe has just written the window's place and size (it does before
    /// it asks the app to save). A minimised window's are Windows' own for
    /// it, far off every screen and as small as its title: a YTFast that
    /// quit or was closed while minimised (from the taskbar, by an update,
    /// as the computer shut down) opened small the next time, its size and
    /// that it was maximised forgotten. In their place stays what the
    /// window had before it was minimised; with nothing of the kind known,
    /// nothing, and the next window opens as a first one does.
    fn keep_window(&mut self, storage: &mut dyn eframe::Storage) {
        let key = crate::store::WINDOW_KEY;
        let Some(saved) = storage.get_string(key) else {
            return;
        };
        if !crate::store::minimised(&saved) {
            self.window_kept = Some(saved);
        } else if let Some(kept) = &self.window_kept {
            storage.set_string(key, kept.clone());
        } else {
            storage.remove_string(key);
        }
    }
}

/// What fastframe-shell does with the app between windows: a window
/// closed with "Keep playing when closed" on leaves YTFast running without
/// one, the music playing, until the icon, the Dock or another launch asks
/// for a window again, or its Quit ends it.
impl fastframe_shell::Resident for App {
    fn closed(&self) -> fastframe_shell::Closed {
        if self.hide_intent && !self.quit_requested {
            fastframe_shell::Closed::Hide
        } else {
            fastframe_shell::Closed::Quit
        }
    }

    fn window_gone(&mut self) {
        App::window_gone(self);
    }

    /// What a frame does to keep the music going, without drawing; then
    /// asleep until the player, the backend, a media key, the icon or
    /// another launch wakes it (the song playing looked at each second).
    fn headless_frame(&mut self, ctx: &egui::Context) -> fastframe_shell::Headless {
        use fastframe_shell::Headless;
        self.background(ctx);
        self.save_headless(false);
        // A version that is ready goes in while YTFast rests so; until it
        // may, the wait ends when it may.
        let update_in = self.update_while_hidden(Instant::now());
        if self.quit_requested {
            Headless::Quit
        } else if self.wants_show {
            Headless::Show
        } else if self.playback.state == PlayState::Playing && !self.audio_status.paused {
            Headless::WaitFor(HEADLESS_PLAYING)
        } else {
            Headless::WaitFor(update_in.unwrap_or(Duration::MAX))
        }
    }

    /// Started with the computer: no window, only the icon, when there is
    /// one to bring the window back with.
    fn start_hidden(&mut self) -> bool {
        if !self.has_tray {
            return false;
        }
        // A Mac's menu bar item, made without bringing YTFast forward.
        if let Some(tray) = &mut self.tray {
            tray.create_item();
        }
        // A version installed just now is up: no window to wait for.
        self.acknowledge_update();
        true
    }

    fn shutdown(&mut self) {
        App::shutdown(self);
    }
}

/// A window around the app (fastframe-shell): eframe drops it with the
/// window, handing the app back to the shell, which runs it on without a
/// window or ends it.
pub struct AppWindow {
    app: fastframe_shell::Held<App>,
    /// Over the window until its first picture is drawn.
    curtain: Option<ytfast_window::Curtain>,
}

impl AppWindow {
    pub fn new(app: fastframe_shell::Held<App>, curtain: Option<ytfast_window::Curtain>) -> Self {
        Self { app, curtain }
    }
}

/// Lifts what covers a new window once its first frame is drawn and handed
/// over (egui counts whole frames, however often it runs one), and asks for
/// the next frame until then.
fn lift_when_drawn<T>(ctx: &egui::Context, curtain: &mut Option<T>) {
    if curtain.is_none() {
        return;
    }
    if ctx.cumulative_frame_nr() >= 1 {
        *curtain = None;
    } else {
        ctx.request_repaint();
    }
}

impl eframe::App for AppWindow {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        lift_when_drawn(ctx, &mut self.curtain);
        eframe::App::logic(&mut *self.app, ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        eframe::App::ui(&mut *self.app, ui, frame);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        eframe::App::raw_input_hook(&mut *self.app, ctx, raw_input);
    }

    fn persist_egui_memory(&self) -> bool {
        eframe::App::persist_egui_memory(&*self.app)
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::App::save(&mut *self.app, storage);
    }
}

/// Opens a folder in the system's file browser.
fn open_folder(path: &std::path::Path) {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::fs::create_dir_all(path);
    if let Err(e) = std::process::Command::new(program).arg(path).spawn() {
        log::warn!("could not open the folder: {e}");
    }
}

/// Opens a web page in the default browser.
fn open_link(url: &str) {
    let mut command = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(windows) {
        std::process::Command::new("explorer")
    } else {
        std::process::Command::new("xdg-open")
    };
    if let Err(e) = command.arg(url).spawn() {
        log::warn!("could not open the page: {e}");
    }
}

/// Where Firefox is offered, and where the sign-in YTFast borrows is made.
const FIREFOX_PAGE: &str = "https://www.mozilla.org/firefox/new/";
const MUSIC_PAGE: &str = "https://music.youtube.com/";

/// Opens `url` in `browser`, whatever the computer's own is: the sign-in
/// must be made in the browser YTFast reads. On Windows that is Firefox:
/// its program where its installer puts it, else by its name (the Microsoft
/// Store's copy answers to it), else the computer's own browser.
fn open_in(browser: Browser, url: &str) {
    if cfg!(windows) {
        let folders = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"];
        let program = folders
            .iter()
            .filter_map(std::env::var_os)
            .map(|folder| {
                std::path::PathBuf::from(folder)
                    .join("Mozilla Firefox")
                    .join("firefox.exe")
            })
            .find(|program| program.exists());
        if let Some(program) = program {
            if let Err(e) = std::process::Command::new(program).arg(url).spawn() {
                log::warn!("could not open Firefox: {e}");
            }
            return;
        }
        let mut by_name = std::process::Command::new("cmd");
        by_name.args(["/C", "start", "", "firefox", url]);
        #[cfg(windows)]
        {
            // No console window flashes up for the command.
            use std::os::windows::process::CommandExt;
            by_name.creation_flags(0x0800_0000);
        }
        if by_name.spawn().is_ok() {
            return;
        }
    } else if cfg!(target_os = "macos") {
        let app = match browser {
            Browser::Brave => "Brave Browser",
            other => other.label(),
        };
        let opened = std::process::Command::new("open")
            .args(["-a", app, url])
            .status();
        if opened.is_ok_and(|status| status.success()) {
            return;
        }
    }
    open_link(url);
}

/// Opens System Settings at Full Disk Access. A Mac has no question an app
/// can ask for this permission; showing its switch is the nearest thing.
fn open_full_disk_access() {
    let page = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
    if let Err(e) = std::process::Command::new("open").arg(page).spawn() {
        log::warn!("could not open System Settings: {e}");
    }
}

#[cfg(test)]
mod tests {
    //! The app's own rules, with stand-ins for the backend and the player:
    //! what it asks for is read back, and answers are handed to it as the
    //! next frame would take them in.

    use super::*;
    use crate::backend::{Failure, Ready};
    use ytfast_core::read::SuggestedWords;

    mod guide;
    mod linked;
    mod opening;
    mod queue;
    mod sharing;
    mod stage;
    mod station;
    mod tune;

    struct Harness {
        app: App,
        ctx: egui::Context,
        requests: tokio::sync::mpsc::UnboundedReceiver<Request>,
        events: std::sync::mpsc::Sender<Event>,
        commands: std::sync::mpsc::Receiver<Command>,
    }

    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            let (backend, requests, events) = Backend::for_tests();
            let (audio, commands) = Audio::for_tests();
            let fonts = crate::theme::install(&ctx);
            let app = App::with(backend, audio, None, fonts, Settings::default(), false);
            let mut harness = Self {
                app,
                ctx,
                requests,
                events,
                commands,
            };
            // What starting up sent.
            harness.requests();
            harness.commands();
            harness
        }

        /// Hands the app an answer, and lets it take it in.
        fn answer(&mut self, event: Event) {
            self.events.send(event).expect("the app is listening");
            self.frame();
        }

        /// The start of a frame: answers and the player's news are taken in.
        fn frame(&mut self) {
            self.app.handle_events();
        }

        fn act(&mut self, action: Action) {
            self.app.apply(action);
        }

        /// What the app has asked the backend for since the last look.
        fn requests(&mut self) -> Vec<Request> {
            std::iter::from_fn(|| self.requests.try_recv().ok()).collect()
        }

        /// What the app has told the player since the last look.
        fn commands(&mut self) -> Vec<Command> {
            self.commands.try_iter().collect()
        }

        /// The queue entry playing (or being got ready), and its song.
        fn entry(&self) -> (u64, &str) {
            let entry = self.app.playback.entry.as_ref().expect("a song");
            (entry.id, entry.track.video_id.as_str())
        }

        /// Plays `songs` from the first, and lets it get ready.
        fn play(&mut self, songs: &[&str]) {
            self.act(Action::PlayTracks {
                tracks: songs.iter().map(|id| song(id)).collect(),
                start: 0,
                source: None,
            });
            self.ready();
        }

        /// The song being got ready is ready.
        fn ready(&mut self) {
            let (entry, _) = self.entry();
            self.answer(Event::Prepared {
                entry,
                video_id: self.app.playback.version.clone().unwrap_or_default(),
                result: Ok(ready()),
            });
        }
    }

    fn song(id: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: id.to_uppercase(),
            duration_seconds: Some(200),
            ..Track::default()
        }
    }

    fn ready() -> Ready {
        Ready {
            data: ytfast_core::stream::SongData::complete(Vec::new()),
            gain: 1.0,
            info: PlayerInfo::default(),
            format: "test".into(),
            premium: true,
            length: Some(200.0),
            find_time: Duration::ZERO,
            start_time: Duration::ZERO,
            direct: true,
        }
    }

    fn failed(song_only: bool) -> Result<Ready, Failure> {
        Err(Failure {
            message: "no".into(),
            song_only,
        })
    }

    fn plays(commands: &[Command]) -> usize {
        commands
            .iter()
            .filter(|c| matches!(c, Command::Play { .. }))
            .count()
    }

    /// The whole window drawn in the Dynamic Background theme, without a
    /// real window: the sign-in screen; signed in with a song playing,
    /// the pointer resting all over the window (what shows only under
    /// it); Settings; the player page's three tabs; a dialog and a toast.
    /// Nothing may fail, and every frame draws something.
    #[test]
    fn the_dynamic_background_theme_draws_every_part_of_the_window() {
        use crate::theme::Theme;
        let mut h = Harness::new();
        h.app.settings.theme = Theme::DynamicBackground;
        let size = egui::vec2(1280.0, 820.0);
        let draw = |h: &mut Harness, pointer: Option<egui::Pos2>| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            if let Some(at) = pointer {
                input.events.push(egui::Event::PointerMoved(at));
            }
            let app = &h.app;
            let mut output = h.ctx.run_ui(input, |ui| {
                crate::theme::set(app.settings.theme);
                crate::dynamic::paint(app, ui);
                views::show(app, ui);
            });
            assert!(!output.shapes.is_empty());
            // No window takes the frame's new textures here.
            output.textures_delta.clear();
        };

        // Signed out: the sign-in screen.
        assert!(!matches!(h.app.auth, Auth::SignedIn { .. }));
        draw(&mut h, None);
        draw(&mut h, Some(egui::pos2(640.0, 400.0)));

        // Signed in, a song playing, the pointer resting everywhere.
        h.app.auth = Auth::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
        };
        h.play(&["a", "b", "c"]);
        for y in (8..820).step_by(48) {
            for x in (8..1280).step_by(96) {
                draw(&mut h, Some(egui::pos2(x as f32, y as f32)));
            }
        }
        h.act(Action::Navigate(Route::Settings));
        draw(&mut h, None);

        // The player page, each tab, as it rises.
        h.app.now_playing = true;
        for tab in [NpTab::UpNext, NpTab::Lyrics, NpTab::Related] {
            h.app.np_tab = tab;
            for x in [700.0, 1000.0, 1200.0] {
                draw(&mut h, Some(egui::pos2(x, 300.0)));
            }
        }

        // A dialog, and a toast.
        h.app.now_playing = false;
        h.act(Action::OpenDialog(Dialog::NewPlaylist {
            name: String::new(),
            description: String::new(),
            privacy: ytfast_core::library::Privacy::Private,
            songs: Vec::new(),
            source: None,
            collaborate: false,
        }));
        h.app.notice = Some(("Added to the queue".into(), Instant::now()));
        draw(&mut h, None);
        draw(&mut h, Some(egui::pos2(640.0, 400.0)));
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// Better Lyrics' looks (Apple Music Refine, Glassy Blur, Darky) draw
    /// every part of the window too: Home with a song playing and the
    /// pointer resting across it, Settings, the player page with each tab,
    /// and a dialog; and their background arrives from the backend as asked.
    #[test]
    fn better_lyrics_looks_draw_every_part_of_the_window() {
        use crate::theme::Theme;
        for look in [Theme::AppleMusicRefine, Theme::GlassyBlur, Theme::Darky] {
            let mut h = Harness::new();
            h.app.settings.theme = look;
            h.app.auth = Auth::SignedIn {
                name: "Listener".into(),
                handle: None,
                photo: None,
            };
            h.play(&["a", "b", "c"]);
            if let Some(entry) = h.app.playback.entry.as_mut() {
                entry.track.thumbnail = Some(ytfast_core::read::Thumb {
                    url: "https://lh3.googleusercontent.com/cover=w544-h544".into(),
                    width: 544,
                    height: 544,
                });
            }
            let size = egui::vec2(1280.0, 820.0);
            let draw = |h: &mut Harness, pointer: Option<egui::Pos2>| {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                if let Some(at) = pointer {
                    input.events.push(egui::Event::PointerMoved(at));
                }
                let app = &h.app;
                let mut output = h.ctx.run_ui(input, |ui| {
                    crate::theme::set(app.settings.theme);
                    // As the window paints them: Glassy Blur and Apple
                    // Music Refine on Dynamic Background's background.
                    if crate::theme::dynamic() || crate::theme::apple_refine() {
                        crate::dynamic::paint(app, ui);
                    }
                    views::show(app, ui);
                });
                assert!(!output.shapes.is_empty(), "{look:?}");
                output.textures_delta.clear();
            };
            for y in (8..820).step_by(96) {
                for x in (8..1280).step_by(160) {
                    draw(&mut h, Some(egui::pos2(x as f32, y as f32)));
                }
            }
            h.act(Action::Navigate(Route::Settings));
            draw(&mut h, None);
            h.app.now_playing = true;
            for tab in [NpTab::UpNext, NpTab::Lyrics, NpTab::Related] {
                h.app.np_tab = tab;
                draw(&mut h, Some(egui::pos2(1000.0, 300.0)));
            }
            // And in full screen.
            h.app.fullscreen = true;
            draw(&mut h, Some(egui::pos2(1000.0, 300.0)));
            h.app.fullscreen = false;
            h.app.now_playing = false;
            h.act(Action::OpenDialog(Dialog::NewPlaylist {
                name: String::new(),
                description: String::new(),
                privacy: ytfast_core::library::Privacy::Private,
                songs: Vec::new(),
                source: None,
                collaborate: false,
            }));
            draw(&mut h, Some(egui::pos2(640.0, 400.0)));
            // Its background was asked for, for the playing song's cover.
            if crate::better_lyrics::recipe(look).is_some() {
                let asked = h
                    .requests()
                    .into_iter()
                    .any(|r| matches!(r, Request::Backdrop { look: asked, .. } if asked == look));
                assert!(asked, "{look:?}: no background asked for");
            }
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// A window of the app with the pointer worked by hand: each frame is
    /// drawn as the window would (1280 by 820, a tenth of a second apart),
    /// its actions applied, and what screen readers see kept, so a test
    /// can find a control by its name and press or drag it.
    struct Window {
        h: Harness,
        time: f64,
        /// The window's inside, in points.
        size: egui::Vec2,
        named: Vec<(String, egui::Rect)>,
        /// Words on screen (egui's labels, which screen readers get as a
        /// value, not a name).
        texts: Vec<String>,
        /// What the frames asked of the window (close it, move it...).
        commands: Vec<egui::ViewportCommand>,
        /// The pointer's look after the last frame.
        cursor: egui::CursorIcon,
        /// The window says it is maximized.
        maximized: bool,
        /// What the last frame drew.
        shapes: Vec<egui::Shape>,
        /// How soon it asked for the next one.
        next: Duration,
    }

    impl Window {
        fn new(theme: crate::theme::Theme) -> Self {
            let mut h = Harness::new();
            h.ctx.enable_accesskit();
            h.app.settings.theme = theme;
            h.app.auth = Auth::SignedIn {
                name: "Listener".into(),
                handle: None,
                photo: None,
            };
            Self {
                h,
                time: 0.0,
                size: egui::vec2(1280.0, 820.0),
                named: Vec::new(),
                texts: Vec::new(),
                commands: Vec::new(),
                cursor: egui::CursorIcon::Default,
                maximized: false,
                shapes: Vec::new(),
                next: Duration::MAX,
            }
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let app = &self.h.app;
            let mut output = self.h.ctx.run_ui(input, |ui| {
                crate::theme::set(app.settings.theme);
                if crate::theme::dynamic() {
                    crate::dynamic::paint(app, ui);
                }
                views::show(app, ui);
            });
            output.textures_delta.clear();
            self.shapes = output.shapes.into_iter().map(|s| s.shape).collect();
            self.cursor = output.platform_output.cursor_icon;
            let viewports = output.viewport_output.values();
            let next = viewports.map(|viewport| viewport.repaint_delay).min();
            self.next = next.unwrap_or(Duration::MAX);
            self.commands.extend(
                output
                    .viewport_output
                    .values()
                    .flat_map(|viewport| viewport.commands.iter().cloned()),
            );
            let update = output.platform_output.accesskit_update;
            self.texts = update
                .iter()
                .flat_map(|update| &update.nodes)
                .filter_map(|(_, node)| node.value().map(str::to_string))
                .collect();
            self.named = update
                .map(|update| {
                    update
                        .nodes
                        .into_iter()
                        .filter_map(|(_, node)| {
                            let b = node.bounds()?;
                            let rect = egui::Rect::from_min_max(
                                egui::pos2(b.x0 as f32, b.y0 as f32),
                                egui::pos2(b.x1 as f32, b.y1 as f32),
                            );
                            Some((node.label()?.to_string(), rect))
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.h.app.apply_actions();
        }

        /// A frame in which the window is asked to close (its ×, Alt+F4),
        /// as `App::logic` takes it: what the app told the window.
        fn close_request(&mut self) -> Vec<egui::ViewportCommand> {
            self.time += 0.1;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 820.0),
                )),
                time: Some(self.time),
                ..Default::default()
            };
            input.viewports.insert(
                egui::ViewportId::ROOT,
                egui::ViewportInfo {
                    events: vec![egui::ViewportEvent::Close],
                    ..Default::default()
                },
            );
            let app = &mut self.h.app;
            let mut output = self
                .h
                .ctx
                .run_ui(input, |ui| app.ask_before_closing(ui.ctx()));
            output.textures_delta.clear();
            output
                .viewport_output
                .values()
                .flat_map(|viewport| viewport.commands.iter().cloned())
                .collect()
        }

        /// `key` pressed, in a frame run as the window runs one: the
        /// shortcuts, the views, the actions, full screen. What the app
        /// told the window.
        fn press(&mut self, key: egui::Key) -> Vec<egui::ViewportCommand> {
            self.time += 0.1;
            let down = |pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 820.0),
                )),
                time: Some(self.time),
                events: vec![down(true), down(false)],
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .maximized = Some(self.maximized);
            let app = &mut self.h.app;
            let mut output = self.h.ctx.run_ui(input, |ui| {
                app.shortcuts(ui.ctx());
                crate::theme::set(app.settings.theme);
                views::show(app, ui);
                app.apply_actions();
                app.sync_fullscreen(ui.ctx());
            });
            output.textures_delta.clear();
            output
                .viewport_output
                .values()
                .flat_map(|viewport| viewport.commands.iter().cloned())
                .collect()
        }

        /// `key` held down for `frames` frames, each run as `press` runs
        /// one: the key goes down once and then sends itself again, as a
        /// keyboard does (egui marks those itself), with the character it
        /// types, when it types one.
        fn hold(
            &mut self,
            key: egui::Key,
            modifiers: egui::Modifiers,
            typed: Option<&str>,
            frames: usize,
        ) {
            for _ in 0..frames {
                let mut events = vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }];
                events.extend(typed.map(|text| egui::Event::Text(text.into())));
                self.keys(events);
            }
        }

        /// `key` let go.
        fn release(&mut self, key: egui::Key) {
            let up = egui::Event::Key {
                key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            self.keys(vec![up]);
        }

        /// A frame with these key events, run as the window runs one: the
        /// shortcuts, the views, the actions.
        fn keys(&mut self, events: Vec<egui::Event>) {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 820.0),
                )),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let app = &mut self.h.app;
            let mut output = self.h.ctx.run_ui(input, |ui| {
                app.shortcuts(ui.ctx());
                crate::theme::set(app.settings.theme);
                views::show(app, ui);
                app.apply_actions();
            });
            output.textures_delta.clear();
        }

        /// A click on the control named `name`, and time to answer it.
        fn press_named(&mut self, name: &str) {
            let at = self.find(name, 0).center();
            self.click(at);
            self.settle();
        }

        /// The largest control named `name` (the cover, beside the
        /// player bar's button of the same name).
        fn largest(&self, name: &str) -> egui::Rect {
            self.named
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, rect)| *rect)
                .max_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap_or_else(|| panic!("no {name}"))
        }

        /// Frames enough for anything sliding or fading to settle.
        fn settle(&mut self) {
            for _ in 0..6 {
                self.frame(Vec::new());
            }
        }

        /// Where the control named `name` is, the `nth` one so named (from
        /// the top).
        fn find(&self, name: &str, nth: usize) -> egui::Rect {
            let mut found: Vec<egui::Rect> = self
                .named
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, r)| *r)
                .collect();
            found.sort_by(|a, b| a.top().total_cmp(&b.top()));
            *found
                .get(nth)
                .unwrap_or_else(|| panic!("nothing named {name} on screen"))
        }

        fn point(&mut self, at: egui::Pos2) {
            self.frame(vec![egui::Event::PointerMoved(at)]);
        }

        fn button(&mut self, at: egui::Pos2, pressed: bool) {
            self.frame(vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }

        fn click(&mut self, at: egui::Pos2) {
            self.point(at);
            self.button(at, true);
            self.button(at, false);
            self.frame(Vec::new());
        }

        /// A right-click at `at`.
        fn right_click(&mut self, at: egui::Pos2) {
            self.point(at);
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            self.frame(Vec::new());
        }

        fn shows(&self, name: &str) -> bool {
            self.named.iter().any(|(n, _)| n == name)
        }

        /// Whether these words show (as words, not a control's name).
        fn says(&self, words: &str) -> bool {
            self.texts.iter().any(|t| t == words)
        }

        /// A frame with the wheel turned (points, as a touchpad's) at `at`.
        fn wheel(&mut self, at: egui::Pos2, dy: f32) {
            self.wheel_by(at, egui::vec2(0.0, dy));
        }

        /// A frame with a touchpad's two fingers moved by `delta` (points;
        /// sideways too) at `at`.
        fn wheel_by(&mut self, at: egui::Pos2, delta: egui::Vec2) {
            self.frame(vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta,
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
    }

    /// Home twenty shelves long, shown in a test window, and its loading.
    fn long_home(w: &mut Window) -> u64 {
        w.h.act(Action::Navigate(Route::Home));
        w.h.app.load(Route::Home);
        let load =
            w.h.requests()
                .into_iter()
                .filter_map(|r| match r {
                    Request::Page {
                        route: Route::Home,
                        load,
                        ..
                    } => Some(load),
                    _ => None,
                })
                .last()
                .expect("Home is asked for");
        let shelves = (0..20)
            .map(|n| Section {
                title: format!("Shelf {n}"),
                items: (0..3)
                    .map(|i| Item::Track(song(&format!("s{n}-{i}"))))
                    .collect(),
                ..Section::default()
            })
            .collect();
        w.h.answer(Event::Page(
            Route::Home,
            load,
            Ok(Page {
                sections: shelves,
                ..Page::default()
            }),
        ));
        load
    }

    fn asked_for_more(w: &mut Window) -> usize {
        w.h.requests()
            .into_iter()
            .filter(|r| {
                matches!(
                    r,
                    Request::MoreResults {
                        route: Route::Home,
                        ..
                    }
                )
            })
            .count()
    }

    /// A long Home at the owner's window (1707 by 1019 at 150%), its covers
    /// as large as YouTube's there (360 by 360): scrolled down to its end,
    /// back to its top and down again, it asks for each cover once, as the
    /// window keeps them all. With room for only 32 MB of covers it let go
    /// of most and asked again on every pass; downloaded again, they came
    /// in late, and the owner found such scrolls lagging.
    #[test]
    fn a_long_home_keeps_its_covers_when_scrolled_back_and_forth() {
        use ytfast_core::read::{Card, CardLook, Shape, Thumb};
        let mut h = Harness::new();
        h.app.auth = Auth::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
        };
        h.ctx.set_pixels_per_point(1.5);
        h.act(Action::Navigate(Route::Home));
        h.app.load(Route::Home);
        let load = h
            .requests()
            .into_iter()
            .filter_map(|r| match r {
                Request::Page {
                    route: Route::Home,
                    load,
                    ..
                } => Some(load),
                _ => None,
            })
            .last()
            .expect("Home is asked for");
        let card = |n: usize, i: usize| {
            Item::Card(Card {
                menu: None,
                title: format!("Album {n}-{i}"),
                subtitle: "Album • Artist".into(),
                thumbnail: Some(Thumb {
                    url: format!("https://lh3.googleusercontent.com/c{n}x{i}=w226-h226-l90-rj"),
                    width: 226,
                    height: 226,
                }),
                round: false,
                open: None,
                play: None,
                podcast: None,
                look: CardLook::default(),
            })
        };
        let sections = (0..15)
            .map(|n| Section {
                title: format!("Shelf {n}"),
                shape: Shape::Carousel,
                items: (0..12).map(|i| card(n, i)).collect(),
                ..Section::default()
            })
            .collect();
        h.answer(Event::Page(
            Route::Home,
            load,
            Ok(Page {
                sections,
                ..Page::default()
            }),
        ));
        let mut asked: HashMap<String, usize> = HashMap::new();
        let mut time = 0.0;
        // Frames as the window draws them, the wheel turned `dy` in each,
        // until the page stops moving; covers answered as YouTube's.
        let mut scroll = |h: &mut Harness, asked: &mut HashMap<String, usize>, dy: f32| {
            let (mut still, mut last) = (0, f32::NAN);
            for _ in 0..2000 {
                time += 1.0 / 60.0;
                h.frame();
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1707.0, 1019.0),
                    )),
                    time: Some(time),
                    events: vec![
                        egui::Event::PointerMoved(egui::pos2(900.0, 500.0)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, dy),
                            phase: egui::TouchPhase::Move,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                };
                let app = &h.app;
                let mut output = h.ctx.run_ui(input, |ui| {
                    crate::theme::set(app.settings.theme);
                    app.images.borrow_mut().begin_frame(ui.ctx());
                    views::show(app, ui);
                });
                output.textures_delta.clear();
                h.app.apply_actions();
                for request in h.requests() {
                    match request {
                        Request::Image(url) => {
                            *asked.entry(url.clone()).or_default() += 1;
                            let cover = egui::ColorImage::new(
                                [360, 360],
                                vec![egui::Color32::GRAY; 360 * 360],
                            );
                            let picture = crate::backend::Picture::new(cover);
                            h.events.send(Event::Image(url, Some(picture))).unwrap();
                        }
                        Request::MoreResults { route, load } => {
                            let none = Event::MoreSections {
                                route,
                                load,
                                sections: Vec::new(),
                                done: true,
                            };
                            h.events.send(none).unwrap();
                        }
                        _ => {}
                    }
                }
                let now = h.app.page_offset.get();
                still = if now == last { still + 1 } else { 0 };
                last = now;
                if still >= 30 {
                    break;
                }
            }
        };
        scroll(&mut h, &mut asked, -60.0);
        let end = h.app.page_offset.get();
        scroll(&mut h, &mut asked, 600.0);
        assert!(h.app.page_offset.get() < 1.0, "back at the top");
        scroll(&mut h, &mut asked, -300.0);
        assert!(
            (h.app.page_offset.get() - end).abs() < 1.0,
            "at the end again"
        );
        // More covers were shown than 32 MB holds...
        let covers = asked.len();
        assert!(covers * 360 * 360 * 4 > 32 * 1024 * 1024, "{covers} covers");
        // ...and none was asked for twice.
        let again = asked.values().filter(|n| **n > 1).count();
        assert_eq!(again, 0, "{again} of {covers} covers asked for again");
    }

    /// A sideways swipe of two fingers on a touchpad goes Back (swiped
    /// right) and Forward (swiped left), as in a browser, once let go
    /// full, an arrow showing how far meanwhile; a wheel turned sideways by
    /// Shift goes nowhere.
    #[test]
    fn a_sideways_swipe_goes_back_and_forward() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        long_home(&mut w);
        w.settle();
        let route = Route::browse("VLPLx".into(), None);
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        let page = Page {
            sections: vec![Section {
                items: ["a", "b", "c"].map(|v| Item::Track(song(v))).to_vec(),
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(route.clone(), load, Ok(page)));
        w.settle();
        let at = egui::pos2(700.0, 400.0);
        for _ in 0..6 {
            w.wheel_by(at, egui::vec2(60.0, 0.0));
        }
        // Not while the fingers are on the pad: the arrow shows how far.
        assert_eq!(w.h.app.route, route);
        assert!(w.shows("Swiping back"));
        // Let go: Back.
        w.settle();
        assert_eq!(w.h.app.route, Route::Home);
        assert!(!w.shows("Swiping back"));
        // Swiped left: Forward again.
        for _ in 0..6 {
            w.wheel_by(at, egui::vec2(-60.0, 0.0));
        }
        w.settle();
        assert_eq!(w.h.app.route, route);
        // The wheel turned sideways by Shift: nowhere.
        for _ in 0..6 {
            w.frame(vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 60.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::SHIFT,
                },
            ]);
        }
        w.settle();
        assert_eq!(w.h.app.route, route);
    }

    /// A swipe that starts over a shelf that can scroll that way is the
    /// shelf's: it scrolls, and the page stays. At the shelf's end, a new
    /// swipe goes on to the page, as in a browser.
    #[test]
    fn a_swipe_over_a_shelf_scrolls_the_shelf() {
        use ytfast_core::read::{Card, CardLook, Shape, Thumb};
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        long_home(&mut w);
        w.settle();
        w.h.act(Action::Navigate(Route::Explore));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("Explore is asked for");
        let cards = (0..12)
            .map(|i| {
                Item::Card(Card {
                    menu: None,
                    title: format!("Card {i}"),
                    subtitle: "Album".into(),
                    // Albums' covers (without, they are Explore's buttons).
                    thumbnail: Some(Thumb {
                        url: format!("https://example.com/c{i}.jpg"),
                        width: 226,
                        height: 226,
                    }),
                    round: false,
                    open: None,
                    play: None,
                    podcast: None,
                    look: CardLook::default(),
                })
            })
            .collect();
        let page = Page {
            sections: vec![Section {
                title: "A shelf".into(),
                shape: Shape::Carousel,
                items: cards,
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(Route::Explore, load, Ok(page)));
        w.settle();
        let card = w.find("Card 3", 0);
        let at = card.center();
        // Swiped left over the shelf: it scrolls on.
        for _ in 0..6 {
            w.wheel_by(at, egui::vec2(-60.0, 0.0));
        }
        w.settle();
        assert!(w.find("Card 3", 0).left() < card.left() - 200.0);
        // Swiped right over it: it scrolls back, and the page stays.
        for _ in 0..6 {
            w.wheel_by(at, egui::vec2(60.0, 0.0));
        }
        w.settle();
        assert_eq!(w.h.app.route, Route::Explore);
        assert!((w.find("Card 3", 0).left() - card.left()).abs() < 1.0);
        // At its start now, a new swipe right goes Back.
        for _ in 0..6 {
            w.wheel_by(at, egui::vec2(60.0, 0.0));
        }
        w.settle();
        assert_eq!(w.h.app.route, Route::Home);
    }

    /// Home's next shelves are asked for three screens before its end
    /// comes into view, not at its top.
    #[test]
    fn home_asks_for_more_before_its_end_shows() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        long_home(&mut w);
        w.settle();
        assert_eq!(asked_for_more(&mut w), 0, "at the top");
        // Scrolled on until the end is near, not yet in view.
        let at = egui::pos2(700.0, 400.0);
        let mut asked = 0;
        for _ in 0..40 {
            w.wheel(at, -60.0);
            asked += asked_for_more(&mut w);
            if asked > 0 {
                break;
            }
        }
        assert_eq!(asked, 1);
        // The end was not yet near the view: well over a third of a
        // screen of the page was still to come.
        let asked_at = w.h.app.page_offset.get();
        for _ in 0..40 {
            w.wheel(at, -60.0);
        }
        assert!(
            w.h.app.page_offset.get() - asked_at > 300.0,
            "asked at {asked_at}, the end at {}",
            w.h.app.page_offset.get()
        );
    }

    /// Home scrolled to its end, and on; then three more shelves arrive.
    /// Returns where the end was.
    fn home_at_its_end_then_more(w: &mut Window) -> f32 {
        let load = long_home(w);
        w.settle();
        let at = egui::pos2(700.0, 400.0);
        let mut last = -1.0;
        for _ in 0..80 {
            w.wheel(at, -120.0);
            let now = w.h.app.page_offset.get();
            if now == last {
                break;
            }
            last = now;
        }
        let end = w.h.app.page_offset.get();
        w.h.requests();
        w.h.answer(Event::MoreSections {
            route: Route::Home,
            load,
            sections: (20..23)
                .map(|n| Section {
                    title: format!("Shelf {n}"),
                    items: (0..3)
                        .map(|i| Item::Track(song(&format!("s{n}-{i}"))))
                        .collect(),
                    ..Section::default()
                })
                .collect(),
            done: true,
        });
        end
    }

    /// A fast flick that reached Home's end before its next shelves came
    /// glides on into them once they arrive, as a long document scrolls on
    /// (the owner found it pausing at each batch, then going on).
    #[test]
    fn a_glide_goes_on_into_shelves_that_arrived() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        let end = home_at_its_end_then_more(&mut w);
        let at = egui::pos2(700.0, 400.0);
        // A glide dying away: each movement smaller than the one before.
        for dy in [-90.0, -70.0, -50.0, -35.0, -20.0, -12.0, -6.0] {
            w.wheel(at, dy);
        }
        assert!(
            w.h.app.page_offset.get() > end + 100.0,
            "glided on from {end} to {}",
            w.h.app.page_offset.get()
        );
    }

    /// Scrolling on without a pause (the wheel turned on, fingers moving on
    /// the touchpad) goes on into the shelves that arrived, as a browser's:
    /// the owner found the page stuck at the end of each batch, as if it
    /// slowed there, until they stopped scrolling.
    #[test]
    fn scrolling_on_goes_into_shelves_that_arrived() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        let end = home_at_its_end_then_more(&mut w);
        let at = egui::pos2(700.0, 400.0);
        for _ in 0..3 {
            w.wheel(at, -120.0);
        }
        assert!(
            w.h.app.page_offset.get() > end + 100.0,
            "scrolled on from {end} to {}",
            w.h.app.page_offset.get()
        );
    }

    /// In every theme, a right-click on the player bar (not on its
    /// buttons) opens the playing song's menu, as its ⋮ does.
    #[test]
    fn a_right_click_on_the_player_bar_opens_the_songs_menu() {
        use crate::theme::Theme;
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a", "b", "c"]);
            w.settle();
            assert!(!w.shows("Start mix"), "{theme:?}");
            // Just after Next, on the bar itself.
            let next = w.find("Next", 0);
            w.right_click(egui::pos2(next.right() + 16.0, next.center().y));
            assert!(w.shows("Start mix"), "{theme:?}");
            // A left-click there still opens the player page.
            assert!(!w.h.app.now_playing, "{theme:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// In Up next, a row shows the open hand (it is dragged to a new
    /// place), its cover too; its ⋮ shows the pointing hand.
    #[test]
    fn up_next_shows_a_hand_over_its_menu_button() {
        use crate::theme::Theme;
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a", "b", "c"]);
            w.h.app.now_playing = true;
            w.h.app.np_tab = NpTab::UpNext;
            w.settle();
            let b = w.find("B", 0);
            w.point(b.center());
            w.frame(Vec::new());
            assert_eq!(w.cursor, egui::CursorIcon::Grab, "{theme:?}");
            // Its cover, at its left.
            w.point(egui::pos2(b.left() + 30.0, b.center().y));
            w.frame(Vec::new());
            assert_eq!(w.cursor, egui::CursorIcon::Grab, "{theme:?}");
            let more = w.find("More actions", 0);
            assert!(b.contains_rect(more), "{theme:?} {b:?} {more:?}");
            w.point(more.center());
            w.frame(Vec::new());
            assert_eq!(w.cursor, egui::CursorIcon::PointingHand, "{theme:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// In every look, a song dragged in Up next lands where it is let go;
    /// the rows are YouTube Music's (56 high, 1 between), Premium's 64 high
    /// and 2 apart.
    #[test]
    fn a_song_dragged_in_up_next_lands_where_it_is_let_go() {
        use crate::theme::Theme;
        for (theme, pitch) in [
            (Theme::YouTubeMusic, 57.0),
            (Theme::Premium, 66.0),
            (Theme::DynamicBackground, 57.0),
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a", "b", "c", "d", "e"]);
            w.h.app.now_playing = true;
            w.h.app.np_tab = NpTab::UpNext;
            w.settle();
            let b = w.find("B", 0);
            let d = w.find("D", 0);
            assert!(
                (d.top() - b.top() - 2.0 * pitch).abs() < 0.5,
                "{theme:?} {b:?} {d:?}"
            );
            // B picked up and carried down to D's upper half: it goes
            // before D.
            let from = b.center();
            w.point(from);
            w.button(from, true);
            for step in 1..=8 {
                let y = from.y + (d.top() + 12.0 - from.y) * step as f32 / 8.0;
                w.point(egui::pos2(from.x, y));
            }
            let to = egui::pos2(from.x, d.top() + 12.0);
            w.button(to, false);
            w.frame(Vec::new());
            let order: Vec<&str> =
                w.h.app
                    .queue
                    .entries()
                    .iter()
                    .map(|e| e.track.video_id.as_str())
                    .collect();
            assert_eq!(order, ["a", "c", "b", "d", "e"], "{theme:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// In Dynamic Background, a playlist's song is ticked by its tick box
    /// (shown under the pointer), which brings up the bar of what can be
    /// done with ticked songs; ticked again, it is let go.
    #[test]
    fn a_song_is_ticked_by_its_tick_box() {
        let mut w = Window::new(crate::theme::Theme::DynamicBackground);
        let route = Route::browse("VLPLx".into(), None);
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        let page = Page {
            sections: vec![Section {
                items: ["a", "b", "c"].map(|v| Item::Track(song(v))).to_vec(),
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(route, load, Ok(page)));
        w.settle();
        // Under the pointer, B's row shows its tick box.
        let row = w.find("B", 0);
        w.point(row.center());
        w.frame(Vec::new());
        let tick = w.find("Tick B", 0);
        assert!(row.contains_rect(tick), "{row:?} {tick:?}");
        w.click(tick.center());
        let ticked: Vec<&str> =
            w.h.app
                .selected
                .iter()
                .map(|t| t.video_id.as_str())
                .collect();
        assert_eq!(ticked, ["b"]);
        // The bar for ticked songs is drawn, glass and all.
        w.settle();
        w.find("Clear the ticks", 0);
        // Ticked again: let go.
        let tick = w.find("Tick B", 0);
        w.click(tick.center());
        assert!(w.h.app.selected.is_empty());
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
    }

    /// Songs YouTube says are liked keep their filled thumb shown
    /// ("Liked") in their rows without the pointer, on a playlist's page
    /// and in Up next, in every look; what is chosen in this run wins over
    /// what the row said; the menu and the like button start from it.
    #[test]
    fn liked_songs_show_their_thumb_in_their_rows() {
        use crate::theme::Theme;
        use ytfast_core::read::Rating;
        let rated = |id: &str, like: Option<Rating>| Track { like, ..song(id) };
        let tracks = vec![
            rated("a", Some(Rating::Like)),
            rated("b", Some(Rating::Indifferent)),
            rated("c", None),
            rated("d", Some(Rating::Like)),
        ];
        // The rows named `row` hold a "Liked" thumb.
        let marked = |w: &Window| -> Vec<String> {
            let mut rows: Vec<String> = w
                .named
                .iter()
                .filter(|(name, rect)| {
                    name.len() == 1
                        && w.named
                            .iter()
                            .any(|(n, mark)| n == "Liked" && rect.contains_rect(*mark))
                })
                .map(|(name, _)| name.clone())
                .collect();
            rows.sort();
            rows.dedup();
            rows
        };
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            let route = Route::browse("VLPLx".into(), None);
            w.h.act(Action::Navigate(route.clone()));
            let load =
                w.h.requests()
                    .into_iter()
                    .find_map(|r| match r {
                        Request::Page { load, .. } => Some(load),
                        _ => None,
                    })
                    .expect("the page is asked for");
            let page = Page {
                sections: vec![Section {
                    items: tracks.iter().cloned().map(Item::Track).collect(),
                    ..Section::default()
                }],
                ..Page::default()
            };
            w.h.answer(Event::Page(route, load, Ok(page)));
            w.point(egui::pos2(5.0, 5.0));
            w.settle();
            assert_eq!(marked(&w), ["A", "D"], "{theme:?}");
            // Chosen in this run: A no longer, B now.
            w.h.act(Action::Rate("a".into(), LikeState::Neutral));
            w.h.act(Action::Rate("b".into(), LikeState::Liked));
            w.settle();
            assert_eq!(marked(&w), ["B", "D"], "{theme:?}");
            // D's menu offers to take it out of Liked Music...
            let d = w.find("D", 0);
            w.right_click(d.center());
            assert!(w.shows("Remove from liked songs"), "{theme:?}");
            // Closed by a click on the empty page under the rows.
            w.click(egui::pos2(700.0, 640.0));
            // ...and its like button, under the pointer, takes the like
            // back.
            w.point(d.center());
            w.frame(Vec::new());
            let like = w.find("Like", 0);
            assert!(d.contains_rect(like), "{theme:?}: {d:?} {like:?}");
            w.click(like.center());
            assert_eq!(w.h.app.likes.get("d"), Some(&LikeState::Neutral));

            // Up next, from the rows as they came.
            let mut w = Window::new(theme);
            w.h.act(Action::PlayTracks {
                tracks: tracks.clone(),
                start: 1,
                source: None,
            });
            w.h.ready();
            w.h.app.now_playing = true;
            w.h.app.np_tab = NpTab::UpNext;
            w.point(egui::pos2(5.0, 5.0));
            w.settle();
            assert_eq!(marked(&w), ["A", "D"], "{theme:?}: Up next");
            crate::theme::set(Theme::YouTubeMusic);
        }
    }

    /// In every theme, a song the pointer rests on (0.35 s) is found ahead
    /// of time, so a click starts it at once; one the pointer only passes
    /// over is not.
    #[test]
    fn a_song_the_pointer_rests_on_is_found_ahead() {
        use crate::theme::Theme;
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            let route = Route::browse("VLPLx".into(), None);
            w.h.act(Action::Navigate(route.clone()));
            let load =
                w.h.requests()
                    .into_iter()
                    .find_map(|r| match r {
                        Request::Page { load, .. } => Some(load),
                        _ => None,
                    })
                    .expect("the page is asked for");
            let page = Page {
                header: Some(ytfast_core::read::Header {
                    title: "A playlist".into(),
                    thumbnail: Some(ytfast_core::read::Thumb {
                        url: "https://example.com/cover.jpg".into(),
                        width: 544,
                        height: 544,
                    }),
                    ..Default::default()
                }),
                sections: vec![Section {
                    items: ["a", "b", "c"].map(|v| Item::Track(song(v))).to_vec(),
                    ..Section::default()
                }],
                ..Page::default()
            };
            w.h.answer(Event::Page(route, load, Ok(page)));
            // The Play button is named only in the frames it changes in.
            let mut play = None;
            for _ in 0..6 {
                w.frame(Vec::new());
                if let Some((_, rect)) = w.named.iter().find(|(n, _)| n == "Play") {
                    play = Some(*rect);
                }
            }
            let play = play.expect("the page's Play button");
            w.h.requests();
            let warmed = |w: &mut Window| -> Vec<String> {
                w.h.requests()
                    .into_iter()
                    .filter_map(|r| match r {
                        Request::Warm(id) => Some(id),
                        _ => None,
                    })
                    .collect()
            };
            // Passing over A on the way to B: A is not found. B, rested on
            // for 0.2 s (two frames), is.
            let a = w.find("A", 0);
            w.point(a.center());
            let b = w.find("B", 0);
            w.point(b.center());
            for _ in 0..2 {
                w.frame(Vec::new());
            }
            assert_eq!(warmed(&mut w), ["b"], "{theme:?}");
            // The page's Play button: the song it starts.
            w.point(play.center());
            for _ in 0..6 {
                w.frame(Vec::new());
            }
            assert_eq!(warmed(&mut w), ["a"], "{theme:?}");

            // A song's tile, as on Home.
            w.h.act(Action::Navigate(Route::Home));
            let load =
                w.h.requests()
                    .into_iter()
                    .find_map(|r| match r {
                        Request::Page { load, .. } => Some(load),
                        _ => None,
                    })
                    .expect("Home is asked for");
            let tile = ytfast_core::read::Card {
                menu: None,
                title: "Tile song".into(),
                subtitle: String::new(),
                thumbnail: Some(ytfast_core::read::Thumb {
                    url: "https://example.com/tile.jpg".into(),
                    width: 226,
                    height: 226,
                }),
                round: false,
                open: None,
                play: Some(Target::Watch {
                    video_id: Some("t".into()),
                    playlist_id: None,
                }),
                podcast: None,
                look: Default::default(),
            };
            let page = Page {
                sections: vec![Section {
                    title: "Quick picks".into(),
                    items: vec![Item::Card(tile)],
                    ..Section::default()
                }],
                ..Page::default()
            };
            w.h.answer(Event::Page(Route::Home, load, Ok(page)));
            w.settle();
            w.h.requests();
            let tile = w.find("Tile song", 0);
            w.point(tile.center());
            for _ in 0..6 {
                w.frame(Vec::new());
            }
            assert_eq!(warmed(&mut w), ["t"], "{theme:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// On Windows, in every theme, the window's close button reaches the
    /// top right corner: the pointer thrown into the corner, as far as it
    /// goes, and pressed there, closes the window. (The Mac keeps its own
    /// title bar.)
    #[test]
    fn the_windows_top_right_corner_closes_it() {
        use crate::theme::Theme;
        if !cfg!(windows) {
            return;
        }
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.settle();
            for corner in [egui::pos2(1279.9, 0.1), egui::pos2(1279.9, 40.0)] {
                w.commands.clear();
                w.click(corner);
                assert!(
                    w.commands
                        .iter()
                        .any(|c| matches!(c, egui::ViewportCommand::Close)),
                    "{theme:?} {corner:?}: {:?}",
                    w.commands
                );
            }
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    #[test]
    fn an_answer_about_a_song_no_longer_wanted_changes_nothing() {
        let mut h = Harness::new();
        h.act(Action::PlayTracks {
            tracks: vec![song("a"), song("b")],
            start: 0,
            source: None,
        });
        let (first, _) = h.entry();
        h.act(Action::Next);
        h.commands();
        h.answer(Event::Prepared {
            entry: first,
            video_id: "a".into(),
            result: Ok(ready()),
        });
        assert_eq!(h.entry().1, "b");
        assert_eq!(h.app.playback.state, PlayState::Preparing);
        assert_eq!(plays(&h.commands()), 0);
    }

    #[test]
    fn a_second_answer_about_the_song_playing_does_not_start_it_again() {
        let mut h = Harness::new();
        h.play(&["a"]);
        assert_eq!(plays(&h.commands()), 1);
        h.ready();
        assert_eq!(plays(&h.commands()), 0);
    }

    /// The queue is kept for the next run (the owner's word, 11 October
    /// 2026): its songs around the one playing, and where it was. Taken up
    /// at the first sign-in, paused there, without asking YouTube
    /// anything; a jump before Play moves where it starts; Play starts it
    /// there.
    #[test]
    fn the_queue_is_kept_for_the_next_run() {
        let mut h = Harness::new();
        h.act(Action::PlayTracks {
            tracks: ["a", "b", "c"].map(song).to_vec(),
            start: 1,
            source: Some("PLx".into()),
        });
        h.ready();
        h.app.audio_status.entry = Some(h.entry().0);
        h.app.audio_status.position = 83.0;
        // C liked in this run: kept so.
        h.act(Action::Rate("c".into(), LikeState::Liked));
        let saved = h.app.left_off().expect("a queue");
        let ids: Vec<&str> = saved.tracks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(saved.tracks[2].like, Some(ytfast_core::read::Rating::Like));
        assert_eq!((saved.current, saved.at), (1, 83.0));
        assert_eq!(saved.source.as_deref(), Some("PLx"));

        // The next run: nothing until signed in, then B paused at 83 s.
        let mut h = Harness::new();
        h.app.left_off = Some(saved);
        assert!(h.app.playback.entry.is_none());
        h.answer(Event::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
            id: None,
        });
        assert_eq!(h.entry().1, "b");
        assert_eq!(h.app.playback.state, PlayState::LeftOff);
        assert_eq!(
            (h.app.shown_position(), h.app.shown_length()),
            (83.0, 200.0)
        );
        let asked = h.requests();
        assert!(
            !asked.iter().any(|r| matches!(
                r,
                Request::Prepare { .. } | Request::Warm(_) | Request::Details(_)
            )),
            "nothing is asked for the song"
        );
        assert_eq!(plays(&h.commands()), 0);
        // A jump before Play moves where it starts.
        h.act(Action::Seek(90.0));
        assert_eq!(h.app.shown_position(), 90.0);
        // Play: B is got ready, and plays from there.
        h.act(Action::TogglePause);
        let asked = h.requests();
        assert!(
            asked.iter().any(
                |r| matches!(r, Request::Prepare { video_id, play: true, .. } if video_id == "b")
            ),
            "B is got ready"
        );
        h.ready();
        let started = h.commands().into_iter().find_map(|c| match c {
            Command::Play { from, paused, .. } => Some((from, paused)),
            _ => None,
        });
        assert_eq!(started, Some((90.0, false)));
    }

    /// Of a long queue, the songs around the one playing are kept; in the
    /// video mode, the video's moment is kept as its song's.
    #[test]
    fn what_is_kept_of_the_queue() {
        use ytfast_core::read::{Segment, TrackMore};
        let mut h = Harness::new();
        let ids: Vec<String> = (0..300).map(|n| format!("s{n}")).collect();
        h.act(Action::PlayTracks {
            tracks: ids.iter().map(|id| song(id)).collect(),
            start: 50,
            source: None,
        });
        let saved = h.app.left_off().expect("a queue");
        assert_eq!(saved.tracks.len(), LEFT_OFF_BEFORE + 1 + LEFT_OFF_AFTER);
        assert_eq!(saved.current, LEFT_OFF_BEFORE);
        assert_eq!(saved.tracks[saved.current].video_id, "s50");

        // Its music video starts the song 21 s in: 51 s into the video is
        // 30 s into the song.
        let mut h = Harness::new();
        let mut track = song("a");
        track.more = Some(Box::new(TrackMore {
            counterpart: Some("avideo00001".into()),
            segments: vec![Segment {
                song_ms: 0,
                video_ms: 21_000,
                length_ms: 180_000,
            }],
            ..TrackMore::default()
        }));
        h.act(Action::PlayTracks {
            tracks: vec![track],
            start: 0,
            source: None,
        });
        h.ready();
        h.app.playback.version = Some("avideo00001".into());
        h.app.audio_status.entry = Some(h.entry().0);
        h.app.audio_status.position = 51.0;
        assert_eq!(h.app.left_off().map(|l| l.at), Some(30.0));
    }

    /// eframe's storage, in memory.
    #[derive(Default)]
    struct Stored(HashMap<String, String>);

    impl eframe::Storage for Stored {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_string(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    /// eframe saves a minimised window's place and size as Windows gives
    /// them: far off every screen, as small as its title. A YTFast that
    /// quit or was closed so opened small the next time, its own size (and
    /// that it was maximised) forgotten. What the window had before it was
    /// minimised stays in their place; a run that knows nothing of the
    /// kind keeps none, and the next window opens as a first one does.
    #[test]
    fn a_minimised_windows_place_is_not_saved() {
        const MAXIMISED: &str = "(inner_position_pixels:Some((x:0.0,y:0.0)),outer_position_pixels:Some((x:-11.0,y:-11.0)),fullscreen:false,maximized:true,inner_size_points:Some((x:1706.6666,y:1018.6667)),zoom_factor:Some(1.0))";
        const MOVED: &str = "(inner_position_pixels:Some((x:200.0,y:150.0)),outer_position_pixels:Some((x:189.0,y:139.0)),fullscreen:false,maximized:false,inner_size_points:Some((x:1280.0,y:820.0)),zoom_factor:Some(1.0))";
        const MINIMISED: &str = "(inner_position_pixels:Some((x:-32000.0,y:-31999.0)),outer_position_pixels:Some((x:-32000.0,y:-32000.0)),fullscreen:false,maximized:false,inner_size_points:Some((x:158.0,y:26.0)),zoom_factor:Some(1.0))";
        // As eframe saves: the window's place first, then the app's own.
        fn save(h: &mut Harness, stored: &mut Stored, window: &str) -> Option<String> {
            eframe::Storage::set_string(stored, crate::store::WINDOW_KEY, window.to_string());
            eframe::App::save(&mut h.app, stored);
            stored.0.get(crate::store::WINDOW_KEY).cloned()
        }
        let mut h = Harness::new();
        let mut stored = Stored::default();
        assert_eq!(
            save(&mut h, &mut stored, MAXIMISED).as_deref(),
            Some(MAXIMISED)
        );
        assert_eq!(
            save(&mut h, &mut stored, MINIMISED).as_deref(),
            Some(MAXIMISED),
            "the window as it was before it was minimised"
        );
        // Taken out of the taskbar again, moved, and minimised once more:
        // its new place is the one kept.
        assert_eq!(save(&mut h, &mut stored, MOVED).as_deref(), Some(MOVED));
        assert_eq!(save(&mut h, &mut stored, MINIMISED).as_deref(), Some(MOVED));
        assert_eq!(save(&mut h, &mut stored, MINIMISED).as_deref(), Some(MOVED));

        // A run that knows no place of the window but a minimised one's
        // keeps none.
        let mut h = Harness::new();
        let mut stored = Stored::default();
        assert_eq!(save(&mut h, &mut stored, MINIMISED), None);
        // With no window (eframe wrote nothing), nothing is touched.
        eframe::App::save(&mut h.app, &mut stored);
        assert_eq!(stored.0.get(crate::store::WINDOW_KEY), None);
    }

    /// The queue is saved beside the settings and read back as it was; one
    /// saved but not yet taken up (before signing in) is saved again as it
    /// was; the demo saves none.
    #[test]
    fn the_queue_is_saved_beside_the_settings() {
        use eframe::App as _;
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        let mut stored = Stored::default();
        h.app.save(&mut stored);
        let read = eframe::get_value::<Option<LeftOff>>(&stored, LEFT_OFF_KEY).flatten();
        assert_eq!(read, h.app.left_off());
        assert_eq!(read.as_ref().map(|l| l.tracks.len()), Some(2));
        // Not yet taken up: saved again as it was.
        let mut later = Harness::new();
        later.app.left_off = read.clone();
        let mut again = Stored::default();
        later.app.save(&mut again);
        assert_eq!(
            eframe::get_value::<Option<LeftOff>>(&again, LEFT_OFF_KEY).flatten(),
            read
        );
        // The demo keeps nothing.
        h.app.demo = true;
        let mut demo = Stored::default();
        h.app.save(&mut demo);
        assert!(demo.0.is_empty());
    }

    #[test]
    fn a_song_that_cannot_play_is_skipped() {
        let mut h = Harness::new();
        h.act(Action::PlayTracks {
            tracks: vec![song("a"), song("b")],
            start: 0,
            source: None,
        });
        let (entry, _) = h.entry();
        h.answer(Event::Prepared {
            entry,
            video_id: h.app.playback.version.clone().unwrap_or_default(),
            result: failed(true),
        });
        assert_eq!(h.entry().1, "b");
        assert_eq!(h.app.playback.state, PlayState::Preparing);
    }

    #[test]
    fn a_failure_not_of_the_song_stops_and_keeps_the_queue() {
        let mut h = Harness::new();
        h.act(Action::PlayTracks {
            tracks: vec![song("a"), song("b")],
            start: 0,
            source: None,
        });
        let (entry, _) = h.entry();
        h.answer(Event::Prepared {
            entry,
            video_id: h.app.playback.version.clone().unwrap_or_default(),
            result: failed(false),
        });
        assert_eq!(h.entry().1, "a");
        assert!(matches!(h.app.playback.state, PlayState::Failed(_)));
        assert_eq!(h.app.queue.entries().len(), 2);
        // Play tries the same song again.
        h.requests();
        h.act(Action::TogglePause);
        assert_eq!(h.entry().1, "a");
        assert!(
            h.requests()
                .iter()
                .any(|r| matches!(r, Request::Prepare { play: true, .. }))
        );
    }

    /// A song that could not go on (its download broke off, the network
    /// away) waits for Play where it stopped: the player bar shows that
    /// place, and Play gets the song ready again and starts it there.
    /// Until 1.17.1 Play started it at 0:00. A song that fails before it
    /// plays again waits at the same place, and a jump before Play moves
    /// where it starts.
    #[test]
    fn play_after_a_failure_starts_where_the_song_was() {
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        let (entry, _) = h.entry();
        // 2:10 into the song its download breaks off.
        at(&mut h, 130.0);
        h.app.audio.set_status(|s| {
            s.failed = Some(crate::audio_thread::PlayFailure {
                entry,
                message: "The song stopped: its download broke off.".into(),
                song_only: false,
            });
        });
        h.frame();
        assert!(matches!(h.app.playback.state, PlayState::Failed(_)));
        assert_eq!(h.entry().1, "a", "the queue stays where it is");
        assert_eq!(h.app.shown_position(), 130.0, "shown where it stopped");
        assert_eq!(h.app.shown_length(), 200.0, "with the song's length");
        h.requests();
        h.act(Action::TogglePause);
        assert_eq!(prepares(&h.requests(), true), ["a"]);

        // The network is still away: the song cannot be got ready. It
        // waits where it was.
        let (entry, _) = h.entry();
        h.answer(Event::Prepared {
            entry,
            video_id: h.app.playback.version.clone().unwrap_or_default(),
            result: failed(false),
        });
        assert!(matches!(h.app.playback.state, PlayState::Failed(_)));
        assert_eq!(h.app.shown_position(), 130.0);
        h.commands();
        h.act(Action::TogglePause);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(130.0));

        // A jump before Play moves where it starts.
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        let (entry, _) = h.entry();
        at(&mut h, 130.0);
        h.app.audio.set_status(|s| {
            s.failed = Some(crate::audio_thread::PlayFailure {
                entry,
                message: "The song stopped.".into(),
                song_only: false,
            });
        });
        h.frame();
        h.act(Action::Seek(60.0));
        assert_eq!(h.app.shown_position(), 60.0);
        h.commands();
        h.act(Action::TogglePause);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(60.0));

        // What is kept for the next run is that place too.
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        let (entry, _) = h.entry();
        at(&mut h, 130.0);
        h.app.audio.set_status(|s| {
            s.failed = Some(crate::audio_thread::PlayFailure {
                entry,
                message: "The song stopped.".into(),
                song_only: false,
            });
        });
        h.frame();
        assert_eq!(h.app.left_off().map(|kept| kept.at), Some(130.0));
    }

    #[test]
    fn songs_that_cannot_play_stop_being_skipped_after_a_few() {
        let mut h = Harness::new();
        let songs: Vec<String> = (0..10).map(|n| format!("s{n}")).collect();
        h.act(Action::PlayTracks {
            tracks: songs.iter().map(|id| song(id)).collect(),
            start: 0,
            source: None,
        });
        for _ in 0..=MAX_SKIPS {
            let (entry, _) = h.entry();
            h.answer(Event::Prepared {
                entry,
                video_id: h.app.playback.version.clone().unwrap_or_default(),
                result: failed(true),
            });
        }
        assert!(matches!(h.app.playback.state, PlayState::Failed(_)));
        assert_eq!(h.entry().1, format!("s{MAX_SKIPS}"));
    }

    #[test]
    fn repeat_all_goes_back_to_the_first_song() {
        let mut h = Harness::new();
        h.app.settings.repeat = Repeat::All;
        h.play(&["a", "b"]);
        let (first, _) = h.entry();
        h.act(Action::Next);
        h.ready();
        let (last, _) = h.entry();
        h.app.audio.set_status(|s| s.ended = Some(last));
        h.frame();
        assert_eq!(h.entry(), (first, "a"));
        assert_eq!(h.app.playback.state, PlayState::Preparing);
    }

    #[test]
    fn repeat_one_plays_the_song_again_from_its_start() {
        let mut h = Harness::new();
        h.app.settings.repeat = Repeat::One;
        h.play(&["a", "b"]);
        let (entry, _) = h.entry();
        h.commands();
        h.app.audio.set_status(|s| s.ended = Some(entry));
        h.frame();
        assert_eq!(h.entry(), (entry, "a"));
        let commands = h.commands();
        assert!(
            commands
                .iter()
                .any(|c| matches!(c, Command::Seek(to) if *to == 0.0))
        );
        assert_eq!(plays(&commands), 0);
    }

    /// The song next in the queue, ready ahead, is given to the player.
    fn ready_ahead(h: &mut Harness, video_id: &str) {
        let entry = h.app.queue.peek_next().expect("a next song").id;
        h.answer(Event::ReadyAhead {
            entry,
            video_id: video_id.into(),
            ready: ready(),
        });
    }

    /// The crossfade the player was given the next song with, if it was.
    fn given_fade(commands: &[Command]) -> Option<f64> {
        commands.iter().find_map(|c| match c {
            Command::Next { fade, .. } => Some(*fade),
            _ => None,
        })
    }

    /// The next song, once ready ahead, is given to the player to follow
    /// the song playing with nothing between them. Once the player hears
    /// it, it is the song playing, with no Stop or Play (either would
    /// leave a gap), and the song after it is made ready.
    #[test]
    fn the_next_song_follows_on_when_ready() {
        let mut h = Harness::new();
        h.play(&["a", "b", "c"]);
        let (a, _) = h.entry();
        assert_eq!(prepares(&h.requests(), false), ["b"]);
        h.commands();
        let b = h.app.queue.peek_next().unwrap().id;
        ready_ahead(&mut h, "b");
        let commands = h.commands();
        assert!(
            matches!(commands.as_slice(), [Command::Next { entry, fade, length, .. }]
                if *entry == b && *fade == 0.0 && *length == 200.0),
            "given to follow on"
        );
        // Ready again (asked again after a queue change): given once.
        ready_ahead(&mut h, "b");
        assert!(h.commands().is_empty());

        h.app.audio.set_status(|s| {
            s.moved_on = Some(b);
            s.entry = Some(b);
        });
        h.frame();
        assert_eq!(h.entry(), (b, "b"));
        assert_eq!(h.app.queue.current().map(|e| e.id), Some(b));
        assert_eq!(h.app.playback.state, PlayState::Playing);
        assert!(
            !h.commands()
                .iter()
                .any(|c| matches!(c, Command::Stop | Command::Play { .. })),
            "nothing stopped or started"
        );
        let asked = h.requests();
        assert_eq!(prepares(&asked, false), ["c"]);
        assert!(prepares(&asked, true).is_empty());
        // The song before, said to have ended after all: nothing changes.
        h.app.audio.set_status(|s| s.ended = Some(a));
        h.frame();
        assert_eq!(h.entry().1, "b");
    }

    /// With a crossfade set, songs fade into each other, but never two of
    /// one album; a new crossfade reaches the song waiting to follow.
    #[test]
    fn songs_fade_into_each_other_but_not_within_an_album() {
        let of = |id: &str, album: &str| Track {
            album: Some(album.to_uppercase()),
            album_id: Some(format!("MPREb_{album}")),
            ..song(id)
        };
        let mut h = Harness::new();
        h.app.settings.crossfade = 6;
        h.act(Action::PlayTracks {
            tracks: vec![of("a", "x"), of("b", "x"), of("c", "y")],
            start: 0,
            source: None,
        });
        h.ready();
        h.commands();
        ready_ahead(&mut h, "b");
        assert_eq!(given_fade(&h.commands()), Some(0.0), "one album");

        let b = h.app.queue.peek_next().unwrap().id;
        h.app.audio.set_status(|s| s.moved_on = Some(b));
        h.frame();
        ready_ahead(&mut h, "c");
        assert_eq!(given_fade(&h.commands()), Some(6.0), "another album");

        h.act(Action::SetCrossfade(3));
        let commands = h.commands();
        assert!(
            commands
                .iter()
                .any(|c| matches!(c, Command::Crossfade(s) if *s == 3.0))
        );
        assert_eq!(given_fade(&commands), Some(3.0));
        // Albums told apart by name when a song has no album page.
        let named = |id: &str, album: &str| Track {
            album: Some(album.into()),
            ..song(id)
        };
        assert!(same_album(&named("a", "X"), &of("b", "x")));
        assert!(!same_album(&named("a", "X"), &named("b", "Y")));
        assert!(!same_album(&named("a", ""), &named("b", "")));
    }

    /// A song given to follow is let go once another comes next. Should
    /// the player have moved on to it that very moment, the song that now
    /// comes next plays instead.
    #[test]
    fn the_song_given_ahead_is_let_go_when_it_no_longer_comes_next() {
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        h.requests();
        let b = h.app.queue.peek_next().unwrap().id;
        ready_ahead(&mut h, "b");
        h.commands();

        h.act(Action::PlayNext(song("c")));
        assert!(h.commands().iter().any(|c| matches!(c, Command::Unqueue)));
        assert!(h.app.playback.ahead.is_none());
        assert_eq!(prepares(&h.requests(), false), ["c"]);

        h.app.audio.set_status(|s| s.moved_on = Some(b));
        h.frame();
        assert_eq!(h.entry().1, "c");
        assert_eq!(h.app.playback.state, PlayState::Preparing);
        assert_eq!(prepares(&h.requests(), true), ["c"]);
    }

    /// While one song repeats, or in the video mode, the next song is not
    /// given to the player: it starts the usual way, with its picture.
    #[test]
    fn repeating_one_song_or_the_video_mode_lets_the_next_go() {
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        h.requests();
        ready_ahead(&mut h, "b");
        h.commands();
        h.act(Action::CycleRepeat);
        assert!(h.app.playback.ahead.is_some(), "the queue repeating");
        h.act(Action::CycleRepeat);
        assert_eq!(h.app.settings.repeat, Repeat::One);
        assert!(h.commands().iter().any(|c| matches!(c, Command::Unqueue)));
        assert!(h.app.playback.ahead.is_none());
        ready_ahead(&mut h, "b");
        assert_eq!(given_fade(&h.commands()), None);
        // Repeat off: made ready again, to follow on.
        h.act(Action::CycleRepeat);
        assert_eq!(prepares(&h.requests(), false), ["b"]);
        ready_ahead(&mut h, "b");
        assert_eq!(given_fade(&h.commands()), Some(0.0));

        h.app.video_mode = true;
        h.frame();
        assert!(h.commands().iter().any(|c| matches!(c, Command::Unqueue)));
        ready_ahead(&mut h, "b");
        assert_eq!(given_fade(&h.commands()), None);
    }

    /// Discord is told the song while it sounds: its name, artists and
    /// cover, when it began and when it ends; nothing while it is paused.
    #[test]
    fn discord_shows_the_song_while_it_sounds() {
        let mut h = Harness::new();
        h.play(&["a"]);
        at(&mut h, 30.0);
        h.app.audio.set_status(|s| s.running = true);
        h.frame();
        let activity = h.app.discord_activity().expect("shown");
        assert_eq!(
            (activity.title.as_str(), activity.video_id.as_str()),
            ("A", "a")
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let began = now - 30_000;
        assert!((activity.start_ms - began).abs() < 2_000, "{activity:?}");
        assert_eq!(activity.end_ms, Some(activity.start_ms + 200_000));
        h.app.audio.set_status(|s| {
            s.paused = true;
            s.running = false;
        });
        h.frame();
        assert_eq!(h.app.discord_activity(), None, "paused");
    }

    /// A Radar made now: its station's songs (each of an artist of its
    /// own, the first best), and an artist to try for each.
    fn made_radar(songs: &[&str]) -> radar::Radar {
        radar::Radar {
            made: radar::now(),
            version: radar::RADAR_VERSION,
            pool: songs
                .iter()
                .enumerate()
                .map(|(n, id)| radar::Pick {
                    track: by(id, &format!("Artist{id}")),
                    score: 1.0 - n as f64 / 100.0,
                    ..radar::Pick::default()
                })
                .collect(),
            artists: songs
                .iter()
                .map(|id| radar::ArtistPick {
                    id: format!("UC{id}"),
                    name: id.to_uppercase(),
                    ..radar::ArtistPick::default()
                })
                .collect(),
            ..radar::Radar::default()
        }
    }

    /// A song by `artist`, as a radio's rows mark songs (Radar takes no
    /// other kind).
    fn by(id: &str, artist: &str) -> Track {
        Track {
            artists: artist.into(),
            artist_id: Some(format!("UC{artist}")),
            kind: TrackKind::Song,
            ..song(id)
        }
    }

    /// The builds of Radar the app asked for since the last look.
    fn radar_asks(requests: &[Request]) -> Vec<u64> {
        requests
            .iter()
            .filter_map(|r| match r {
                Request::Radar { build, .. } => Some(*build),
                _ => None,
            })
            .collect()
    }

    /// The artists to try Radar's page shows.
    fn radar_shown(h: &Harness) -> Vec<String> {
        match h.app.pages.get(&Route::Radar) {
            Some(Loadable::Ready(page)) => page
                .sections
                .iter()
                .flat_map(|s| &s.items)
                .filter_map(|item| match item {
                    Item::Card(card) => Some(card.title.clone()),
                    Item::Track(_) => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The songs coming after the one playing.
    fn coming(h: &Harness) -> Vec<String> {
        let from = h.app.queue.current_index().map_or(0, |i| i + 1);
        h.app.queue.entries()[from..]
            .iter()
            .map(|e| e.track.video_id.clone())
            .collect()
    }

    /// Radar is made when first opened (a spinner meanwhile), shown again
    /// from what is kept without asking YouTube, and made again once a
    /// day old (the old one shown meanwhile). A late answer is dropped.
    #[test]
    fn radar_is_made_once_a_day() {
        let mut h = Harness::new();
        h.act(Action::Navigate(Route::Radar));
        assert!(matches!(
            h.app.pages.get(&Route::Radar),
            Some(Loadable::Loading)
        ));
        let asked = radar_asks(&h.requests());
        assert_eq!(asked.len(), 1);
        h.answer(Event::Radar {
            build: asked[0],
            result: Ok(made_radar(&["n1", "n2"])),
        });
        assert_eq!(radar_shown(&h), ["N1", "N2"]);

        h.act(Action::Navigate(Route::Home));
        h.act(Action::Navigate(Route::Radar));
        assert!(radar_asks(&h.requests()).is_empty(), "made today");
        assert_eq!(radar_shown(&h), ["N1", "N2"]);

        if let Some(made) = &mut h.app.radar {
            made.made -= 2 * radar::FRESH_FOR;
        }
        h.act(Action::Navigate(Route::Home));
        h.act(Action::Navigate(Route::Radar));
        let again = radar_asks(&h.requests());
        assert_eq!(again.len(), 1, "a day old: made again");
        assert_eq!(radar_shown(&h), ["N1", "N2"], "the old one meanwhile");
        // An answer for the first making: dropped.
        h.answer(Event::Radar {
            build: asked[0],
            result: Ok(made_radar(&["late"])),
        });
        assert_eq!(radar_shown(&h), ["N1", "N2"]);
        h.answer(Event::Radar {
            build: again[0],
            result: Ok(made_radar(&["n3"])),
        });
        assert_eq!(radar_shown(&h), ["N3"]);
        // A failure leaves the last one in place.
        h.app.radar.as_mut().unwrap().made = 0;
        h.act(Action::Navigate(Route::Home));
        h.act(Action::Navigate(Route::Radar));
        let build = radar_asks(&h.requests())[0];
        h.answer(Event::Radar {
            build,
            result: Err("no network".into()),
        });
        assert_eq!(radar_shown(&h), ["N3"]);
    }

    /// With nothing made yet, a failure says why, and Try again makes it.
    #[test]
    fn radar_that_could_not_be_made_says_why() {
        let mut h = Harness::new();
        h.act(Action::Navigate(Route::Radar));
        let build = radar_asks(&h.requests())[0];
        h.answer(Event::Radar {
            build,
            result: Err("Not signed in.".into()),
        });
        assert!(matches!(
            h.app.pages.get(&Route::Radar),
            Some(Loadable::Failed(_))
        ));
        h.act(Action::Retry(Route::Radar));
        assert_eq!(radar_asks(&h.requests()).len(), 1);
    }

    /// Radar notes each play: a song skipped early by Next counts against
    /// it, one played to its end for it, and a dislike leaves it out.
    #[test]
    fn radar_notes_how_songs_went() {
        let mut h = Harness::new();
        h.play(&["a", "b", "c"]);
        at(&mut h, 10.0);
        h.act(Action::Next);
        let heard = &h.app.listening.songs()["a"];
        assert_eq!((heard.plays, heard.skipped, heard.finished), (1, 1, 0));
        h.ready();
        let (b, _) = h.entry();
        at(&mut h, 200.0);
        h.app.audio.set_status(|s| s.ended = Some(b));
        h.frame();
        let heard = &h.app.listening.songs()["b"];
        assert_eq!((heard.plays, heard.skipped, heard.finished), (1, 0, 1));
        assert!(h.app.listening_changed, "to be saved");

        h.act(Action::Rate("b".into(), LikeState::Disliked));
        assert!(h.app.listening.unwanted(&song("b")));
        h.act(Action::Rate("b".into(), LikeState::Neutral));
        assert!(!h.app.listening.unwanted(&song("b")));
    }

    /// "Not interested" takes the artist off Radar at once; Forget (asked
    /// first, in Settings) clears what was noted and what was made.
    #[test]
    fn not_interested_and_forget() {
        let mut h = Harness::new();
        h.act(Action::Navigate(Route::Radar));
        let build = radar_asks(&h.requests())[0];
        h.answer(Event::Radar {
            build,
            result: Ok(made_radar(&["n1", "n2"])),
        });
        h.act(Action::NotInterested(radar::Unwanted::Artist {
            id: Some("UCn1".into()),
            name: "N1".into(),
        }));
        assert_eq!(radar_shown(&h), ["N2"]);
        assert!(h.app.notice.is_some(), "it says so");

        h.act(Action::OpenDialog(Dialog::ForgetListening));
        assert!(matches!(
            *h.app.dialog.borrow(),
            Some(Dialog::ForgetListening)
        ));
        h.act(Action::ForgetListening);
        assert!(h.app.listening.is_empty());
        assert!(h.app.radar.is_none());
        // Radar, open, is made afresh.
        assert_eq!(radar_asks(&h.requests()).len(), 1);
        assert!(matches!(
            h.app.pages.get(&Route::Radar),
            Some(Loadable::Loading)
        ));
    }

    /// The menu's Radar opens Radar (and "g then r"), whose button plays
    /// its station; the demo's Radar is made from made-up music, for a
    /// made-up listener whose genres it tells: new songs, each played for
    /// a genre, new artists and this year's albums.
    #[test]
    fn the_menu_opens_radar_and_the_demo_has_one() {
        use crate::theme::Theme;
        let mut w = Window::new(Theme::YouTubeMusic);
        w.settle();
        let entry = w.find("Radar", 0);
        w.click(entry.center());
        assert_eq!(w.h.app.route, Route::Radar);
        let build = radar_asks(&w.h.requests())[0];
        w.h.answer(Event::Radar {
            build,
            result: Ok(made_radar(&["n1", "n2"])),
        });
        w.settle();
        let play = w.find("Play Radar", 0);
        w.click(play.center());
        assert_eq!(w.h.app.queue.title.as_deref(), Some("Radar"));
        assert_eq!(w.h.entry().1, "n1");

        let now = radar::now();
        let mut listening = crate::demo::listening(now);
        assert_eq!(
            listening.tastes(now).map(|t| t.line()).as_deref(),
            Some("This week you played mostly Pop, Rock and Electronic")
        );
        // As the backend makes it: the made-up account first, which agrees
        // with the made-up listener (its dislike stays), then the choice.
        let found = crate::demo::radar_found(&listening, now);
        listening.take_account(&found.account, now);
        let all = ytfast_core::stats::stats(&listening, ytfast_core::stats::Period::All, now);
        assert!(all.elsewhere > 0);
        assert_eq!(all.dislikes, 1);
        let made = radar::rank(&listening, &found, now);
        assert!(made.pool.len() >= 8, "{} songs", made.pool.len());
        assert!(made.pool.iter().all(|p| p.genre.is_some()));
        assert!(made.artists.len() >= 4, "{} artists", made.artists.len());
        assert!(!made.releases.is_empty());
        let page = made.page(&listening);
        let titles: Vec<&str> = page.sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Your finds", "Artists to try", "New from your artists"]
        );
    }

    /// Radar's "Your stats" opens the listener's numbers, Radar still lit
    /// in the menu: the period's chips, its numbers as tiles (read as a
    /// screen reader reads them), and a song of its lists that plays.
    #[test]
    fn your_stats_shows_the_listeners_numbers() {
        use crate::theme::Theme;
        let mut w = Window::new(Theme::YouTubeMusic);
        let a = by("a", "Artist A");
        for _ in 0..2 {
            w.h.app.listening.played(
                &a,
                200.0,
                200.0,
                radar::Ending::Finished,
                radar::now() - 3600,
            );
        }
        w.h.app
            .listening
            .rated(&a, ytfast_core::read::Rating::Like, radar::now() - 60);
        w.h.act(Action::Navigate(Route::Radar));
        let build = radar_asks(&w.h.requests())[0];
        w.h.answer(Event::Radar {
            build,
            result: Ok(made_radar(&["n1"])),
        });
        w.settle();
        let stats = w.find("Your stats", 0);
        w.click(stats.center());
        assert_eq!(w.h.app.route, Route::Stats);
        w.settle();
        w.find("Radar", 0);
        for tile in [
            "Plays: 2",
            "Replays: 1",
            "Likes: 1",
            "Time in YTFast: 7 min",
        ] {
            assert!(w.texts.iter().any(|t| t == tile), "{tile}: {:?}", w.texts);
        }
        let month = w.find("This month", 0);
        w.click(month.center());
        assert_eq!(w.h.app.stats_period, ytfast_core::stats::Period::Month);
        w.settle();
        let row = w.find("Play A", 0);
        w.click(row.center());
        assert_eq!(w.h.entry().1, "a");
    }

    /// Radar's button plays its station: its new songs, more chosen as the
    /// queue runs out (never YouTube's Up next), "Radar" in Up next.
    /// Another queue ends it.
    #[test]
    fn radars_button_plays_its_station() {
        let mut h = Harness::new();
        h.app.radar = Some(made_radar(&[
            "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8", "n9",
        ]));
        h.act(Action::PlayRadar);
        assert_eq!(h.entry().1, "n1");
        // The best first.
        let first = coming(&h);
        assert_eq!(first[..2], ["n2", "n3"]);
        assert_eq!(first.len(), 3);
        assert_eq!(h.app.queue.title.as_deref(), Some("Radar"));
        h.ready();
        for _ in 0..4 {
            at(&mut h, 200.0);
            let (playing, _) = h.entry();
            h.app.audio.set_status(|s| s.ended = Some(playing));
            h.frame();
            h.ready();
        }
        assert!(coming(&h).len() >= 2, "{:?}", coming(&h));
        assert!(h.app.listening.songs().len() == 4, "four played to the end");
        let requests = h.requests();
        assert!(
            !requests.iter().any(|r| matches!(r, Request::UpNext { .. })),
            "the station chooses its own"
        );
        // Another queue: the station ends.
        h.play(&["x"]);
        assert!(h.app.station_playing().is_none());
    }

    /// A like in Radar's station brings its song's radio, whose new songs
    /// come next; a dislike turns away from its artist and moves on; an
    /// early skip turns away before the next song.
    #[test]
    fn likes_dislikes_and_skips_steer_radars_station() {
        let mut h = Harness::new();
        h.app.radar = Some(made_radar(&["n1", "n2", "n3", "n4", "n5", "n6"]));
        h.act(Action::PlayRadar);
        h.ready();
        h.requests();
        h.act(Action::Rate("n1".into(), LikeState::Liked));
        let asked: Vec<String> = h
            .requests()
            .into_iter()
            .filter_map(|r| match r {
                Request::StationRadio { video_id, .. } => Some(video_id),
                _ => None,
            })
            .collect();
        assert_eq!(asked, ["n1"]);
        let station = h.app.station.as_ref().map(|s| s.number).unwrap();
        h.answer(Event::StationRadio {
            station,
            video_id: "n1".into(),
            result: Ok(vec![by("r1", "Radio artist"), by("n1", "Artistn1")]),
        });
        assert_eq!(coming(&h)[0], "r1", "{:?}", coming(&h));
        // An answer for an older station is dropped.
        h.answer(Event::StationRadio {
            station: station + 1,
            video_id: "n1".into(),
            result: Ok(vec![by("late", "Late")]),
        });
        assert!(!coming(&h).contains(&"late".to_string()));

        // r1 plays, and is disliked: on to another artist's song.
        at(&mut h, 200.0);
        let (playing, _) = h.entry();
        h.app.audio.set_status(|s| s.ended = Some(playing));
        h.frame();
        h.ready();
        assert_eq!(h.entry().1, "r1");
        h.act(Action::Rate("r1".into(), LikeState::Disliked));
        assert!(h.app.listening.unwanted(&by("r1", "Radio artist")));
        assert_ne!(h.entry().1, "r1");
        h.ready();

        // Skipped in its first seconds: the next one is chosen again first.
        let skipped = h.entry().1.to_string();
        at(&mut h, 5.0);
        h.act(Action::Next);
        assert_ne!(h.entry().1, skipped);
        assert_eq!(h.app.listening.songs()[&skipped].skipped, 1);
    }

    /// Without a Radar yet, the button makes one, and the station plays
    /// when it arrives.
    #[test]
    fn radars_button_waits_for_its_first_radar() {
        let mut h = Harness::new();
        h.act(Action::PlayRadar);
        let asked = radar_asks(&h.requests());
        assert_eq!(asked.len(), 1);
        assert!(h.app.playback.entry.is_none());
        h.answer(Event::Radar {
            build: asked[0],
            result: Ok(made_radar(&["n1", "n2"])),
        });
        assert_eq!(h.entry().1, "n1");
        assert_eq!(h.app.queue.title.as_deref(), Some("Radar"));
    }

    /// Home is kept for the whole run, so a YTFast that runs for days
    /// (started with the computer) showed the Home of its first minute.
    /// Opened anew half an hour or more after it loaded (from another page,
    /// or as a window opens on it), Home is asked for again, once, and what
    /// it showed stays until the answer comes. Not while it is newer, not
    /// on the way back to it (it keeps its place then), and never by
    /// itself.
    #[test]
    fn an_old_home_is_loaded_again_when_it_is_opened() {
        fn home_asks(requests: &[Request]) -> Vec<u64> {
            requests
                .iter()
                .filter_map(|r| match r {
                    Request::Page {
                        route: Route::Home,
                        load,
                        ..
                    } => Some(*load),
                    _ => None,
                })
                .collect()
        }
        fn home(title: &str) -> Page {
            Page {
                sections: vec![Section {
                    title: title.into(),
                    ..Section::default()
                }],
                ..Page::default()
            }
        }
        fn shows(h: &Harness) -> Option<String> {
            match h.app.pages.get(&Route::Home) {
                Some(Loadable::Ready(page)) => page.sections.first().map(|s| s.title.clone()),
                _ => None,
            }
        }
        // Home as if it had arrived half an hour ago (a clock cannot be
        // set back: the time it stays new until is set to now).
        let grown_old = || Some(Instant::now());
        let mut h = Harness::new();
        h.app.auth = Auth::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
        };
        h.app.load(Route::Home);
        let first = home_asks(&h.requests());
        assert_eq!(first.len(), 1);
        h.answer(Event::Page(Route::Home, first[0], Ok(home("This morning"))));
        assert!(
            h.app
                .home_new_until
                .is_some_and(|until| until > Instant::now()),
            "new for a while from when it arrived"
        );

        // Newer than half an hour: opened from another page, it is as kept.
        h.act(Action::Navigate(Route::Explore));
        h.requests();
        h.act(Action::Navigate(Route::Home));
        assert!(home_asks(&h.requests()).is_empty(), "still new");

        // Half an hour on: opened from another page, it is asked for again,
        // once, and shows what it showed until the answer comes.
        h.app.home_new_until = grown_old();
        h.act(Action::Navigate(Route::Explore));
        h.requests();
        h.act(Action::Navigate(Route::Home));
        let again = home_asks(&h.requests());
        assert_eq!(again.len(), 1, "asked for again");
        assert_eq!(shows(&h).as_deref(), Some("This morning"), "kept meanwhile");
        h.act(Action::Navigate(Route::Explore));
        h.act(Action::Navigate(Route::Home));
        assert!(home_asks(&h.requests()).is_empty(), "asked once");
        h.answer(Event::Page(Route::Home, again[0], Ok(home("This evening"))));
        assert_eq!(shows(&h).as_deref(), Some("This evening"));

        // On the way back to it, it keeps its place: not asked for.
        h.app.home_new_until = grown_old();
        h.act(Action::Navigate(Route::Explore));
        h.requests();
        h.act(Action::Back);
        assert_eq!(h.app.route, Route::Home);
        assert!(home_asks(&h.requests()).is_empty(), "Back keeps the page");

        // A window opened on it (YTFast ran on without one): asked for.
        h.app.renew_home();
        assert_eq!(home_asks(&h.requests()).len(), 1, "as a window opens");

        // Old, but another page shows: nothing is asked for by itself.
        h.app.home_new_until = grown_old();
        h.act(Action::Navigate(Route::Explore));
        h.requests();
        h.app.renew_home();
        h.frame();
        assert!(home_asks(&h.requests()).is_empty());

        // A refresh that fails keeps what was shown, and is not asked for
        // again at once.
        h.act(Action::Navigate(Route::Home));
        let failed = home_asks(&h.requests());
        assert_eq!(failed.len(), 1);
        h.answer(Event::Page(
            Route::Home,
            failed[0],
            Err("no network".into()),
        ));
        assert_eq!(shows(&h).as_deref(), Some("This evening"));
        h.act(Action::Navigate(Route::Explore));
        h.act(Action::Navigate(Route::Home));
        assert!(home_asks(&h.requests()).is_empty());
    }

    /// A Radar takes some seconds to make. A song started meanwhile, or
    /// songs lined up by hand meanwhile, are not replaced by the station
    /// when the Radar arrives: Radar says it is ready, and its button
    /// plays it. (Until 1.17.1 the station took their place, with no
    /// question.)
    #[test]
    fn radars_station_does_not_replace_what_was_started_meanwhile() {
        // Another song started while Radar was made.
        let mut h = Harness::new();
        h.act(Action::PlayRadar);
        let asked = radar_asks(&h.requests());
        h.play(&["a", "b"]);
        h.answer(Event::Radar {
            build: asked[0],
            result: Ok(made_radar(&["n1", "n2"])),
        });
        assert_eq!(h.entry().1, "a", "the song started meanwhile plays on");
        assert_ne!(h.app.queue.title.as_deref(), Some("Radar"));
        assert!(h.app.station.is_none());
        // Its button plays it now, at once (the Radar is made).
        h.act(Action::PlayRadar);
        assert_eq!(h.entry().1, "n1");
        assert_eq!(h.app.queue.title.as_deref(), Some("Radar"));

        // Songs lined up by hand while Radar was made (the same queue).
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        h.act(Action::PlayRadar);
        let asked = radar_asks(&h.requests());
        h.act(Action::PlayNext(song("x")));
        h.act(Action::PlayNext(song("y")));
        assert_eq!(h.app.queue.lined_up(), 2);
        h.answer(Event::Radar {
            build: asked[0],
            result: Ok(made_radar(&["n1", "n2"])),
        });
        assert_eq!(h.entry().1, "a", "the queue with the songs lined up stays");
        assert_eq!(h.app.queue.lined_up(), 2);

        // Nothing changed meanwhile: the station plays in the queue's
        // place, as before.
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        h.act(Action::PlayRadar);
        let asked = radar_asks(&h.requests());
        h.answer(Event::Radar {
            build: asked[0],
            result: Ok(made_radar(&["n1", "n2"])),
        });
        assert_eq!(h.entry().1, "n1");
        assert_eq!(h.app.queue.title.as_deref(), Some("Radar"));
    }

    /// A song's genre is asked for once it is heard long enough, once; one
    /// that came with its lyrics before the song was noted is kept then;
    /// and Radar's page tells the genres once enough are known.
    #[test]
    fn genres_are_asked_for_once_and_kept() {
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        // Its lyrics named its genre while it played.
        h.answer(Event::Genre {
            video_id: "a".into(),
            genre: Some("J-Pop".into()),
            settled: true,
        });
        at(&mut h, 200.0);
        let (a, _) = h.entry();
        h.app.audio.set_status(|s| s.ended = Some(a));
        h.frame();
        assert_eq!(h.app.listening.songs()["a"].genre.as_deref(), Some("J-Pop"));
        let genre_asks = |requests: Vec<Request>| {
            requests
                .into_iter()
                .filter_map(|r| match r {
                    Request::Genre(track) => Some(track.video_id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(genre_asks(h.requests()).is_empty(), "known already");
        // b, heard long enough: asked for, once.
        h.ready();
        at(&mut h, 120.0);
        h.act(Action::Next);
        assert_eq!(genre_asks(h.requests()), ["b"]);
        h.answer(Event::Genre {
            video_id: "b".into(),
            genre: None,
            settled: true,
        });
        assert_eq!(h.app.listening.songs()["b"].genre.as_deref(), Some(""));
        assert!(!h.app.listening.wants_genre("b"));
        // Enough known: the page's line.
        for n in 0..6 {
            let id = format!("j{n}");
            h.app.listening.played(
                &song(&id),
                200.0,
                200.0,
                radar::Ending::Finished,
                radar::now(),
            );
            h.answer(Event::Genre {
                video_id: id,
                genre: Some("J-Pop".into()),
                settled: true,
            });
        }
        assert_eq!(
            h.app.radar_line.as_deref(),
            Some("This week you played mostly J-Pop")
        );
    }

    /// Each time Radar is made, the genres of a few songs played before
    /// are asked for, the best liked first, each once.
    #[test]
    fn radar_asks_for_older_songs_genres_a_few_a_day() {
        let mut h = Harness::new();
        for n in 0..20 {
            h.app.listening.played(
                &song(&format!("old{n}")),
                200.0,
                200.0,
                radar::Ending::Finished,
                radar::now(),
            );
        }
        let genres_asked = |requests: Vec<Request>| -> Vec<usize> {
            requests
                .into_iter()
                .filter_map(|r| match r {
                    Request::Genres(tracks) => Some(tracks.len()),
                    _ => None,
                })
                .collect()
        };
        h.act(Action::Navigate(Route::Radar));
        let build = radar_asks(&h.requests())[0];
        h.answer(Event::Radar {
            build,
            result: Ok(made_radar(&["n1"])),
        });
        assert_eq!(genres_asked(h.requests()), [GENRES_A_DAY]);
        // The next Radar asks for the others.
        h.app.radar.as_mut().unwrap().made = 0;
        h.act(Action::Navigate(Route::Home));
        h.act(Action::Navigate(Route::Radar));
        let build = radar_asks(&h.requests())[0];
        h.answer(Event::Radar {
            build,
            result: Ok(made_radar(&["n1"])),
        });
        assert_eq!(genres_asked(h.requests()), [20 - GENRES_A_DAY]);
    }

    /// What the account says of the listening on every device comes with
    /// a new Radar into the record: History's songs as plays on other
    /// devices, Liked Music's as liked. The Radar kept holds none of it,
    /// and a late Radar brings nothing.
    #[test]
    fn a_new_radar_brings_the_accounts_plays() {
        let account = radar::AccountPlays {
            history: vec![(by("phone", "ArtistP"), radar::Ago::Today)],
            liked: vec![by("loved", "ArtistL")],
            often: Vec::new(),
        };
        let mut h = Harness::new();
        h.act(Action::Navigate(Route::Radar));
        let build = radar_asks(&h.requests())[0];
        let mut late = made_radar(&["n1"]);
        late.account = account.clone();
        h.answer(Event::Radar {
            build: build + 1,
            result: Ok(late),
        });
        assert!(!h.app.listening.knows("phone"));
        let mut made = made_radar(&["n1"]);
        made.account = account;
        h.answer(Event::Radar {
            build,
            result: Ok(made),
        });
        let songs = h.app.listening.songs();
        assert_eq!((songs["phone"].plays, songs["phone"].elsewhere), (1, 1));
        assert_eq!(songs["loved"].rating, Some(ytfast_core::read::Rating::Like));
        assert_eq!(
            h.app.radar.as_ref().map(|r| r.account.clone()),
            Some(radar::AccountPlays::default())
        );
    }

    /// The equalizer's switch and bands reach the player, its bands kept
    /// within their range.
    #[test]
    fn the_equalizer_reaches_the_player() {
        let mut h = Harness::new();
        assert!(!h.app.settings.equalizer.on, "off at first");
        h.act(Action::Toggle(Setting::Equalizer));
        assert!(
            matches!(h.commands().as_slice(), [Command::Equalizer(eq)] if eq.on),
            "turned on"
        );
        let mut loud = h.app.settings.equalizer;
        loud.bands_db[0] = 40.0;
        h.act(Action::SetEqualizer(loud));
        let wanted = ytfast_core::eq::RANGE_DB;
        assert_eq!(h.app.settings.equalizer.bands_db[0], wanted);
        assert!(
            matches!(h.commands().as_slice(), [Command::Equalizer(eq)] if eq.bands_db[0] == wanted)
        );
    }

    #[test]
    fn more_songs_are_asked_for_once_per_last_song() {
        let mut h = Harness::new();
        h.play(&["a"]);
        h.ready();
        let asked = h
            .requests()
            .iter()
            .filter(|r| matches!(r, Request::UpNext { video_id, .. } if video_id == "a"))
            .count();
        assert_eq!(asked, 1);
    }

    #[test]
    fn a_late_answer_does_not_undo_the_users_like() {
        let mut h = Harness::new();
        h.act(Action::Rate("a".into(), LikeState::Liked));
        h.answer(Event::Liked("a".into(), LikeState::Neutral));
        assert_eq!(h.app.likes.get("a"), Some(&LikeState::Liked));
    }

    #[test]
    fn a_refused_like_is_taken_back_unless_a_newer_choice_stands() {
        let mut h = Harness::new();
        let rate = |like| Edit::Rate {
            video_id: "a".into(),
            like,
        };
        h.act(Action::Rate("a".into(), LikeState::Liked));
        h.act(Action::Rate("a".into(), LikeState::Disliked));
        // The first change is refused: the second still stands.
        h.answer(Event::EditFailed(rate(LikeState::Liked), "no".into()));
        assert_eq!(h.app.likes.get("a"), Some(&LikeState::Disliked));
        // The second is refused too: back to as it was before both.
        h.answer(Event::EditFailed(rate(LikeState::Disliked), "no".into()));
        assert_eq!(h.app.likes.get("a"), None);
    }

    #[test]
    fn suggestions_for_older_text_are_not_shown() {
        let mut h = Harness::new();
        h.act(Action::Suggest("fad".into()));
        h.act(Action::Suggest("faded".into()));
        let words = |w: &str| ytfast_core::read::Suggestions {
            words: vec![SuggestedWords {
                text: w.into(),
                forget: None,
            }],
            items: Vec::new(),
        };
        h.answer(Event::Suggestions("faded".into(), words("faded")));
        h.answer(Event::Suggestions("fad".into(), words("fade")));
        assert_eq!(h.app.suggestions.0, "faded");
        assert_eq!(h.app.suggestions.1.words[0].text, "faded");
    }

    #[test]
    fn ticked_songs_play_next_in_order_and_playlists_sort() {
        let mut h = Harness::new();
        h.play(&["a"]);
        h.act(Action::ToggleSelected(song("c")));
        h.act(Action::ToggleSelected(song("b")));
        h.act(Action::ToggleSelected(song("d")));
        h.act(Action::ToggleSelected(song("d")));
        assert_eq!(h.app.selected.len(), 2);
        h.act(Action::PlayNextAll(h.app.selected.clone()));
        let order: Vec<&str> = h
            .app
            .queue
            .entries()
            .iter()
            .map(|e| e.track.video_id.as_str())
            .collect();
        assert_eq!(order, ["a", "c", "b"]);
        assert!(h.app.selected.is_empty());

        // A playlist sorted by title, and back to its own order (asked for
        // again).
        let route = Route::browse("VLPLx".into(), None);
        h.app.load(route.clone());
        let load = h
            .requests()
            .into_iter()
            .find_map(|r| match r {
                Request::Page { load, .. } => Some(load),
                _ => None,
            })
            .expect("the page is asked for");
        let page = Page {
            sections: vec![Section {
                items: ["b", "c", "a"].map(|v| Item::Track(song(v))).to_vec(),
                ..Section::default()
            }],
            ..Page::default()
        };
        h.answer(Event::Page(route.clone(), load, Ok(page)));
        h.act(Action::SortPlaylist(
            route.clone(),
            Some(PlaylistSort::Title),
        ));
        let titles = |h: &Harness| match h.app.pages.get(&route) {
            Some(Loadable::Ready(page)) => page.tracks().into_iter().map(|t| t.title).collect(),
            _ => Vec::new(),
        };
        assert_eq!(titles(&h), ["A", "B", "C"]);
        h.act(Action::SortPlaylist(route.clone(), None));
        assert!(
            h.requests()
                .iter()
                .any(|r| matches!(r, Request::Page { route: r, .. } if *r == route))
        );
    }

    /// Home shows its first shelves, and its next ones come as its end
    /// comes into view, one batch at a time, until YouTube has no more;
    /// shelves for an older loading of Home are dropped.
    #[test]
    fn home_loads_its_next_shelves_as_its_end_comes_into_view() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.act(Action::Navigate(Route::Home));
        w.h.app.load(Route::Home);
        let load =
            w.h.requests()
                .into_iter()
                .filter_map(|r| match r {
                    Request::Page {
                        route: Route::Home,
                        load,
                        ..
                    } => Some(load),
                    _ => None,
                })
                .last()
                .expect("Home is asked for");
        let shelf = |title: &str, ids: [&str; 2]| Section {
            title: title.into(),
            items: ids.map(|v| Item::Track(song(v))).to_vec(),
            ..Section::default()
        };
        let page = Page {
            sections: vec![shelf("Quick picks", ["a", "b"])],
            ..Page::default()
        };
        w.h.answer(Event::Page(Route::Home, load, Ok(page)));
        let asked = |w: &mut Window| {
            w.h.requests()
                .into_iter()
                .filter(
                    |r| matches!(r, Request::MoreResults { route, .. } if *route == Route::Home),
                )
                .count()
        };
        // Its end is in view (one short shelf): asked once, however many
        // frames pass before the answer.
        w.settle();
        assert_eq!(asked(&mut w), 1);
        w.h.answer(Event::MoreSections {
            route: Route::Home,
            load,
            sections: vec![shelf("Mixed for you", ["c", "d"])],
            done: false,
        });
        let titles = |w: &Window| match w.h.app.pages.get(&Route::Home) {
            Some(Loadable::Ready(page)) => page
                .sections
                .iter()
                .map(|s| s.title.clone())
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        assert_eq!(titles(&w), ["Quick picks", "Mixed for you"]);
        // Shelves for an older loading change nothing.
        w.h.answer(Event::MoreSections {
            route: Route::Home,
            load: load - 1,
            sections: vec![shelf("Stale", ["e", "f"])],
            done: false,
        });
        assert_eq!(titles(&w).len(), 2);
        // The new end in view: the next batch, which is the last.
        w.settle();
        assert_eq!(asked(&mut w), 1);
        w.h.answer(Event::MoreSections {
            route: Route::Home,
            load,
            sections: vec![shelf("Forgotten favourites", ["g", "h"])],
            done: true,
        });
        assert_eq!(titles(&w).len(), 3);
        w.settle();
        assert_eq!(asked(&mut w), 0);
    }

    #[test]
    fn a_search_of_one_kind_asks_for_more_one_batch_at_a_time() {
        let mut h = Harness::new();
        let route = Route::SearchOnly("glass".into(), "songs".into());
        h.app.load(route.clone());
        let load = h
            .requests()
            .into_iter()
            .find_map(|r| match r {
                Request::Page { load, .. } => Some(load),
                _ => None,
            })
            .expect("the page is asked for");
        let page = Page {
            sections: vec![Section {
                title: "Songs".into(),
                items: vec![Item::Track(song("a"))],
                ..Section::default()
            }],
            ..Page::default()
        };
        h.answer(Event::Page(route.clone(), load, Ok(page)));
        let asked = |h: &mut Harness| {
            h.requests()
                .iter()
                .filter(|r| matches!(r, Request::MoreResults { .. }))
                .count()
        };
        // The end in view frame after frame: one request until it answers.
        h.act(Action::MoreResults(route.clone()));
        h.act(Action::MoreResults(route.clone()));
        assert_eq!(asked(&mut h), 1);
        h.answer(Event::MoreResults {
            route: route.clone(),
            load,
            items: vec![Item::Track(song("b"))],
            done: false,
        });
        let shown = |h: &Harness| match h.app.pages.get(&route) {
            Some(Loadable::Ready(page)) => page.tracks().len(),
            _ => 0,
        };
        assert_eq!(shown(&h), 2);
        // The new end in view: the next batch, which is the last.
        h.act(Action::MoreResults(route.clone()));
        assert_eq!(asked(&mut h), 1);
        h.answer(Event::MoreResults {
            route: route.clone(),
            load,
            items: vec![Item::Track(song("c"))],
            done: true,
        });
        assert_eq!(shown(&h), 3);
        h.act(Action::MoreResults(route.clone()));
        assert_eq!(asked(&mut h), 0);
    }

    #[test]
    fn a_song_started_by_its_id_alone_gets_its_name() {
        let mut h = Harness::new();
        // An artist's Mix names only the song it starts with.
        h.act(Action::Play(
            Target::Watch {
                video_id: Some("a".into()),
                playlist_id: Some("RDa".into()),
            },
            None,
        ));
        assert_eq!(h.entry().1, "a");
        assert_eq!(h.app.playback.entry.as_ref().unwrap().track.title, "Song");
        // It is no music video (`App::started_by_id`).
        h.answer(Event::SongOf("a".into(), Ok(None)));
        // The player's answer names it.
        let (entry, _) = h.entry();
        let mut ready = ready();
        ready.info.title = Some("Yellow".into());
        ready.info.author = Some("Coldplay - Topic".into());
        h.answer(Event::Prepared {
            entry,
            video_id: h.app.playback.version.clone().unwrap_or_default(),
            result: Ok(ready),
        });
        let playing = &h.app.playback.entry.as_ref().unwrap().track;
        assert_eq!(
            (playing.title.as_str(), playing.artists.as_str()),
            ("Yellow", "Coldplay")
        );
        // Up next brings its cover and album, and leaves the name alone.
        let full = Track {
            video_id: "a".into(),
            title: "Yellow (Remastered)".into(),
            artists: "Coldplay".into(),
            album: Some("Parachutes".into()),
            thumbnail: Some(ytfast_core::read::Thumb {
                url: "https://example.com/cover.jpg".into(),
                width: 60,
                height: 60,
            }),
            ..Track::default()
        };
        h.answer(Event::UpNext {
            video_id: "a".into(),
            playlist_id: Some("RDa".into()),
            queue: h.app.queue.generation(),
            result: Ok((vec![full, song("b")], None)),
        });
        let playing = &h.app.playback.entry.as_ref().unwrap().track;
        assert_eq!(playing.title, "Yellow");
        assert_eq!(playing.album.as_deref(), Some("Parachutes"));
        assert!(playing.thumbnail.is_some());
        assert_eq!(
            h.app.queue.current().unwrap().track.album.as_deref(),
            Some("Parachutes")
        );
    }

    /// A radio's chips over Up next ("All", "Popular"...): they come with
    /// its Up next; one chosen shows at once and asks for its list from
    /// the song playing, whose songs take the place of those still to come
    /// (a song lined up by hand stays), more coming from it as they run
    /// out. A late answer, or one for a queue replaced since, is dropped;
    /// a failure chooses the chip playing before again.
    #[test]
    fn a_radios_chips_tune_it() {
        use ytfast_core::read::QueueChip;
        let mut h = Harness::new();
        h.act(Action::Play(
            Target::Watch {
                video_id: Some("a".into()),
                playlist_id: None,
            },
            None,
        ));
        let queue = h.app.queue.generation();
        let chip = |title: &str, n: u32| QueueChip {
            title: title.into(),
            selected: n == 0,
            playlist_id: format!("RDAT{n}a"),
            params: Some(format!("p{n}")),
        };
        let chips = vec![chip("All", 0), chip("Popular", 1), chip("Deep cuts", 2)];
        h.answer(Event::QueueChips {
            queue,
            chips: chips.clone(),
        });
        h.answer(Event::UpNext {
            video_id: "a".into(),
            playlist_id: None,
            queue,
            result: Ok((vec![song("a"), song("b"), song("c")], None)),
        });
        h.act(Action::PlayNext(song("x")));
        h.requests();
        let chosen = |h: &Harness| -> Vec<String> {
            let (_, chips) = h.app.radio_chips.as_ref().unwrap();
            chips
                .iter()
                .filter(|c| c.selected)
                .map(|c| c.title.clone())
                .collect()
        };
        let tuned = |requests: Vec<Request>| {
            requests.into_iter().find_map(|r| match r {
                Request::TuneRadio {
                    video_id,
                    playlist_id,
                    params,
                    queue,
                    ticket,
                } => Some((video_id, playlist_id, params, queue, ticket)),
                _ => None,
            })
        };
        let ids = |h: &Harness| -> Vec<String> {
            h.app
                .queue
                .entries()
                .iter()
                .map(|e| e.track.video_id.clone())
                .collect()
        };

        h.act(Action::TuneRadio("RDAT1a".into()));
        assert_eq!(chosen(&h), ["Popular"], "shown chosen at once");
        let (video_id, playlist_id, params, asked_for, ticket) =
            tuned(h.requests()).expect("its list asked for");
        assert_eq!(
            (video_id.as_str(), playlist_id.as_str(), params.as_deref()),
            ("a", "RDAT1a", Some("p1"))
        );
        assert_eq!(asked_for, queue);
        // Chosen again: nothing more is asked.
        h.act(Action::TuneRadio("RDAT1a".into()));
        assert_eq!(tuned(h.requests()), None);
        // Later chips for the same queue leave the one chosen alone.
        h.answer(Event::QueueChips { queue, chips });
        assert_eq!(chosen(&h), ["Popular"]);
        // Its songs (the song playing first) replace b and c; x stays.
        h.answer(Event::RadioTuned {
            queue,
            ticket,
            playlist_id: "RDAT1a".into(),
            result: Ok(vec![song("a"), song("p"), song("q")]),
        });
        assert_eq!(ids(&h), ["a", "x", "p", "q"]);
        assert_eq!(h.app.queue.source.as_deref(), Some("RDAT1a"));

        // Two chosen quickly: only the last one's answer counts.
        h.act(Action::TuneRadio("RDAT2a".into()));
        let first = tuned(h.requests()).unwrap().4;
        h.act(Action::TuneRadio("RDAT0a".into()));
        let second = tuned(h.requests()).unwrap().4;
        h.answer(Event::RadioTuned {
            queue,
            ticket: first,
            playlist_id: "RDAT2a".into(),
            result: Ok(vec![song("a"), song("d")]),
        });
        assert_eq!(ids(&h), ["a", "x", "p", "q"], "a late answer is dropped");
        // Failed: the chip playing before is chosen again.
        h.answer(Event::RadioTuned {
            queue,
            ticket: second,
            playlist_id: "RDAT0a".into(),
            result: Err("offline".into()),
        });
        assert_eq!(chosen(&h), ["Popular"]);
        assert_eq!(ids(&h), ["a", "x", "p", "q"]);

        // A new queue: its old chips are not its own, and a late answer
        // for the old one changes nothing.
        h.act(Action::Play(
            Target::Watch {
                video_id: Some("z".into()),
                playlist_id: None,
            },
            None,
        ));
        assert_ne!(h.app.queue.generation(), queue);
        h.act(Action::TuneRadio("RDAT2a".into()));
        assert_eq!(tuned(h.requests()), None, "no chips of its own yet");
        h.answer(Event::RadioTuned {
            queue,
            ticket: second,
            playlist_id: "RDAT0a".into(),
            result: Ok(vec![song("z"), song("e")]),
        });
        assert_eq!(ids(&h), ["z", "x"], "only what was lined up by hand");
    }

    #[test]
    fn a_library_tab_loads_again_in_the_order_chosen() {
        let mut h = Harness::new();
        h.act(Action::SortLibrary(SortOrder {
            title: "A to Z".into(),
            browse_id: "FEmusic_liked_videos".into(),
            params: "az".into(),
            keeps: None,
        }));
        let asked = |requests: Vec<Request>| {
            requests.into_iter().find_map(|r| match r {
                Request::Page {
                    route: Route::LibrarySongs,
                    order,
                    ..
                } => Some(order),
                _ => None,
            })
        };
        assert_eq!(asked(h.requests()), Some(Some("az".to_string())));
        // Later loadings keep it; other tabs keep their own.
        h.app.load(Route::LibrarySongs);
        assert_eq!(asked(h.requests()), Some(Some("az".to_string())));
        h.app.load(Route::LibraryAlbums);
        assert!(h.requests().iter().any(|r| matches!(
            r,
            Request::Page {
                route: Route::LibraryAlbums,
                order: None,
                ..
            }
        )));
    }

    #[test]
    fn a_removed_past_search_stays_gone() {
        let mut h = Harness::new();
        let past = |text: &str, token: &str| SuggestedWords {
            text: text.into(),
            forget: Some(token.into()),
        };
        let found = ytfast_core::read::Suggestions {
            words: vec![past("faded", "t1"), past("yellow", "t2")],
            items: Vec::new(),
        };
        h.act(Action::Suggest(String::new()));
        h.answer(Event::Suggestions(String::new(), found.clone()));
        h.requests();
        h.act(Action::ForgetSearch {
            words: "faded".into(),
            token: "t1".into(),
        });
        // Gone from the list at once, and YouTube is asked to forget it.
        let shown: Vec<&str> = h
            .app
            .suggestions
            .1
            .words
            .iter()
            .map(|w| w.text.as_str())
            .collect();
        assert_eq!(shown, ["yellow"]);
        assert!(h.requests().iter().any(|r| matches!(
            r,
            Request::Edit(Edit::ForgetSearch { token, .. }) if token == "t1"
        )));
        // An answer asked for before YouTube forgot it leaves it out too.
        h.act(Action::Suggest(String::new()));
        h.answer(Event::Suggestions(String::new(), found.clone()));
        assert_eq!(h.app.suggestions.1.words.len(), 1);
        // Refused: it may show again.
        h.answer(Event::EditFailed(
            Edit::ForgetSearch {
                words: "faded".into(),
                token: "t1".into(),
            },
            "no".into(),
        ));
        h.answer(Event::Suggestions(String::new(), found));
        assert_eq!(h.app.suggestions.1.words.len(), 2);
    }

    #[test]
    fn an_older_loading_of_a_page_is_dropped() {
        let mut h = Harness::new();
        h.app.load(Route::Home);
        h.app.load(Route::Home);
        let loads: Vec<u64> = h
            .requests()
            .into_iter()
            .filter_map(|r| match r {
                Request::Page { load, .. } => Some(load),
                _ => None,
            })
            .collect();
        let [older, newer] = loads[..] else {
            panic!("two loadings: {loads:?}");
        };
        h.answer(Event::Page(Route::Home, older, Err("old".into())));
        assert!(matches!(
            h.app.pages.get(&Route::Home),
            Some(Loadable::Loading)
        ));
        h.answer(Event::Page(Route::Home, newer, Err("new".into())));
        assert!(matches!(
            h.app.pages.get(&Route::Home),
            Some(Loadable::Failed(message)) if message == "new"
        ));
    }

    /// A song with a music video (as Up next pairs them).
    fn song_with_video(id: &str, video: &str) -> Track {
        Track {
            more: Some(Box::new(ytfast_core::read::TrackMore {
                counterpart: Some(video.to_string()),
                ..Default::default()
            })),
            ..song(id)
        }
    }

    /// A video with no map of its song in it.
    fn pair(video: &str) -> VideoPair {
        VideoPair {
            video: video.into(),
            segments: Vec::new(),
        }
    }

    /// The song's music 21 s into its video, as Despacito's.
    fn late_start() -> Vec<ytfast_core::read::Segment> {
        vec![ytfast_core::read::Segment {
            song_ms: 0,
            video_ms: 21_000,
            length_ms: 228_000,
        }]
    }

    /// What was asked to be got ready (to play, or ahead), by ID.
    fn prepares(requests: &[Request], play: bool) -> Vec<String> {
        requests
            .iter()
            .filter_map(|r| match r {
                Request::Prepare {
                    video_id, play: p, ..
                } if *p == play => Some(video_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn videos_asked(requests: &[Request]) -> Vec<String> {
        requests
            .iter()
            .filter_map(|r| match r {
                Request::Video { video_id, .. } => Some(video_id.clone()),
                _ => None,
            })
            .collect()
    }

    /// Where the player was told to start the song.
    fn started_from(commands: &[Command]) -> Option<f64> {
        commands.iter().find_map(|c| match c {
            Command::Play { from, .. } => Some(*from),
            _ => None,
        })
    }

    /// The player says the song playing is at `position`.
    fn at(h: &mut Harness, position: f64) {
        let (entry, _) = h.entry();
        h.app.audio.set_status(|s| {
            s.entry = Some(entry);
            s.position = position;
            s.length = 200.0;
        });
        h.frame();
    }

    /// The video mode plays the queue's songs as their videos (Next, and
    /// the song after, got ready ahead as its video); a song chosen
    /// anywhere else plays as a song, and the mode is off.
    #[test]
    fn the_video_mode_keeps_to_the_queue() {
        let mut h = Harness::new();
        let mut b = song("b");
        b.kind = TrackKind::MusicVideo;
        h.act(Action::PlayTracks {
            tracks: vec![song_with_video("a", "va"), b, song("c")],
            start: 0,
            source: None,
        });
        h.ready();
        at(&mut h, 42.0);
        h.requests();
        h.commands();

        // Turned on halfway through: its video plays on from there.
        h.act(Action::VideoMode(true));
        assert_eq!(prepares(&h.requests(), true), ["va"]);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(42.0));
        let asked = h.requests();
        assert_eq!(videos_asked(&asked), ["va"]);
        // The next is a video itself: got ready ahead as it is.
        assert_eq!(prepares(&asked, false), ["b"]);

        // Next: the video plays from its start, and its picture comes.
        h.act(Action::Next);
        assert_eq!(prepares(&h.requests(), true), ["b"]);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(0.0));
        let asked = h.requests();
        assert_eq!(videos_asked(&asked), ["b"]);
        // Whether the song after has a video is asked first, then it is got
        // ready as its video.
        assert!(prepares(&asked, false).is_empty());
        assert!(
            asked
                .iter()
                .any(|r| matches!(r, Request::Details(id) if id == "c"))
        );
        h.answer(Event::SongVideo("c".into(), Ok(Some(pair("vc")))));
        assert_eq!(prepares(&h.requests(), false), ["vc"]);
        h.act(Action::Next);
        assert_eq!(prepares(&h.requests(), true), ["vc"]);
        assert!(h.app.video_mode);

        // A song chosen on a page: a song again.
        h.act(Action::PlayTracks {
            tracks: vec![song_with_video("d", "vd")],
            start: 0,
            source: None,
        });
        assert!(!h.app.video_mode);
        assert!(h.app.video.is_none());
        assert_eq!(prepares(&h.requests(), true), ["d"]);
    }

    /// Paused, the switch changes the version and keeps it paused, at the
    /// same moment (the owner found it playing); Play then plays it.
    #[test]
    fn the_switch_keeps_a_paused_song_paused() {
        let mut h = Harness::new();
        h.act(Action::PlayTracks {
            tracks: vec![song_with_video("a", "va")],
            start: 0,
            source: None,
        });
        h.ready();
        at(&mut h, 42.0);
        h.app.audio.set_status(|s| s.paused = true);
        h.frame();
        h.requests();
        h.commands();
        let paused_play = |commands: &[Command]| {
            commands.iter().find_map(|c| match c {
                Command::Play { from, paused, .. } => Some((*from, *paused)),
                _ => None,
            })
        };
        h.act(Action::VideoMode(true));
        assert_eq!(prepares(&h.requests(), true), ["va"]);
        h.ready();
        assert_eq!(paused_play(&h.commands()), Some((42.0, true)));
        // And back, still paused.
        at(&mut h, 42.0);
        h.app.audio.set_status(|s| s.paused = true);
        h.frame();
        h.act(Action::VideoMode(false));
        h.ready();
        assert_eq!(paused_play(&h.commands()), Some((42.0, true)));
        // Playing, the switch plays the other version on.
        at(&mut h, 50.0);
        h.app.audio.set_status(|s| s.paused = false);
        h.frame();
        h.act(Action::VideoMode(true));
        h.ready();
        assert_eq!(paused_play(&h.commands()), Some((50.0, false)));
    }

    /// Turned off, the song plays on from where its video was; a video
    /// itself keeps playing, only its picture goes.
    #[test]
    fn turning_the_video_mode_off_plays_the_song_from_there() {
        let mut h = Harness::new();
        h.act(Action::VideoMode(true));
        h.act(Action::PlayNext(song_with_video("a", "va")));
        h.requests();
        h.ready();
        assert_eq!(h.app.playback.version.as_deref(), Some("va"));
        at(&mut h, 30.0);
        h.requests();
        h.commands();
        h.act(Action::VideoMode(false));
        assert_eq!(prepares(&h.requests(), true), ["a"]);
        assert!(h.app.video.is_none());
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(30.0));

        // A video itself: the same sound, so nothing is fetched again.
        let mut h = Harness::new();
        let mut v = song("v");
        v.kind = TrackKind::MusicVideo;
        h.act(Action::PlayNext(v));
        // (YouTube pairs it with no song.)
        h.answer(Event::SongOf("v".into(), Ok(None)));
        h.ready();
        h.requests();
        h.act(Action::VideoMode(true));
        let asked = h.requests();
        assert!(prepares(&asked, true).is_empty());
        assert_eq!(videos_asked(&asked), ["v"]);
        h.act(Action::VideoMode(false));
        assert!(prepares(&h.requests(), true).is_empty());
        assert!(h.app.video.is_none());
    }

    // ---- Songs, not their music videos ----

    /// A song (`MUSIC_VIDEO_TYPE_ATV`), a music video, and a fan's upload.
    fn own_song(id: &str) -> Track {
        Track {
            kind: TrackKind::Song,
            ..song(id)
        }
    }

    fn music_video(id: &str) -> Track {
        Track {
            kind: TrackKind::MusicVideo,
            ..song(id)
        }
    }

    fn other_kind(id: &str, kind: &str) -> Track {
        Track {
            kind: TrackKind::Other(format!("MUSIC_VIDEO_TYPE_{kind}")),
            ..song(id)
        }
    }

    /// The song `id` of the music video `video`, as its details pair them,
    /// its music 21 s into the video with `mapped`.
    fn song_of_video(id: &str, video: &str, mapped: bool) -> Track {
        let mut track = song_with_video(id, video);
        track.kind = TrackKind::Song;
        if mapped {
            track.more.as_mut().unwrap().segments = late_start();
        }
        track
    }

    /// The videos whose song was asked for, and the radios and lists asked
    /// for more songs (from which song, and which list).
    fn songs_wanted(requests: &[Request]) -> Vec<String> {
        requests
            .iter()
            .filter_map(|r| match r {
                Request::SongOf(id) => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    fn more_wanted(requests: &[Request]) -> Vec<(String, Option<String>)> {
        requests
            .iter()
            .filter_map(|r| match r {
                Request::UpNext {
                    video_id,
                    playlist_id,
                    ..
                } => Some((video_id.clone(), playlist_id.clone())),
                _ => None,
            })
            .collect()
    }

    fn queued(h: &Harness) -> Vec<String> {
        h.app
            .queue
            .entries()
            .iter()
            .map(|e| e.track.video_id.clone())
            .collect()
    }

    fn play_list(h: &mut Harness, tracks: Vec<Track>, source: Option<&str>) {
        h.act(Action::PlayTracks {
            tracks,
            start: 0,
            source: source.map(str::to_string),
        });
    }

    fn more_songs(h: &mut Harness, from: &str, list: Option<&str>, tracks: Vec<Track>) {
        h.answer(Event::UpNext {
            video_id: from.into(),
            playlist_id: list.map(str::to_string),
            queue: h.app.queue.generation(),
            result: Ok((tracks, None)),
        });
    }

    /// A music video pressed: its song is asked for, and plays in its
    /// place, its radio asked from the song. With the setting off, the
    /// video plays, and its own radio.
    #[test]
    fn a_music_video_plays_as_its_song() {
        let mut h = Harness::new();
        let mut row = music_video("v");
        row.set_video_id = Some("row1".into());
        play_list(&mut h, vec![row.clone()], None);
        let asked = h.requests();
        assert_eq!(songs_wanted(&asked), ["v"]);
        assert!(prepares(&asked, true).is_empty());
        assert!(more_wanted(&asked).is_empty(), "no radio of a video");
        let (entry, _) = h.entry();
        h.answer(Event::SongOf(
            "v".into(),
            Ok(Some(song_of_video("s", "v", true))),
        ));
        let asked = h.requests();
        assert_eq!(prepares(&asked, true), ["s"]);
        assert_eq!(more_wanted(&asked), [("s".into(), None)]);
        assert_eq!(h.entry(), (entry, "s"), "the same entry, its song");
        let playing = &h.app.playback.entry.as_ref().unwrap().track;
        assert_eq!(playing.set_video_id.as_deref(), Some("row1"));
        assert_eq!(playing.video(), Some("v"), "the video for the switch");
        assert_eq!(queued(&h), ["s"]);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(0.0));
        assert!(more_wanted(&h.requests()).is_empty(), "asked once");
        // The switch plays the video it came from.
        h.act(Action::VideoMode(true));
        assert_eq!(prepares(&h.requests(), true), ["v"]);

        let mut h = Harness::new();
        h.act(Action::Toggle(Setting::SongsFirst));
        assert!(
            h.requests()
                .iter()
                .any(|r| matches!(r, Request::SongsFirst(false)))
        );
        play_list(&mut h, vec![row], None);
        let asked = h.requests();
        assert!(songs_wanted(&asked).is_empty());
        assert_eq!(prepares(&asked, true), ["v"]);
        assert_eq!(more_wanted(&asked), [("v".into(), None)]);
    }

    /// A video that comes next is asked for its song while the song before
    /// it plays, and got ready as the song. One with no song plays as
    /// itself and is not asked again; one whose song could not be asked for
    /// plays too, and is asked again the next time.
    #[test]
    fn a_music_video_to_come_becomes_its_song_ahead() {
        let start = || {
            let mut h = Harness::new();
            play_list(
                &mut h,
                vec![own_song("a"), music_video("v"), own_song("b")],
                Some("PL1"),
            );
            h.ready();
            let asked = h.requests();
            assert_eq!(songs_wanted(&asked), ["v"]);
            assert!(prepares(&asked, false).is_empty(), "never the video");
            h
        };
        let mut h = start();
        let ids: Vec<u64> = h.app.queue.entries().iter().map(|e| e.id).collect();
        let found = song_of_video("s", "v", false);
        h.answer(Event::SongOf("v".into(), Ok(Some(found))));
        assert_eq!(prepares(&h.requests(), false), ["s"]);
        assert_eq!(queued(&h), ["a", "s", "b"]);
        let now: Vec<u64> = h.app.queue.entries().iter().map(|e| e.id).collect();
        assert_eq!(ids, now);

        let mut h = start();
        h.answer(Event::SongOf("v".into(), Ok(None)));
        assert_eq!(prepares(&h.requests(), false), ["v"]);
        h.act(Action::Next);
        let asked = h.requests();
        assert_eq!(prepares(&asked, true), ["v"]);
        assert!(songs_wanted(&asked).is_empty());

        let mut h = start();
        h.answer(Event::SongOf("v".into(), Err("no network".into())));
        assert_eq!(prepares(&h.requests(), false), ["v"]);
        h.act(Action::Next);
        let asked = h.requests();
        assert_eq!(prepares(&asked, true), ["v"]);
        assert!(songs_wanted(&asked).is_empty(), "not over and over");
        play_list(&mut h, vec![music_video("v")], None);
        assert_eq!(songs_wanted(&h.requests()), ["v"]);
    }

    /// A video given to the player to follow the song playing, when its
    /// song becomes known: the player lets it go and is given the song, or
    /// the video would sound under the song's name.
    #[test]
    fn a_video_given_ahead_gives_way_to_its_song() {
        let mut h = Harness::new();
        // Its kind is not known, so nothing says it is a video.
        play_list(&mut h, vec![own_song("a"), song("v")], Some("PL1"));
        h.ready();
        ready_ahead(&mut h, "v");
        assert!(h.app.playback.ahead.is_some());
        h.requests();
        h.commands();
        more_songs(
            &mut h,
            "v",
            Some("PL1"),
            vec![song_of_video("s", "v", true)],
        );
        assert!(h.commands().iter().any(|c| matches!(c, Command::Unqueue)));
        assert!(h.app.playback.ahead.is_none());
        assert_eq!(queued(&h), ["a", "s"]);
        assert_eq!(prepares(&h.requests(), false), ["s"]);
        ready_ahead(&mut h, "s");
        let ahead = h.app.playback.ahead.as_ref().expect("the song follows");
        assert_eq!(ahead.version, "s");
    }

    /// The video mode turned off while a video gets ready: the video is not
    /// played before its song is known.
    #[test]
    fn the_video_mode_off_waits_for_the_song() {
        let mut h = Harness::new();
        h.app.video_mode = true;
        h.act(Action::PlayNext(music_video("v")));
        assert_eq!(prepares(&h.requests(), true), ["v"]);
        h.act(Action::VideoMode(false));
        h.ready();
        assert_eq!(plays(&h.commands()), 0);
        assert_eq!(songs_wanted(&h.requests()), ["v"]);
        h.answer(Event::SongOf(
            "v".into(),
            Ok(Some(song_of_video("s", "v", true))),
        ));
        assert_eq!(prepares(&h.requests(), true), ["s"]);

        // Playing as its video, whose song its details named: Song plays
        // the song on, from the same music.
        let mut h = Harness::new();
        h.app.video_mode = true;
        h.act(Action::PlayNext(music_video("v")));
        h.ready();
        h.answer(Event::SongOf(
            "v".into(),
            Ok(Some(song_of_video("s", "v", true))),
        ));
        assert_eq!(h.entry().1, "v", "the one playing is left alone");
        at(&mut h, 61.0);
        h.requests();
        h.commands();
        h.act(Action::VideoMode(false));
        assert_eq!(prepares(&h.requests(), true), ["s"]);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(40.0));
        assert_eq!(queued(&h), ["s"]);
    }

    /// A playlist that has played to its end on a music video goes on with
    /// the radio of the video's song; something else played meanwhile, the
    /// late answer asks for nothing.
    #[test]
    fn the_radio_after_a_list_is_asked_from_a_song() {
        let start = || {
            let mut h = Harness::new();
            play_list(&mut h, vec![own_song("a"), music_video("v")], Some("PL1"));
            h.ready();
            assert_eq!(
                more_wanted(&h.requests()),
                [("v".into(), Some("PL1".into()))]
            );
            // Its own list again, from its first song: nothing new.
            more_songs(
                &mut h,
                "v",
                Some("PL1"),
                vec![own_song("a"), music_video("v")],
            );
            assert!(more_wanted(&h.requests()).is_empty());
            h
        };
        let mut h = start();
        let found = song_of_video("s", "v", true);
        h.answer(Event::SongOf("v".into(), Ok(Some(found.clone()))));
        assert_eq!(more_wanted(&h.requests()), [("s".into(), None)]);

        let mut h = start();
        play_list(
            &mut h,
            vec![own_song("x"), own_song("y"), own_song("z")],
            None,
        );
        h.requests();
        h.answer(Event::SongOf("v".into(), Ok(Some(found))));
        assert!(more_wanted(&h.requests()).is_empty());

        // No song at all: the nearest song before it.
        let mut h = start();
        h.answer(Event::SongOf("v".into(), Ok(None)));
        assert_eq!(more_wanted(&h.requests()), [("a".into(), None)]);
        // A fan's upload pressed alone: its own, for want of better.
        let mut h = Harness::new();
        play_list(&mut h, vec![other_kind("fan", "UGC")], None);
        assert_eq!(more_wanted(&h.requests()), [("fan".into(), None)]);
    }

    /// A tile that names a video and the video's radio (`RDAMVM` and its
    /// ID) plays the song and the song's radio.
    #[test]
    fn a_tiles_radio_of_a_video_becomes_the_songs() {
        let mut h = Harness::new();
        h.act(Action::Play(
            Target::Watch {
                video_id: Some("v".into()),
                playlist_id: Some("RDAMVMv".into()),
            },
            Some(music_video("v")),
        ));
        assert!(more_wanted(&h.requests()).is_empty());
        h.answer(Event::SongOf(
            "v".into(),
            Ok(Some(song_of_video("s", "v", true))),
        ));
        let asked = h.requests();
        assert_eq!(prepares(&asked, true), ["s"]);
        assert_eq!(more_wanted(&asked), [("s".into(), Some("RDAMVMs".into()))]);
    }

    /// The lists YouTube fills keep to songs: fans' uploads, videos and
    /// episodes stay out, unless few songs came, the video mode is on, or
    /// it is an episode's own radio. A playlist keeps what it holds.
    #[test]
    fn lists_youtube_fills_keep_to_songs() {
        let mixed = |songs: usize| -> Vec<Track> {
            let mut tracks = vec![
                other_kind("fan", "UGC"),
                music_video("clip"),
                other_kind("episode", "PODCAST_EPISODE"),
            ];
            tracks.extend((0..songs).map(|i| own_song(&format!("s{i}"))));
            tracks
        };
        let after = |h: &Harness| queued(h)[1..].to_vec();
        let mut h = Harness::new();
        play_list(&mut h, vec![own_song("a")], None);
        more_songs(&mut h, "a", None, mixed(12));
        assert_eq!(after(&h).len(), 12);
        assert!(after(&h).iter().all(|id| id.starts_with('s')));
        // Few songs: an artist's video may have one.
        play_list(&mut h, vec![own_song("a")], None);
        more_songs(&mut h, "a", None, mixed(3));
        assert_eq!(after(&h), ["clip", "s0", "s1", "s2"]);
        // An artist's Shuffle, too; YouTube's own playlist not.
        play_list(&mut h, vec![own_song("a")], Some("RDAO1"));
        more_songs(&mut h, "a", Some("RDAO1"), mixed(12));
        assert_eq!(after(&h).len(), 12);
        play_list(&mut h, vec![own_song("a")], Some("RDCLAK1"));
        more_songs(&mut h, "a", Some("RDCLAK1"), mixed(12));
        assert_eq!(after(&h).len(), 15);
        // In the video mode videos are wanted.
        play_list(&mut h, vec![own_song("a")], None);
        h.app.video_mode = true;
        more_songs(&mut h, "a", None, mixed(12));
        assert_eq!(after(&h).len(), 15);
        // An episode's radio is episodes.
        play_list(&mut h, vec![other_kind("e", "PODCAST_EPISODE")], None);
        assert_eq!(h.entry().1, "e");
        let episodes = vec![other_kind("e2", "PODCAST_EPISODE")];
        more_songs(&mut h, "e", None, episodes);
        assert_eq!(after(&h), ["e2"]);
        // With the setting off, everything, as YouTube gives it.
        h.act(Action::Toggle(Setting::SongsFirst));
        play_list(&mut h, vec![own_song("a")], None);
        more_songs(&mut h, "a", None, mixed(12));
        assert_eq!(after(&h).len(), 15);
    }

    /// Nothing but fans' uploads came as the queue ran out: said so, not
    /// silence.
    #[test]
    fn a_radio_of_uploads_alone_says_so() {
        let mut h = Harness::new();
        h.play(&["a"]);
        h.act(Action::Next);
        assert_eq!(h.app.playback.state, PlayState::WaitingForMore);
        more_songs(&mut h, "a", None, vec![other_kind("fan", "UGC")]);
        assert_eq!(queued(&h), ["a"]);
        assert!(h.app.notice.is_some());
    }

    /// A playlist at its end lists its rows again, as videos where the
    /// queue has their songs: they are known by their places in it.
    #[test]
    fn a_playlist_does_not_start_over_as_videos() {
        let row = |track: Track, row: &str| Track {
            set_video_id: Some(row.into()),
            ..track
        };
        let mut h = Harness::new();
        play_list(
            &mut h,
            vec![row(own_song("s1"), "r1"), row(own_song("s2"), "r2")],
            Some("PL1"),
        );
        let again = vec![row(music_video("v1"), "r1"), row(music_video("v2"), "r2")];
        more_songs(&mut h, "s2", Some("PL1"), again);
        assert_eq!(queued(&h), ["s1", "s2"]);
        assert!(more_wanted(&h.requests()).contains(&("s2".into(), None)));
    }

    /// An album whose page names music videos: once its own playlist has
    /// named the songs, the page, the ticked rows and the queue have them,
    /// and Shuffle starts songs. An older loading's answer is dropped.
    #[test]
    fn an_albums_page_of_videos_becomes_its_songs() {
        let mut h = Harness::new();
        let route = Route::Browse {
            id: "MPREb_1".into(),
            params: None,
        };
        let rows: Vec<Track> = (1..=3)
            .map(|i| Track {
                set_video_id: Some(format!("r{i}")),
                ..music_video(&format!("v{i}"))
            })
            .collect();
        let songs: Vec<(String, Track)> = rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let song = own_song(&format!("s{}", i + 1));
                (row.video_id.clone(), row.as_song(&song))
            })
            .collect();
        h.act(Action::Navigate(route.clone()));
        let load = h.app.page_loads[&route];
        let page = Page {
            sections: vec![Section {
                items: rows.iter().cloned().map(Item::Track).collect(),
                ..Section::default()
            }],
            ..Page::default()
        };
        h.answer(Event::Page(route.clone(), load, Ok(page)));
        h.act(Action::ToggleSelected(rows[1].clone()));
        // Pressed before the songs were known: the first is asked for.
        play_list(&mut h, rows.clone(), None);
        assert_eq!(songs_wanted(&h.requests()), ["v1"]);
        h.answer(Event::AlbumSongs {
            route: route.clone(),
            load: load + 1,
            songs: songs.clone(),
        });
        assert_eq!(queued(&h), ["v1", "v2", "v3"], "another loading's");
        h.answer(Event::AlbumSongs {
            route: route.clone(),
            load,
            songs,
        });
        assert_eq!(queued(&h), ["s1", "s2", "s3"]);
        assert_eq!(prepares(&h.requests(), true), ["s1"]);
        let Some(Loadable::Ready(page)) = h.app.pages.get(&route) else {
            panic!("the album")
        };
        let shown = page.tracks();
        let ids: Vec<&str> = shown.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["s1", "s2", "s3"]);
        assert_eq!(h.app.selected[0].video_id, "s2");
        assert!(h.app.plays_row(&shown[0]));
        h.act(Action::Shuffle {
            tracks: shown,
            source: None,
            first: Some("s2".into()),
        });
        assert_eq!(prepares(&h.requests(), true), ["s2"]);
    }

    /// A song in the place of a playlist's video: the row still shows as
    /// playing, and a like is the song's, one change to the account.
    #[test]
    fn a_videos_row_shows_as_playing_while_its_song_does() {
        let mut h = Harness::new();
        play_list(&mut h, vec![music_video("v"), own_song("b")], Some("PL1"));
        h.answer(Event::SongOf(
            "v".into(),
            Ok(Some(song_of_video("s", "v", true))),
        ));
        h.ready();
        assert!(h.app.plays_row(&music_video("v")));
        assert!(h.app.plays_row(&own_song("s")));
        assert!(!h.app.plays_row(&own_song("b")));
        h.requests();
        let playing = h.app.playback.entry.as_ref().unwrap().track.clone();
        h.act(Action::Rate(playing.video_id, LikeState::Liked));
        let rated: Vec<String> = h
            .requests()
            .into_iter()
            .filter_map(|r| match r {
                Request::Edit(Edit::Rate { video_id, .. }) => Some(video_id),
                _ => None,
            })
            .collect();
        assert_eq!(rated, ["s"]);
    }

    /// YTFast closed partway through a music video starts its song at the
    /// same music, by YouTube's map; with no map, the video that once.
    #[test]
    fn a_video_left_partway_goes_on_as_its_song() {
        let left = || {
            let mut h = Harness::new();
            h.app.left_off = Some(LeftOff {
                tracks: vec![music_video("v"), own_song("b")],
                current: 0,
                lined_up: Vec::new(),
                at: 100.0,
                title: None,
                source: Some("PL1".into()),
                radar: Vec::new(),
            });
            h.app.pick_up();
            assert!(h.requests().is_empty(), "nothing until Play");
            h.act(Action::TogglePause);
            assert_eq!(songs_wanted(&h.requests()), ["v"]);
            h
        };
        let mut h = left();
        let found = song_of_video("s", "v", true);
        h.answer(Event::SongOf("v".into(), Ok(Some(found))));
        assert_eq!(prepares(&h.requests(), true), ["s"]);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(79.0));

        let mut h = left();
        let found = song_of_video("s", "v", false);
        h.answer(Event::SongOf("v".into(), Ok(Some(found))));
        assert_eq!(prepares(&h.requests(), true), ["v"]);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(100.0));
        // Played again, from its start, it is the song.
        h.act(Action::Next);
        h.requests();
        h.act(Action::Previous);
        assert_eq!(prepares(&h.requests(), true), ["s"]);
    }

    /// A song started by its ID alone may be a music video: it is asked for
    /// its song first, and plays as that. Up next's answer may say so sooner.
    #[test]
    fn a_video_started_by_its_id_alone_becomes_its_song() {
        let mix = |h: &mut Harness| {
            h.act(Action::Play(
                Target::Watch {
                    video_id: Some("v".into()),
                    playlist_id: Some("RDEM1".into()),
                },
                None,
            ));
            let asked = h.requests();
            assert!(prepares(&asked, true).is_empty(), "not the video");
            assert!(
                asked
                    .iter()
                    .any(|r| matches!(r, Request::SongOf(id) if id == "v"))
            );
        };
        let rows = vec![song_of_video("s", "v", true), own_song("b")];
        let mut h = Harness::new();
        mix(&mut h);
        more_songs(&mut h, "v", Some("RDEM1"), rows.clone());
        assert_eq!(prepares(&h.requests(), true), ["s"]);
        assert_eq!(queued(&h), ["s", "b"]);
        assert_eq!(h.app.playback.entry.as_ref().unwrap().track.title, "S");

        // A song after all: it plays.
        let mut h = Harness::new();
        mix(&mut h);
        h.answer(Event::SongOf("v".into(), Ok(None)));
        assert_eq!(prepares(&h.requests(), true), ["v"]);
        h.ready();
        assert_eq!(h.app.playback.state, PlayState::Playing);

        // With the setting off, at once, as it is.
        let mut h = Harness::new();
        h.app.settings.songs_first = false;
        h.act(Action::Play(
            Target::Watch {
                video_id: Some("v".into()),
                playlist_id: Some("RDEM1".into()),
            },
            None,
        ));
        assert_eq!(prepares(&h.requests(), true), ["v"]);
    }

    /// The music video's answer, on its way when its song became known,
    /// does not pass for the song's; nor does the player move on to a video
    /// it was given before.
    #[test]
    fn a_late_answer_for_the_video_is_not_the_songs() {
        let mut h = Harness::new();
        play_list(&mut h, vec![music_video("v"), own_song("b")], Some("PL1"));
        h.answer(Event::SongOf("v".into(), Ok(None)));
        assert_eq!(prepares(&h.requests(), true), ["v"]);
        let (entry, _) = h.entry();
        // Its album's playlist names the song after all.
        let rows = vec![song_of_video("s", "v", true)];
        h.app.learn_pairs(&rows);
        assert_eq!(prepares(&h.requests(), true), ["s"]);
        h.answer(Event::Prepared {
            entry,
            video_id: "v".into(),
            result: Ok(ready()),
        });
        assert_eq!(h.app.playback.state, PlayState::Preparing, "the video's");
        h.ready();
        assert_eq!(h.app.playback.state, PlayState::Playing);
        assert_eq!(h.app.playback.version.as_deref(), Some("s"));
        // And "it has none" said late takes the song from nobody.
        h.answer(Event::SongOf("v".into(), Ok(None)));
        assert!(matches!(h.app.songs_of.get("v"), Some(Some(_))));
    }

    /// Nothing is found ahead for a music video under the pointer (it is
    /// not what plays), nor its lyrics asked for while its song is not
    /// known; once it is, the song's are.
    #[test]
    fn a_video_waiting_for_its_song_asks_for_nothing_of_its_own() {
        let warmed = |requests: &[Request]| -> Vec<String> {
            requests
                .iter()
                .filter_map(|r| match r {
                    Request::Warm(id) => Some(id.clone()),
                    _ => None,
                })
                .collect()
        };
        let lyrics = |requests: &[Request]| -> Vec<String> {
            requests
                .iter()
                .filter_map(|r| match r {
                    Request::Lyrics { video_id, .. } => Some(video_id.clone()),
                    _ => None,
                })
                .collect()
        };
        let mut h = Harness::new();
        h.app.warm("v", &TrackKind::MusicVideo);
        assert!(h.requests().is_empty());
        play_list(&mut h, vec![music_video("v"), own_song("b")], Some("PL1"));
        h.app.now_playing = true;
        h.app.want_song_extras();
        assert!(lyrics(&h.requests()).is_empty());
        h.answer(Event::SongOf(
            "v".into(),
            Ok(Some(song_of_video("s", "v", true))),
        ));
        h.app.want_song_extras();
        assert_eq!(lyrics(&h.requests()), ["s"]);
        h.app.warm("v", &TrackKind::MusicVideo);
        h.app
            .warm("fan", &TrackKind::Other("MUSIC_VIDEO_TYPE_UGC".into()));
        assert_eq!(warmed(&h.requests()), ["s", "fan"]);
    }

    /// The explicit mark one answer brings is known for the song wherever
    /// it shows, and kept with the queue; never for another of its name.
    #[test]
    fn a_song_once_marked_explicit_shows_it_everywhere() {
        let mut h = Harness::new();
        h.play(&["a", "b"]);
        let playing = h.app.playback.entry.as_ref().unwrap().track.clone();
        assert!(!h.app.explicit(&playing));
        let marked = |id: &str, video: Option<&str>| Track {
            more: Some(Box::new(ytfast_core::read::TrackMore {
                explicit: true,
                counterpart: video.map(str::to_string),
                ..Default::default()
            })),
            ..song(id)
        };
        // (An answer for older typing teaches it as well.)
        h.answer(Event::Suggestions(
            "older".into(),
            ytfast_core::read::Suggestions {
                items: vec![Item::Track(marked("a", Some("va")))],
                ..Default::default()
            },
        ));
        assert!(h.app.explicit(&playing));
        assert!(h.app.explicit(&music_video("va")), "and its video");
        let clean = Track {
            title: playing.title.clone(),
            ..song("clean")
        };
        assert!(!h.app.explicit(&clean));
        let kept = h.app.left_off().unwrap().tracks;
        assert!(kept[0].explicit());
        assert!(!kept[1].explicit());
        assert!(kept[1].more.is_none(), "nothing written without a mark");
        h.answer(Event::Explicit("b".into()));
        assert!(h.app.explicit(&song("b")));
    }

    /// A song whose video is not known waits for its details in the video
    /// mode, then plays as its video; one without a video, or whose
    /// details did not load, plays as itself.
    #[test]
    fn the_video_mode_waits_to_hear_of_a_songs_video() {
        let mut h = Harness::new();
        h.app.video_mode = true;
        h.act(Action::PlayNext(song("a")));
        let asked = h.requests();
        assert!(prepares(&asked, true).is_empty());
        assert!(
            asked
                .iter()
                .any(|r| matches!(r, Request::Details(id) if id == "a"))
        );
        assert!(matches!(
            h.app.video.as_ref().map(|v| &v.state),
            Some(VideoState::Finding)
        ));
        h.answer(Event::SongVideo("a".into(), Ok(Some(pair("va")))));
        assert_eq!(prepares(&h.requests(), true), ["va"]);

        // None: its cover, and it plays as itself.
        h.act(Action::PlayNext(song("b")));
        h.act(Action::Next);
        h.requests();
        h.answer(Event::SongVideo("b".into(), Ok(None)));
        assert_eq!(prepares(&h.requests(), true), ["b"]);
        assert!(matches!(
            h.app.video.as_ref().map(|v| &v.state),
            Some(VideoState::Missing)
        ));

        // Its details did not load: as itself, and says so.
        h.act(Action::PlayNext(song("c")));
        h.act(Action::Next);
        h.requests();
        h.answer(Event::SongVideo("c".into(), Err("no network".into())));
        assert_eq!(prepares(&h.requests(), true), ["c"]);
        h.ready();
        assert_eq!(h.app.playback.state, PlayState::Playing);
        assert!(matches!(
            h.app.video.as_ref().map(|v| &v.state),
            Some(VideoState::Failed(_))
        ));
    }

    /// Turned on while the song gets ready: what is ready does not play;
    /// its video is got ready instead, from the start.
    #[test]
    fn the_video_mode_turned_on_while_a_song_gets_ready() {
        let mut h = Harness::new();
        h.act(Action::PlayNext(song_with_video("a", "va")));
        h.requests();
        h.act(Action::VideoMode(true));
        // Nothing asked twice while the song's own is on its way.
        assert!(prepares(&h.requests(), true).is_empty());
        h.ready();
        assert_eq!(plays(&h.commands()), 0);
        assert_eq!(prepares(&h.requests(), true), ["va"]);
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(0.0));
        assert_eq!(videos_asked(&h.requests()), ["va"]);
        // The picture's answer is taken for this song only.
        let (entry, _) = h.entry();
        h.answer(Event::Video {
            entry: entry + 1,
            result: Ok(None),
        });
        assert!(matches!(
            h.app.video.as_ref().map(|v| &v.state),
            Some(VideoState::Loading)
        ));
        h.answer(Event::Video {
            entry,
            result: Ok(None),
        });
        assert!(matches!(
            h.app.video.as_ref().map(|v| &v.state),
            Some(VideoState::Demo)
        ));
    }

    /// The player page in each look, with the video mode on: the switch's
    /// two buttons, Video pressed and Song pressed.
    #[test]
    fn the_song_and_video_switch_on_the_player_page() {
        for theme in [
            crate::theme::Theme::YouTubeMusic,
            crate::theme::Theme::Premium,
            crate::theme::Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a", "b"]);
            w.h.app.now_playing = true;
            w.settle();
            let video = w.find("Video", 0);
            w.click(video.center());
            w.settle();
            assert!(w.h.app.video_mode, "{theme:?}");
            // Its demo stand-in shows in the cover's place.
            w.h.answer(Event::SongVideo("a".into(), Ok(Some(pair("a")))));
            let (entry, _) = w.h.entry();
            w.h.answer(Event::Video {
                entry,
                result: Ok(None),
            });
            w.settle();
            assert!(w.shows("Song"), "{theme:?}");
            let song = w.find("Song", 0);
            w.click(song.center());
            w.settle();
            assert!(!w.h.app.video_mode, "{theme:?}");
        }
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
    }

    /// In Dynamic Background the player page follows the switch: a wider
    /// column while it says Video, and the cover's own column again for a
    /// song without a video (the mode stays on) and once Song is chosen.
    #[test]
    fn dynamic_backgrounds_player_page_follows_the_switch() {
        // The cover or the video: the one large part named Play or Pause.
        fn picture(w: &Window) -> egui::Rect {
            let large: Vec<egui::Rect> = w
                .named
                .iter()
                .filter(|(name, rect)| {
                    matches!(name.as_str(), "Play" | "Pause") && rect.width() > 100.0
                })
                .map(|(_, rect)| *rect)
                .collect();
            assert_eq!(large.len(), 1, "{large:?}");
            large[0]
        }
        let is = |w: &Window, width: f32, height: f32, what: &str| {
            let size = picture(w).size();
            let off = (size - egui::vec2(width, height)).abs().max_elem();
            assert!(off < 0.2, "{what}: {size:?}");
        };
        let mut w = Window::new(crate::theme::Theme::DynamicBackground);
        w.h.play(&["a", "b"]);
        w.h.app.now_playing = true;
        w.h.ready();
        w.settle();
        is(&w, 408.0, 408.0, "the song's cover");
        let middle = picture(&w).center().y;
        let video = w.find("Video", 0);
        w.click(video.center());
        w.settle();
        w.h.answer(Event::SongVideo("a".into(), Ok(Some(pair("a")))));
        w.h.ready();
        let (entry, _) = w.h.entry();
        w.h.answer(Event::Video {
            entry,
            result: Ok(None),
        });
        w.settle();
        is(&w, 556.64, 313.11, "its video");
        assert!((picture(&w).center().y - middle).abs() < 0.2);
        // The next song has no video: its cover, where a song's is.
        w.h.answer(Event::SongVideo("b".into(), Ok(None)));
        let next = w.find("Next", 0);
        w.click(next.center());
        w.settle();
        w.h.ready();
        w.settle();
        assert_eq!(w.h.entry().1, "b");
        assert!(w.h.app.video_mode, "the mode stays on");
        is(&w, 408.0, 408.0, "a song without a video");
        // Song again.
        let previous = w.find("Previous", 0);
        w.click(previous.center());
        w.settle();
        w.h.ready();
        w.settle();
        assert_eq!(w.h.entry().1, "a");
        assert!((picture(&w).width() - 408.0).abs() > 100.0, "wide again");
        let song = w.find("Song", 0);
        w.click(song.center());
        w.h.ready();
        w.settle();
        is(&w, 408.0, 408.0, "the song again");
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
    }

    /// Switching between a song and its music video plays the same music:
    /// a video whose song starts 21 s in is joined 21 s later, and left
    /// 21 s earlier; its own intro leaves the song at its start.
    #[test]
    fn switching_lands_on_the_same_music() {
        let mut h = Harness::new();
        let mut a = song_with_video("a", "va");
        a.more.as_mut().unwrap().segments = late_start();
        h.act(Action::PlayNext(a));
        h.ready();
        at(&mut h, 42.0);
        h.requests();
        h.commands();
        h.act(Action::VideoMode(true));
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(63.0));
        // Back to the song from 70 s into the video: the song's 49 s.
        at(&mut h, 70.0);
        h.act(Action::VideoMode(false));
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(49.0));
        // From the video's own intro: the song's start.
        h.act(Action::VideoMode(true));
        h.ready();
        at(&mut h, 5.0);
        h.commands();
        h.act(Action::VideoMode(false));
        h.ready();
        assert_eq!(started_from(&h.commands()), Some(0.0));
    }

    /// The lyrics are timed to the song: while its video plays they follow
    /// the song's moment (none lit in the video's own intro), and a line
    /// chosen jumps to its place in the video.
    #[test]
    fn lyrics_follow_the_song_while_its_video_plays() {
        let mut h = Harness::new();
        let mut a = song_with_video("a", "va");
        a.more.as_mut().unwrap().segments = late_start();
        h.app.video_mode = true;
        h.act(Action::PlayNext(a));
        h.ready();
        assert_eq!(h.app.playback.version.as_deref(), Some("va"));
        at(&mut h, 81.0);
        assert_eq!(h.app.lyrics_clock(), Some(60.0));
        assert_eq!(h.app.lyrics_moment(60.0), 81.0);
        at(&mut h, 10.0);
        assert_eq!(h.app.lyrics_clock(), None);
        // As the song itself, its own times.
        h.act(Action::VideoMode(false));
        h.ready();
        at(&mut h, 30.0);
        assert_eq!(h.app.lyrics_clock(), Some(30.0));
        assert_eq!(h.app.lyrics_moment(30.0), 30.0);
    }

    /// While the video shows a scene of its own, and after the song, the
    /// lyrics wait at the line the song stopped at (they went back to
    /// their top before).
    #[test]
    fn lyrics_wait_through_a_videos_own_scene() {
        let mut h = Harness::new();
        let mut a = song_with_video("a", "va");
        a.more.as_mut().unwrap().segments = vec![
            ytfast_core::read::Segment {
                song_ms: 0,
                video_ms: 21_000,
                length_ms: 60_000,
            },
            ytfast_core::read::Segment {
                song_ms: 60_000,
                video_ms: 100_000,
                length_ms: 60_000,
            },
        ];
        h.app.video_mode = true;
        h.act(Action::PlayNext(a));
        h.ready();
        at(&mut h, 90.0);
        assert_eq!(h.app.lyrics_clock(), Some(60.0));
        at(&mut h, 170.0);
        assert_eq!(h.app.lyrics_clock(), Some(120.0));
    }

    /// A song without a video has Video greyed out: pressing it does
    /// nothing. The mode stays as it was for the songs to come.
    #[test]
    fn video_is_greyed_out_for_a_song_without_one() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["a", "b"]);
        w.h.app.now_playing = true;
        w.h.answer(Event::SongVideo("a".into(), Ok(None)));
        w.settle();
        assert_eq!(w.h.app.has_video(), Some(false));
        let video = w.find("Video", 0);
        w.click(video.center());
        w.settle();
        assert!(!w.h.app.video_mode);
        assert_eq!(w.cursor, egui::CursorIcon::NotAllowed);
        // A song with one: Video can be pressed.
        w.h.answer(Event::SongVideo("a".into(), Ok(Some(pair("va")))));
        w.settle();
        let video = w.find("Video", 0);
        w.click(video.center());
        w.settle();
        assert!(w.h.app.video_mode);
    }

    /// A song without a video between two with one: the video mode stays
    /// on, and the next song plays as its video again.
    #[test]
    fn the_video_mode_outlasts_a_song_without_a_video() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["g", "m", "l"]);
        w.h.app.now_playing = true;
        w.h.answer(Event::SongVideo("g".into(), Ok(Some(pair("g")))));
        w.settle();
        let video = w.find("Video", 0);
        w.click(video.center());
        w.settle();
        assert!(w.h.app.video_mode, "on");
        w.h.answer(Event::SongVideo("m".into(), Ok(None)));
        let next = w.find("Next", 0);
        w.click(next.center());
        w.settle();
        w.h.ready();
        w.settle();
        assert_eq!(w.h.entry().1, "m");
        assert!(w.h.app.video_mode, "on through a song without a video");
        w.h.answer(Event::SongVideo("l".into(), Ok(Some(pair("l")))));
        w.settle();
        let next = w.find("Next", 0);
        w.click(next.center());
        w.settle();
        w.h.ready();
        w.settle();
        assert_eq!(w.h.entry().1, "l");
        assert!(w.h.app.video_mode, "still on");
    }

    /// Disliking the song playing moves on to the next, as YouTube Music
    /// does; another song's dislike, or with the setting off, does not.
    #[test]
    fn disliking_the_song_playing_skips_it() {
        let mut h = Harness::new();
        h.play(&["a", "b", "c"]);
        h.act(Action::Rate("b".into(), LikeState::Disliked));
        assert_eq!(h.entry().1, "a");
        h.act(Action::Rate("a".into(), LikeState::Disliked));
        assert_eq!(h.entry().1, "b");
        assert_eq!(h.app.likes.get("a"), Some(&LikeState::Disliked));
        h.ready();
        h.app.settings.skip_disliked = false;
        h.act(Action::Rate("b".into(), LikeState::Disliked));
        assert_eq!(h.entry().1, "b");
        // Liking or taking the dislike back never skips.
        h.app.settings.skip_disliked = true;
        h.act(Action::Rate("b".into(), LikeState::Neutral));
        h.act(Action::Rate("b".into(), LikeState::Liked));
        assert_eq!(h.entry().1, "b");
    }

    /// The window asked to close while a song plays: it stays and asks.
    /// Yes closes it (and, with "Do not ask again" ticked, it never asks
    /// again); No keeps it. Paused, or for an update, it closes at once.
    #[test]
    fn closing_while_a_song_plays_asks_first() {
        let cancels = |commands: &[egui::ViewportCommand]| {
            commands.contains(&egui::ViewportCommand::CancelClose)
        };
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        // Nothing playing: it closes.
        assert!(!cancels(&w.close_request()));
        w.h.play(&["a", "b"]);
        // Paused: it closes.
        w.h.app.audio.set_status(|s| s.paused = true);
        w.h.frame();
        assert!(!cancels(&w.close_request()));
        w.h.app.audio.set_status(|s| s.paused = false);
        w.h.frame();
        // Playing: it stays, and asks, "Do not ask again" ticked.
        assert!(cancels(&w.close_request()));
        assert!(matches!(
            *w.h.app.dialog.borrow(),
            Some(Dialog::ConfirmClose { dont_ask: true })
        ));
        w.settle();
        assert!(w.shows("Do not ask again"));
        // No: it stays, and asks next time.
        let no = w.find("No", 0);
        w.click(no.center());
        w.settle();
        assert!(w.h.app.dialog.borrow().is_none());
        assert!(w.h.app.settings.confirm_close);
        assert!(cancels(&w.close_request()));
        w.settle();
        // Unticked, then Yes: it closes, and asks again another time.
        let tick = w.find("Do not ask again", 0);
        w.click(tick.center());
        w.settle();
        let yes = w.find("Yes", 0);
        w.click(yes.center());
        w.settle();
        assert!(w.h.app.settings.confirm_close);
        assert!(w.close_request().contains(&egui::ViewportCommand::Close));
        assert!(!cancels(&w.close_request()));

        // Ticked (as it opens), Yes: never asks again.
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["a"]);
        assert!(cancels(&w.close_request()));
        w.settle();
        let yes = w.find("Yes", 0);
        w.click(yes.center());
        w.settle();
        assert!(!w.h.app.settings.confirm_close);
        assert!(w.close_request().contains(&egui::ViewportCommand::Close));
        assert!(!cancels(&w.close_request()));

        // An update closing YTFast never asks.
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["a"]);
        w.h.app.restarting = true;
        assert!(!cancels(&w.close_request()));
    }

    /// As YTFast ends, a new version downloaded and never installed is
    /// handed to the updater's helper: a listener who never presses
    /// "Restart to update" gets it too (before, it was thrown away and
    /// downloaded again by every run). One still downloading, or handed
    /// over already by "Restart to update", is not.
    #[test]
    fn a_downloaded_update_goes_in_as_ytfast_ends() {
        use crate::update::{State, Updates};
        let version = || "9.9.9".to_string();
        for (state, told) in [
            (State::Ready { version: version() }, 1),
            (
                State::Downloading {
                    version: version(),
                    received: 1,
                    total: 2,
                },
                0,
            ),
            (State::Restarting, 0),
            (State::UpToDate, 0),
        ] {
            let mut h = Harness::new();
            let (updates, answering) = Updates::for_tests(state.clone());
            h.app.updates = Some(updates);
            App::shutdown(&mut h.app);
            h.app.updates = None;
            assert_eq!(
                answering.join().unwrap(),
                vec!["closing"; told],
                "{state:?}"
            );
        }
    }

    /// A YTFast without a window never quits, so a version that is ready
    /// would never go in as it quits: it goes in while YTFast rests, with
    /// no window and no song sounding for the updater's quiet time. It is
    /// asked for once, with the words that bring YTFast back without a
    /// window (the demo's own too), and YTFast ends once the helper
    /// watches. A paused song rests; a window open or wanted, a song
    /// sounding or being got ready, do not, and the rest starts over.
    #[test]
    fn a_ytfast_without_a_window_updates_while_it_rests() {
        use crate::update::{State, Updates};
        let ready = || State::Ready {
            version: "9.9.9".into(),
        };
        // Without a window, as after a start with the computer.
        let hidden = |state: State| {
            let mut h = Harness::new();
            let (updates, answering) = Updates::for_tests(state);
            h.app.updates = Some(updates);
            App::window_gone(&mut h.app);
            (h, answering)
        };
        let told = |mut h: Harness, answering: std::thread::JoinHandle<Vec<String>>| {
            h.app.updates = None;
            answering.join().unwrap()
        };
        let start = Instant::now();

        let (mut h, answering) = hidden(ready());
        let quiet = h.app.updates.as_ref().unwrap().quiet();
        assert!(quiet >= Duration::from_secs(60), "a moment is not a rest");
        // The rest starts at the first look, and the wait is what is left.
        assert_eq!(h.app.update_while_hidden(start), Some(quiet));
        assert_eq!(
            h.app.update_while_hidden(start + quiet / 4),
            Some(quiet - quiet / 4)
        );
        assert!(!h.app.hidden_update_asked);
        // Rested long enough: handed over, once.
        assert_eq!(h.app.update_while_hidden(start + quiet), None);
        assert_eq!(h.app.update_while_hidden(start + quiet * 2), None);
        assert!(!h.app.quit_requested, "not before the helper watches");
        // The helper watches: YTFast ends.
        let since = Instant::now();
        while h.app.updates.as_ref().unwrap().state() != State::Restarting {
            assert!(since.elapsed() < Duration::from_secs(5), "never restarting");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(h.app.update_while_hidden(start + quiet * 3), None);
        assert!(h.app.quit_requested && h.app.restarting);
        assert_eq!(told(h, answering), ["restart hidden --hidden"]);

        // The demo comes back as the demo.
        let (mut h, answering) = hidden(ready());
        h.app.demo = true;
        h.app.update_while_hidden(start);
        h.app.update_while_hidden(start + quiet);
        assert_eq!(told(h, answering), ["restart hidden --demo --hidden"]);

        // A window open, or wanted: never, and the rest starts over when
        // it has gone.
        let (mut h, answering) = hidden(ready());
        h.app.window_open = true;
        assert_eq!(h.app.update_while_hidden(start), None);
        assert_eq!(h.app.update_while_hidden(start + quiet * 2), None);
        h.app.window_open = false;
        h.app.wants_show = true;
        assert_eq!(h.app.update_while_hidden(start + quiet * 4), None);
        h.app.wants_show = false;
        assert_eq!(h.app.update_while_hidden(start + quiet * 5), Some(quiet));
        assert!(told(h, answering).is_empty());

        // A song being got ready, then sounding: never. Paused, it rests
        // from then on.
        let (mut h, answering) = hidden(ready());
        h.act(Action::PlayTracks {
            tracks: vec![song("a"), song("b")],
            start: 0,
            source: None,
        });
        assert_eq!(h.app.playback.state, PlayState::Preparing);
        assert_eq!(h.app.update_while_hidden(start), None);
        h.ready();
        assert_eq!(h.app.playback.state, PlayState::Playing);
        assert_eq!(h.app.update_while_hidden(start + quiet * 2), None);
        h.app.audio.set_status(|s| s.paused = true);
        h.frame();
        assert_eq!(h.app.update_while_hidden(start + quiet * 3), Some(quiet));
        assert_eq!(h.app.update_while_hidden(start + quiet * 4), None);
        assert_eq!(told(h, answering), ["restart hidden --hidden"]);

        // Nothing is ready: the rest alone asks for nothing.
        for state in [
            State::UpToDate,
            State::Downloading {
                version: "9.9.9".into(),
                received: 1,
                total: 2,
            },
        ] {
            let (mut h, answering) = hidden(state);
            assert_eq!(h.app.update_while_hidden(start), None);
            assert_eq!(h.app.update_while_hidden(start + quiet * 2), None);
            assert!(told(h, answering).is_empty());
        }
    }

    /// Between two looks without a window YTFast sleeps until something
    /// wakes it; with a version ready it wakes when the version may go in.
    /// And "Restart to update" starts the demo again as the demo.
    #[test]
    fn a_ytfast_without_a_window_wakes_when_the_update_may_go_in() {
        use crate::update::{State, Updates};
        use fastframe_shell::{Headless, Resident};
        let mut h = Harness::new();
        let (updates, answering) = Updates::for_tests(State::Ready {
            version: "9.9.9".into(),
        });
        let quiet = updates.quiet();
        h.app.updates = Some(updates);
        App::window_gone(&mut h.app);
        let ctx = h.ctx.clone();
        match Resident::headless_frame(&mut h.app, &ctx) {
            Headless::WaitFor(wait) => {
                assert!(
                    wait <= quiet && wait > quiet - Duration::from_secs(5),
                    "{wait:?}"
                );
            }
            _ => panic!("it should wait for the rest to last"),
        }
        // With nothing ready it sleeps until woken.
        h.app.updates = None;
        assert!(answering.join().unwrap().is_empty());
        assert!(matches!(
            Resident::headless_frame(&mut h.app, &ctx),
            Headless::WaitFor(Duration::MAX)
        ));

        for (demo, words) in [(false, "restart"), (true, "restart --demo")] {
            let mut h = Harness::new();
            h.app.demo = demo;
            let (updates, answering) = Updates::for_tests(State::Ready {
                version: "9.9.9".into(),
            });
            h.app.updates = Some(updates);
            h.act(Action::RestartToUpdate);
            h.app.updates = None;
            assert_eq!(answering.join().unwrap(), [words]);
        }
    }

    /// What the updater has to say as YTFast starts (an update went in as
    /// YTFast last quit) waits for the signed-in page, where a notice can
    /// be read, and is said once.
    #[test]
    fn what_the_start_says_waits_for_the_signed_in_page() {
        let mut h = Harness::new();
        h.app.start_notice = Some("YTFast was updated to 9.9.9.".into());
        assert!(!matches!(h.app.auth, Auth::SignedIn { .. }));
        h.app.say_at_start();
        assert!(h.app.notice.is_none(), "not on the sign-in screen");
        h.app.auth = Auth::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
        };
        h.app.say_at_start();
        let said = h.app.notice.take().map(|(text, _)| text);
        assert_eq!(said.as_deref(), Some("YTFast was updated to 9.9.9."));
        h.app.say_at_start();
        assert!(h.app.notice.is_none(), "said once");
    }

    /// A key held down sends itself again, some thirty times a second.
    /// Next (J, Shift+N) and Previous (K) act once for a press: before, a
    /// held J moved on a song at each of them and asked YouTube for every
    /// one. Jumping in the song and the volume do go on while their key is
    /// held.
    #[test]
    fn a_held_key_moves_on_one_song() {
        use egui::{Key, Modifiers};
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["a", "b", "c", "d", "e", "f"]);
        w.h.requests();
        let to_play = |w: &mut Window| {
            w.h.requests()
                .iter()
                .filter(|r| matches!(r, Request::Prepare { play: true, .. }))
                .count()
        };
        w.hold(Key::J, Modifiers::NONE, None, 6);
        assert_eq!(w.h.entry().1, "b", "one press, one song on");
        assert_eq!(to_play(&mut w), 1, "and one song asked for");
        // Let go and pressed again: one more.
        w.release(Key::J);
        w.hold(Key::J, Modifiers::NONE, None, 1);
        assert_eq!(w.h.entry().1, "c");
        w.release(Key::J);
        w.hold(Key::N, Modifiers::SHIFT, None, 5);
        assert_eq!(w.h.entry().1, "d");
        w.release(Key::N);
        // Previous, held: one song back.
        to_play(&mut w);
        w.hold(Key::K, Modifiers::NONE, None, 5);
        assert_eq!(w.h.entry().1, "c");
        assert_eq!(to_play(&mut w), 1);
        w.release(Key::K);

        // A jump in the song goes on while its key is held, and so does
        // the volume.
        w.h.ready();
        w.h.commands();
        w.hold(Key::ArrowRight, Modifiers::NONE, None, 3);
        let jumps =
            w.h.commands()
                .iter()
                .filter(|c| matches!(c, Command::Seek(_)))
                .count();
        assert_eq!(jumps, 3);
        w.release(Key::ArrowRight);
        w.h.app.settings.volume = 0.5;
        w.hold(Key::ArrowUp, Modifiers::NONE, None, 3);
        assert!((w.h.app.settings.volume - 0.8).abs() < 1e-3);
        w.release(Key::ArrowUp);
        w.hold(Key::Minus, Modifiers::NONE, Some("-"), 2);
        assert!((w.h.app.settings.volume - 0.6).abs() < 1e-3);
    }

    /// "+" likes and "_" dislikes the song playing, once for a press: a
    /// held "+" liked and unliked it in turn, and a held "_" disliked one
    /// song after another, as each dislike moves on to the next song (and
    /// every one went to the account). And "_", which a keyboard types
    /// with Shift and "-", does not turn the volume down too.
    #[test]
    fn a_held_key_rates_one_song_once() {
        use egui::{Key, Modifiers};
        let rated = |w: &mut Window| -> Vec<(String, LikeState)> {
            w.h.requests()
                .into_iter()
                .filter_map(|r| match r {
                    Request::Edit(Edit::Rate { video_id, like }) => Some((video_id, like)),
                    _ => None,
                })
                .collect()
        };
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["a", "b", "c", "d", "e", "f"]);
        w.h.requests();
        w.hold(Key::Plus, Modifiers::SHIFT, Some("+"), 5);
        assert_eq!(rated(&mut w), [("a".to_string(), LikeState::Liked)]);
        w.release(Key::Plus);
        // Pressed again: liked no more.
        w.hold(Key::Plus, Modifiers::SHIFT, Some("+"), 1);
        assert_eq!(rated(&mut w), [("a".to_string(), LikeState::Neutral)]);
        w.release(Key::Plus);

        // "_": Shift and "-" on a keyboard. One dislike, which moves on to
        // the next song; the songs after it are not disliked as the key
        // stays down, and the volume stays where it was.
        let volume = w.h.app.settings.volume;
        w.hold(Key::Minus, Modifiers::SHIFT, Some("_"), 5);
        assert_eq!(rated(&mut w), [("a".to_string(), LikeState::Disliked)]);
        assert_eq!(w.h.entry().1, "b", "a disliked song moves on, once");
        assert!((w.h.app.settings.volume - volume).abs() < 1e-6);
    }

    /// A long list (Liked Music) playing from its first songs gets the
    /// rest as they arrive. With shuffle on in the player bar they go in
    /// among the songs to come, as its first songs were shuffled: before,
    /// they went to the end in the list's own order, so only the list's
    /// first batch was shuffled. The song that comes next stays next (it
    /// is made ready already), so no other is asked for in its place. With
    /// shuffle off they go to the end, in the list's order.
    #[test]
    fn a_long_list_is_shuffled_whole_with_shuffle_on() {
        let first: Vec<Track> = (0..10).map(|i| song(&format!("a{i:02}"))).collect();
        let rest: Vec<Track> = (0..40).map(|i| song(&format!("b{i:02}"))).collect();
        for shuffle in [true, false] {
            let mut h = Harness::new();
            h.app.settings.shuffle = shuffle;
            h.app.page_loads.insert(Route::Liked, 7);
            h.act(Action::PlayTracks {
                tracks: first.clone(),
                start: 0,
                source: Some("LM".into()),
            });
            h.ready();
            let next = h.app.queue.peek_next().expect("a next song").id;
            h.requests();
            h.answer(Event::MoreRows {
                route: Route::Liked,
                load: 7,
                tracks: rest.clone(),
            });
            let order: Vec<String> = h
                .app
                .queue
                .entries()
                .iter()
                .map(|e| e.track.video_id.clone())
                .collect();
            assert_eq!(order.len(), 50, "every song is queued once");
            assert_eq!(order[0], "a00", "the song playing stays");
            assert_eq!(
                h.app.queue.peek_next().map(|e| e.id),
                Some(next),
                "the next song stays next"
            );
            for request in h.requests() {
                if let Request::Prepare { entry, .. } = request {
                    assert_eq!(entry, next, "no other song is got ready in its place");
                }
            }
            // At the end, in the list's own order: only with shuffle off.
            let at_the_end = order[10..].iter().all(|id| id.starts_with('b'))
                && order[10..].windows(2).all(|pair| pair[0] < pair[1]);
            assert_eq!(at_the_end, !shuffle, "shuffle {shuffle}: {order:?}");
            // An answer for an older loading of the page adds nothing.
            h.answer(Event::MoreRows {
                route: Route::Liked,
                load: 6,
                tracks: vec![song("old")],
            });
            assert_eq!(h.app.queue.entries().len(), 50);
        }
    }

    /// Which actions ask before they run: those that put a new queue in
    /// place of one with two or more songs lined up by hand. Lining up
    /// more, opening a page, or moving within the queue never asks.
    #[test]
    fn asks_before_replacing_two_or_more_lined_up_songs() {
        let watch = |video_id: Option<&str>, playlist_id: Option<&str>| Target::Watch {
            video_id: video_id.map(str::to_string),
            playlist_id: playlist_id.map(str::to_string),
        };
        let album = Target::Browse {
            id: "MPREb_a".into(),
            kind: ytfast_core::read::PageKind::Album,
            params: None,
        };
        let play = || Action::PlayTracks {
            tracks: vec![song("a")],
            start: 0,
            source: None,
        };
        let cases = [
            // A song clicked on a page, an album's Play and Shuffle, a
            // song's tile, Start mix, a playlist's play button.
            (play(), true),
            (
                Action::Shuffle {
                    tracks: vec![song("a")],
                    source: None,
                    first: None,
                },
                true,
            ),
            (Action::Open(watch(Some("a"), None), Some(song("a"))), true),
            (Action::Play(watch(Some("a"), None), Some(song("a"))), true),
            (Action::Play(watch(None, Some("PL1")), None), true),
            (Action::QueuePlaylist("PL1".into(), QueueMode::Play), true),
            (
                Action::QueuePlaylist("PL1".into(), QueueMode::Shuffle),
                true,
            ),
            // These keep the queue.
            (Action::Open(album.clone(), None), false),
            (Action::Play(album, None), false),
            (Action::QueuePlaylist("PL1".into(), QueueMode::Next), false),
            (Action::QueuePlaylist("PL1".into(), QueueMode::End), false),
            (Action::PlayNext(song("a")), false),
            (Action::AddToQueue(song("a")), false),
            (Action::PlayNextAll(vec![song("a")]), false),
            (Action::AddToQueueAll(vec![song("a")]), false),
            (Action::JumpTo(1), false),
            (Action::MoveNextInQueue(1), false),
            (Action::Next, false),
            // The user was asked already.
            (Action::Confirmed(Box::new(play())), false),
        ];
        for (action, asks) in cases {
            assert_eq!(asks_first(&action, 2), asks, "{action:?}");
            assert!(!asks_first(&action, 1), "one song lined up: {action:?}");
        }
    }

    /// A song whose row brought YouTube's own menu entries (made-up
    /// tokens): pin, the library, its credits, and History's removal.
    fn with_menu(id: &str) -> Track {
        use ytfast_core::read::{Feedback, Menu, Toggle, TrackMore};
        let menu = Menu {
            pin: Some(Toggle::new(
                false,
                format!("pin-{id}"),
                format!("unpin-{id}"),
            )),
            library: Some(Toggle::new(
                false,
                format!("save-{id}"),
                format!("unsave-{id}"),
            )),
            credits: Some(format!("MPTC{id}")),
            forget: Some(Feedback {
                token: format!("forget-{id}"),
                said: None,
            }),
            ..Menu::default()
        };
        Track {
            more: Some(Box::new(TrackMore {
                menu: Some(Box::new(menu)),
                ..TrackMore::default()
            })),
            ..by(id, "Artist")
        }
    }

    /// The feedback sent to YouTube since the last look: each token and
    /// what it does.
    fn feedback_sent(requests: Vec<Request>) -> Vec<(String, Change)> {
        requests
            .into_iter()
            .filter_map(|r| match r {
                Request::Edit(Edit::Feedback { token, change }) => Some((token, change)),
                _ => None,
            })
            .collect()
    }

    /// A playlist in the menu on the left opens its card's menu on a right
    /// click, as in the Library: the account's own with Edit and Delete
    /// (and no Save to library), Liked Music with its pin and without Save
    /// to playlist or Share.
    #[test]
    fn the_menus_playlists_open_their_menu_on_a_right_click() {
        use ytfast_core::read::{Card, CardLook, Menu, PageKind, Toggle};
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        let card = |title: &str, id: &str, subtitle: &str, pin: bool| Card {
            title: title.into(),
            subtitle: subtitle.into(),
            thumbnail: None,
            round: false,
            open: Some(Target::Browse {
                id: format!("VL{id}"),
                kind: PageKind::Playlist,
                params: None,
            }),
            play: Some(Target::Watch {
                video_id: None,
                playlist_id: Some(id.into()),
            }),
            podcast: None,
            look: CardLook::default(),
            menu: pin.then(|| {
                Box::new(Menu {
                    pin: Some(Toggle::new(
                        false,
                        format!("pin-{id}"),
                        format!("unpin-{id}"),
                    )),
                    ..Menu::default()
                })
            }),
        };
        w.h.app.pages.insert(
            Route::Library,
            Loadable::Ready(Page {
                sections: vec![Section {
                    items: vec![
                        Item::Card(card("Liked Music", "LM", "Auto playlist", true)),
                        Item::Card(card(
                            "Road trip",
                            "PLown",
                            "Playlist \u{2022} Listener \u{2022} 12 songs",
                            false,
                        )),
                    ],
                    ..Section::default()
                }],
                ..Page::default()
            }),
        );
        w.point(egui::pos2(700.0, 400.0));
        w.settle();
        let own = w.find("Road trip", 0);
        w.right_click(own.center());
        let order = [
            "Shuffle play",
            "Start mix",
            "Edit playlist",
            "Play next",
            "Add to queue",
            "Save to playlist",
            "Share",
            "Delete playlist",
        ];
        let tops: Vec<f32> = order.iter().map(|name| w.find(name, 0).top()).collect();
        assert!(
            tops.windows(2).all(|t| t[0] < t[1]),
            "{order:?} at {tops:?}"
        );
        assert!(!w.shows("Save playlist to library"));
        assert!(!w.shows("Remove playlist from library"));
        let shuffle = w.find("Shuffle play", 0);
        w.click(shuffle.center());
        assert!(w.h.requests().iter().any(|r| matches!(
            r,
            Request::PlaylistQueue { playlist_id, .. } if playlist_id == "PLown"
        )));
        w.settle();
        let liked = w.find("Liked Music", 0);
        w.right_click(liked.center());
        assert!(w.shows("Shuffle play"));
        assert!(w.shows("Pin to Listen again"));
        assert!(!w.shows("Save to playlist"));
        assert!(!w.shows("Share"));
    }

    /// An album's header has Share, and its ⋮ YouTube Music's entries in
    /// its order (Start mix, Save to playlist, Go to artist, Share, Pin to
    /// Listen again). The account's own playlist's ⋮ offers Find in
    /// playlist: its bar keeps the songs it finds, says so when none, and
    /// Cancel closes it.
    #[test]
    fn a_headers_menu_and_find_in_playlist() {
        use ytfast_core::read::{Header, HeaderButtons, Menu, Toggle};
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        let open = |w: &mut Window, route: &Route, header: Header, ids: &[&str]| {
            w.h.act(Action::Navigate(route.clone()));
            let load =
                w.h.requests()
                    .into_iter()
                    .find_map(|r| match r {
                        Request::Page {
                            route: asked, load, ..
                        } if asked == *route => Some(load),
                        _ => None,
                    })
                    .expect("the page is asked for");
            let page = Page {
                header: Some(header),
                sections: vec![Section {
                    items: ids.iter().map(|id| Item::Track(song(id))).collect(),
                    ..Section::default()
                }],
                ..Page::default()
            };
            w.h.answer(Event::Page(route.clone(), load, Ok(page)));
            w.point(egui::pos2(5.0, 5.0));
            w.settle();
        };
        let menu = Menu {
            pin: Some(Toggle::new(false, "pin-album", "unpin-album")),
            artist: Some("UCartist".into()),
            mix: Some("RDAMPLOLAKalbum".into()),
            ..Menu::default()
        };
        let album = Route::browse("MPREb_album".into(), None);
        let cover = Some(ytfast_core::read::Thumb {
            url: "https://example.com/cover.jpg".into(),
            width: 226,
            height: 226,
        });
        let header = Header {
            title: "Album".into(),
            thumbnail: cover.clone(),
            library_id: Some("OLAKalbum".into()),
            saved: Some(false),
            buttons: Some(Box::new(HeaderButtons {
                menu: Some(Box::new(menu)),
                ..HeaderButtons::default()
            })),
            ..Header::default()
        };
        open(&mut w, &album, header, &["a", "b"]);
        let share_button = w.find("Share", 0);
        let more = w.find("More", 0);
        w.click(more.center());
        // The menu's Share, not the button's.
        let share = w
            .named
            .iter()
            .find(|(name, rect)| name == "Share" && *rect != share_button)
            .map(|(_, rect)| rect.top())
            .expect("Share in the menu");
        let order = [
            "Shuffle play",
            "Start mix",
            "Play next",
            "Add to queue",
            "Save to playlist",
            "Go to artist",
            "Pin to Listen again",
        ];
        let tops: Vec<f32> = order.iter().map(|name| w.find(name, 0).top()).collect();
        assert!(
            tops.windows(2).all(|t| t[0] < t[1]),
            "{order:?} at {tops:?}"
        );
        assert!(
            tops[5] < share && share < tops[6],
            "Share after Go to artist"
        );
        assert!(!w.shows("Find in playlist"), "not on an album");
        let artist = w.find("Go to artist", 0);
        w.click(artist.center());
        assert_eq!(w.h.app.route, Route::browse("UCartist".into(), None));

        // The account's own playlist.
        let own = Route::browse("VLPLown".into(), None);
        let header = Header {
            title: "Road trip".into(),
            thumbnail: cover,
            editable: true,
            library_id: Some("PLown".into()),
            ..Header::default()
        };
        open(&mut w, &own, header, &["alpha", "bravo", "charlie"]);
        let more = w.find("More", 0);
        w.click(more.center());
        let find = w.find("Find in playlist", 0);
        w.click(find.center());
        w.frame(vec![egui::Event::Text("RAV".into())]);
        w.settle();
        assert!(w.shows("BRAVO"));
        assert!(!w.shows("ALPHA") && !w.shows("CHARLIE"));
        w.frame(vec![egui::Event::Text("zz".into())]);
        w.settle();
        assert!(!w.shows("BRAVO"));
        assert!(
            w.says("No results for \"RAVzz\"") || w.shows("No results for \"RAVzz\""),
            "says nothing was found"
        );
        let cancel = w.find("Cancel", 0);
        w.click(cancel.center());
        w.settle();
        assert!(w.shows("ALPHA") && w.shows("BRAVO") && w.shows("CHARLIE"));
    }

    /// Up next's header: "Save" puts the queue's songs in Save to playlist
    /// (greyed-out ones left out); a radio's chips show under it, and
    /// another chip tunes the radio.
    #[test]
    fn up_next_saves_the_queue_and_shows_the_radios_chips() {
        use ytfast_core::read::QueueChip;
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.act(Action::Play(
            Target::Watch {
                video_id: Some("a".into()),
                playlist_id: None,
            },
            None,
        ));
        let queue = w.h.app.queue.generation();
        let chip = |title: &str, n: u32| QueueChip {
            title: title.into(),
            selected: n == 0,
            playlist_id: format!("RDAT{n}a"),
            params: None,
        };
        w.h.answer(Event::QueueChips {
            queue,
            chips: vec![chip("All", 0), chip("Popular", 1)],
        });
        let mut grey = song("g");
        grey.playable = false;
        w.h.answer(Event::UpNext {
            video_id: "a".into(),
            playlist_id: None,
            queue,
            result: Ok((vec![song("a"), song("b"), grey], Some("A Mix".into()))),
        });
        w.h.requests();
        w.h.app.now_playing = true;
        w.h.app.np_tab = NpTab::UpNext;
        w.point(egui::pos2(5.0, 5.0));
        w.settle();
        assert!(w.shows("All") && w.shows("Popular"));
        let save = w.find("Save", 0);
        w.click(save.center());
        match &*w.h.app.dialog.borrow() {
            Some(Dialog::SaveToPlaylist { video_ids, source }) => {
                assert_eq!(video_ids, &["a".to_string(), "b".to_string()]);
                assert_eq!(source, &None);
            }
            other => panic!("Save to playlist did not open: {other:?}"),
        }
        *w.h.app.dialog.borrow_mut() = None;
        w.settle();
        let popular = w.find("Popular", 0);
        w.click(popular.center());
        assert!(w.h.requests().iter().any(|r| matches!(
            r,
            Request::TuneRadio { playlist_id, .. } if playlist_id == "RDAT1a"
        )));
    }

    /// A song's menu on History offers YouTube's own entries, in its
    /// order: Save to library after Start mix, View song credits before
    /// Share, then Remove from history and Pin to Listen again. Pinning
    /// sends the pin's token, and the menu then offers to unpin; Remove
    /// from history takes the row away, and a refusal brings it back.
    #[test]
    fn a_songs_menu_offers_youtubes_own_entries() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.act(Action::Navigate(Route::History));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("History is asked for");
        let page = Page {
            sections: vec![Section {
                title: "Today".into(),
                items: vec![Item::Track(with_menu("a")), Item::Track(with_menu("b"))],
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(Route::History, load, Ok(page)));
        w.point(egui::pos2(5.0, 5.0));
        w.settle();
        let a = w.find("A", 0);
        w.right_click(a.center());
        let order = [
            "Play next",
            "Add to queue",
            "Start mix",
            "Save to library",
            "Add to liked songs",
            "Save to playlist",
            "Go to artist",
            "View song credits",
            "Share",
            "Remove from history",
            "Pin to Listen again",
        ];
        let tops: Vec<f32> = order.iter().map(|name| w.find(name, 0).top()).collect();
        assert!(
            tops.windows(2).all(|t| t[0] < t[1]),
            "{order:?} at {tops:?}"
        );
        let pin = w.find("Pin to Listen again", 0);
        w.click(pin.center());
        assert_eq!(
            feedback_sent(w.h.requests()),
            [(
                "pin-a".to_string(),
                Change::Pin {
                    key: "a".into(),
                    pin: true
                }
            )]
        );
        assert_eq!(w.h.app.pinned.get("a"), Some(&true));
        w.settle();
        let a = w.find("A", 0);
        w.right_click(a.center());
        assert!(w.shows("Unpin from Listen again"));
        let forget = w.find("Remove from history", 0);
        w.click(forget.center());
        w.settle();
        assert!(!w.shows("A"), "the row left History");
        assert!(w.shows("B"));
        let sent = feedback_sent(w.h.requests());
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "forget-a");
        // Refused: History loads again, as YouTube has it.
        w.h.answer(Event::EditFailed(
            Edit::Feedback {
                token: sent[0].0.clone(),
                change: sent[0].1.clone(),
            },
            "no".into(),
        ));
        assert!(w.h.requests().iter().any(|r| matches!(
            r,
            Request::Page {
                route: Route::History,
                ..
            }
        )),);
    }

    /// A song saved to the library or pinned shows so at once; a refusal
    /// puts back what was shown.
    #[test]
    fn a_refused_pin_or_save_is_undone() {
        let mut h = Harness::new();
        h.act(Action::SaveSong {
            video_id: "a".into(),
            token: "save-a".into(),
            save: true,
        });
        h.act(Action::Pin {
            key: "MPREb_x".into(),
            token: "pin-x".into(),
            pin: true,
        });
        assert_eq!(h.app.songs_saved.get("a"), Some(&true));
        assert_eq!(h.app.pinned.get("MPREb_x"), Some(&true));
        for (token, change) in feedback_sent(h.requests()) {
            h.answer(Event::EditFailed(
                Edit::Feedback { token, change },
                "no".into(),
            ));
        }
        assert_eq!(h.app.songs_saved.get("a"), Some(&false));
        assert_eq!(h.app.pinned.get("MPREb_x"), Some(&false));
    }

    /// "View song credits" opens its dialog and asks for them; an answer
    /// for other credits is dropped.
    #[test]
    fn credits_arrive_in_their_dialog() {
        let mut h = Harness::new();
        h.act(Action::ShowCredits("MPTCa".into()));
        assert!(
            h.requests()
                .iter()
                .any(|r| matches!(r, Request::Credits(page) if page == "MPTCa"))
        );
        let credits = ytfast_core::read::Credits {
            title: "A".into(),
            artists: "Artist".into(),
            roles: vec![("Written by".into(), vec!["Someone".into()])],
        };
        h.answer(Event::Credits("MPTCb".into(), Ok(credits.clone())));
        assert!(matches!(
            &*h.app.dialog.borrow(),
            Some(Dialog::Credits { credits: None, .. })
        ));
        h.answer(Event::Credits("MPTCa".into(), Ok(credits.clone())));
        assert!(matches!(
            &*h.app.dialog.borrow(),
            Some(Dialog::Credits { credits: Some(Ok(c)), .. }) if *c == credits
        ));
    }

    /// Up next's "Dismiss queue" empties the queue and stops the music.
    #[test]
    fn dismissing_the_queue_stops_the_music() {
        let mut h = Harness::new();
        h.play(&["a", "b", "c"]);
        h.act(Action::DismissQueue);
        assert!(h.app.queue.entries().is_empty());
        assert!(h.app.playback.entry.is_none());
        assert!(h.commands().iter().any(|c| matches!(c, Command::Stop)));
    }

    /// An album's or playlist's "Save to playlist" adds all of it, by its
    /// ID (as YouTube's own does).
    #[test]
    fn a_whole_album_is_saved_to_a_playlist() {
        let mut h = Harness::new();
        h.act(Action::AddToPlaylist {
            playlist_id: "PLmine".into(),
            title: "Mine".into(),
            video_ids: Vec::new(),
            source: Some("OLAK5uy_album".into()),
        });
        assert!(h.requests().iter().any(|r| matches!(
            r,
            Request::Edit(Edit::AddToPlaylist { playlist_id, video_ids, source, theirs: false })
                if playlist_id == "PLmine"
                    && video_ids.is_empty()
                    && source.as_deref() == Some("OLAK5uy_album")
        )));
    }

    /// A playlist card's "Edit playlist" opens its page, then its form
    /// with the page's name, description and privacy once it has loaded.
    #[test]
    fn a_playlist_cards_edit_opens_its_form() {
        let mut h = Harness::new();
        h.act(Action::EditPlaylist("PLmine".into()));
        let route = Route::browse("VLPLmine".into(), None);
        assert_eq!(h.app.route, route);
        assert!(h.app.dialog.borrow().is_none(), "not before its page");
        let load = h
            .requests()
            .into_iter()
            .find_map(|r| match r {
                Request::Page { load, .. } => Some(load),
                _ => None,
            })
            .expect("its page is asked for");
        let page = Page {
            header: Some(ytfast_core::read::Header {
                title: "Mine".into(),
                description: "Songs I like".into(),
                subtitle: "Playlist \u{2022} Private \u{2022} 2026".into(),
                editable: true,
                ..ytfast_core::read::Header::default()
            }),
            ..Page::default()
        };
        h.answer(Event::Page(route, load, Ok(page)));
        assert!(matches!(
            &*h.app.dialog.borrow(),
            Some(Dialog::Rename { playlist_id, name, description, privacy, .. })
                if playlist_id == "PLmine"
                    && name == "Mine"
                    && description == "Songs I like"
                    && *privacy == ytfast_core::library::Privacy::Private
        ));
    }

    /// A song's card keeps YouTube Music's play arrow in the middle of its
    /// cover without the pointer; Dynamic Background and Glassy Blur (the
    /// theme's "Big Persistent Play Button To Small") show a 40 button 12
    /// from the cover's corner, only under the pointer.
    #[test]
    fn a_song_cards_play_button_is_each_looks() {
        use crate::theme::Theme;
        use ytfast_core::read::CardLook;
        for look in [
            Theme::YouTubeMusic,
            Theme::DynamicBackground,
            Theme::GlassyBlur,
        ] {
            let mut w = Window::new(look);
            let route = Route::browse("FEmusic_shelves".into(), None);
            w.h.act(Action::Navigate(route.clone()));
            let load =
                w.h.requests()
                    .into_iter()
                    .find_map(|r| match r {
                        Request::Page { load, .. } => Some(load),
                        _ => None,
                    })
                    .expect("the page is asked for");
            let tile = Card {
                title: "Tile song".into(),
                subtitle: "Song \u{2022} Artist".into(),
                thumbnail: Some(ytfast_core::read::Thumb {
                    url: "https://example.com/tile.jpg".into(),
                    width: 226,
                    height: 226,
                }),
                round: false,
                open: Some(Target::Watch {
                    video_id: Some("tile".into()),
                    playlist_id: None,
                }),
                play: Some(Target::Watch {
                    video_id: Some("tile".into()),
                    playlist_id: None,
                }),
                podcast: None,
                look: CardLook {
                    play_centered: true,
                    ..CardLook::default()
                },
                menu: None,
            };
            let page = Page {
                sections: vec![Section {
                    title: "Listen again".into(),
                    items: vec![Item::Card(tile)],
                    shape: ytfast_core::read::Shape::Carousel,
                    ..Section::default()
                }],
                ..Page::default()
            };
            w.h.answer(Event::Page(route, load, Ok(page)));
            w.point(egui::pos2(5.0, 5.0));
            w.settle();
            let card = w.find("Tile song", 0);
            let art = egui::Rect::from_min_size(card.min, egui::Vec2::splat(card.width()));
            if look == Theme::YouTubeMusic {
                let play = w.find("Play Tile song", 0);
                assert!((play.center() - art.center()).length() < 1.0, "{look:?}");
                crate::theme::set(Theme::YouTubeMusic);
                continue;
            }
            assert!(
                !w.shows("Play Tile song"),
                "{look:?}: shown without the pointer"
            );
            w.point(art.center());
            w.settle();
            let play = w.find("Play Tile song", 0);
            assert!((play.width() - 40.0).abs() < 0.5, "{look:?}: {play:?}");
            let corner = art.right_bottom() - egui::vec2(32.0, 32.0);
            assert!(
                (play.center() - corner).length() < 1.0,
                "{look:?}: {play:?} in {art:?}"
            );
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// What covers a new window stays through its first frame, however often
    /// egui runs it, and is gone in the second, when the first picture has
    /// been handed over.
    #[test]
    fn a_new_windows_curtain_lifts_after_its_first_frame() {
        let ctx = egui::Context::default();
        let mut curtain = Some(());
        for pass in 0..2 {
            lift_when_drawn(&ctx, &mut curtain);
            assert!(curtain.is_some(), "pass {pass} of the first frame");
        }
        let frame = |curtain: &mut Option<()>| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                lift_when_drawn(ui.ctx(), curtain);
            });
            output.textures_delta.clear();
        };
        frame(&mut curtain);
        assert!(curtain.is_some(), "lifted before the first picture");
        frame(&mut curtain);
        assert!(curtain.is_none(), "still there after the first picture");
    }

    /// A window's first frame is in the look's own font, in a window opened
    /// after a start without one too.
    #[test]
    fn a_windows_first_frame_has_the_looks_font() {
        use crate::theme::Theme;
        for look in Theme::OFFERED {
            let mut h = Harness::new();
            h.app.settings.theme = look;
            h.app.attach(&egui::Context::default());
            assert_eq!(h.app.script_fonts.face(), look.face(), "{look:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// A page of shelves with one song's card on it, drawn, the pointer
    /// away; the card's cover.
    fn page_with_a_card(w: &mut Window) -> egui::Rect {
        use ytfast_core::read::CardLook;
        let route = Route::browse("FEmusic_shelves".into(), None);
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        let song = Target::Watch {
            video_id: Some("tile".into()),
            playlist_id: None,
        };
        let tile = Card {
            title: "Tile song".into(),
            subtitle: "Song \u{2022} Artist".into(),
            thumbnail: Some(ytfast_core::read::Thumb {
                url: "https://example.com/tile.jpg".into(),
                width: 226,
                height: 226,
            }),
            round: false,
            open: Some(song.clone()),
            play: Some(song),
            podcast: None,
            look: CardLook::default(),
            menu: None,
        };
        let page = Page {
            sections: vec![Section {
                title: "Listen again".into(),
                items: vec![Item::Card(tile)],
                shape: ytfast_core::read::Shape::Carousel,
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(route, load, Ok(page)));
        w.point(egui::pos2(5.0, 5.0));
        w.settle();
        let card = w.find("Tile song", 0);
        egui::Rect::from_min_size(card.min, egui::Vec2::splat(card.width()))
    }

    /// The menu a card's ⋮ opens stays while the pointer moves into it, and
    /// its entries can be pressed there. (The card drew its ⋮, and the menu
    /// with it, only under the pointer: in the menu the pointer had left
    /// the card, and the menu went after 0.2 s.)
    #[test]
    fn a_cards_menu_stays_when_the_pointer_moves_into_it() {
        use crate::theme::Theme;
        for look in Theme::OFFERED {
            let mut w = Window::new(look);
            let art = page_with_a_card(&mut w);
            w.point(art.center());
            w.settle();
            let more = w.find("More actions", 0);
            w.click(more.center());
            w.settle();
            let entry = w.find("Add to queue", 0);
            w.point(entry.center());
            w.settle();
            w.settle();
            assert!(w.shows("Add to queue"), "{look:?}: the menu went");
            // Off both, it waits for a click elsewhere.
            w.point(egui::pos2(5.0, 400.0));
            w.settle();
            assert!(w.shows("Add to queue"), "{look:?}: it closed by itself");
            let entry = w.find("Add to queue", 0);
            w.click(entry.center());
            w.settle();
            assert!(!w.shows("Add to queue"), "{look:?}: pressed, it closes");
            assert_eq!(w.h.app.queue.entries().len(), 1, "{look:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// Up next's row keeps its open menu when a radio's chips arrive above
    /// the rows, and when the next song starts.
    #[test]
    fn up_nexts_menu_stays_when_the_list_changes() {
        let mut w = Window::new(crate::theme::Theme::DynamicBackground);
        let ids: Vec<String> = (0..40).map(|i| format!("song{i}")).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        w.h.play(&ids);
        w.h.app.now_playing = true;
        w.h.app.np_tab = NpTab::UpNext;
        w.settle();
        let row = w.find("SONG3", 0);
        w.point(row.center());
        w.settle();
        let more = w.find("More actions", 0);
        w.click(more.center());
        w.settle();
        assert!(w.shows("Remove from queue"));
        let chip = |title: &str, selected| ytfast_core::read::QueueChip {
            title: title.into(),
            playlist_id: format!("RD{title}"),
            params: Default::default(),
            selected,
        };
        w.h.app.radio_chips = Some((
            w.h.app.queue.generation(),
            vec![chip("All", true), chip("Popular", false)],
        ));
        w.settle();
        assert!(w.shows("Remove from queue"), "the chips took the menu away");
        let far = w.h.app.queue.entries()[30].id;
        w.h.act(Action::JumpTo(far));
        w.settle();
        assert!(w.shows("Remove from queue"), "the list scrolled it away");
        // Escape closes the menu, not the page under it; the list then moves
        // on to the song playing. The next one closes the page.
        w.press(egui::Key::Escape);
        w.settle();
        assert!(!w.shows("Remove from queue"));
        assert!(w.h.app.now_playing, "Escape closed the page too");
        assert!(w.shows("SONG30"), "the list stayed behind");
        w.press(egui::Key::Escape);
        w.settle();
        assert!(!w.h.app.now_playing);
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
    }

    /// Nothing darkens a card or a song's row because the pointer is on it,
    /// in every look but YouTube Music's own: no shadow, no shade over the
    /// cover, only the small discs of Play and ⋮.
    #[test]
    fn the_pointer_brings_nothing_dark() {
        use crate::theme::Theme;
        fn dark(shape: &egui::Shape, found: &mut usize) {
            let shade = |c: egui::Color32| {
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                (8..255).contains(&a) && r.max(g).max(b) < 60
            };
            let is = match shape {
                egui::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| dark(shape, found));
                    false
                }
                // (Not a picture: a dark mark on its white disc.)
                egui::Shape::Rect(rect) => rect.brush.is_none() && shade(rect.fill),
                // The discs: at most 26 in radius.
                egui::Shape::Circle(circle) => circle.radius > 26.5 && shade(circle.fill),
                egui::Shape::Mesh(mesh) => mesh.vertices.iter().any(|v| shade(v.color)),
                _ => false,
            };
            *found += usize::from(is);
        }
        for look in Theme::OFFERED {
            if look == Theme::YouTubeMusic {
                continue;
            }
            let mut w = Window::new(look);
            let count = |w: &Window| {
                let mut found = 0;
                w.shapes.iter().for_each(|shape| dark(shape, &mut found));
                found
            };
            let art = page_with_a_card(&mut w);
            let before = count(&w);
            w.point(art.center());
            w.settle();
            assert!(w.shows("More actions"), "{look:?}");
            assert_eq!(count(&w), before, "{look:?}: a card");

            w.h.play(&["a", "b", "c"]);
            w.h.app.now_playing = true;
            w.h.app.np_tab = NpTab::UpNext;
            w.point(egui::pos2(5.0, 5.0));
            w.settle();
            w.settle();
            let before = count(&w);
            let row = w.find("C", 0);
            w.point(row.center());
            w.settle();
            assert_eq!(count(&w), before, "{look:?}: a song's row");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// Settings' Menus: an entry switched off leaves the songs' menu; one
    /// dragged up stands there in the menu too; Reset brings all back; and
    /// the arrow keys move the entry the keyboard is on.
    #[test]
    fn settings_arranges_a_menu() {
        use crate::menus::{Entry, Kind};
        let mut w = Window::new(crate::theme::Theme::DynamicBackground);
        w.h.act(Action::Navigate(Route::Settings));
        w.settle();
        w.press_named("Menus");
        assert!(!w.shows("Reset"));
        w.press_named("Show Add to queue");
        assert!(
            !w.h.app
                .settings
                .menus
                .of(Kind::Song)
                .shows(Entry::AddToQueue)
        );
        // Dragged: Start mix, the third, over the first.
        let (from, to) = (w.find("Move Start mix", 0), w.find("Move Play next", 0));
        let button = |at, pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        w.point(from.center());
        w.frame(vec![button(from.center(), true)]);
        for step in 1..=6 {
            let y = from.center().y + (to.center().y - from.center().y) * step as f32 / 6.0;
            w.point(egui::pos2(from.center().x, y));
        }
        w.frame(vec![button(to.center(), false)]);
        w.settle();
        let order = w.h.app.settings.menus.of(Kind::Song).order(Kind::Song);
        assert_eq!(
            order[..3],
            [Entry::StartMix, Entry::PlayNext, Entry::AddToQueue]
        );
        // The menu itself follows.
        let art = page_with_a_card(&mut w);
        w.right_click(art.center());
        w.settle();
        assert!(!w.shows("Add to queue"));
        let (mix, next) = (w.find("Start mix", 0), w.find("Play next", 0));
        assert!(mix.bottom() <= next.top() + 0.5, "{mix:?} {next:?}");
        w.press(egui::Key::Escape);
        w.h.act(Action::Navigate(Route::Settings));
        w.settle();
        w.press_named("Reset");
        assert!(!w.h.app.settings.menus.of(Kind::Song).changed(Kind::Song));
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
    }

    /// A song's card (on Home) offers a song's menu, with what its menu
    /// brought: Play next first, Pin to Listen again.
    #[test]
    fn a_song_cards_menu_is_a_songs() {
        use ytfast_core::read::{CardLook, Menu, Toggle};
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        // A page of shelves of its own (Home was asked for as the window
        // opened).
        let route = Route::browse("FEmusic_shelves".into(), None);
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        let tile = Card {
            title: "Tile song".into(),
            subtitle: "Song \u{2022} Artist".into(),
            // (A card with no picture is drawn as a mood's chip.)
            thumbnail: Some(ytfast_core::read::Thumb {
                url: "https://example.com/tile.jpg".into(),
                width: 226,
                height: 226,
            }),
            round: false,
            open: Some(Target::Watch {
                video_id: Some("tile".into()),
                playlist_id: None,
            }),
            play: None,
            podcast: None,
            look: CardLook::default(),
            menu: Some(Box::new(Menu {
                pin: Some(Toggle::new(false, "pin-tile", "unpin-tile")),
                ..Menu::default()
            })),
        };
        let page = Page {
            sections: vec![Section {
                title: "Listen again".into(),
                items: vec![Item::Card(tile)],
                shape: ytfast_core::read::Shape::Carousel,
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(route, load, Ok(page)));
        w.point(egui::pos2(5.0, 5.0));
        w.settle();
        let tile = w.find("Tile song", 0);
        w.right_click(tile.center());
        assert!(w.shows("Play next") && w.shows("Add to queue"));
        assert!(w.shows("Pin to Listen again"));
    }

    /// An artist's card offers Shuffle play and Start mix first, as
    /// YouTube Music's does, each playing YouTube's own list: Shuffle play
    /// shuffled here, as an album's is.
    #[test]
    fn an_artist_cards_menu_shuffles_and_mixes() {
        use ytfast_core::read::{CardLook, Menu, PageKind, Shape, Thumb};
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        let route = Route::browse("FEmusic_shelves".into(), None);
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        let artist = Card {
            title: "Some Artist".into(),
            subtitle: "Artist".into(),
            thumbnail: Some(Thumb {
                url: "https://example.com/artist.jpg".into(),
                width: 226,
                height: 226,
            }),
            round: true,
            open: Some(Target::Browse {
                id: "UCartist".into(),
                kind: PageKind::Artist,
                params: None,
            }),
            play: None,
            podcast: None,
            look: CardLook::default(),
            menu: Some(Box::new(Menu {
                shuffle: Some("RDAOartist".into()),
                mix: Some("RDEMartist".into()),
                ..Menu::default()
            })),
        };
        let page = Page {
            sections: vec![Section {
                title: "Fans might also like".into(),
                items: vec![Item::Card(artist)],
                shape: Shape::Carousel,
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(route, load, Ok(page)));
        w.point(egui::pos2(5.0, 5.0));
        w.settle();
        let asked = |w: &mut Window| -> Vec<(String, QueueMode)> {
            w.h.requests()
                .into_iter()
                .filter_map(|r| match r {
                    Request::PlaylistQueue {
                        playlist_id, mode, ..
                    } => Some((playlist_id, mode)),
                    _ => None,
                })
                .collect()
        };
        let card = w.find("Some Artist", 0);
        w.right_click(card.center());
        let shuffle = w.find("Shuffle play", 0);
        let mix = w.find("Start mix", 0);
        let share = w.find("Share", 0);
        assert!(shuffle.top() < mix.top() && mix.top() < share.top());
        w.click(shuffle.center());
        assert_eq!(
            asked(&mut w),
            [("RDAOartist".to_string(), QueueMode::Shuffle)]
        );
        w.settle();
        let card = w.find("Some Artist", 0);
        w.right_click(card.center());
        let mix = w.find("Start mix", 0);
        w.click(mix.center());
        assert_eq!(asked(&mut w), [("RDEMartist".to_string(), QueueMode::Play)]);
    }

    /// What the window asked the backend for since the last look, as far
    /// as a Shuffle button goes: the songs found ahead, the songs got
    /// ready, the Up nexts asked for, and the whole lists asked for.
    #[derive(Debug, Default)]
    struct ShuffleAsked {
        warmed: Vec<String>,
        prepared: Vec<String>,
        up_next: Vec<(String, Option<String>)>,
        lists: Vec<String>,
    }

    fn shuffle_asked(w: &mut Window) -> ShuffleAsked {
        let mut asked = ShuffleAsked::default();
        for request in w.h.requests() {
            match request {
                Request::Warm(id) => asked.warmed.push(id),
                Request::Prepare { video_id, .. } => asked.prepared.push(video_id),
                Request::UpNext {
                    video_id,
                    playlist_id,
                    ..
                } => asked.up_next.push((video_id, playlist_id)),
                Request::PlaylistQueue { playlist_id, .. } => asked.lists.push(playlist_id),
                _ => {}
            }
        }
        asked
    }

    /// A page shown in a test window, as it loads.
    fn show_page(w: &mut Window, route: &Route, page: Page) {
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        w.h.answer(Event::Page(route.clone(), load, Ok(page)));
        w.settle();
        w.h.requests();
    }

    /// An artist page's Shuffle starts one of their top songs at once, a
    /// new one at each press, found ahead while the pointer rests on the
    /// button, and YouTube's shuffle of all their songs follows it.
    /// YouTube's button names a song of its own, chosen as the page
    /// loaded: until 1.18.3 every press started that song. 1.18.3 asked
    /// for the whole list first, and each press waited about a second.
    #[test]
    fn an_artist_pages_shuffle_starts_a_new_song_at_once() {
        use ytfast_core::read::{Header, HeaderButtons};
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        let route = Route::browse("UCartist".into(), None);
        let top: Vec<String> = (0..5).map(|i| format!("top{i}")).collect();
        let page = Page {
            header: Some(Header {
                title: "Some Artist".into(),
                round: true,
                channel_id: Some("UCartist".into()),
                buttons: Some(Box::new(HeaderButtons {
                    shuffle: Some(Target::Watch {
                        video_id: Some("fixed".into()),
                        playlist_id: Some("RDAOartist".into()),
                    }),
                    ..HeaderButtons::default()
                })),
                ..Header::default()
            }),
            sections: vec![Section {
                title: "Top songs".into(),
                items: top.iter().map(|v| Item::Track(song(v))).collect(),
                ..Section::default()
            }],
            ..Page::default()
        };
        show_page(&mut w, &route, page);
        // Resting on the button finds the song it starts, as a row does.
        let shuffle = w.find("Shuffle", 0);
        w.point(shuffle.center());
        for _ in 0..2 {
            w.frame(Vec::new());
        }
        let rested = shuffle_asked(&mut w);
        assert_eq!(rested.warmed.len(), 1, "{rested:?}");
        let mut before: Option<String> = None;
        for press in 0..6 {
            let shuffle = w.find("Shuffle", 0);
            w.click(shuffle.center());
            let asked = shuffle_asked(&mut w);
            let playing = w.h.entry().1.to_string();
            assert!(top.contains(&playing), "{playing} is a top song");
            if press == 0 {
                assert_eq!(playing, rested.warmed[0], "the song found ahead");
            }
            // Started at once: got ready as the button is let go, with no
            // list waited for.
            assert!(asked.lists.is_empty(), "{asked:?}");
            assert!(asked.prepared.contains(&playing), "{asked:?}");
            // YouTube's shuffle of all the artist's songs follows it.
            assert_eq!(
                asked.up_next,
                [(playing.clone(), Some("RDAOartist".to_string()))]
            );
            assert_ne!(before.as_ref(), Some(&playing), "a new song each press");
            before = Some(playing);
        }
    }

    /// A playlist's Shuffle starts the song found ahead while the pointer
    /// rests on the button, as Play does, the rest in a random order after
    /// it, and each press starts somewhere new.
    #[test]
    fn a_playlists_shuffle_starts_the_song_found_ahead() {
        use ytfast_core::read::Header;
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        let route = Route::browse("VLPLmix".into(), None);
        let ids: Vec<String> = (0..10).map(|i| format!("m{i}")).collect();
        let page = Page {
            header: Some(Header {
                title: "Some Mix".into(),
                thumbnail: Some(ytfast_core::read::Thumb {
                    url: "https://example.com/mix.jpg".into(),
                    width: 544,
                    height: 544,
                }),
                ..Header::default()
            }),
            sections: vec![Section {
                items: ids.iter().map(|v| Item::Track(song(v))).collect(),
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        w.h.answer(Event::Page(route, load, Ok(page)));
        // The header's buttons are named only in the frames they change in.
        let mut shuffle = None;
        for _ in 0..6 {
            w.frame(Vec::new());
            if let Some((_, rect)) = w.named.iter().find(|(n, _)| n == "Shuffle play") {
                shuffle = Some(*rect);
            }
        }
        let shuffle = shuffle.expect("the page's Shuffle button");
        w.h.requests();
        w.point(shuffle.center());
        for _ in 0..2 {
            w.frame(Vec::new());
        }
        let rested = shuffle_asked(&mut w);
        assert_eq!(rested.warmed.len(), 1, "{rested:?}");
        let mut before: Option<String> = None;
        for press in 0..4 {
            w.click(shuffle.center());
            let asked = shuffle_asked(&mut w);
            let playing = w.h.entry().1.to_string();
            if press == 0 {
                assert_eq!(playing, rested.warmed[0], "the song found ahead");
            }
            assert!(asked.prepared.contains(&playing), "{asked:?}");
            // Every song of the list, the one started first.
            let mut queued: Vec<String> =
                w.h.app
                    .queue
                    .entries()
                    .iter()
                    .map(|e| e.track.video_id.clone())
                    .collect();
            assert_eq!(queued[0], playing);
            queued.sort();
            assert_eq!(queued, ids);
            assert_ne!(before.as_ref(), Some(&playing), "a new song each press");
            before = Some(playing);
        }
    }

    /// A song's menu offers Play next first, and Start mix after Add to
    /// queue. With "Keep my queue" off and two or more songs lined up by
    /// hand, a click that would put a new queue in their place asks first:
    /// Cancel (or Esc) keeps
    /// them, Play anyway plays. With one, or in Up next, a click plays at
    /// once.
    #[test]
    fn a_click_that_would_replace_lined_up_songs_asks_first() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.app.settings.keep_queue = false;
        let route = Route::browse("VLPLx".into(), None);
        w.h.act(Action::Navigate(route.clone()));
        let load =
            w.h.requests()
                .into_iter()
                .find_map(|r| match r {
                    Request::Page { load, .. } => Some(load),
                    _ => None,
                })
                .expect("the page is asked for");
        let page = Page {
            sections: vec![Section {
                items: ["a", "b", "c", "d"]
                    .into_iter()
                    .map(|id| Item::Track(song(id)))
                    .collect(),
                ..Section::default()
            }],
            ..Page::default()
        };
        w.h.answer(Event::Page(route, load, Ok(page)));
        w.point(egui::pos2(5.0, 5.0));
        w.settle();
        let a = w.find("A", 0);
        w.click(a.center());
        assert_eq!(w.h.entry().1, "a");

        // The menu: Play next, Add to queue, then Start mix.
        let b = w.find("B", 0);
        w.right_click(b.center());
        let next = w.find("Play next", 0);
        let add = w.find("Add to queue", 0);
        let mix = w.find("Start mix", 0);
        assert!(next.top() < add.top() && add.top() < mix.top());
        w.click(next.center());
        // One song lined up: a click plays at once.
        let c = w.find("C", 0);
        w.click(c.center());
        assert!(w.h.app.dialog.borrow().is_none());
        assert_eq!(w.h.entry().1, "c");

        // Two: it asks, and nothing changes meanwhile.
        for (title, item) in [("B", "Play next"), ("D", "Add to queue")] {
            let row = w.find(title, 0);
            w.right_click(row.center());
            let item = w.find(item, 0);
            w.click(item.center());
        }
        let a = w.find("A", 0);
        w.click(a.center());
        w.settle();
        assert!(matches!(
            *w.h.app.dialog.borrow(),
            Some(Dialog::ReplaceQueue { lined_up: 2, .. })
        ));
        assert!(w.says("Replace your queue?"));
        assert!(w.says(
            "You've lined up 2 songs that haven't played yet. Playing this will remove them."
        ));
        assert_eq!(w.h.entry().1, "c");
        // Cancel keeps them.
        let cancel = w.find("Cancel", 0);
        w.click(cancel.center());
        w.settle();
        assert!(w.h.app.dialog.borrow().is_none());
        assert_eq!(w.h.entry().1, "c");
        assert_eq!(w.h.app.queue.lined_up(), 2);
        // Play anyway plays.
        let a = w.find("A", 0);
        w.click(a.center());
        w.settle();
        let anyway = w.find("Play anyway", 0);
        w.click(anyway.center());
        w.settle();
        assert!(w.h.app.dialog.borrow().is_none());
        assert_eq!(w.h.entry().1, "a");
        assert_eq!(w.h.app.queue.lined_up(), 0);

        // In Up next a click moves within the queue: it never asks.
        w.h.act(Action::PlayNext(song("b")));
        w.h.act(Action::PlayNext(song("c")));
        w.h.app.now_playing = true;
        w.h.app.np_tab = NpTab::UpNext;
        w.settle();
        let d = w.find("D", 0);
        w.click(d.center());
        assert!(w.h.app.dialog.borrow().is_none());
        assert_eq!(w.h.entry().1, "d");
        // Esc closes the question, not the player page behind it.
        w.h.act(Action::PlayNext(song("b")));
        w.h.act(Action::PlayNext(song("c")));
        w.h.app.act(Action::PlayTracks {
            tracks: vec![song("a")],
            start: 0,
            source: None,
        });
        w.settle();
        assert!(w.h.app.dialog.borrow().is_some());
        w.press(egui::Key::Escape);
        w.settle();
        assert!(w.h.app.dialog.borrow().is_none());
        assert!(w.h.app.now_playing);
        assert_eq!(w.h.entry().1, "d");
    }

    /// With "Keep playing when closed" on and the icon by the clock, the
    /// window closes and YTFast runs on: nothing asks, nothing stops, and
    /// the shell keeps the app. Without the icon (no way back), or with the
    /// switch off, closing quits, asking first while a song plays, as
    /// before; the icon's Quit quits without asking.
    #[test]
    fn closing_leaves_ytfast_running_by_the_clock() {
        use fastframe_shell::{Closed, Resident};
        let cancels = |commands: &[egui::ViewportCommand]| {
            commands.contains(&egui::ViewportCommand::CancelClose)
        };
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.app.has_tray = true;
        w.h.play(&["a", "b"]);
        w.h.commands();
        assert!(!cancels(&w.close_request()));
        assert!(w.h.app.dialog.borrow().is_none(), "nothing asks");
        assert_eq!(Resident::closed(&w.h.app), Closed::Hide);
        assert!(w.h.commands().is_empty(), "the music goes on");

        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["a"]);
        assert!(cancels(&w.close_request()), "no icon: it asks");
        assert_eq!(Resident::closed(&w.h.app), Closed::Quit);

        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.app.has_tray = true;
        w.h.app.settings.keep_running = false;
        w.h.play(&["a"]);
        assert!(cancels(&w.close_request()), "switched off: it asks");
        assert_eq!(Resident::closed(&w.h.app), Closed::Quit);

        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.app.has_tray = true;
        w.h.play(&["a"]);
        let ctx = w.h.ctx.clone();
        w.h.app
            .tray_event(fastframe_tray::Event::Menu(crate::tray::QUIT), &ctx);
        assert!(!cancels(&w.close_request()), "Quit asks nothing");
        assert_eq!(Resident::closed(&w.h.app), Closed::Quit);
    }

    /// The window gone, YTFast plays on without one: a song that ends
    /// moves on to the next, the icon's Previous and Pause act, YTFast
    /// sleeps while nothing plays, a window comes back when another launch
    /// (or the icon) asks for one, and the icon's Quit ends YTFast.
    #[test]
    fn without_a_window_the_music_goes_on() {
        use fastframe_shell::{Headless, Resident};
        use fastframe_tray::Event as Click;
        let mut h = Harness::new();
        h.app.has_tray = true;
        h.play(&["a", "b"]);
        Resident::window_gone(&mut h.app);
        assert!(!h.app.window_open);
        let headless = egui::Context::default();
        assert_eq!(
            Resident::headless_frame(&mut h.app, &headless),
            Headless::WaitFor(HEADLESS_PLAYING),
            "playing: looked at each second"
        );

        let (first, _) = h.entry();
        h.app.audio.set_status(|s| s.ended = Some(first));
        Resident::headless_frame(&mut h.app, &headless);
        assert_eq!(h.entry().1, "b", "the next song, without a window");
        h.ready();

        h.app
            .tray_event(Click::Menu(crate::tray::PREVIOUS), &headless);
        Resident::headless_frame(&mut h.app, &headless);
        assert_eq!(h.entry().1, "a");
        h.ready();
        h.commands();
        h.app
            .tray_event(Click::Menu(crate::tray::PLAY_PAUSE), &headless);
        Resident::headless_frame(&mut h.app, &headless);
        assert!(h.commands().iter().any(|c| matches!(c, Command::Pause)));
        h.app.audio.set_status(|s| s.paused = true);
        assert_eq!(
            Resident::headless_frame(&mut h.app, &headless),
            Headless::WaitFor(Duration::MAX),
            "paused: asleep until woken"
        );

        h.app.asked.handle(crate::instance::request::SHOW, &|| {});
        assert_eq!(
            Resident::headless_frame(&mut h.app, &headless),
            Headless::Show
        );
        let ctx = h.ctx.clone();
        h.app.attach(&ctx);
        assert!(h.app.window_open);

        Resident::window_gone(&mut h.app);
        h.app.tray_event(Click::Show, &headless);
        assert_eq!(
            Resident::headless_frame(&mut h.app, &headless),
            Headless::Show,
            "the icon's click"
        );
        h.app.attach(&ctx);
        Resident::window_gone(&mut h.app);
        h.app.tray_event(Click::Menu(crate::tray::QUIT), &headless);
        assert_eq!(
            Resident::headless_frame(&mut h.app, &headless),
            Headless::Quit
        );
    }

    /// Started with the computer, YTFast opens no window only when the
    /// icon is there to bring one back.
    #[test]
    fn starting_hidden_needs_the_icon() {
        use fastframe_shell::Resident;
        let mut h = Harness::new();
        assert!(!Resident::start_hidden(&mut h.app));
        h.app.has_tray = true;
        assert!(Resident::start_hidden(&mut h.app));
    }

    /// With no window open, eframe saves nothing: YTFast saves the settings
    /// and the queue itself when they changed (not again just after the
    /// window saved them), and as it quits.
    #[test]
    fn without_a_window_the_queue_is_kept_for_the_next_run() {
        use fastframe_shell::Resident;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("app.ron");
        let mut h = Harness::new();
        h.app.has_tray = true;
        h.app.store = Some(crate::store::Store::at(path.clone()));
        h.play(&["a", "b"]);
        Resident::window_gone(&mut h.app);
        h.app.save_headless(false);
        assert!(!path.exists(), "the window saved it as it closed");
        Resident::shutdown(&mut h.app);
        let store = crate::store::Store::at(path);
        let kept = store.get::<Option<LeftOff>>(LEFT_OFF_KEY).flatten();
        assert_eq!(kept.map(|k| k.tracks.len()), Some(2));
        assert!(store.get::<Settings>("ytfast").is_some());
    }

    /// The close question in each look: drawn, and answered.
    #[test]
    fn the_close_question_in_each_look() {
        use crate::theme::Theme;
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a"]);
            w.close_request();
            w.settle();
            for name in ["Yes", "No", "Do not ask again"] {
                assert!(w.shows(name), "{theme:?}: {name}");
            }
            let yes = w.find("Yes", 0);
            w.click(yes.center());
            w.settle();
            assert!(!w.h.app.settings.confirm_close, "{theme:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// The states of the sign-in screen, as the demo's pictures show them:
    /// the kind of computer, its browsers, and the sign-in's state.
    fn sign_in_states() -> Vec<(&'static str, Machine, Auth)> {
        let windows = |found: &[Browser]| Machine {
            only_firefox: true,
            found: found.to_vec(),
            ..Machine::default()
        };
        let mac = || Machine {
            only_firefox: false,
            found: vec![Browser::Chrome, Browser::Firefox, Browser::Safari],
            ..Machine::default()
        };
        let choosing = |browser| Auth::Choosing { browser };
        let failed = |browser, message: &str| Auth::Failed {
            browser,
            message: message.into(),
        };
        vec![
            (
                "loading",
                windows(&[Browser::Firefox]),
                Auth::Working {
                    browser: Browser::Firefox,
                    progress: "Reading your sign-in from Firefox...".into(),
                },
            ),
            (
                "windows",
                windows(&[Browser::Firefox]),
                choosing(Browser::Firefox),
            ),
            (
                "windows, no Firefox",
                windows(&[]),
                choosing(Browser::Firefox),
            ),
            (
                "windows, failed",
                windows(&[Browser::Firefox]),
                failed(
                    Browser::Firefox,
                    "Firefox has YouTube data but is not signed in. Open music.youtube.com \
                     there, sign in, then try again.",
                ),
            ),
            ("mac", mac(), choosing(Browser::Chrome)),
            (
                "mac, failed",
                mac(),
                failed(
                    Browser::Safari,
                    "Full Disk Access is not given, so YTFast cannot read Safari's sign-in. \
                     In System Settings, Privacy & Security, Full Disk Access, turn on YTFast \
                     (if it is not in the list, click + and choose it in Applications), then \
                     let your Mac reopen it.",
                ),
            ),
            // No browser found where any can be read: every one is offered.
            (
                "every browser",
                Machine::default(),
                choosing(Browser::Chrome),
            ),
        ]
    }

    #[test]
    fn knows_a_mac_that_warns_of_full_disk_access() {
        let about = |version: &str| {
            format!("<key>ProductVersion</key>\n\t<string>{version}</string>\n<key>x</key>")
        };
        for version in ["27.3", "27.3.1", "27.10", "28.0", "28"] {
            assert!(mac_warns(&about(version)), "{version}");
        }
        for version in ["27.2.1", "27", "15.7", ""] {
            assert!(!mac_warns(&about(version)), "{version}");
        }
        assert!(!mac_warns("nothing of the kind"));
    }

    /// The sign-in screen's named parts and its words, drawn in `theme` at
    /// `size` (in Roboto, as the looks' places are compared).
    fn sign_in_parts(
        theme: crate::theme::Theme,
        size: egui::Vec2,
        machine: &Machine,
        auth: Auth,
    ) -> (Vec<(String, egui::Rect)>, Vec<String>) {
        let mut h = Harness::new();
        h.ctx.enable_accesskit();
        h.app.settings.theme = theme;
        h.app.machine = machine.clone();
        h.app.auth = auth;
        let mut named = Vec::new();
        let mut texts = Vec::new();
        for frame in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(f64::from(frame) * 0.1),
                ..Default::default()
            };
            let app = &h.app;
            let mut output = h.ctx.run_ui(input, |ui| {
                crate::theme::set(app.settings.theme);
                views::show(app, ui);
            });
            output.textures_delta.clear();
            let Some(update) = output.platform_output.accesskit_update else {
                continue;
            };
            texts = update
                .nodes
                .iter()
                .filter_map(|(_, node)| node.value().map(str::to_string))
                .collect();
            named = update
                .nodes
                .into_iter()
                .filter_map(|(_, node)| {
                    let b = node.bounds()?;
                    let rect = egui::Rect::from_min_max(
                        egui::pos2(b.x0 as f32, b.y0 as f32),
                        egui::pos2(b.x1 as f32, b.y1 as f32),
                    );
                    Some((node.label()?.to_string(), rect))
                })
                .collect();
        }
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
        (named, texts)
    }

    /// The sign-in screen is YTFast's own, and laid out once: every state
    /// (a sign-in under way, Windows with and without Firefox, a Mac's
    /// browsers, a failure) puts its parts in the same places in every
    /// look, at three window sizes, with nothing outside the window. Each
    /// state offers what it should and nothing that cannot work: no list
    /// of browsers on Windows, no form while a sign-in is read.
    #[test]
    fn the_sign_in_screen_stands_in_the_same_places_in_every_look() {
        use crate::theme::Theme;
        let offers: &[(&str, &[&str], &[&str])] = &[
            (
                "loading",
                &[],
                &["Continue", "Try again", "Firefox", "Open it"],
            ),
            (
                "windows",
                &["Open it", "Continue"],
                &["Get Firefox", "Google Chrome", "Safari"],
            ),
            (
                "windows, no Firefox",
                &["Get Firefox", "Continue"],
                &["Open it", "Google Chrome"],
            ),
            ("windows, failed", &["Open it", "Try again"], &["Continue"]),
            (
                "mac",
                &[
                    "Google Chrome",
                    "Firefox",
                    "Safari",
                    "Other browsers",
                    "Open YouTube Music",
                    "Continue",
                ],
                &["Microsoft Edge", "Brave", "Get Firefox", "Open it"],
            ),
            (
                "mac, failed",
                &[
                    "Safari",
                    "Open YouTube Music",
                    "Open Full Disk Access",
                    "Try again",
                ],
                &["Continue"],
            ),
            (
                "every browser",
                &[
                    "Google Chrome",
                    "Firefox",
                    "Safari",
                    "Microsoft Edge",
                    "Brave",
                    "Continue",
                ],
                &["Other browsers"],
            ),
        ];
        for size in [
            egui::vec2(1280.0, 820.0),
            egui::vec2(960.0, 600.0),
            egui::vec2(1707.0, 1019.0),
        ] {
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for (state, machine, auth) in sign_in_states() {
                let again = |auth: &Auth| match auth {
                    Auth::Choosing { browser } => Auth::Choosing { browser: *browser },
                    Auth::Working { browser, progress } => Auth::Working {
                        browser: *browser,
                        progress: progress.clone(),
                    },
                    Auth::Failed { browser, message } => Auth::Failed {
                        browser: *browser,
                        message: message.clone(),
                    },
                    Auth::SignedIn { .. } => unreachable!(),
                };
                let (youtube, texts) =
                    sign_in_parts(Theme::YouTubeMusic, size, &machine, again(&auth));
                let (_, wanted, unwanted) = offers
                    .iter()
                    .find(|(name, _, _)| *name == state)
                    .expect("every state is listed");
                for name in *wanted {
                    assert!(
                        youtube.iter().any(|(n, _)| n == name),
                        "{state} at {size:?}: no {name}"
                    );
                }
                for name in *unwanted {
                    assert!(
                        !youtube.iter().any(|(n, _)| n == name),
                        "{state} at {size:?}: {name} should not be there"
                    );
                }
                if state == "loading" {
                    assert!(
                        texts
                            .iter()
                            .any(|t| t == "Reading your sign-in from Firefox..."),
                        "{texts:?}"
                    );
                }
                // (The window's own buttons answer the pointer up to its
                // very corner, two points past its top edge.)
                for (name, rect) in &youtube {
                    assert!(
                        window.expand(2.5).contains_rect(*rect),
                        "{state} at {size:?}: {name} is outside the window ({rect:?})"
                    );
                }
                for look in Theme::ALL {
                    let (here, _) = sign_in_parts(look, size, &machine, again(&auth));
                    assert_eq!(here.len(), youtube.len(), "{look:?}, {state} at {size:?}");
                    for ((name, a), (other, b)) in youtube.iter().zip(&here) {
                        let fits = name == other
                            && (a.left() - b.left()).abs() <= 1.0
                            && (a.top() - b.top()).abs() <= 1.0
                            && (a.width() - b.width()).abs() <= 1.0
                            && (a.height() - b.height()).abs() <= 1.0;
                        assert!(
                            fits,
                            "{look:?}, {state} at {size:?}: {name} at {a:?} in YouTube Music, \
                             {other} at {b:?} here"
                        );
                    }
                }
            }
        }
    }

    /// Nothing a new listener meets comes as a surprise: the screen says
    /// that YTFast needs Premium, and a Mac's password box is explained
    /// before it comes and while it may show, for the browsers that have
    /// one, by the name it shows.
    #[test]
    fn the_sign_in_screen_says_what_is_coming() {
        let size = egui::vec2(960.0, 600.0);
        let said = |machine: &Machine, auth: Auth| {
            let (_, texts) = sign_in_parts(crate::theme::Theme::YouTubeMusic, size, machine, auth);
            texts.join("\n")
        };
        let working = |browser| Auth::Working {
            browser,
            progress: "Reading your sign-in...".into(),
        };
        let choosing = |browser| Auth::Choosing { browser };
        let windows = Machine {
            only_firefox: true,
            found: vec![Browser::Firefox],
            ..Machine::default()
        };
        let mac = Machine {
            only_firefox: false,
            found: Browser::ALL.to_vec(),
            ..Machine::default()
        };
        for machine in [&windows, &mac] {
            let words = said(machine, choosing(Browser::Firefox));
            assert!(words.contains("Premium"), "{words}");
            assert!(!words.contains("Always Allow"), "{words}");
        }
        for (browser, name) in [
            (Browser::Chrome, "Chrome Safe Storage"),
            (Browser::Edge, "Microsoft Edge Safe Storage"),
            (Browser::Brave, "Brave Safe Storage"),
        ] {
            let words = said(&mac, choosing(browser));
            assert!(words.contains("Always Allow"), "{words}");
            let words = said(&mac, working(browser));
            assert!(words.contains(name), "{words}");
            assert!(words.contains("Always Allow"), "{words}");
        }
        for (machine, browser) in [
            (&mac, Browser::Firefox),
            (&mac, Browser::Safari),
            (&windows, Browser::Firefox),
        ] {
            let words = said(machine, working(browser));
            assert!(!words.contains("Always Allow"), "{words}");
        }
    }

    /// A first start where one browser alone can give the sign-in, and it
    /// is on the computer (Firefox on Windows): YTFast signs in with it at
    /// once, with no question. Without it, the card with the steps waits.
    /// Where any browser can be read, YTFast asks, with a browser that is
    /// there shown chosen. A browser remembered, and the demo, start as
    /// before.
    #[test]
    fn a_first_start_signs_in_alone_where_only_firefox_can() {
        let signs_in = |h: &mut Harness| -> Vec<Browser> {
            h.requests()
                .into_iter()
                .filter_map(|request| match request {
                    Request::SignIn(browser) => Some(browser),
                    _ => None,
                })
                .collect()
        };
        // Windows, Firefox there.
        let mut h = Harness::new();
        assert!(matches!(h.app.auth, Auth::Choosing { .. }));
        h.app.machine = Machine {
            only_firefox: true,
            found: vec![Browser::Firefox],
            ..Machine::default()
        };
        h.app.sign_in_alone();
        assert_eq!(signs_in(&mut h), [Browser::Firefox]);
        assert!(matches!(
            h.app.auth,
            Auth::Working {
                browser: Browser::Firefox,
                ..
            }
        ));
        // It is asked once.
        h.app.sign_in_alone();
        assert!(signs_in(&mut h).is_empty());

        // Windows, no Firefox: the steps, Firefox the one to use.
        let mut h = Harness::new();
        h.app.machine = Machine {
            only_firefox: true,
            found: Vec::new(),
            ..Machine::default()
        };
        h.app.sign_in_alone();
        assert!(signs_in(&mut h).is_empty());
        assert!(matches!(
            h.app.auth,
            Auth::Choosing {
                browser: Browser::Firefox
            }
        ));

        // A Mac: a question, with a browser that is there shown chosen.
        let mut h = Harness::new();
        h.app.auth = Auth::Choosing {
            browser: Browser::Chrome,
        };
        h.app.machine = Machine {
            only_firefox: false,
            found: vec![Browser::Firefox, Browser::Safari],
            ..Machine::default()
        };
        h.app.sign_in_alone();
        assert!(signs_in(&mut h).is_empty());
        assert!(matches!(
            h.app.auth,
            Auth::Choosing {
                browser: Browser::Firefox
            }
        ));

        // Signed in already, or signing in: nothing changes.
        let mut h = Harness::new();
        h.app.machine = Machine {
            only_firefox: true,
            found: vec![Browser::Firefox],
            ..Machine::default()
        };
        h.app.auth = Auth::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
        };
        h.app.sign_in_alone();
        assert!(signs_in(&mut h).is_empty());
        assert!(matches!(h.app.auth, Auth::SignedIn { .. }));

        // After Sign out, the next start waits for the listener.
        let mut h = Harness::new();
        h.app.machine = Machine {
            only_firefox: true,
            found: vec![Browser::Firefox],
            ..Machine::default()
        };
        h.app.settings.signed_out = true;
        h.app.sign_in_alone();
        assert!(signs_in(&mut h).is_empty());
        assert!(matches!(
            h.app.auth,
            Auth::Choosing {
                browser: Browser::Firefox
            }
        ));
    }

    /// Sign out is remembered until the listener signs in again, so a
    /// start in between does not sign in by itself (it would undo what
    /// they asked for); settings saved before 1.15.3 read as not signed
    /// out.
    #[test]
    fn a_sign_out_is_remembered_until_the_next_sign_in() {
        let mut h = Harness::new();
        h.app.machine = Machine {
            only_firefox: true,
            found: vec![Browser::Firefox],
            ..Machine::default()
        };
        assert!(!h.app.settings.signed_out);
        h.app.auth = Auth::Choosing {
            browser: Browser::Firefox,
        };
        h.app.apply(Action::SignIn);
        h.answer(Event::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
            id: None,
        });
        assert_eq!(h.app.settings.browser.as_deref(), Some("Firefox"));
        assert!(!h.app.settings.signed_out);

        h.app.apply(Action::SignOut);
        assert!(h.app.settings.signed_out);
        assert!(h.app.settings.browser.is_none());
        assert!(matches!(
            h.app.auth,
            Auth::Choosing {
                browser: Browser::Firefox
            }
        ));
        // Kept with the settings, and read back.
        let saved = ron::to_string(&h.app.settings).expect("settings are saved");
        let read: Settings = ron::from_str(&saved).expect("and read");
        assert!(read.signed_out);
        let before: Settings = ron::from_str("(volume: 0.5)").expect("older settings");
        assert!(!before.signed_out);

        // Continue signs in, and the sign-out is forgotten.
        h.requests();
        h.app.apply(Action::SignIn);
        h.answer(Event::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
            id: None,
        });
        assert!(!h.app.settings.signed_out);
        assert_eq!(h.app.settings.browser.as_deref(), Some("Firefox"));
    }

    /// The Mac's card: a tile chooses its browser, "Other browsers" shows
    /// the ones not found, and Continue signs in with the one chosen. The
    /// Windows card's Continue signs in with Firefox, and its helps (get
    /// Firefox, open YouTube Music in it) ask YouTube for nothing.
    #[test]
    fn the_sign_in_cards_buttons_work() {
        use crate::theme::Theme;
        let signs_in = |w: &mut Window| -> Vec<Browser> {
            w.h.requests()
                .into_iter()
                .filter_map(|request| match request {
                    Request::SignIn(browser) => Some(browser),
                    _ => None,
                })
                .collect()
        };
        let mut w = Window::new(Theme::YouTubeMusic);
        w.h.app.machine = Machine {
            only_firefox: false,
            found: vec![Browser::Chrome, Browser::Firefox, Browser::Safari],
            ..Machine::default()
        };
        w.h.app.auth = Auth::Choosing {
            browser: Browser::Chrome,
        };
        w.settle();
        assert!(!w.shows("Brave"));
        let firefox = w.find("Firefox", 0);
        w.click(firefox.center());
        w.settle();
        assert!(matches!(
            w.h.app.auth,
            Auth::Choosing {
                browser: Browser::Firefox
            }
        ));
        let others = w.find("Other browsers", 0);
        w.click(others.center());
        w.settle();
        assert!(w.shows("Brave") && w.shows("Microsoft Edge"));
        assert!(!w.shows("Other browsers"));
        let brave = w.find("Brave", 0);
        w.click(brave.center());
        w.settle();
        let go = w.find("Continue", 0);
        w.click(go.center());
        w.settle();
        assert_eq!(signs_in(&mut w), [Browser::Brave]);
        assert!(matches!(
            w.h.app.auth,
            Auth::Working {
                browser: Browser::Brave,
                ..
            }
        ));
        // A failure: Try again, with the same browser.
        w.h.answer(Event::SignInFailed("Brave is not signed in.".into()));
        w.settle();
        assert!(w.says("Brave is not signed in."));
        let again = w.find("Try again", 0);
        w.click(again.center());
        w.settle();
        assert_eq!(signs_in(&mut w), [Browser::Brave]);

        // Windows: the helps, then Continue.
        let mut w = Window::new(Theme::YouTubeMusic);
        w.h.app.machine = Machine {
            only_firefox: true,
            found: vec![Browser::Firefox],
            ..Machine::default()
        };
        w.h.app.auth = Auth::Choosing {
            browser: Browser::Firefox,
        };
        w.settle();
        let open = w.find("Open it", 0);
        w.click(open.center());
        w.settle();
        assert!(signs_in(&mut w).is_empty());
        let go = w.find("Continue", 0);
        w.click(go.center());
        w.settle();
        assert_eq!(signs_in(&mut w), [Browser::Firefox]);
    }

    /// A Mac's Move to Applications question shows at once, before
    /// signing in, in each look; Cancel leaves YTFast where it is.
    #[test]
    fn the_move_question_shows_before_signing_in() {
        use crate::theme::Theme;
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.app.auth = Auth::Choosing {
                browser: Browser::Firefox,
            };
            *w.h.app.dialog.borrow_mut() = Some(Dialog::MoveToApplications);
            w.settle();
            for name in ["Move", "Cancel"] {
                assert!(w.shows(name), "{theme:?}: {name}");
            }
            let cancel = w.find("Cancel", 0);
            w.click(cancel.center());
            w.settle();
            assert!(w.h.app.dialog.borrow().is_none(), "{theme:?}");
            assert!(!w.h.app.quit_requested, "{theme:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// F: the window to the whole screen with the player page, its top
    /// bar and menu gone and the cover larger, in each look; Esc leaves
    /// full screen (the player page stays), and so does leaving the
    /// player page.
    #[test]
    fn f_puts_the_player_page_in_full_screen() {
        use crate::theme::Theme;
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a"]);
            w.h.app.now_playing = true;
            w.settle();
            let windowed = w.largest("Pause");
            assert!(w.shows("Home"), "{theme:?}");
            let told = w.press(egui::Key::F);
            assert!(w.h.app.fullscreen && w.h.app.now_playing, "{theme:?}");
            assert!(
                told.contains(&egui::ViewportCommand::Fullscreen(true)),
                "{theme:?} {told:?}"
            );
            w.settle();
            assert!(!w.shows("Home"), "{theme:?}: the menu is gone");
            let full = w.largest("Pause");
            assert!(
                full.width() > windowed.width() * 1.05,
                "{theme:?}: {windowed:?} then {full:?}"
            );
            for name in ["UP NEXT", "Song", "Video"] {
                assert!(w.shows(name), "{theme:?}: {name}");
            }
            // Esc: out of full screen, still on the player page.
            let told = w.press(egui::Key::Escape);
            assert!(!w.h.app.fullscreen && w.h.app.now_playing, "{theme:?}");
            assert!(told.contains(&egui::ViewportCommand::Fullscreen(false)));
            w.settle();
            assert!(w.shows("Home"), "{theme:?}");
            // Leaving the player page leaves full screen.
            w.press(egui::Key::F);
            assert!(w.h.app.fullscreen);
            w.press(egui::Key::Q);
            assert!(!w.h.app.fullscreen && !w.h.app.now_playing, "{theme:?}");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// On Windows a maximized window leaves maximized just before full
    /// screen, so full screen covers the taskbar's strip too (it showed
    /// black under the player bar), and is maximized again after it.
    #[test]
    fn a_maximized_window_fills_the_whole_screen_in_full_screen() {
        let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
        w.h.play(&["a"]);
        w.h.app.now_playing = true;
        w.settle();
        w.maximized = true;
        let told = w.press(egui::Key::F);
        let at = |told: &[egui::ViewportCommand], command| told.iter().position(|t| *t == command);
        let full = at(&told, egui::ViewportCommand::Fullscreen(true));
        let restored = at(&told, egui::ViewportCommand::Maximized(false));
        assert!(full.is_some(), "{told:?}");
        if cfg!(windows) {
            assert!(restored.is_some_and(|r| Some(r) < full), "{told:?}");
        } else {
            assert_eq!(restored, None, "{told:?}");
        }
        let told = w.press(egui::Key::Escape);
        let windowed = at(&told, egui::ViewportCommand::Fullscreen(false));
        let maximized = at(&told, egui::ViewportCommand::Maximized(true));
        assert!(windowed.is_some(), "{told:?}");
        if cfg!(windows) {
            assert!(maximized.is_some_and(|m| Some(m) > windowed), "{told:?}");
        }
        // A window not maximized is left as it is.
        w.maximized = false;
        let told = w.press(egui::Key::F);
        assert_eq!(at(&told, egui::ViewportCommand::Maximized(false)), None);
        let told = w.press(egui::Key::Escape);
        assert_eq!(at(&told, egui::ViewportCommand::Maximized(true)), None);
    }

    /// Made-up lyrics timed by the line, as a source sends them: their
    /// words' times estimated.
    fn timed_lyrics(lines: &[(u64, &str)]) -> crate::lyrics::Lyrics {
        use ytfast_core::lyrics as core;
        let mut found: Vec<core::LyricLine> = lines
            .iter()
            .map(|&(start_ms, text)| core::LyricLine {
                start_ms: Some(start_ms),
                text: text.into(),
                ..Default::default()
            })
            .collect();
        for i in 1..found.len() {
            found[i - 1].end_ms = found[i].start_ms;
        }
        crate::lyrics::Lyrics::from(core::Lyrics {
            lines: found,
            synced: true,
            source: "Test".into(),
            ..Default::default()
        })
    }

    /// The player page asks for the playing song's lyrics whatever its tab,
    /// once. On Lyrics it asks for the next song's too, once the playing
    /// one's are in, by its length; with Translate on, both are
    /// translated. A translation that did not come is asked for again when
    /// the song plays again.
    #[test]
    fn lyrics_are_asked_for_ahead_and_translated_when_wanted() {
        use crate::lyrics::Translation;
        let lyrics_asked = |requests: &[Request]| -> Vec<String> {
            requests
                .iter()
                .filter_map(|r| match r {
                    Request::Lyrics { video_id, .. } => Some(video_id.clone()),
                    _ => None,
                })
                .collect()
        };
        let translations_asked = |requests: &[Request]| -> Vec<String> {
            requests
                .iter()
                .filter_map(|r| match r {
                    Request::Translate {
                        video_id, lines, ..
                    } => {
                        assert_eq!(lines.len(), 2);
                        Some(video_id.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        let mut h = Harness::new();
        h.play(&["a", "b", "c"]);
        h.requests();
        // The player page closed: nothing.
        h.app.want_song_extras();
        assert!(lyrics_asked(&h.requests()).is_empty());
        // Open on Up next: the playing song's lyrics, once.
        h.app.now_playing = true;
        h.app.np_tab = NpTab::UpNext;
        h.app.want_song_extras();
        assert_eq!(lyrics_asked(&h.requests()), ["a"]);
        h.app.want_song_extras();
        assert!(h.requests().is_empty());
        // On Lyrics: the next song's once the playing one's are in.
        h.app.np_tab = NpTab::Lyrics;
        h.app.want_song_extras();
        assert!(h.requests().is_empty());
        let made_up = || timed_lyrics(&[(1_000, "one two"), (3_000, "three")]);
        h.answer(Event::Lyrics("a".into(), Some(made_up())));
        h.app.want_song_extras();
        let asked = h.requests();
        assert_eq!(lyrics_asked(&asked), ["b"]);
        assert!(asked.iter().any(
            |r| matches!(r, Request::Lyrics { video_id, duration: Some(d), .. } if video_id == "b" && *d == 200.0)
        ));
        assert!(translations_asked(&asked).is_empty());
        // Translate on: the playing song's, then the next song's once in.
        h.act(Action::Toggle(Setting::TranslateLyrics));
        h.app.want_song_extras();
        assert_eq!(translations_asked(&h.requests()), ["a"]);
        h.answer(Event::Lyrics("b".into(), Some(made_up())));
        h.app.want_song_extras();
        assert_eq!(translations_asked(&h.requests()), ["b"]);
        h.app.want_song_extras();
        assert!(h.requests().is_empty());
        // Not translated: asked again only when the song plays again.
        h.answer(Event::Translated("a".into(), Err("no".into())));
        assert!(matches!(
            h.app.translations.get("a"),
            Some(Translation::Missing)
        ));
        h.app.want_song_extras();
        assert!(translations_asked(&h.requests()).is_empty());
        h.play(&["a", "b"]);
        assert!(!h.app.translations.contains_key("a"));
        h.app.want_song_extras();
        assert_eq!(translations_asked(&h.requests()), ["a"]);
    }

    /// A full store makes room by keeping only what the page shows.
    #[test]
    fn a_full_store_keeps_what_shows() {
        let mut store: HashMap<String, u8> =
            (0..MAX_LYRICS).map(|i| (format!("s{i}"), 0)).collect();
        keep_only(
            &mut store,
            MAX_LYRICS,
            &["s3".to_string(), "new".to_string()],
        );
        assert_eq!(store.keys().collect::<Vec<_>>(), ["s3"]);
        let mut small: HashMap<String, u8> = HashMap::from([("x".to_string(), 0)]);
        keep_only(&mut small, MAX_LYRICS, &[]);
        assert_eq!(small.len(), 1);
    }

    /// In each look: the line being sung lights word by word (drawn without
    /// fail, partway through a word); there is no Translate button over the
    /// lyrics (the owner wants it in Settings only), and with Settings'
    /// "Translate lyrics" on, each line shows its translation under it (the
    /// line grows).
    #[test]
    fn lyrics_light_word_by_word_and_show_their_translation_in_each_look() {
        use crate::lyrics::{State, Translation};
        use crate::theme::Theme;
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a", "b"]);
            w.h.app.now_playing = true;
            w.h.app.np_tab = NpTab::Lyrics;
            let lyrics = timed_lyrics(&[(1_000, "Paper planes tonight"), (5_000, "Over the town")]);
            let words = lyrics.lines[0].words.clone();
            w.h.app.lyrics.insert("a".into(), State::Ready(lyrics));
            // Partway through the line's second word.
            w.h.app.audio_status.entry = Some(w.h.entry().0);
            w.h.app.audio_status.position = (words[1].start + words[1].end) / 2.0;
            assert_eq!(w.h.app.lyrics_clock(), Some(w.h.app.audio_status.position));
            w.settle();
            assert!(w.shows("Paper planes tonight"), "{theme:?}");
            let before = w.largest("Paper planes tonight");
            assert!(!w.h.app.settings.translate_lyrics);
            assert!(!w.shows("Translate"), "{theme:?}: no button");
            w.h.act(Action::Toggle(Setting::TranslateLyrics));
            w.settle();
            assert!(w.h.app.settings.translate_lyrics, "{theme:?}");
            w.h.app.translations.insert(
                "a".into(),
                Translation::Ready(ytfast_core::translate::Translated {
                    language: Some("es".into()),
                    lines: vec![Some("Aviones de papel esta noche".into()), None],
                    latin: vec![None, None],
                    source: "Test".into(),
                }),
            );
            w.settle();
            let after = w.largest("Paper planes tonight");
            assert!(
                after.height() > before.height() + 10.0,
                "{theme:?}: {before:?} then {after:?}"
            );
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// In each look: lyrics scrolled by hand, then a line clicked further
    /// down. The song jumps to it, and the lyrics glide from where they
    /// were to put it a third of the way down, never first back to the
    /// line that was being sung (which they once did, then slid to the
    /// line clicked).
    #[test]
    fn a_lyric_clicked_after_scrolling_glides_there_from_where_it_was() {
        use crate::lyrics::State;
        use crate::theme::Theme;
        let texts: Vec<String> = (0..90).map(|n| format!("Line number {n}")).collect();
        let timed: Vec<(u64, &str)> = texts
            .iter()
            .enumerate()
            .map(|(n, text)| (n as u64 * 4_000 + 1_000, text.as_str()))
            .collect();
        for theme in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
        ] {
            let mut w = Window::new(theme);
            w.h.play(&["a", "b"]);
            w.h.app.now_playing = true;
            w.h.app.np_tab = NpTab::Lyrics;
            w.h.app
                .lyrics
                .insert("a".into(), State::Ready(timed_lyrics(&timed)));
            // Start far enough into the song to scroll even with 14-point lyrics.
            w.h.app.audio_status.entry = Some(w.h.entry().0);
            w.h.app.audio_status.position = 45.5;
            // The player page risen, and at rest.
            for _ in 0..4 {
                w.settle();
            }
            let sung = w.find("Line number 11", 0);
            // Scrolled by hand, a long way down.
            for _ in 0..5 {
                w.wheel(sung.center(), -200.0);
            }
            w.frame(Vec::new());
            w.frame(Vec::new());
            // A line further down, on screen.
            let (name, before) = (14..90)
                .map(|n| format!("Line number {n}"))
                .map(|name| {
                    let rect = w.find(&name, 0);
                    (name, rect)
                })
                .find(|(_, rect)| rect.center().y > sung.center().y + 40.0 && rect.bottom() < 760.0)
                .unwrap_or_else(|| panic!("{theme:?}: no line further down on screen"));
            w.click(before.center());
            assert!(
                w.h.commands()
                    .iter()
                    .any(|c| matches!(c, Command::Seek(to) if *to > 45.5)),
                "{theme:?}: the song jumps to the line"
            );
            // The frame after the click, then until the lyrics rest.
            let mut path = vec![w.find(&name, 0).center().y];
            for _ in 0..40 {
                w.frame(Vec::new());
                path.push(w.find(&name, 0).center().y);
            }
            let rest = *path.last().unwrap();
            assert!(
                (rest - sung.center().y).abs() < 2.0,
                "{theme:?}: the line clicked rests where the sung one was: {rest} and {}",
                sung.center().y
            );
            assert!(
                path[0] <= before.center().y + 1.0,
                "{theme:?}: no jump back first: {} then {path:?}",
                before.center().y
            );
            assert!(
                path.windows(2)
                    .all(|w| w[1] <= w[0] + 0.5 && w[1] >= rest - 0.5),
                "{theme:?}: only toward its place: {path:?}"
            );
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// The demo's answer to what the app asks for, as the backend gives
    /// it in `--demo`: pages, Up next, lyrics, Related, a song's details.
    /// Pictures stay unloaded.
    fn demo_answer(request: Request) -> Option<Event> {
        Some(match request {
            Request::Page { route, load, order } => {
                let page = crate::demo::page(&route, order.as_deref());
                Event::Page(route, load, Ok(page))
            }
            Request::Image(url) => Event::Image(url, None),
            Request::Related(id) => Event::Related(id.clone(), Ok(crate::demo::related(&id))),
            Request::Lyrics { video_id, .. } => {
                Event::Lyrics(video_id.clone(), Some(crate::demo::lyrics(&video_id)))
            }
            Request::UpNext {
                video_id,
                playlist_id,
                queue,
            } => Event::UpNext {
                result: Ok(crate::demo::up_next(&video_id)),
                video_id,
                playlist_id,
                queue,
            },
            Request::Details(id) => Event::SongVideo(id, Ok(None)),
            // No more of a page, so nothing waits (and turns) at its end.
            Request::MoreResults { route, load } if route.shelves().is_some() => {
                Event::MoreSections {
                    route,
                    load,
                    sections: Vec::new(),
                    done: true,
                }
            }
            Request::MoreResults { route, load } => Event::MoreResults {
                route,
                load,
                items: Vec::new(),
                done: true,
            },
            _ => return None,
        })
    }

    /// Every named part of the window on `screen` in `theme`, at `size`
    /// (role, name, place), after the demo has answered and the window
    /// settled; a song from a demo album playing. In Roboto, or with
    /// `own_font` in the look's own (Dynamic Background's Inter).
    fn parts_of(
        theme: crate::theme::Theme,
        screen: &str,
        size: egui::Vec2,
        own_font: bool,
    ) -> Vec<(String, String, egui::Rect)> {
        parts_at(theme, screen, size, own_font, 1.0)
    }

    /// [`parts_of`] on a screen of `pixels_per_point` (1.5 on the owner's
    /// Windows laptop, 2 on their Mac), where words may break at other
    /// places.
    fn parts_at(
        theme: crate::theme::Theme,
        screen: &str,
        size: egui::Vec2,
        own_font: bool,
        pixels_per_point: f32,
    ) -> Vec<(String, String, egui::Rect)> {
        let mut h = Harness::new();
        h.ctx.set_pixels_per_point(pixels_per_point);
        h.ctx.enable_accesskit();
        h.app.settings.theme = theme;
        h.app.script_fonts.set_face(if own_font {
            theme.face()
        } else {
            crate::theme::Face::Roboto
        });
        h.app.auth = Auth::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
        };
        let album = Route::Browse {
            id: "demo-album-Postcards".into(),
            params: None,
        };
        let tracks: Vec<Track> = crate::demo::page(&album, None)
            .sections
            .iter()
            .flat_map(|s| &s.items)
            .filter_map(|i| match i {
                Item::Track(t) => Some(t.clone()),
                _ => None,
            })
            .collect();
        h.act(Action::PlayTracks {
            tracks,
            start: 0,
            source: None,
        });
        h.ready();
        // As signing in does: Home (a window on Home asks for nothing more
        // by going there, and showed only a spinner here until 1.16.0), and
        // the Library, whose playlists the menu on the left lists.
        h.app.load(Route::Home);
        h.app.load(Route::Library);
        let route = match screen {
            "album" => album,
            "playlist" => Route::Browse {
                id: "demo-playlist-Road trip".into(),
                params: None,
            },
            "artist" => Route::Browse {
                id: "demo-artist-Mara Sol".into(),
                params: None,
            },
            "search" => Route::Search("mara".into()),
            "library" => Route::Library,
            "settings" => Route::Settings,
            _ => Route::Home,
        };
        h.act(Action::Navigate(route));
        if let Some(tab) = screen.strip_prefix("player-") {
            h.app.now_playing = true;
            h.app.np_tab = match tab {
                "lyrics" => NpTab::Lyrics,
                "related" => NpTab::Related,
                _ => NpTab::UpNext,
            };
        }
        let mut parts = Vec::new();
        for frame in 0..14 {
            for request in h.requests() {
                if let Some(event) = demo_answer(request) {
                    h.events.send(event).unwrap();
                }
            }
            h.frame();
            h.app.want_song_extras();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(frame as f64 * 0.1),
                ..Default::default()
            };
            let app = &h.app;
            let mut output = h.ctx.run_ui(input, |ui| {
                crate::theme::set(app.settings.theme);
                if crate::theme::dynamic() {
                    crate::dynamic::paint(app, ui);
                }
                views::show(app, ui);
            });
            output.textures_delta.clear();
            if let Some(update) = output.platform_output.accesskit_update {
                parts = update
                    .nodes
                    .into_iter()
                    .filter_map(|(_, node)| {
                        let b = node.bounds()?;
                        let name = node
                            .label()
                            .map(str::to_string)
                            .or_else(|| node.value().map(str::to_string))?;
                        let rect = egui::Rect::from_min_max(
                            egui::pos2(b.x0 as f32, b.y0 as f32),
                            egui::pos2(b.x1 as f32, b.y1 as f32),
                        );
                        Some((format!("{:?}", node.role()), name, rect))
                    })
                    .collect();
            }
            h.app.apply_actions();
        }
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
        parts
    }

    /// The bar for ticked songs stands on the window's middle line, as the
    /// player bar's song, whatever the menu does.
    #[test]
    fn selected_songs_are_centred_over_the_player() {
        use crate::theme::Theme;
        // The bar is 396 wide, and its × stands 20 from its left.
        let middle_of_bar = |w: &Window| w.find("Clear the ticks", 0).left() - 20.0 + 198.0;
        for look in [
            Theme::YouTubeMusic,
            Theme::Premium,
            Theme::DynamicBackground,
            Theme::AppleMusicRefine,
            Theme::GlassyBlur,
        ] {
            for mini in [false, true] {
                let mut w = Window::new(look);
                w.h.app.settings.mini_guide = mini;
                long_home(&mut w);
                w.h.play(&["a", "b"]);
                w.h.app.audio.set_status(|status| status.paused = true);
                w.h.app.selected = vec![song("b")];
                w.h.frame();
                w.settle();
                let bar = middle_of_bar(&w);
                assert!(
                    (bar - 640.0).abs() < 0.5,
                    "{look:?}, menu closed {mini}: the bar's middle is {bar}"
                );
            }
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// Settings saved by 1.17.0 to 1.18.0 hold the floating player bar's
    /// switch, which went in 1.18.1. They are read all the same: the
    /// switch is skipped, and everything else the listener chose is kept.
    #[test]
    fn settings_with_the_floating_bars_switch_are_still_read() {
        let chosen = Settings {
            volume: 0.25,
            shuffle: true,
            ..Settings::default()
        };
        let now = ron::to_string(&chosen).expect("settings are saved");
        // As 1.18.0 saved them: the switch among the rest.
        let then = now.replacen('(', "(floating_bar:false,", 1);
        assert!(then.contains("floating_bar:false"), "{then}");
        let read: Settings = ron::from_str(&then).expect("still read");
        assert_eq!(read.volume, 0.25);
        assert!(read.shuffle);
    }

    /// Motion ends. In every look, after the pointer has rested on a card
    /// and left it, the player page has opened and closed, and another
    /// page has been asked for, the window asks for no more frames within
    /// a second and a half (three as it opens: a new song's colours come
    /// in over a second and a half in the looks that show them): whatever
    /// moved has come to rest, and an idle window draws nothing. YouTube
    /// Music's own look takes none of YTFast's own motion; every other
    /// look does.
    #[test]
    fn motion_ends_and_an_idle_window_draws_nothing() {
        use crate::theme::Theme;

        /// A window drawn a frame at a time, a sixtieth of a second apart.
        struct Stage {
            h: Harness,
            time: f64,
            named: Vec<(String, egui::Rect)>,
        }

        impl Stage {
            /// One frame with these events: whether it asked for another
            /// within half a second.
            fn frame(&mut self, events: Vec<egui::Event>) -> bool {
                for request in self.h.requests() {
                    if let Some(event) = demo_answer(request) {
                        self.h.events.send(event).unwrap();
                    }
                }
                self.h.frame();
                self.time += 1.0 / 60.0;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 820.0),
                    )),
                    time: Some(self.time),
                    events,
                    ..Default::default()
                };
                let app = &self.h.app;
                let mut output = self.h.ctx.run_ui(input, |ui| {
                    crate::theme::set(app.settings.theme);
                    if crate::theme::dynamic() {
                        crate::dynamic::paint(app, ui);
                    }
                    views::show(app, ui);
                });
                output.textures_delta.clear();
                if let Some(update) = output.platform_output.accesskit_update {
                    self.named = update
                        .nodes
                        .into_iter()
                        .filter_map(|(_, node)| {
                            let b = node.bounds()?;
                            let rect = egui::Rect::from_min_max(
                                egui::pos2(b.x0 as f32, b.y0 as f32),
                                egui::pos2(b.x1 as f32, b.y1 as f32),
                            );
                            Some((node.label()?.to_string(), rect))
                        })
                        .collect();
                }
                self.h.app.apply_actions();
                output
                    .viewport_output
                    .values()
                    .any(|viewport| viewport.repaint_delay < Duration::from_millis(500))
            }

            /// Frames until the window asks for no more: how many (at
            /// most 90, a second and a half).
            fn rest(&mut self, what: &str) -> usize {
                self.rest_within(90, what)
            }

            fn rest_within(&mut self, most: usize, what: &str) -> usize {
                let mut frames = 0;
                while self.frame(Vec::new()) {
                    frames += 1;
                    assert!(
                        frames < most,
                        "{:?}: still drawing {most} frames after {what}: {:?}",
                        self.h.app.settings.theme,
                        self.h.ctx.repaint_causes()
                    );
                }
                frames
            }
        }

        for look in Theme::ALL {
            crate::theme::set(look);
            assert_eq!(crate::motion::on(), look != Theme::YouTubeMusic, "{look:?}");

            let mut h = Harness::new();
            h.ctx.enable_accesskit();
            h.app.settings.theme = look;
            h.app.auth = Auth::SignedIn {
                name: "Listener".into(),
                handle: None,
                photo: None,
            };
            let album = Route::Browse {
                id: "demo-album-Postcards".into(),
                params: None,
            };
            let tracks: Vec<Track> = crate::demo::page(&album, None)
                .sections
                .iter()
                .flat_map(|s| &s.items)
                .filter_map(|i| match i {
                    Item::Track(t) => Some(t.clone()),
                    _ => None,
                })
                .collect();
            h.act(Action::PlayTracks {
                tracks,
                start: 0,
                source: None,
            });
            h.ready();
            // Paused, as the player would say it is (a song that sounds
            // keeps some looks' backgrounds moving, by design).
            h.act(Action::TogglePause);
            h.app.audio.set_status(|status| status.paused = true);
            // As signing in does: Home, and the Library for the menu.
            h.app.load(Route::Home);
            h.app.load(Route::Library);
            let mut stage = Stage {
                h,
                time: 0.0,
                named: Vec::new(),
            };
            stage.rest_within(180, "the window opened");

            // The pointer on a card, then off it.
            let card = stage
                .named
                .iter()
                .filter(|(name, _)| name == "Night Ferries")
                .map(|(_, rect)| *rect)
                .max_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap_or_else(|| panic!("{look:?}: no card on Home"));
            stage.frame(vec![egui::Event::PointerMoved(card.center())]);
            stage.rest("the pointer came on a card");
            stage.frame(vec![egui::Event::PointerGone]);
            stage.rest("the pointer left the card");

            // The player page, open and closed.
            stage.h.act(Action::ToggleNowPlaying);
            let opening = stage.rest("the player page opened");
            assert!(opening >= 10, "{look:?}: the page opens over time");
            stage.h.act(Action::ToggleNowPlaying);
            stage.rest("the player page closed");

            // Another page.
            stage.h.act(Action::Navigate(Route::Explore));
            stage.rest("another page was asked for");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// Whether a part of Settings is the line under the looks, which says
    /// what the look worn is, or is Dynamic Background's own switch: it
    /// differs by design between the looks (and is as tall in each).
    fn says_which_look(name: &str) -> bool {
        use crate::theme::Theme;
        Theme::ALL
            .iter()
            .any(|look| name == format!("{}.", look.words().1))
            || name == "Moving background"
            || name == "This look"
            || name == "The song's colours drift slowly while it plays."
    }

    /// The parts by role, name and how many of the same came before
    /// (from the top left).
    fn keyed(
        mut parts: Vec<(String, String, egui::Rect)>,
    ) -> HashMap<(String, String, usize), egui::Rect> {
        parts.sort_by(|a, b| {
            (a.2.top(), a.2.left())
                .partial_cmp(&(b.2.top(), b.2.left()))
                .unwrap()
        });
        let mut seen: HashMap<(String, String), usize> = HashMap::new();
        parts
            .into_iter()
            .map(|(role, name, rect)| {
                let n = seen.entry((role.clone(), name.clone())).or_default();
                *n += 1;
                ((role, name, *n - 1), rect)
            })
            .collect()
    }

    /// The cover as the window draws it on the player page, in the owner's
    /// window: Dynamic Background's fills its side of the page (1.19.0 drew
    /// it at the theme's own 400, which stood small there), and Darky's
    /// keeps its theme's 400.
    #[test]
    fn dynamic_backgrounds_cover_fills_its_side_of_the_player_page() {
        use crate::theme::Theme;
        let cover = |theme, size| {
            let covers: Vec<egui::Rect> = parts_of(theme, "player-upnext", size, false)
                .into_iter()
                // The player bar's own button has the same name, and is 40.
                .filter(|(_, name, rect)| {
                    matches!(name.as_str(), "Play" | "Pause") && rect.width() > 100.0
                })
                .map(|(_, _, rect)| rect)
                .collect();
            assert_eq!(covers.len(), 1, "{theme:?}: {covers:?}");
            covers[0].size()
        };
        let owners = egui::vec2(1707.0, 1019.0);
        for (theme, size, side) in [
            (Theme::DynamicBackground, owners, 605.5),
            (Theme::DynamicBackground, egui::vec2(1280.0, 820.0), 408.0),
            (Theme::Darky, owners, 400.0),
        ] {
            let drawn = cover(theme, size);
            let off = (drawn - egui::Vec2::splat(side)).abs().max_elem();
            assert!(off < 0.1, "{theme:?} at {size:?}: {drawn:?}");
        }
    }

    /// Dynamic Background shares the browsing grid. Its player columns
    /// follow Better Lyrics and are measured separately.
    #[test]
    fn dynamic_background_preserves_youtube_music_browsing_positions() {
        use crate::theme::Theme;
        let screens = [
            "home", "album", "playlist", "artist", "search", "library", "settings",
        ];
        let mut wrong = Vec::new();
        for size in [
            egui::vec2(1280.0, 820.0),
            egui::vec2(1707.0, 1019.0),
            egui::vec2(1000.0, 700.0),
        ] {
            for screen in screens {
                let without_look_line = |parts: Vec<(String, String, egui::Rect)>| {
                    parts
                        .into_iter()
                        .filter(|part| !says_which_look(&part.1))
                        .collect()
                };
                let reference = keyed(without_look_line(parts_of(
                    Theme::YouTubeMusic,
                    screen,
                    size,
                    false,
                )));
                for theme in [Theme::DynamicBackground] {
                    let other = keyed(without_look_line(parts_of(theme, screen, size, false)));
                    for (key, a) in &reference {
                        // The play affordance on song cards is hover-only here.
                        // a_song_cards_play_button_is_each_looks tests it separately.
                        if screen == "home"
                            && key.0 == "Button"
                            && key.1.starts_with("Play ")
                            && reference.keys().any(|(_, title, _)| title == &key.1[5..])
                        {
                            continue;
                        }
                        let Some(b) = other.get(key) else {
                            wrong.push(format!("{size:?} {screen} {theme:?}: no {key:?}"));
                            continue;
                        };
                        let fits = (a.top() - b.top()).abs() <= 1.0
                            && (a.height() - b.height()).abs() <= 1.0
                            && (a.left() - b.left()).abs() <= 1.0
                            && (a.width() - b.width()).abs() <= 1.0;
                        if !fits {
                            wrong.push(format!(
                                "{size:?} {screen} {theme:?}: {key:?} at {a:?} in YouTube Music, {b:?} here"
                            ));
                        }
                    }
                    for key in other.keys() {
                        if !reference.contains_key(key) {
                            wrong.push(format!("{size:?} {screen} {theme:?}: only here: {key:?}"));
                        }
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} parts differ:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    /// Choosing Dynamic Background in Settings moves no setting, in its own
    /// font: Inter, on Roboto's lines, keeps every row as tall and where it
    /// was (its words are a little wider, so a paragraph may break at
    /// another word, but onto no more lines), on screens of every scale the
    /// owner uses. (A Mac's own words are checked in `views::settings`.)
    #[test]
    fn choosing_dynamic_background_moves_no_setting() {
        use crate::theme::Theme;
        for scale in [1.0, 1.5, 2.0] {
            for size in [
                egui::vec2(1280.0, 820.0),
                egui::vec2(1707.0, 1019.0),
                egui::vec2(1000.0, 700.0),
            ] {
                let at = |theme| {
                    let parts = parts_at(theme, "settings", size, true, scale);
                    keyed(
                        parts
                            .into_iter()
                            .filter(|part| part.0 != "TextRun" && !says_which_look(&part.1))
                            .collect(),
                    )
                };
                let (youtube, dynamic) = (at(Theme::YouTubeMusic), at(Theme::DynamicBackground));
                assert_eq!(youtube.len(), dynamic.len(), "{scale} {size:?}");
                for (key, a) in &youtube {
                    let b = dynamic
                        .get(key)
                        .unwrap_or_else(|| panic!("{scale} {size:?}: no {key:?}"));
                    assert!(
                        (a.top() - b.top()).abs() <= 1.0 && (a.height() - b.height()).abs() <= 1.0,
                        "{scale} {size:?} {key:?}: {a:?} in YouTube Music, {b:?} in Dynamic Background"
                    );
                }
            }
        }
    }

    /// Settings, touched up (the owner's word, 11 October 2026): the looks
    /// as three buttons, with what the look worn is under them, or Dynamic
    /// Background's own switch; no switch for the fast way (always tried
    /// first) or for autoplay (Up next has it).
    #[test]
    fn settings_shows_the_looks_as_buttons_and_fewer_switches() {
        use crate::theme::Theme;
        let mut w = Window::new(Theme::YouTubeMusic);
        w.h.act(Action::Navigate(Route::Settings));
        w.settle();
        assert!(w.shows("YouTube Music"));
        // The four native Better Lyrics layouts.
        for name in ["Apple Music Refine", "Glassy Blur"] {
            assert!(w.shows(name), "{name}");
        }
        assert!(w.shows("Darky"));
        assert!(!w.shows("Premium"));
        assert!(w.shows("Dynamic Background"));
        assert!(w.says("YouTube Music's own look."));
        assert!(!w.shows("Moving background"));
        // Each tab its own settings; two switches that nobody needs in none.
        for (tab, setting) in [
            ("Playback", "Songs instead of music videos"),
            ("Sound", "Even out loudness"),
            ("Menus", "Show Play next"),
            ("System", "Keep playing when closed"),
            ("Your account", "Forget"),
        ] {
            assert!(!w.shows(setting), "{setting} before {tab}");
            w.press_named(tab);
            assert!(w.shows(setting), "{tab}");
            assert!(!w.shows("Start songs the fast way"));
            assert!(!w.shows("Keep playing when the queue ends"));
        }
        w.press_named("Appearance");
        let dynamic = w.find("Glassy Blur", 0);
        w.click(dynamic.center());
        w.settle();
        assert_eq!(w.h.app.settings.theme, Theme::GlassyBlur);
        assert!(w.shows("Moving background"));
        crate::theme::set(Theme::YouTubeMusic);
    }

    #[test]
    fn upgraded_catalog_styles_migrate_to_their_native_layout() {
        for id in ["lucid", "spotifont", "wolfthee-theme-bytm"] {
            let mut settings = Settings {
                catalog_style: Some(id.to_owned()),
                ..Settings::default()
            }
            .loaded();
            assert_eq!(settings.theme.store_id(), Some(id));
            assert!(settings.catalog_style.is_none());
            let saved = serde_json::to_string(settings.for_saving()).unwrap();
            assert_eq!(
                serde_json::from_str::<Settings>(&saved)
                    .unwrap()
                    .loaded()
                    .theme,
                settings.theme
            );
        }
    }

    #[test]
    fn catalog_switching_preserves_a_local_import() {
        use crate::theme::Theme;
        let mut w = Window::new(Theme::YouTubeMusic);
        let local = crate::import_theme::parse(":root { --accent: #80ccff; }").unwrap();
        w.h.act(Action::ImportStyle(local));
        w.h.act(Action::CatalogStyle("cadence"));
        assert!(!w.h.app.settings.use_import);
        assert_eq!(w.h.app.settings.imported_style, Some(local));
        let saved = serde_json::to_string(w.h.app.settings.for_saving()).unwrap();
        let restored = serde_json::from_str::<Settings>(&saved).unwrap().loaded();
        assert_eq!(restored.catalog_style.as_deref(), Some("cadence"));
        w.h.act(Action::SetTheme(Theme::Darky));
        assert_eq!(w.h.app.settings.catalog_style, None);
        w.h.act(Action::UseImport(true));
        assert!(w.h.app.settings.use_import);
        assert_eq!(w.h.app.settings.theme, Theme::Darky);
    }

    #[test]
    fn paste_apply_and_disable_an_import_without_changing_the_base_theme() {
        use crate::theme::Theme;
        let mut w = Window::new(Theme::YouTubeMusic);
        w.h.act(Action::Navigate(Route::Settings));
        w.settle();
        let button = w.find("Import theme", 0);
        w.click(button.center());
        w.settle();
        w.frame(vec![egui::Event::Paste(
            ":root {--accent:#80ccff;--blyrics-font-size:3rem;}".into(),
        )]);
        w.settle();
        w.wheel(egui::pos2(640.0, 400.0), -600.0);
        w.settle();
        let apply = w.find("Apply style", 0);
        w.click(apply.center());
        w.settle();
        assert!(w.h.app.settings.use_import);
        assert_eq!(w.h.app.settings.imported_style.unwrap().size, Some(30));
        let toggle = w.find("Use imported style", 0);
        w.click(toggle.center());
        w.settle();
        assert!(!w.h.app.settings.use_import);
        assert_eq!(w.h.app.settings.theme, Theme::YouTubeMusic);
        assert!(w.h.app.settings.imported_style.is_some());
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// Settings' Sound, in each look: the crossfade's slider set by a
    /// click along it; the equalizer turned on, its presets chosen from
    /// their menu, and each of its ten bands a slider named for screen
    /// readers.
    #[test]
    fn settings_sets_the_crossfade_and_the_equalizer() {
        use crate::theme::Theme;
        for theme in Theme::ALL {
            let mut w = Window::new(theme);
            w.h.act(Action::Navigate(Route::Settings));
            w.settle();
            w.press_named("Sound");
            assert!(!w.shows("60 Hz"), "{theme:?}: the bands only once on");
            let crossfade = w.find("Crossfade", 0);
            w.click(crossfade.center());
            assert_eq!(w.h.app.settings.crossfade, 6, "{theme:?}");
            w.click(crossfade.left_center() + egui::vec2(1.0, 0.0));
            assert_eq!(w.h.app.settings.crossfade, 0, "{theme:?}: off");

            let switch = w.find("Equalizer", 0);
            w.click(switch.center());
            w.settle();
            assert!(w.h.app.settings.equalizer.on, "{theme:?}");
            for name in [
                "60 Hz", "170 Hz", "310 Hz", "600 Hz", "1 kHz", "3 kHz", "6 kHz", "12 kHz",
                "14 kHz", "16 kHz",
            ] {
                assert!(w.shows(name), "{theme:?}: {name}");
            }
            let preset = w.find("Flat", 0);
            w.click(preset.center());
            w.settle();
            let bass = w.find("Bass Booster", 0);
            w.click(bass.center());
            w.settle();
            let wanted = ytfast_core::eq::PRESETS
                .iter()
                .find(|p| p.name == "Bass Booster")
                .unwrap();
            assert_eq!(w.h.app.settings.equalizer.bands_db, wanted.bands_db);
            assert!(w.shows("Bass Booster"), "{theme:?}: the preset's name");

            let band = w.find("60 Hz", 0);
            w.click(band.center_top() + egui::vec2(0.0, 1.0));
            assert_eq!(w.h.app.settings.equalizer.bands_db[0], 12.0, "{theme:?}");
            assert!(w.shows("Custom"), "{theme:?}: no preset fits now");
        }
        crate::theme::set(Theme::YouTubeMusic);
    }

    /// A fan's video has only its still: the player page asks for its
    /// whole frame (`hq720.jpg`, the row's still being often its middle,
    /// zoomed) and, when the video has none, takes the still its row gave.
    #[test]
    fn the_player_page_shows_a_videos_whole_frame_or_its_rows_still() {
        let mut h = Harness::new();
        h.app.auth = Auth::SignedIn {
            name: "Listener".into(),
            handle: None,
            photo: None,
        };
        let still = "https://i.ytimg.com/vi/fanvideo01/sddefault.jpg?sqp=zoomed";
        let whole = "https://i.ytimg.com/vi/fanvideo01/hq720.jpg";
        let mut track = song("fanvideo01");
        track.thumbnail = Some(ytfast_core::read::Thumb {
            url: still.into(),
            width: 400,
            height: 225,
        });
        h.act(Action::PlayTracks {
            tracks: vec![track],
            start: 0,
            source: None,
        });
        h.ready();
        h.app.now_playing = true;
        let asked = |h: &mut Harness| -> Vec<String> {
            let app = &h.app;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 820.0),
                )),
                ..Default::default()
            };
            let mut output = h.ctx.run_ui(input, |ui| views::show(app, ui));
            output.textures_delta.clear();
            h.requests()
                .into_iter()
                .filter_map(|request| match request {
                    Request::Image(url) => Some(url),
                    _ => None,
                })
                .collect()
        };
        let first = asked(&mut h);
        assert!(first.iter().any(|url| url == whole), "{first:?}");
        assert!(!first.iter().any(|url| url == still), "{first:?}");
        // This video has no such frame.
        h.answer(Event::Image(whole.into(), None));
        let then = asked(&mut h);
        assert!(then.iter().any(|url| url == still), "{then:?}");
        assert!(!then.iter().any(|url| url == whole), "{then:?}");
    }

    #[test]
    fn pages_kept_are_limited_but_the_sidebars_stay() {
        let mut h = Harness::new();
        for route in [Route::Home, Route::Library, Route::Liked] {
            h.app.load(route);
        }
        for n in 0..(MAX_PAGES + 10) {
            h.app.load(Route::browse(format!("VLtest{n}"), None));
        }
        assert!(h.app.pages.len() <= MAX_PAGES);
        for route in [Route::Home, Route::Library, Route::Liked] {
            assert!(h.app.pages.contains_key(&route), "{route:?} kept");
        }
    }

    /// Apple Music Refine puts the menu, the player bar and what they hold
    /// where YouTube Music does, at every window's size: no capsule, no
    /// floating bar, no small entries. Its own: the search box on the page's
    /// middle line between the arrows and the account, and the player bar's
    /// song on the bar's.
    #[test]
    fn refine_joins_its_bars_to_the_window() {
        use crate::theme::Theme;
        for size in [
            egui::vec2(1707.0, 1019.0),
            egui::vec2(1280.0, 820.0),
            egui::vec2(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1]),
        ] {
            let at = |look| keyed(parts_of(look, "home", size, false));
            let (youtube, refine) = (at(Theme::YouTubeMusic), at(Theme::AppleMusicRefine));
            // In the window, the leftmost, and for the player bar's own in
            // its bar: a shelf has a Previous and a Next too.
            let find = |parts: &HashMap<(String, String, usize), egui::Rect>,
                        role: &str,
                        name: &str| {
                let in_bar = matches!(
                    name,
                    "Previous" | "Pause" | "Next" | "Position in the song" | "Open the player page"
                );
                let from = if in_bar { size.y - 90.0 } else { 0.0 };
                parts
                    .iter()
                    .filter(|((r, n, _), at)| {
                        r == role && n == name && (from..=size.y).contains(&at.center().y)
                    })
                    .map(|(_, at)| *at)
                    .min_by(|a, b| a.left().total_cmp(&b.left()))
                    .unwrap_or_else(|| panic!("{size:?}: missing {name}"))
            };
            for (role, name) in [
                ("Button", "Menu"),
                ("Button", "Explore"),
                ("Button", "Library"),
                ("Button", "New playlist"),
                ("Button", "Liked Music"),
                ("Button", "Previous"),
                ("Button", "Pause"),
                ("Button", "Next"),
                ("Button", "Open the player page"),
                ("Slider", "Position in the song"),
            ] {
                let (a, b) = (find(&youtube, role, name), find(&refine, role, name));
                assert!(
                    (a.min - b.min).length() <= 1.0 && (a.max - b.max).length() <= 1.0,
                    "{size:?} {name}: {a:?} in YouTube Music, {b:?} here"
                );
            }
            // The song's line runs the window's width.
            let line = find(&refine, "Slider", "Position in the song");
            assert_eq!((line.left(), line.right()), (0.0, size.x), "{size:?}");
            // The search box between the arrows and the account.
            let (forward, account) = (
                find(&refine, "Button", "Forward"),
                find(&refine, "Button", "Account"),
            );
            assert!(forward.right() < account.left(), "{size:?}");
        }
    }
}
