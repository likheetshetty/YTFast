//! Links to playlists: one pasted into the search box opens its playlist,
//! and an invite's (it carries a token, `jct`) offers to join it too.
//!
//! An invite's token lets whoever holds it into the playlist, so it is a
//! secret: these types never show it in `Debug`, and it is never logged or
//! saved.

use reqwest::Url;

/// Where YouTube's playlist links point.
const HOSTS: [&str; 4] = [
    "music.youtube.com",
    "www.youtube.com",
    "youtube.com",
    "m.youtube.com",
];
/// Longer than any token YouTube gives.
const MOST: usize = 512;

/// What lets its holder join a playlist: an invite link's `jct`.
#[derive(Clone, PartialEq, Eq)]
pub struct InviteToken(String);

impl InviteToken {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for InviteToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InviteToken(hidden)")
    }
}

/// A playlist's invite link, as YouTube made it: whoever opens it can join.
#[derive(Clone, PartialEq, Eq)]
pub struct InviteLink(String);

impl InviteLink {
    /// `url`, when it is an invite on YouTube's own site.
    pub fn read(url: &str) -> Option<Self> {
        let url = url.trim();
        (url.starts_with("https://") && playlist_link(url)?.invite.is_some())
            .then(|| Self(url.to_string()))
    }

    /// The address itself, to hand to the listener's friends.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for InviteLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InviteLink(hidden)")
    }
}

/// What a link to a playlist holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistLink {
    /// Without `VL`.
    pub playlist_id: String,
    /// It invites to join the playlist too.
    pub invite: Option<InviteToken>,
}

/// Reads a pasted link to a playlist on YouTube or YouTube Music, with or
/// without its `https://`; `None` for any other text or site.
pub fn playlist_link(text: &str) -> Option<PlaylistLink> {
    let text = text.trim();
    if text.contains(char::is_whitespace) {
        return None;
    }
    let url = if text.contains("://") {
        Url::parse(text).ok()?
    } else {
        // "music.youtube.com/playlist?...", as some browsers show it.
        HOSTS.iter().find(|host| text.starts_with(**host))?;
        Url::parse(&format!("https://{text}")).ok()?
    };
    let known = matches!(url.scheme(), "https" | "http")
        && url.host_str().is_some_and(|host| HOSTS.contains(&host))
        && url.path().trim_end_matches('/') == "/playlist";
    if !known {
        return None;
    }
    let part = |key: &str| {
        url.query_pairs()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.into_owned())
            .filter(|value| !value.is_empty() && value.len() <= MOST)
    };
    let id = part("list")?;
    let id = id.strip_prefix("VL").unwrap_or(&id);
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    if id.is_empty() || !id.chars().all(plain) {
        return None;
    }
    Some(PlaylistLink {
        playlist_id: id.to_string(),
        invite: part("jct").map(InviteToken),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_link_opens_its_playlist() {
        let link = playlist_link(" https://music.youtube.com/playlist?list=PLabc-_1&jct=T%2Dok ")
            .expect("an invite");
        assert_eq!(link.playlist_id, "PLabc-_1");
        assert_eq!(link.invite.as_ref().map(InviteToken::as_str), Some("T-ok"));
        // Without a token it only opens.
        let link = playlist_link("https://www.youtube.com/playlist?list=PLabc&si=share").unwrap();
        assert_eq!(link.invite, None);
        // As a browser's address bar shows it, and with a page's `VL`.
        let link = playlist_link("music.youtube.com/playlist?list=VLPLabc").unwrap();
        assert_eq!(link.playlist_id, "PLabc");
    }

    #[test]
    fn other_text_and_other_sites_are_no_playlist() {
        for text in [
            "",
            "road trip songs",
            "music.youtube.com",
            "https://music.youtube.com/watch?v=abcdefghijk&list=PLabc",
            "https://music.youtube.com/playlist",
            "https://music.youtube.com/playlist?list=",
            "https://music.youtube.com/playlist?list=PL%2F..%2Fx",
            "https://music.youtube.com.evil.example/playlist?list=PLabc&jct=T",
            "https://evil.example/playlist?list=PLabc&jct=T",
            "https://music.youtube.com@evil.example/playlist?list=PLabc",
            "music.youtube.com.evil.example/playlist?list=PLabc",
            "ftp://music.youtube.com/playlist?list=PLabc",
            "look: https://music.youtube.com/playlist?list=PLabc",
        ] {
            assert_eq!(playlist_link(text), None, "{text}");
        }
    }

    #[test]
    fn an_invite_is_youtubes_and_its_token_is_never_shown() {
        let url = "https://music.youtube.com/playlist?list=PLabc&jct=SECRET";
        let link = InviteLink::read(url).expect("an invite link");
        assert_eq!(link.as_str(), url);
        assert_eq!(
            InviteLink::read("https://music.youtube.com/playlist?list=PLabc"),
            None
        );
        assert_eq!(
            InviteLink::read("https://evil.example/playlist?list=PLabc&jct=S"),
            None
        );
        assert_eq!(
            InviteLink::read("http://music.youtube.com/playlist?list=PLabc&jct=S"),
            None
        );
        let shown = format!("{link:?} {:?}", playlist_link(url));
        assert!(!shown.contains("SECRET"), "{shown}");
    }
}
