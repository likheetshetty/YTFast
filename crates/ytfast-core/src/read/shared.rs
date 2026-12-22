//! What a playlist made by several people says beyond an ordinary one: who
//! added each song and its votes (its rows), who makes it and who may vote
//! (its header), and the people in it with their invite link (YouTube
//! Music's Collaborate panel).
//!
//! The rows' faces, vote totals and the header come from a real reply; the
//! voting buttons from the JSON in ytmusicapi's issue 871; the edit header
//! follows ytmusicapi. The panel's two shapes are only reported by others,
//! so `None` is an answer everything here allows for.

use serde_json::Value;

use super::{Thumb, find_key};
use crate::invite::InviteLink;
use crate::library::{Privacy, VotePermission};

/// What a song's row says on a playlist made by several people. Read with
/// the row and never saved: the tokens in it are YouTube's to change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedRow {
    /// Who added the song.
    pub added_by: Option<AddedBy>,
    pub votes: Option<Votes>,
    /// Its menu can take it out of the playlist: a member's own song, or
    /// any on the account's own playlist.
    pub removable: bool,
}

/// Who added a song. A playlist YouTube makes of several people's taste can
/// name several.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddedBy {
    /// "Alex", or "Alex and Sam".
    pub names: String,
    pub pictures: Vec<Thumb>,
    /// Their page (`UC...`).
    pub channel: Option<String>,
}

/// The account's vote for a song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vote {
    #[default]
    None,
    Up,
    Down,
}

/// A song's votes in a playlist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Votes {
    /// The account's own, as the row said.
    pub mine: Vote,
    /// The total as YouTube writes it, for each vote the account may give
    /// (none, up, down).
    counts: [String; 3],
    /// `None` where the account may only see the total.
    tokens: Option<VoteTokens>,
}

/// What casts each vote and takes it back.
#[derive(Clone, PartialEq, Eq)]
struct VoteTokens {
    up: String,
    undo_up: String,
    down: String,
    undo_down: String,
}

impl std::fmt::Debug for VoteTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VoteTokens(hidden)")
    }
}

impl Votes {
    /// Votes the account can give, for the demo and the tests: the total
    /// without its own, and made-up tokens beginning with `name`.
    pub fn made_up(total: i64, mine: Vote, name: &str) -> Self {
        Self {
            mine,
            counts: [total, total + 1, total - 1].map(|n| n.to_string()),
            tokens: Some(VoteTokens {
                up: format!("{name}-up"),
                undo_up: format!("{name}-undo-up"),
                down: format!("{name}-down"),
                undo_down: format!("{name}-undo-down"),
            }),
        }
    }

    /// The total while the account's vote is `mine`.
    pub fn count(&self, mine: Vote) -> &str {
        &self.counts[mine as usize]
    }

    /// Whether the account may vote.
    pub fn open(&self) -> bool {
        self.tokens.is_some()
    }

    /// The token that changes the account's vote from `from` to `to`.
    pub fn token(&self, from: Vote, to: Vote) -> Option<&str> {
        let tokens = self.tokens.as_ref()?;
        Some(match (from, to) {
            (_, Vote::Up) => &tokens.up,
            (_, Vote::Down) => &tokens.down,
            (Vote::Up, Vote::None) => &tokens.undo_up,
            (Vote::Down, Vote::None) => &tokens.undo_down,
            (Vote::None, Vote::None) => return None,
        })
    }
}

/// What a playlist's header says of the people who make it, and, on the
/// account's own playlist, of who may see it and vote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shared {
    /// Made with other people (its faces open YouTube Music's Collaborate
    /// panel).
    pub collaborative: bool,
    /// Its people's faces, the owner's first.
    pub pictures: Vec<Thumb>,
    /// What asks for that panel (`Session::collaboration`).
    pub panel: Option<String>,
    pub privacy: Option<Privacy>,
    /// Who may vote; `None` where the playlist has no such setting.
    pub voting: Option<VotePermission>,
}

impl Shared {
    /// Several people make it: collaborators, or the people of a playlist
    /// YouTube makes from their taste.
    pub fn several(&self) -> bool {
        self.collaborative || self.pictures.len() > 1
    }
}

/// A playlist's people and invite, from its Collaborate panel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collaboration {
    pub on: Option<bool>,
    /// Whether an invite link still lets new people in.
    pub allow_new: Option<bool>,
    /// The link that stands, where the panel gives it.
    pub link: Option<InviteLink>,
    pub people: Vec<Member>,
}

/// One of a playlist's people.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    /// "Owner", as YouTube says it; empty for the others.
    pub role: String,
    pub picture: Option<Thumb>,
    pub channel: Option<String>,
}

fn string_at(node: &Value, pointer: &str) -> Option<String> {
    node.pointer(pointer)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The face in an `avatarViewModel`.
pub(super) fn face(avatar: &Value) -> Option<Thumb> {
    let url = string_at(avatar, "/image/sources/0/url")?;
    (url.starts_with("https://")).then_some(Thumb {
        url,
        width: 48,
        height: 48,
    })
}

/// The faces of an `avatarStackViewModel`.
pub(super) fn faces(stack: &Value) -> Vec<Thumb> {
    avatars(stack).filter_map(face).collect()
}

fn avatars(stack: &Value) -> impl Iterator<Item = &Value> {
    stack
        .get("avatars")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|avatar| avatar.get("avatarViewModel"))
}

/// Reads [`SharedRow`] from a song's row; `None` on an ordinary playlist.
pub(super) fn shared_row(row: &Value, removable: bool) -> Option<Box<SharedRow>> {
    let added_by = row
        .pointer("/contributorsAvatars/avatarStackViewModel")
        .and_then(added_by);
    let votes = votes(row);
    (added_by.is_some() || votes.is_some()).then(|| {
        Box::new(SharedRow {
            added_by,
            votes,
            removable,
        })
    })
}

fn added_by(stack: &Value) -> Option<AddedBy> {
    let names: Vec<String> = avatars(stack)
        .filter_map(|avatar| string_at(avatar, "/accessibilityText"))
        .collect();
    // Several people at once are named on the stack, not on each face.
    let label = string_at(stack, "/rendererContext/accessibilityContext/label");
    let names = if names.is_empty() {
        label.unwrap_or_default()
    } else {
        names.join(", ")
    };
    let pictures = faces(stack);
    (!names.is_empty()).then(|| AddedBy {
        names,
        pictures,
        channel: string_at(
            stack,
            "/rendererContext/commandContext/onTap/innertubeCommand/browseEndpoint/browseId",
        ),
    })
}

/// A row's votes: with their buttons where the account may vote, else the
/// total alone (`voteCount`; the `voteSortValue` beside it is no count).
fn votes(row: &Value) -> Option<Votes> {
    let voting = row
        .get("engagementBar")
        .and_then(|bar| find_key(bar, "votingViewModel"));
    let Some(voting) = voting else {
        let total = row.pointer("/playlistItemData/voteCount")?.as_i64()?;
        return Some(Votes {
            counts: [(); 3].map(|()| total.to_string()),
            ..Votes::default()
        });
    };
    let state = voting.get("initialState")?;
    let count = |key: &str| {
        string_at(state, &format!("/{key}")).or_else(|| {
            state
                .get("votes")
                .and_then(Value::as_i64)
                .map(|n| n.to_string())
        })
    };
    let token = |button: &str, side: &str| {
        find_key(
            voting.pointer(&format!("/{button}/toggleButtonViewModel/{side}"))?,
            "feedbackToken",
        )?
        .as_str()
        .map(str::to_string)
    };
    let tokens = || {
        Some(VoteTokens {
            up: token("upvoteButton", "defaultButtonViewModel")?,
            undo_up: token("upvoteButton", "toggledButtonViewModel")?,
            down: token("downvoteButton", "defaultButtonViewModel")?,
            undo_down: token("downvoteButton", "toggledButtonViewModel")?,
        })
    };
    Some(Votes {
        mine: match state.get("status").and_then(Value::as_str) {
            Some("VOTE_STATUS_UPVOTED") => Vote::Up,
            Some("VOTE_STATUS_DOWNVOTED") => Vote::Down,
            _ => Vote::None,
        },
        counts: [
            count("compactVotes")?,
            count("compactVotesUpvoted")?,
            count("compactVotesDownvoted")?,
        ],
        tokens: tokens(),
    })
}

/// YouTube Music's name for the Collaborate panel.
pub(crate) const PANEL: &str = "PAplaylist_collaborate";

/// Reads [`Shared`] from a playlist's header `h`, and from `own`, the frame
/// around the account's own (`musicEditablePlaylistDetailHeaderRenderer`);
/// `None` when they say nothing of it.
pub(super) fn shared_header(h: &Value, own: Option<&Value>) -> Option<Box<Shared>> {
    let stack = h.pointer("/facepile/avatarStackViewModel");
    let tap = stack
        .and_then(|s| {
            s.pointer(
                "/rendererContext/commandContext/onTap/innertubeCommand/showEngagementPanelEndpoint",
            )
        })
        .filter(|tap| string_at(tap, "/identifier/tag").as_deref() == Some(PANEL));
    let edit = own.and_then(|own| own.pointer("/editHeader/musicPlaylistEditHeaderRenderer"));
    let voting = edit
        .and_then(|e| e.get("voteDropdown"))
        .and_then(|menu| find_key(menu, "entries"))
        .and_then(Value::as_array)
        .and_then(|entries| {
            entries.iter().find_map(|entry| {
                let entry = entry.get("dropdownItemRenderer")?;
                (entry.get("isSelected")?.as_bool()?)
                    .then(|| entry.get("int32Value")?.as_i64())
                    .flatten()
            })
        })
        .and_then(VotePermission::from_number);
    let shared = Shared {
        collaborative: tap.is_some(),
        pictures: stack.map(faces).unwrap_or_default(),
        panel: tap.and_then(|tap| string_at(tap, "/globalConfiguration/params")),
        privacy: edit
            .and_then(|e| e.get("privacy"))
            .and_then(Value::as_str)
            .and_then(Privacy::from_status),
        voting,
    };
    // One maker's face is in the header already.
    (shared.several() || shared.privacy.is_some() || shared.voting.is_some())
        .then(|| Box::new(shared))
}

/// Reads YouTube Music's Collaborate panel (`get_panel`), in either shape
/// seen; `None` when the reply is neither.
pub fn collaboration(reply: &Value) -> Option<Collaboration> {
    let mut found = Collaboration::default();
    if let Some(panel) = find_key(reply, "playlistCollaborationViewModel") {
        let on = |key: &str| {
            find_key(panel, key)
                .and_then(|setting| find_key(setting, "switchedOnByDefault"))
                .and_then(Value::as_bool)
        };
        found.on = on("collaboratePlaylistCollaborationSetting");
        found.allow_new = on("allowNewCollaboratorsPlaylistCollaborationSetting");
        found.link = panel
            .get("copyLinkButton")
            .and_then(|button| find_key(button, "shortUrl"))
            .and_then(Value::as_str)
            .and_then(InviteLink::read);
        found.people = panel
            .get("playlistCollaborators")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(member)
            .collect();
    }
    if let Some(form) = find_key(reply, "playlistCollaborationFormSchema")
        .and_then(|form| find_key(form, "initialValues"))
    {
        let value = |key: &str| form.get(key).and_then(Value::as_bool);
        found.on = found.on.or(value("isCollaborationEnabled"));
        found.allow_new = found.allow_new.or(value("isAllowNewCollaboratorsEnabled"));
    }
    (found != Collaboration::default()).then_some(found)
}

fn member(item: &Value) -> Option<Member> {
    let item = item.get("contentListItemViewModel")?;
    Some(Member {
        name: string_at(item, "/title/content")?,
        role: item
            .get("metadata")
            .and_then(|m| find_key(m, "metadataParts"))
            .and_then(|parts| string_at(parts, "/0/text/content"))
            .unwrap_or_default(),
        picture: find_key(item, "avatarViewModel").and_then(face),
        channel: find_key(item, "browseId")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::super::{page, tracks};
    use super::*;
    use serde_json::json;

    fn fixture(name: &str) -> Value {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn a_shared_playlists_rows_say_who_added_them_and_their_votes() {
        let rows = tracks(&fixture("playlist_voting_signed_out.json"));
        assert_eq!(rows.len(), 2);
        for row in &rows {
            let by = row.shared().and_then(|s| s.added_by.as_ref()).unwrap();
            assert_eq!(by.names, "Alex Owner");
            assert_eq!(by.pictures.len(), 1);
            assert_eq!(by.channel.as_deref(), Some("UCexampleowner0000000000"));
        }
        // Signed out: the total alone, on the song that has one.
        let votes = rows[0].shared().unwrap().votes.as_ref().unwrap();
        assert_eq!(votes.count(Vote::None), "2");
        assert!(!votes.open());
        assert_eq!(votes.token(Vote::None, Vote::Up), None);
        assert_eq!(rows[1].shared().unwrap().votes, None);
        // An ordinary playlist says neither.
        for name in [
            "playlist_signed_in_premium.json",
            "playlist_signed_out.json",
        ] {
            assert!(tracks(&fixture(name)).iter().all(|t| t.shared().is_none()));
        }
    }

    /// The row of ytmusicapi's issue 871, its tokens replaced.
    fn voting_row(status: &str) -> Value {
        let button = |cast: &str, undo: &str| {
            let side = |token: &str| {
                json!({"buttonViewModel": {"onTap": {"innertubeCommand": {
                    "feedbackEndpoint": {"feedbackToken": token}
                }}}})
            };
            json!({"toggleButtonViewModel": {
                "defaultButtonViewModel": side(cast),
                "toggledButtonViewModel": side(undo),
                "isToggled": false
            }})
        };
        json!({
            "playlistItemData": {"videoId": "abcdefghijk", "playlistSetVideoId": "56B44F6D10557CC6"},
            "engagementBar": {"engagementBarViewModel": {"actions": [{"votingViewModel": {
                "upvoteButton": button("UP", "UNDO_UP"),
                "downvoteButton": button("DOWN", "UNDO_DOWN"),
                "initialState": {
                    "votes": 1,
                    "status": status,
                    "compactVotes": "0",
                    "compactVotesUpvoted": "1",
                    "compactVotesDownvoted": "-1"
                },
                "itemId": "56B44F6D10557CC6"
            }}]}}
        })
    }

    #[test]
    fn a_vote_is_cast_and_taken_back_by_its_rows_tokens() {
        let row = shared_row(&voting_row("VOTE_STATUS_UPVOTED"), false).unwrap();
        let votes = row.votes.unwrap();
        assert_eq!(votes.mine, Vote::Up);
        assert_eq!(
            [Vote::None, Vote::Up, Vote::Down].map(|v| votes.count(v)),
            ["0", "1", "-1"]
        );
        assert_eq!(votes.token(Vote::Up, Vote::None), Some("UNDO_UP"));
        assert_eq!(votes.token(Vote::Up, Vote::Down), Some("DOWN"));
        assert_eq!(votes.token(Vote::None, Vote::Up), Some("UP"));
        assert_eq!(votes.token(Vote::Down, Vote::None), Some("UNDO_DOWN"));
        assert!(!format!("{votes:?}").contains("UNDO"), "tokens are hidden");
        let none = shared_row(&voting_row("VOTE_STATUS_INDIFFERENT"), false).unwrap();
        assert_eq!(none.votes.unwrap().mine, Vote::None);
    }

    #[test]
    fn several_people_on_one_row_are_named_together() {
        let avatar = |n: u32| {
            json!({"avatarViewModel": {"image": {"sources": [
                {"url": format!("https://yt3.ggpht.com/face{n}=s48")}
            ]}}})
        };
        let row = json!({"contributorsAvatars": {"avatarStackViewModel": {
            "avatars": [avatar(1), avatar(2)],
            "rendererContext": {"accessibilityContext": {"label": "Alex and Sam"}}
        }}});
        let by = shared_row(&row, true).unwrap().added_by.unwrap();
        assert_eq!(by.names, "Alex and Sam");
        assert_eq!(by.pictures.len(), 2);
        assert_eq!(by.channel, None);
    }

    #[test]
    fn a_shared_playlists_header_names_its_people() {
        let header = page(&fixture("playlist_voting_signed_out.json"))
            .header
            .unwrap();
        assert_eq!(header.owner, "Alex Owner");
        let shared = header.shared.expect("shared");
        assert!(shared.collaborative && shared.several());
        assert_eq!(shared.pictures.len(), 1);
        assert_eq!(
            shared.panel.as_deref(),
            Some("0ggkCiJQTGE5MFk4Nm1qVzNmS01yVl9FUFoyLVdaSDhhNTBzcy1i")
        );
        // An album says nothing of the kind.
        let album = page(&fixture("album.json")).header.unwrap();
        assert_eq!(album.shared, None);
        // The account's own, not shared: only who can see it.
        let own = page(&fixture("playlist_signed_in_premium.json"))
            .header
            .unwrap()
            .shared
            .unwrap();
        assert!(!own.several());
        assert_eq!(own.privacy, Some(Privacy::Private));
        assert_eq!(own.voting, None);
    }

    #[test]
    fn several_makers_are_named_without_by() {
        let face = |n: u32| {
            json!({"avatarViewModel": {"image": {"sources": [
                {"url": format!("https://yt3.ggpht.com/face{n}=s48")}
            ]}}})
        };
        let reply = json!({"musicResponsiveHeaderRenderer": {
            "title": {"runs": [{"text": "Beach"}]},
            "facepile": {"avatarStackViewModel": {
                "avatars": [face(1), face(2), {"avatarViewModel": {}}],
                "rendererContext": {"accessibilityContext": {"label": "by Alex and 1 other"}}
            }}
        }});
        let header = page(&reply).header.unwrap();
        assert_eq!(header.owner, "Alex and 1 other");
        let shared = header.shared.unwrap();
        assert_eq!(shared.pictures.len(), 2);
        assert!(shared.several() && !shared.collaborative);
    }

    #[test]
    fn the_edit_header_says_who_can_see_and_vote() {
        let entry = |number: i64, selected: bool| json!({"dropdownItemRenderer": {"isSelected": selected, "int32Value": number}});
        let own = json!({"editHeader": {"musicPlaylistEditHeaderRenderer": {
            "privacy": "UNLISTED",
            "voteDropdown": {"dropdownRenderer": {"entries": [
                entry(1, false), entry(2, false), entry(3, true)
            ]}}
        }}});
        let shared = shared_header(&json!({}), Some(&own)).unwrap();
        assert_eq!(shared.privacy, Some(Privacy::Unlisted));
        assert_eq!(shared.voting, Some(VotePermission::Off));
        assert_eq!(shared_header(&json!({}), Some(&json!({}))), None);
    }

    #[test]
    fn the_panel_is_read_in_either_shape() {
        let switch = |on: bool| json!({"switchListItemViewModel": {"switchedOnByDefault": on}});
        let link = "https://music.youtube.com/playlist?list=PLabc&jct=T";
        let first = json!({"content": {"playlistCollaborationViewModel": {
            "collaboratePlaylistCollaborationSetting": switch(true),
            "allowNewCollaboratorsPlaylistCollaborationSetting": switch(false),
            "copyLinkButton": {"buttonViewModel": {"onTap": {"copyLinkCommand": {"shortUrl": link}}}},
            "playlistCollaborators": [
                {"contentListItemViewModel": {
                    "title": {"content": "Alex"},
                    "metadata": {"contentMetadataViewModel": {"metadataRows": [
                        {"metadataParts": [{"text": {"content": "Owner"}}]}
                    ]}},
                    "leadingAccessory": {"avatarViewModel": {"image": {"sources": [
                        {"url": "https://yt3.ggpht.com/alex=s48"}
                    ]}}},
                    "onTap": {"browseEndpoint": {"browseId": "UCalex"}}
                }},
                {"contentListItemViewModel": {"title": {"content": "Sam"}}},
                {"contentListItemViewModel": {}}
            ]
        }}});
        let found = collaboration(&first).unwrap();
        assert_eq!((found.on, found.allow_new), (Some(true), Some(false)));
        assert_eq!(found.link.as_ref().map(InviteLink::as_str), Some(link));
        let people: Vec<(&str, &str)> = found
            .people
            .iter()
            .map(|p| (p.name.as_str(), p.role.as_str()))
            .collect();
        assert_eq!(people, [("Alex", "Owner"), ("Sam", "")]);
        assert_eq!(found.people[0].channel.as_deref(), Some("UCalex"));
        let second = json!({"playlistCollaborationFormSchema": {"initialValues": {
            "isCollaborationEnabled": true, "isAllowNewCollaboratorsEnabled": false
        }}});
        let found = collaboration(&second).unwrap();
        assert_eq!((found.on, found.allow_new), (Some(true), Some(false)));
        // Neither, or a panel with nothing in it.
        assert_eq!(collaboration(&json!({"contents": {}})), None);
        assert_eq!(
            collaboration(&json!({"playlistCollaborationViewModel": {}})),
            None
        );
    }
}
