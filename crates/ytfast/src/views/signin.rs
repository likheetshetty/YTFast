//! Before the app shows: YTFast borrows the YouTube Music sign-in of a web
//! browser, and this is what the window shows meanwhile.
//!
//! - While a first sign-in is read (a later start shows the app itself, as
//!   the last run left it: `App::open_as_last_seen`): the logo, the name and
//!   one line of progress, in the middle of the window. Nothing to answer,
//!   so no form.
//! - A first start, or after signing out: where to take the sign-in from.
//!   On Windows only Firefox's can be read, so there is nothing to choose:
//!   the card says the three steps, and what is done already (Firefox being
//!   there). Where any browser's can be read (a Mac), the browsers found on
//!   the computer stand as tiles, the others behind "Other browsers".
//! - A sign-in that failed: the same card, with why, and Try again.
//!
//! Which of these it is comes from the app's [`Auth`] and its
//! [`crate::app::Machine`] (the kind of computer and its browsers), never
//! from the computer YTFast was built for: the tests and the demo's
//! pictures draw each kind anywhere. It is YTFast's own screen (YouTube
//! Music has none), laid out the same in every look.

use egui::{Align, Align2, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, Vec2, vec2};
use ytfast_core::ytdlp::Browser;

use crate::app::{Action, App, Auth};
use crate::theme::{self, Icon, PALETTE};

/// The card's width, and the space around what it holds.
const CARD: f32 = 480.0;
const PADDING: f32 = 24.0;

pub fn show(app: &App, ui: &mut egui::Ui) {
    match &app.auth {
        Auth::SignedIn { .. } => {}
        Auth::Working { progress, .. } => loading(ui, progress),
        Auth::Choosing { browser } => choosing(app, ui, *browser, None),
        Auth::Failed { browser, message } => choosing(app, ui, *browser, Some(message)),
    }
}

/// The logo and the name, the top of every state.
fn header(ui: &mut egui::Ui, logo: f32, name: f32, tagline: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(logo), Sense::hover());
    theme::paint_logo(ui, rect);
    ui.add_space(10.0);
    theme::label(ui, "YTFast", theme::bold(name), PALETTE.text);
    if tagline {
        theme::label(
            ui,
            "YouTube Music, native and fast.",
            theme::regular(16.0),
            PALETTE.secondary,
        );
    }
}

/// How tall the loading screen's parts are together, to stand in the
/// window's middle: the logo, the name, the line and the words.
const LOADING_HEIGHT: f32 = 72.0 + 10.0 + 38.0 + 28.0 + LINE.y + 14.0 + 20.0;
/// The line of progress.
const LINE: Vec2 = vec2(220.0, 4.0);
/// How long its light takes to cross it, in seconds.
const CROSSING: f64 = 1.5;

/// A sign-in under way: nothing to answer, so only the logo, the name, a
/// line with a light moving along it, and what is being done, in the
/// window's middle (a little above it, where the eye rests).
fn loading(ui: &mut egui::Ui, progress: &str) {
    let room = ui.available_height();
    ui.add_space(((room - LOADING_HEIGHT) * 0.42).max(16.0));
    ui.vertical_centered(|ui| {
        header(ui, 72.0, 30.0, false);
        ui.add_space(28.0);
        let (track, _) = ui.allocate_exact_size(LINE, Sense::hover());
        let round = CornerRadius::same(2);
        ui.painter().rect_filled(track, round, PALETTE.surface);
        // The light: a third of the line, entering at the left and leaving
        // at the right, quick at the ends and slow in the middle, so the
        // line never looks empty (slow at the ends, where the light is
        // out of sight, it stood empty for a third of each crossing).
        let now = ui.input(|i| i.time);
        let along = theme::bezier(0.3, 0.7, 0.7, 0.3, ((now % CROSSING) / CROSSING) as f32);
        let light = LINE.x / 3.0;
        let left = track.left() - light + (LINE.x + light) * along;
        let lit = Rect::from_min_size(egui::pos2(left, track.top()), vec2(light, LINE.y));
        ui.painter()
            .with_clip_rect(track)
            .rect_filled(lit, round, PALETTE.accent);
        theme::repaint_in(ui.ctx(), std::time::Duration::from_millis(33));
        ui.add_space(14.0);
        let width = 420.0_f32.min(ui.available_width() - 32.0).max(0.0);
        ui.allocate_ui_with_layout(vec2(width, 20.0), Layout::top_down(Align::Center), |ui| {
            theme::label(ui, progress, theme::regular(14.0), PALETTE.secondary);
        });
    });
}

/// Where the sign-in comes from: the card, under the logo and the name,
/// with why the last try failed when it did. In a short window (YTFast's
/// least is 600 high) the logo and the name take less room and the line
/// under them goes, so the card's buttons stay in sight; should the card
/// still be taller than the window, it scrolls.
fn choosing(app: &App, ui: &mut egui::Ui, chosen: Browser, failure: Option<&str>) {
    let room = ui.available_height();
    let compact = room < 700.0;
    let width = CARD.min(ui.available_width() - 32.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(if compact {
                8.0
            } else {
                (room * 0.12).clamp(24.0, 120.0)
            });
            ui.vertical_centered(|ui| {
                if compact {
                    header(ui, 40.0, 24.0, false);
                    ui.add_space(14.0);
                } else {
                    header(ui, 64.0, 36.0, true);
                    ui.add_space(28.0);
                }
                // Dynamic Background: a pane of white@0.05, corners 24.
                let (fill, corners) = if theme::dynamic() {
                    (egui::Color32::from_white_alpha(13), 24)
                } else {
                    (PALETTE.panel, 12)
                };
                ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
                    Frame::new()
                        .fill(fill)
                        .corner_radius(CornerRadius::same(corners))
                        .inner_margin(Margin::same(PADDING as i8))
                        .show(ui, |ui| {
                            // (A window restored tiny has no room at
                            // all for a moment, before it takes its
                            // least size.)
                            ui.set_width((width - 2.0 * PADDING).max(0.0));
                            if app.machine.only_firefox {
                                firefox_card(app, ui, failure);
                            } else {
                                browsers_card(app, ui, chosen, failure);
                            }
                        });
                });
            });
            ui.add_space(12.0);
        });
}

fn words(ui: &mut egui::Ui, text: &str, size: f32, color: egui::Color32) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::regular(size))
            .color(color),
    );
}

const PRIVACY: &str = "Only YouTube's part of the browser's sign-in is read. It stays on this \
                       computer and is only ever sent to YouTube.";

/// Why the last try failed, set apart: a quiet box with a red edge, the
/// words in the text's own colour (a paragraph in red is hard to read).
fn failure_box(ui: &mut egui::Ui, message: &str) {
    let frame = Frame::new()
        .fill(PALETTE.surface)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin {
            left: 15,
            right: 12,
            top: 10,
            bottom: 10,
        });
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        theme::label(ui, "Could not sign in", theme::medium(14.0), PALETTE.danger);
        ui.add_space(2.0);
        words(ui, message, 14.0, PALETTE.text);
    });
    let edge = Rect::from_min_size(
        shown.response.rect.left_top(),
        vec2(3.0, shown.response.rect.height()),
    );
    ui.painter().rect_filled(
        edge,
        CornerRadius {
            nw: 8,
            sw: 8,
            ne: 0,
            se: 0,
        },
        PALETTE.danger,
    );
    ui.add_space(14.0);
}

/// Where only Firefox's sign-in can be read (Windows): nothing to choose,
/// so the card says what to do, a step a line, and what is done already.
fn firefox_card(app: &App, ui: &mut egui::Ui, failure: Option<&str>) {
    theme::label(ui, "Sign in with Firefox", theme::bold(20.0), PALETTE.text);
    ui.add_space(6.0);
    words(
        ui,
        "YTFast uses the YouTube Music sign-in from your web browser. On Windows, only \
         Firefox lets other programs read it.",
        14.0,
        PALETTE.secondary,
    );
    ui.add_space(14.0);
    let found = app.machine.found.contains(&Browser::Firefox);
    if found {
        step(ui, 1, "Firefox is on this computer.", Done::Yes);
    } else if step(ui, 1, "Get Firefox.", Done::Button("Get Firefox")) {
        app.act(Action::GetFirefox);
    }
    let open = if found {
        Done::Button("Open it")
    } else {
        Done::No
    };
    if step(ui, 2, "Sign in to music.youtube.com in Firefox.", open) {
        app.act(Action::OpenInFirefox);
    }
    step(ui, 3, "Come back here.", Done::No);
    ui.add_space(14.0);
    if let Some(message) = failure {
        failure_box(ui, message);
    }
    let go = if failure.is_some() {
        "Try again"
    } else {
        "Continue"
    };
    if theme::pill_button(ui, go, true).clicked() {
        app.act(Action::SignIn);
    }
    ui.add_space(16.0);
    words(ui, PRIVACY, 12.5, PALETTE.dim);
}

/// What stands at a step's right end.
enum Done {
    /// Nothing: a thing for the listener to do.
    No,
    /// A tick: done already.
    Yes,
    /// A button that does it, or helps.
    Button(&'static str),
}

/// One step of the card: its number in a disc, its words, and at its right
/// end a tick or a button. True when the button was pressed.
fn step(ui: &mut egui::Ui, number: u8, text: &str, done: Done) -> bool {
    let mut pressed = false;
    let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 40.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        let disc = Rect::from_center_size(row.left_center() + vec2(14.0, 0.0), Vec2::splat(24.0));
        let finished = matches!(done, Done::Yes);
        ui.painter().circle_filled(
            disc.center(),
            12.0,
            if finished {
                PALETTE.surface_hover
            } else {
                PALETTE.surface
            },
        );
        if finished {
            theme::paint_icon(ui, Icon::Check, disc, 16.0, PALETTE.text);
        } else {
            ui.painter().text(
                disc.center(),
                Align2::CENTER_CENTER,
                number.to_string(),
                theme::medium(13.0),
                PALETTE.text,
            );
        }
        // The button first, so the words know the room they have.
        let mut right = row.right();
        if let Done::Button(label) = done {
            let button = ui
                .scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| theme::pill_button(ui, label, false),
                )
                .inner;
            right = button.rect.left() - 12.0;
            pressed = button.clicked();
        }
        let left = disc.right() + 12.0;
        let color = if finished {
            PALETTE.secondary
        } else {
            PALETTE.text
        };
        let galley = theme::fit(
            ui,
            text,
            theme::regular(14.5),
            color,
            (right - left).max(0.0),
            1,
        );
        let at = egui::pos2(left, row.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, color);
    });
    ui.advance_cursor_after_rect(row);
    pressed
}

/// Where any browser's sign-in can be read (a Mac): the browsers found on
/// the computer as tiles, the others behind "Other browsers".
fn browsers_card(app: &App, ui: &mut egui::Ui, chosen: Browser, failure: Option<&str>) {
    theme::label(ui, "Sign in", theme::bold(20.0), PALETTE.text);
    ui.add_space(6.0);
    words(
        ui,
        "YTFast uses the YouTube Music sign-in from your web browser. Choose the browser \
         you use music.youtube.com in:",
        14.0,
        PALETTE.secondary,
    );
    ui.add_space(14.0);
    let offered = app.machine.offered();
    let others: Vec<Browser> = Browser::ALL
        .into_iter()
        .filter(|browser| !offered.contains(browser))
        .collect();
    tiles(app, ui, &offered, chosen);
    if !others.is_empty() {
        // Shown once asked for, and while one of them is the one chosen.
        let id = ui.id().with("other browsers");
        let asked = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false));
        if asked || others.contains(&chosen) {
            ui.add_space(8.0);
            tiles(app, ui, &others, chosen);
        } else {
            ui.add_space(4.0);
            if quiet_button(ui, "Other browsers").clicked() {
                ui.data_mut(|data| data.insert_temp(id, true));
            }
        }
    }
    if chosen == Browser::Safari && failure.is_none() {
        ui.add_space(8.0);
        words(
            ui,
            "For Safari's sign-in, your Mac asks you to give YTFast Full Disk Access.",
            12.5,
            PALETTE.dim,
        );
    }
    ui.add_space(16.0);
    if let Some(message) = failure {
        failure_box(ui, message);
    }
    // The permission's switch is one click away when that is what is wrong.
    let blocked = failure.is_some_and(|message| message.contains("Full Disk Access"));
    ui.horizontal(|ui| {
        if blocked && theme::pill_button(ui, "Open Full Disk Access", true).clicked() {
            app.act(Action::OpenFullDiskAccess);
        }
        let go = if failure.is_some() {
            "Try again"
        } else {
            "Continue"
        };
        if theme::pill_button(ui, go, !blocked).clicked() {
            app.act(Action::SignIn);
        }
    });
    ui.add_space(16.0);
    words(ui, PRIVACY, 12.5, PALETTE.dim);
}

/// Words alone that can be pressed, for what few need.
fn quiet_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let galley = theme::fit(
        ui,
        text,
        theme::medium(13.0),
        PALETTE.secondary,
        ui.available_width(),
        1,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(0.0, 12.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    theme::pointing(ui, &response);
    let color = if response.hovered() {
        PALETTE.text
    } else {
        PALETTE.secondary
    };
    let at = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, color);
    response
}

/// The gap between two tiles, and how many stand in a row at most.
const TILE_GAP: f32 = 8.0;
const TILES_A_ROW: usize = 3;
const TILE_HEIGHT: f32 = 84.0;

/// Browsers as tiles, three to a row, each as wide as its share of the
/// card: the browser's first letter in a disc, and its name under it.
fn tiles(app: &App, ui: &mut egui::Ui, browsers: &[Browser], chosen: Browser) {
    let room = ui.available_width();
    for row in browsers.chunks(TILES_A_ROW) {
        // A row that is not full keeps the full row's tile width.
        let width = (room - TILE_GAP * (TILES_A_ROW as f32 - 1.0)) / TILES_A_ROW as f32;
        let top = ui.cursor().min;
        for (i, browser) in row.iter().enumerate() {
            let rect = Rect::from_min_size(
                top + vec2(i as f32 * (width + TILE_GAP), 0.0),
                vec2(width, TILE_HEIGHT),
            );
            tile(app, ui, rect, *browser, *browser == chosen);
        }
        ui.advance_cursor_after_rect(Rect::from_min_size(top, vec2(room, TILE_HEIGHT)));
        ui.add_space(TILE_GAP);
    }
    // The gap after the last row is the caller's to give.
    ui.add_space(-TILE_GAP);
}

fn tile(app: &App, ui: &mut egui::Ui, rect: Rect, browser: Browser, selected: bool) {
    let response = ui.interact(
        rect,
        ui.id().with(("browser", browser.label())),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::RadioButton,
            true,
            selected,
            browser.label(),
        )
    });
    theme::pointing(ui, &response);
    // A tile is a quiet surface in every look (an edge alone is lost on
    // glass); the one chosen is lighter, with the text's colour round it.
    let fill = if selected || response.hovered() {
        PALETTE.surface_hover
    } else {
        PALETTE.surface
    };
    let round = CornerRadius::same(10);
    ui.painter().rect_filled(rect, round, fill);
    if selected {
        ui.painter().rect_stroke(
            rect.shrink(0.5),
            round,
            Stroke::new(1.5, PALETTE.text),
            egui::StrokeKind::Inside,
        );
    }
    // Its short name, and that name's first letter in a disc (a browser's
    // own mark is its maker's). Screen readers get the whole name.
    let short = match browser {
        Browser::Chrome => "Chrome",
        Browser::Edge => "Edge",
        other => other.label(),
    };
    let disc = egui::pos2(rect.center().x, rect.top() + 32.0);
    ui.painter().circle_filled(
        disc,
        16.0,
        if selected {
            PALETTE.text
        } else {
            PALETTE.surface_hover
        },
    );
    ui.painter().text(
        disc,
        Align2::CENTER_CENTER,
        short.chars().next().unwrap_or(' '),
        theme::bold(15.0),
        if selected { PALETTE.ink } else { PALETTE.text },
    );
    let name = theme::fit(
        ui,
        short,
        theme::medium(13.5),
        PALETTE.text,
        rect.width() - 12.0,
        1,
    );
    let at = egui::pos2(rect.center().x - name.size().x / 2.0, rect.top() + 56.0);
    ui.painter().galley(at, name, PALETTE.text);
    if response.clicked() {
        app.act(Action::ChooseBrowser(browser));
    }
}
