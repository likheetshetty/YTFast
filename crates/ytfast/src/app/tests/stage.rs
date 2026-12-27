//! The lyrics stage: how it opens and is left, and what it draws.

use super::*;
use crate::theme::Theme;
use crate::views::stage::Style;

fn on_stage(w: &mut Window, japanese: bool) {
    let id = (0..99)
        .map(|n| format!("s{n}"))
        .find(|id| crate::demo::sung_in_japanese(id) == japanese)
        .unwrap();
    w.h.play(&[&id, "next"]);
    w.h.ready();
    at(&mut w.h, 40.0);
    w.h.app.audio.set_status(|s| {
        s.running = true;
        s.measured = Some(Instant::now());
    });
    w.h.frame();
    let lyrics = crate::demo::lyrics(&id);
    w.h.app
        .lyrics
        .insert(id, crate::lyrics::State::Ready(lyrics));
    w.h.act(Action::ToggleStage);
}

#[test]
fn it_fills_the_screen_and_leaves_as_it_was() {
    let mut w = Window::new(Theme::DynamicBackground);
    w.h.act(Action::ToggleStage);
    assert!(!w.h.app.stage, "nothing plays");
    on_stage(&mut w, false);
    assert!(w.h.app.stage && w.h.app.fullscreen && w.h.app.now_playing);
    w.press(egui::Key::Escape);
    assert!(!w.h.app.stage && !w.h.app.fullscreen && w.h.app.now_playing);
    // From full screen, back to it; and F leaves both.
    w.h.act(Action::ToggleFullscreen);
    w.press(egui::Key::V);
    assert!(w.h.app.stage);
    w.press(egui::Key::Escape);
    assert!(!w.h.app.stage && w.h.app.fullscreen);
    w.press(egui::Key::V);
    w.press(egui::Key::F);
    assert!(!w.h.app.stage && !w.h.app.fullscreen);
}

/// Every style at every moment, in both scripts, with times and without;
/// some thirty pictures a second while the song sounds, none once it rests.
#[test]
fn every_style_draws_at_every_moment_and_rests_with_the_song() {
    for look in [Theme::YouTubeMusic, Theme::DynamicBackground] {
        for japanese in [false, true] {
            let mut w = Window::new(look);
            on_stage(&mut w, japanese);
            // (Its message moves by the real clock.)
            w.h.app.notice = None;
            for style in Style::ALL {
                w.h.act(Action::StageStyle(style));
                for tenth in 0..400 {
                    at(&mut w.h, f64::from(tenth) * 0.5);
                    w.frame(Vec::new());
                }
                // Its buttons are there for a screen reader, unseen.
                assert!(w.named.iter().any(|(name, _)| name == "Leave the stage"));
                assert!(
                    w.next >= Duration::from_millis(25),
                    "{style:?} {:?}",
                    w.next
                );
                assert!(
                    w.next <= Duration::from_millis(60),
                    "{style:?} {:?}",
                    w.next
                );
            }
            w.h.app
                .audio
                .set_status(|s| (s.paused, s.running) = (true, false));
            w.h.frame();
            for _ in 0..90 {
                w.frame(Vec::new());
            }
            assert!(
                w.next > Duration::from_millis(200),
                "{:?}",
                w.h.ctx.repaint_causes()
            );
            let named = |name: &str| w.named.iter().any(|(n, _)| n == name);
            assert!(named("Stars") && named("Edge light") && named("Leave the stage"));
            for state in [crate::lyrics::State::Missing, crate::lyrics::State::Loading] {
                let id = w.h.entry().1.to_string();
                w.h.app.lyrics.insert(id, state);
                w.frame(Vec::new());
            }
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// The styles made of the song.
const OF_THE_SONG: [Style; 3] = [Style::Place, Style::Poster, Style::Cover];

/// The stage, some way into `lines`, in one style.
fn sung(w: &mut Window, id: &str, lines: &[&str], seconds: f64) {
    use ytfast_core::lyrics as core;
    let line = |(n, text): (usize, &&str)| core::LyricLine {
        start_ms: Some(4_000 * n as u64),
        end_ms: Some(4_000 * (n as u64 + 1)),
        text: text.to_string(),
        words: Vec::new(),
    };
    let lyrics = crate::lyrics::Lyrics::from(core::Lyrics {
        lines: lines.iter().enumerate().map(line).collect(),
        synced: true,
        ..Default::default()
    });
    let state = crate::lyrics::State::Ready(lyrics);
    w.h.app.lyrics.insert(id.to_string(), state);
    at(&mut w.h, seconds);
}

/// Everything drawn, as numbers that tell one picture from another.
fn drawn(w: &Window) -> Vec<[i32; 3]> {
    let mut all = Vec::new();
    for shape in &w.shapes {
        let egui::Shape::Mesh(mesh) = shape else {
            let place = shape.visual_bounding_rect();
            for at in [place.min, place.max] {
                all.push([(at.x * 8.0) as i32, (at.y * 8.0) as i32, 0]);
            }
            continue;
        };
        all.extend(mesh.vertices.iter().map(|v| {
            let [r, g, b, a] = v.color.to_array();
            let color = i32::from_le_bytes([r, g, b, a]);
            [(v.pos.x * 8.0) as i32, (v.pos.y * 8.0) as i32, color]
        }));
    }
    all
}

/// A song's stage is its own, and the same each time it plays: whatever
/// played before, and however it got to the moment.
#[test]
fn a_song_has_its_own_stage_each_time() {
    const LINES: [&str; 5] = [
        "Oh, baby, I know",
        "You and I and you",
        "Tell me it is so",
        "All I ever do",
        "Oh, baby, I know",
    ];
    let shown = |style: Style, ids: &[&str]| {
        let mut w = Window::new(Theme::DynamicBackground);
        on_stage(&mut w, false);
        w.h.act(Action::StageStyle(style));
        for id in ids {
            w.h.play(&[id, "next"]);
            w.h.ready();
            sung(&mut w, id, &LINES, 3.0);
            w.h.app
                .audio
                .set_status(|s| (s.paused, s.running) = (true, false));
            w.h.frame();
            // (Long enough for the last song's light to be gone.)
            for _ in 0..90 {
                w.frame(Vec::new());
            }
            sung(&mut w, id, &LINES, 13.0);
            w.h.app.notice = None;
            w.frame(Vec::new());
        }
        drawn(&w)
    };
    for style in OF_THE_SONG {
        let first = shown(style, &["one"]);
        assert!(!first.is_empty(), "{style:?}");
        let again = shown(style, &["other", "one"]);
        let apart = first.iter().zip(&again).position(|(a, b)| a != b);
        assert_eq!(
            (first.len(), apart),
            (again.len(), None),
            "{style:?} changed"
        );
        if style != Style::Poster {
            assert!(first != shown(style, &["other"]), "{style:?} is anyone's");
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// Every word of a line shows whole and inside the window, in any script,
/// however long the line, in the smallest window and a wide one.
#[test]
fn the_words_fit_in_any_window() {
    let long = "And I would have told you everything that I ever wanted to say to you \
                if only you had stayed another minute with me";
    let lines = [
        "Yes",
        "Extraordinarily unbelievable misunderstandings",
        long,
        "夜の街に光がともる君の声が聞こえる風に乗って歌おう星空の下で踊ろう",
        "नमस्ते दुनिया",
    ];
    for size in [egui::vec2(960.0, 600.0), egui::vec2(3440.0, 1440.0)] {
        let mut w = Window::new(Theme::DynamicBackground);
        w.size = size;
        on_stage(&mut w, false);
        w.h.app.notice = None;
        let id = w.h.entry().1.to_string();
        for style in OF_THE_SONG {
            w.h.act(Action::StageStyle(style));
            for n in 0..lines.len() {
                sung(&mut w, &id, &lines, 4.0 * n as f64 + 1.0);
                w.frame(Vec::new());
                let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let mut letters = 0;
                for shape in &w.shapes {
                    let egui::Shape::Text(text) = shape else {
                        continue;
                    };
                    if text.galley.text().is_empty() {
                        continue;
                    }
                    let place = text.visual_bounding_rect();
                    let inside = window.contains_rect(place.shrink(2.0));
                    let what = text.galley.text();
                    assert!(inside, "{style:?} {size:?} {what:?} {place:?}");
                    // No word in two: a row ends where a word does.
                    let latin = what.is_ascii() && what.len() > 3;
                    for row in text.galley.rows.iter().filter(|_| latin) {
                        let words = row.text();
                        let last = words.trim().split(' ').next_back().unwrap_or("");
                        let whole = |word: &str| word.eq_ignore_ascii_case(last);
                        assert!(what.split(' ').any(whole), "{style:?} {last:?}");
                    }
                    letters = letters.max(what.len());
                }
                assert!(letters >= lines[n].len().min(3), "{style:?} {n}");
            }
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// Without words, or with ones that have no times, a place still fills as
/// the song plays, and says why no words follow.
#[test]
fn a_song_without_words_has_a_place_too() {
    for (state, says) in [
        (crate::lyrics::State::Missing, "No lyrics were found"),
        (
            crate::lyrics::State::Ready(crate::lyrics::Lyrics {
                lines: vec![crate::lyrics::Line {
                    start: None,
                    text: "The sea, the sea".into(),
                    words: Vec::new(),
                }],
                synced: false,
                source: String::new(),
                timed_words: false,
                musixmatch: None,
            }),
            "have no times",
        ),
    ] {
        let mut w = Window::new(Theme::DynamicBackground);
        on_stage(&mut w, false);
        w.h.act(Action::StageStyle(Style::Place));
        let id = w.h.entry().1.to_string();
        w.h.app.lyrics.insert(id, state);
        let mut lit = Vec::new();
        for seconds in [2.0, 100.0, 190.0] {
            at(&mut w.h, seconds);
            for _ in 0..12 {
                w.frame(Vec::new());
            }
            lit.push(drawn(&w).len());
        }
        assert!(lit[0] < lit[1] && lit[1] < lit[2], "{lit:?}");
        let said = w.shapes.iter().any(
            |shape| matches!(shape, egui::Shape::Text(text) if text.galley.text().contains(says)),
        );
        assert!(said, "{says}");
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// The edge light is the older styles'; the buttons fit the smallest window.
#[test]
fn the_buttons_fit_and_say_what_there_is() {
    let mut w = Window::new(Theme::YouTubeMusic);
    w.size = egui::vec2(960.0, 600.0);
    on_stage(&mut w, false);
    assert_eq!(w.h.app.settings.stage_kind, Style::Place);
    w.h.app
        .audio
        .set_status(|s| (s.paused, s.running) = (true, false));
    for style in Style::ALL {
        w.h.act(Action::StageStyle(style));
        w.frame(Vec::new());
        w.frame(Vec::new());
        let named = |name: &str| w.named.iter().find(|(n, _)| n == name).map(|(_, r)| *r);
        assert_eq!(
            named("Edge light").is_none(),
            OF_THE_SONG.contains(&style),
            "{style:?}"
        );
        let leave = named("Leave the stage").unwrap();
        let last = Style::ALL
            .iter()
            .filter_map(|style| named(style.name()))
            .chain(named("Edge light"))
            .map(|place| place.right())
            .fold(0.0, f32::max);
        assert!(
            last < leave.left() && leave.right() < 960.0,
            "{style:?} {last}"
        );
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// A song without words that plays again keeps its place while they are
/// looked for once more; one whose words come late has their place then.
#[test]
fn a_place_stays_while_its_words_are_looked_for_again() {
    use crate::lyrics::State;
    let mut w = Window::new(Theme::DynamicBackground);
    on_stage(&mut w, false);
    let id = w.h.entry().1.to_string();
    w.h.app.lyrics.insert(id.clone(), State::Missing);
    let shown = |w: &mut Window| {
        at(&mut w.h, 60.0);
        for _ in 0..12 {
            w.frame(Vec::new());
        }
        drawn(w).len()
    };
    let settled = shown(&mut w);
    w.h.app.lyrics.insert(id.clone(), State::Loading);
    w.frame(Vec::new());
    // (Less the few words that say why there are none.)
    assert!(drawn(&w).len() + 4 > settled);
    w.h.app.lyrics.remove(&id);
    w.frame(Vec::new());
    assert!(drawn(&w).len() + 4 > settled);
    // Found this time.
    sung(&mut w, &id, &["Over the sea", "The sea, the sea"], 60.0);
    assert_ne!(shown(&mut w), settled);
    crate::theme::set(Theme::YouTubeMusic);
}

/// Words do not wait for a cover that does not come: the song has colours of
/// its own, and the cover's once it is here.
#[test]
fn the_words_do_not_wait_for_a_slow_cover() {
    for style in OF_THE_SONG {
        let mut w = Window::new(Theme::DynamicBackground);
        w.h.app.settings.stage_kind = style;
        let mut track = song("slow");
        track.thumbnail = Some(ytfast_core::read::Thumb {
            url: "demo://cover/slow".into(),
            width: 544,
            height: 544,
        });
        w.h.act(Action::PlayTracks {
            tracks: vec![track],
            start: 0,
            source: None,
        });
        w.h.ready();
        sung(&mut w, "slow", &["Over the sea", "Here are the words"], 5.0);
        w.h.act(Action::ToggleStage);
        w.h.app.notice = None;
        let says = |w: &Window| {
            w.shapes.iter().any(|shape| {
                matches!(shape, egui::Shape::Text(text)
                    if text.galley.text().to_lowercase().contains("here"))
            })
        };
        w.frame(Vec::new());
        assert!(!says(&w), "{style:?}: a moment is given");
        for _ in 0..15 {
            w.frame(Vec::new());
        }
        assert!(says(&w), "{style:?}");
        let before = drawn(&w);
        let red = egui::ColorImage::filled([120, 120], egui::Color32::from_rgb(220, 30, 20));
        let picture = crate::backend::Picture::new(red);
        w.h.answer(Event::Image("demo://cover/slow".into(), Some(picture)));
        w.h.app.images.borrow_mut().begin_frame(&w.h.ctx);
        for _ in 0..15 {
            w.frame(Vec::new());
        }
        assert!(says(&w));
        if style != Style::Poster {
            assert!(drawn(&w) != before, "{style:?}: the cover's colours");
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}
