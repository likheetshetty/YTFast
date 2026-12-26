//! Setting up one Radar on the listener's computers
//! ([`crate::app::Linking`]).

use egui::{Align, Layout, Sense, vec2};

use super::dialogs::field;
use crate::app::{Action, App, Linking};
use crate::theme::{self, PALETTE, Pill};

const FIRST: &str = "Your Radar record goes to a free database of your own at Turso, locked, so only your computers can read it.";
const SECOND: &str = "On the computer that has it already, open Settings, Your account, and press Copy link code. Paste it here.";
const TURSO: &str = "https://app.turso.tech";

/// True when it is to close.
pub fn show(app: &App, ui: &mut egui::Ui, form: &mut Linking, fresh: bool) -> bool {
    let (mut close, mut enter) = (false, false);
    ui.set_width(480.0_f32.min(ui.ctx().content_rect().width() - 48.0));
    egui::Frame::new()
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            theme::label(
                ui,
                "One Radar on all your computers",
                theme::bold(22.0),
                PALETTE.text,
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (words, second) in [("First computer", false), ("Another computer", true)] {
                    if theme::chip(ui, words, form.second == second, 36.0).clicked()
                        && !form.waiting
                    {
                        form.second = second;
                        form.problem = None;
                    }
                }
            });
            ui.add_space(16.0);
            quiet(ui, if form.second { SECOND } else { FIRST }, false);
            ui.add_space(12.0);
            if form.second {
                enter = field(ui, "Link code", &mut form.code, false, fresh);
            } else {
                if theme::pill_button(ui, "Open Turso", false).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(TURSO));
                }
                ui.add_space(12.0);
                field(ui, "Database URL", &mut form.address, false, fresh);
                ui.add_space(12.0);
                enter = field(ui, "Token", &mut form.token, false, false);
            }
            if let Some(problem) = &form.problem {
                ui.add_space(12.0);
                quiet(ui, problem, true);
            }
            ui.add_space(24.0);
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(row)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            row.spacing_mut().item_spacing.x = 8.0;
            let ready = if form.second {
                !form.code.trim().is_empty()
            } else {
                !form.address.trim().is_empty() && !form.token.trim().is_empty()
            };
            let words = if form.waiting {
                "Linking\u{2026}"
            } else {
                "Link"
            };
            row.add_enabled_ui(ready && !form.waiting, |ui| {
                if theme::pill(ui, None, words, Pill::Filled).clicked()
                    || (enter && ui.is_enabled())
                {
                    app.act(Action::Link);
                }
            });
            // (On its way, it cannot be called back.)
            let words = if form.waiting { "Close" } else { "Cancel" };
            close = theme::pill(&mut row, None, words, Pill::Plain).clicked();
        });
    close
}

fn quiet(ui: &mut egui::Ui, words: &str, strong: bool) {
    let (font, color) = if strong {
        (theme::medium(14.0), PALETTE.text)
    } else {
        (theme::regular(14.0), PALETTE.secondary)
    };
    ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(color)).wrap());
}
