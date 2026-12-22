//! Reading more of the account and changing it: ratings, the library,
//! subscriptions, playlists, search suggestions and filters, a song's
//! details and its lyrics.
//!
//! The endpoints and request bodies follow ytmusicapi. Each body is built
//! by a small function of its own, tested below without YouTube; the
//! replies are read in [`crate::read`].

use serde_json::{Value, json};

use crate::innertube::{ApiError, LIBRARY_SONGS, Session, next_body};
use crate::invite::{InviteLink, InviteToken};
use crate::lyrics::Lyrics;
use crate::read::{self, Continuation, Item, Page, Rating, SongDetails};
use crate::redact;

/// YouTube Music's Android app, which YouTube sends timed lyrics to; the
/// web client gets plain ones only. ytmusicapi's values: the web page has
/// no settings for another client.
const MOBILE_CLIENT_NAME: &str = "ANDROID_MUSIC";
const MOBILE_CLIENT_VERSION: &str = "7.21.50";
/// What YouTube answers when a playlist edit worked.
const SUCCEEDED: &str = "STATUS_SUCCEEDED";
const HISTORY: &str = "FEmusic_history";

/// Who can see a playlist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Privacy {
    /// The account only.
    #[default]
    Private,
    /// Anyone with the link.
    Unlisted,
    /// Anyone; it can turn up in search.
    Public,
}

impl Privacy {
    /// All three, in YouTube Music's order.
    pub const ALL: [Self; 3] = [Self::Public, Self::Unlisted, Self::Private];

    /// Its name, and what it means, as YouTube Music's menu says them.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Public => ("Public", "Anyone can search for and view"),
            Self::Unlisted => ("Unlisted", "Anyone with the link can view"),
            Self::Private => ("Private", "Only you can view"),
        }
    }

    /// Read from a playlist page's line ("Playlist • Public • 2024").
    pub fn from_subtitle(subtitle: &str) -> Option<Self> {
        subtitle
            .split('•')
            .map(str::trim)
            .find_map(|part| match part {
                "Public" => Some(Self::Public),
                "Unlisted" => Some(Self::Unlisted),
                "Private" => Some(Self::Private),
                _ => None,
            })
    }

    fn status(self) -> &'static str {
        match self {
            Self::Private => "PRIVATE",
            Self::Unlisted => "UNLISTED",
            Self::Public => "PUBLIC",
        }
    }

    /// Read from YouTube's name for it ("UNLISTED"), as an own playlist's
    /// edit header gives it.
    pub(crate) fn from_status(status: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.status() == status)
    }
}

/// Who may vote for a playlist's songs: YouTube's numbers for each, from
/// ytmusicapi's `PlaylistVoteEditOptions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VotePermission {
    Everyone = 1,
    Collaborators = 2,
    Off = 3,
}

impl VotePermission {
    pub const ALL: [Self; 3] = [Self::Everyone, Self::Collaborators, Self::Off];

    /// Its name, and what it means.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Everyone => ("Everyone", "Anyone who can see it can vote"),
            Self::Collaborators => ("Collaborators only", "Only the people who joined can vote"),
            Self::Off => ("Off", "No one can vote"),
        }
    }

    pub(crate) fn from_number(number: i64) -> Option<Self> {
        Self::ALL.into_iter().find(|v| *v as i64 == number)
    }
}

/// An order the account's own playlist keeps, for everyone who sees it:
/// YouTube's numbers, from ytmusicapi's `PlaylistSortOrder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaylistOrder {
    /// As its songs were arranged.
    Manual,
    NewestFirst,
    OldestFirst,
    TopVoted,
    Title,
    Artist,
    Album,
}

impl PlaylistOrder {
    const ALL: [Self; 7] = [
        Self::Manual,
        Self::NewestFirst,
        Self::OldestFirst,
        Self::TopVoted,
        Self::Title,
        Self::Artist,
        Self::Album,
    ];

    /// The edit that keeps it.
    fn action(self) -> Value {
        let order =
            |n: u8| json!({ "action": "ACTION_SET_PLAYLIST_VIDEO_ORDER", "playlistVideoOrder": n });
        let by = |n: u8| {
            json!({
                "action": "ACTION_SET_PLAYLIST_DYNAMIC_SORT_PREFERENCE",
                "playlistDynamicSortPreference": n,
            })
        };
        match self {
            Self::Manual => order(0),
            Self::NewestFirst => order(1),
            Self::OldestFirst => order(2),
            Self::TopVoted => order(6),
            Self::Title => by(1),
            Self::Artist => by(2),
            Self::Album => by(3),
        }
    }

    /// The order an edit in a reply would keep; `None` for any edit that is
    /// not one of these.
    pub(crate) fn from_action(action: &Value) -> Option<Self> {
        let name = action.get("action")?.as_str()?;
        Self::ALL.into_iter().find(|order| {
            let known = order.action();
            known["action"] == name
                && ["playlistVideoOrder", "playlistDynamicSortPreference"]
                    .iter()
                    .all(|key| known.get(*key) == action.get(*key))
        })
    }
}

/// One kind of search result alone, as YouTube Music's buttons above the
/// results choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SearchFilter {
    Songs,
    Albums,
    Artists,
    /// Playlists made by listeners.
    Playlists,
    /// Playlists made by YouTube Music.
    FeaturedPlaylists,
}

impl SearchFilter {
    /// What tells YouTube which results to give (ytmusicapi's values).
    pub fn params(self) -> &'static str {
        match self {
            Self::Songs => "EgWKAQIIAWoMEA4QChADEAQQCRAF",
            Self::Albums => "EgWKAQIYAWoMEA4QChADEAQQCRAF",
            Self::Artists => "EgWKAQIgAWoMEA4QChADEAQQCRAF",
            Self::Playlists => "EgeKAQQoAEABagwQDhAKEAMQBBAJEAU%3D",
            Self::FeaturedPlaylists => "EgeKAQQoADgBagwQDhAKEAMQBBAJEAU%3D",
        }
    }
}

/// The parts of the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LibraryTab {
    /// The Library's front page: everything in it, most recently used
    /// first (YouTube Music's "Recent activity").
    Recent,
    Playlists,
    /// Songs saved to the library. A long list: [`Session::long_page`]
    /// with this tab's [`LibraryTab::browse_id`] loads all of it.
    Songs,
    Albums,
    /// The artists of the songs in the library.
    Artists,
    /// People's profiles the account follows (those with music).
    Profiles,
    /// Podcasts saved to the library.
    Podcasts,
    /// The artists the account subscribes to.
    Subscriptions,
}

impl LibraryTab {
    /// The tab's page.
    pub fn browse_id(self) -> &'static str {
        match self {
            Self::Recent => "FEmusic_library_landing",
            Self::Playlists => "FEmusic_liked_playlists",
            Self::Songs => LIBRARY_SONGS,
            Self::Albums => "FEmusic_liked_albums",
            Self::Artists => "FEmusic_library_corpus_track_artists",
            Self::Profiles => "FEmusic_library_user_profile_channels_list",
            Self::Podcasts => "FEmusic_library_non_music_audio_list",
            Self::Subscriptions => "FEmusic_library_corpus_artists",
        }
    }

    /// The `params` its page wants with its ID, as the Library's chip for
    /// it sends them (a sort order's own replace them).
    pub fn params(self) -> Option<&'static str> {
        match self {
            Self::Profiles => Some("ggMCCAc="),
            _ => None,
        }
    }
}

impl Session {
    /// Rates a song: a like also adds it to Liked Music; `Indifferent`
    /// takes the like or dislike away.
    pub async fn rate_song(&self, video_id: &str, rating: Rating) -> Result<(), ApiError> {
        self.call(like_endpoint(rating), song_target(video_id))
            .await?;
        Ok(())
    }

    /// Saves an album or a playlist to the library, or takes it out.
    /// `playlist_id` is the page header's `library_id` (for an album, its
    /// own playlist, `OLAK5uy_...`).
    pub async fn save_to_library(&self, playlist_id: &str, save: bool) -> Result<(), ApiError> {
        let rating = if save {
            Rating::Like
        } else {
            Rating::Indifferent
        };
        self.call(like_endpoint(rating), playlist_target(playlist_id))
            .await?;
        Ok(())
    }

    /// Subscribes to an artist (which puts them in the library), or
    /// unsubscribes. `channel_id` is the artist page header's
    /// `channel_id`.
    pub async fn subscribe(&self, channel_id: &str, subscribe: bool) -> Result<(), ApiError> {
        self.call(subscription_endpoint(subscribe), channels_body(channel_id))
            .await?;
        Ok(())
    }

    /// Makes a playlist, with `video_ids` in it (it can start empty), and
    /// every song of `source` (an album or playlist "saved to" the new
    /// playlist). Returns its ID, without `VL`.
    pub async fn create_playlist(
        &self,
        title: &str,
        description: &str,
        privacy: Privacy,
        video_ids: &[String],
        source: Option<&str>,
    ) -> Result<String, ApiError> {
        let mut body = create_playlist_body(title, description, privacy, video_ids);
        if let Some(source) = source {
            body["sourcePlaylistId"] = json!(source);
        }
        let reply = self.call("playlist/create", body).await?;
        read::created_playlist_id(&reply)
            .ok_or_else(|| ApiError::Unexpected("no ID for the new playlist".into()))
    }

    /// Deletes one of the account's own playlists.
    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<(), ApiError> {
        let reply = self
            .call("playlist/delete", playlist_body(playlist_id))
            .await?;
        match read::edit_status(&reply) {
            Some(status) if status != SUCCEEDED => Err(refused(&status)),
            _ => Ok(()),
        }
    }

    /// Renames one of the account's own playlists.
    pub async fn rename_playlist(&self, playlist_id: &str, name: &str) -> Result<(), ApiError> {
        self.edit_playlist(edit_body(playlist_id, vec![rename_action(name)]))
            .await
    }

    /// Changes one of the account's own playlists' name, description and
    /// privacy at once (YouTube Music's Edit playlist).
    pub async fn edit_playlist_details(
        &self,
        playlist_id: &str,
        name: &str,
        description: &str,
        privacy: Privacy,
    ) -> Result<(), ApiError> {
        self.edit_playlist(edit_body(
            playlist_id,
            details_actions(name, description, privacy),
        ))
        .await
    }

    /// Adds songs to the end of one of the account's own playlists, and
    /// every song of `source` (an album's or playlist's ID: its "Save to
    /// playlist"). A song already in it is added again (YouTube Music's
    /// "Add anyway").
    pub async fn add_to_playlist(
        &self,
        playlist_id: &str,
        video_ids: &[String],
        source: Option<&str>,
    ) -> Result<(), ApiError> {
        let mut actions = add_actions(video_ids);
        if let Some(source) = source {
            actions.push(add_list_action(source));
        }
        if actions.is_empty() {
            return Ok(());
        }
        self.edit_playlist(edit_body(playlist_id, actions)).await
    }

    /// Takes rows out of one of the account's own playlists. Each item is
    /// a row's `(video_id, set_video_id)`: the row's own ID tells two
    /// copies of a song apart.
    pub async fn remove_from_playlist(
        &self,
        playlist_id: &str,
        items: &[(String, String)],
    ) -> Result<(), ApiError> {
        if items.is_empty() {
            return Ok(());
        }
        self.edit_playlist(edit_body(playlist_id, remove_actions(items)))
            .await
    }

    async fn edit_playlist(&self, body: Value) -> Result<(), ApiError> {
        let reply = self.call("browse/edit_playlist", body).await?;
        succeeded(&reply)
    }

    // ---- Playlists made with other people. The endpoints, actions and
    // their numbers follow ytmusicapi's `edit_playlist` and
    // `join_collaborative_playlist`; no other action is ever sent. ----

    /// Changes only who can see one of the account's own playlists.
    pub async fn set_privacy(&self, playlist_id: &str, privacy: Privacy) -> Result<(), ApiError> {
        self.edit_playlist(edit_body(playlist_id, vec![privacy_action(privacy)]))
            .await
    }

    /// Chooses who may vote for the songs of one of the account's own
    /// playlists.
    pub async fn set_voting(
        &self,
        playlist_id: &str,
        voting: VotePermission,
    ) -> Result<(), ApiError> {
        self.edit_playlist(edit_body(playlist_id, vec![voting_action(voting)]))
            .await
    }

    /// Keeps one of the account's own playlists in this order, for everyone
    /// who sees it.
    pub async fn set_order(&self, playlist_id: &str, order: PlaylistOrder) -> Result<(), ApiError> {
        self.edit_playlist(edit_body(playlist_id, vec![order.action()]))
            .await
    }

    /// Lets other people into one of the account's own playlists: makes an
    /// invite link, a new one each time. YouTube refuses a private playlist
    /// (HTTP 400).
    pub async fn invite_collaborators(&self, playlist_id: &str) -> Result<InviteLink, ApiError> {
        let body = edit_body(playlist_id, vec![invite_action()]);
        let reply = self.call("browse/edit_playlist", body).await?;
        succeeded(&reply)?;
        read::invite_link(&reply)
            .ok_or_else(|| ApiError::Unexpected("no invite link in the answer".into()))
    }

    /// Ends collaborating on one of the account's own playlists: everyone
    /// who joined is taken out, their songs stay. Ended already (HTTP 403)
    /// is as good.
    pub async fn stop_collaborating(&self, playlist_id: &str) -> Result<(), ApiError> {
        match self
            .edit_playlist(edit_body(playlist_id, vec![stop_action()]))
            .await
        {
            Err(ApiError::Http { status: 403, .. }) => Ok(()),
            result => result,
        }
    }

    /// Ends a playlist's invite links: the people in it stay, nobody new
    /// joins. (Known from YouTube Music's app by its name alone.)
    pub async fn close_invites(&self, playlist_id: &str) -> Result<(), ApiError> {
        self.edit_playlist(edit_body(playlist_id, vec![close_action()]))
            .await
    }

    /// The people in a playlist made with others, by its header's
    /// [`read::Shared::panel`]; `None` when the answer cannot be read.
    pub async fn collaboration(
        &self,
        panel: &str,
    ) -> Result<Option<read::Collaboration>, ApiError> {
        let reply = self.call_refusable("get_panel", panel_body(panel)).await?;
        Ok(read::collaboration(&reply))
    }

    /// Joins someone's playlist by its invite link's token. YouTube answers
    /// "not signed in" (HTTP 401) for a playlist the account is in already
    /// and for one no longer open, which says nothing of the sign-in.
    pub async fn join_playlist(
        &self,
        playlist_id: &str,
        invite: &InviteToken,
    ) -> Result<(), ApiError> {
        let body = edit_body(playlist_id, vec![join_action(invite)]);
        let reply = self.call_refusable("browse/edit_playlist", body).await?;
        succeeded(&reply)
    }

    /// What to suggest while `text` is typed into search: past searches
    /// and YouTube Music's suggestions. With nothing typed yet, the past
    /// searches.
    pub async fn search_suggestions(&self, text: &str) -> Result<read::Suggestions, ApiError> {
        let reply = self
            .call("music/get_search_suggestions", suggestions_body(text))
            .await?;
        Ok(read::search_suggestions(&reply))
    }

    /// Removes one of the account's past searches from its search
    /// history, by the token its suggestion carries
    /// ([`read::SuggestedWords::forget`]).
    pub async fn forget_search(&self, token: &str) -> Result<(), ApiError> {
        self.feedback(token).await
    }

    /// Sends one of the tokens a menu carries ([`read::Menu`]): pins a
    /// song or list to Listen again or unpins it, saves a song to the
    /// library or removes it, takes a song out of History, or tells Home
    /// not to suggest something.
    pub async fn feedback(&self, token: &str) -> Result<(), ApiError> {
        let reply = self.call("feedback", feedback_body(token)).await?;
        match read::feedback_processed(&reply) {
            Some(false) => Err(ApiError::Unexpected(
                "YouTube did not take the change".into(),
            )),
            _ => Ok(()),
        }
    }

    /// A song's credits ("View song credits"), from their page
    /// ([`read::Menu::credits`]).
    pub async fn credits(&self, page: &str) -> Result<read::Credits, ApiError> {
        let reply = self.call("browse", json!({ "browseId": page })).await?;
        read::credits(&reply).ok_or_else(|| ApiError::Unexpected("no credits for the song".into()))
    }

    /// Search results of one kind only (songs, albums...): `params` as a
    /// filter button gives them ([`SearchFilter`] has some). With them,
    /// where the next ones come from, asked for only when the list's end
    /// is reached ([`Session::more_search_results`]), as YouTube Music
    /// does.
    pub async fn search_filtered(
        &self,
        query: &str,
        params: &str,
    ) -> Result<(Page, Option<Continuation>), ApiError> {
        let reply = self.call("search", search_body(query, params)).await?;
        Ok((read::page(&reply), read::item_continuation(&reply)))
    }

    /// The next results of a search of one kind, and where the ones after
    /// them come from (`None` at the end).
    pub async fn more_search_results(
        &self,
        query: &str,
        params: &str,
        from: &Continuation,
    ) -> Result<(Vec<Item>, Option<Continuation>), ApiError> {
        let reply = match from {
            Continuation::Body(token) => {
                self.call("search", json!({ "continuation": token }))
                    .await?
            }
            // As ytmusicapi sends it: the search again, the token in the
            // address.
            Continuation::Address(token) => {
                let query_args = [("ctoken", token.as_str()), ("continuation", token)];
                self.call_with("search", &query_args, search_body(query, params))
                    .await?
            }
        };
        Ok((read::more_items(&reply), read::item_continuation(&reply)))
    }

    /// Whether the account likes a song, and where its lyrics and related
    /// songs are. Asks for the same thing as [`Session::up_next`].
    pub async fn song_details(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
    ) -> Result<SongDetails, ApiError> {
        let reply = self.call("next", next_body(video_id, playlist_id)).await?;
        Ok(read::song_details(&reply))
    }

    /// A song's lyrics from YouTube Music, by the lyrics page in its
    /// [`SongDetails`]. Asks as YouTube Music's Android app first, which
    /// gets timed lyrics where there are some; otherwise (or when that
    /// fails) as the web client, for plain ones. `Ok(None)` when YouTube
    /// has none.
    pub async fn lyrics(&self, browse_id: &str) -> Result<Option<Lyrics>, ApiError> {
        let body = browse_body(browse_id);
        let mobile = self
            .call_as(
                "browse",
                body.clone(),
                MOBILE_CLIENT_NAME,
                MOBILE_CLIENT_VERSION,
            )
            .await;
        match mobile {
            // Timed lyrics, or plain ones: the web client has no more.
            Ok(reply) => {
                if let Some(lyrics) = read::lyrics(&reply) {
                    return Ok(Some(lyrics));
                }
            }
            Err(e) => log::info!("timed lyrics could not be fetched: {e}"),
        }
        let reply = self.call("browse", body).await?;
        Ok(read::lyrics(&reply))
    }

    /// One part of the library, with the rest of a long list up to a
    /// limit (see `Session::library_page`), in the order `params` asks for
    /// (one of its sort button's, [`read::SortOrder`]), else YouTube's.
    /// The whole of the library's songs comes from [`Session::long_page`]
    /// instead.
    pub async fn library(&self, tab: LibraryTab, params: Option<&str>) -> Result<Page, ApiError> {
        self.library_page(tab.browse_id(), params.or(tab.params()))
            .await
    }

    /// Listening History as a page, grouped by when (Today, Yesterday...).
    pub async fn history_page(&self) -> Result<Page, ApiError> {
        self.page(HISTORY, None).await
    }
}

fn like_endpoint(rating: Rating) -> &'static str {
    match rating {
        Rating::Like => "like/like",
        Rating::Dislike => "like/dislike",
        Rating::Indifferent => "like/removelike",
    }
}

fn song_target(video_id: &str) -> Value {
    json!({ "target": { "videoId": video_id } })
}

fn playlist_target(playlist_id: &str) -> Value {
    json!({ "target": { "playlistId": bare(playlist_id) } })
}

fn subscription_endpoint(subscribe: bool) -> &'static str {
    if subscribe {
        "subscription/subscribe"
    } else {
        "subscription/unsubscribe"
    }
}

fn channels_body(channel_id: &str) -> Value {
    json!({ "channelIds": [channel_id] })
}

fn create_playlist_body(
    title: &str,
    description: &str,
    privacy: Privacy,
    video_ids: &[String],
) -> Value {
    let mut body = json!({
        "title": clean(title),
        "description": clean(description),
        "privacyStatus": privacy.status(),
    });
    if !video_ids.is_empty() {
        body["videoIds"] = json!(video_ids);
    }
    body
}

fn playlist_body(playlist_id: &str) -> Value {
    json!({ "playlistId": bare(playlist_id) })
}

fn edit_body(playlist_id: &str, actions: Vec<Value>) -> Value {
    json!({ "playlistId": bare(playlist_id), "actions": actions })
}

fn rename_action(name: &str) -> Value {
    json!({ "action": "ACTION_SET_PLAYLIST_NAME", "playlistName": clean(name) })
}

/// A name, a description and a privacy, as ytmusicapi's `edit_playlist`
/// sends them.
fn details_actions(name: &str, description: &str, privacy: Privacy) -> Vec<Value> {
    vec![
        rename_action(name),
        json!({ "action": "ACTION_SET_PLAYLIST_DESCRIPTION", "playlistDescription": clean(description) }),
        privacy_action(privacy),
    ]
}

fn privacy_action(privacy: Privacy) -> Value {
    json!({ "action": "ACTION_SET_PLAYLIST_PRIVACY", "playlistPrivacy": privacy.status() })
}

fn voting_action(voting: VotePermission) -> Value {
    json!({ "action": "ACTION_SET_ALLOW_ITEM_VOTE", "itemVotePermission": voting as u8 })
}

fn invite_action() -> Value {
    json!({ "action": "ACTION_CREATE_COLLABORATION_INVITE_LINK" })
}

fn stop_action() -> Value {
    json!({ "action": "ACTION_SET_CLOSED_TO_CONTRIBUTIONS", "closedToContributions": true })
}

fn close_action() -> Value {
    json!({ "action": "ACTION_REVOKE_COLLABORATION_TOKENS" })
}

fn join_action(invite: &InviteToken) -> Value {
    json!({
        "action": "ACTION_JOIN_COLLABORATION",
        "joinCollaborationToken": invite.as_str(),
    })
}

fn panel_body(params: &str) -> Value {
    json!({ "panelId": read::PANEL, "params": params })
}

fn add_actions(video_ids: &[String]) -> Vec<Value> {
    video_ids
        .iter()
        .map(|id| {
            json!({
                "action": "ACTION_ADD_VIDEO",
                "addedVideoId": id,
                // Add even when the song is already in the playlist,
                // rather than refuse the whole edit.
                "dedupeOption": "DEDUPE_OPTION_SKIP",
            })
        })
        .collect()
}

/// Every song of an album or playlist, as ytmusicapi's
/// `add_playlist_items` adds a `source_playlist`.
fn add_list_action(source: &str) -> Value {
    json!({ "action": "ACTION_ADD_PLAYLIST", "addedFullListId": source })
}

fn remove_actions(items: &[(String, String)]) -> Vec<Value> {
    items
        .iter()
        .map(|(video_id, set_video_id)| {
            json!({
                "action": "ACTION_REMOVE_VIDEO",
                "setVideoId": set_video_id,
                "removedVideoId": video_id,
            })
        })
        .collect()
}

fn suggestions_body(text: &str) -> Value {
    json!({ "input": text })
}

fn feedback_body(token: &str) -> Value {
    json!({ "feedbackTokens": [token] })
}

fn search_body(query: &str, params: &str) -> Value {
    json!({ "query": query, "params": params })
}

fn browse_body(browse_id: &str) -> Value {
    json!({ "browseId": browse_id })
}

/// A playlist's own ID: its page's ID without `VL`.
fn bare(playlist_id: &str) -> &str {
    playlist_id.strip_prefix("VL").unwrap_or(playlist_id)
}

/// YouTube Music breaks on `<` and `>` in a playlist's name or
/// description (ytmusicapi), so they are left out.
fn clean(text: &str) -> String {
    text.trim()
        .chars()
        .filter(|c| !matches!(c, '<' | '>'))
        .collect()
}

/// Whether YouTube's answer to a playlist edit says it worked.
fn succeeded(reply: &Value) -> Result<(), ApiError> {
    match read::edit_status(reply) {
        Some(status) if status == SUCCEEDED => Ok(()),
        status => Err(refused(status.as_deref().unwrap_or("no answer"))),
    }
}

fn refused(status: &str) -> ApiError {
    ApiError::Unexpected(format!(
        "the playlist was not changed ({})",
        redact::urls(status)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_and_saving() {
        assert_eq!(like_endpoint(Rating::Like), "like/like");
        assert_eq!(like_endpoint(Rating::Dislike), "like/dislike");
        assert_eq!(like_endpoint(Rating::Indifferent), "like/removelike");
        assert_eq!(
            song_target("abcdefghijk"),
            json!({"target": {"videoId": "abcdefghijk"}})
        );
        assert_eq!(
            playlist_target("OLAK5uy_album"),
            json!({"target": {"playlistId": "OLAK5uy_album"}})
        );
        assert_eq!(
            playlist_target("VLPLmine"),
            json!({"target": {"playlistId": "PLmine"}})
        );
    }

    #[test]
    fn subscribing() {
        assert_eq!(subscription_endpoint(true), "subscription/subscribe");
        assert_eq!(subscription_endpoint(false), "subscription/unsubscribe");
        assert_eq!(
            channels_body("UCartist"),
            json!({"channelIds": ["UCartist"]})
        );
    }

    #[test]
    fn making_and_deleting_playlists() {
        assert_eq!(
            create_playlist_body(" Road <trip> ", "For the car", Privacy::Unlisted, &[]),
            json!({
                "title": "Road trip",
                "description": "For the car",
                "privacyStatus": "UNLISTED"
            })
        );
        let songs = ["song0000001".to_string(), "song0000002".to_string()];
        let body = create_playlist_body("Mix", "", Privacy::default(), &songs);
        assert_eq!(body["privacyStatus"], "PRIVATE");
        assert_eq!(body["videoIds"], json!(["song0000001", "song0000002"]));
        assert_eq!(Privacy::Public.status(), "PUBLIC");
        assert_eq!(playlist_body("VLPLmine"), json!({"playlistId": "PLmine"}));
    }

    #[test]
    fn editing_a_playlists_details() {
        assert_eq!(
            details_actions(" Road <trip> ", "For the car", Privacy::Unlisted),
            [
                json!({"action": "ACTION_SET_PLAYLIST_NAME", "playlistName": "Road trip"}),
                json!({"action": "ACTION_SET_PLAYLIST_DESCRIPTION", "playlistDescription": "For the car"}),
                json!({"action": "ACTION_SET_PLAYLIST_PRIVACY", "playlistPrivacy": "UNLISTED"}),
            ]
        );
        assert_eq!(
            Privacy::from_subtitle("Playlist • Public • 2024"),
            Some(Privacy::Public)
        );
        assert_eq!(Privacy::from_subtitle("Auto playlist • 2026"), None);
    }

    #[test]
    fn editing_playlists() {
        assert_eq!(
            edit_body("VLPLmine", vec![rename_action("New name")]),
            json!({
                "playlistId": "PLmine",
                "actions": [{"action": "ACTION_SET_PLAYLIST_NAME", "playlistName": "New name"}]
            })
        );
        assert_eq!(
            add_actions(&["song0000001".to_string()]),
            [json!({
                "action": "ACTION_ADD_VIDEO",
                "addedVideoId": "song0000001",
                "dedupeOption": "DEDUPE_OPTION_SKIP"
            })]
        );
        // The same song twice: each row by its own ID.
        let rows = [
            ("song0000001".to_string(), "ROWA".to_string()),
            ("song0000001".to_string(), "ROWB".to_string()),
        ];
        assert_eq!(
            remove_actions(&rows),
            [
                json!({"action": "ACTION_REMOVE_VIDEO", "setVideoId": "ROWA", "removedVideoId": "song0000001"}),
                json!({"action": "ACTION_REMOVE_VIDEO", "setVideoId": "ROWB", "removedVideoId": "song0000001"}),
            ]
        );
        assert!(
            refused("STATUS_FAILED")
                .to_string()
                .contains("STATUS_FAILED")
        );
    }

    #[test]
    fn sharing_playlists() {
        let link = "https://music.youtube.com/playlist?list=PLabc&jct=TOKEN";
        let invite = crate::invite::playlist_link(link).unwrap().invite.unwrap();
        assert_eq!(
            edit_body("VLPLabc", vec![join_action(&invite)]),
            json!({
                "playlistId": "PLabc",
                "actions": [{"action": "ACTION_JOIN_COLLABORATION", "joinCollaborationToken": "TOKEN"}]
            })
        );
        assert_eq!(
            invite_action(),
            json!({"action": "ACTION_CREATE_COLLABORATION_INVITE_LINK"})
        );
        assert_eq!(
            stop_action(),
            json!({"action": "ACTION_SET_CLOSED_TO_CONTRIBUTIONS", "closedToContributions": true})
        );
        assert_eq!(
            close_action(),
            json!({"action": "ACTION_REVOKE_COLLABORATION_TOKENS"})
        );
        assert_eq!(
            voting_action(VotePermission::Collaborators),
            json!({"action": "ACTION_SET_ALLOW_ITEM_VOTE", "itemVotePermission": 2})
        );
        assert_eq!(
            privacy_action(Privacy::Unlisted),
            json!({"action": "ACTION_SET_PLAYLIST_PRIVACY", "playlistPrivacy": "UNLISTED"})
        );
        assert_eq!(
            panel_body("0ggk"),
            json!({"panelId": "PAplaylist_collaborate", "params": "0ggk"})
        );
        assert!(succeeded(&json!({"status": "STATUS_SUCCEEDED"})).is_ok());
        assert!(succeeded(&json!({"status": "STATUS_FAILED"})).is_err());
        assert!(succeeded(&json!({})).is_err());
    }

    #[test]
    fn a_playlists_kept_order() {
        assert_eq!(
            PlaylistOrder::TopVoted.action(),
            json!({"action": "ACTION_SET_PLAYLIST_VIDEO_ORDER", "playlistVideoOrder": 6})
        );
        assert_eq!(
            PlaylistOrder::Title.action(),
            json!({
                "action": "ACTION_SET_PLAYLIST_DYNAMIC_SORT_PREFERENCE",
                "playlistDynamicSortPreference": 1
            })
        );
        for order in PlaylistOrder::ALL {
            assert_eq!(PlaylistOrder::from_action(&order.action()), Some(order));
        }
        // Nothing else a reply holds is ever sent back.
        for other in [
            json!({"action": "ACTION_SET_PLAYLIST_VIDEO_ORDER", "playlistVideoOrder": 9}),
            json!({"action": "ACTION_SET_PLAYLIST_VIDEO_ORDER"}),
            json!({"action": "ACTION_REMOVE_VIDEO", "playlistVideoOrder": 6}),
            json!({}),
        ] {
            assert_eq!(PlaylistOrder::from_action(&other), None);
        }
    }

    #[test]
    fn searching() {
        assert_eq!(suggestions_body("fad"), json!({"input": "fad"}));
        // Nothing typed yet: the past searches.
        assert_eq!(suggestions_body(""), json!({"input": ""}));
        assert_eq!(feedback_body("t"), json!({"feedbackTokens": ["t"]}));
        // A whole album or playlist added, as ytmusicapi adds a source.
        assert_eq!(
            add_list_action("OLAK5uy_a"),
            json!({"action": "ACTION_ADD_PLAYLIST", "addedFullListId": "OLAK5uy_a"})
        );
        assert_eq!(
            search_body("daft punk", SearchFilter::Songs.params()),
            json!({"query": "daft punk", "params": "EgWKAQIIAWoMEA4QChADEAQQCRAF"})
        );
        assert_eq!(
            SearchFilter::Albums.params(),
            "EgWKAQIYAWoMEA4QChADEAQQCRAF"
        );
        assert_eq!(
            SearchFilter::Artists.params(),
            "EgWKAQIgAWoMEA4QChADEAQQCRAF"
        );
        assert_eq!(
            SearchFilter::Playlists.params(),
            "EgeKAQQoAEABagwQDhAKEAMQBBAJEAU%3D"
        );
        assert_eq!(
            SearchFilter::FeaturedPlaylists.params(),
            "EgeKAQQoADgBagwQDhAKEAMQBBAJEAU%3D"
        );
    }

    #[test]
    fn library_pages() {
        assert_eq!(browse_body("MPLYt_x"), json!({"browseId": "MPLYt_x"}));
        let ids: Vec<&str> = [
            LibraryTab::Playlists,
            LibraryTab::Songs,
            LibraryTab::Albums,
            LibraryTab::Artists,
            LibraryTab::Profiles,
            LibraryTab::Podcasts,
            LibraryTab::Subscriptions,
        ]
        .iter()
        .map(|t| t.browse_id())
        .collect();
        assert_eq!(
            ids,
            [
                "FEmusic_liked_playlists",
                "FEmusic_liked_videos",
                "FEmusic_liked_albums",
                "FEmusic_library_corpus_track_artists",
                "FEmusic_library_user_profile_channels_list",
                "FEmusic_library_non_music_audio_list",
                "FEmusic_library_corpus_artists"
            ]
        );
        // Profiles' chip sends params of its own (measured signed in).
        assert_eq!(LibraryTab::Profiles.params(), Some("ggMCCAc="));
        assert_eq!(LibraryTab::Podcasts.params(), None);
    }
}
