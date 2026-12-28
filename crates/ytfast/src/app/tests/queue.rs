//! Songs put in the queue by hand stay when something else is played
//! (Settings, "Keep my queue"), and are put there from the search box too.

use super::*;
use crate::theme::Theme;

/// A queue of `playing`, the first of it playing, with `by_hand` after it.
fn lined_up(playing: &[&str], by_hand: &[&str]) -> Harness {
    let mut h = Harness::new();
    h.play(playing);
    for id in by_hand.iter().rev() {
        h.act(Action::PlayNext(song(id)));
    }
    h.requests();
    h
}

/// The songs a radio, or more of a list, was asked for by.
fn more_like(requests: &[Request]) -> Vec<(&str, Option<&str>)> {
    let asked = requests.iter().filter_map(|r| match r {
        Request::UpNext {
            video_id,
            playlist_id,
            ..
        } => Some((video_id.as_str(), playlist_id.as_deref())),
        _ => None,
    });
    asked.collect()
}

fn click(h: &mut Harness, id: &str) {
    let radio = Target::Watch {
        video_id: Some(id.into()),
        playlist_id: None,
    };
    h.app.apply_or_ask(Action::Play(radio, Some(song(id))));
}

/// A song clicked plays at once, the songs put in by hand after it, and then
/// songs like the one clicked, not like the last put in by hand. The rest of
/// the old queue goes.
#[test]
fn a_song_clicked_plays_before_the_songs_lined_up() {
    let mut h = lined_up(&["a", "b", "c"], &["x", "y"]);
    let kept: Vec<u64> = h.app.queue.coming_lined_up().iter().map(|e| e.id).collect();
    click(&mut h, "new");
    assert!(
        h.app.dialog.borrow().is_none(),
        "nothing is lost: no question"
    );
    assert_eq!(h.entry().1, "new");
    assert_eq!(queued(&h), ["new", "x", "y"]);
    assert_eq!(more_like(&h.requests()), [("new", None)]);
    let queue = h.app.queue.generation();
    h.answer(Event::UpNext {
        video_id: "new".into(),
        playlist_id: None,
        queue,
        result: Ok((vec![song("new"), song("r1"), song("r2")], None)),
    });
    assert_eq!(queued(&h), ["new", "x", "y", "r1", "r2"]);
    // They are the same entries: one made ready ahead still is.
    let now: Vec<u64> = h.app.queue.coming_lined_up().iter().map(|e| e.id).collect();
    assert_eq!(now, kept);
    // And they stay for the next click too, but one that is clicked itself
    // plays then, and not again.
    click(&mut h, "x");
    assert_eq!(queued(&h), ["x", "y"]);
    h.ready();
    h.act(Action::Next);
    assert_eq!(h.entry().1, "y");
    click(&mut h, "last");
    assert_eq!(queued(&h), ["last"], "a song that has played is not kept");
}

/// A playlist, an album or its Shuffle: the songs lined up play after its
/// first, before the rest, whatever is shuffled or arrives late.
#[test]
fn a_list_played_goes_on_after_the_songs_lined_up() {
    let list =
        |n: std::ops::Range<usize>| -> Vec<Track> { n.map(|i| song(&format!("p{i}"))).collect() };
    let mut h = lined_up(&["a"], &["x", "y"]);
    h.app.apply_or_ask(Action::PlayTracks {
        tracks: list(0..4),
        start: 1,
        source: Some("PL1".into()),
    });
    assert_eq!(queued(&h), ["p0", "p1", "x", "y", "p2", "p3"]);
    assert_eq!(h.entry().1, "p1");

    for shuffle in [false, true] {
        let mut h = lined_up(&["a"], &["x", "y"]);
        h.app.settings.shuffle = shuffle;
        h.app.apply_or_ask(Action::Shuffle {
            tracks: list(0..20),
            source: Some("PL1".into()),
            first: None,
        });
        assert_eq!(queued(&h)[1..3], ["x", "y"]);
        h.app.queue.insert_shuffled(list(20..60));
        assert_eq!(queued(&h)[1..3], ["x", "y"], "more of a long list");
        assert_eq!(queued(&h).len(), 62);
        h.app.queue.shuffle_off();
        assert_eq!(queued(&h)[1..3], ["x", "y"], "shuffle turned off again");
    }
}

/// At the end of the queue's own songs, more like them are asked for, though
/// songs lined up are still to come; once.
#[test]
fn more_songs_are_like_the_queues_own() {
    let mut h = lined_up(&["a"], &["x", "y", "z"]);
    h.app.playback.asked_more_for = None;
    h.act(Action::PlayTracks {
        tracks: vec![song("b"), song("c")],
        start: 1,
        source: None,
    });
    h.ready();
    assert_eq!(more_like(&h.requests()), [("c", None)]);
    h.act(Action::Next);
    h.ready();
    assert!(more_like(&h.requests()).is_empty(), "it is on its way");
}

/// Turned off, it is as before: from two songs on YTFast asks, and playing
/// takes their place.
#[test]
fn with_the_setting_off_it_asks_and_replaces_them() {
    assert!(Settings::default().keep_queue);
    let old: Settings = serde_json::from_str(r#"{"autoplay":false}"#).unwrap();
    assert!(old.keep_queue, "on for everyone who had YTFast before");
    let mut h = lined_up(&["a"], &["x", "y"]);
    h.act(Action::Toggle(Setting::KeepQueue));
    click(&mut h, "new");
    assert!(matches!(
        *h.app.dialog.borrow(),
        Some(Dialog::ReplaceQueue { lined_up: 2, .. })
    ));
    assert_eq!(h.entry().1, "a");
    h.act(Action::PlayTracks {
        tracks: vec![song("new")],
        start: 0,
        source: None,
    });
    assert_eq!(queued(&h), ["new"]);
}

/// Closed and opened again, YTFast still knows which songs were put in by
/// hand.
#[test]
fn the_songs_lined_up_are_known_in_the_next_run() {
    let h = lined_up(&["a", "b", "c"], &["x", "y"]);
    let left = h.app.left_off().unwrap();
    assert_eq!(left.lined_up, [1, 2]);
    let saved = serde_json::to_string(&left).unwrap();
    let mut h = Harness::new();
    h.app.left_off = Some(serde_json::from_str(&saved).unwrap());
    h.app.pick_up();
    assert_eq!(queued(&h), ["a", "x", "y", "b", "c"]);
    click(&mut h, "new");
    assert_eq!(queued(&h), ["new", "x", "y"]);
}

/// The search box with "th" typed, and a song, an album and words suggested.
fn searching(theme: Theme) -> Window {
    use ytfast_core::read::{Card, PageKind, SuggestedWords, Suggestions};
    let mut w = Window::new(theme);
    w.h.play(&["a"]);
    w.settle();
    w.click(egui::pos2(w.size.x / 2.0 - 100.0, 32.0));
    w.settle();
    w.frame(vec![egui::Event::Text("th".into())]);
    for _ in 0..30 {
        w.frame(Vec::new());
    }
    let album = Card {
        title: "Album".into(),
        open: Some(Target::Browse {
            id: "MPREb_1".into(),
            kind: PageKind::Album,
            params: None,
        }),
        play: Some(Target::Watch {
            video_id: None,
            playlist_id: Some("OLAK5uy_1".into()),
        }),
        subtitle: "Album".into(),
        thumbnail: None,
        round: false,
        podcast: None,
        look: Default::default(),
        menu: None,
    };
    let found = Suggestions {
        words: vec![SuggestedWords {
            text: "thinking".into(),
            forget: None,
        }],
        items: vec![
            Item::Track(song("t1")),
            Item::Track(song("t2")),
            Item::Card(album),
        ],
    };
    w.h.answer(Event::Suggestions("th".into(), found));
    w.settle();
    assert!(w.shows("T1") && w.shows("thinking"), "the list is open");
    w
}

/// A song suggested in the search box has a song's menu, by its ⋮ or a
/// right-click: several can be lined up one after another, the list still
/// open. What leads elsewhere closes it.
#[test]
fn songs_suggested_in_the_search_box_have_their_menu() {
    for theme in [Theme::YouTubeMusic, Theme::DynamicBackground] {
        let mut w = searching(theme);
        let row = w.find("T1", 0);
        let dots = egui::pos2(row.right() - 22.0, row.center().y);
        w.click(dots);
        w.settle();
        assert_eq!(w.h.entry().1, "a", "the row itself is not pressed");
        let next = w.find("Play next", 0);
        assert!(w.shows("Start mix") && w.shows("Save to playlist"));
        // On the way to it the pointer leaves the list: both stay.
        w.point(egui::pos2(next.center().x, next.bottom() + 40.0));
        w.settle();
        assert!(w.shows("T1") && w.shows("Play next"));
        w.click(w.find("Play next", 0).center());
        w.settle();
        assert!(!w.shows("Start mix"), "the menu closes");
        assert!(w.shows("T2"), "the list stays");
        // The next one, by a right-click.
        w.right_click(w.find("T2", 0).center());
        w.settle();
        w.click(w.find("Add to queue", 0).center());
        w.settle();
        assert!(w.shows("T2"));
        assert_eq!(queued(&w.h), ["a", "t1", "t2"]);
        assert_eq!(w.h.app.queue.lined_up(), 2);
        // An album's own menu, and a page opened from one closes the list.
        w.right_click(w.find("Album", 0).center());
        w.settle();
        assert!(w.shows("Shuffle play"));
        w.press(egui::Key::Escape);
        w.settle();
        // A click elsewhere closes it as ever.
        w.click(egui::pos2(900.0, 700.0));
        w.settle();
        assert!(!w.shows("T2"), "{theme:?}");
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// A click on the song itself still plays it, and closes the list; the songs
/// lined up from it stay.
#[test]
fn a_suggested_song_clicked_plays_and_keeps_the_queue() {
    let mut w = searching(Theme::YouTubeMusic);
    w.right_click(w.find("T2", 0).center());
    w.settle();
    w.click(w.find("Play next", 0).center());
    w.settle();
    let row = w.find("T1", 0);
    w.click(egui::pos2(row.left() + 100.0, row.center().y));
    w.settle();
    assert_eq!(w.h.entry().1, "t1");
    assert_eq!(queued(&w.h), ["t1", "t2"]);
    assert!(!w.shows("thinking"), "the list is closed");
}
