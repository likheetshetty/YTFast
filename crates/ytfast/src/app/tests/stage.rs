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
            assert!(named("Style: Messages") && named("Edge light") && named("Leave the stage"));
            for state in [crate::lyrics::State::Missing, crate::lyrics::State::Loading] {
                let id = w.h.entry().1.to_string();
                w.h.app.lyrics.insert(id, state);
                w.frame(Vec::new());
            }
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// The styles made of the song: all but Messages.
fn of_the_song() -> impl Iterator<Item = Style> {
    Style::ALL.into_iter().filter(|s| *s != Style::Messages)
}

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

/// Whether letters are drawn as shapes of their own, as Moving words' are
/// (its places are tested where they are made: `stage/titles.rs`).
fn lettered(w: &Window) -> bool {
    w.shapes.iter().any(|shape| {
        matches!(shape, egui::Shape::Mesh(mesh)
            if mesh.texture_id == egui::TextureId::default()
                && mesh.vertices.iter().any(|v| v.uv != egui::epaint::WHITE_UV))
    })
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
    for style in of_the_song() {
        let first = shown(style, &["one"]);
        assert!(!first.is_empty(), "{style:?}");
        let again = shown(style, &["other", "one"]);
        let apart = first.iter().zip(&again).position(|(a, b)| a != b);
        assert_eq!(
            (first.len(), apart),
            (again.len(), None),
            "{style:?} changed"
        );
        assert!(first != shown(style, &["other"]), "{style:?} is anyone's");
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// Every word shows whole and inside the window as it is sung, in any
/// script and any style, however long the line, in the smallest window and
/// in a wide one.
#[test]
fn the_words_fit_in_any_window() {
    use ytfast_core::lyrics as core;
    let long = "And I would have told you everything that I ever wanted to say to you \
                if only you had stayed another minute with me";
    let latin = [
        "Yes",
        "Extraordinarily unbelievable misunderstandings",
        long,
        "Stay, stay a while",
        "नमस्ते दुनिया",
    ];
    let japanese = ["夜の街に光がともる君の声が聞こえる風に乗って歌おう星空の下で踊ろう"];
    // (Five seconds sung, three of rest.)
    let line = |(n, text): (usize, &&str)| core::LyricLine {
        start_ms: Some(8_000 * n as u64),
        end_ms: Some(8_000 * n as u64 + 5_000),
        text: text.to_string(),
        words: Vec::new(),
    };
    let timed = |texts: &[&str]| {
        crate::lyrics::Lyrics::from(core::Lyrics {
            lines: texts.iter().enumerate().map(line).collect(),
            synced: true,
            ..Default::default()
        })
    };
    let (small, wide) = (egui::vec2(960.0, 600.0), egui::vec2(3440.0, 1440.0));
    // (Songs whose letters are of every kind: see `song::letters`.)
    let mut all = Vec::new();
    for id in ["a", "b", "c", "d", "e", "f"] {
        let size = if all.len() % 2 == 0 { small } else { wide };
        all.push((id, timed(&latin), size));
        all.push((id, timed(&japanese), size));
    }
    for (id, lyrics, size) in all {
        for style in Style::ALL {
            let mut w = Window::new(Theme::DynamicBackground);
            w.size = size;
            on_stage(&mut w, false);
            w.h.play(&[id, "next"]);
            w.h.ready();
            w.h.app.notice = None;
            w.h.act(Action::StageStyle(style));
            // (At rest its moment is the one set, however slow the test.)
            w.h.app
                .audio
                .set_status(|s| (s.paused, s.running) = (true, false));
            let id = w.h.entry().1.to_string();
            let state = crate::lyrics::State::Ready(lyrics.clone());
            w.h.app.lyrics.insert(id, state);
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for line in &lyrics.lines {
                for word in &line.words {
                    // (While it is sung.)
                    let long = word.end - word.start;
                    at(&mut w.h, word.start + (long * 0.4).min(0.45));
                    w.frame(Vec::new());
                    let word = line.text[word.from..word.to].to_lowercase();
                    let word = word.trim_matches(|c: char| c.is_ascii_punctuation());
                    let seen = w.shapes.iter().any(|shape| {
                        let egui::Shape::Text(text) = shape else {
                            return false;
                        };
                        let place = text.visual_bounding_rect().shrink(2.0);
                        let words = text.galley.text().replace('\n', "").to_lowercase();
                        words.contains(word) && !text.galley.elided && window.contains_rect(place)
                    });
                    let seen = seen || style == Style::Titles && lettered(&w);
                    assert!(seen, "{style:?} {size:?} {word:?} of {:?}", line.text);
                }
            }
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// No word stops the app, however strange, in a window of any height: one of
/// letters without ink, one taller or wider than its place, no name at all.
#[test]
fn no_word_is_too_strange_for_any_window() {
    let (long, held) = ("ทะเลและท้องฟ้า".repeat(5), "O".repeat(40));
    let lines = [
        "\u{200b}",
        "मुझे",
        "हूँ",
        &held,
        &long,
        "?!",
        "\u{266a}",
        "",
        "क्यूँ क्यूँ",
    ];
    let sizes = [
        (960.0, 600.0),
        (1280.0, 720.0),
        (1440.0, 847.0),
        (1536.0, 864.0),
        (1707.0, 1019.0),
        (1800.0, 1169.0),
        (5120.0, 1440.0),
        (700.0, 1300.0),
    ];
    for size in sizes {
        let mut w = Window::new(Theme::DynamicBackground);
        w.size = size.into();
        on_stage(&mut w, false);
        w.h.app
            .audio
            .set_status(|s| (s.paused, s.running) = (true, false));
        let id = w.h.entry().1.to_string();
        for style in Style::ALL {
            w.h.act(Action::StageStyle(style));
            for n in 0..lines.len() {
                sung(&mut w, &id, &lines, 4.0 * n as f64 + 1.5);
                w.frame(Vec::new());
            }
        }
        // And as a song's name, before its first line.
        for name in [
            "",
            "\u{200b}",
            "मुझे",
            &held,
            "あの日見た花の名前を僕達はまだ知らない。",
        ] {
            let mut track = song(&format!("named {name}"));
            track.title = name.to_string();
            track.artists = String::new();
            let id = track.video_id.clone();
            w.h.act(Action::PlayTracks {
                tracks: vec![track],
                start: 0,
                source: None,
            });
            w.h.ready();
            sung(&mut w, &id, &["", "Words"], 1.0);
            for style in Style::ALL {
                w.h.act(Action::StageStyle(style));
                w.frame(Vec::new());
            }
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// Lyrics that begin with a note have no words yet: the song's name stays
/// until they do.
#[test]
fn the_songs_name_waits_for_the_first_words() {
    let mut w = Window::new(Theme::DynamicBackground);
    on_stage(&mut w, false);
    w.h.app
        .audio
        .set_status(|s| (s.paused, s.running) = (true, false));
    w.h.app.notice = None;
    let id = w.h.entry().1.to_string();
    let playing = w.h.app.playback.entry.as_ref().unwrap();
    let name = playing.track.title.to_lowercase();
    for style in of_the_song() {
        w.h.act(Action::StageStyle(style));
        for lines in [["\u{266a}", "Over the sea"], ["", "Over the sea"]] {
            sung(&mut w, &id, &lines, 3.0);
            for _ in 0..12 {
                w.frame(Vec::new());
            }
            // (Large: not the name on the buttons, or a poster's foot.)
            let says = |word: &str| {
                w.shapes.iter().any(|shape| {
                    matches!(shape, egui::Shape::Text(text)
                        if shape.visual_bounding_rect().size().min_elem() > 30.0
                            && text.galley.text().to_lowercase().contains(word))
                })
            };
            let word = name.split_whitespace().last().unwrap();
            let says = says(word) || style == Style::Titles && lettered(&w);
            assert!(says, "{style:?} {name:?} {lines:?}");
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// One press after another on an arrow goes through the styles and does
/// nothing else: it is where it was, whatever the style.
#[test]
fn an_arrow_pressed_again_and_again_only_changes_the_style() {
    for (arrow, look) in [
        ("Next style", Theme::DynamicBackground),
        ("Previous style", Theme::YouTubeMusic),
    ] {
        let mut w = Window::new(look);
        w.size = egui::vec2(960.0, 600.0);
        on_stage(&mut w, false);
        w.h.app
            .audio
            .set_status(|s| (s.paused, s.running) = (true, false));
        w.h.frame();
        for _ in 0..4 {
            w.frame(Vec::new());
        }
        let light = w.h.app.settings.stage_light;
        let find = |w: &Window| w.named.iter().find(|(n, _)| n == arrow).unwrap().1;
        let place = find(&w).center();
        let mut seen = Vec::new();
        for _ in Style::ALL {
            seen.push(w.h.app.settings.stage_kind);
            assert_eq!(find(&w).center(), place, "at {:?}", seen.last());
            w.click(place);
            w.frame(Vec::new());
        }
        assert_eq!(w.h.app.settings.stage_kind, seen[0], "round again");
        for style in Style::ALL {
            assert!(seen.contains(&style), "{style:?}");
        }
        assert_eq!(w.h.app.settings.stage_light, light);
    }
    crate::theme::set(Theme::YouTubeMusic);
}

/// A click while the buttons are hidden only brings them: it presses none,
/// though they show by the time it is over. The next one does.
#[test]
fn a_click_on_hidden_buttons_presses_nothing() {
    let mut w = Window::new(Theme::DynamicBackground);
    on_stage(&mut w, false);
    // (The pointer long still.)
    let find = |w: &Window, name: &str| w.named.iter().find(|(n, _)| n == name).map(|b| b.1);
    w.frame(Vec::new());
    for name in ["Next style", "Style: Places"] {
        let at = find(&w, name).unwrap().center();
        w.point(at);
        for _ in 0..40 {
            w.frame(Vec::new());
        }
        w.button(at, true);
        for _ in 0..4 {
            w.frame(Vec::new());
        }
        w.button(at, false);
        for _ in 0..3 {
            w.frame(Vec::new());
        }
        assert_eq!(w.h.app.settings.stage_kind, Style::Place, "{name}");
        assert!(find(&w, "Record").is_none(), "{name}: no menu");
    }
    let next = find(&w, "Next style").unwrap().center();
    w.click(next);
    assert_eq!(w.h.app.settings.stage_kind, Style::Record);
    crate::theme::set(Theme::YouTubeMusic);
}

/// The large letters of a style or a song are let go of with it, and only
/// then: not from one frame to the next.
#[test]
fn letters_are_let_go_of_with_their_style_and_song() {
    let mut w = Window::new(Theme::DynamicBackground);
    // (As eframe has it: the graphics card's own limit comes once.)
    let frame = |w: &mut Window, said: Option<usize>| {
        let mut input = egui::RawInput {
            max_texture_side: said,
            ..Default::default()
        };
        let ctx = w.h.ctx.clone();
        eframe::App::raw_input_hook(&mut w.h.app, &ctx, &mut input);
        input.max_texture_side.unwrap()
    };
    let side = |w: &mut Window| frame(w, None);
    let before = frame(&mut w, Some(16_384));
    assert!(before <= 4096 && side(&mut w) == before);
    on_stage(&mut w, false);
    let opened = side(&mut w);
    assert_ne!(opened, before);
    assert_eq!(side(&mut w), opened, "the same song and style");
    w.h.act(Action::StageStyle(Style::Titles));
    let other = side(&mut w);
    assert_ne!(other, opened);
    assert_eq!(side(&mut w), other);
    w.h.act(Action::Next);
    let next = side(&mut w);
    assert_ne!(next, other, "another song");
    w.h.act(Action::ToggleStage);
    assert_ne!(side(&mut w), next, "and as the stage is left");
}

/// Behind another window YTFast goes on without drawing, and eframe hands
/// each such frame's input on to the next, with the answer in it: however long
/// that lasts, the letters' picture is as wide as it was. (Until 1.30.1 it
/// lost 16 each time, and coming back after a minute ended YTFast.)
#[test]
fn a_covered_window_keeps_its_letters_width() {
    let mut w = Window::new(Theme::DynamicBackground);
    let ctx = w.h.ctx.clone();
    let frame = |w: &mut Window, said: Option<usize>| {
        let mut input = egui::RawInput {
            max_texture_side: said,
            ..Default::default()
        };
        eframe::App::raw_input_hook(&mut w.h.app, &ctx, &mut input);
        input.max_texture_side
    };
    let plain = frame(&mut w, Some(16_384));
    for style in [Style::Titles, Style::Stars] {
        on_stage(&mut w, false);
        w.h.act(Action::StageStyle(style));
        let before = frame(&mut w, None);
        let mut covered = before;
        for _ in 0..1000 {
            covered = frame(&mut w, covered);
        }
        assert_eq!(covered, before, "{style:?}");
        assert_eq!(frame(&mut w, None), before, "{style:?}, seen again");
        w.h.act(Action::ToggleStage);
    }
    // And a new window, on whatever it is drawn, says its own.
    w.h.app.window_gone();
    assert!(frame(&mut w, Some(2048)).unwrap() <= 2048);
    assert!(plain.unwrap() > 2048);
}

/// Big words are gone: whoever had them chosen has Moving words, and all
/// their other settings.
#[test]
fn big_words_give_way_to_moving_words() {
    let old: Settings =
        serde_json::from_str(r#"{"stage_kind":"Words","stage_light":false}"#).unwrap();
    assert_eq!(old.stage_kind, Style::Titles);
    assert!(!old.stage_light);
}

/// Lyrics put in time by listening take the place of the ones showing, and
/// the stage follows them at once; for a song whose lyrics are not there
/// any more, they are let go.
#[test]
fn lyrics_heard_in_the_song_take_their_place() {
    let mut w = Window::new(Theme::DynamicBackground);
    on_stage(&mut w, false);
    w.h.act(Action::StageStyle(Style::Messages));
    let id = w.h.entry().1.to_string();
    let Some(crate::lyrics::State::Ready(before)) = w.h.app.lyrics.get(&id).cloned() else {
        panic!("the song has lyrics");
    };
    let mut heard = before.clone();
    heard.heard = true;
    for line in &mut heard.lines {
        line.start = line.start.map(|at| at + 0.4);
        for word in &mut line.words {
            (word.start, word.end) = (word.start + 0.4, word.end + 0.4);
        }
    }
    let word = before.lines.iter().flat_map(|line| &line.words).nth(12);
    let word = word.expect("a word").start;
    at(&mut w.h, word + 0.2);
    let look = |w: &mut Window| {
        for _ in 0..3 {
            w.frame(Vec::new());
        }
        format!("{:?}", drawn(w))
    };
    let early = look(&mut w);
    w.h.answer(Event::LyricsHeard(id.clone(), heard.clone()));
    assert_ne!(look(&mut w), early, "it is not sung yet");
    assert!(matches!(
        w.h.app.lyrics.get(&id),
        Some(crate::lyrics::State::Ready(now)) if *now == heard
    ));
    w.h.app.lyrics.remove(&id);
    w.h.app
        .lyrics
        .insert(id.clone(), crate::lyrics::State::Missing);
    w.h.answer(Event::LyricsHeard(id.clone(), heard));
    assert!(matches!(
        w.h.app.lyrics.get(&id),
        Some(crate::lyrics::State::Missing)
    ));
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
                heard: false,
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

/// The arrows go through every style and round again, the menu has them
/// all; the edge light is offered where there is one; and the buttons fit
/// the smallest window.
#[test]
fn the_styles_are_chosen_by_arrows_or_in_a_menu() {
    let mut w = Window::new(Theme::YouTubeMusic);
    w.size = egui::vec2(960.0, 600.0);
    on_stage(&mut w, false);
    assert_eq!(w.h.app.settings.stage_kind, Style::Place);
    w.h.app
        .audio
        .set_status(|s| (s.paused, s.running) = (true, false));
    w.h.frame();
    for _ in 0..4 {
        w.frame(Vec::new());
    }
    for style in Style::ALL {
        assert_eq!(w.h.app.settings.stage_kind, style);
        let named = |name: &str| w.named.iter().find(|(n, _)| n == name).map(|(_, r)| *r);
        let light = matches!(style, Style::Stars | Style::Messages);
        assert_eq!(named("Edge light").is_some(), light, "{style:?}");
        let chosen = named(&format!("Style: {}", style.name())).unwrap();
        let (skip, leave) = (named("Next").unwrap(), named("Leave the stage").unwrap());
        assert!(
            skip.right() + 80.0 < chosen.left(),
            "{style:?}: the song's name"
        );
        assert!(chosen.right() < leave.left() && leave.right() < 960.0);
        let next = named("Next style").unwrap();
        w.click(next.center());
        w.frame(Vec::new());
    }
    assert_eq!(w.h.app.settings.stage_kind, Style::Place);
    let named = |w: &Window, name: &str| {
        let found = w.named.iter().find(|(n, _)| n == name);
        found.map(|(_, place)| place.center())
    };
    let chosen = named(&w, "Style: Places").unwrap();
    w.click(chosen);
    for _ in 0..3 {
        w.frame(Vec::new());
    }
    for style in Style::ALL {
        assert!(named(&w, style.name()).is_some(), "{style:?} in the menu");
    }
    let record = named(&w, "Record").unwrap();
    w.click(record);
    w.frame(Vec::new());
    assert_eq!(w.h.app.settings.stage_kind, Style::Record);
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
    for style in of_the_song() {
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
            if style == Style::Titles {
                return lettered(w);
            }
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
        if !matches!(style, Style::Poster | Style::Page) {
            assert!(drawn(&w) != before, "{style:?}: the cover's colours");
        }
    }
    crate::theme::set(Theme::YouTubeMusic);
}
