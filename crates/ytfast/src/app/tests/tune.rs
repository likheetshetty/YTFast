//! "Tune Radar" in the app: its songs, its clips, and what played before.

use ytfast_core::tune::Said;

use super::*;

/// [`about_to_tune`], and the window open.
fn tuned(playing: &[&str]) -> Harness {
    let mut h = Harness::new();
    about_to_tune(&mut h, playing);
    h.act(Action::OpenTune);
    h
}

/// A Radar with old songs and new ones, and `playing` playing at a minute.
fn about_to_tune(h: &mut Harness, playing: &[&str]) {
    let old = |id: &str| Track {
        like: Some(ytfast_core::read::Rating::Like),
        ..by(id, &format!("Artist{id}"))
    };
    h.app.radar = Some(radar::Radar {
        old: vec![old("o1"), old("o2")],
        ..made_radar(&["n1", "n2", "n3"])
    });
    if !playing.is_empty() {
        h.play(playing);
        at(h, 60.0);
    }
    h.requests();
    h.commands();
}

fn shown(h: &Harness) -> Option<(&str, bool)> {
    let asked = h.app.tune.as_ref()?.now()?;
    Some((asked.track.video_id.as_str(), asked.new))
}

fn say(h: &mut Harness, said: Option<Said>) {
    h.act(Action::TuneSay(said));
}

/// The actions a view pushed, as a frame's end runs them.
fn run_pushed(h: &mut Harness) {
    let pushed = std::mem::take(h.app.actions.get_mut());
    for action in pushed {
        h.act(action);
    }
}

#[test]
fn old_songs_then_new_ones_play_as_clips_and_the_music_goes_on() {
    let mut h = Harness::new();
    about_to_tune(&mut h, &["a", "b"]);
    let before = h.app.queue.generation();
    h.act(Action::OpenTune);
    // Two old songs, each heard as it is asked about.
    for _ in 0..2 {
        let (old, new) = shown(&h).map(|(id, new)| (id.to_string(), new)).unwrap();
        assert!(!new);
        assert_eq!(h.entry().1, old);
        assert_eq!(h.app.playback.start_at, 60.0);
        h.ready();
        say(&mut h, Some(Said::Love));
        assert!(!h.app.listening.knows(&old), "a clip is no play");
    }
    // Then the new ones, each past its intro too.
    let (first, new) = shown(&h).map(|(id, new)| (id.to_string(), new)).unwrap();
    assert!(new);
    assert_eq!(h.entry().1, first);
    assert_eq!(h.app.playback.start_at, 60.0);
    assert!(h.app.playback.clip);
    h.ready();
    assert!(
        h.commands()
            .iter()
            .any(|c| matches!(c, Command::Play { from, .. } if *from == 60.0))
    );
    // Closed now, YTFast would go on with what the clips stand in for.
    let left = h.app.left_off().unwrap();
    assert_eq!((left.tracks[0].video_id.as_str(), left.at), ("a", 60.0));
    at(&mut h, 75.0);
    say(&mut h, Some(Said::More));
    h.ready();
    let second = shown(&h).unwrap().0.to_string();
    assert_eq!(h.entry().1, second);
    // Next on the keyboard says nothing of it.
    h.act(Action::Next);
    h.ready();
    assert_ne!(shown(&h).unwrap().0, second);
    say(&mut h, Some(Said::Less));
    // Done: silence until it is closed, then the music from where it was.
    assert!(h.app.tune.as_ref().unwrap().now().is_none());
    let tune = h.app.tune.as_ref().unwrap();
    let (love, more) = (Some(Said::Love), Some(Said::More));
    assert_eq!(tune.said, [love, love, more, None, Some(Said::Less)]);
    assert_eq!((tune.count(Said::Love), tune.count(Said::Gone)), (2, 0));
    assert!(h.app.playback.entry.is_none());
    h.requests();
    h.act(Action::CloseTune { play: false });
    assert!(h.app.dialog.get_mut().is_none());
    assert_eq!((h.entry().1, h.app.playback.start_at), ("a", 60.0));
    assert_eq!(h.app.playback.state, PlayState::Preparing);
    assert_eq!(prepares(&h.requests(), true), ["a"]);
    assert_eq!(h.app.queue.generation(), before, "the same queue");
    // The clips are no plays; what was said is noted.
    assert!(!h.app.listening.knows(&first));
    assert!(!h.app.listening.met().contains_key(&first));
    assert!(h.app.listening_changed);
    let kept = serde_json::to_string(&h.app.listening).unwrap();
    assert!(kept.contains("\"more\"") && kept.contains("\"less\"") && kept.contains("\"heard\""));
}

/// Escape in the middle of a clip: the music is back, paused if it was.
#[test]
fn closing_the_window_brings_the_music_back_as_it_was() {
    let mut h = Harness::new();
    about_to_tune(&mut h, &["a", "b"]);
    h.app.audio.set_status(|s| s.paused = true);
    h.frame();
    h.act(Action::OpenTune);
    say(&mut h, None);
    say(&mut h, None);
    h.ready();
    h.requests();
    *h.app.dialog.get_mut() = None;
    h.frame();
    assert!(h.app.tune.is_none());
    assert_eq!(h.entry().1, "a");
    assert_eq!(h.app.playback.state, PlayState::LeftOff);
    assert!(prepares(&h.requests(), true).is_empty(), "still paused");
    // Closed at once, it goes on from its second.
    let mut h = tuned(&["a"]);
    h.requests();
    h.act(Action::CloseTune { play: false });
    assert_eq!((h.entry().1, h.app.playback.start_at), ("a", 60.0));
    assert_eq!(prepares(&h.requests(), true), ["a"]);
    // With nothing playing before, nothing does after.
    let mut h = tuned(&[]);
    say(&mut h, None);
    say(&mut h, None);
    h.ready();
    h.act(Action::CloseTune { play: false });
    assert!(h.app.playback.entry.is_none() && h.app.queue.current().is_none());
}

/// Radar's station, put aside for the clips, is the station again; and
/// "Play Radar now" starts another, with the clips liked in it.
#[test]
fn the_station_goes_on_after_the_clips_or_a_new_one_starts() {
    let mut h = tuned(&[]);
    h.act(Action::CloseTune { play: false });
    h.act(Action::PlayRadar);
    h.ready();
    at(&mut h, 40.0);
    let playing = h.entry().1.to_string();
    h.act(Action::OpenTune);
    while shown(&h).is_some_and(|(_, clip)| !clip) {
        say(&mut h, None);
    }
    assert!(h.app.station_playing().is_none());
    let liked = shown(&h).unwrap().0.to_string();
    say(&mut h, Some(Said::More));
    h.act(Action::CloseTune { play: false });
    assert_eq!(h.entry().1, playing);
    assert!(h.app.station_playing().is_some());
    assert!(h.app.radar_why(&song(&playing)).is_some());
    h.act(Action::OpenTune);
    h.act(Action::CloseTune { play: true });
    run_pushed(&mut h);
    let coming: Vec<&str> = h
        .app
        .queue
        .entries()
        .iter()
        .map(|e| e.track.video_id.as_str())
        .collect();
    assert!(coming.contains(&liked.as_str()), "{coming:?}");
    assert_eq!(
        h.app.radar_why(&song(&liked)),
        Some("New: you liked its clip")
    );
}

/// A clip that ends, or fails and is played again, stays a clip; and no
/// song follows the last one by itself.
#[test]
fn a_clip_stays_a_clip() {
    let mut h = tuned(&["a"]);
    say(&mut h, None);
    say(&mut h, None);
    let (entry, _) = h.entry();
    h.answer(Event::Prepared {
        entry,
        video_id: h.app.playback.version.clone().unwrap_or_default(),
        result: failed(false),
    });
    h.act(Action::TogglePause);
    assert!(h.app.playback.clip);
    for _ in 0..3 {
        h.ready();
        at(&mut h, 200.0);
        let (playing, _) = h.entry();
        h.app.audio.set_status(|s| s.ended = Some(playing));
        h.frame();
    }
    assert!(h.app.tune.as_ref().unwrap().now().is_none());
    assert!(
        !h.requests()
            .iter()
            .any(|r| matches!(r, Request::UpNext { .. }))
    );
    assert_eq!(h.app.listening.songs().len(), 1, "only the song before");
}

/// Two new songs skipped early in a row: Radar plays known ones, and says so.
#[test]
fn two_early_skips_bring_songs_the_listener_knows() {
    let mut h = Harness::new();
    h.app.radar = Some(radar::Radar {
        old: ["o1", "o2", "o3", "o4", "o5", "o6"]
            .iter()
            .map(|id| Track {
                like: Some(ytfast_core::read::Rating::Like),
                ..by(id, &format!("Artist{id}"))
            })
            .collect(),
        ..made_radar(&["n1", "n2", "n3", "n4", "n5", "n6"])
    });
    h.act(Action::PlayRadar);
    // Past the old song a session may begin with, then new ones skipped.
    for _ in 0..6 {
        h.ready();
        at(&mut h, 5.0);
        let new = !h.app.playback.radar.unwrap().is_known();
        if !new {
            at(&mut h, 199.0);
        }
        h.app.notice = None;
        h.act(Action::Next);
        if h.app.notice.is_some() {
            break;
        }
    }
    let notice = h.app.notice.as_ref().map(|(words, _)| words.clone());
    assert_eq!(notice.as_deref(), Some(RADAR_NOT_NOW));
    let known = |id: &str| id.starts_with('o');
    assert!(known(h.entry().1));
    let next = h.app.queue.peek_next().unwrap();
    assert!(known(&next.track.video_id));
}

/// What is liked in the station joins "Your finds" on Radar's page at once.
#[test]
fn a_like_shows_in_your_finds() {
    let mut h = Harness::new();
    h.app.radar = Some(made_radar(&["n1", "n2", "n3"]));
    h.act(Action::Navigate(Route::Radar));
    h.act(Action::PlayRadar);
    let first = h.entry().1.to_string();
    h.ready();
    at(&mut h, 200.0);
    h.act(Action::Next);
    let finds = |h: &Harness| match h.app.pages.get(&Route::Radar) {
        Some(Loadable::Ready(page)) => page.tracks().len(),
        _ => 0,
    };
    assert_eq!(finds(&h), 0);
    h.act(Action::Rate(first, LikeState::Liked));
    assert_eq!(finds(&h), 1);
}

/// A Radar station playing, its next songs queued.
fn station() -> Harness {
    let mut h = Harness::new();
    h.app.radar = Some(made_radar(&[
        "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8",
    ]));
    h.act(Action::PlayRadar);
    h.ready();
    at(&mut h, 40.0);
    h
}

fn queued(h: &Harness) -> Vec<String> {
    let entries = h.app.queue.entries().iter();
    entries.map(|e| e.track.video_id.clone()).collect()
}

/// The clips are none of the songs queued already; and the station that
/// goes on after them has heard the answers.
#[test]
fn the_station_playing_hears_the_answers() {
    let mut h = station();
    let before = queued(&h);
    h.act(Action::OpenTune);
    let clips: Vec<String> = h
        .app
        .tune
        .as_ref()
        .unwrap()
        .songs
        .iter()
        .map(|asked| asked.track.video_id.clone())
        .collect();
    assert_eq!(clips.len(), 4);
    assert!(clips.iter().all(|id| !before.contains(id)));
    h.ready();
    say(&mut h, Some(Said::More));
    h.ready();
    say(&mut h, Some(Said::Less));
    h.act(Action::CloseTune { play: false });
    let after = queued(&h);
    assert_eq!(after[0], before[0]);
    assert!(after.contains(&clips[0]), "the clip liked comes next");
    for _ in 0..8 {
        h.ready();
        at(&mut h, 199.0);
        h.act(Action::Next);
    }
    assert!(!queued(&h).contains(&clips[1]), "never the one refused");
}

/// Only a clip that played was heard: YouTube's History lists it. One that
/// did not play is as new as before.
#[test]
fn a_clip_that_did_not_play_was_not_heard() {
    let heard = |h: &Harness, id: &str| {
        let kept = serde_json::to_value(&h.app.listening).unwrap();
        kept["answers"].get(id).is_some()
    };
    let mut h = tuned(&["a"]);
    say(&mut h, None);
    say(&mut h, None);
    let first = shown(&h).unwrap().0.to_string();
    let (entry, _) = h.entry();
    h.answer(Event::Prepared {
        entry,
        video_id: h.app.playback.version.clone().unwrap_or_default(),
        result: failed(false),
    });
    say(&mut h, None);
    let second = shown(&h).unwrap().0.to_string();
    say(&mut h, None);
    let third = shown(&h).unwrap().0.to_string();
    h.ready();
    // Closed as it plays: heard.
    h.act(Action::CloseTune { play: false });
    assert!(!heard(&h, &first) && !heard(&h, &second));
    assert!(heard(&h, &third));
}

/// After the last clip there is silence until the window closes, whatever
/// key is pressed.
#[test]
fn no_clip_starts_again_after_the_last_one() {
    for repeat in [Repeat::Off, Repeat::All, Repeat::One] {
        let mut h = tuned(&["a"]);
        h.app.settings.repeat = repeat;
        say(&mut h, None);
        say(&mut h, None);
        while shown(&h).is_some() {
            h.ready();
            // Each goes on to the next as it ends.
            let (playing, _) = h.entry();
            h.app.audio.set_status(|s| s.ended = Some(playing));
            h.frame();
        }
        h.requests();
        h.act(Action::Next);
        h.act(Action::Previous);
        h.act(Action::TogglePause);
        assert!(h.app.playback.entry.is_none(), "{repeat:?}");
        assert!(prepares(&h.requests(), true).is_empty());
        h.act(Action::CloseTune { play: false });
        assert_eq!(h.entry().1, "a");
    }
}

/// Songs that arrive for the queue meanwhile wait for it.
#[test]
fn songs_for_the_queue_put_aside_wait_for_it() {
    let mut h = tuned(&["a", "b"]);
    say(&mut h, None);
    say(&mut h, None);
    let clips = queued(&h);
    h.answer(Event::PlaylistQueue {
        playlist_id: "PL1".into(),
        mode: QueueMode::End,
        ticket: 0,
        result: Ok(vec![song("x"), song("y")]),
    });
    assert_eq!(queued(&h), clips);
    h.act(Action::CloseTune { play: false });
    h.frame();
    assert_eq!(queued(&h), ["a", "b", "x", "y"]);
}

/// Playing as music videos before, it does after.
#[test]
fn the_video_mode_comes_back() {
    let mut h = Harness::new();
    about_to_tune(&mut h, &["a"]);
    h.app.video_mode = true;
    h.act(Action::OpenTune);
    assert!(!h.app.video_mode);
    h.act(Action::CloseTune { play: false });
    assert!(h.app.video_mode);
}

/// A video queued as itself goes on at its own second, not moved by the map
/// of the song in it.
#[test]
fn a_video_goes_on_where_it_was() {
    let mut h = Harness::new();
    about_to_tune(&mut h, &["v"]);
    h.app.song_videos.insert(
        "v".into(),
        Some(VideoPair {
            video: "v".into(),
            segments: vec![ytfast_core::read::Segment {
                song_ms: 0,
                video_ms: 21_000,
                length_ms: 200_000,
            }],
        }),
    );
    h.app.video_mode = true;
    h.act(Action::OpenTune);
    h.act(Action::CloseTune { play: false });
    assert_eq!(h.app.playback.start_at, 60.0);
}

/// The queue had ended and waited for more songs: it still does.
#[test]
fn a_queue_that_waited_for_more_goes_on_with_them() {
    let mut h = Harness::new();
    about_to_tune(&mut h, &["a"]);
    let (playing, _) = h.entry();
    h.app.audio.set_status(|s| s.ended = Some(playing));
    h.frame();
    assert_eq!(h.app.playback.state, PlayState::WaitingForMore);
    let queue = h.app.queue.generation();
    h.act(Action::OpenTune);
    h.answer(Event::UpNext {
        video_id: "a".into(),
        playlist_id: Some("RDAMVMa".into()),
        queue,
        result: Ok((vec![by("more", "B")], None)),
    });
    h.act(Action::CloseTune { play: false });
    h.frame();
    assert_eq!(h.entry().1, "more");
}

/// Closed during the very first question, a clip: it was heard, for the
/// station too.
#[test]
fn a_first_clip_left_at_once_is_not_new_again() {
    let mut h = station();
    h.act(Action::OpenTune);
    let (clip, is_clip) = shown(&h).unwrap();
    let clip = clip.to_string();
    assert!(is_clip);
    h.ready();
    h.act(Action::CloseTune { play: false });
    for _ in 0..8 {
        h.ready();
        at(&mut h, 199.0);
        h.act(Action::Next);
    }
    assert!(!queued(&h).contains(&clip));
}

/// The old songs sound too, from the first: until 1.23.0 only the new ones
/// did, and the window seemed broken. And a clip is said to play only once
/// it does: begun partway, a song waits for all of its download, silent.
#[test]
fn every_song_sounds_and_is_said_to_play_only_then() {
    let mut h = tuned(&["a"]);
    let songs = &h.app.tune.as_ref().unwrap().songs;
    let asked: Vec<String> = songs.iter().map(|s| s.track.video_id.clone()).collect();
    assert_eq!((asked.len(), queued(&h)), (5, asked.clone()));
    let first = asked[0].as_str();
    assert_eq!(prepares(&h.requests(), true), [first]);
    // Paused as it is found: it waits so, and Play lets it sound.
    h.act(Action::TogglePause);
    assert_eq!(h.app.clip(), Clip::Paused);
    h.act(Action::TogglePause);
    // The music put aside is still what the player last told of.
    h.app.audio.set_status(|s| s.running = true);
    h.frame();
    assert_eq!(h.app.clip(), Clip::Coming);
    h.ready();
    h.app.audio.set_status(|s| s.running = false);
    at(&mut h, 60.0);
    assert_eq!(h.app.playback.state, PlayState::Playing);
    assert_eq!(h.app.clip(), Clip::Coming, "it still downloads");
    h.app.audio.set_status(|s| s.running = true);
    h.frame();
    assert_eq!(h.app.clip(), Clip::Sounds);
    h.app
        .audio
        .set_status(|s| (s.running, s.paused) = (false, true));
    h.frame();
    assert_eq!(h.app.clip(), Clip::Paused);
    // The next one is made ready meanwhile.
    assert_eq!(prepares(&h.requests(), false), [asked[1].as_str()]);
}

/// Every part of the window is drawn in every look; its buttons answer, a double-click once; and once nothing
/// sounds or moves, it draws no more.
#[test]
fn the_window_answers_and_comes_to_rest_in_every_look() {
    use crate::theme::Theme;
    for look in Theme::ALL {
        let mut w = Window::new(look);
        for route in [Route::Home, Route::Library] {
            let page = Loadable::Ready(crate::demo::page(&route, None));
            w.h.app.pages.insert(route, page);
        }
        about_to_tune(&mut w.h, &["a"]);
        w.h.act(Action::OpenTune);
        w.h.ready();
        let (entry, _) = w.h.entry();
        w.h.app
            .audio
            .set_status(|s| (s.entry, s.running) = (Some(entry), true));
        let rest = |w: &mut Window| {
            for _ in 0..25 {
                w.h.frame();
                w.frame(Vec::new());
            }
        };
        let has = |w: &Window, name: &str| w.named.iter().any(|(n, _)| n == name);
        rest(&mut w);
        for name in [
            "Still love it",
            "Not now",
            "No longer me",
            "Skip",
            "Pause the clip",
        ] {
            assert!(has(&w, name), "{look:?}: {name}");
        }
        // While a clip sounds: some thirty pictures a second, no more.
        if crate::motion::on() {
            assert!(
                w.next >= Duration::from_millis(30),
                "{look:?}: {:?}",
                w.next
            );
            assert!(
                w.next <= Duration::from_millis(60),
                "{look:?}: {:?}",
                w.next
            );
        }
        let press = |w: &mut Window, name: &str, times: usize| {
            let named = w.named.iter().find(|(n, _)| n == name);
            let at = named
                .unwrap_or_else(|| panic!("{look:?}: {name}"))
                .1
                .center();
            w.frame(vec![egui::Event::PointerMoved(at)]);
            for _ in 0..times {
                for pressed in [true, false] {
                    w.frame(vec![egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }]);
                }
            }
            w.frame(vec![egui::Event::PointerGone]);
        };
        let said = |w: &Window| w.h.app.tune.as_ref().unwrap().said.clone();
        press(&mut w, "Still love it", 2);
        assert_eq!(said(&w), [Some(Said::Love)], "{look:?}: once");
        rest(&mut w);
        // Nor does a key held down answer for the next songs.
        let key = |pressed| egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let window = egui::Id::new(("tune", w.h.app.tune.as_ref().unwrap().opening()));
        let button = window.with("No longer me");
        w.h.ctx.memory_mut(|memory| memory.request_focus(button));
        w.frame(Vec::new());
        for _ in 0..9 {
            w.frame(vec![key(true)]);
        }
        w.frame(vec![key(false)]);
        assert_eq!(said(&w).len(), 2, "{look:?}: held");
        rest(&mut w);
        assert!(w.texts.iter().any(|t| t == "Do you want more like this?"));
        assert!(has(&w, "More like this") && !has(&w, "Still love it"));
        press(&mut w, "More like this", 1);
        rest(&mut w);
        press(&mut w, "Not for me", 1);
        rest(&mut w);
        press(&mut w, "Skip", 1);
        rest(&mut w);
        assert_eq!(said(&w).len(), 5);
        assert!(has(&w, "Play Radar now") && has(&w, "Done"));
        for words in ["Still loved: 1", "Left out: 2"] {
            assert!(w.texts.iter().any(|t| t == words), "{look:?}: {words}");
        }
        assert!(
            w.next > Duration::from_millis(500),
            "{look:?}: {:?}",
            w.h.ctx.repaint_causes()
        );
        press(&mut w, "Done", 1);
        assert!(w.h.app.tune.is_none());
    }
    crate::theme::set(Theme::YouTubeMusic);
}
