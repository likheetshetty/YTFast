//! What YTFast opens with: Home, the menu's playlists and the account as
//! the last run saw them, with their covers. The sign-in is read afresh at
//! every start (a second or more), and until 1.21.0 the window showed only
//! that meanwhile. Kept in a folder of its own in YtFast's cache folder,
//! readable by this user only, without YouTube's tokens (`read::Page` leaves
//! them out); gone at Sign out. A folder that cannot be read (none yet,
//! damaged, an older YTFast's) is as none: the start then shows the sign-in,
//! as before. The demo has none, but for a look at a start
//! ([`DEMO_OPENING`]).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ytfast_core::read::{Item, Page, Thumb};

/// The demo opened as YTFast is, with the sign-in taking so many seconds:
/// for pictures of a start.
pub const DEMO_OPENING: &str = "YTFAST_DEMO_OPENING";

const SEEN: &str = "seen.json";
const COVERS: &str = "covers";

/// The most shelves of Home kept: YouTube sends three or so at first.
const SHELVES: usize = 6;
/// The most covers kept (about 30 KB each), and the most they may take.
const MOST_COVERS: usize = 80;
const COVERS_BYTES: usize = 4 * 1024 * 1024;

/// The account's name when YouTube did not say it.
pub const UNNAMED: &str = "your account";

/// The account, as the top bar shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Account {
    pub name: String,
    pub handle: Option<String>,
    pub photo: Option<String>,
    /// YouTube's own ID of the account and its channel, as a fingerprint
    /// (`backend::account_id`).
    pub id: Option<String>,
}

impl Account {
    /// Whether both are surely one account: by YouTube's ID, else by the
    /// handle, else by the name where neither has a handle. One that
    /// YouTube neither named nor numbered is nobody's.
    pub fn same(&self, other: &Self) -> bool {
        match (&self.id, &other.id, &self.handle, &other.handle) {
            (Some(a), Some(b), ..) | (_, _, Some(a), Some(b)) => a == b,
            (_, _, None, None) => self.name == other.name && self.name != UNNAMED,
            _ => false,
        }
    }

    /// This account, with the name and the photo it had `before` where
    /// YouTube did not say them this time.
    pub fn named_as(mut self, before: Option<&Self>) -> Self {
        if let Some(before) = before
            && self.name == UNNAMED
            && self.same(before)
        {
            self.name.clone_from(&before.name);
            self.handle.clone_from(&before.handle);
            self.photo.clone_from(&before.photo);
        }
        self
    }
}

/// What the last run saw.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Seen {
    pub account: Account,
    pub home: Page,
    pub library: Page,
}

impl Seen {
    pub fn new(account: Account, home: &Page, library: &Page) -> Self {
        Self {
            account,
            home: first_shelves(home),
            library: library.clone(),
        }
    }
}

/// As much of Home as is kept.
pub fn first_shelves(home: &Page) -> Page {
    Page {
        sections: home.sections.iter().take(SHELVES).cloned().collect(),
        header: home.header.clone(),
        sort: None,
    }
}

/// The pictures `page` shows, each known whatever size it is asked for in
/// ([`picture`]).
pub fn pictures(page: &Page) -> Vec<String> {
    let of = |thumb: &Option<Thumb>| thumb.as_ref().map(|t| picture(&t.url).to_string());
    page.sections
        .iter()
        .flat_map(|section| {
            of(&section.picture)
                .into_iter()
                .chain(section.items.iter().filter_map(move |item| match item {
                    Item::Track(track) => of(&track.thumbnail),
                    Item::Card(card) => of(&card.thumbnail),
                }))
        })
        .collect()
}

/// A picture's address without the size asked for: Google's image servers
/// take it after the last "=", and a video's still has its file's name for
/// one (`read::Thumb::sized`).
pub fn picture(url: &str) -> &str {
    if url.starts_with("https://i.ytimg.com/") {
        url.rsplit_once('/').map_or(url, |(still, _)| still)
    } else {
        url.rsplit_once('=').map_or(url, |(base, _)| base)
    }
}

/// The folder it is kept in.
#[derive(Clone)]
pub struct Opening {
    folder: PathBuf,
}

impl Opening {
    pub fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// In YtFast's cache folder (`cache`).
    pub fn under(cache: &Path) -> Self {
        Self::at(cache.join("opening"))
    }

    /// The real YTFast's.
    pub fn open() -> Option<Self> {
        let dirs = directories::ProjectDirs::from("", "", "YtFast")?;
        Some(Self::under(dirs.cache_dir()))
    }

    pub fn seen(&self) -> Option<Seen> {
        let text = std::fs::read(self.folder.join(SEEN)).ok()?;
        serde_json::from_slice(&text)
            .inspect_err(|e| log::warn!("what the last run showed could not be read: {e}"))
            .ok()
    }

    pub fn save_seen(&self, seen: &Seen) {
        let written = serde_json::to_vec(seen)
            .map_err(std::io::Error::other)
            .and_then(|bytes| fastframe_file::write_private(&self.folder.join(SEEN), bytes));
        if let Err(e) = written {
            log::warn!("what is shown could not be kept for the next start: {e}");
        }
    }

    /// The covers kept, by address, as YouTube sent them. All in one file:
    /// each address and picture after its length.
    pub fn covers(&self) -> Vec<(String, Arc<[u8]>)> {
        let file = std::fs::read(self.folder.join(COVERS)).unwrap_or_default();
        let mut rest = file.as_slice();
        let mut covers = Vec::new();
        while let Some(url) = next_part(&mut rest)
            && let Some(cover) = next_part(&mut rest)
        {
            covers.push((String::from_utf8_lossy(url).into_owned(), Arc::from(cover)));
        }
        covers
    }

    /// Keeps `covers`, and of those kept before the ones of `pictures`
    /// ([`picture`]) that `covers` has in no size: they were let go of
    /// since, or never asked for (no window opened).
    pub fn renew_covers(&self, pictures: &[String], mut covers: Vec<(String, Arc<[u8]>)>) {
        let have: HashSet<String> = covers.iter().map(|(u, _)| picture(u).into()).collect();
        let wanted = |url: &str| {
            let of = picture(url);
            !have.contains(of) && pictures.iter().any(|p| p == of)
        };
        let before = self.covers();
        covers.extend(before.into_iter().filter(|(url, _)| wanted(url)));
        if !covers.is_empty() {
            self.save_covers(covers);
        }
    }

    /// Keeps `covers`, as many as there is room for, in place of those kept
    /// before.
    fn save_covers(&self, covers: Vec<(String, Arc<[u8]>)>) {
        let mut file = Vec::new();
        for (url, cover) in covers.into_iter().take(MOST_COVERS) {
            if file.len() + url.len() + cover.len() > COVERS_BYTES {
                break;
            }
            for part in [url.as_bytes(), &cover] {
                file.extend((part.len() as u32).to_le_bytes());
                file.extend(part);
            }
        }
        if let Err(e) = fastframe_file::write_private(&self.folder.join(COVERS), file) {
            log::warn!("covers could not be kept for the next start: {e}");
        }
    }

    /// Nothing of the account stays (Sign out).
    pub fn forget(&self) {
        if self.folder.exists()
            && let Err(e) = std::fs::remove_dir_all(&self.folder)
        {
            log::warn!("what was kept for the next start could not be deleted: {e}");
        }
    }
}

/// The next part of [`COVERS`] in `rest`, after its length; `None` at the
/// end, or where the file is not whole.
fn next_part<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (length, after) = rest.split_first_chunk::<4>()?;
    let (part, after) = after.split_at_checked(u32::from_le_bytes(*length) as usize)?;
    *rest = after;
    Some(part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ytfast_core::read::{Card, CardLook, Menu, Section, Target, Track, TrackMore};

    fn card(title: &str, url: &str) -> Item {
        Item::Card(Card {
            title: title.into(),
            subtitle: "Album".into(),
            thumbnail: Some(Thumb {
                url: url.into(),
                width: 544,
                height: 544,
            }),
            round: false,
            open: Some(Target::Watch {
                video_id: Some("a".into()),
                playlist_id: None,
            }),
            play: None,
            podcast: None,
            look: CardLook::default(),
            menu: Some(Box::default()),
        })
    }

    fn shelf(title: &str, items: Vec<Item>) -> Section {
        Section {
            title: title.into(),
            items,
            ..Section::default()
        }
    }

    /// What is kept comes back, without the tokens in its menus; a damaged
    /// file is none, and nothing is left after Sign out.
    #[test]
    fn the_last_home_comes_back_without_its_tokens() {
        let folder = tempfile::tempdir().unwrap();
        let opening = Opening::under(folder.path());
        assert!(opening.seen().is_none());
        let song = Item::Track(Track {
            video_id: "b".into(),
            more: Some(Box::new(TrackMore {
                explicit: true,
                menu: Some(Box::<Menu>::default()),
                ..TrackMore::default()
            })),
            ..Track::default()
        });
        let home = Page {
            sections: (0..9)
                .map(|n| shelf(&format!("{n}"), vec![card("A", "x=w1"), song.clone()]))
                .collect(),
            ..Page::default()
        };
        let account = Account {
            name: "Listener".into(),
            handle: Some("@listener".into()),
            ..Account::default()
        };
        opening.save_seen(&Seen::new(account.clone(), &home, &Page::default()));
        let seen = opening.seen().expect("kept");
        assert_eq!(seen.account, account);
        assert_eq!(seen.home.sections.len(), SHELVES);
        match &seen.home.sections[0].items[..] {
            [Item::Card(card), Item::Track(track)] => {
                assert_eq!(card.title, "A");
                assert!(card.menu.is_none());
                let more = track.more.as_ref().unwrap();
                assert!(more.explicit && more.menu.is_none());
            }
            other => panic!("{other:?}"),
        }
        std::fs::write(folder.path().join("opening").join(SEEN), "{not").unwrap();
        assert!(opening.seen().is_none());
        opening.forget();
        assert!(!folder.path().join("opening").exists());
        opening.forget();
    }

    /// Covers come back by their address; the ones kept before go.
    #[test]
    fn the_covers_come_back() {
        let folder = tempfile::tempdir().unwrap();
        let opening = Opening::under(folder.path());
        assert!(opening.covers().is_empty());
        let file = |bytes: &[u8]| Arc::<[u8]>::from(bytes);
        opening.save_covers(vec![("a".into(), file(b"1")), ("b".into(), file(b"2"))]);
        assert_eq!(
            opening.covers(),
            [("a".to_string(), file(b"1")), ("b".into(), file(b"2"))]
        );
        opening.save_covers(vec![("c".into(), file(b"3"))]);
        assert_eq!(opening.covers(), [("c".to_string(), file(b"3"))]);
        // A file cut short: what is whole in it.
        opening.save_covers(vec![("a".into(), file(b"1")), ("b".into(), file(b"2"))]);
        let path = folder.path().join("opening").join(COVERS);
        let whole = std::fs::read(&path).unwrap();
        std::fs::write(&path, &whole[..whole.len() - 1]).unwrap();
        assert_eq!(opening.covers(), [("a".to_string(), file(b"1"))]);
        // Those named and not come again stay; those no longer named go.
        opening.save_covers(vec![
            ("a=w1".into(), file(b"1")),
            ("b=w1".into(), file(b"2")),
            ("c=w1".into(), file(b"3")),
        ]);
        let named = ["a".to_string(), "b".into()];
        opening.renew_covers(&named, vec![("a=w2".into(), file(b"4"))]);
        assert_eq!(
            opening.covers(),
            [
                ("a=w2".to_string(), file(b"4")),
                ("b=w1".into(), file(b"2"))
            ]
        );
        // Too much: what fits.
        let large = vec![0_u8; COVERS_BYTES / 2 + 1];
        opening.save_covers(vec![("d".into(), file(&large)), ("e".into(), file(&large))]);
        assert_eq!(opening.covers().len(), 1);
    }

    /// A picture is known by its address whatever size it is asked for in.
    #[test]
    fn a_picture_is_known_in_every_size() {
        let cover = Thumb {
            url: "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj".into(),
            width: 544,
            height: 544,
        };
        let still = Thumb {
            url: "https://i.ytimg.com/vi/abcdefghijk/sddefault.jpg?sqp=x&rs=y".into(),
            width: 640,
            height: 480,
        };
        for thumb in [cover, still] {
            assert_eq!(picture(&thumb.sized(60)), picture(&thumb.url));
            assert_ne!(picture(&thumb.url), thumb.url);
        }
    }

    #[test]
    fn an_account_is_known_by_its_id_then_its_handle() {
        let account = |name: &str, handle: Option<&str>, id: Option<&str>| Account {
            name: name.into(),
            handle: handle.map(Into::into),
            photo: None,
            id: id.map(Into::into),
        };
        let a = account("A", Some("@a"), None);
        assert!(a.same(&account("A new name", Some("@a"), None)));
        assert!(!a.same(&account("A", Some("@b"), None)));
        assert!(!a.same(&account("A", None, None)));
        assert!(account("A", None, None).same(&account("A", None, None)));
        // The ID says it, whatever the names.
        let one = account("A", Some("@a"), Some("1"));
        assert!(one.same(&account("A", Some("@new"), Some("1"))));
        assert!(!one.same(&account("A", Some("@a"), Some("2"))));
        // Not named: the same by its ID only, and it keeps its name.
        let unnamed = |id| account(UNNAMED, None, id);
        assert!(!one.same(&unnamed(None)) && !unnamed(None).same(&unnamed(None)));
        assert_eq!(unnamed(Some("1")).named_as(Some(&one)), one);
        assert_eq!(unnamed(Some("2")).named_as(Some(&one)), unnamed(Some("2")));
    }
}
