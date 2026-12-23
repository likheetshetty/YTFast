//! Playlists made with other people: votes for their songs, the form's
//! Collaborate tab with its invite link, joining by a friend's link, and
//! what a member may do.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use ytfast_core::invite::{InviteLink, PlaylistLink};
use ytfast_core::library::{PlaylistOrder, Privacy, VotePermission};
use ytfast_core::read::{Collaboration, Header, Member, SortOrder, Thumb, Track, Vote};

use super::{App, Change, Dialog, Edit, Item, Loadable, Page, Request, Route, Target};
use crate::backend::ShareChange;

/// How long a vote stands over what a page loaded since says: YouTube
/// counts it some seconds later.
const VOTE_SETTLES: Duration = Duration::from_secs(30);
/// How long after a playlist left Private YouTube may still refuse to
/// share it.
const SHARING_SETTLES: Duration = Duration::from_secs(30);
/// A playlist made with others, opened anew this long after it loaded, is
/// loaded again: the others change it too.
const STALE: Duration = Duration::from_secs(60);
/// The most joined playlists remembered.
const MOST_JOINED: usize = 100;

/// What this run knows of playlists made with other people.
#[derive(Default)]
pub struct Together {
    /// Votes given in this run, by playlist and row: the same row ID can
    /// stand in several playlists.
    votes: HashMap<(String, String), Voted>,
    /// Invite links made in this run. Never saved: whoever has one can
    /// join.
    links: HashMap<String, InviteLink>,
    /// Playlists whose invites were closed in this run: opened again, their
    /// form must not say new people can join, and ask for a new link.
    closed: HashSet<String>,
    /// When each such playlist's page last loaded.
    loaded: HashMap<String, Instant>,
    /// The playlist that last left Private, and when.
    left_private: Option<(String, Instant)>,
    /// The order chosen for a playlist's page in this run, from those
    /// YouTube offers for it.
    orders: HashMap<Route, SortOrder>,
}

#[cfg(test)]
impl Together {
    /// As if the playlist's page had loaded `at` then.
    pub(super) fn loaded_at(&mut self, playlist_id: &str, at: Instant) {
        self.loaded.insert(playlist_id.to_string(), at);
    }
}

/// A vote given in this run.
struct Voted {
    now: Vote,
    /// What YouTube is known to have, to go back to if it refuses `now`.
    before: Vote,
    at: Instant,
}

/// The tabs of a playlist's form.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormTab {
    #[default]
    General,
    Collaborate,
}

/// A playlist's sharing, as the window open for it shows it.
#[derive(Clone, Debug, Default)]
pub struct Sharing {
    pub tab: FormTab,
    /// The form's name, description, privacy and voting as they are saved.
    pub saved: (String, String, Privacy, Option<VotePermission>),
    /// The form's choice of who may vote; `None` where there is none.
    pub voting: Option<VotePermission>,
    /// Other people can join.
    pub on: bool,
    /// The invite link still lets new people in.
    pub allow_new: bool,
    pub link: Option<InviteLink>,
    /// The link goes to the clipboard as soon as it is here.
    pub copy: bool,
    pub people: Vec<Member>,
    /// The people's faces from the page, until (or instead of) `people`.
    pub faces: Vec<Thumb>,
    /// What asks YouTube who they are; asked once, when they show.
    panel: Option<String>,
    asked: bool,
    /// They are on their way.
    pub reading: bool,
    /// The change YouTube is carrying out.
    pub waiting: Option<ShareChange>,
    /// One was carried out: newer than what was asked before it.
    changed: bool,
    pub problem: Option<String>,
    /// "Stop collaborating?" is being asked.
    pub asks_stop: bool,
}

/// What the views ask for a playlist made with other people.
#[derive(Clone, Debug)]
pub enum ShareAction {
    Vote {
        playlist_id: String,
        /// The row's own ID (`set_video_id`).
        row: String,
        from: Vote,
        to: Vote,
        token: String,
    },
    /// "Invite collaborators": the playlist's page with its form open on
    /// Collaborate.
    Invite(String),
    /// Another tab of the form open.
    Tab(FormTab),
    /// A change of the Collaborate tab, carried out at once.
    Change(String, ShareChange),
    /// The join question's Join.
    Join,
    /// A playlist's page in an order YouTube offers for it.
    Order(Route, SortOrder),
    /// The account's own playlist kept in an order, for everyone.
    Keep(String, PlaylistOrder),
}

/// The sharing the open window shows, when it is `playlist_id`'s.
fn window_of<'a>(dialog: &'a mut Option<Dialog>, playlist_id: &str) -> Option<&'a mut Sharing> {
    match dialog {
        Some(
            Dialog::Rename {
                playlist_id: id,
                sharing,
                ..
            }
            | Dialog::People {
                playlist_id: id,
                sharing,
                ..
            },
        ) if id == playlist_id => Some(sharing),
        _ => None,
    }
}

/// Who can see a playlist: as its edit header says, else as the words under
/// its name do.
fn privacy_of(header: &Header) -> Option<Privacy> {
    header
        .shared
        .as_ref()
        .and_then(|shared| shared.privacy)
        .or_else(|| Privacy::from_subtitle(&header.subtitle))
}

/// Shows a playlist's new privacy on its page.
pub(super) fn show_privacy(header: &mut Header, privacy: Privacy) {
    // "Playlist • Public • 2024": changed in place.
    if let Some(old) = Privacy::from_subtitle(&header.subtitle) {
        header.subtitle = header.subtitle.replace(old.words().0, privacy.words().0);
    }
    if let Some(shared) = &mut header.shared {
        shared.privacy = Some(privacy);
    }
}

impl App {
    fn header(&self, playlist_id: &str) -> Option<&Header> {
        match self.pages.get(&page_of(playlist_id)) {
            Some(Loadable::Ready(page)) => page.header.as_ref(),
            _ => None,
        }
    }

    fn header_mut(&mut self, playlist_id: &str) -> Option<&mut Header> {
        match self.pages.get_mut(&page_of(playlist_id)) {
            Some(Loadable::Ready(page)) => page.header.as_mut(),
            _ => None,
        }
    }

    /// Whether the page showing is a playlist several people make, so its
    /// rows say who added each song.
    pub fn made_together(&self) -> bool {
        matches!(
            self.pages.get(&self.route),
            Some(Loadable::Ready(Page { header: Some(header), .. }))
                if header.shared.as_ref().is_some_and(|shared| shared.several())
        )
    }

    /// The account's vote for a row of the playlist showing: given in this
    /// run, else as its row said.
    pub fn vote_of(&self, playlist_id: &str, row: &str, said: Vote) -> Vote {
        self.together
            .votes
            .get(&(playlist_id.to_string(), row.to_string()))
            .map_or(said, |voted| voted.now)
    }

    /// The playlist showing, when the account can take this song out of it:
    /// its own, or someone's it joined and added the song to.
    pub fn takes_out(&self, track: &Track) -> Option<String> {
        track.set_video_id.as_ref()?;
        self.editable_playlist().or_else(|| {
            let removable = track.shared().is_some_and(|shared| shared.removable);
            removable.then(|| self.route.playlist()).flatten()
        })
    }

    /// Whether the account is a member of someone else's playlist.
    pub fn is_member(&self, playlist_id: &str) -> bool {
        self.settings.joined.iter().any(|id| id == playlist_id)
    }

    /// The playlists a song can be saved to: the account's own, and those
    /// it joined.
    pub fn playlists_to_fill(&self) -> Vec<(String, ytfast_core::read::Card)> {
        let mut found = self.own_playlist_cards();
        let Some(Loadable::Ready(library)) = self.pages.get(&Route::Library) else {
            return found;
        };
        for item in library.sections.iter().flat_map(|section| &section.items) {
            if let Item::Card(card) = item
                && let Some(Target::Browse { id, .. }) = &card.open
                && let Some(id) = id.strip_prefix("VL")
                && self.is_member(id)
                && !found.iter().any(|(own, _)| own == id)
            {
                found.push((id.to_string(), card.clone()));
            }
        }
        found
    }

    /// The order the playlist's page was last asked for in.
    pub fn order_of(&self, route: &Route) -> Option<&SortOrder> {
        self.together.orders.get(route)
    }

    /// The form of one of the account's own playlists, as its page says.
    pub fn playlist_form(&self, playlist_id: String, header: &Header, tab: FormTab) -> Dialog {
        let privacy = privacy_of(header).unwrap_or_default();
        let mut sharing = self.sharing(&playlist_id, header);
        sharing.tab = tab;
        sharing.saved = (
            header.title.clone(),
            header.description.clone(),
            privacy,
            sharing.voting,
        );
        Dialog::Rename {
            playlist_id,
            name: header.title.clone(),
            description: header.description.clone(),
            privacy,
            sharing: Box::new(sharing),
        }
    }

    /// The people of someone else's playlist.
    pub fn people_window(&self, playlist_id: String, header: &Header) -> Dialog {
        Dialog::People {
            sharing: Box::new(self.sharing(&playlist_id, header)),
            playlist_id,
            title: header.title.clone(),
            own: false,
        }
    }

    fn sharing(&self, playlist_id: &str, header: &Header) -> Sharing {
        let shared = header.shared.as_deref().cloned().unwrap_or_default();
        Sharing {
            on: shared.collaborative,
            allow_new: !self.together.closed.contains(playlist_id),
            voting: shared.voting,
            link: self.together.links.get(playlist_id).cloned(),
            faces: shared.pictures,
            panel: shared.panel,
            ..Sharing::default()
        }
    }

    pub(super) fn share(&mut self, action: ShareAction) {
        match action {
            ShareAction::Vote {
                playlist_id,
                row,
                from,
                to,
                token,
            } => {
                let edit = Edit::Feedback {
                    token,
                    change: Change::Vote {
                        playlist_id: playlist_id.clone(),
                        row: row.clone(),
                        to,
                    },
                };
                let on_its_way = self.edits_in_flight.contains_key(&*edit.item());
                let voted = self
                    .together
                    .votes
                    .entry((playlist_id, row))
                    .or_insert(Voted {
                        now: to,
                        before: from,
                        at: Instant::now(),
                    });
                if !on_its_way {
                    voted.before = from;
                }
                voted.now = to;
                voted.at = Instant::now();
                self.send_edit(edit);
            }
            ShareAction::Invite(playlist_id) => self.open_form(&playlist_id, FormTab::Collaborate),
            ShareAction::Tab(tab) => {
                if let Some(Dialog::Rename { sharing, .. }) = self.dialog.get_mut() {
                    sharing.tab = tab;
                }
                self.want_people();
            }
            ShareAction::Change(playlist_id, change) => self.change_sharing(playlist_id, change),
            ShareAction::Join => {
                if let Some(Dialog::Join {
                    playlist_id,
                    invite,
                    waiting,
                    problem,
                }) = self.dialog.get_mut()
                    && !*waiting
                {
                    *waiting = true;
                    *problem = None;
                    let (playlist_id, invite) = (playlist_id.clone(), invite.clone());
                    self.send_to_account(Request::Join {
                        playlist_id,
                        invite,
                    });
                }
            }
            ShareAction::Order(route, order) => {
                // YouTube's order, not one made here over it.
                self.playlist_sort.remove(&route);
                self.together.orders.insert(route.clone(), order);
                self.refresh(route);
            }
            ShareAction::Keep(playlist_id, order) => {
                // An order made here would lie over it.
                self.playlist_sort.remove(&page_of(&playlist_id));
                self.send_edit(Edit::KeepOrder { playlist_id, order });
            }
        }
    }

    /// The page of one of the account's own playlists, with its form open
    /// once it is here.
    pub(super) fn open_form(&mut self, playlist_id: &str, tab: FormTab) {
        let bare = playlist_id.trim_start_matches("VL").to_string();
        let route = page_of(&bare);
        self.edit_on_open = Some((bare, tab));
        self.navigate(route);
        self.edit_when_open();
    }

    /// Asks who makes the playlist whose people show, once for each window
    /// opened, and never before they show.
    pub(super) fn want_people(&mut self) {
        let (playlist_id, sharing) = match self.dialog.get_mut() {
            Some(Dialog::Rename {
                playlist_id,
                sharing,
                ..
            }) if sharing.tab == FormTab::Collaborate => (playlist_id, sharing),
            Some(Dialog::People {
                playlist_id,
                sharing,
                ..
            }) => (playlist_id, sharing),
            _ => return,
        };
        if sharing.asked {
            return;
        }
        if let Some(panel) = sharing.panel.clone() {
            sharing.asked = true;
            sharing.reading = true;
            self.backend.send(Request::Collaborators {
                playlist_id: playlist_id.clone(),
                panel,
            });
        }
    }

    pub(super) fn people_arrived(
        &mut self,
        playlist_id: &str,
        result: Result<Option<Collaboration>, String>,
    ) {
        let Some(sharing) = window_of(self.dialog.get_mut(), playlist_id) else {
            return;
        };
        sharing.reading = false;
        // One that cannot be read changes nothing: the faces show, and the
        // switches work without it.
        let Ok(Some(found)) = result else { return };
        sharing.people = found.people;
        // What was changed here meanwhile is newer than the answer.
        if sharing.waiting.is_none() && !sharing.changed {
            sharing.on = found.on.unwrap_or(sharing.on);
            sharing.allow_new = found.allow_new.unwrap_or(sharing.allow_new);
            if sharing.link.is_none() {
                sharing.link = found.link;
            }
        }
    }

    fn change_sharing(&mut self, playlist_id: String, change: ShareChange) {
        let settling = self
            .together
            .left_private
            .as_ref()
            .is_some_and(|(id, at)| *id == playlist_id && at.elapsed() < SHARING_SETTLES);
        let Some(sharing) = window_of(self.dialog.get_mut(), &playlist_id) else {
            return;
        };
        if sharing.waiting.is_some() {
            return;
        }
        let change = match change {
            ShareChange::Invite {
                unlist,
                settling: just_made,
            } => ShareChange::Invite {
                unlist,
                settling: unlist || just_made || settling,
            },
            other => other,
        };
        if matches!(change, ShareChange::Invite { unlist: true, .. }) {
            // (Said again once it has left: `App::left_private`.)
            self.together.left_private = None;
        }
        sharing.waiting = Some(change);
        sharing.problem = None;
        sharing.asks_stop = false;
        self.send_to_account(Request::Share {
            playlist_id,
            change,
        });
    }

    /// A playlist left Private to be shared: shown everywhere at once, also
    /// should its invite link then be refused.
    pub(super) fn left_private(&mut self, playlist_id: &str) {
        self.together.left_private = Some((playlist_id.to_string(), Instant::now()));
        if let Some(header) = self.header_mut(playlist_id) {
            show_privacy(header, Privacy::Unlisted);
        }
        // The form would else save the privacy it opened with.
        if let Some(Dialog::Rename {
            playlist_id: id,
            privacy,
            sharing,
            ..
        }) = self.dialog.get_mut()
            && id == playlist_id
        {
            *privacy = Privacy::Unlisted;
            sharing.saved.2 = Privacy::Unlisted;
        }
    }

    /// A playlist's page could not be loaded in the order chosen for it: the
    /// one it shows stays the one ticked, and the other can be tried again.
    pub(super) fn order_not_reached(&mut self, route: &Route) {
        self.together.orders.remove(route);
    }

    /// YouTube carried out a change of the Collaborate tab, or refused it.
    pub(super) fn sharing_changed(
        &mut self,
        playlist_id: &str,
        change: ShareChange,
        result: Result<Option<InviteLink>, String>,
    ) {
        let link = match result {
            Ok(link) => link,
            Err(message) => {
                // It can be opened by its link all the same.
                let unlisted = matches!(change, ShareChange::Invite { unlist: true, .. })
                    && self
                        .together
                        .left_private
                        .as_ref()
                        .is_some_and(|(id, _)| id == playlist_id);
                let message = if unlisted {
                    format!(
                        "The playlist is Unlisted now, but its invite link did not come. {message}"
                    )
                } else {
                    message
                };
                match window_of(self.dialog.get_mut(), playlist_id) {
                    Some(sharing) => {
                        sharing.waiting = None;
                        sharing.copy = false;
                        sharing.problem = Some(message);
                    }
                    None => self.notify(message),
                }
                return;
            }
        };
        match change {
            ShareChange::CloseInvites => self.together.closed.insert(playlist_id.to_string()),
            ShareChange::Invite { .. } | ShareChange::Stop => {
                self.together.closed.remove(playlist_id)
            }
        };
        // Shared from here on: opened anew a minute later, its page is loaded
        // again, with whoever joined and what they added.
        if matches!(change, ShareChange::Invite { .. })
            && self.pages.contains_key(&page_of(playlist_id))
        {
            self.together
                .loaded
                .entry(playlist_id.to_string())
                .or_insert_with(Instant::now);
        }
        match &link {
            Some(link) => {
                self.together
                    .links
                    .insert(playlist_id.to_string(), link.clone());
            }
            None => {
                self.together.links.remove(playlist_id);
            }
        }
        if let Some(header) = self.header_mut(playlist_id) {
            let shared = header.shared.get_or_insert_default();
            match change {
                ShareChange::Invite { .. } => shared.collaborative = true,
                ShareChange::Stop => {
                    shared.collaborative = false;
                    shared.pictures.truncate(1);
                }
                ShareChange::CloseInvites => {}
            }
        }
        if let Some(sharing) = window_of(self.dialog.get_mut(), playlist_id) {
            sharing.waiting = None;
            sharing.changed = true;
            sharing.link = link;
            match change {
                ShareChange::Invite { .. } => {
                    sharing.on = true;
                    sharing.allow_new = true;
                }
                ShareChange::Stop => {
                    sharing.on = false;
                    sharing.people.clear();
                    sharing.faces.truncate(1);
                }
                ShareChange::CloseInvites => sharing.allow_new = false,
            }
        }
        // Its page still names those who joined.
        if change == ShareChange::Stop && self.pages.contains_key(&page_of(playlist_id)) {
            self.refresh(page_of(playlist_id));
        }
    }

    /// A playlist made with Collaborate on: its invite link is asked for,
    /// and shown in a window of its own unless another one is open.
    pub(super) fn made_to_share(&mut self, playlist_id: String, title: String) {
        let change = ShareChange::Invite {
            unlist: false,
            settling: true,
        };
        if self.dialog.get_mut().is_some() {
            self.notify(format!(
                "{title} can be shared: its menu has Invite collaborators"
            ));
            self.send_to_account(Request::Share {
                playlist_id,
                change,
            });
            return;
        }
        *self.dialog.get_mut() = Some(Dialog::People {
            playlist_id: playlist_id.clone(),
            title,
            own: true,
            // (On shows while YouTube carries it out, and after.)
            sharing: Box::new(Sharing {
                allow_new: true,
                ..Sharing::default()
            }),
        });
        self.dialog_fresh.set(true);
        self.change_sharing(playlist_id, change);
    }

    /// Notes a playlist about to leave Private: YouTube refuses to share it
    /// for some seconds more.
    pub(super) fn leaves_private(&mut self, playlist_id: &str, privacy: Privacy) {
        let was = self.header(playlist_id).and_then(privacy_of);
        if was == Some(Privacy::Private) && privacy != Privacy::Private {
            self.together.left_private = Some((playlist_id.to_string(), Instant::now()));
        }
    }

    /// A link pasted into the search box: its playlist opens, and an
    /// invite's asks whether to join it.
    pub(super) fn open_link(&mut self, link: PlaylistLink) {
        let PlaylistLink {
            playlist_id,
            invite,
        } = link;
        self.navigate(Route::browse(format!("VL{playlist_id}"), None));
        // (Asked for one already in the library too: YouTube does not say who
        // is a member, and a playlist only saved is not joined.)
        let Some(invite) = invite else { return };
        *self.dialog.get_mut() = Some(Dialog::Join {
            playlist_id,
            invite,
            waiting: false,
            problem: None,
        });
        self.dialog_fresh.set(true);
    }

    pub(super) fn joined(&mut self, playlist_id: &str, result: Result<(), String>) {
        let asking = matches!(
            self.dialog.get_mut(),
            Some(Dialog::Join { playlist_id: id, .. }) if id == playlist_id
        );
        match result {
            Ok(()) => {
                self.saved.insert(playlist_id.to_string(), true);
                self.remember_member(playlist_id, true);
                let title = self
                    .header(playlist_id)
                    .map_or("the playlist", |header| &header.title)
                    .to_string();
                self.notify(format!(
                    "You joined {title}. Save to playlist now offers it."
                ));
                if asking {
                    *self.dialog.get_mut() = None;
                }
                self.refresh(page_of(playlist_id));
                self.refresh_library();
            }
            Err(message) => match self.dialog.get_mut() {
                Some(Dialog::Join {
                    waiting, problem, ..
                }) if asking => {
                    *waiting = false;
                    *problem = Some(message);
                }
                _ => self.notify(message),
            },
        }
    }

    fn remember_member(&mut self, playlist_id: &str, member: bool) {
        let joined = &mut self.settings.joined;
        let known = joined.iter().any(|id| id == playlist_id);
        if member && !known {
            joined.push(playlist_id.to_string());
            let over = joined.len().saturating_sub(MOST_JOINED);
            joined.drain(..over);
        } else if !member && known {
            joined.retain(|id| id != playlist_id);
        }
    }

    /// Taking someone's playlist out of the library leaves it. True when it
    /// was one the account had joined.
    pub(super) fn leaves(&mut self, playlist_id: &str) -> bool {
        let member = self.is_member(playlist_id);
        self.remember_member(playlist_id, false);
        member
    }

    /// A playlist's page has loaded: votes YouTube has counted by now are
    /// its own to say, and whether the account is a member is noted.
    pub(super) fn playlist_page_arrived(&mut self, route: &Route) {
        let Some(playlist_id) = route.playlist() else {
            return;
        };
        self.together
            .votes
            .retain(|(id, _), voted| *id != playlist_id || voted.at.elapsed() < VOTE_SETTLES);
        let Some(Loadable::Ready(page)) = self.pages.get(route) else {
            return;
        };
        let Some(header) = &page.header else { return };
        let shared = header.shared.as_deref();
        if shared.is_some_and(|shared| shared.several()) {
            let pages = &self.pages;
            self.together
                .loaded
                .retain(|id, _| pages.contains_key(&page_of(id)));
            self.together
                .loaded
                .insert(playlist_id.clone(), Instant::now());
        }
        if !header.editable {
            // YouTube does not say who is a member: one can take songs out,
            // and has the playlist in the library.
            let takes_out = page
                .sections
                .iter()
                .flat_map(|section| &section.items)
                .any(|item| {
                    matches!(item, Item::Track(track)
                        if track.shared().is_some_and(|shared| shared.removable))
                });
            let saved = self
                .saved
                .get(&playlist_id)
                .copied()
                .or(header.saved)
                .unwrap_or(false);
            let member = shared.is_some_and(|shared| shared.collaborative) && (takes_out || saved);
            self.remember_member(&playlist_id, member);
        }
    }

    /// A playlist made with others, opened anew: loaded again (one request,
    /// and the rest of a long list), as the others may have changed it.
    pub(super) fn renew_shared(&mut self) {
        let Some(playlist_id) = self.route.playlist() else {
            return;
        };
        let old = self
            .together
            .loaded
            .get(&playlist_id)
            .is_some_and(|at| at.elapsed() >= STALE);
        if old && matches!(self.pages.get(&self.route), Some(Loadable::Ready(_))) {
            self.together.loaded.insert(playlist_id, Instant::now());
            self.refresh(self.route.clone());
        }
    }

    /// YouTube took a vote: what to go back to if it refuses a later one.
    pub(super) fn vote_taken(&mut self, change: &Edit) {
        if let Edit::Feedback {
            change:
                Change::Vote {
                    playlist_id,
                    row,
                    to,
                },
            ..
        } = change
            && let Some(voted) = self
                .together
                .votes
                .get_mut(&(playlist_id.clone(), row.clone()))
        {
            voted.before = *to;
        }
    }

    pub(super) fn vote_refused(&mut self, playlist_id: &str, row: &str) {
        if let Some(voted) = self
            .together
            .votes
            .get_mut(&(playlist_id.to_string(), row.to_string()))
        {
            voted.now = voted.before;
        }
    }
}

/// A playlist's page, by its ID without `VL`.
pub(super) fn page_of(playlist_id: &str) -> Route {
    Route::browse(format!("VL{playlist_id}"), None)
}
