//! "Tune Radar": one song at a time, its cover, and what to say of it
//! ([`crate::app::Tune`]). YTFast's own window: YouTube Music has none.

use egui::{Align, Layout, Rect, Sense, Vec2, pos2, vec2};
use ytfast_core::tune::Said;

use crate::app::{Action, App, Asked, PlayState, Tune};
use crate::theme::{self, Icon, PALETTE, Pill, Round};

/// Its width, and the margin round what is in it.
const WIDTH: f32 = 440.0;
const MARGIN: f32 = 24.0;
/// The cover, in a window tall enough.
const COVER: f32 = 240.0;
/// Between two buttons, side by side.
const GAP: f32 = 8.0;

pub fn show(app: &App, ui: &mut egui::Ui) {
    let Some(tune) = &app.tune else {
        return;
    };
    ui.set_width(WIDTH);
    egui::Frame::new()
        .inner_margin(egui::Margin::same(MARGIN as i8))
        .show(ui, |ui| {
            ui.set_width(WIDTH - 2.0 * MARGIN);
            top(app, ui, tune);
            ui.add_space(16.0);
            match tune.now() {
                Some(asked) => {
                    question(app, ui, asked);
                }
                None => done(app, ui, tune),
            }
        });
}

/// The title, how far along it is, and Close; under them a line that fills.
fn top(app: &App, ui: &mut egui::Ui, tune: &Tune) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let mut row_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    theme::label(&mut row_ui, "Tune Radar", theme::bold(20.0), PALETTE.text);
    row_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let close = theme::round_button(
            ui,
            Icon::Close,
            32.0,
            20.0,
            Round::Plain,
            PALETTE.text,
            "Close",
        );
        if close.clicked() {
            app.act(Action::CloseTune { play: false });
        }
        if tune.now().is_some() {
            let words = format!("{} of {}", tune.at + 1, tune.songs.len());
            theme::label(ui, &words, theme::regular(14.0), PALETTE.secondary);
        }
    });
    ui.add_space(12.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
    ui.painter()
        .rect_filled(line, 1.5, PALETTE.text.gamma_multiply(0.15));
    let part = tune.at as f32 / tune.songs.len().max(1) as f32;
    let filled = Rect::from_min_size(line.min, vec2(line.width() * part, line.height()));
    ui.painter().rect_filled(filled, 1.5, PALETTE.text);
}

/// `text` on one line, in the middle.
fn centered(ui: &mut egui::Ui, text: &str, font: egui::FontId, color: egui::Color32, rows: usize) {
    let width = ui.available_width();
    let galley = theme::fit_centered(ui, text, font, color, width, rows);
    let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    ui.painter()
        .galley(pos2(rect.center().x, rect.top()), galley, color);
}

/// The song asked about, and the answers.
fn question(app: &App, ui: &mut egui::Ui, asked: &Asked) {
    let words = if asked.clip {
        "A new one: do you want more like this?"
    } else {
        "An old favourite: is it still you?"
    };
    centered(ui, words, theme::medium(16.0), PALETTE.text, 1);
    ui.add_space(16.0);
    // (A short window keeps its buttons in sight.)
    let cover = COVER
        .min(ui.ctx().content_rect().height() - 380.0)
        .max(96.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), cover), Sense::hover());
    let place = Rect::from_center_size(row.center(), Vec2::splat(cover));
    super::widgets::cover(app, ui, place, asked.track.thumbnail.as_ref(), false);
    ui.add_space(16.0);
    let track = &asked.track;
    centered(ui, &track.title, theme::bold(18.0), PALETTE.text, 1);
    ui.add_space(4.0);
    centered(
        ui,
        &track.artists,
        theme::regular(14.0),
        PALETTE.secondary,
        1,
    );
    ui.add_space(4.0);
    // How its clip does (the same height for an old song, so the buttons
    // stay under the pointer).
    let state = match app.playback.state {
        _ if !asked.clip => "",
        PlayState::Preparing => "Getting its clip\u{2026}",
        PlayState::Playing if app.audio_status.paused => "Paused",
        PlayState::Playing => "Playing a clip",
        PlayState::Failed(_) => "Its clip did not play",
        _ => "",
    };
    ui.allocate_ui(vec2(ui.available_width(), 20.0), |ui| {
        ui.set_height(20.0);
        centered(ui, state, theme::regular(12.0), PALETTE.dim, 1);
    });
    ui.add_space(12.0);
    let answers: &[(&str, Said)] = if asked.clip {
        &[("More like this", Said::More), ("Not for me", Said::Less)]
    } else {
        &[
            ("Still love it", Said::Love),
            ("Not now", Said::NotNow),
            ("No longer me", Said::Gone),
        ]
    };
    let count = answers.len() as f32;
    let width = (ui.available_width() - GAP * (count - 1.0)) / count;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (n, (words, said)) in answers.iter().enumerate() {
            let style = if n == 0 { Pill::Filled } else { Pill::Tonal };
            if theme::pill_sized(ui, None, words, style, Some(width)).clicked() {
                app.act(Action::TuneSay(Some(*said)));
            }
        }
    });
    ui.add_space(8.0);
    ui.vertical_centered(|ui| {
        if theme::pill(ui, None, "Skip", Pill::Plain).clicked() {
            app.act(Action::TuneSay(None));
        }
    });
    // (Under every song, so that no button moves from one to the next.)
    let note = if asked.clip {
        "Your likes do not change. Clips show in your YouTube history."
    } else {
        "Your likes do not change. Only Radar does."
    };
    ui.add_space(4.0);
    centered(ui, note, theme::regular(12.0), PALETTE.dim, 1);
}

/// Every song was asked about.
fn done(app: &App, ui: &mut egui::Ui, tune: &Tune) {
    ui.add_space(8.0);
    let (title, words) = if tune.answered == 0 {
        ("That was all", "You can tune Radar at any time.")
    } else {
        (
            "Radar is tuned",
            "What you still love and the clips you liked come first now.",
        )
    };
    centered(ui, title, theme::bold(20.0), PALETTE.text, 1);
    ui.add_space(8.0);
    centered(ui, words, theme::regular(14.0), PALETTE.secondary, 2);
    ui.add_space(24.0);
    let width = (ui.available_width() - GAP) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if theme::pill_sized(ui, None, "Play Radar now", Pill::Filled, Some(width)).clicked() {
            app.act(Action::CloseTune { play: true });
        }
        if theme::pill_sized(ui, None, "Done", Pill::Tonal, Some(width)).clicked() {
            app.act(Action::CloseTune { play: false });
        }
    });
}
