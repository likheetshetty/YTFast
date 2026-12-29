//! Everything that waits on the network or on yt-dlp runs here, on a tokio
//! runtime of its own, so the window never waits. The window sends
//! [`Request`]s and reads [`Event`]s each frame.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

use tokio::sync::{Mutex, OnceCell, RwLock, Semaphore, watch};
use ytfast_core::cookies::CookieJar;
use ytfast_core::direct::Direct;
use ytfast_core::helpers::{self, Progress};
use ytfast_core::innertube::{ApiError, Renewer, Renewing, Session};
use ytfast_core::invite::{InviteLink, InviteToken};
use ytfast_core::library::{LibraryTab, PlaylistOrder, Privacy, VotePermission};
use ytfast_core::net;
use ytfast_core::prepare::{PrepareError, Prepared, Preparer};
use ytfast_core::read::{
    Continuation, Item, Page, PlayerInfo, Rating, Section, Shape, SongDetails, Track, VideoPair,
};
use ytfast_core::solver::{self, Solver};
use ytfast_core::stream::SongData;
use ytfast_core::ytdlp::{Browser, YtDlp};

use crate::opening::{self, Opening, Seen};
use crate::{colors, demo};

/// A page the window can show.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    Explore,
    /// Saved playlists (the Library's Playlists).
    Library,
    /// The Library's front page: everything, most recently used first.
    LibraryRecent,
    Liked,
    /// Any other page: an album, playlist, artist, mood.
    Browse {
        id: String,
        params: Option<String>,
    },
    Search(String),
    /// Search results of one kind only: the query, and what YouTube's
    /// filter button for that kind sends (its `params`).
    SearchOnly(String, String),
    /// The library's other tabs.
    LibrarySongs,
    LibraryAlbums,
    LibraryArtists,
    LibraryProfiles,
    LibraryPodcasts,
    History,
    /// YTFast's own settings (not loaded from YouTube).
    Settings,
    /// YTFast's own recommendations ([`ytfast_core::radar`]): made from
    /// YouTube's radios and pages once a day ([`Request::Radar`]), not
    /// loaded as a page.
    Radar,
    /// The listener's own numbers ([`ytfast_core::stats`]), from Radar's
    /// record (not loaded from YouTube).
    Stats,
}

impl Route {
    /// Pages that are not loaded from YouTube.
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Settings | Self::Stats)
    }

    /// A page of shelves that YouTube Music loads more of as its end
    /// comes into view (Home, Explore, a mood's Home): its browse ID and
    /// `params`.
    pub fn shelves(&self) -> Option<(&str, Option<&str>)> {
        match self {
            Self::Home => Some(("FEmusic_home", None)),
            Self::Explore => Some(("FEmusic_explore", None)),
            Self::Browse { id, params } if id.starts_with("FEmusic") => {
                Some((id.as_str(), params.as_deref()))
            }
            _ => None,
        }
    }

    /// A page whose next part is loaded as its end comes into view
    /// ([`Request::MoreResults`]): a page of shelves, or a search of one
    /// kind.
    pub fn loads_more(&self) -> bool {
        matches!(self, Self::SearchOnly(..)) || self.shelves().is_some()
    }

    /// The playlist a page lists (its ID without `VL`; Liked Music's is
    /// `LM`), for more songs when its songs run out.
    pub fn playlist(&self) -> Option<String> {
        match self {
            Self::Liked => Some("LM".into()),
            Self::Browse { id, .. } => id.strip_prefix("VL").map(str::to_string),
            _ => None,
        }
    }

    /// The route for a page ID. Liked Music has a route of its own, so it
    /// is one page however it is reached.
    pub fn browse(id: String, params: Option<String>) -> Self {
        if id == "VLLM" && params.is_none() {
            Self::Liked
        } else {
            Self::Browse { id, params }
        }
    }

    /// The Library's pages, the front page first.
    pub const LIBRARY: [Route; 7] = [
        Route::LibraryRecent,
        Route::Library,
        Route::LibrarySongs,
        Route::LibraryAlbums,
        Route::LibraryArtists,
        Route::LibraryProfiles,
        Route::LibraryPodcasts,
    ];

    /// The Library's tab this page is, if it is one (each has a sort
    /// button of its own).
    pub fn library_tab(&self) -> Option<LibraryTab> {
        match self {
            Self::Library => Some(LibraryTab::Playlists),
            Self::LibraryRecent => Some(LibraryTab::Recent),
            Self::LibrarySongs => Some(LibraryTab::Songs),
            Self::LibraryAlbums => Some(LibraryTab::Albums),
            Self::LibraryArtists => Some(LibraryTab::Artists),
            Self::LibraryProfiles => Some(LibraryTab::Profiles),
            Self::LibraryPodcasts => Some(LibraryTab::Podcasts),
            _ => None,
        }
    }
}

pub enum Request {
    SignIn(Browser),
    /// Forget the sign-in (the browser keeps its own), after sending
    /// `last_report` (how long the song playing was listened to) with it.
    SignOut {
        last_report: Option<String>,
    },
    /// A page; `load` numbers this loading of it, given back with the
    /// answer and the rest of a long list, so an older one is known. A
    /// Library tab comes in `order` (its sort button's `params`) when one
    /// was chosen.
    Page {
        route: Route,
        load: u64,
        order: Option<String>,
    },
    /// Get a song ready. With `play`, the window gets [`Event::Prepared`];
    /// without, the song is made ready ahead of time, and the window gets
    /// [`Event::ReadyAhead`] once it is.
    Prepare {
        entry: u64,
        video_id: String,
        play: bool,
    },
    /// Make Radar: ask YouTube for what it chooses from (at most ten
    /// requests, one at a time), and choose, by `listening`. `build` is
    /// given back with the answer ([`Event::Radar`]), so a late one is
    /// known.
    Radar {
        build: u64,
        listening: Box<ytfast_core::radar::Listening>,
    },
    /// This computer's record and the others' ([`crate::records`]).
    Records {
        computer: String,
        ask: crate::records::Ask,
    },
    /// This computer's record as YTFast quits: told on `done` once written.
    LastRecord {
        computer: String,
        record: Box<ytfast_core::radar::Listening>,
        done: mpsc::Sender<()>,
    },
    /// Puts these songs in Radar's playlist in place of those there, or
    /// makes it ([`Event::RadarPlaylist`]).
    RadarPlaylist {
        playlist_id: Option<String>,
        /// It is known by its name alone: it may be another of the
        /// listener's own.
        named: bool,
        songs: Vec<String>,
    },
    /// A song's genre, from Musixmatch (one request), for Radar
    /// ([`Event::Genre`]).
    Genre(Track),
    /// The genres of songs played before YTFast asked for genres, one at a
    /// time, a second and a half apart.
    Genres(Vec<Track>),
    /// The radio of a song played in Radar's station (one request), for
    /// the station `station` ([`Event::StationRadio`]).
    StationRadio {
        station: u64,
        video_id: String,
    },
    /// What plays after a song (its playlist, or a radio). `queue` is the
    /// queue it is asked for ([`crate::queue::Queue::generation`]), given
    /// back with the answer.
    UpNext {
        video_id: String,
        playlist_id: Option<String>,
        queue: u64,
    },
    /// A radio tuned by one of its chips ("Popular", "Deep cuts"...): its
    /// list from the song playing. `queue` and `ticket` are given back
    /// with the answer, so a late one is known.
    TuneRadio {
        video_id: String,
        playlist_id: String,
        params: Option<String>,
        queue: u64,
        ticket: u64,
    },
    /// The songs of a playlist or album, to play it (or queue it).
    /// `ticket` is given back with the answer, so a late one is known.
    PlaylistQueue {
        playlist_id: String,
        mode: crate::app::QueueMode,
        ticket: u64,
    },
    /// Suggestions for what is being typed in the search box.
    Suggest(String),
    /// The next part of a page whose end has come into view
    /// ([`Route::loads_more`]), for the `load` that showed it: a search of
    /// one kind's next results ([`Event::MoreResults`]), or a page of
    /// shelves' next shelves ([`Event::MoreSections`]).
    MoreResults {
        route: Route,
        load: u64,
    },
    /// Find a song's audio ahead of time (it was pointed at, or is the
    /// top search result), so it starts at once if played.
    Warm(String),
    /// The picture of a video playing in the video mode (its sound plays
    /// already), for a queue entry: found the fast way, and downloaded.
    Video {
        entry: u64,
        video_id: String,
    },
    /// A song's lyrics (time-synced when they can be found).
    Lyrics {
        video_id: String,
        title: String,
        artist: String,
        album: Option<String>,
        duration: Option<f64>,
    },
    /// A song's lyrics in English and in Latin letters: its lines, and the
    /// song on Musixmatch (for people's translation) when known.
    Translate {
        video_id: String,
        lines: Vec<String>,
        musixmatch: Option<ytfast_core::musixmatch::Song>,
    },
    /// Songs and artists related to a song.
    Related(String),
    /// A song started playing: read what the account thinks of it.
    Details(String),
    /// The song of a music video that is about to play
    /// ([`Event::SongOf`]): from the video's own details, one request, kept
    /// with them.
    SongOf(String),
    /// Whether songs take the place of their music videos (Settings, "Songs
    /// instead of music videos"): for every list asked for from now on.
    /// Nothing answers.
    SongsFirst(bool),
    /// A song's credits ("View song credits"), from their page.
    Credits(String),
    /// The people who make a playlist together, by what its header gives to
    /// ask for them (`read::Shared::panel`): asked when they show.
    Collaborators {
        playlist_id: String,
        panel: String,
    },
    /// Shares one of the account's own playlists with other people, or
    /// ends that ([`Event::Shared`]).
    Share {
        playlist_id: String,
        change: ShareChange,
    },
    /// Joins someone's playlist by its invite link ([`Event::Joined`]).
    Join {
        playlist_id: String,
        invite: InviteToken,
    },
    /// A change to the account: likes, playlists, the library.
    Edit(Edit),
    /// A History report (see `playreport`).
    Report(String),
    /// The last History report as the window closes: told on `done` once
    /// it has gone.
    LastReport(String, mpsc::Sender<()>),
    /// What the window shows, kept for the next start ([`Opening`]).
    KeepSeen(Box<Seen>),
    /// The covers of these pictures ([`opening::pictures`]), kept for the
    /// next start: once they have come (`done` is `None`), or at once, as
    /// YTFast ends, told on `done`.
    KeepCovers {
        pictures: Vec<String>,
        done: Option<mpsc::Sender<()>>,
    },
    /// A picture, by address.
    Image(String),
    /// The playing song's cover made into a Better Lyrics look's background
    /// (`better_lyrics::Recipe`): decoded small, blurred and toned here, off
    /// the window's thread.
    Backdrop {
        url: String,
        look: crate::theme::Theme,
        recipe: crate::better_lyrics::Recipe,
    },
}

/// A cover, decoded, with the colours the look takes from it.
pub struct Picture {
    pub image: egui::ColorImage,
    pub summary: colors::Summary,
    /// The cover at 24 × 24 (about 2 KB), from which the Dynamic Background
    /// theme makes the background behind the whole window
    /// (`dynamic::wash`).
    pub soft: egui::ColorImage,
}

impl Picture {
    pub(crate) fn new(image: egui::ColorImage) -> Self {
        Self {
            summary: colors::summarize(&image),
            soft: colors::shrink(&image, crate::dynamic::SOFT),
            image,
        }
    }
}

/// A change of a playlist form's Collaborate tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareChange {
    /// Other people may join, by a new invite link. `unlist`: a private
    /// playlist, which YouTube does not share, is made Unlisted first.
    /// `settling`: it was made, or left Private, a moment ago, and YouTube
    /// may refuse for some seconds yet ([`INVITE_TRIES`]).
    Invite { unlist: bool, settling: bool },
    /// Everyone who joined is taken out; their songs stay.
    Stop,
    /// The invite links end; those who joined stay.
    CloseInvites,
}

impl Edit {
    /// What the change is to: a song, a playlist or a channel (a
    /// playlist's voting and one song's vote apart from its other changes).
    pub fn item(&self) -> std::borrow::Cow<'_, str> {
        let item = match self {
            Self::Voting { playlist_id, .. } => return format!("voting {playlist_id}").into(),
            Self::KeepOrder { playlist_id, .. } => return format!("order {playlist_id}").into(),
            Self::Feedback {
                change: Change::Vote {
                    playlist_id, row, ..
                },
                ..
            } => return format!("vote {playlist_id} {row}").into(),
            Self::Rate { video_id, .. } => video_id,
            Self::AddToPlaylist { playlist_id, .. }
            | Self::RemoveFromPlaylist { playlist_id, .. }
            | Self::RenamePlaylist { playlist_id, .. }
            | Self::DeletePlaylist { playlist_id }
            | Self::Save { playlist_id, .. } => playlist_id,
            Self::CreatePlaylist { title, .. } => title,
            Self::Subscribe { channel_id, .. } => channel_id,
            Self::ForgetSearch { token, .. } | Self::Feedback { token, .. } => token,
        };
        item.into()
    }
}

/// A change to the account.
#[derive(Clone, Debug)]
pub enum Edit {
    Rate {
        video_id: String,
        like: crate::app::LikeState,
    },
    /// Songs added to a playlist, and every song of `source` (an album's
    /// or playlist's "Save to playlist").
    AddToPlaylist {
        playlist_id: String,
        video_ids: Vec<String>,
        source: Option<String>,
        /// Someone else's playlist, joined: a refusal says that the account
        /// is no longer in it, not that the sign-in ended.
        theirs: bool,
    },
    /// Songs taken out of a playlist: each its song ID and its row's own
    /// (`set_video_id`).
    RemoveFromPlaylist {
        playlist_id: String,
        songs: Vec<(String, String)>,
        /// As for adding songs.
        theirs: bool,
    },
    CreatePlaylist {
        title: String,
        description: String,
        privacy: Privacy,
        video_ids: Vec<String>,
        source: Option<String>,
        /// Shared once made ([`Event::MadeToShare`]).
        collaborate: bool,
    },
    RenamePlaylist {
        playlist_id: String,
        name: String,
        description: String,
        privacy: Privacy,
    },
    /// Who may vote for the songs of one of the account's own playlists.
    Voting {
        playlist_id: String,
        voting: VotePermission,
    },
    /// One of the account's own playlists kept in this order, for everyone.
    KeepOrder {
        playlist_id: String,
        order: PlaylistOrder,
    },
    DeletePlaylist {
        playlist_id: String,
    },
    /// Save an album or playlist to the library, or remove it.
    Save {
        playlist_id: String,
        save: bool,
    },
    Subscribe {
        channel_id: String,
        subscribe: bool,
    },
    /// Remove a past search from the account's search history.
    ForgetSearch {
        words: String,
        token: String,
    },
    /// One of the tokens a menu carries ([`ytfast_core::read::Menu`]), sent
    /// as it is; `change` says what it does.
    Feedback {
        token: String,
        change: Change,
    },
}

/// What a menu's token does to the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Pins a song, album, playlist or artist (`key`: its ID) to Listen
    /// again, or unpins it.
    Pin { key: String, pin: bool },
    /// Saves a song to the library, or removes it.
    SaveSong { video_id: String, save: bool },
    /// Takes a song or card (`key`) off a page: History's "Remove from
    /// history", Home's "Not interested" and "Don't recommend artist".
    Hide { route: Route, key: String },
    /// Votes for a song of a playlist (`row`: its `set_video_id`), or takes
    /// the vote back.
    Vote {
        playlist_id: String,
        row: String,
        to: ytfast_core::read::Vote,
    },
}

/// A song ready to play.
pub struct Ready {
    /// The audio, still arriving while it plays.
    pub data: Arc<SongData>,
    pub gain: f32,
    pub info: PlayerInfo,
    pub format: String,
    pub premium: bool,
    pub length: Option<f64>,
    /// How long finding the audio took, and its first part then.
    pub find_time: std::time::Duration,
    pub start_time: std::time::Duration,
    /// Found the website's way (not through yt-dlp).
    pub direct: bool,
}

#[derive(Clone, Debug)]
pub struct Failure {
    pub message: String,
    /// Only this song is affected (removed, not available here); the
    /// window can move on to the next one. Otherwise (signed out, no
    /// network) moving on would fail the same way, so it stops.
    pub song_only: bool,
}

pub enum Event {
    /// A line about what signing in is doing.
    Progress(String),
    /// The same, while signing in waits for a helper program to download:
    /// it can take a minute.
    Installing(String),
    SignedIn {
        name: String,
        /// "@handle", and the account's photo's address.
        handle: Option<String>,
        photo: Option<String>,
        /// Which account it is ([`account_id`]).
        id: Option<String>,
    },
    SignInFailed(String),
    /// YouTube treated a request as signed out.
    SignedOut,
    /// A page, for the `load` that asked for it ([`Request::Page`]).
    Page(Route, u64, Result<Page, String>),
    /// The song to play is ready ([`Request::Prepare`] with `play`), as
    /// `video_id`, or could not be made ready.
    Prepared {
        entry: u64,
        video_id: String,
        result: Result<Ready, Failure>,
    },
    /// A song made ready ahead ([`Request::Prepare`] without `play`), as
    /// `video_id`: the player can take it, to follow the song playing with
    /// nothing between them. Only when it is ready; a song that could not
    /// be made ready is tried again when it plays.
    ReadyAhead {
        entry: u64,
        video_id: String,
        ready: Ready,
    },
    /// Radar, made for the `build` that asked ([`Request::Radar`]).
    Radar {
        build: u64,
        result: Result<ytfast_core::radar::Radar, String>,
    },
    Records(crate::records::Told),
    /// Radar's playlist holds the songs sent: its ID.
    RadarPlaylist(Result<String, String>),
    /// A song's genre ([`Request::Genre`]): `None` when Musixmatch has
    /// none. Not `settled` when it could not be asked (Musixmatch resting,
    /// the network): it may be asked again later.
    Genre {
        video_id: String,
        genre: Option<String>,
        settled: bool,
    },
    /// The radio of a song played in Radar's station
    /// ([`Request::StationRadio`]).
    StationRadio {
        station: u64,
        video_id: String,
        result: Result<Vec<Track>, String>,
    },
    UpNext {
        video_id: String,
        playlist_id: Option<String>,
        queue: u64,
        /// The songs, and what they play from ("Playing from").
        result: Result<(Vec<Track>, Option<String>), String>,
    },
    /// A radio's chips, which came with its Up next (`queue` as asked).
    QueueChips {
        queue: u64,
        chips: Vec<ytfast_core::read::QueueChip>,
    },
    /// A radio tuned by a chip: its songs from the song playing.
    RadioTuned {
        queue: u64,
        ticket: u64,
        playlist_id: String,
        result: Result<Vec<Track>, String>,
    },
    PlaylistQueue {
        playlist_id: String,
        mode: crate::app::QueueMode,
        ticket: u64,
        result: Result<Vec<Track>, String>,
    },
    Suggestions(String, ytfast_core::read::Suggestions),
    /// More songs of a long list already shown (a playlist, Liked
    /// Music), loaded after its first ones.
    MoreRows {
        route: Route,
        load: u64,
        tracks: Vec<Track>,
    },
    /// The next results of a search of one kind ([`Request::MoreResults`]);
    /// `done` when there are no more after them.
    MoreResults {
        route: Route,
        load: u64,
        items: Vec<Item>,
        done: bool,
    },
    /// The next shelves of a page of shelves (Home's, [`Request::MoreResults`]);
    /// `done` when there are no more after them.
    MoreSections {
        route: Route,
        load: u64,
        sections: Vec<Section>,
        done: bool,
    },
    Image(String, Option<Picture>),
    /// A video's picture stream for an entry ([`Request::Video`]), still
    /// arriving; `None` is the demo's stand-in.
    Video {
        entry: u64,
        result: Result<Option<Arc<SongData>>, String>,
    },
    /// What a song's video is, as its details say ([`Request::Details`]):
    /// itself for a video, its music video for a song (with YouTube's map
    /// of the song in it), `None` when it has none; an error when the
    /// details did not load.
    SongVideo(String, Result<Option<VideoPair>, String>),
    /// The song of a music video ([`Request::SongOf`], or found in its
    /// details as it played), the video its pair; `None` when YouTube pairs
    /// it with none; an error when that did not load.
    SongOf(String, Result<Option<Track>, String>),
    /// The songs of an album whose page came with music videos: each
    /// video's ID and its song's row, for the `load` that showed the page.
    AlbumSongs {
        route: Route,
        load: u64,
        songs: Vec<(String, Track)>,
    },
    /// A song (or a video) whose details say that it is explicit.
    Explicit(String),
    /// What a playing song's menu offers (pin, the library, credits), from
    /// its details: for the player's menu, when the song came without it.
    SongMenu(String, Box<ytfast_core::read::Menu>),
    /// A song's credits, from their page (`Request::Credits`).
    Credits(String, Result<ytfast_core::read::Credits, String>),
    /// Who makes a playlist ([`Request::Collaborators`]); `None` when
    /// YouTube's answer could not be read.
    Collaborators {
        playlist_id: String,
        result: Result<Option<ytfast_core::read::Collaboration>, String>,
    },
    /// A playlist about to be shared left Private: true whatever becomes of
    /// its invite link.
    Unlisted(String),
    /// A playlist's sharing changed ([`Request::Share`]), with its new
    /// invite link when there is one.
    Shared {
        playlist_id: String,
        change: ShareChange,
        result: Result<Option<InviteLink>, String>,
    },
    /// A playlist made with Collaborate on is there, to be shared.
    MadeToShare {
        playlist_id: String,
        title: String,
    },
    /// The account joined a playlist ([`Request::Join`]), or why not.
    Joined {
        playlist_id: String,
        result: Result<(), String>,
    },
    /// A picture not fetched, because it was no longer wanted (it scrolled
    /// past): it is asked for again when it next shows.
    ImageSkipped(String),
    /// A Better Lyrics look's background ([`Request::Backdrop`]); `None`
    /// when the cover did not load.
    Backdrop {
        url: String,
        look: crate::theme::Theme,
        image: Option<egui::ColorImage>,
    },
    Lyrics(String, Option<crate::lyrics::Lyrics>),
    /// A song's lyrics again, put in time by listening to it.
    LyricsHeard(String, crate::lyrics::Lyrics),
    /// A song's lyrics translated ([`Request::Translate`]).
    Translated(String, Result<ytfast_core::translate::Translated, String>),
    Related(String, Result<Page, String>),
    /// What the account thinks of a song, as YouTube says.
    Liked(String, crate::app::LikeState),
    /// A change to the account failed; the app undoes what it showed.
    EditFailed(Edit, String),
    /// A change to the account went through.
    Edited(Edit),
}

/// The window's end of the backend.
pub struct Backend {
    requests: tokio::sync::mpsc::UnboundedSender<Request>,
    events: mpsc::Receiver<Event>,
    /// The private folder holding this run's copy of the YouTube cookies.
    session_dir: PathBuf,
    /// Held while this run is open, so another run leaves the folder be
    /// (see [`still_open`]).
    session_lock: Option<std::fs::File>,
}

impl Backend {
    /// Starts the backend thread. `wake` asks the window to redraw.
    pub fn start(wake: impl Fn() + Send + Sync + 'static, demo: bool) -> std::io::Result<Self> {
        let folders = Folders::new(demo)?;
        let session_dir = folders.session.clone();
        let session_lock = lock_session(&session_dir);
        let (requests, receiver) = tokio::sync::mpsc::unbounded_channel();
        let (sender, events) = mpsc::channel();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        std::thread::Builder::new()
            .name("ytfast-backend".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .expect("the backend runtime starts");
                runtime.block_on(serve(receiver, sender, wake, folders, demo));
            })?;
        Ok(Self {
            requests,
            events,
            session_dir,
            session_lock,
        })
    }

    pub fn send(&self, request: Request) {
        let _ = self.requests.send(request);
    }

    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Sends the last listening report and waits until it has gone (two
    /// seconds at most): the backend stops with the window.
    pub fn report_before_closing(&self, url: String) {
        let (done, gone) = mpsc::channel();
        self.send(Request::LastReport(url, done));
        let _ = gone.recv_timeout(std::time::Duration::from_secs(2));
    }

    /// Writes this computer's record for the others, and waits until it is
    /// there (three seconds at most: the next start writes it else).
    pub fn records_before_closing(&self, computer: String, record: ytfast_core::radar::Listening) {
        let (done, gone) = mpsc::channel();
        let record = Box::new(record);
        self.send(Request::LastRecord {
            computer,
            record,
            done,
        });
        let _ = gone.recv_timeout(std::time::Duration::from_secs(3));
    }

    /// Keeps the covers of what the window opens with, and waits until they
    /// are (a second at most): the backend stops with YTFast.
    pub fn keep_covers_before_closing(&self, pictures: Vec<String>) {
        let (done, kept) = mpsc::channel();
        self.send(Request::KeepCovers {
            pictures,
            done: Some(done),
        });
        let _ = kept.recv_timeout(std::time::Duration::from_secs(1));
    }

    /// A backend with nothing behind it, for the app's tests: what the app
    /// asks for comes out of the receiver, and events go in by the sender.
    #[cfg(test)]
    pub fn for_tests() -> (
        Self,
        tokio::sync::mpsc::UnboundedReceiver<Request>,
        mpsc::Sender<Event>,
    ) {
        let (requests, receiver) = tokio::sync::mpsc::unbounded_channel();
        let (sender, events) = mpsc::channel();
        let backend = Self {
            requests,
            events,
            session_dir: PathBuf::new(),
            session_lock: None,
        };
        (backend, receiver, sender)
    }

    /// Removes this run's sign-in copy. Called when the window closes.
    pub fn forget_sign_in(&mut self) {
        // Let go of the folder's lock first: Windows keeps a file in use.
        drop(self.session_lock.take());
        let _ = std::fs::remove_dir_all(&self.session_dir);
    }
}

/// The file each run keeps locked in its sign-in folder while it is open.
const SESSION_LOCK: &str = "open";

/// Locks this run's sign-in folder while the run is open. The lock goes
/// when the run ends, however it ends (a crash too).
fn lock_session(folder: &Path) -> Option<std::fs::File> {
    let file = std::fs::File::create(folder.join(SESSION_LOCK)).ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// Whether the run that made this sign-in folder is still open (another
/// YTFast window): it holds the folder's lock.
fn still_open(folder: &Path) -> bool {
    std::fs::File::open(folder.join(SESSION_LOCK))
        .is_ok_and(|file| matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// Where YtFast keeps its helpers, caches and this run's sign-in copy.
struct Folders {
    helpers: PathBuf,
    yt_dlp_cache: PathBuf,
    session: PathBuf,
    /// YouTube's player code, for finding songs the fast way.
    player: PathBuf,
    /// The solver program.
    solver: PathBuf,
    /// Musixmatch's session (an anonymous token it gives the app).
    musixmatch: PathBuf,
    /// What YTFast opens with.
    opening: Opening,
}

impl Folders {
    /// YtFast's own folders, or, when they cannot be made (no home folder,
    /// a full disk, security software), a temporary one, so the window
    /// still opens.
    fn new(demo: bool) -> std::io::Result<Self> {
        let own = directories::ProjectDirs::from("", "", "YtFast")
            .ok_or_else(|| std::io::Error::other("no home folder"))
            .and_then(|dirs| Self::under(dirs.cache_dir(), dirs.data_local_dir(), demo));
        own.or_else(|e| {
            log::warn!("YtFast's folders could not be made ({e}); using a temporary folder");
            let base = std::env::temp_dir().join("YtFast");
            Self::under(&base.join("cache"), &base.join("data"), demo)
        })
    }

    fn under(cache: &Path, data: &Path, demo: bool) -> std::io::Result<Self> {
        // Left over from a run that did not close properly. A run still
        // open (YTFast opened twice) keeps its folder: its sign-in is in
        // use. The demo leaves them all be: it may be open beside YTFast in
        // real use, whose sign-in is in one of them.
        let sessions = cache.join("app-sessions");
        if !demo {
            if let Ok(entries) = std::fs::read_dir(&sessions) {
                for entry in entries.flatten() {
                    if !still_open(&entry.path()) {
                        let _ = std::fs::remove_dir_all(entry.path());
                    }
                }
            }
            forget_old_check_sessions(&cache.join("sessions"));
        }
        let session = sessions.join(std::process::id().to_string());
        std::fs::create_dir_all(&session)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&session, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(Self {
            helpers: data.join("helpers"),
            yt_dlp_cache: cache.join("yt-dlp"),
            player: cache.join("player"),
            solver: cache.join("solver"),
            musixmatch: cache.join("musixmatch-session.json"),
            opening: Opening::under(cache),
            session,
        })
    }
}

/// The check program (ytfast-check) keeps its sign-in copy in `sessions`,
/// and a check closed part way can leave it behind. Those not touched for
/// half a day are surely not in use: they go.
fn forget_old_check_sessions(sessions: &Path) {
    const OLD: std::time::Duration = std::time::Duration::from_secs(12 * 60 * 60);
    let Ok(entries) = std::fs::read_dir(sessions) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > OLD);
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Writes a file only this user can read.
fn write_private(path: &Path, contents: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(contents.as_bytes())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, contents)
    }
}

/// Songs made ready, by video ID. A cell is shared, so a song asked for
/// twice (made ready ahead, then played) is only fetched once.
type PreparedCell = Arc<OnceCell<Result<Arc<Prepared>, Failure>>>;

/// The most songs kept ready ahead (each is a few MB).
const READY_AHEAD: usize = 3;

/// Covers as YouTube sent them (JPEG, about 30 KB at the size Home's cards
/// ask for), up to [`PICTURE_FILES`] bytes, the one unused longest let go
/// first. The window keeps covers as pictures only up to its budget
/// (`images.rs`); one it let go of that shows again is decoded from here
/// in a few milliseconds, not downloaded again. Before, each fast scroll
/// over a long Home downloaded again every cover the scroll before had let
/// go of, and they came in late (the owner found it lagging, 11 October
/// 2026).
#[derive(Default)]
struct PictureFiles {
    files: HashMap<String, (Arc<[u8]>, u64)>,
    bytes: usize,
    /// Counts the uses, to tell which file was used longest ago.
    uses: u64,
}

/// The most memory [`PictureFiles`] takes: about 500 of Home's covers.
const PICTURE_FILES: usize = 16 * 1024 * 1024;

impl PictureFiles {
    fn get(&mut self, url: &str) -> Option<Arc<[u8]>> {
        self.uses += 1;
        let (file, used) = self.files.get_mut(url)?;
        *used = self.uses;
        Some(Arc::clone(file))
    }

    /// The files of `pictures` ([`opening::picture`]), in every size here,
    /// in the order `pictures` names them.
    fn of(&self, pictures: &[String]) -> Vec<(String, Arc<[u8]>)> {
        let places: HashMap<&str, usize> = pictures
            .iter()
            .enumerate()
            .rev()
            .map(|(place, picture)| (picture.as_str(), place))
            .collect();
        let mut found: Vec<(usize, String, Arc<[u8]>)> = self
            .files
            .iter()
            .filter_map(|(url, (file, _))| {
                let place = *places.get(opening::picture(url))?;
                Some((place, url.clone(), Arc::clone(file)))
            })
            .collect();
        found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        found
            .into_iter()
            .map(|(_, url, file)| (url, file))
            .collect()
    }

    fn keep(&mut self, url: String, file: Arc<[u8]>) {
        self.uses += 1;
        self.bytes += file.len();
        if let Some((old, _)) = self.files.insert(url, (file, self.uses)) {
            self.bytes -= old.len();
        }
        while self.bytes > PICTURE_FILES {
            let oldest = self
                .files
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(url, _)| url.clone());
            let Some((gone, _)) = oldest.and_then(|url| self.files.remove(&url)) else {
                break;
            };
            self.bytes -= gone.len();
        }
    }
}

struct Shared {
    events: mpsc::Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    folders: Folders,
    demo: bool,
    signed_in: RwLock<Option<Preparer>>,
    records: crate::records::Records,
    /// The sign-in under way, by its number ([`Shared::sign_ins`]): what
    /// needs the account waits for it ([`Shared::preparer`]), as the window
    /// shows the last run's Home meanwhile and its songs can be pressed.
    settling: watch::Sender<Option<u64>>,
    prepared: Mutex<(HashMap<String, PreparedCell>, VecDeque<String>)>,
    /// Covers waiting to be downloaded, the newest first ([`PictureLine`]).
    pictures: PictureLine,
    /// Covers as YouTube sent them, so one the window let go of comes back
    /// from memory ([`PictureFiles`]).
    picture_files: std::sync::Mutex<PictureFiles>,
    /// The covers the last run kept are in `picture_files`
    /// ([`Shared::covers_kept`]).
    covers_read: OnceCell<()>,
    /// Held while what YTFast opens with is written or deleted.
    opening: std::sync::Mutex<()>,
    /// Covers decoded from memory: a few at a time, so a fast scroll back
    /// over many does not take every core.
    decodes: Semaphore,
    download: reqwest::Client,
    /// What YouTube said about songs played (likes, lyrics, related),
    /// asked once per song.
    details: Mutex<HashMap<String, Arc<OnceCell<SongDetails>>>>,
    /// Songs take the place of their music videos ([`Request::SongsFirst`]).
    songs_first: std::sync::atomic::AtomicBool,
    /// The latest loading of each page ([`Request::Page`]): an older one
    /// stops fetching the rest of its long list.
    loads: std::sync::Mutex<HashMap<Route, u64>>,
    /// Where the next results of the last few searches of one kind come
    /// from, by page and loading ([`Request::MoreResults`]).
    more_results: std::sync::Mutex<VecDeque<(Route, u64, Continuation)>>,
    /// Counts sign-ins and sign-outs, each taking the next number: a
    /// session's renewer reads the browser again only while its sign-in is
    /// the current one, and a sign-in that a sign-out overtook changes
    /// nothing.
    sign_ins: Arc<std::sync::atomic::AtomicU64>,
    /// Lyrics timed word by word, people's translations, and songs'
    /// genres (none in the demo, or when the client cannot be made).
    musixmatch: Option<ytfast_core::musixmatch::Musixmatch>,
    /// Google Translate's client, made the first time lyrics are
    /// translated (`translate::client`).
    translator: std::sync::OnceLock<reqwest::Client>,
    /// The last few songs whose lyrics or sound came ([`hear`]).
    hearing: std::sync::Mutex<VecDeque<Hearing>>,
    /// Held while a song is listened to: one at a time.
    ear: Mutex<()>,
}

/// A song's lyrics as they were found, and its sound, to put the one in
/// time by the other ([`hear`]). The sound is held weakly: a song nobody
/// plays any more stops downloading.
struct Hearing {
    video_id: String,
    lyrics: Option<ytfast_core::lyrics::Lyrics>,
    sound: std::sync::Weak<SongData>,
}

/// The most songs in [`Shared::hearing`]: the one playing, and those ready
/// ahead.
const HEARING: usize = READY_AHEAD + 1;

impl Shared {
    /// Notes what came of a song: its lyrics, or its sound ([`hear`]).
    fn to_hear(&self, video_id: &str, note: impl FnOnce(&mut Hearing)) {
        let mut hearing = self.hearing.lock().unwrap_or_else(|e| e.into_inner());
        let mut song = match hearing.iter().position(|song| song.video_id == video_id) {
            Some(at) => hearing.remove(at).expect("it is there"),
            None => Hearing {
                video_id: video_id.to_string(),
                lyrics: None,
                sound: std::sync::Weak::new(),
            },
        };
        note(&mut song);
        hearing.push_back(song);
        while hearing.len() > HEARING {
            hearing.pop_front();
        }
    }

    /// The song's lyrics still to be put in time, and its sound, when both
    /// are here.
    fn heard_of(&self, video_id: &str) -> Option<(ytfast_core::lyrics::Lyrics, Arc<SongData>)> {
        let hearing = self.hearing.lock().unwrap_or_else(|e| e.into_inner());
        let song = hearing.iter().find(|song| song.video_id == video_id)?;
        Some((song.lyrics.clone()?, song.sound.upgrade()?))
    }

    fn new(
        events: mpsc::Sender<Event>,
        wake: Arc<dyn Fn() + Send + Sync>,
        folders: Folders,
        demo: bool,
    ) -> Self {
        let musixmatch = if demo {
            None
        } else {
            ytfast_core::musixmatch::Musixmatch::new(folders.musixmatch.clone())
                .inspect_err(|e| log::warn!("Musixmatch's lyrics are off: {e}"))
                .ok()
        };
        Self {
            events,
            wake,
            folders,
            demo,
            signed_in: RwLock::new(None),
            records: crate::records::Records::default(),
            settling: watch::Sender::new(None),
            prepared: Mutex::new((HashMap::new(), VecDeque::new())),
            pictures: PictureLine::default(),
            picture_files: std::sync::Mutex::new(PictureFiles::default()),
            covers_read: OnceCell::new(),
            opening: std::sync::Mutex::new(()),
            decodes: Semaphore::new(4),
            download: net::download_client(),
            details: Mutex::new(HashMap::new()),
            songs_first: std::sync::atomic::AtomicBool::new(true),
            loads: std::sync::Mutex::new(HashMap::new()),
            more_results: std::sync::Mutex::new(VecDeque::new()),
            sign_ins: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            musixmatch,
            translator: std::sync::OnceLock::new(),
            hearing: std::sync::Mutex::default(),
            ear: Mutex::new(()),
        }
    }

    fn send(&self, event: Event) {
        let _ = self.events.send(event);
        (self.wake)();
    }

    /// The sign-in, once the one under way has settled. `None` when signed
    /// out, or when it failed.
    async fn preparer(&self) -> Option<Preparer> {
        self.settled().await;
        self.signed_in.read().await.clone()
    }

    /// The YouTube cookies, as a file for yt-dlp.
    fn cookies_file(&self) -> PathBuf {
        self.folders.session.join("youtube-cookies.txt")
    }

    /// Waits while a sign-in is under way.
    async fn settled(&self) {
        let _ = self
            .settling
            .subscribe()
            .wait_for(|going| going.is_none())
            .await;
    }

    /// Whether the sign-in `number` is still the latest word: nobody signed
    /// in or out since.
    fn is_current(&self, number: u64) -> bool {
        self.sign_ins.load(std::sync::atomic::Ordering::Acquire) == number
    }

    /// Puts the covers the last run kept among those in memory, once.
    async fn covers_kept(&self) {
        self.covers_read
            .get_or_init(|| async {
                if self.demo {
                    return;
                }
                let opening = self.folders.opening.clone();
                let covers = tokio::task::spawn_blocking(move || opening.covers())
                    .await
                    .unwrap_or_default();
                if let Ok(mut files) = self.picture_files.lock() {
                    for (url, file) in covers {
                        files.keep(url, file);
                    }
                }
            })
            .await;
    }

    /// Writes what YTFast opens with, unless the account it is of signed
    /// out meanwhile.
    fn keep(&self, sign_in: u64, write: impl FnOnce(&Opening)) {
        if let Ok(_alone) = self.opening.lock()
            && !self.demo
            && self.is_current(sign_in)
        {
            write(&self.folders.opening);
        }
    }

    fn songs_first(&self) -> bool {
        self.songs_first.load(std::sync::atomic::Ordering::Acquire)
    }
}

/// A sign-in under way: dropped once its outcome is known, however it ends
/// (a panic too), so nothing waits for it for ever.
struct Settling {
    shared: Arc<Shared>,
    number: u64,
}

impl Settling {
    fn begin(shared: &Arc<Shared>, number: u64) -> Self {
        shared.settling.send_replace(Some(number));
        Self {
            shared: Arc::clone(shared),
            number,
        }
    }
}

impl Drop for Settling {
    fn drop(&mut self) {
        // (Not a later one's.)
        self.shared.settling.send_if_modified(|going| {
            let mine = *going == Some(self.number);
            if mine {
                *going = None;
            }
            mine
        });
    }
}

async fn serve(
    mut requests: tokio::sync::mpsc::UnboundedReceiver<Request>,
    events: mpsc::Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    folders: Folders,
    demo: bool,
) {
    let shared = Arc::new(Shared::new(events, wake, folders, demo));
    // The covers of what the window opens with, before it asks for them.
    {
        let shared = Arc::clone(&shared);
        tokio::spawn(async move { shared.covers_kept().await });
    }
    // Rest the solver when YtFast is not being used.
    {
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                let direct = shared
                    .signed_in
                    .read()
                    .await
                    .as_ref()
                    .and_then(|p| p.direct.clone());
                if let Some(direct) = direct {
                    direct.rest_if_idle(SOLVER_IDLE).await;
                }
            }
        });
    }
    // Covers download a few at a time, the newest asked for first.
    for _ in 0..PICTURES_AT_ONCE {
        tokio::spawn(picture_worker(Arc::clone(&shared)));
    }
    // Changes to the account go to YouTube one at a time, in the order they
    // were made: a quick like and unlike must end unliked.
    let (edits, mut queued_edits) = tokio::sync::mpsc::unbounded_channel::<Edit>();
    {
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            while let Some(change) = queued_edits.recv().await {
                // One that stops part way does not stop the ones after it.
                let on_failure = failure_for(&Request::Edit(change.clone()));
                let worker = Arc::clone(&shared);
                if let Err(e) = tokio::spawn(async move { edit(&worker, change).await }).await
                    && e.is_panic()
                {
                    log::error!("a change to the account stopped part way: {e}");
                    if let Some(event) = on_failure {
                        shared.send(event);
                    }
                }
            }
        });
    }
    while let Some(request) = requests.recv().await {
        if let Request::Edit(change) = request {
            let _ = edits.send(change);
            continue;
        }
        // Set here, not in a task of its own: what is asked for next counts
        // on it.
        if let Request::SongsFirst(on) = request {
            shared
                .songs_first
                .store(on, std::sync::atomic::Ordering::Release);
            continue;
        }
        // Counted here, in the order they were asked for: what is asked for
        // after a sign-in waits for it.
        let counted = |by: u64| {
            shared
                .sign_ins
                .fetch_add(by, std::sync::atomic::Ordering::AcqRel)
                + by
        };
        let (sign_in_number, settling) = match &request {
            Request::SignIn(_) => {
                let number = counted(1);
                (number, Some(Settling::begin(&shared, number)))
            }
            Request::SignOut { .. } => {
                let number = counted(1);
                shared.settling.send_replace(None);
                // At once, and whatever comes after: what the account had
                // under way is written no more (`Shared::keep`).
                shared.keep(number, Opening::forget);
                (number, None)
            }
            _ => (counted(0), None),
        };
        // Should the work stop part way (a panic), the window is still
        // told, so no screen waits for ever.
        let on_failure = failure_for(&request);
        let watcher = Arc::clone(&shared);
        let shared = Arc::clone(&shared);
        let work = tokio::spawn(async move {
            match request {
                Request::SignIn(browser) => {
                    sign_in(&shared, browser, sign_in_number, settling).await;
                }
                Request::SignOut { last_report } => {
                    // The last song's listening time goes with the old
                    // sign-in, before it is let go.
                    if let Some(url) = last_report {
                        report(&shared, url).await;
                    }
                    // (Its number, counted above, keeps the old session from
                    // reading the browser again, and writing its sign-in
                    // back, from work still going.)
                    {
                        let mut signed_in = shared.signed_in.write().await;
                        // Signed in again meanwhile: that one stays.
                        if shared.is_current(sign_in_number) {
                            *signed_in = None;
                            let _ = std::fs::remove_file(shared.cookies_file());
                        }
                    }
                    {
                        let mut guard = shared.prepared.lock().await;
                        guard.0.clear();
                        guard.1.clear();
                    }
                    // What the old account thought of songs (its likes).
                    shared.details.lock().await.clear();
                }
                Request::Page { route, load, order } => page(&shared, route, load, order).await,
                Request::Prepare {
                    entry,
                    video_id,
                    play,
                } => prepare(&shared, entry, video_id, play).await,
                Request::UpNext {
                    video_id,
                    playlist_id,
                    queue,
                } => up_next(&shared, video_id, playlist_id, queue).await,
                Request::TuneRadio {
                    video_id,
                    playlist_id,
                    params,
                    queue,
                    ticket,
                } => tune_radio(&shared, video_id, playlist_id, params, queue, ticket).await,
                Request::PlaylistQueue {
                    playlist_id,
                    mode,
                    ticket,
                } => playlist_queue(&shared, playlist_id, mode, ticket).await,
                Request::Suggest(text) => suggest(&shared, text).await,
                Request::KeepSeen(seen) => {
                    let _ = tokio::task::spawn_blocking(move || {
                        shared.keep(sign_in_number, |opening| opening.save_seen(&seen));
                    })
                    .await;
                }
                Request::KeepCovers { pictures, done } => {
                    keep_covers(shared, sign_in_number, pictures, done).await;
                }
                Request::MoreResults { route, load } => more_results(&shared, route, load).await,
                Request::Warm(video_id) => {
                    if !shared.demo
                        && let Some(preparer) = shared.preparer().await
                    {
                        preparer.warm(&video_id).await;
                    }
                }
                Request::Lyrics {
                    video_id,
                    title,
                    artist,
                    album,
                    duration,
                } => lyrics(&shared, video_id, title, artist, album, duration).await,
                Request::Translate {
                    video_id,
                    lines,
                    musixmatch,
                } => translate(&shared, video_id, lines, musixmatch).await,
                Request::Related(video_id) => related(&shared, video_id).await,
                Request::Radar { build, listening } => radar(&shared, build, *listening).await,
                Request::Records { computer, ask } => records(&shared, &computer, ask).await,
                Request::LastRecord {
                    computer,
                    record,
                    done,
                } => {
                    if !shared.demo {
                        let record = Some(record);
                        let ask = crate::records::Ask::Sync { record };
                        shared.records.answer(&computer, ask).await;
                    }
                    let _ = done.send(());
                }
                Request::RadarPlaylist {
                    playlist_id,
                    named,
                    songs,
                } => {
                    radar_playlist(&shared, playlist_id, named, songs).await;
                }
                Request::Genre(track) => genre(&shared, track).await,
                Request::Genres(tracks) => {
                    for track in tracks {
                        genre(&shared, track).await;
                        tokio::time::sleep(GENRES_PAUSE).await;
                    }
                }
                Request::StationRadio { station, video_id } => {
                    station_radio(&shared, station, video_id).await;
                }
                Request::Details(video_id) => song_started(&shared, video_id).await,
                Request::SongOf(video_id) => song_of(&shared, video_id).await,
                Request::Credits(page) => credits(&shared, page).await,
                Request::Collaborators { playlist_id, panel } => {
                    collaborators(&shared, playlist_id, panel).await;
                }
                Request::Share {
                    playlist_id,
                    change,
                } => share(&shared, playlist_id, change).await,
                Request::Join {
                    playlist_id,
                    invite,
                } => join(&shared, playlist_id, invite).await,
                Request::Video { entry, video_id } => video(&shared, entry, video_id).await,
                // Taken above, in order.
                Request::Edit(_) | Request::SongsFirst(_) => {}
                Request::Report(url) => report(&shared, url).await,
                Request::LastReport(url, done) => {
                    report(&shared, url).await;
                    let _ = done.send(());
                }
                Request::Image(url) => image(&shared, url).await,
                Request::Backdrop { url, look, recipe } => {
                    backdrop(&shared, url, look, recipe).await;
                }
            }
        });
        tokio::spawn(async move {
            if let Err(e) = work.await
                && e.is_panic()
            {
                log::error!("work for the window stopped part way: {e}");
                if let Some(event) = on_failure {
                    watcher.send(event);
                }
            }
        });
    }
}

/// What the window waits for after `request`, as a failure: sent when the
/// work for it stops part way.
fn failure_for(request: &Request) -> Option<Event> {
    let failed = || {
        "Something went wrong in YTFast. Try again; if it keeps happening, send ytfast.log."
            .to_string()
    };
    Some(match request {
        Request::SignIn(_) => Event::SignInFailed(failed()),
        Request::Page { route, load, .. } => Event::Page(route.clone(), *load, Err(failed())),
        Request::Prepare {
            entry,
            video_id,
            play: true,
        } => Event::Prepared {
            entry: *entry,
            video_id: video_id.clone(),
            result: Err(Failure {
                message: failed(),
                song_only: false,
            }),
        },
        Request::UpNext {
            video_id,
            playlist_id,
            queue,
        } => Event::UpNext {
            video_id: video_id.clone(),
            playlist_id: playlist_id.clone(),
            queue: *queue,
            result: Err(failed()),
        },
        Request::TuneRadio {
            playlist_id,
            queue,
            ticket,
            ..
        } => Event::RadioTuned {
            queue: *queue,
            ticket: *ticket,
            playlist_id: playlist_id.clone(),
            result: Err(failed()),
        },
        Request::PlaylistQueue {
            playlist_id,
            mode,
            ticket,
        } => Event::PlaylistQueue {
            playlist_id: playlist_id.clone(),
            mode: *mode,
            ticket: *ticket,
            result: Err(failed()),
        },
        Request::SongOf(video_id) => Event::SongOf(video_id.clone(), Err(failed())),
        Request::Lyrics { video_id, .. } => Event::Lyrics(video_id.clone(), None),
        Request::Translate { video_id, .. } => Event::Translated(video_id.clone(), Err(failed())),
        Request::Related(video_id) => Event::Related(video_id.clone(), Err(failed())),
        Request::Radar { build, .. } => Event::Radar {
            build: *build,
            result: Err(failed()),
        },
        Request::Records { .. } => Event::Records(crate::records::Told::Failed(failed())),
        Request::RadarPlaylist { .. } => Event::RadarPlaylist(Err(failed())),
        Request::Genre(track) => Event::Genre {
            video_id: track.video_id.clone(),
            genre: None,
            settled: false,
        },
        Request::StationRadio { station, video_id } => Event::StationRadio {
            station: *station,
            video_id: video_id.clone(),
            result: Err(failed()),
        },
        Request::Image(url) => Event::Image(url.clone(), None),
        Request::Backdrop { url, look, .. } => Event::Backdrop {
            url: url.clone(),
            look: *look,
            image: None,
        },
        Request::Video { entry, .. } => Event::Video {
            entry: *entry,
            result: Err(failed()),
        },
        Request::Details(video_id) => Event::SongVideo(video_id.clone(), Err(failed())),
        Request::Credits(page) => Event::Credits(page.clone(), Err(failed())),
        Request::Collaborators { playlist_id, .. } => Event::Collaborators {
            playlist_id: playlist_id.clone(),
            result: Err(failed()),
        },
        Request::Share {
            playlist_id,
            change,
        } => Event::Shared {
            playlist_id: playlist_id.clone(),
            change: *change,
            result: Err(failed()),
        },
        Request::Join { playlist_id, .. } => Event::Joined {
            playlist_id: playlist_id.clone(),
            result: Err(failed()),
        },
        Request::Edit(change) => Event::EditFailed(change.clone(), failed()),
        // No more, rather than asking again while the end is in view.
        Request::MoreResults { route, load } if route.shelves().is_some() => Event::MoreSections {
            route: route.clone(),
            load: *load,
            sections: Vec::new(),
            done: true,
        },
        Request::MoreResults { route, load } => Event::MoreResults {
            route: route.clone(),
            load: *load,
            items: Vec::new(),
            done: true,
        },
        _ => return None,
    })
}

/// How many pages' next parts are remembered (searches of one kind, pages
/// of shelves).
const MORE_RESULTS_KEPT: usize = 8;

/// Remembers where `route`'s next part comes from, for its `load`.
fn keep_more_results(shared: &Shared, route: &Route, load: u64, from: Continuation) {
    if let Ok(mut kept) = shared.more_results.lock() {
        kept.retain(|(r, ..)| r != route);
        kept.push_back((route.clone(), load, from));
        while kept.len() > MORE_RESULTS_KEPT {
            kept.pop_front();
        }
    }
}

/// The next part of a page, as its end comes into view: one request each
/// time, as YouTube Music asks.
async fn more_results(shared: &Shared, route: Route, load: u64) {
    let from = shared.more_results.lock().ok().and_then(|mut kept| {
        let at = kept
            .iter()
            .position(|(r, l, _)| *r == route && *l == load)?;
        kept.remove(at).map(|(.., from)| from)
    });
    if route.shelves().is_some() {
        return more_shelves(shared, route, load, from).await;
    }
    let answer = |items: Vec<Item>, done: bool| Event::MoreResults {
        route: route.clone(),
        load,
        items,
        done,
    };
    let (Some(from), Route::SearchOnly(query, params)) = (from, &route) else {
        shared.send(answer(Vec::new(), true));
        return;
    };
    if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        shared.send(answer(demo::more_results(query, params), true));
        return;
    }
    let Some(preparer) = shared.preparer().await else {
        shared.send(answer(Vec::new(), true));
        return;
    };
    match preparer
        .session
        .more_search_results(query, params, &from)
        .await
    {
        Ok((items, next)) => {
            let done = next.is_none() || items.is_empty();
            if let Some(next) = next.filter(|_| !done) {
                keep_more_results(shared, &route, load, next);
            }
            shared.send(answer(items, done));
        }
        Err(e) => {
            log::warn!("more search results did not load");
            api_error(shared, e);
            shared.send(answer(Vec::new(), true));
        }
    }
}

/// A page of shelves (`Route::shelves`); where its next shelves come from
/// is kept for when its end comes into view.
async fn shelves_page(
    shared: &Shared,
    session: &Session,
    route: &Route,
    load: u64,
) -> Result<(Page, Option<Continuation>), ApiError> {
    let (id, params) = route.shelves().unwrap_or_default();
    let (page, more) = session.shelves_page(id, params).await?;
    if let Some(more) = more {
        keep_more_results(shared, route, load, more);
    }
    Ok((page, None))
}

/// The next shelves of a page of shelves (Home's), from `from`.
async fn more_shelves(shared: &Shared, route: Route, load: u64, from: Option<Continuation>) {
    let answer = |sections: Vec<Section>, done: bool| Event::MoreSections {
        route: route.clone(),
        load,
        sections,
        done,
    };
    let (Some(from), Some((id, params))) = (from, route.shelves()) else {
        shared.send(answer(Vec::new(), true));
        return;
    };
    if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        shared.send(answer(demo::more_shelves(&route), true));
        return;
    }
    let Some(preparer) = shared.preparer().await else {
        shared.send(answer(Vec::new(), true));
        return;
    };
    match preparer.session.more_shelves(id, params, &from).await {
        Ok((sections, next)) => {
            let done = next.is_none() || sections.is_empty();
            if let Some(next) = next.filter(|_| !done) {
                keep_more_results(shared, &route, load, next);
            }
            shared.send(answer(sections, done));
        }
        Err(e) => {
            log::warn!("a page's next shelves did not load");
            api_error(shared, e);
            shared.send(answer(Vec::new(), true));
        }
    }
}

/// What is said while `browser`'s sign-in is read (a Mac may ask for a
/// password meanwhile: `app::guide`).
pub fn reading(browser: Browser) -> String {
    format!("Reading your sign-in from {}...", browser.label())
}

async fn sign_in(shared: &Arc<Shared>, browser: Browser, number: u64, settling: Option<Settling>) {
    if shared.demo {
        let takes = std::env::var(opening::DEMO_OPENING)
            .ok()
            .and_then(|seconds| seconds.parse().ok())
            .unwrap_or(0.3_f64);
        tokio::time::sleep(std::time::Duration::from_secs_f64(takes.clamp(0.0, 600.0))).await;
        drop(settling);
        shared.send(Event::SignedIn {
            name: "Demo listener".into(),
            handle: Some("@demolistener".into()),
            photo: None,
            id: None,
        });
        return;
    }
    let result = try_sign_in(shared, browser, number, settling).await;
    // Signed out meanwhile, or signing in anew: nobody waits for this one.
    if !shared.is_current(number) {
        return;
    }
    match result {
        Ok((account, id)) => shared.send(Event::SignedIn {
            name: account.name,
            handle: account.handle,
            photo: account.photo.map(|p| p.url),
            id,
        }),
        Err(message) => shared.send(Event::SignInFailed(message)),
    }
}

/// Reads the browser's sign-in and opens YouTube Music with it. What waits
/// for the account ([`Shared::preparer`]) goes on (`settling` dropped) as
/// soon as YouTube's page says it is signed in, beside the question whose
/// account it is: Home so comes a request sooner.
async fn try_sign_in(
    shared: &Arc<Shared>,
    browser: Browser,
    number: u64,
    settling: Option<Settling>,
) -> Result<(ytfast_core::read::Account, Option<String>), String> {
    // The helpers on the computer, without asking for newer ones first
    // ([`newer_yt_dlp`] does, after): a GitHub slow to answer held every
    // start up, and a new yt-dlp's download did for its length.
    let there = helpers::installed(&shared.folders.helpers);
    let mut helpers = match &there {
        Some(helpers) => helpers.clone(),
        None => newest_helpers(shared).await?,
    };
    shared.send(Event::Progress(reading(browser)));
    let read = |helpers: &helpers::Helpers| {
        let yt_dlp = YtDlp::new(helpers, shared.folders.yt_dlp_cache.clone());
        async move {
            yt_dlp
                .read_browser_sign_in(browser, None, &shared.folders.session)
                .await
        }
    };
    let mut jar = read(&helpers).await;
    // A newer yt-dlp may read what this one could not, or not whole.
    let signed_in = jar.as_ref().is_ok_and(CookieJar::looks_signed_in);
    if !signed_in
        && there.is_some()
        && let Ok(newest) = newest_helpers(shared).await
        && newest.yt_dlp != helpers.yt_dlp
    {
        helpers = newest;
        jar = read(&helpers).await;
    }
    let jar: CookieJar =
        jar.map_err(|e| sign_in_problem(&e, browser, ytfast_core::cookies::full_disk_access()))?;
    if !jar.looks_signed_in() {
        return Err(format!(
            "{} has YouTube data but is not signed in. Open music.youtube.com there, sign in, then try again.",
            browser.label()
        ));
    }
    shared.send(Event::Progress("Opening YouTube Music...".into()));
    let session = Arc::new(
        Session::start(net::api_client(), &jar)
            .await
            .map_err(|e| e.to_string())?,
    );
    let yt_dlp = YtDlp::new(&helpers, shared.folders.yt_dlp_cache.clone());
    let cookies_file = shared.cookies_file();
    let open = Opened {
        shared,
        number,
        cookies: jar.to_netscape(),
        preparer: Preparer {
            session: Arc::clone(&session),
            yt_dlp: yt_dlp.clone(),
            download: shared.download.clone(),
            cookies_file: cookies_file.clone(),
            direct: None,
        },
        renewal: Renewal {
            yt_dlp,
            browser,
            scratch: shared.folders.session.clone(),
            cookies_file,
            account: session.config().user_session_id.clone(),
            sign_ins: Arc::clone(&shared.sign_ins),
            sign_in: number,
        },
        helpers: &helpers,
    };
    let known = session.config().logged_in == Some(true);
    let mut settling = settling;
    if known {
        open.let_in().await?;
        settling = None;
    }
    let account = match session.account().await {
        Ok((_, flags)) if flags.logged_in == Some(false) => Err(ApiError::SignedOut),
        Ok((account, _)) => Ok(account),
        Err(e) => Err(e),
    };
    let account = match account {
        Ok(account) => account.unwrap_or_else(|| ytfast_core::read::Account {
            name: opening::UNNAMED.into(),
            handle: None,
            photo: None,
        }),
        Err(e) => {
            if known {
                open.let_out().await;
            }
            // Should the cookies have been read wrong: the newest yt-dlp is
            // there for the next try.
            if there.is_some() && matches!(e, ApiError::SignedOut) {
                let shared = Arc::clone(shared);
                tokio::spawn(async move {
                    helpers::ensure(&shared.download, &shared.folders.helpers, &|_| {}).await
                });
            }
            return Err(match e {
                ApiError::SignedOut => "YouTube Music treated the sign-in as signed out. Sign in \
                                        again in your browser."
                    .into(),
                e => e.to_string(),
            });
        }
    };
    if !known {
        open.let_in().await?;
    }
    drop(settling);
    if there.is_some() {
        tokio::spawn(newer_yt_dlp(Arc::clone(shared), helpers, number));
    }
    Ok((account, account_id(session.config())))
}

/// Which account and channel a session is of, as a fingerprint of YouTube's
/// own IDs: enough to tell one from another at the next start.
fn account_id(config: &ytfast_core::ytcfg::WebConfig) -> Option<String> {
    use sha2::{Digest, Sha256};
    let user = config.user_session_id.as_deref()?;
    let channel = config.delegated_session_id.as_deref().unwrap_or_default();
    let digest = Sha256::digest(format!("{channel}||{user}"));
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// A session opened, not yet the one in use.
struct Opened<'a> {
    shared: &'a Arc<Shared>,
    number: u64,
    /// The cookies, for yt-dlp.
    cookies: String,
    preparer: Preparer,
    renewal: Renewal,
    helpers: &'a helpers::Helpers,
}

impl Opened<'_> {
    /// Makes it the session in use, unless somebody signed out (or in)
    /// since. yt-dlp's copy of the cookies is kept only now that the
    /// sign-in is known to work: a failed one leaves none behind.
    async fn let_in(&self) -> Result<(), String> {
        let mut signed_in = self.shared.signed_in.write().await;
        if !self.shared.is_current(self.number) {
            return Err("Signed out meanwhile.".into());
        }
        write_private(&self.preparer.cookies_file, &self.cookies)
            .map_err(|e| format!("Could not keep the sign-in: {e}"))?;
        let session = &self.preparer.session;
        session.renew_with(renewer(self.renewal.clone()));
        *signed_in = Some(Preparer {
            direct: fast_way(self.shared, self.helpers, session),
            ..self.preparer.clone()
        });
        Ok(())
    }

    /// The account was refused after all.
    async fn let_out(&self) {
        let mut signed_in = self.shared.signed_in.write().await;
        if self.shared.is_current(self.number) {
            *signed_in = None;
            let _ = std::fs::remove_file(&self.preparer.cookies_file);
        }
    }
}

/// yt-dlp's latest release and Deno, downloaded when they are not here,
/// saying how far that is.
async fn newest_helpers(shared: &Shared) -> Result<helpers::Helpers, String> {
    let progress = |p: Progress| {
        let line = match p {
            // Every start finds them there: the words under the light only
            // jumped from one line to the next.
            Progress::Checking | Progress::UsingInstalled { .. } => return,
            Progress::Downloading { what, done, total } => match total {
                Some(total) => format!(
                    "Downloading {what} (first time only): {:.0} of {:.0} MB",
                    done as f64 / 1_048_576.0,
                    total as f64 / 1_048_576.0
                ),
                None => format!("Downloading {what} (first time only)..."),
            },
            Progress::Unpacking(what) => format!("Unpacking {what}..."),
        };
        shared.send(Event::Installing(line));
    };
    helpers::ensure(&shared.download, &shared.folders.helpers, &progress)
        .await
        .map_err(|e| {
            format!(
                "Could not get the helper programs: {}",
                ytfast_core::redact::urls(&format!("{e:#}"))
            )
        })
}

/// Looks for a newer yt-dlp once YTFast is open (one request to GitHub),
/// and puts it in the place of the one in `used`, for the songs from here
/// on: YouTube changes, and its newest release follows. The one in place
/// stays on the disk until the next (`helpers::ensure` keeps the one before
/// the newest), as the sign-in is still read again with it.
async fn newer_yt_dlp(shared: Arc<Shared>, used: helpers::Helpers, number: u64) {
    let found = helpers::ensure(&shared.download, &shared.folders.helpers, &|_| {}).await;
    let newest = match found {
        Ok(newest) => newest,
        Err(e) => {
            log::warn!(
                "a newer yt-dlp could not be looked for: {}",
                ytfast_core::redact::urls(&format!("{e:#}"))
            );
            return;
        }
    };
    if newest.yt_dlp == used.yt_dlp {
        return;
    }
    let Some(session) = shared.preparer().await.map(|p| p.session) else {
        return;
    };
    // Its fast way is got ready beside the one in use, which stays should
    // the new one not work.
    let direct = match new_fast_way(&shared, &newest, &session) {
        Some(direct) => warm_up(&direct).await.then_some(direct),
        None => None,
    };
    let mut signed_in = shared.signed_in.write().await;
    if !shared.is_current(number) {
        return;
    }
    if let Some(preparer) = signed_in.as_mut() {
        preparer.yt_dlp = YtDlp::new(&newest, shared.folders.yt_dlp_cache.clone());
        if direct.is_some() {
            preparer.direct = direct;
        }
        log::warn!(
            "yt-dlp {} takes the place of {}",
            newest.yt_dlp_version,
            used.yt_dlp_version
        );
    }
}

/// How long the covers of a page that has just come are waited for before
/// those that came are kept.
const COVERS_COME: std::time::Duration = std::time::Duration::from_secs(20);

/// Keeps the covers of `pictures` that are in memory for the next start,
/// in the sizes they were shown in.
async fn keep_covers(
    shared: Arc<Shared>,
    sign_in: u64,
    pictures: Vec<String>,
    done: Option<mpsc::Sender<()>>,
) {
    if done.is_none() {
        tokio::time::sleep(COVERS_COME).await;
    }
    let covers = shared
        .picture_files
        .lock()
        .map(|files| files.of(&pictures))
        .unwrap_or_default();
    let _ = tokio::task::spawn_blocking(move || {
        shared.keep(sign_in, |opening| opening.renew_covers(&pictures, covers));
    })
    .await;
    if let Some(done) = done {
        let _ = done.send(());
    }
}

/// Why a browser's sign-in could not be read, in words for the sign-in
/// screen. On a Mac without Full Disk Access (`full_disk_access`,
/// [`ytfast_core::cookies::full_disk_access`]) the system hides other apps'
/// data, which yt-dlp takes for missing: whichever the browser, that is
/// then what is said, and the screen shows the button that opens the
/// permission's switch (`views::signin`).
fn sign_in_problem(
    error: &ytfast_core::ytdlp::YtDlpError,
    browser: Browser,
    full_disk_access: Option<bool>,
) -> String {
    if error.browser_data_unreadable() && full_disk_access == Some(false) {
        return format!(
            "Full Disk Access is not given, so YTFast cannot read {}'s sign-in. In System \
             Settings, Privacy & Security, Full Disk Access, turn on YTFast (if it is not \
             in the list, click + and choose it in Applications), then let your Mac reopen it.",
            browser.label()
        );
    }
    error.to_string()
}

/// What a session needs to read the sign-in again (see [`renewer`]).
#[derive(Clone)]
struct Renewal {
    yt_dlp: YtDlp,
    browser: Browser,
    scratch: PathBuf,
    cookies_file: PathBuf,
    /// The account signed in (the page's user session ID), when known.
    account: Option<String>,
    /// [`Shared::sign_ins`], and its value at this sign-in.
    sign_ins: Arc<std::sync::atomic::AtomicU64>,
    sign_in: u64,
}

impl Renewal {
    /// This sign-in is still the current one (not signed out since).
    fn current(&self) -> bool {
        self.sign_ins.load(std::sync::atomic::Ordering::Acquire) == self.sign_in
    }
}

/// How the session reads the sign-in again when YouTube stops accepting
/// its copy. A browser renews its sign-in as it goes, which ends a copy
/// taken earlier (within the hour, with YouTube open in the browser);
/// reading the browser's again mends it, without asking the user. Only
/// the same account is taken, and nothing once signed out.
fn renewer(renewal: Renewal) -> Renewer {
    Arc::new(move || -> Renewing {
        let renewal = renewal.clone();
        Box::pin(async move {
            let browser = renewal.browser;
            if !renewal.current() {
                return None;
            }
            let read = renewal
                .yt_dlp
                .read_browser_sign_in(browser, None, &renewal.scratch)
                .await;
            let jar = match read {
                Ok(jar) => jar,
                Err(e) => {
                    log::warn!("the sign-in could not be read again: {e}");
                    return None;
                }
            };
            if !jar.looks_signed_in() {
                log::warn!("{} is no longer signed in to YouTube", browser.label());
                return None;
            }
            // The browser may now be signed in to another Google account:
            // that one is not taken over without asking.
            if let Some(account) = &renewal.account {
                match Session::start(net::api_client(), &jar).await {
                    Ok(check) => {
                        let now = check.config().user_session_id.as_ref();
                        if now.is_some_and(|now| now != account) {
                            log::warn!(
                                "{} is now signed in to another account; not taking it",
                                browser.label()
                            );
                            return None;
                        }
                    }
                    Err(e) => log::info!("could not check the account read again: {e}"),
                }
            }
            if !renewal.current() {
                return None;
            }
            // yt-dlp's copy, too.
            if let Err(e) = write_private(&renewal.cookies_file, &jar.to_netscape()) {
                log::warn!("the sign-in read again could not be kept for yt-dlp: {e}");
            }
            // Not a fault, but worth knowing how often it happens.
            log::warn!(
                "YouTube stopped accepting the sign-in; read it from {} again",
                browser.label()
            );
            Some(jar)
        })
    })
}

/// Sets up finding songs the website's way, and gets it ready in the
/// background so the first song is quick too. `None` when it cannot be set
/// up; songs then come through yt-dlp, more slowly.
fn fast_way(
    shared: &Shared,
    helpers: &helpers::Helpers,
    session: &Arc<Session>,
) -> Option<Arc<Direct>> {
    let direct = new_fast_way(shared, helpers, session)?;
    // Scripts of yt-dlps no longer in use.
    for old in std::fs::read_dir(&shared.folders.solver)
        .into_iter()
        .flatten()
        .flatten()
    {
        if old.file_name() != helpers.yt_dlp_version.as_str() {
            let _ = std::fs::remove_dir_all(old.path());
            let _ = std::fs::remove_file(old.path());
        }
    }
    let warming = Arc::clone(&direct);
    tokio::spawn(async move { warm_up(&warming).await });
    Some(direct)
}

/// Gets the fast way ready; false when it could not.
async fn warm_up(direct: &Direct) -> bool {
    let started = std::time::Instant::now();
    match direct.warm_up().await {
        Ok(()) => {
            log::info!(
                "the fast way is ready ({:.1} s)",
                started.elapsed().as_secs_f64()
            );
            true
        }
        Err(e) => {
            log::warn!("the fast way could not get ready: {e}");
            false
        }
    }
}

/// The fast way with `helpers`' solver, not ready yet.
fn new_fast_way(
    shared: &Shared,
    helpers: &helpers::Helpers,
    session: &Arc<Session>,
) -> Option<Arc<Direct>> {
    let Some(ejs) = solver::find_ejs(&helpers.yt_dlp) else {
        log::warn!("yt-dlp's solver scripts were not found; songs will start more slowly");
        return None;
    };
    // A folder for each yt-dlp's scripts: the solver in use starts again
    // from its own.
    let folder = shared.folders.solver.join(&helpers.yt_dlp_version);
    let solver = match Solver::new(helpers.deno.clone(), &ejs, &folder) {
        Ok(solver) => solver,
        Err(e) => {
            log::warn!("the solver could not be set up: {e}");
            return None;
        }
    };
    Some(Arc::new(Direct::new(
        Arc::clone(session),
        solver,
        shared.folders.player.clone(),
    )))
}

/// How long the solver may sit unused before it is stopped to free its
/// memory. It starts again in about a second when needed.
const SOLVER_IDLE: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// A failure to talk to YouTube, in words for the window; the details go
/// to the log. A refused sign-in also shows the sign-in screen.
fn api_error(shared: &Shared, error: ApiError) -> String {
    log::warn!("YouTube Music: {error}");
    if matches!(error, ApiError::SignedOut) {
        shared.send(Event::SignedOut);
    }
    plain(&error).to_string()
}

fn plain(error: &ApiError) -> &'static str {
    match error {
        ApiError::SignedOut => "YouTube no longer accepts the sign-in.",
        ApiError::Network(_) => "YouTube could not be reached. Check the internet connection.",
        ApiError::Http { .. } | ApiError::Unexpected(_) => {
            "YouTube Music did not answer as expected. Try again in a moment."
        }
    }
}

async fn page(shared: &Shared, route: Route, load: u64, order: Option<String>) {
    if let Ok(mut loads) = shared.loads.lock() {
        loads.insert(route.clone(), load);
    }
    if shared.demo {
        shared.settled().await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let page = demo::page(&route, order.as_deref());
        // A search of one kind, and Home, have one more batch of made-up
        // results.
        if matches!(route, Route::SearchOnly(..) | Route::Home) {
            keep_more_results(shared, &route, load, Continuation::Body("demo".into()));
        }
        shared.send(Event::Page(route.clone(), load, Ok(page)));
        // One made-up album names its music videos; its songs come after.
        let songs = demo::album_songs(&route);
        if shared.songs_first() && !songs.is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            shared.send(Event::AlbumSongs { route, load, songs });
        }
        return;
    }
    let Some(preparer) = shared.preparer().await else {
        shared.send(Event::Page(route, load, Err("Not signed in.".into())));
        return;
    };
    let session = &preparer.session;
    let result = match &route {
        // Pages of shelves: their next shelves wait until the page's end
        // comes into view.
        Route::Home | Route::Explore => shelves_page(shared, session, &route, load).await,
        Route::Browse { id, .. } if id.starts_with("FEmusic") => {
            shelves_page(shared, session, &route, load).await
        }
        Route::Library => session
            .library_playlists(order.as_deref())
            .await
            .map(|p| (p, None)),
        Route::LibraryRecent => session
            .library(LibraryTab::Recent, order.as_deref())
            .await
            .map(|p| (p, None)),
        Route::Liked => session.long_page("VLLM", order.as_deref()).await,
        Route::Browse { id, params } => {
            let params = order.as_deref().or(params.as_deref());
            session.long_page(id, params).await
        }
        Route::Search(query) => session.search(query).await.map(|p| (p, None)),
        // Its next results wait until the list's end comes into view.
        Route::SearchOnly(query, params) => {
            session
                .search_filtered(query, params)
                .await
                .map(|(page, more)| {
                    if let Some(more) = more {
                        keep_more_results(shared, &route, load, more);
                    }
                    (page, None)
                })
        }
        Route::LibrarySongs => {
            session
                .long_page(LibraryTab::Songs.browse_id(), order.as_deref())
                .await
        }
        Route::LibraryAlbums => session
            .library(LibraryTab::Albums, order.as_deref())
            .await
            .map(|p| (p, None)),
        Route::LibraryProfiles => session
            .library(LibraryTab::Profiles, order.as_deref())
            .await
            .map(|p| (p, None)),
        Route::LibraryPodcasts => session
            .library(LibraryTab::Podcasts, order.as_deref())
            .await
            .map(|p| (p, None)),
        Route::LibraryArtists => session
            .library(LibraryTab::Artists, order.as_deref())
            .await
            .map(|p| (p, None)),
        Route::History => session.history_page().await.map(|p| (p, None)),
        // Not loaded as pages ([`Request::Radar`] makes Radar's).
        Route::Settings | Route::Radar | Route::Stats => return,
    };
    let more = match result {
        Ok((mut page, more)) => {
            // The Library's tabs draw their own chips.
            let tab = route.library_tab();
            if tab.is_some_and(|t| t != LibraryTab::Recent) || route == Route::History {
                drop_chips(&mut page);
            }
            let album = album_of_videos(shared, &route, &page);
            shared.send(Event::Page(route.clone(), load, Ok(page)));
            if let Some((playlist_id, rows)) = album {
                match session.album_songs(&playlist_id, &rows).await {
                    Ok(songs) => shared.send(Event::AlbumSongs { route, load, songs }),
                    // Each is then asked for as it is about to play.
                    Err(e) => log::warn!("an album's songs did not load: {e}"),
                }
                return;
            }
            more
        }
        Err(e) => {
            let message = api_error(shared, e);
            shared.send(Event::Page(route, load, Err(message)));
            return;
        }
    };
    // The rest of a long list, a hundred or so songs at a time, while this
    // is still the page's latest loading (a reload takes over).
    let latest = || {
        shared
            .loads
            .lock()
            .map_or(true, |loads| loads.get(&route) == Some(&load))
    };
    let mut next = more;
    let mut batches = 0;
    while let Some(from) = next.take() {
        batches += 1;
        if batches > MAX_BATCHES || !latest() {
            break;
        }
        match session.more_tracks(&from).await {
            Ok((tracks, after)) if !tracks.is_empty() => {
                shared.send(Event::MoreRows {
                    route: route.clone(),
                    load,
                    tracks,
                });
                next = after;
            }
            Ok(_) => break,
            Err(e) => {
                log::warn!("the rest of a list did not load");
                api_error(shared, e);
                break;
            }
        }
    }
}

/// An album's page that names music videos, with songs first on: the
/// album's own playlist, which names their songs, and the page's rows.
fn album_of_videos(shared: &Shared, route: &Route, page: &Page) -> Option<(String, Vec<Track>)> {
    let Route::Browse { id, .. } = route else {
        return None;
    };
    if !id.starts_with("MPRE") {
        return None;
    }
    let rows = page.tracks();
    log::info!(
        "an album's page: {} rows, {} videos",
        rows.len(),
        rows.iter().filter(|t| t.is_video()).count()
    );
    let playlist_id = page.header.as_ref()?.library_id.clone()?;
    (shared.songs_first() && ytfast_core::innertube::names_videos(&playlist_id, &rows))
        .then_some((playlist_id, rows))
}

/// Takes out the library's row of buttons (Playlists, Songs...): YTFast
/// shows its own tabs there.
fn drop_chips(page: &mut Page) {
    page.sections.retain(|section| {
        let buttons = section.title.is_empty()
            && section.shape == Shape::Grid
            && section
                .items
                .iter()
                .all(|item| matches!(item, Item::Card(card) if card.thumbnail.is_none()));
        !buttons
    });
}

/// The most batches of a long list loaded (about 10,000 songs).
const MAX_BATCHES: usize = 100;

/// Only a problem with this one song lets the window move on to the next.
/// Anything else (the sign-in, the network, YouTube slowing the account
/// down, yt-dlp unable to get audio) would fail the same way for every
/// song, so moving on would only run through the queue.
fn classify(error: PrepareError) -> Failure {
    let song_only = matches!(
        error,
        PrepareError::NoPlayableAudio | PrepareError::Unavailable(_)
    );
    Failure {
        message: error.to_string(),
        song_only,
    }
}

async fn prepare(shared: &Shared, entry: u64, video_id: String, play: bool) {
    if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let ready = Ready {
            data: SongData::complete(Vec::new()),
            gain: 1.0,
            info: PlayerInfo::default(),
            format: "Demo (silent)".into(),
            premium: true,
            length: Some(demo::length(&video_id)),
            find_time: std::time::Duration::ZERO,
            start_time: std::time::Duration::ZERO,
            direct: true,
        };
        shared.send(if play {
            Event::Prepared {
                entry,
                video_id,
                result: Ok(ready),
            }
        } else {
            Event::ReadyAhead {
                entry,
                video_id,
                ready,
            }
        });
        return;
    }
    let Some(preparer) = shared.preparer().await else {
        if play {
            let failure = Failure {
                message: "Not signed in.".into(),
                song_only: false,
            };
            shared.send(Event::Prepared {
                entry,
                video_id,
                result: Err(failure),
            });
        }
        return;
    };
    let cell = {
        let mut guard = shared.prepared.lock().await;
        let (cells, order) = &mut *guard;
        let cell = cells.entry(video_id.clone()).or_default().clone();
        if !order.contains(&video_id) {
            order.push_back(video_id.clone());
        }
        // Keep only the newest few ready.
        while order.len() > READY_AHEAD {
            if let Some(old) = order.pop_front() {
                cells.remove(&old);
            }
        }
        cell
    };
    let result = cell
        .get_or_init(|| async {
            preparer
                .prepare(&video_id, None)
                .await
                .map(Arc::new)
                .map_err(classify)
        })
        .await
        .clone();
    // (Not held while the song is listened to: a song let go of stops
    // downloading.)
    drop(cell);
    let ready = |p: &ytfast_core::prepare::Prepared| Ready {
        data: Arc::clone(&p.data),
        gain: p.gain,
        info: p.info.clone(),
        format: p.format.clone(),
        premium: p.premium,
        length: p.duration_seconds,
        find_time: p.find_time,
        start_time: p.start_time,
        direct: p.direct,
    };
    if !play {
        match &result {
            // Kept here too: should the player not take it (another format),
            // it is played from here, fetched once.
            Ok(prepared) => {
                shared.to_hear(&video_id, |song| {
                    song.sound = Arc::downgrade(&prepared.data)
                });
                shared.send(Event::ReadyAhead {
                    entry,
                    video_id: video_id.clone(),
                    ready: ready(prepared),
                });
                drop(result);
                hear(shared, &video_id).await;
            }
            // A song that could not be made ready ahead is tried again when
            // it is played, rather than failing from memory.
            Err(_) => {
                let mut guard = shared.prepared.lock().await;
                let (cells, order) = &mut *guard;
                cells.remove(&video_id);
                order.retain(|v| v != &video_id);
            }
        }
        return;
    }
    // Handed to the player: no need to keep it here.
    {
        let mut guard = shared.prepared.lock().await;
        let (cells, order) = &mut *guard;
        cells.remove(&video_id);
        order.retain(|v| v != &video_id);
    }
    if let Err(failure) = &result
        && !failure.song_only
    {
        log::warn!("preparing a song failed: {}", failure.message);
    }
    if let Ok(prepared) = &result {
        shared.to_hear(&video_id, |song| {
            song.sound = Arc::downgrade(&prepared.data)
        });
    }
    let result = result.map(|p| ready(&p));
    shared.send(Event::Prepared {
        entry,
        video_id: video_id.clone(),
        result,
    });
    hear(shared, &video_id).await;
}

async fn up_next(shared: &Shared, video_id: String, playlist_id: Option<String>, queue: u64) {
    let result = if shared.demo {
        let (tracks, title) = demo::up_next(&video_id);
        // A radio or a mix (`RD...`) has chips; a playlist or album none.
        let radio = playlist_id.as_deref().is_none_or(|id| id.starts_with("RD"));
        let chips = if radio {
            demo::radio_chips(&video_id)
        } else {
            Vec::new()
        };
        Ok(ytfast_core::innertube::UpNext {
            tracks,
            title,
            chips,
        })
    } else {
        match shared.preparer().await {
            Some(p) => p
                .session
                .up_next(&video_id, playlist_id.as_deref(), shared.songs_first())
                .await
                .inspect(|found| log_kinds("up next", &found.tracks))
                .map_err(|e| api_error(shared, e)),
            None => Err("Not signed in.".into()),
        }
    };
    // A radio's chips first, so they show with its songs.
    if let Ok(up_next) = &result
        && !up_next.chips.is_empty()
    {
        shared.send(Event::QueueChips {
            queue,
            chips: up_next.chips.clone(),
        });
    }
    shared.send(Event::UpNext {
        video_id,
        playlist_id,
        queue,
        result: result.map(|up_next| (up_next.tracks, up_next.title)),
    });
}

/// Counts, for the log (`--verbose`), what a list came as: no names, no
/// IDs. They tell whether an account's lists bring music videos.
fn log_kinds(list: &str, tracks: &[Track]) {
    let paired = tracks.iter().filter(|t| {
        t.more
            .as_ref()
            .is_some_and(|more| more.counterpart.is_some())
    });
    log::info!(
        "{list}: {} rows, {} with a pair, {} videos",
        tracks.len(),
        paired.count(),
        tracks.iter().filter(|t| t.is_video()).count()
    );
}

/// A radio tuned by one of its chips: one `next` request, as YouTube
/// Music's own chip asks it.
async fn tune_radio(
    shared: &Shared,
    video_id: String,
    playlist_id: String,
    params: Option<String>,
    queue: u64,
    ticket: u64,
) {
    let result = if shared.demo {
        Ok(demo::tuned_radio(&video_id, &playlist_id))
    } else {
        match shared.preparer().await {
            Some(p) => p
                .session
                .tuned_radio(
                    &video_id,
                    &playlist_id,
                    params.as_deref(),
                    shared.songs_first(),
                )
                .await
                .inspect(|tracks| log_kinds("a tuned radio", tracks))
                .map_err(|e| api_error(shared, e)),
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::RadioTuned {
        queue,
        ticket,
        playlist_id,
        result,
    });
}

async fn suggest(shared: &Shared, text: String) {
    let found = if shared.demo {
        demo::suggestions(&text)
    } else if let Some(p) = shared.preparer().await {
        p.session
            .search_suggestions(&text)
            .await
            .unwrap_or_else(|e| {
                log::info!("search suggestions did not load: {e}");
                Default::default()
            })
    } else {
        Default::default()
    };
    shared.send(Event::Suggestions(text, found));
}

async fn playlist_queue(
    shared: &Shared,
    playlist_id: String,
    mode: crate::app::QueueMode,
    ticket: u64,
) {
    let result = if shared.demo {
        Ok(demo::playlist_songs(&playlist_id, shared.songs_first()))
    } else {
        match shared.preparer().await {
            Some(p) => p
                .session
                .playlist_queue(&playlist_id, shared.songs_first())
                .await
                .inspect(|tracks| log_kinds("a list to queue", tracks))
                .map_err(|e| api_error(shared, e)),
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::PlaylistQueue {
        playlist_id,
        mode,
        ticket,
        result,
    });
}

async fn report(shared: &Shared, url: String) {
    if shared.demo {
        return;
    }
    if let Some(p) = shared.preparer().await {
        match p.session.send_report(&url).await {
            Ok(status) if status < 300 => {}
            Ok(status) => log::warn!("a History report got HTTP {status}"),
            Err(e) => log::warn!("a History report failed: {e}"),
        }
    }
}

/// How many pictures may be asked for after one, while it waits, before it
/// is taken for scrolled past: more than a window shows at once.
const STALE_PICTURES: usize = 40;

/// How many covers download at once.
const PICTURES_AT_ONCE: usize = 6;

/// The largest side a picture is kept at. Covers are drawn at most this
/// big (the player page's); larger pictures only cost memory.
const IMAGE_SIDE: u32 = 544;
/// The same for an artist's wide picture, drawn across the page.
const WIDE_IMAGE_SIDE: u32 = 1280;

/// The most songs whose details are kept.
const MAX_DETAILS: usize = 50;

/// What YouTube says about a song: the account's like, and where its
/// lyrics and related songs are. Asked once per song (the website asks
/// the same when a song starts); a failure is asked again next time.
async fn details(
    shared: &Shared,
    session: &Session,
    video_id: &str,
) -> Result<SongDetails, ApiError> {
    let cell = {
        let mut cells = shared.details.lock().await;
        if cells.len() >= MAX_DETAILS && !cells.contains_key(video_id) {
            cells.clear();
        }
        Arc::clone(cells.entry(video_id.to_string()).or_default())
    };
    cell.get_or_try_init(|| session.song_details(video_id, None))
        .await
        .cloned()
}

/// A song's details, when it starts (its like) or is about to in the
/// video mode (its video). Always answers [`Event::SongVideo`], which the
/// video mode may be waiting for.
async fn song_started(shared: &Shared, video_id: String) {
    if shared.demo {
        // Most made-up songs have a made-up video (itself); some none.
        let video = demo::has_video(&video_id).then(|| VideoPair {
            video: video_id.clone(),
            segments: Vec::new(),
        });
        shared.send(Event::SongVideo(video_id, Ok(video)));
        return;
    }
    let Some(p) = shared.preparer().await else {
        shared.send(Event::SongVideo(video_id, Err("Not signed in.".into())));
        return;
    };
    match details(shared, &p.session, &video_id).await {
        Ok(found) => {
            shared.send(Event::SongVideo(video_id.clone(), Ok(found.video.clone())));
            if found.explicit {
                shared.send(Event::Explicit(video_id.clone()));
            }
            if found.song.is_some() {
                shared.send(Event::SongOf(video_id.clone(), Ok(found.song.clone())));
            }
            if let Some(menu) = found.menu.clone() {
                shared.send(Event::SongMenu(video_id.clone(), menu));
            }
            if let Some(rating) = found.like {
                shared.send(Event::Liked(video_id, like_state(rating)));
            }
        }
        Err(e) => {
            log::info!("the song's details did not load: {e}");
            shared.send(Event::SongVideo(video_id, Err(e.to_string())));
        }
    }
}

/// The song of a music video that is about to play, from the video's own
/// details (kept, so its play asks nothing again). Always answers
/// [`Event::SongOf`], which the queue may be waiting for.
async fn song_of(shared: &Shared, video_id: String) {
    let result = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        Ok(demo::song_of(&video_id))
    } else {
        match shared.preparer().await {
            Some(p) => match details(shared, &p.session, &video_id).await {
                Ok(found) => {
                    log::info!(
                        "a music video's song: {}",
                        if found.song.is_some() {
                            "found"
                        } else {
                            "none"
                        }
                    );
                    if found.explicit {
                        shared.send(Event::Explicit(video_id.clone()));
                    }
                    Ok(found.song)
                }
                Err(e) => Err(api_error(shared, e)),
            },
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::SongOf(video_id, result));
}

/// A song's credits ("View song credits"), from their page.
async fn credits(shared: &Shared, page: String) {
    let result = if shared.demo {
        Ok(demo::credits(&page))
    } else {
        match shared.preparer().await {
            Some(p) => p
                .session
                .credits(&page)
                .await
                .map_err(|e| api_error(shared, e)),
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::Credits(page, result));
}

async fn collaborators(shared: &Shared, playlist_id: String, panel: String) {
    let result = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        Ok(Some(demo::collaboration(&playlist_id)))
    } else {
        match shared.preparer().await {
            // A refusal here is no word on the sign-in.
            Some(p) => p.session.collaboration(&panel).await.map_err(|e| {
                log::warn!("a playlist's people could not be read: {e}");
                plain(&e).to_string()
            }),
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::Collaborators {
        playlist_id,
        result,
    });
}

/// How often an invite link is asked for while a playlist just made, or
/// just made Unlisted, settles at YouTube (it refuses with HTTP 400 or 409
/// for up to about 20 s), and how far apart.
const INVITE_TRIES: usize = 6;
const INVITE_PAUSE: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether an invite refused with `status` on try number `tried` is asked
/// for again.
fn ask_again(status: u16, tried: usize, settling: bool) -> bool {
    settling && matches!(status, 400 | 409) && tried < INVITE_TRIES
}

async fn share(shared: &Shared, playlist_id: String, change: ShareChange) {
    let result = if shared.demo {
        if matches!(change, ShareChange::Invite { unlist: true, .. }) {
            shared.send(Event::Unlisted(playlist_id.clone()));
        }
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        Ok(demo::share(change))
    } else {
        match shared.preparer().await {
            Some(p) => share_on(shared, &p.session, &playlist_id, change)
                .await
                .map_err(|e| match e {
                    ApiError::Http {
                        status: 400 | 403 | 409,
                        ..
                    } => {
                        log::warn!("YouTube Music: {e}");
                        "YouTube Music did not take that. Try again in a minute.".into()
                    }
                    e => api_error(shared, e),
                }),
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::Shared {
        playlist_id,
        change,
        result,
    });
}

async fn share_on(
    shared: &Shared,
    session: &Session,
    playlist_id: &str,
    change: ShareChange,
) -> Result<Option<InviteLink>, ApiError> {
    match change {
        ShareChange::Stop => session.stop_collaborating(playlist_id).await.map(|()| None),
        ShareChange::CloseInvites => session.close_invites(playlist_id).await.map(|()| None),
        ShareChange::Invite { unlist, settling } => {
            if unlist {
                session.set_privacy(playlist_id, Privacy::Unlisted).await?;
                // Told at once: the link may still be refused, and the
                // window must not go on saying that nobody else can open it.
                shared.send(Event::Unlisted(playlist_id.to_string()));
            }
            let mut tried = 1;
            loop {
                match session.invite_collaborators(playlist_id).await {
                    Err(ApiError::Http { status, .. }) if ask_again(status, tried, settling) => {
                        tried += 1;
                        tokio::time::sleep(INVITE_PAUSE).await;
                    }
                    result => return result.map(Some),
                }
            }
        }
    }
}

/// Joins a playlist. YouTube also says "not signed in" to an account that is
/// in it already and for a link that ended: never a word on the sign-in
/// here, so the sign-in screen is not shown for it.
async fn join(shared: &Shared, playlist_id: String, invite: InviteToken) {
    let result = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        demo::join(&invite)
    } else {
        match shared.preparer().await {
            Some(p) => p
                .session
                .join_playlist(&playlist_id, &invite)
                .await
                .map_err(|e| {
                    log::warn!("a playlist was not joined: {e}");
                    join_refused(&e)
                }),
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::Joined {
        playlist_id,
        result,
    });
}

/// Why a playlist was not joined, in words for the window.
fn join_refused(error: &ApiError) -> String {
    match error {
        ApiError::Http { .. } | ApiError::SignedOut => {
            "You are in this playlist already, or its link no longer works."
        }
        other => plain(other),
    }
    .to_string()
}

/// The picture of a video playing in the video mode: found the fast way
/// (it was, with its sound), then downloaded as it plays, and stopped
/// when the window lets it go (`stream::fetch` holds it weakly).
async fn video(shared: &Shared, entry: u64, video_id: String) {
    let answer = |result| shared.send(Event::Video { entry, result });
    if shared.demo {
        answer(Ok(None));
        return;
    }
    let Some(preparer) = shared.preparer().await else {
        answer(Err("Not signed in.".into()));
        return;
    };
    let Some(direct) = preparer.direct.clone() else {
        answer(Err(
            "Videos need YTFast's fast way of finding songs (Settings).".into(),
        ));
        return;
    };
    let found = match direct.find(&video_id).await {
        Ok(found) => found,
        Err(e) => {
            log::warn!("a video was not found: {e}");
            answer(Err("This video could not be found.".into()));
            return;
        }
    };
    let Some(picture) = found.video else {
        answer(Err("This video has no picture YTFast can show.".into()));
        return;
    };
    let data = SongData::new_on_disk(picture.source.size);
    let (http, source, wanted) = (
        preparer.download.clone(),
        picture.source.clone(),
        Arc::downgrade(&data),
    );
    tokio::spawn(async move {
        match ytfast_core::stream::fetch(&http, &source, wanted).await {
            Ok(_) => {}
            Err(e) => log::warn!("a video's download stopped: {e}"),
        }
    });
    answer(Ok(Some(data)));
}

pub(crate) fn like_state(rating: Rating) -> crate::app::LikeState {
    match rating {
        Rating::Like => crate::app::LikeState::Liked,
        Rating::Dislike => crate::app::LikeState::Disliked,
        Rating::Indifferent => crate::app::LikeState::Neutral,
    }
}

pub(crate) fn rating(like: crate::app::LikeState) -> Rating {
    match like {
        crate::app::LikeState::Liked => Rating::Like,
        crate::app::LikeState::Disliked => Rating::Dislike,
        crate::app::LikeState::Neutral => Rating::Indifferent,
    }
}

async fn lyrics(
    shared: &Shared,
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration: Option<f64>,
) {
    let mut as_found = None;
    let found = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        Some(demo::lyrics(&video_id))
    } else if let Some(p) = shared.preparer().await {
        let song = Song {
            video_id: &video_id,
            title: &title,
            artist: &artist,
            album: album.as_deref(),
            duration,
        };
        let (lyrics, genre) = find_lyrics(shared, &p.session, &song).await;
        // Musixmatch named the song's genre: Radar keeps it.
        if let Some(genre) = genre {
            shared.send(Event::Genre {
                video_id: video_id.clone(),
                genre: Some(genre),
                settled: true,
            });
        }
        as_found = lyrics.clone().filter(|lyrics| lyrics.synced);
        lyrics.map(crate::lyrics::Lyrics::from)
    } else {
        None
    };
    shared.send(Event::Lyrics(video_id.clone(), found));
    if as_found.is_some() {
        shared.to_hear(&video_id, |song| song.lyrics = as_found);
        hear(shared, &video_id).await;
    }
}

/// Puts a song's lyrics in time by listening to it
/// ([`ytfast_core::hear`]), once both are here: asked when either comes.
/// The lyrics show meanwhile with the times they came with.
async fn hear(shared: &Shared, video_id: &str) {
    let (mut lyrics, data) = loop {
        let Some((lyrics, data)) = shared.heard_of(video_id) else {
            return;
        };
        if data.failure().is_some() {
            return;
        }
        if data.is_complete() {
            break (lyrics, data);
        }
        drop(data);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    };
    let _one = shared.ear.lock().await;
    // (Done meanwhile, when both came at once.)
    if shared.heard_of(video_id).is_none() {
        return;
    }
    let started = std::time::Instant::now();
    let heard = tokio::task::spawn_blocking(move || {
        let fits = ytfast_core::hear::listen(&data)?.fit(&mut lyrics);
        fits.then_some(lyrics)
    });
    let heard = heard.await.ok().flatten();
    shared.to_hear(video_id, |song| song.lyrics = None);
    if let Some(lyrics) = heard {
        log::info!(
            "lyrics put in time by the song in {:.1?}",
            started.elapsed()
        );
        let mut lyrics = crate::lyrics::Lyrics::from(lyrics);
        lyrics.heard = true;
        shared.send(Event::LyricsHeard(video_id.to_string(), lyrics));
    }
}

/// The song whose lyrics are wanted.
struct Song<'a> {
    video_id: &'a str,
    title: &'a str,
    artist: &'a str,
    album: Option<&'a str>,
    duration: Option<f64>,
}

/// How long Musixmatch may take to answer for a song's lyrics (two
/// requests, and the first time a session of its own), and LRCLIB when
/// there are lyrics to show without it. Lyrics come without them after
/// that.
const LYRICS_PATIENCE: std::time::Duration = std::time::Duration::from_secs(4);

/// The best lyrics found for the song (`ytfast_core::lyrics::choose`):
/// Musixmatch, YouTube Music and LRCLIB are asked at once, and LRCLIB is
/// waited for only when the other two do not settle it. The song
/// Musixmatch finds stays with whichever lyrics show, for people's
/// translation of them. With the song's genre, when Musixmatch named it.
async fn find_lyrics(
    shared: &Shared,
    session: &Session,
    song: &Song<'_>,
) -> (Option<ytfast_core::lyrics::Lyrics>, Option<String>) {
    use ytfast_core::lyrics::{Sources, choose, same_words};
    let musixmatch = async {
        // Without the song's length, Musixmatch's song could be another
        // version of it.
        let (Some(client), Some(duration)) = (&shared.musixmatch, song.duration) else {
            return None;
        };
        let found = client.find(song.title, song.artist, song.album, duration);
        match tokio::time::timeout(LYRICS_PATIENCE, found).await {
            Ok(Ok(found)) => found,
            Ok(Err(e)) => {
                log::info!("Musixmatch did not answer: {e}");
                None
            }
            Err(_) => {
                log::info!("Musixmatch did not answer in time");
                None
            }
        }
    };
    let asked = tokio::time::Instant::now();
    let both = async { tokio::join!(musixmatch, youtube_lyrics(shared, session, song.video_id)) };
    let lrclib = ytfast_core::lrclib::find(
        &shared.download,
        song.title,
        song.artist,
        song.album,
        song.duration,
    );
    tokio::pin!(both, lrclib);
    let mut answered = None;
    let (found, youtube) = loop {
        tokio::select! {
            found = &mut both => break found,
            records = &mut lrclib, if answered.is_none() => answered = Some(records),
        }
    };
    let (mut words, mut genre, mut unsure, mut on_musixmatch) = (None, None, false, None);
    if let Some(found) = found {
        (words, genre, unsure) = (found.lyrics, found.genre, found.another_artist);
        on_musixmatch = Some(found.song);
    }
    // Word by word, and the song's own words: nothing better can come.
    let settled = matches!((&words, &youtube), (Some(words), Some(own)) if same_words(words, own));
    if answered.is_none() && !settled {
        let showable = words.is_some() || youtube.as_ref().is_some_and(|l| l.synced);
        answered = if showable {
            let records = tokio::time::timeout_at(asked + LYRICS_PATIENCE, lrclib).await;
            records.ok()
        } else {
            Some(lrclib.await)
        };
    }
    let records = match answered {
        Some(Ok(records)) => records,
        Some(Err(e)) => {
            log::info!("LRCLIB did not answer: {e}");
            Vec::new()
        }
        None => Vec::new(),
    };
    let on_musixmatch = on_musixmatch.map(|song| (song, words.clone()));
    let mut lyrics = choose(Sources {
        musixmatch: words,
        musixmatch_unsure: unsure,
        youtube,
        lrclib: records,
    });
    // Another version's translations are not this one's.
    if let (Some(lyrics), Some((on_musixmatch, words))) = (&mut lyrics, on_musixmatch)
        && words.map_or(!unsure, |words| same_words(&words, lyrics))
    {
        lyrics.musixmatch = Some(on_musixmatch);
    }
    (lyrics, genre)
}

/// YouTube Music's own lyrics: timed by the line, or plain.
async fn youtube_lyrics(
    shared: &Shared,
    session: &Session,
    video_id: &str,
) -> Option<ytfast_core::lyrics::Lyrics> {
    match details(shared, session, video_id).await {
        Ok(SongDetails {
            lyrics_id: Some(id),
            ..
        }) => session.lyrics(&id).await.unwrap_or_else(|e| {
            log::info!("YouTube Music's lyrics did not load: {e}");
            None
        }),
        Ok(_) => None,
        Err(e) => {
            log::info!("the song's details did not load: {e}");
            None
        }
    }
}

/// A song's lyrics in English, and in Latin letters when written in
/// another script (`translate.rs`): people's translation and rōmaji from
/// Musixmatch when it has them, else Google Translate's.
async fn translate(
    shared: &Shared,
    video_id: String,
    lines: Vec<String>,
    musixmatch: Option<ytfast_core::musixmatch::Song>,
) {
    use crate::lyrics::TRANSLATE_TO;
    let result = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        Ok(demo::translation(&lines))
    } else {
        let (client, song) = (shared.musixmatch.as_ref(), musixmatch.as_ref());
        let peoples = |language: &'static str| async move {
            let (Some(client), Some(song)) = (client, song) else {
                return None;
            };
            // Rōmaji only for Japanese.
            let wanted = song.may_have(language)
                && (language != "rj" || song.language.as_deref() == Some("ja"));
            if !wanted {
                return None;
            }
            client
                .translation(song.track_id, language)
                .await
                .inspect_err(|e| log::info!("Musixmatch's translation did not load: {e}"))
                .ok()
                .filter(|pairs| !pairs.is_empty())
        };
        let (translation, latin) = tokio::join!(peoples(TRANSLATE_TO), peoples("rj"));
        let peoples = ytfast_core::translate::Peoples {
            translation: translation.as_deref(),
            latin: latin.as_deref(),
        };
        let http = shared
            .translator
            .get_or_init(ytfast_core::translate::client);
        ytfast_core::translate::translate(http, &lines, TRANSLATE_TO, peoples)
            .await
            .inspect_err(|e| log::info!("lyrics were not translated: {e}"))
    };
    shared.send(Event::Translated(video_id, result));
}

async fn related(shared: &Shared, video_id: String) {
    let result = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        Ok(demo::related(&video_id))
    } else if let Some(p) = shared.preparer().await {
        match details(shared, &p.session, &video_id).await {
            Ok(SongDetails {
                related_id: Some(id),
                ..
            }) => p
                .session
                .page(&id, None)
                .await
                .map_err(|e| api_error(shared, e)),
            Ok(_) => Err("YouTube Music has nothing related to this song.".into()),
            Err(e) => Err(api_error(shared, e)),
        }
    } else {
        Err("Not signed in.".into())
    };
    shared.send(Event::Related(video_id, result));
}

/// Makes Radar: YouTube asked what it chooses from (at most ten requests,
/// one at a time), then chosen by what the listener did. The demo chooses
/// from made-up radios and artists.
async fn radar(shared: &Shared, build: u64, mut listening: ytfast_core::radar::Listening) {
    use ytfast_core::radar;
    let now = radar::now();
    let result = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let found = demo::radar_found(&listening, now);
        listening.take_account(&found.account, now);
        Ok(radar::rank(&listening, &found, now))
    } else if let Some(p) = shared.preparer().await {
        match radar::gather(&p.session, &mut listening, now).await {
            Ok(found) => Ok(radar::rank(&listening, &found, now)),
            Err(e) => Err(api_error(shared, e)),
        }
    } else {
        Err("Not signed in.".into())
    };
    shared.send(Event::Radar { build, result });
}

async fn records(shared: &Shared, computer: &str, ask: crate::records::Ask) {
    use crate::records::{Ask, Told};
    let told = if shared.demo {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        match ask {
            Ask::Unlink => Told::Unlinked { removed: true },
            Ask::Code => Told::Code("ytfast-link-demo".into()),
            Ask::Link { .. } | Ask::Sync { .. } => Told::Records {
                others: Vec::new(),
                wrote: true,
            },
        }
    } else {
        shared.records.answer(computer, ask).await
    };
    shared.send(Event::Records(told));
}

/// What Radar's playlist says of itself.
const RADAR_PLAYLIST_ABOUT: &str = "New music and old favourites, chosen by YTFast.";

/// Radar's playlist with these songs: its page read once for the rows there,
/// the new songs added, then the old rows taken out (so a failure between
/// leaves too many songs, not none).
async fn radar_playlist(
    shared: &Shared,
    playlist_id: Option<String>,
    named: bool,
    songs: Vec<String>,
) {
    let result = async {
        if shared.demo {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            return Ok("demo-playlist-Radar".to_string());
        }
        let Some(p) = shared.preparer().await else {
            return Err("Not signed in.".to_string());
        };
        let session = &p.session;
        let told = |e| api_error(shared, e);
        // The one there, unless it was deleted, or is another of the
        // listener's own that has its name.
        let mut there = None;
        if let Some(id) = playlist_id {
            match session.page(&format!("VL{id}"), None).await {
                Ok(page) => {
                    let header = page.header.as_ref();
                    let ours = header.is_some_and(|header| {
                        header.editable && (!named || header.description == RADAR_PLAYLIST_ABOUT)
                    });
                    there = ours.then_some((id, page));
                }
                Err(ApiError::Http {
                    status: 400 | 404, ..
                }) => {}
                Err(e) => return Err(told(e)),
            }
        }
        let Some((playlist_id, page)) = there else {
            return session
                .create_playlist(
                    crate::app::RADAR_PLAYLIST,
                    RADAR_PLAYLIST_ABOUT,
                    Privacy::Private,
                    &songs,
                    None,
                )
                .await
                .map_err(told);
        };
        let rows: Vec<(String, String)> = page
            .tracks()
            .into_iter()
            .filter_map(|t| Some((t.video_id.clone(), t.set_video_id.clone()?)))
            .collect();
        session
            .add_to_playlist(&playlist_id, &songs, None)
            .await
            .map_err(told)?;
        session
            .remove_from_playlist(&playlist_id, &rows)
            .await
            .map_err(told)?;
        Ok(playlist_id)
    }
    .await;
    shared.send(Event::RadarPlaylist(result));
}

/// The pause between two songs' genres asked for together
/// ([`Request::Genres`]).
const GENRES_PAUSE: std::time::Duration = std::time::Duration::from_millis(1500);

/// A song's genre, from Musixmatch: one request.
async fn genre(shared: &Shared, track: Track) {
    let (genre, settled) = if shared.demo {
        (demo::genre(&track.artists), true)
    } else if let Some(client) = &shared.musixmatch {
        let artist = track
            .artists
            .split([',', '&'])
            .next()
            .unwrap_or_default()
            .trim();
        match client
            .genre(&track.title, artist, track.album.as_deref())
            .await
        {
            Ok(genre) => (genre, true),
            Err(e) => {
                log::info!("Musixmatch did not say a song's genre: {e}");
                (None, false)
            }
        }
    } else {
        (None, false)
    };
    shared.send(Event::Genre {
        video_id: track.video_id,
        genre,
        settled,
    });
}

/// The radio of a song played in Radar's station: its songs only.
async fn station_radio(shared: &Shared, station: u64, video_id: String) {
    let result = if shared.demo {
        Ok(demo::up_next(&video_id)
            .0
            .into_iter()
            .filter(|t| t.kind == ytfast_core::read::TrackKind::Song)
            .collect())
    } else {
        match shared.preparer().await {
            Some(p) => p
                .session
                .radio_songs(&video_id)
                .await
                .map_err(|e| api_error(shared, e)),
            None => Err("Not signed in.".into()),
        }
    };
    shared.send(Event::StationRadio {
        station,
        video_id,
        result,
    });
}

async fn edit(shared: &Shared, change: Edit) {
    if shared.demo {
        if let Edit::CreatePlaylist {
            title, collaborate, ..
        } = &change
        {
            let made = collaborate.then(|| Event::MadeToShare {
                playlist_id: "demo-playlist-Picnic".into(),
                title: title.clone(),
            });
            shared.send(Event::Edited(change));
            made.into_iter().for_each(|event| shared.send(event));
        }
        return;
    }
    let Some(p) = shared.preparer().await else {
        shared.send(Event::EditFailed(change, "Not signed in.".into()));
        return;
    };
    let session = &p.session;
    // A playlist made with Collaborate on, once it is there.
    let mut made = None;
    let result = match &change {
        Edit::Rate { video_id, like } => session.rate_song(video_id, rating(*like)).await,
        Edit::AddToPlaylist {
            playlist_id,
            video_ids,
            source,
            ..
        } => {
            session
                .add_to_playlist(playlist_id, video_ids, source.as_deref())
                .await
        }
        Edit::RemoveFromPlaylist {
            playlist_id, songs, ..
        } => session.remove_from_playlist(playlist_id, songs).await,
        Edit::CreatePlaylist {
            title,
            description,
            privacy,
            video_ids,
            source,
            collaborate,
        } => session
            .create_playlist(title, description, *privacy, video_ids, source.as_deref())
            .await
            .map(|playlist_id| {
                made = collaborate.then(|| Event::MadeToShare {
                    playlist_id,
                    title: title.clone(),
                });
            }),
        Edit::RenamePlaylist {
            playlist_id,
            name,
            description,
            privacy,
        } => {
            session
                .edit_playlist_details(playlist_id, name, description, *privacy)
                .await
        }
        Edit::Voting {
            playlist_id,
            voting,
        } => session.set_voting(playlist_id, *voting).await,
        Edit::KeepOrder { playlist_id, order } => session.set_order(playlist_id, *order).await,
        Edit::DeletePlaylist { playlist_id } => session.delete_playlist(playlist_id).await,
        Edit::Save { playlist_id, save } => session.save_to_library(playlist_id, *save).await,
        Edit::Subscribe {
            channel_id,
            subscribe,
        } => session.subscribe(channel_id, *subscribe).await,
        Edit::ForgetSearch { token, .. } => session.forget_search(token).await,
        Edit::Feedback { token, .. } => session.feedback(token).await,
    };
    match result {
        Ok(()) => {
            shared.send(Event::Edited(change));
            made.into_iter().for_each(|event| shared.send(event));
        }
        Err(e) => {
            let theirs = matches!(
                &change,
                Edit::AddToPlaylist { theirs: true, .. }
                    | Edit::RemoveFromPlaylist { theirs: true, .. }
            );
            let message = if theirs && matches!(e, ApiError::SignedOut) {
                log::warn!("a playlist someone else made was not changed: {e}");
                "YouTube Music did not take that. You may no longer be in this playlist.".into()
            } else {
                api_error(shared, e)
            };
            shared.send(Event::EditFailed(change, message));
        }
    }
}

async fn image(shared: &Shared, url: String) {
    if shared.demo {
        shared.send(Event::Image(
            url.clone(),
            Some(Picture::new(demo::cover(&url))),
        ));
        return;
    }
    // Downloaded before: decoded again from memory, at once. (Those the
    // last run kept are read first.)
    shared.covers_kept().await;
    let kept = shared
        .picture_files
        .lock()
        .ok()
        .and_then(|mut files| files.get(&url));
    if let Some(file) = kept {
        let Ok(_permit) = shared.decodes.acquire().await else {
            return;
        };
        let side = picture_side(&url);
        let picture =
            tokio::task::spawn_blocking(move || decode_picture(&file, side).map(Picture::new))
                .await
                .ok()
                .flatten();
        shared.send(Event::Image(url, picture));
        return;
    }
    for skipped in shared.pictures.add(url) {
        shared.send(Event::ImageSkipped(skipped));
    }
}

/// Covers waiting to be downloaded, taken the newest first: after a fast
/// scroll, the covers on screen (asked for last) come before those
/// scrolled past, which waited behind them before (a second, on the
/// owner's Home, with the page still). One that more than
/// [`STALE_PICTURES`] newer ones have passed has scrolled past and is
/// skipped: the window asks again if it shows once more.
#[derive(Default)]
struct PictureLine {
    /// In the order they were asked for.
    waiting: std::sync::Mutex<Vec<String>>,
    more: tokio::sync::Notify,
}

impl PictureLine {
    /// Puts `url` in line; the ones it pushes out of the line, skipped.
    fn add(&self, url: String) -> Vec<String> {
        let mut skipped = Vec::new();
        if let Ok(mut waiting) = self.waiting.lock() {
            waiting.push(url);
            let over = waiting.len().saturating_sub(STALE_PICTURES);
            skipped.extend(waiting.drain(..over));
        }
        self.more.notify_one();
        skipped
    }

    /// The cover asked for last, if any waits.
    fn take(&self) -> Option<String> {
        self.waiting.lock().ok()?.pop()
    }
}

/// One of the [`PICTURES_AT_ONCE`] downloads of covers, for as long as
/// YTFast runs: each takes the newest cover waiting. A download that stops
/// part way does not stop the ones after it.
async fn picture_worker(shared: Arc<Shared>) {
    loop {
        let Some(url) = shared.pictures.take() else {
            shared.pictures.more.notified().await;
            continue;
        };
        let worker = Arc::clone(&shared);
        if let Err(e) = tokio::spawn(async move { download_picture(&worker, url).await }).await
            && e.is_panic()
        {
            log::error!("a cover's download stopped part way: {e}");
        }
    }
}

/// Downloads the cover at `url`, decodes it and hands it to the window.
async fn download_picture(shared: &Shared, url: String) {
    let bytes = match shared
        .download
        .get(&url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
    {
        Ok(response) => response.bytes().await.ok(),
        Err(_) => None,
    };
    let side = picture_side(&url);
    let picture = match bytes {
        Some(bytes) => {
            let file: Arc<[u8]> = Arc::from(bytes.as_ref());
            let decoded = {
                let file = Arc::clone(&file);
                tokio::task::spawn_blocking(move || decode_picture(&file, side).map(Picture::new))
                    .await
                    .ok()
                    .flatten()
            };
            // Kept only once it decodes: a broken one is asked for again.
            if decoded.is_some()
                && let Ok(mut files) = shared.picture_files.lock()
            {
                files.keep(url.clone(), file);
            }
            decoded
        }
        None => None,
    };
    shared.send(Event::Image(url, picture));
}

/// The cover at `url` made into a Better Lyrics look's background: from
/// the covers kept in memory when it is there (it is, once it showed),
/// else downloaded, then decoded and toned by `recipe`.
async fn backdrop(
    shared: &Shared,
    url: String,
    look: crate::theme::Theme,
    recipe: crate::better_lyrics::Recipe,
) {
    let file: Option<Arc<[u8]>> = if shared.demo {
        None
    } else {
        let kept = shared
            .picture_files
            .lock()
            .ok()
            .and_then(|mut files| files.get(&url));
        match kept {
            Some(file) => Some(file),
            None => match shared
                .download
                .get(&url)
                .send()
                .await
                .and_then(|r| r.error_for_status())
            {
                Ok(response) => response.bytes().await.ok().map(|b| Arc::from(b.as_ref())),
                Err(_) => None,
            },
        }
    };
    let demo = shared.demo.then(|| demo::cover(&url));
    let image = tokio::task::spawn_blocking(move || {
        let cover = match (demo, file) {
            (Some(cover), _) => Some(cover),
            (None, Some(file)) => decode_picture(&file, recipe.side * 2),
            (None, None) => None,
        }?;
        Some(crate::better_lyrics::tone(&cover, &recipe))
    })
    .await
    .ok()
    .flatten();
    shared.send(Event::Backdrop { url, look, image });
}

/// The largest side the picture at `url` is kept at: an artist's wide
/// picture (asked for cropped, `-p`) is drawn across the page; covers are
/// never drawn larger than the player page's.
fn picture_side(url: &str) -> u32 {
    if url.contains("-p-l90-rj") {
        WIDE_IMAGE_SIDE
    } else {
        IMAGE_SIDE
    }
}

fn decode_picture(bytes: &[u8], side: u32) -> Option<egui::ColorImage> {
    let picture = image::load_from_memory(bytes).ok()?;
    let picture = if picture.width() > side || picture.height() > side {
        picture.thumbnail(side, side)
    } else {
        picture
    };
    let rgba = picture.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ytfast_core::ytdlp::YtDlpError;

    fn failed(details: &str) -> YtDlpError {
        YtDlpError::Failed {
            summary: "That browser's sign-in data was not found.".into(),
            details: details.into(),
        }
    }

    #[test]
    fn an_invite_is_asked_for_again_only_while_a_playlist_settles() {
        assert!(ask_again(400, 1, true) && ask_again(409, INVITE_TRIES - 1, true));
        assert!(!ask_again(400, INVITE_TRIES, true));
        assert!(!ask_again(400, 1, false));
        assert!(!ask_again(403, 1, true));
    }

    /// YouTube answers a refused join as if nobody were signed in.
    #[test]
    fn a_refused_join_says_why() {
        let refused = ApiError::Http {
            status: 401,
            message: "refused".into(),
        };
        assert!(join_refused(&refused).contains("already"));
        assert!(join_refused(&ApiError::Network("x".into())).contains("internet"));
    }

    /// An account without Premium has the same trouble with every song: the
    /// queue stops there and says so, rather than run through.
    #[test]
    fn needing_premium_stops_the_queue() {
        let failure = classify(PrepareError::NeedsPremium);
        assert!(!failure.song_only);
        assert!(failure.message.contains("needs YouTube Music Premium"));
    }

    /// On a Mac without Full Disk Access, a browser's data that cannot be
    /// found or read is put down to that, whichever the browser, in words
    /// that bring up the sign-in screen's Open Full Disk Access button.
    #[test]
    fn missing_full_disk_access_is_named_for_every_browser() {
        let missing = failed("ERROR: could not find chrome cookies database in \"/x\"");
        for browser in Browser::ALL {
            let said = sign_in_problem(&missing, browser, Some(false));
            assert!(said.contains("Full Disk Access is not given"), "{said}");
            assert!(said.contains(browser.label()), "{said}");
        }
        // With it, or where it cannot be told (Windows), yt-dlp's own words.
        for access in [Some(true), None] {
            assert_eq!(
                sign_in_problem(&missing, Browser::Chrome, access),
                "That browser's sign-in data was not found."
            );
        }
        // Another problem is never put down to it.
        let other = failed("ERROR: Sign in to confirm you're not a bot");
        assert!(!sign_in_problem(&other, Browser::Chrome, Some(false)).contains("Full Disk"));
    }

    /// A song's lyrics are put in time once, by its sound, whichever came
    /// first; and nothing holds on to a song that was let go of.
    #[test]
    fn lyrics_wait_for_the_songs_sound_and_never_hold_it() {
        use std::time::Duration;
        use ytfast_core::lyrics::{LyricLine, Lyrics};
        let folder = tempfile::tempdir().unwrap();
        let (shared, events) = shared(folder.path());
        let tone = include_bytes!("../../ytfast-core/tests/fixtures/long_tone.m4a");
        let line = |n: u64| LyricLine {
            start_ms: Some(n * 1000),
            text: "la la la la".into(),
            ..LyricLine::default()
        };
        let lyrics = Lyrics {
            lines: (0..4).map(line).collect(),
            synced: true,
            ..Lyrics::default()
        };
        let found =
            |shared: &Shared| shared.to_hear("a", |song| song.lyrics = Some(lyrics.clone()));
        let sounds = |shared: &Shared, data: &Arc<SongData>| {
            shared.to_hear("a", |song| song.sound = Arc::downgrade(data));
        };
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            // One without the other: nothing to do, and no waiting.
            found(&shared);
            hear(&shared, "a").await;
            assert!(shared.heard_of("a").is_none());
            // Its sound comes, still downloading: waited for, held weakly.
            let arriving = SongData::new(Some(1 << 20));
            sounds(&shared, &arriving);
            assert!(shared.heard_of("a").is_some());
            let waiting = tokio::spawn({
                let shared = Arc::clone(&shared);
                async move { hear(&shared, "a").await }
            });
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(!waiting.is_finished());
            assert_eq!(Arc::strong_count(&arriving), 1);
            // Skipped: nobody waits any more, and its lyrics stay for the
            // next time it plays.
            drop(arriving);
            tokio::time::timeout(Duration::from_secs(5), waiting)
                .await
                .expect("it stops waiting")
                .unwrap();
            // Played again, all of it here: listened to once.
            let whole = SongData::complete(tone.to_vec());
            sounds(&shared, &whole);
            assert!(shared.heard_of("a").is_some());
            tokio::join!(hear(&shared, "a"), hear(&shared, "a"));
            assert!(shared.heard_of("a").is_none());
            // Only the last few songs are kept.
            found(&shared);
            for n in 0..HEARING {
                shared.to_hear(&format!("song{n}"), |_| {});
            }
            assert!(shared.heard_of("a").is_none());
        });
        let Ok(Event::LyricsHeard(id, now)) = events.try_recv() else {
            panic!("the window has them in time");
        };
        assert!(id == "a" && now.heard && now.synced && now.lines.len() == 4);
        assert!(events.try_recv().is_err(), "once");
    }

    /// Covers download the newest asked for first: after a fast scroll the
    /// ones on screen come before those scrolled past. More than
    /// [`STALE_PICTURES`] waiting push the oldest out, skipped.
    #[test]
    fn covers_download_the_newest_first_and_the_oldest_are_skipped() {
        let line = PictureLine::default();
        for n in 0..STALE_PICTURES {
            assert!(line.add(format!("c{n}")).is_empty());
        }
        // One more pushes out the first asked for.
        assert_eq!(line.add("on screen".into()), ["c0"]);
        assert_eq!(line.take().as_deref(), Some("on screen"));
        let last = STALE_PICTURES - 1;
        assert_eq!(line.take(), Some(format!("c{last}")));
        // The rest, newest first, then nothing.
        let mut rest = Vec::new();
        while let Some(url) = line.take() {
            rest.push(url);
        }
        assert_eq!(rest.len(), STALE_PICTURES - 2);
        assert_eq!(rest.first().map(String::as_str), Some("c38"));
        assert_eq!(rest.last().map(String::as_str), Some("c1"));
    }

    /// Covers' files are kept up to their budget; over it, the one used
    /// longest ago goes first, and using one keeps it.
    #[test]
    fn cover_files_let_go_of_the_one_used_longest_ago() {
        let mut files = PictureFiles::default();
        let file = |n: u8| -> Arc<[u8]> { Arc::from(vec![n; PICTURE_FILES / 4]) };
        files.keep("a".into(), file(1));
        files.keep("b".into(), file(2));
        files.keep("c".into(), file(3));
        // "a" used again: "b" is now the one used longest ago.
        assert_eq!(files.get("a").map(|f| f[0]), Some(1));
        files.keep("d".into(), file(4));
        files.keep("e".into(), file(5));
        assert!(files.bytes <= PICTURE_FILES);
        assert!(files.get("b").is_none());
        for url in ["a", "c", "d", "e"] {
            assert!(files.get(url).is_some(), "{url}");
        }
        // The same address again replaces its file.
        files.keep("e".into(), file(6));
        assert_eq!(files.get("e").map(|f| f[0]), Some(6));
        assert_eq!(files.bytes, PICTURE_FILES);
    }

    fn shared(folder: &Path) -> (Arc<Shared>, mpsc::Receiver<Event>) {
        let folders = Folders::under(&folder.join("cache"), &folder.join("data"), false).unwrap();
        let (events, received) = mpsc::channel();
        let shared = Shared::new(events, Arc::new(|| {}), folders, false);
        (Arc::new(shared), received)
    }

    /// What needs the account waits while a sign-in is under way, and goes
    /// on however it ends; the end of an older one lets nothing go on.
    #[tokio::test]
    async fn what_needs_the_account_waits_for_the_sign_in() {
        let folder = tempfile::tempdir().unwrap();
        let (shared, _events) = shared(folder.path());
        // Nobody signing in: answered at once.
        assert!(shared.preparer().await.is_none());
        let first = Settling::begin(&shared, 1);
        let waiting = {
            let shared = Arc::clone(&shared);
            tokio::spawn(async move { shared.preparer().await.is_none() })
        };
        tokio::task::yield_now().await;
        let second = Settling::begin(&shared, 2);
        drop(first);
        tokio::task::yield_now().await;
        assert!(!waiting.is_finished(), "the second is under way");
        drop(second);
        assert!(waiting.await.unwrap());
    }

    /// Asked for right after a sign-in, a page comes after it.
    #[test]
    fn a_page_asked_for_while_signing_in_comes_after() {
        let folder = tempfile::tempdir().unwrap();
        let folders = Folders::under(&folder.path().join("c"), &folder.path().join("d"), true);
        let (events, received) = mpsc::channel();
        let (requests, receiver) = tokio::sync::mpsc::unbounded_channel();
        let _ = requests.send(Request::SignIn(Browser::Firefox));
        let _ = requests.send(Request::Page {
            route: Route::Library,
            load: 1,
            order: None,
        });
        std::thread::spawn(move || {
            tokio::runtime::Runtime::new().unwrap().block_on(serve(
                receiver,
                events,
                Arc::new(|| {}),
                folders.unwrap(),
                true,
            ));
        });
        let next = || received.recv_timeout(std::time::Duration::from_secs(20));
        assert!(matches!(next(), Ok(Event::SignedIn { .. })));
        assert!(matches!(next(), Ok(Event::Page(Route::Library, 1, Ok(_)))));
        drop(requests);
    }

    /// A real start (`YTFAST_TEST_SIGN_IN` set, on the owner's laptop and
    /// with their word): the browser's sign-in read, Home and the playlists
    /// asked for with it. Says how long each took, and nothing of what they
    /// hold.
    #[test]
    fn a_real_start() {
        if std::env::var_os("YTFAST_TEST_SIGN_IN").is_none() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let mut folders =
            Folders::under(&folder.path().join("c"), &folder.path().join("d"), false).unwrap();
        // The helpers on this computer, which the start uses as they are.
        let own = directories::ProjectDirs::from("", "", "YtFast").unwrap();
        folders.helpers = own.data_local_dir().join("helpers");
        assert!(helpers::installed(&folders.helpers).is_some());
        let started = std::time::Instant::now();
        let (events, received) = mpsc::channel();
        let (requests, receiver) = tokio::sync::mpsc::unbounded_channel();
        let _ = requests.send(Request::SignIn(crate::app::default_browser()));
        for (load, route) in [(1, Route::Home), (2, Route::Library)] {
            let _ = requests.send(Request::Page {
                route,
                load,
                order: None,
            });
        }
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(serve(receiver, events, Arc::new(|| {}), folders, false));
        });
        let mut left = 3;
        while left > 0 {
            let event = received
                .recv_timeout(std::time::Duration::from_secs(50))
                .expect("an answer");
            let what = match event {
                Event::SignedIn { .. } => "signed in".to_string(),
                Event::Page(route, _, Ok(page)) => {
                    assert!(!page.sections.is_empty());
                    format!("{route:?}")
                }
                Event::SignInFailed(_) | Event::SignedOut | Event::Page(_, _, Err(_)) => {
                    panic!("the start failed")
                }
                _ => continue,
            };
            eprintln!("{what}: {:.2} s", started.elapsed().as_secs_f64());
            left -= 1;
        }
        drop(requests);
    }

    /// A real Radar (`YTFAST_TEST_RADAR` set, on the owner's laptop and with
    /// their word): made as the app makes it, from their record as it is
    /// (read, never written), and a session of its station chosen. Says
    /// numbers only.
    #[tokio::test]
    async fn a_real_radar() {
        use ytfast_core::comeback::Kind;
        use ytfast_core::radar;
        if std::env::var_os("YTFAST_TEST_RADAR").is_none() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let (shared, _events) = {
            let mut folders =
                Folders::under(&folder.path().join("c"), &folder.path().join("d"), false).unwrap();
            let own = directories::ProjectDirs::from("", "", "YtFast").unwrap();
            folders.helpers = own.data_local_dir().join("helpers");
            let (events, received) = mpsc::channel();
            let shared = Shared::new(events, Arc::new(|| {}), folders, false);
            (Arc::new(shared), received)
        };
        shared
            .sign_ins
            .store(1, std::sync::atomic::Ordering::Release);
        let browser = crate::app::default_browser();
        let signed_in = try_sign_in(&shared, browser, 1, None).await;
        assert!(signed_in.is_ok(), "no sign-in");
        let session = shared.preparer().await.unwrap().session;
        let files = crate::radar_files::RadarFiles::open().unwrap();
        let (mut listening, likes) = (files.listening(), files.likes());
        let now = radar::now();
        let started = std::time::Instant::now();
        let found = radar::gather(&session, &mut listening, now).await.unwrap();
        eprintln!("made in {:.1} s", started.elapsed().as_secs_f64());
        let mix = &found.supermix;
        let liked = |t: &&Track| t.like == Some(Rating::Like);
        eprintln!(
            "supermix: {} songs, {} liked",
            mix.len(),
            mix.iter().filter(liked).count()
        );
        let made = radar::rank(&listening, &found, now);
        eprintln!(
            "new songs {}, old {}, artists {}, releases {}, likes noted {}",
            made.pool.len(),
            made.old.len(),
            made.artists.len(),
            made.releases.len(),
            likes.len()
        );
        for seed in 1..4 {
            let started = std::time::Instant::now();
            let mut station =
                ytfast_core::station::Station::new(&made, &listening, &likes, now, seed);
            let picks = station.pick(&listening, 20);
            let took = started.elapsed();
            let kinds: String = picks
                .iter()
                .map(|t| match station.why(&t.video_id).unwrap().0 {
                    Kind::New => 'n',
                    Kind::Bold => 'b',
                    Kind::Find => 'f',
                    Kind::Old => 'o',
                    Kind::Favourite => 'F',
                })
                .collect();
            let artists: std::collections::HashSet<&str> =
                picks.iter().map(|t| t.artists.as_str()).collect();
            eprintln!("session: {kinds}, {} artists, {took:.0?}", artists.len());
        }
    }

    /// Nothing of an account is written for the next start once it signed
    /// out.
    #[tokio::test]
    async fn nothing_is_kept_after_sign_out() {
        let folder = tempfile::tempdir().unwrap();
        let (shared, _events) = shared(folder.path());
        let seen = Seen::default();
        shared.keep(0, |opening| opening.save_seen(&seen));
        assert_eq!(shared.folders.opening.seen(), Some(Seen::default()));
        shared
            .sign_ins
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        shared.keep(1, Opening::forget);
        shared.keep(0, |opening| opening.save_seen(&seen));
        assert_eq!(shared.folders.opening.seen(), None);
    }

    /// The covers kept for the next start: the pictures named, in the sizes
    /// they were shown in, the first named first.
    #[test]
    fn the_covers_of_a_page_are_found() {
        let mut files = PictureFiles::default();
        for url in ["b=w60", "a=w226", "a=w60", "c=w60"] {
            files.keep(url.into(), Arc::from(&b"x"[..]));
        }
        let found: Vec<String> = files
            .of(&["a".into(), "b".into(), "a".into()])
            .into_iter()
            .map(|(url, _)| url)
            .collect();
        assert_eq!(found, ["a=w226", "a=w60", "b=w60"]);
    }

    #[test]
    fn full_disk_access_is_only_asked_on_a_mac() {
        if !cfg!(target_os = "macos") {
            assert_eq!(ytfast_core::cookies::full_disk_access(), None);
        }
    }
}
