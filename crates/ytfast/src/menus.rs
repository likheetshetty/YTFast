//! The menus' entries in the listener's own order (Settings, Menus): each
//! kind of menu can have its entries put in another order, and those never
//! used left out.
//!
//! A view says what a menu could offer ([`Items`]), in YouTube Music's
//! order; what shows, and where, is the listener's [`Layout`].

use egui::Ui;
use serde::{Deserialize, Serialize};

use crate::app::{Action, App};
use crate::theme::{self, Icon};

/// One entry a menu can offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    PlayNext,
    AddToQueue,
    StartMix,
    ShufflePlay,
    FindInPlaylist,
    EditPlaylist,
    InviteCollaborators,
    SaveToLibrary,
    Like,
    SaveToPlaylist,
    RemoveFromQueue,
    RemoveFromPlaylist,
    GoToAlbum,
    GoToArtist,
    Subscribe,
    Credits,
    Share,
    DeletePlaylist,
    RemoveFromHistory,
    Pin,
    NotInterested,
    NotArtist,
    DismissQueue,
}

impl Entry {
    /// Its name in the settings' file: never change one.
    pub fn key(self) -> &'static str {
        match self {
            Self::PlayNext => "play-next",
            Self::AddToQueue => "add-to-queue",
            Self::StartMix => "start-mix",
            Self::ShufflePlay => "shuffle-play",
            Self::FindInPlaylist => "find-in-playlist",
            Self::EditPlaylist => "edit-playlist",
            Self::InviteCollaborators => "invite-collaborators",
            Self::SaveToLibrary => "save-to-library",
            Self::Like => "like",
            Self::SaveToPlaylist => "save-to-playlist",
            Self::RemoveFromQueue => "remove-from-queue",
            Self::RemoveFromPlaylist => "remove-from-playlist",
            Self::GoToAlbum => "go-to-album",
            Self::GoToArtist => "go-to-artist",
            Self::Subscribe => "subscribe",
            Self::Credits => "credits",
            Self::Share => "share",
            Self::DeletePlaylist => "delete-playlist",
            Self::RemoveFromHistory => "remove-from-history",
            Self::Pin => "pin",
            Self::NotInterested => "not-interested",
            Self::NotArtist => "not-artist",
            Self::DismissQueue => "dismiss-queue",
        }
    }

    /// Its icon and words in Settings, and where it shows, for one that
    /// does not show in every menu of its kind.
    pub fn words(self) -> (Icon, &'static str, &'static str) {
        match self {
            Self::PlayNext => (Icon::PlayNext, "Play next", ""),
            Self::AddToQueue => (Icon::AddToQueue, "Add to queue", ""),
            Self::StartMix => (Icon::Mix, "Start mix", ""),
            Self::ShufflePlay => (Icon::Shuffle, "Shuffle play", ""),
            Self::FindInPlaylist => (Icon::Search, "Find in playlist", "On a playlist's page"),
            Self::EditPlaylist => (Icon::Edit, "Edit playlist", "On your own playlists"),
            Self::InviteCollaborators => (
                Icon::Credits,
                "Invite collaborators",
                "On your own playlists",
            ),
            Self::SaveToLibrary => (Icon::Library, "Save to library", ""),
            Self::Like => (Icon::ThumbsUp, "Add to liked songs", ""),
            Self::SaveToPlaylist => (Icon::SaveToPlaylist, "Save to playlist", ""),
            Self::RemoveFromQueue => (Icon::RemoveFromQueue, "Remove from queue", "In Up next"),
            Self::RemoveFromPlaylist => (
                Icon::RemoveFromPlaylist,
                "Remove from playlist",
                "In your own playlists, and songs you added to others",
            ),
            Self::GoToAlbum => (Icon::Album, "Go to album", ""),
            Self::GoToArtist => (Icon::Artist, "Go to artist", ""),
            Self::Subscribe => (Icon::Subscribe, "Subscribe", ""),
            Self::Credits => (Icon::Credits, "View song credits", ""),
            Self::Share => (Icon::Share, "Share", ""),
            Self::DeletePlaylist => (Icon::Delete, "Delete playlist", "On your own playlists"),
            Self::RemoveFromHistory => {
                (Icon::RemoveFromHistory, "Remove from history", "In History")
            }
            Self::Pin => (Icon::Pin, "Pin to Listen again", ""),
            Self::NotInterested => (Icon::NotInterested, "Not interested", "On Home and Radar"),
            Self::NotArtist => (Icon::NotRecommended, "Don't recommend artist", "On Home"),
            Self::DismissQueue => (Icon::DismissQueue, "Dismiss queue", "In Up next"),
        }
    }
}

/// The kinds of menu, each with an order of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Song,
    /// An album or a playlist.
    List,
    Artist,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Song, Self::List, Self::Artist];

    pub fn words(self) -> &'static str {
        match self {
            Self::Song => "Songs",
            Self::List => "Albums and playlists",
            Self::Artist => "Artists",
        }
    }

    /// Every entry its menus can offer, in YouTube Music's order (but for
    /// the owner's Play next first).
    pub fn entries(self) -> &'static [Entry] {
        use Entry::*;
        match self {
            Self::Song => &[
                PlayNext,
                AddToQueue,
                StartMix,
                SaveToLibrary,
                Like,
                SaveToPlaylist,
                RemoveFromQueue,
                RemoveFromPlaylist,
                GoToAlbum,
                GoToArtist,
                Credits,
                Share,
                RemoveFromHistory,
                Pin,
                NotInterested,
                NotArtist,
                DismissQueue,
            ],
            Self::List => &[
                ShufflePlay,
                FindInPlaylist,
                StartMix,
                EditPlaylist,
                InviteCollaborators,
                PlayNext,
                AddToQueue,
                SaveToLibrary,
                SaveToPlaylist,
                GoToArtist,
                Share,
                DeletePlaylist,
                Pin,
                NotInterested,
                NotArtist,
            ],
            Self::Artist => &[
                ShufflePlay,
                StartMix,
                Subscribe,
                Share,
                Pin,
                NotInterested,
                NotArtist,
            ],
        }
    }
}

/// One kind of menu as the listener wants it. Kept by the entries' names,
/// so a name this version does not know is skipped, not an error that
/// would lose every setting.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// Every entry's name in its place; empty: YouTube Music's order.
    order: Vec<String>,
    /// Those left out.
    hidden: Vec<String>,
}

impl Layout {
    /// The kind's entries in the listener's order. An entry this order does
    /// not name (one that came with a newer version) stands after the entry
    /// it follows in YouTube Music's.
    pub fn order(&self, kind: Kind) -> Vec<Entry> {
        let all = kind.entries();
        let mut order: Vec<Entry> = Vec::with_capacity(all.len());
        for name in &self.order {
            if let Some(entry) = all.iter().find(|entry| entry.key() == name)
                && !order.contains(entry)
            {
                order.push(*entry);
            }
        }
        for (index, entry) in all.iter().enumerate() {
            if !order.contains(entry) {
                let after = index
                    .checked_sub(1)
                    .and_then(|before| order.iter().position(|e| *e == all[before]));
                order.insert(after.map_or(0, |at| at + 1), *entry);
            }
        }
        order
    }

    pub fn shows(&self, entry: Entry) -> bool {
        !self.hidden.iter().any(|name| name == entry.key())
    }

    /// Whether anything differs from how it comes.
    pub fn changed(&self, kind: Kind) -> bool {
        !self.hidden.is_empty() || self.order(kind) != kind.entries()
    }

    fn show(&mut self, entry: Entry, show: bool) {
        self.hidden.retain(|name| name != entry.key());
        if !show {
            self.hidden.push(entry.key().to_string());
        }
    }

    /// Puts `entry` at the place `to` of the order.
    fn put(&mut self, kind: Kind, entry: Entry, to: usize) {
        let mut order = self.order(kind);
        let Some(from) = order.iter().position(|e| *e == entry) else {
            return;
        };
        order.remove(from);
        order.insert(to.min(order.len()), entry);
        self.order = order.iter().map(|e| e.key().to_string()).collect();
    }
}

/// Every kind of menu as the listener wants it (`Settings::menus`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Menus {
    song: Layout,
    list: Layout,
    artist: Layout,
}

/// A change made in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Show(Entry, bool),
    /// To this place in the order.
    Move(Entry, usize),
    /// Back to how it comes.
    Reset,
}

impl Menus {
    pub fn of(&self, kind: Kind) -> &Layout {
        match kind {
            Kind::Song => &self.song,
            Kind::List => &self.list,
            Kind::Artist => &self.artist,
        }
    }

    pub fn change(&mut self, kind: Kind, change: Change) {
        let layout = match kind {
            Kind::Song => &mut self.song,
            Kind::List => &mut self.list,
            Kind::Artist => &mut self.artist,
        };
        match change {
            Change::Show(entry, show) => layout.show(entry, show),
            Change::Move(entry, to) => layout.put(kind, entry, to),
            Change::Reset => *layout = Layout::default(),
        }
    }
}

/// What a click on an entry does.
enum Does<'a> {
    Act(Box<Action>),
    /// Copies this, and says so.
    Copy(String),
    /// What the window itself keeps (a find bar opened).
    Window(Box<dyn FnOnce(&Ui) + 'a>),
}

/// What one menu can offer just now, gathered in any order and shown in
/// the listener's.
#[derive(Default)]
pub struct Items<'a>(Vec<(Entry, Icon, String, Does<'a>)>);

impl<'a> Items<'a> {
    pub fn act(&mut self, entry: Entry, icon: Icon, words: impl Into<String>, action: Action) {
        self.0
            .push((entry, icon, words.into(), Does::Act(Box::new(action))));
    }

    /// "Share": copies the link.
    pub fn share(&mut self, link: String) {
        self.0
            .push((Entry::Share, Icon::Share, "Share".into(), Does::Copy(link)));
    }

    pub fn window(&mut self, entry: Entry, icon: Icon, words: &str, does: impl FnOnce(&Ui) + 'a) {
        self.0
            .push((entry, icon, words.into(), Does::Window(Box::new(does))));
    }

    /// Draws them in a menu, in the listener's order, without those left
    /// out. With every one left out, the way back to Settings.
    pub fn show(self, app: &App, ui: &mut Ui, kind: Kind) {
        theme::menu(ui);
        let layout = app.settings.menus.of(kind);
        let order = layout.order(kind);
        let mut items = self.0;
        items.retain(|(entry, ..)| layout.shows(*entry));
        items.sort_by_key(|(entry, ..)| order.iter().position(|e| e == entry));
        if items.is_empty() && theme::menu_item(ui, Icon::Settings, "Choose menu entries").clicked()
        {
            crate::views::settings::open_menus(ui.ctx(), kind);
            app.act(Action::Navigate(crate::backend::Route::Settings));
            ui.close();
        }
        for (_, icon, words, does) in items {
            if !theme::menu_item(ui, icon, &words).clicked() {
                continue;
            }
            match does {
                Does::Act(action) => app.act(*action),
                Does::Copy(link) => {
                    ui.ctx().copy_text(link);
                    app.act(Action::Notify("Link copied to clipboard".into()));
                }
                Does::Window(does) => does(ui),
            }
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Untouched, a menu is YouTube Music's; an entry moved or left out
    /// stays so once saved and read again, and Reset undoes both.
    #[test]
    fn a_menu_keeps_the_listeners_order() {
        let mut menus = Menus::default();
        for kind in Kind::ALL {
            assert_eq!(menus.of(kind).order(kind), kind.entries());
            assert!(!menus.of(kind).changed(kind));
        }
        menus.change(Kind::Song, Change::Move(Entry::Share, 0));
        menus.change(Kind::Song, Change::Show(Entry::Credits, false));
        let saved = serde_json::to_string(&menus).unwrap();
        let mut read: Menus = serde_json::from_str(&saved).unwrap();
        assert_eq!(read, menus);
        let song = read.of(Kind::Song);
        assert_eq!(
            song.order(Kind::Song)[..3],
            [Entry::Share, Entry::PlayNext, Entry::AddToQueue]
        );
        assert_eq!(song.order(Kind::Song).len(), Kind::Song.entries().len());
        assert!(!song.shows(Entry::Credits) && song.shows(Entry::Share));
        // The other menus keep theirs.
        assert!(!read.of(Kind::List).changed(Kind::List));
        read.change(Kind::Song, Change::Reset);
        assert_eq!(read, Menus::default());
    }

    /// Dragged down, an entry lands at the place it was let go over.
    #[test]
    fn an_entry_moves_down_too() {
        let mut layout = Layout::default();
        layout.put(Kind::Artist, Entry::ShufflePlay, 2);
        assert_eq!(
            layout.order(Kind::Artist)[..3],
            [Entry::StartMix, Entry::Subscribe, Entry::ShufflePlay]
        );
        layout.put(Kind::Artist, Entry::ShufflePlay, 99);
        assert_eq!(layout.order(Kind::Artist).last(), Some(&Entry::ShufflePlay));
    }

    /// Names of a newer version are skipped, and an entry the saved order
    /// does not know stands where it comes in YouTube Music's.
    #[test]
    fn an_order_from_another_version_still_reads() {
        let layout = Layout {
            order: vec![
                "share".into(),
                "from-the-future".into(),
                "start-mix".into(),
                "shuffle-play".into(),
                "share".into(),
            ],
            hidden: vec!["from-the-future".into()],
        };
        assert_eq!(
            layout.order(Kind::Artist),
            [
                Entry::Share,
                Entry::Pin,
                Entry::NotInterested,
                Entry::NotArtist,
                Entry::StartMix,
                Entry::Subscribe,
                Entry::ShufflePlay,
            ]
        );
    }

    /// Every entry has a name of its own.
    #[test]
    fn entries_names_differ() {
        for kind in Kind::ALL {
            let mut names: Vec<&str> = kind.entries().iter().map(|e| e.key()).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), kind.entries().len());
        }
    }
}
