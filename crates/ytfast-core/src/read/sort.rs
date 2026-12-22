//! A page's sort button: the Library's "Recent activity", "A to Z" and so
//! on (`musicSortFilterButtonRenderer`), and a playlist's "Top voted",
//! "Newest first" and so on (`sortFilterSubMenuRenderer`).

use serde_json::Value;

use super::{collect, find_key, text};
use crate::library::PlaylistOrder;

/// A page's sort button: the order shown, and every order it offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SortMenu {
    /// "Recent activity", as the button says.
    pub chosen: String,
    pub orders: Vec<SortOrder>,
}

/// One order a sort button offers: its words, and the page in that order
/// (a browse request: its page and `params`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SortOrder {
    pub title: String,
    pub browse_id: String,
    pub params: String,
    /// On some of the account's own playlists, choosing an order keeps the
    /// playlist in it, for everyone: that order, with no page to ask for.
    pub keeps: Option<PlaylistOrder>,
}

/// The page's sort button, when it has one with orders that can be read.
pub(super) fn sort_menu(reply: &Value) -> Option<SortMenu> {
    let Some(button) = find_key(reply, "musicSortFilterButtonRenderer") else {
        return playlist_menu(reply);
    };
    let chosen = button.get("title").and_then(text)?;
    let orders: Vec<SortOrder> = button
        .pointer("/menu/musicMultiSelectMenuRenderer/options")?
        .as_array()?
        .iter()
        .filter_map(|option| {
            let item = option.get("musicMultiSelectMenuItemRenderer")?;
            let title = item.get("title").and_then(text)?;
            let token = find_key(item, "reloadContinuationData")?
                .get("continuation")?
                .as_str()?;
            let (browse_id, params) = reloaded_browse(token)?;
            Some(SortOrder {
                title,
                browse_id,
                params,
                keeps: None,
            })
        })
        .collect();
    (!orders.is_empty()).then_some(SortMenu { chosen, orders })
}

/// A playlist's orders. Each names, by a key, a command that stands
/// elsewhere in the reply (`commandEntity`) and reloads the page; on the
/// account's own playlists others report an edit that keeps the order.
fn playlist_menu(reply: &Value) -> Option<SortMenu> {
    let menu = find_key(reply, "sortFilterSubMenuRenderer")?;
    let mut commands = Vec::new();
    collect(reply, "commandEntity", &mut commands);
    let mut chosen = String::new();
    let orders: Vec<SortOrder> = menu
        .get("subMenuItems")?
        .as_array()?
        .iter()
        .filter_map(|item| {
            let title = item.get("title")?.as_str()?.to_string();
            let order = if let Some(edit) = find_key(item, "playlistEditEndpoint") {
                SortOrder {
                    keeps: Some(PlaylistOrder::from_action(edit.pointer("/actions/0")?)?),
                    title,
                    ..SortOrder::default()
                }
            } else {
                let key = find_key(item, "commandEntityKey")?;
                let command = commands.iter().find(|c| c.get("key") == Some(key))?;
                let token = find_key(command, "reloadContinuationData")?
                    .get("continuation")?
                    .as_str()?;
                let (browse_id, params) = reloaded_browse(token)?;
                SortOrder {
                    title,
                    browse_id,
                    params,
                    keeps: None,
                }
            };
            if item.get("selected").and_then(Value::as_bool) == Some(true) {
                chosen.clone_from(&order.title);
            }
            Some(order)
        })
        .collect();
    (!orders.is_empty()).then_some(SortMenu { chosen, orders })
}

/// The page a reload token asks for. Such a token is a browse request in
/// YouTube's binary form (protobuf), base64 encoded: one field holding the
/// page's ID (field 2) and its `params` (field 3). `None` for any other.
fn reloaded_browse(token: &str) -> Option<(String, String)> {
    let bytes = base64(&token.replace("%3D", "="))?;
    fields(&bytes)?.into_iter().find_map(|(_, inner)| {
        let inner = fields(inner)?;
        let field = |number| {
            inner
                .iter()
                .find(|(n, _)| *n == number)
                .and_then(|(_, value)| std::str::from_utf8(value).ok())
                .map(str::to_string)
        };
        Some((field(2)?, field(3)?))
    })
}

/// The length-delimited fields of a protobuf message, with their numbers;
/// `None` when the bytes are not one.
fn fields(mut bytes: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let key = varint(&mut bytes)?;
        match key & 7 {
            0 => {
                varint(&mut bytes)?;
            }
            1 => bytes = bytes.get(8..)?,
            2 => {
                let length = usize::try_from(varint(&mut bytes)?).ok()?;
                let value = bytes.get(..length)?;
                out.push((key >> 3, value));
                bytes = &bytes[length..];
            }
            5 => bytes = bytes.get(4..)?,
            _ => return None,
        }
    }
    Some(out)
}

/// A protobuf number (7 bits a byte, least significant first).
fn varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

/// Base64, in either alphabet (`+/` or `-_`), padding optional.
fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The Library's front page's button, as YouTube Music sends it (the
    /// three orders' tokens are real; nothing in them is the account's).
    fn landing_button() -> Value {
        let option = |title: &str, token: &str| {
            json!({"musicMultiSelectMenuItemRenderer": {
                "title": {"runs": [{"text": title}]},
                "selectedCommand": {"commandExecutorCommand": {"commands": [
                    {"musicCheckboxFormItemMutatedCommand": {"newCheckedState": true}},
                    {"browseSectionListReloadEndpoint": {"continuation": {
                        "reloadContinuationData": {"continuation": token, "showSpinnerOverlay": true}
                    }}}
                ]}},
                "selectedIcon": {"iconType": "CHECK"}
            }})
        };
        json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {
            "sectionListRenderer": {"contents": [{"itemSectionRenderer": {"contents": [
                {"musicSideAlignedItemRenderer": {"endItems": [{"musicSortFilterButtonRenderer": {
                    "title": {"runs": [{"text": "Recent activity"}]},
                    "icon": {"iconType": "CHEVRON_DOWN"},
                    "menu": {"musicMultiSelectMenuRenderer": {
                        "title": {"musicMenuTitleRenderer": {"primaryText": {"runs": [{"text": "Sort by"}]}}},
                        "options": [
                            option("Recent activity", "4qmFsgIrEhdGRW11c2ljX2xpYnJhcnlfbGFuZGluZxoQZ2dNR0tnUUlCaEFCb0FZQg%3D%3D"),
                            option("Recently saved", "4qmFsgIrEhdGRW11c2ljX2xpYnJhcnlfbGFuZGluZxoQZ2dNR0tnUUlBQkFCb0FZQg%3D%3D"),
                            option("Recently played", "4qmFsgIrEhdGRW11c2ljX2xpYnJhcnlfbGFuZGluZxoQZ2dNR0tnUUlCUkFCb0FZQg%3D%3D")
                        ]
                    }}
                }}]}}
            ]}}]}
        }}}]}}})
    }

    #[test]
    fn the_librarys_orders() {
        let menu = sort_menu(&landing_button()).expect("a sort button");
        assert_eq!(menu.chosen, "Recent activity");
        let orders: Vec<(&str, &str, &str)> = menu
            .orders
            .iter()
            .map(|o| (o.title.as_str(), o.browse_id.as_str(), o.params.as_str()))
            .collect();
        assert_eq!(
            orders,
            [
                (
                    "Recent activity",
                    "FEmusic_library_landing",
                    "ggMGKgQIBhABoAYB"
                ),
                (
                    "Recently saved",
                    "FEmusic_library_landing",
                    "ggMGKgQIABABoAYB"
                ),
                (
                    "Recently played",
                    "FEmusic_library_landing",
                    "ggMGKgQIBRABoAYB"
                ),
            ]
        );
        assert_eq!(sort_menu(&json!({})), None);
    }

    #[test]
    fn a_playlists_orders() {
        let path = format!(
            "{}/tests/fixtures/playlist_voting_signed_out.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let reply: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let menu = sort_menu(&reply).expect("a sort menu");
        assert_eq!(menu.chosen, "Top voted");
        let titles: Vec<&str> = menu.orders.iter().map(|o| o.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Top voted",
                "Default ordering",
                "Newest first",
                "Oldest first",
                "Title",
                "Artist",
                "Album"
            ]
        );
        let by_title = &menu.orders[4];
        assert_eq!(by_title.browse_id, "VLPLa90Y86mjW3fKMrV_EPZ2-WZH8a50ss-b");
        assert_eq!(by_title.params, "oAYBwgYCIgDaCAQIARAF");
        assert_eq!(by_title.keeps, None);
    }

    #[test]
    fn an_own_playlists_orders_are_kept() {
        let item = |title: &str, action: Value| {
            json!({"title": title, "selected": title == "Default ordering", "serviceEndpoint": {
                "playlistEditEndpoint": {"playlistId": "PLown", "actions": [action]}
            }})
        };
        let order =
            |n: u8| json!({"action": "ACTION_SET_PLAYLIST_VIDEO_ORDER", "playlistVideoOrder": n});
        let menu = sort_menu(&json!({"sortFilterSubMenuRenderer": {"subMenuItems": [
            item("Default ordering", order(0)),
            item("Top voted", order(6)),
            item("Something new", order(12)),
            {"title": "Without a command", "selected": false}
        ]}}))
        .unwrap();
        assert_eq!(menu.chosen, "Default ordering");
        let kept: Vec<_> = menu.orders.iter().map(|o| o.keeps).collect();
        assert_eq!(
            kept,
            [Some(PlaylistOrder::Manual), Some(PlaylistOrder::TopVoted)]
        );
    }

    #[test]
    fn a_reload_token_is_a_page_and_its_params() {
        // Library > Songs, A to Z.
        assert_eq!(
            reloaded_browse("4qmFsgIoEhRGRW11c2ljX2xpa2VkX3ZpZGVvcxoQZ2dNR0tnUUlBUkFBb0FZQg%3D%3D"),
            Some((
                "FEmusic_liked_videos".to_string(),
                "ggMGKgQIARAAoAYB".to_string()
            ))
        );
        // Not a token of this kind.
        assert_eq!(reloaded_browse("not base64!"), None);
        assert_eq!(reloaded_browse("AAAA"), None);
    }
}
