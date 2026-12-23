//! Radar's station in the app: why each song plays, what is noted of it,
//! and Liked Music read for its old songs.

use super::*;

fn old_like(id: &str) -> Track {
    Track {
        like: Some(ytfast_core::read::Rating::Like),
        ..by(id, &format!("Artist{id}"))
    }
}

/// A station of new songs and one loved long ago, playing its first.
fn station() -> Harness {
    let mut h = Harness::new();
    h.app.radar = Some(radar::Radar {
        old: vec![old_like("o1")],
        ..made_radar(&["n1", "n2", "n3", "n4", "n5", "n6"])
    });
    h.act(Action::PlayRadar);
    h
}

#[test]
fn the_station_says_why_each_song_plays() {
    let mut h = station();
    assert_eq!(h.entry().1, "o1");
    let why = |h: &Harness, id: &str| h.app.radar_why(&song(id)).map(String::from);
    assert_eq!(why(&h, "o1").as_deref(), Some("One of your older likes"));
    assert_eq!(why(&h, "n1").as_deref(), Some("New for you"));
    assert_eq!(why(&h, "elsewhere"), None);
    // Another queue, the same song in it: no word of Radar.
    h.act(Action::PlayTracks {
        tracks: vec![song("o1"), song("n1")],
        start: 0,
        source: None,
    });
    assert_eq!(why(&h, "o1"), None);
    assert_eq!(h.app.playback.radar, None);
}

/// Each play is noted as the station's, however it ends: gone past, moved
/// on from, or left for another queue. The listener's own play of the same
/// song later is theirs.
#[test]
fn the_stations_plays_are_noted_as_its_own() {
    let mut h = station();
    h.ready();
    at(&mut h, 200.0);
    h.act(Action::Next);
    assert_eq!(h.entry().1, "n1");
    assert_eq!(h.app.listening.met()["o1"].kind, RadarKind::Old);
    h.ready();
    at(&mut h, 150.0);
    h.play(&["x", "n1"]);
    let met = &h.app.listening.met()["n1"];
    assert_eq!((met.kind, met.times, met.own), (RadarKind::New, 1, 0));
    assert!(!h.app.listening.met().contains_key("x"));
    at(&mut h, 200.0);
    h.act(Action::Next);
    assert_eq!(h.entry().1, "n1");
    h.ready();
    at(&mut h, 200.0);
    h.act(Action::Next);
    assert!(!h.app.listening.met().contains_key("x"));
    let met = &h.app.listening.met()["n1"];
    assert_eq!((met.times, met.own), (1, 1));
}

/// Its video switched on as it plays: one hearing, wherever it goes on
/// from.
#[test]
fn a_song_that_goes_on_as_its_video_is_heard_once() {
    let mut h = station();
    h.ready();
    at(&mut h, 200.0);
    h.act(Action::Next);
    for from in [0.0, 90.0] {
        h.ready();
        at(&mut h, 100.0);
        let entry = h.app.playback.entry.clone().unwrap();
        h.app.start_from(entry, from);
        assert!(h.app.playback.goes_on);
    }
    h.ready();
    at(&mut h, 200.0);
    h.act(Action::Next);
    let met = &h.app.listening.met()["n1"];
    assert_eq!((met.times, met.own), (1, 0));
    assert!(!h.app.playback.goes_on);
}

#[test]
fn liked_music_is_noted_as_its_page_loads() {
    let mut h = Harness::new();
    h.app.auth = Auth::SignedIn {
        name: "Listener".into(),
        handle: None,
        photo: None,
    };
    let page = |ids: &[&str]| Page {
        sections: vec![Section {
            items: ids.iter().map(|id| Item::Track(old_like(id))).collect(),
            ..Section::default()
        }],
        ..Page::default()
    };
    h.app.load(Route::Liked);
    let load = h.app.page_loads[&Route::Liked];
    h.answer(Event::Page(Route::Liked, load, Ok(page(&["c", "b"]))));
    h.answer(Event::MoreRows {
        route: Route::Liked,
        load,
        tracks: vec![old_like("a")],
    });
    assert_eq!(h.app.liked_music.len(), 3);
    assert!(h.app.liked_changed);
    // Loaded anew: the first part does not cut it short.
    h.app.load(Route::Liked);
    let load = h.app.page_loads[&Route::Liked];
    h.answer(Event::Page(Route::Liked, load, Ok(page(&["d", "c"]))));
    assert_eq!(h.app.liked_music.len(), 4);
    // Unliked here, it goes; the next account has its own.
    h.act(Action::Rate("d".into(), LikeState::Neutral));
    assert_eq!(h.app.liked_music.len(), 3);
    h.act(Action::SignOut);
    assert!(h.app.liked_music.is_empty());
    // What was still loading for the first account is not the next one's.
    h.answer(Event::MoreRows {
        route: Route::Liked,
        load,
        tracks: vec![old_like("z")],
    });
    assert!(h.app.liked_music.is_empty());
}

/// Closed in the middle of a song of the station's: the next run goes on
/// with it, and with the station.
#[test]
fn the_station_goes_on_after_a_restart() {
    let mut h = station();
    h.ready();
    at(&mut h, 200.0);
    h.act(Action::Next);
    h.ready();
    at(&mut h, 60.0);
    let left = h.app.left_off().expect("a queue");
    h.app.finish_report();
    let (listening, radar) = (h.app.listening.clone(), h.app.radar.clone());

    let mut h = Harness::new();
    h.app.listening = listening;
    h.app.radar = radar;
    h.app.left_off = Some(left);
    h.app.pick_up();
    assert_eq!(h.entry().1, "n1");
    assert_eq!(h.app.radar_why(&song("n1")), Some("New for you"));
    h.act(Action::TogglePause);
    h.ready();
    at(&mut h, 200.0);
    let (playing, _) = h.entry();
    h.app.audio.set_status(|s| s.ended = Some(playing));
    h.frame();
    let met = &h.app.listening.met()["n1"];
    assert_eq!((met.times, met.own), (1, 0), "one hearing");
    let score = h.app.listening.score(0, radar::now() + 1);
    assert_eq!((score.new, score.finished, score.kept), (1, 1, 0));
    // And more of the station's songs come, none of YouTube's.
    for _ in 0..3 {
        h.ready();
        h.act(Action::Next);
    }
    assert!(h.app.station_playing().is_some());
    assert!(
        !h.requests()
            .iter()
            .any(|r| matches!(r, Request::UpNext { .. }))
    );
}

/// A new Radar keeps the old songs My Supermix showed before, and leaves
/// what it knows of Liked Music in place.
#[test]
fn a_new_radar_keeps_the_old_songs() {
    let mut h = Harness::new();
    h.app.radar = Some(radar::Radar {
        old: vec![old_like("o1")],
        ..made_radar(&["n1"])
    });
    h.app.make_radar();
    let build = h.app.radar_build;
    h.answer(Event::Radar {
        build,
        result: Ok(radar::Radar {
            old: vec![old_like("o2")],
            ..made_radar(&["n2"])
        }),
    });
    let old = &h.app.radar.as_ref().unwrap().old;
    let ids: Vec<&str> = old.iter().map(|t| t.video_id.as_str()).collect();
    assert_eq!(ids, ["o2", "o1"]);
}
