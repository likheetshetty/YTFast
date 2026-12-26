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
