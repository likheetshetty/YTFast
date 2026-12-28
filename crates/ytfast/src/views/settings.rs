//! YTFast's settings, few and short, in six tabs (the owner's word, 23
//! December 2026: "revamp the settings"): the look; playing; the sound
//! (crossfade and the equalizer); the menus' entries; YTFast on the
//! computer, with its updates; and the account. Each tab is cards of rows, a
//! row its words at the left and its control at the right. Every look puts
//! each setting in the same place.

use std::ops::RangeInclusive;

use egui::{Align, CornerRadius, Layout, Rect, Sense, Stroke, UiBuilder, Vec2, pos2, vec2};
use ytfast_core::eq::{BANDS, Equalizer, PRESETS, RANGE_DB};

use crate::app::{Action, App, Auth, Dialog, MOST_CROSSFADE, Setting};
use crate::menus::{Change, Entry, Kind};
use crate::theme::{self, Icon, PALETTE, Theme};

/// How wide the settings may be.
const MOST_WIDE: f32 = 760.0;
/// The room inside a card, left and right of its rows.
const PAD: f32 = 20.0;

/// Settings' tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Tab {
    #[default]
    Appearance,
    Playback,
    Sound,
    Menus,
    System,
    Account,
}

impl Tab {
    const ALL: [Self; 6] = [
        Self::Appearance,
        Self::Playback,
        Self::Sound,
        Self::Menus,
        Self::System,
        Self::Account,
    ];

    fn words(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Playback => "Playback",
            Self::Sound => "Sound",
            Self::Menus => "Menus",
            Self::System => "System",
            // (The button at the window's top is "Account".)
            Self::Account => "Your account",
        }
    }
}

/// Where the window keeps the tab showing, and the kind of menu shown in
/// Menus: how the page is looked at, not a setting.
fn tab_id() -> egui::Id {
    egui::Id::new("settings-tab")
}

fn kind_id() -> egui::Id {
    egui::Id::new("settings-menus-kind")
}

/// Settings will open on its Menus tab, at `kind`.
pub fn open_menus(ctx: &egui::Context, kind: Kind) {
    ctx.data_mut(|d| {
        d.insert_temp(tab_id(), Tab::Menus);
        d.insert_temp(kind_id(), kind);
    });
}

pub fn show(app: &App, ui: &mut egui::Ui) {
    let catalog = ui.id().with("theme-catalog");
    let browsing = ui.data(|d| d.get_temp::<bool>(catalog)).unwrap_or(false);
    let tab = ui.data(|d| d.get_temp::<Tab>(tab_id())).unwrap_or_default();
    egui::ScrollArea::vertical()
        .id_salt(("settings", browsing, tab))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // One column in the middle of the page, as much room either
            // side of it: at most 760 wide.
            let full = ui.max_rect();
            // At least 24 clear of the menu and the window's edge.
            let width = (full.width() - 48.0).clamp(0.0, MOST_WIDE);
            let column = Rect::from_min_size(
                pos2(full.center().x - width / 2.0, ui.cursor().top()),
                vec2(width, full.height()),
            );
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(column)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_width(width);
                    if browsing {
                        store(app, ui, catalog);
                    } else {
                        contents(app, ui, catalog, tab);
                    }
                },
            );
        });
}

/// Settings' title, its tabs, and the tab showing.
fn contents(app: &App, ui: &mut egui::Ui, catalog: egui::Id, tab: Tab) {
    ui.add_space(24.0);
    theme::label(ui, "Settings", theme::bold(32.0), PALETTE.text);
    ui.add_space(16.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        for which in Tab::ALL {
            if theme::chip(ui, which.words(), which == tab, 36.0).clicked() {
                ui.data_mut(|d| d.insert_temp(tab_id(), which));
            }
        }
    });
    ui.add_space(24.0);
    match tab {
        Tab::Appearance => appearance(app, ui, catalog),
        Tab::Playback => playback(app, ui),
        Tab::Sound => sound(app, ui),
        Tab::Menus => menus(app, ui),
        Tab::System => system(app, ui),
        Tab::Account => account(app, ui),
    }
    ui.add_space(40.0);
}

fn appearance(app: &App, ui: &mut egui::Ui, catalog: egui::Id) {
    looks(app, ui);
    ui.add_space(16.0);
    let worn = app.settings.theme;
    card(ui, |ui| {
        if matches!(worn, Theme::DynamicBackground | Theme::GlassyBlur) {
            // Glassy Blur's moves on the player page only.
            let about = if worn == Theme::GlassyBlur {
                "On the player page, the song's colours drift while it plays."
            } else {
                "The song's colours drift slowly while it plays."
            };
            switch(
                app,
                ui,
                "Moving background",
                about,
                app.settings.moving_background,
                Setting::MovingBackground,
            );
        } else {
            let about = format!("{}.", worn.words().1);
            row(ui, "This look", &about, 0.0, Sense::hover(), |_| {});
        }
    });
    card(ui, |ui| {
        let details = app
            .settings
            .catalog_style
            .as_deref()
            .and_then(crate::catalog::find)
            .map(|item| {
                format!(
                    "{} details on {}.",
                    item.title,
                    app.settings.theme.words().0
                )
            });
        let about = details
            .as_deref()
            .unwrap_or("Looks and details from Better Lyrics' theme store.");
        let mut browse = false;
        button(ui, "More themes", about, "Browse themes", false, || {
            browse = true;
        });
        if browse {
            ui.data_mut(|d| d.insert_temp(catalog, true));
        }
        importer(app, ui);
    });
}

fn playback(app: &App, ui: &mut egui::Ui) {
    card(ui, |ui| {
        switch(
            app,
            ui,
            "Songs instead of music videos",
            SONGS_FIRST_ABOUT,
            app.settings.songs_first,
            Setting::SongsFirst,
        );
        switch(
            app,
            ui,
            "Keep my queue",
            KEEP_QUEUE_ABOUT,
            app.settings.keep_queue,
            Setting::KeepQueue,
        );
        switch(
            app,
            ui,
            "Skip songs you dislike",
            "Disliking the song playing moves on to the next, as YouTube Music does.",
            app.settings.skip_disliked,
            Setting::SkipDisliked,
        );
        switch(
            app,
            ui,
            "Translate lyrics",
            "Each line in English too, and in Latin letters for other scripts.",
            app.settings.translate_lyrics,
            Setting::TranslateLyrics,
        );
    });
}

fn sound(app: &App, ui: &mut egui::Ui) {
    card(ui, |ui| {
        switch(
            app,
            ui,
            "Even out loudness",
            "Loud songs play at the level YouTube Music plays them at.",
            app.settings.even_loudness,
            Setting::EvenLoudness,
        );
        crossfade(app, ui);
        switch(
            app,
            ui,
            "Equalizer",
            EQUALIZER_ABOUT,
            app.settings.equalizer.on,
            Setting::Equalizer,
        );
        if app.settings.equalizer.on {
            equalizer(app, ui);
        }
    });
}

fn system(app: &App, ui: &mut egui::Ui) {
    let here = usize::from(cfg!(target_os = "macos"));
    card(ui, |ui| {
        switch(
            app,
            ui,
            "Keep playing when closed",
            KEEP_RUNNING_ABOUT[here],
            app.settings.keep_running,
            Setting::KeepRunning,
        );
        // Closing stops the music only with the switch above off.
        if !app.settings.keep_running {
            switch(
                app,
                ui,
                "Ask before closing while a song plays",
                "Closing YTFast while a song plays asks first.",
                app.settings.confirm_close,
                Setting::ConfirmClose,
            );
        }
        switch(
            app,
            ui,
            "Start with the computer",
            OPEN_AT_LOGIN_ABOUT[here],
            app.settings.open_at_login,
            Setting::OpenAtLogin,
        );
        if !crate::discord::APPLICATION_ID.is_empty() {
            switch(
                app,
                ui,
                "Discord status",
                DISCORD_ABOUT,
                app.settings.discord,
                Setting::Discord,
            );
        }
    });
    if !app.demo {
        card(ui, |ui| updates(app, ui));
    }
    card(ui, |ui| {
        button(
            ui,
            crate::app::VERSION,
            LOG_WORDS,
            "Open the log's folder",
            false,
            || app.act(Action::OpenLogFolder),
        );
    });
}

fn account(app: &App, ui: &mut egui::Ui) {
    card(ui, |ui| {
        let (name, about) = match &app.auth {
            Auth::SignedIn { name, .. } => (
                name.as_str(),
                match app.settings.browser.as_deref() {
                    Some(browser) => format!("Signed in with {browser}."),
                    None => "Signed in.".to_string(),
                },
            ),
            _ => ("Not signed in", String::new()),
        };
        if app.demo {
            row(ui, name, &about, 0.0, Sense::hover(), |_| {});
        } else {
            button(ui, name, &about, "Sign out", false, || {
                app.act(Action::SignOut);
            });
        }
        button(ui, "Radar", RADAR_ABOUT, "Forget", false, || {
            app.act(Action::OpenDialog(Dialog::ForgetListening));
        });
    });
    card(ui, |ui| shared_radar(app, ui));
}

const SHARED_ABOUT: &str = "Your plays, likes, finds and Tune Radar answers on one computer count on the others too. Locked before they leave this one.";

/// One Radar on the listener's computers (`app/linked.rs`).
fn shared_radar(app: &App, ui: &mut egui::Ui) {
    if !app.settings.linked {
        button(
            ui,
            "One Radar on all your computers",
            SHARED_ABOUT,
            "Set up",
            false,
            || {
                app.act(Action::OpenDialog(Dialog::Linking(Box::default())));
            },
        );
        return;
    }
    let state = match (&app.linked.problem, app.linked.last) {
        (Some(problem), _) => format!("{problem} YTFast tries again by itself."),
        (None, Some(at)) if at.elapsed().as_secs() < 120 => "In step a moment ago.".into(),
        (None, Some(at)) => format!("In step {} minutes ago.", at.elapsed().as_secs() / 60),
        (None, None) => "Not in step yet since YTFast started.".into(),
    };
    button(
        ui,
        "One Radar on all your computers",
        &state,
        "Copy link code",
        false,
        || {
            app.act(Action::CopyLinkCode);
        },
    );
    button(
        ui,
        "Stop on this computer",
        STOP_ABOUT,
        "Stop",
        false,
        || {
            app.act(Action::Unlink);
        },
    );
}

const STOP_ABOUT: &str = "Its Radar keeps what was played here. Its record is deleted at Turso.";

// ---- Cards and rows ----

/// A card's corners: YouTube Music's own look's are its dialogs'.
fn card_corners() -> CornerRadius {
    CornerRadius::same(if theme::darkens_covers() { 12 } else { 16 })
}

/// Rows set together: a pane a shade lighter than the page.
pub(super) fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PALETTE.surface.gamma_multiply(0.7))
        .corner_radius(card_corners())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            add(ui);
        });
    ui.add_space(16.0);
}

/// The hairline over a card's row, none over its first.
fn hairline(ui: &egui::Ui) {
    if ui.min_rect().height() > 1.0 {
        let across = ui.max_rect().x_range().shrink(PAD);
        ui.painter().hline(
            across,
            ui.cursor().top(),
            Stroke::new(1.0, egui::Color32::from_white_alpha(18)),
        );
    }
}

/// A row of a card: its title and, under it, what it does; at the right, in
/// the `room` left there, its control. Its response, for a row that can be
/// clicked whole.
pub(super) fn row(
    ui: &mut egui::Ui,
    title: &str,
    about: &str,
    room: f32,
    sense: Sense,
    control: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    hairline(ui);
    let width = ui.available_width();
    let words = (width - 2.0 * PAD - room).max(80.0);
    let font = theme::regular(13.0);
    let under = if about.is_empty() {
        0.0
    } else {
        let lines = ui.fonts_mut(|f| {
            f.layout(about.to_string(), font.clone(), PALETTE.secondary, words)
                .rows
                .len()
        });
        4.0 + 16.0 * lines as f32
    };
    let height = (14.0 + 20.0 + under + 14.0).max(64.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    if sense.senses_click() {
        theme::pointing(ui, &response);
        let lit = theme::lit(ui, &response);
        if lit > 0.0 {
            ui.painter().rect_filled(
                rect.shrink(4.0),
                CornerRadius::same(card_corners().nw - 4),
                egui::Color32::from_white_alpha((13.0 * lit) as u8),
            );
        }
    }
    let top = rect.center().y - (20.0 + under) / 2.0;
    let place = Rect::from_min_size(pos2(rect.left() + PAD, top), vec2(words, 20.0 + under));
    let mut beside = ui.new_child(
        UiBuilder::new()
            .max_rect(place)
            .layout(Layout::top_down(Align::Min)),
    );
    beside.spacing_mut().item_spacing.y = 0.0;
    theme::label(&mut beside, title, theme::medium(15.0), PALETTE.text);
    if !about.is_empty() {
        let place = Rect::from_min_max(pos2(place.left(), top + 24.0), place.max);
        let mut beside = ui.new_child(
            UiBuilder::new()
                .max_rect(place)
                .layout(Layout::top_down(Align::Min)),
        );
        beside.label(
            egui::RichText::new(about)
                .font(font)
                .line_height(Some(16.0))
                .color(PALETTE.secondary),
        );
    }
    if room > 0.0 {
        let place = Rect::from_min_max(
            pos2(rect.right() - PAD - room, rect.top()),
            pos2(rect.right() - PAD, rect.bottom()),
        );
        let mut right = ui.new_child(
            UiBuilder::new()
                .max_rect(place)
                .layout(Layout::right_to_left(Align::Center)),
        );
        control(&mut right);
    }
    response
}

/// A row with a button at its right.
fn button(
    ui: &mut egui::Ui,
    title: &str,
    about: &str,
    label: &str,
    primary: bool,
    pressed: impl FnOnce(),
) {
    let words = ui
        .painter()
        .layout_no_wrap(label.to_string(), theme::medium(14.0), PALETTE.text)
        .size()
        .x;
    row(ui, title, about, words + 56.0, Sense::hover(), |ui| {
        if theme::pill_button(ui, label, primary).clicked() {
            pressed();
        }
    });
}

/// A row with an on/off switch, named for screen readers; a click anywhere
/// on the row turns it.
fn switch(app: &App, ui: &mut egui::Ui, title: &str, about: &str, on: bool, which: Setting) {
    let mut turned = false;
    let row = row(ui, title, about, 60.0, Sense::click(), |ui| {
        turned = theme::toggle(ui, on, title).clicked();
    });
    if turned || row.clicked() {
        app.act(Action::Toggle(which));
    }
}

fn heading(ui: &mut egui::Ui, text: &str) {
    theme::label(ui, text, theme::bold(20.0), PALETTE.text);
    ui.add_space(8.0);
}

fn text(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::regular(14.0))
            .color(PALETTE.secondary),
    );
}

// ---- Menus ----

/// What the Menus tab is for. (No "⋮" in it: SF Pro has none, and it showed
/// as an empty box.)
const MENUS_ABOUT: &str = "What the three dots and a right-click offer. Drag an entry to its place, and switch off what you never use.";

/// How high an entry is in the menus' list.
const ENTRY: f32 = 52.0;

/// The menus' entries: the kinds of menu, and the one chosen as a list as
/// it shows: an entry dragged to its place (or moved with the arrow keys),
/// its switch off to leave it out.
fn menus(app: &App, ui: &mut egui::Ui) {
    let kind = ui
        .data(|d| d.get_temp::<Kind>(kind_id()))
        .unwrap_or_default();
    let layout = app.settings.menus.of(kind);
    text(ui, MENUS_ABOUT);
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for which in Kind::ALL {
            if theme::chip(ui, which.words(), which == kind, 32.0).clicked() {
                ui.data_mut(|d| d.insert_temp(kind_id(), which));
            }
        }
        if layout.changed(kind) {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::pill_button(ui, "Reset", false).clicked() {
                    app.act(Action::ArrangeMenu(kind, Change::Reset));
                }
            });
        }
    });
    ui.add_space(12.0);
    let order = layout.order(kind);
    card(ui, |ui| {
        let (area, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), ENTRY * order.len() as f32 + 8.0),
            Sense::hover(),
        );
        entries(app, ui, area.shrink2(vec2(0.0, 4.0)), kind, &order);
    });
}

/// The entry being dragged, and where in its row it was taken hold of.
#[derive(Clone, Copy)]
struct Held {
    entry: Entry,
    grip: f32,
}

fn entries(app: &App, ui: &mut egui::Ui, area: Rect, kind: Kind, order: &[Entry]) {
    let id = ui.id().with(("menu-entries", kind));
    let mut held: Option<Held> = ui.data(|d| d.get_temp(id));
    let pointer = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
    // Let go out of sight (another page meanwhile), it stays where it was.
    let gone = |i: &egui::InputState| !i.pointer.primary_down() && !i.pointer.primary_released();
    if ui.input(|i| i.key_pressed(egui::Key::Escape) || gone(i)) {
        held = None;
    }
    // Where the entry held would land: the list shows it there already, the
    // others making room.
    let mut shown = order.to_vec();
    let mut lands = None;
    if let (Some(held), Some(pointer)) = (held, pointer)
        && let Some(from) = order.iter().position(|e| *e == held.entry)
    {
        let at = ((pointer.y - held.grip - area.top()) / ENTRY).round();
        let to = at.clamp(0.0, (order.len() - 1) as f32) as usize;
        shown.remove(from);
        shown.insert(to, held.entry);
        lands = Some((from, to));
    }
    // The one held is drawn last, over the others.
    let mut drawn: Vec<(usize, Entry)> = shown.iter().copied().enumerate().collect();
    drawn.sort_by_key(|(_, entry)| held.is_some_and(|h| h.entry == *entry));
    for (index, entry) in drawn {
        let top = area.top() + ENTRY * index as f32;
        let carried = held.filter(|h| h.entry == entry).zip(pointer);
        // Measured from the list's top, so that scrolling moves nothing.
        let settled = |ui: &egui::Ui| {
            let spring = id.with(("place", entry));
            if crate::motion::on() {
                area.top()
                    + crate::motion::spring_points(
                        ui.ctx(),
                        spring,
                        top - area.top(),
                        crate::motion::Spring::SNAPPY,
                    )
            } else {
                top
            }
        };
        let y = match carried {
            Some((held, pointer)) => {
                let y = (pointer.y - held.grip).clamp(area.top(), area.bottom() - ENTRY);
                crate::motion::put(ui.ctx(), id.with(("place", entry)), y - area.top());
                y
            }
            None => settled(ui),
        };
        let row = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), ENTRY));
        if let Some(now) = menu_entry(app, ui, id, row, kind, entry, carried.is_some()) {
            if now.drag_started()
                && let Some(at) = pointer
            {
                held = Some(Held {
                    entry,
                    grip: at.y - row.top(),
                });
            }
            // The arrow keys move the entry the keyboard is on.
            if now.has_focus() {
                ui.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        now.id,
                        egui::EventFilter {
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    );
                });
                let (up, down) = ui.input(|i| {
                    (
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                    )
                });
                let to = match (up, down) {
                    (true, false) => index.checked_sub(1),
                    (false, true) => Some(index + 1).filter(|to| *to < order.len()),
                    _ => None,
                };
                if let Some(to) = to {
                    app.act(Action::ArrangeMenu(kind, Change::Move(entry, to)));
                }
            }
        }
    }
    if let Some(now) = held {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        // Near the page's top or foot, it scrolls that way.
        let view = ui.clip_rect();
        let speed = match pointer {
            Some(at) if at.y < view.top() + 56.0 => 8.0,
            Some(at) if at.y > view.bottom() - 56.0 => -8.0,
            _ => 0.0,
        };
        if speed != 0.0 {
            ui.scroll_with_delta(vec2(0.0, speed));
            ui.ctx().request_repaint();
        }
        // Let go: it stays there.
        if ui.input(|i| !i.pointer.primary_down()) {
            if let Some((from, to)) = lands
                && from != to
            {
                app.act(Action::ArrangeMenu(kind, Change::Move(now.entry, to)));
            }
            held = None;
        }
    }
    ui.data_mut(|d| match held {
        Some(held) => {
            d.insert_temp(id, held);
        }
        None => d.remove::<Held>(id),
    });
}

/// One entry of the menus' list in `row`: a grip, its icon and words as in
/// the menu, where it shows when not everywhere, and its switch. `None` out
/// of sight.
fn menu_entry(
    app: &App,
    ui: &mut egui::Ui,
    list: egui::Id,
    row: Rect,
    kind: Kind,
    entry: Entry,
    carried: bool,
) -> Option<egui::Response> {
    if !ui.is_rect_visible(row) {
        return None;
    }
    let (icon, words, place) = entry.words();
    let on = app.settings.menus.of(kind).shows(entry);
    let response = ui.interact(row, list.with(entry), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Move {words}"))
    });
    if response.hovered() && !carried {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let pane = row.shrink2(vec2(6.0, 1.0));
    let corners = CornerRadius::same(card_corners().nw - 5);
    if carried {
        // In hand: a pane of its own over the others.
        if theme::dynamic() {
            crate::dynamic::glass(ui.painter(), pane, corners);
        } else if theme::apple_refine() {
            crate::better_lyrics::apple_refine_panel(ui.painter(), pane, corners.nw, false);
        } else {
            ui.painter().rect_filled(pane, corners, PALETTE.menu);
        }
        ui.painter()
            .rect_filled(pane, corners, PALETTE.surface_hover);
    } else {
        let lit = theme::lit(ui, &response);
        if lit > 0.0 {
            ui.painter().rect_filled(
                pane,
                corners,
                egui::Color32::from_white_alpha((13.0 * lit) as u8),
            );
        }
    }
    if response.has_focus() {
        theme::focus_ring(ui, pane, corners);
    }
    let strength = if on { 1.0 } else { 0.45 };
    // The grip: two columns of three dots.
    for column in 0..2 {
        for line in 0..3 {
            let at = pos2(
                row.left() + PAD + 2.0 + 6.0 * column as f32,
                row.center().y + 6.0 * (line as f32 - 1.0),
            );
            ui.painter().circle_filled(at, 1.4, PALETTE.dim);
        }
    }
    let mark = Rect::from_center_size(
        pos2(row.left() + PAD + 36.0, row.center().y),
        Vec2::splat(20.0),
    );
    theme::paint_icon(ui, icon, mark, 20.0, PALETTE.text.gamma_multiply(strength));
    let left = mark.right() + 14.0;
    let right = row.right() - PAD - 36.0 - 16.0;
    let size = theme::paint_line(
        ui,
        pos2(left, row.center().y - 9.0),
        words,
        theme::medium(15.0),
        PALETTE.text.gamma_multiply(strength),
        right - left,
    );
    if !place.is_empty() && right - left > size.x + 120.0 {
        theme::paint_line(
            ui,
            pos2(left + size.x + 12.0, row.center().y - 7.6),
            place,
            theme::regular(13.0),
            PALETTE.secondary.gamma_multiply(strength),
            right - left - size.x - 12.0,
        );
    }
    let spot = Rect::from_center_size(
        pos2(row.right() - PAD - 18.0, row.center().y),
        vec2(36.0, 20.0),
    );
    let mut switch = ui.new_child(UiBuilder::new().max_rect(spot).id_salt(("shown", entry)));
    if theme::toggle(&mut switch, on, &format!("Show {words}")).clicked() {
        app.act(Action::ArrangeMenu(kind, Change::Show(entry, !on)));
    }
    Some(response)
}

/// The themes of Better Lyrics' store: those YTFast draws whole, those it
/// takes details from, and those it only names, in cards as Settings'.
fn store(app: &App, ui: &mut egui::Ui, id: egui::Id) {
    use crate::catalog::ENTRIES;
    ui.add_space(24.0);
    ui.horizontal(|ui| {
        theme::label(ui, "Themes", theme::bold(32.0), PALETTE.text);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::pill_button(ui, "Back to Settings", false).clicked() {
                ui.data_mut(|d| d.insert_temp(id, false));
            }
        });
    });
    ui.add_space(8.0);
    text(
        ui,
        "From Better Lyrics' store. A whole look changes everything; a partial style lays its details over the look you wear.",
    );
    ui.add_space(16.0);
    let input = id.with("query");
    let mut query = ui
        .data_mut(|d| d.remove_temp::<String>(input))
        .unwrap_or_default();
    egui::Frame::new()
        .fill(PALETTE.field)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut query)
                    .hint_text("Search themes or creators")
                    .desired_width(f32::INFINITY)
                    .font(theme::regular(15.0))
                    .frame(egui::Frame::NONE),
            );
        });
    let filter = query.trim().to_lowercase();
    ui.data_mut(|d| d.insert_temp(input, query));
    ui.add_space(24.0);
    let mut found = false;
    type Belongs = fn(&crate::catalog::Entry) -> bool;
    let groups: [(&str, Belongs); 3] = [
        ("Whole looks", |item| item.native().is_some()),
        ("Partial styles", |item| {
            item.native().is_none() && item.style.is_some()
        }),
        ("Not in YTFast", |item| {
            item.native().is_none() && item.style.is_none()
        }),
    ];
    for (group, belongs) in groups {
        let items: Vec<_> = ENTRIES
            .iter()
            .filter(|item| belongs(item) && item.matches(&filter))
            .collect();
        if items.is_empty() {
            continue;
        }
        found = true;
        heading(ui, group);
        card(ui, |ui| {
            for item in items {
                ui.push_id(item.id, |ui| theme_row(app, ui, item));
            }
        });
        ui.add_space(8.0);
    }
    if !found {
        text(ui, "No matching themes. Try a title or creator.");
    }
}

/// A theme of the store: its name, who made it and what it changes; at the
/// right where it comes from, and Apply.
fn theme_row(app: &App, ui: &mut egui::Ui, item: &crate::catalog::Entry) {
    let native = item.native();
    let mut about = format!("{}  \u{00B7}  v{}", item.by, item.version);
    if let Some(style) = item.style {
        about.push_str("  \u{00B7}  ");
        about.push_str(&style.summary());
    }
    let worn = match native {
        Some(look) => {
            app.settings.theme == look
                && !app.settings.use_import
                && app.settings.catalog_style.is_none()
        }
        None => app.settings.catalog_style.as_deref() == Some(item.id),
    };
    row(ui, item.title, &about, 160.0, Sense::hover(), |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        if worn {
            theme::label(ui, "Active", theme::medium(14.0), PALETTE.text);
        } else if (native.is_some() || item.style.is_some())
            && theme::pill_button(ui, "Apply", false).clicked()
        {
            app.act(
                native
                    .map(Action::SetTheme)
                    .unwrap_or(Action::CatalogStyle(item.id)),
            );
        }
        ui.hyperlink_to("Source", format!("https://github.com/{}", item.repo));
    });
}

/// A drop is read off the window thread. Preview before replacing a saved look.
fn importer(app: &App, ui: &mut egui::Ui) {
    use crate::import_theme::{LIMIT, Style, parse};
    type Result = std::result::Result<Style, &'static str>;
    let id = ui.id().with("import-style");
    let pending = id.with("pending");
    let busy = id.with("busy");
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    if let Some(style) = app.settings.imported_style {
        let on = app.settings.use_import;
        let mut turned = false;
        let title = "Use imported style";
        let row = row(ui, title, &style.summary(), 60.0, Sense::click(), |ui| {
            turned = theme::toggle(ui, on, title).clicked();
        });
        if turned || row.clicked() {
            app.act(Action::UseImport(!on));
        }
    }
    let mut loading = ui.data(|d| d.get_temp::<bool>(busy)).unwrap_or_default();
    if !loading
        && let Some(path) = ui.input(|i| {
            i.raw
                .dropped_files
                .first()
                .map(|file| file.path().to_owned())
        })
    {
        loading = true;
        open = true;
        let ctx = ui.ctx().clone();
        ui.data_mut(|d| {
            d.insert_temp(busy, true);
            d.remove::<Result>(pending);
            d.remove::<String>(id.with("source"));
        });
        std::thread::spawn(move || {
            use std::io::Read;
            let result = (|| {
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if !matches!(ext.as_str(), "css" | "rics") {
                    return Err("Choose a .rics or .css file.");
                }
                if !path.is_file() {
                    return Err("Choose a regular theme file.");
                }
                let file = std::fs::File::open(path).map_err(|_| "Could not open the theme.")?;
                let mut source = String::new();
                file.take(LIMIT as u64 + 1)
                    .read_to_string(&mut source)
                    .map_err(|_| "Expected a UTF-8 theme file.")?;
                parse(&source)
            })();
            ctx.data_mut(|d| {
                d.insert_temp(pending, result);
                d.insert_temp(busy, false);
            });
            ctx.request_repaint();
        });
    }
    let mut opening = false;
    let about = "Drop a theme's .rics or .css file here, or paste its words.";
    button(ui, "Your own theme", about, "Import theme", false, || {
        opening = !open;
    });
    if opening {
        open = true;
    }
    if open {
        let inside = egui::Margin {
            left: PAD as i8,
            right: PAD as i8,
            top: 0,
            bottom: 16,
        };
        egui::Frame::new().inner_margin(inside).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
        text(
            ui,
            "Drop a .rics or .css file here or paste its contents below. Supported values override the current look. Layout rules and external files are ignored.",
        );
        let input = id.with("source");
        let mut source = ui
            .data_mut(|d| d.remove_temp::<String>(input))
            .unwrap_or_default();
        // Keep pasted stylesheets out of the editor layout and undo history.
        let pasted = if ui.memory(|m| m.has_focus(input)) {
            ui.input_mut(|i| {
                let index = i
                    .events
                    .iter()
                    .position(|event| matches!(event, egui::Event::Paste(_)))?;
                if let egui::Event::Paste(styles) = i.events.remove(index) {
                    Some(styles)
                } else {
                    None
                }
            })
        } else {
            None
        };
        if let Some(styles) = pasted {
            source.clear();
            let result = parse(&styles);
            ui.data_mut(|d| d.insert_temp(pending, result));
        }
        let edit = ui.add_enabled(
            !loading,
            egui::TextEdit::multiline(&mut source)
                .id(input)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .char_limit(LIMIT + 1)
                .hint_text("Paste Better Lyrics styles"),
        );
        if opening {
            edit.request_focus();
        }
        if edit.changed() {
            let result = parse(&source);
            if source.len() > 4096 {
                source.clear();
            }
            ui.data_mut(|d| d.insert_temp(pending, result));
        }
        let result = ui.data(|d| d.get_temp::<Result>(pending));
        if loading {
            text(ui, "Reading theme…");
        } else if let Some(result) = result {
            match result {
                Ok(style) => text(ui, &format!("Recognized {}", style.summary())),
                Err(message) => text(ui, message),
            }
        }
        ui.horizontal(|ui| {
            if !loading
                && let Some(Ok(style)) = result
                && theme::pill_button(ui, "Apply style", true).clicked()
            {
                app.act(Action::ImportStyle(style));
                open = false;
            }
            if theme::pill_button(ui, "Cancel", false).clicked() {
                open = false;
            }
        });
        ui.data_mut(|d| {
            if open {
                d.insert_temp(input, source);
            } else {
                d.remove::<Result>(pending);
            }
        });
        });
    }
    ui.data_mut(|d| d.insert_temp(id, open));
}

/// How many looks stand beside each other in `width`, and how wide each is.
fn look_columns(width: f32) -> (usize, f32) {
    let columns = if width >= 680.0 {
        4
    } else if width >= 480.0 {
        3
    } else {
        2
    };
    (
        columns,
        (width - LOOK_GAP * (columns - 1) as f32) / columns as f32,
    )
}

/// The space between two looks.
const LOOK_GAP: f32 = 12.0;

/// The looks, each a small picture of the window wearing it, its name
/// under; the one worn ringed and ticked.
fn looks(app: &App, ui: &mut egui::Ui) {
    let worn = (!app.settings.use_import && app.settings.catalog_style.is_none())
        .then_some(app.settings.theme);
    let (columns, width) = look_columns(ui.available_width());
    ui.spacing_mut().item_spacing = Vec2::splat(LOOK_GAP);
    for looks in Theme::OFFERED.chunks(columns) {
        ui.horizontal(|ui| {
            for &choice in looks {
                let picked = worn == Some(choice);
                if look_button(ui, choice, picked, width).clicked() && !picked {
                    app.act(Action::SetTheme(choice));
                }
            }
        });
    }
}

/// The colours of a look's small picture: the page (and a second colour
/// that washes over it, in the looks that take the cover's), the bars, and
/// what is lit.
fn look_colours(choice: Theme) -> (u32, Option<u32>, u32, u32) {
    match choice {
        Theme::YouTubeMusic => (0x030303, None, 0x212121, 0xff0033),
        Theme::Premium => (0x121215, None, 0x1c1c20, 0xfa2d48),
        Theme::DynamicBackground => (0x6b3f74, Some(0x2f5d84), 0x7f5a87, 0xffffff),
        Theme::AppleMusicRefine => (0x4a2030, Some(0x23264a), 0x5c3444, 0xfa2d48),
        Theme::GlassyBlur => (0x3e3a78, Some(0x7a4a86), 0x5a5690, 0xffffff),
        Theme::BetterYtm => (0x101418, Some(0x24424a), 0x1c2226, 0xffffff),
        Theme::Spotifont => (0x121212, Some(0x26332a), 0x212121, 0xff0033),
        Theme::Lucid => (0x181a22, Some(0x2c3050), 0x262934, 0x999bb2),
        Theme::Darky => (0x030303, None, 0x121212, 0xffffff),
    }
}

fn look_button(ui: &mut egui::Ui, choice: Theme, selected: bool, width: f32) -> egui::Response {
    use egui::Color32 as Color;
    let name = choice.words().0;
    let picture_high = (width * 0.58).round();
    let (rect, response) = ui.allocate_exact_size(vec2(width, picture_high + 32.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, name));
    theme::pointing(ui, &response);
    let rgb = |v: u32| Color::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let (page, wash, bars, lit) = look_colours(choice);
    let picture = Rect::from_min_size(rect.min, vec2(width, picture_high));
    let corners = CornerRadius::same(12);
    let painter = ui.painter();
    painter.rect_filled(picture, corners, rgb(page));
    if let Some(wash) = wash {
        // A soft cloud of the second colour toward the lower right.
        let cloud = Rect::from_min_max(
            picture.lerp_inside(vec2(0.55, 0.45)),
            picture.lerp_inside(vec2(0.95, 0.92)),
        );
        painter
            .with_clip_rect(picture.shrink(1.0).intersect(ui.clip_rect()))
            .add(
                egui::epaint::RectShape::filled(cloud, CornerRadius::same(20), rgb(wash))
                    .with_blur_width(width * 0.35),
            );
    }
    let (w, h) = (picture.width(), picture.height());
    let bar = |x: f32, y: f32, across: f32, down: f32, round: u8, color: Color| {
        painter.rect_filled(
            Rect::from_min_size(picture.min + vec2(x * w, y * h), vec2(across * w, down * h)),
            CornerRadius::same(round),
            color,
        );
    };
    // The menu's entries, the first lit; the page's title and covers; the
    // player bar.
    let faint = Color::from_white_alpha(70);
    for line in 0..4 {
        let color = if line == 0 { Color::WHITE } else { faint };
        bar(0.06, 0.14 + 0.12 * line as f32, 0.13, 0.035, 2, color);
    }
    bar(0.29, 0.12, 0.26, 0.07, 3, Color::WHITE);
    for cover in 0..3 {
        let x = 0.29 + 0.22 * cover as f32;
        bar(x, 0.28, 0.19, 0.19 * w / h, 5, Color::from_white_alpha(90));
        bar(x, 0.28 + 0.19 * w / h + 0.05, 0.12, 0.03, 1, faint);
    }
    painter.rect_filled(
        Rect::from_min_max(
            pos2(picture.left(), picture.bottom() - 0.17 * h),
            picture.max,
        ),
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 12,
            se: 12,
        },
        rgb(bars),
    );
    bar(0.0, 0.825, 0.38, 0.018, 0, rgb(lit));
    bar(0.45, 0.9, 0.2, 0.03, 1, Color::WHITE);
    // Its edge: a hairline, more under the pointer, white once worn.
    let hover = theme::lit(ui, &response);
    let edge = if selected {
        Stroke::new(2.0, PALETTE.text)
    } else {
        Stroke::new(1.0, Color::from_white_alpha((26.0 + 77.0 * hover) as u8))
    };
    painter.rect_stroke(picture, corners, edge, egui::StrokeKind::Inside);
    if selected {
        let tick = picture.right_top() + vec2(-18.0, 18.0);
        painter.circle_filled(tick, 10.0, PALETTE.text);
        let spot = Rect::from_center_size(tick, Vec2::splat(14.0));
        theme::paint_icon(ui, Icon::Check, spot, 14.0, PALETTE.ink);
    }
    if response.has_focus() {
        theme::focus_ring(ui, picture.expand(3.0), CornerRadius::same(14));
    }
    let color = if selected {
        PALETTE.text
    } else {
        PALETTE.secondary
    };
    theme::paint_line(
        ui,
        pos2(rect.left() + 2.0, picture.bottom() + 9.0),
        name,
        theme::medium(LOOK_NAME),
        color,
        width - 4.0,
    );
    response
}

/// How big a look's name is.
const LOOK_NAME: f32 = 14.0;

/// Where problems are noted, beside the button that opens its folder.
const LOG_WORDS: &str = "Problems are noted in ytfast.log, free of passwords.";
/// What playing songs instead of videos does.
const SONGS_FIRST_ABOUT: &str = "Plays the song itself where a list or a mix has its video.";
/// What keeping the songs put in the queue by hand does.
const KEEP_QUEUE_ABOUT: &str = "Songs you added yourself stay, and play after the one you pick.";
/// What Radar learns from, beside its Forget button.
const RADAR_ABOUT: &str = "Radar learns from what you play on all your devices.";
/// What the Discord status does.
const DISCORD_ABOUT: &str = "Your Discord profile shows the song playing, while Discord is open.";
/// What the crossfade does.
const CROSSFADE_ABOUT: &str = "Songs fade into each other, except within an album.";
/// What the equalizer does.
const EQUALIZER_ABOUT: &str = "Boost or cut bass, voices and treble. It never distorts.";
/// The room at the crossfade row's right: its slider, and its seconds.
const CROSSFADE_ROOM: f32 = 230.0;

/// The crossfade: its title and what it does, and at the right how long
/// it lasts (Off, or seconds) and its slider, 0 to 12 seconds.
fn crossfade(app: &App, ui: &mut egui::Ui) {
    let seconds = app.settings.crossfade.min(MOST_CROSSFADE);
    let room = CROSSFADE_ROOM;
    row(
        ui,
        "Crossfade",
        CROSSFADE_ABOUT,
        room,
        Sense::hover(),
        |ui| {
            let (spot, _) = ui.allocate_exact_size(vec2(160.0, 28.0), Sense::hover());
            let range = 0.0..=f32::from(MOST_CROSSFADE);
            let id = ui.id().with("crossfade");
            if let Some(to) = slider(ui, spot, id, f32::from(seconds), range, 1.0, "Crossfade") {
                app.act(Action::SetCrossfade(to.round() as u8));
            }
            let words = if seconds == 0 {
                "Off".to_string()
            } else {
                format!("{seconds} s")
            };
            // As wide whatever it says, so the slider never moves.
            let (spot, _) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::hover());
            ui.painter().text(
                pos2(spot.right() - 8.0, spot.center().y),
                egui::Align2::RIGHT_CENTER,
                words,
                theme::regular(14.0),
                PALETTE.secondary,
            );
        },
    );
}

/// The equalizer, once on: its presets, and its ten bands as sliders
/// standing side by side, each from -12 to +12 dB, its value above it and
/// its frequency under it.
fn equalizer(app: &App, ui: &mut egui::Ui) {
    let settings = app.settings.equalizer;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(PAD as i8, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(36.0);
                text(ui, "Preset");
                ui.add_space(8.0);
                let chosen = settings.preset().map(|preset| preset.name);
                let button = theme::pill_button(ui, chosen.unwrap_or("Custom"), false);
                theme::menu_popup(&button).show(|ui| {
                    theme::menu(ui);
                    egui::ScrollArea::vertical()
                        .max_height(48.0 * 7.0)
                        .show(ui, |ui| {
                            for preset in PRESETS {
                                let picked = chosen == Some(preset.name);
                                if theme::menu_choice(ui, picked, preset.name).clicked() {
                                    app.act(Action::SetEqualizer(Equalizer {
                                        on: true,
                                        bands_db: preset.bands_db,
                                    }));
                                    ui.close();
                                }
                            }
                        });
                });
            });
            ui.add_space(12.0);
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 176.0), Sense::hover());
            let column = area.width() / BANDS.len() as f32;
            for (band, hz) in BANDS.iter().enumerate() {
                let left = area.left() + column * band as f32;
                let gain = settings.bands_db[band];
                let painter = ui.painter();
                let centre = left + column / 2.0;
                painter.text(
                    pos2(centre, area.top() + 8.0),
                    egui::Align2::CENTER_CENTER,
                    decibels(gain),
                    theme::regular(13.0),
                    PALETTE.secondary,
                );
                painter.text(
                    pos2(centre, area.bottom() - 8.0),
                    egui::Align2::CENTER_CENTER,
                    frequency(*hz),
                    theme::regular(13.0),
                    PALETTE.secondary,
                );
                let spot = Rect::from_min_max(
                    pos2(centre - 14.0, area.top() + 22.0),
                    pos2(centre + 14.0, area.bottom() - 22.0),
                );
                let id = ui.id().with(("band", band));
                let name = band_name(*hz);
                if let Some(to) = slider(ui, spot, id, gain, -RANGE_DB..=RANGE_DB, 1.0, &name) {
                    let mut changed = settings;
                    changed.bands_db[band] = to;
                    app.act(Action::SetEqualizer(changed));
                }
            }
        });
}

/// A band's gain as it shows: "0", "+3", "−6".
fn decibels(gain: f32) -> String {
    let rounded = gain.round() as i32;
    match rounded {
        0 => "0".to_string(),
        n if n > 0 => format!("+{n}"),
        n => format!("\u{2212}{}", -n),
    }
}

/// A band's frequency as it shows under its slider: "60", "1k".
fn frequency(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{}k", (hz / 1000.0).round())
    } else {
        format!("{hz:.0}")
    }
}

/// A band's slider's name, for screen readers: "60 Hz", "1 kHz".
fn band_name(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{} kHz", (hz / 1000.0).round())
    } else {
        format!("{hz:.0} Hz")
    }
}

/// A slider in `spot`, standing when taller than wide: a rail 4 thick,
/// lit from its start (or, for a range around 0, from 0) to the value,
/// and a knob 14 across. Dragged or clicked, or moved by `step` with the
/// arrow keys once it has the keyboard. Named `name` for screen readers.
/// The new value, when it changed.
fn slider(
    ui: &mut egui::Ui,
    spot: Rect,
    id: egui::Id,
    value: f32,
    range: RangeInclusive<f32>,
    step: f32,
    name: &str,
) -> Option<f32> {
    let standing = spot.height() > spot.width();
    let (low, high) = (*range.start(), *range.end());
    let mut response = ui.interact(spot, id, Sense::click_and_drag());
    theme::pointing(ui, &response);
    let knob = 7.0;
    let rail = if standing {
        Rect::from_center_size(spot.center(), vec2(4.0, spot.height() - 2.0 * knob))
    } else {
        Rect::from_center_size(spot.center(), vec2(spot.width() - 2.0 * knob, 4.0))
    };
    // Where along the rail a value is, from its start (0) to its end (1).
    let along = |v: f32| ((v - low) / (high - low)).clamp(0.0, 1.0);
    let place = |t: f32| {
        if standing {
            pos2(rail.center().x, rail.bottom() - rail.height() * t)
        } else {
            pos2(rail.left() + rail.width() * t, rail.center().y)
        }
    };
    // Only what the pointer or the keys asked for moves it (in steps): a
    // value between steps (a preset's) stays as it is.
    let mut wanted = None;
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.is_pointer_button_down_on() || response.clicked())
    {
        let t = if standing {
            (rail.bottom() - pointer.y) / rail.height()
        } else {
            (pointer.x - rail.left()) / rail.width()
        };
        wanted = Some(low + t.clamp(0.0, 1.0) * (high - low));
    }
    if response.has_focus() {
        // The arrow keys move it, not the keyboard to another control.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (up, down) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowLeft),
            )
        });
        let at = (value / step).round() * step;
        if up {
            wanted = Some(at + step);
        }
        if down {
            wanted = Some(at - step);
        }
    }
    let wanted = wanted.map(|w| ((w / step).round() * step).clamp(low, high));
    let shown = wanted.unwrap_or(value);
    response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(shown), name));
    if ui.is_rect_visible(spot) {
        let painter = ui.painter();
        painter.rect_filled(rail, egui::CornerRadius::same(2), PALETTE.quiet);
        let from = place(along(if low < 0.0 && high > 0.0 { 0.0 } else { low }));
        let to = place(along(shown));
        painter.rect_filled(
            Rect::from_two_pos(from, to).expand2(if standing {
                vec2(2.0, 0.0)
            } else {
                vec2(0.0, 2.0)
            }),
            egui::CornerRadius::same(2),
            PALETTE.text,
        );
        painter.circle_filled(to, knob, PALETTE.text);
        if response.has_focus() {
            painter.circle_stroke(to, knob + 3.0, egui::Stroke::new(1.0, PALETTE.text));
        }
    }
    match wanted {
        Some(wanted) if wanted != value => {
            response.mark_changed();
            Some(wanted)
        }
        _ => None,
    }
}

/// What "Keep playing when closed" says, on Windows (its icon by the
/// clock) and on a Mac (in the menu bar).
const KEEP_RUNNING_ABOUT: [&str; 2] = [
    "Closing the window leaves the music on; the icon by the clock reopens it.",
    "Closing the window leaves the music on; the menu bar icon reopens it.",
];

/// What "Start with the computer" says, on Windows and on a Mac.
const OPEN_AT_LOGIN_ABOUT: [&str; 2] = [
    "YTFast opens by the clock when you sign in, without its window.",
    "YTFast opens in the menu bar when you log in, without its window.",
];

/// What "Download updates automatically" says, on Windows and on a Mac
/// (where only a copy in Applications installs its updates). A version
/// downloaded goes in when YTFast quits, or at once by "Restart to update".
const UPDATES_ABOUT: [&str; 2] = [
    "New versions download in the background and install when YTFast quits.",
    "New versions download in the background, to a copy in Applications.",
];

/// The updates switch, what the updater is doing, and the button that
/// fits it: look now, install the version found, or restart to install
/// the one downloaded.
fn updates(app: &App, ui: &mut egui::Ui) {
    use crate::update::State;
    switch(
        app,
        ui,
        "Download updates automatically",
        UPDATES_ABOUT[usize::from(cfg!(target_os = "macos"))],
        app.settings.auto_update,
        Setting::AutoUpdate,
    );
    let Some(updates) = &app.updates else {
        return;
    };
    let current = env!("CARGO_PKG_VERSION");
    let check = Some(("Check for updates", false, Action::CheckForUpdates));
    let (words, offer) = match updates.state() {
        State::Idle => (format!("This is YTFast {current}."), check),
        State::Checking => ("Looking for a new version...".to_string(), None),
        State::UpToDate => (format!("YTFast {current} is the newest version."), check),
        State::Available {
            version,
            note: Some(note),
        } => (format!("YTFast {version} is out. {note}"), None),
        State::Available {
            version,
            note: None,
        } => (
            format!("YTFast {version} is out."),
            Some(("Install it", true, Action::InstallUpdate)),
        ),
        State::Downloading {
            version,
            received,
            total,
        } => {
            let percent = received.saturating_mul(100).checked_div(total).unwrap_or(0);
            (format!("Downloading YTFast {version}... {percent}%"), None)
        }
        State::Ready { version } => (
            format!("YTFast {version} is ready to install."),
            Some(("Restart to update", true, Action::RestartToUpdate)),
        ),
        State::Restarting => ("Restarting...".to_string(), None),
        State::Failed(message) => (message, check),
    };
    match offer {
        Some((label, primary, action)) => {
            button(ui, "YTFast", &words, label, primary, || app.act(action));
        }
        None => {
            row(ui, "YTFast", &words, 0.0, Sense::hover(), |_| {});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The looks fill the column, and each one's name fits under its
    /// picture.
    #[test]
    fn every_looks_name_fits_under_its_picture() {
        for available in [400., 479., 480., 679., 680., 760.] {
            let (columns, width) = look_columns(available);
            let used = columns as f32 * width + LOOK_GAP * (columns - 1) as f32;
            assert!((available - used).abs() < 0.01);
            for choice in Theme::OFFERED {
                for inter in [false, true] {
                    let name = choice.words().0;
                    assert_eq!(lines(name, LOOK_NAME, width - 4., inter, 1.5), 1, "{name}");
                }
            }
        }
    }

    /// How many lines words take, `size` big in `width`, in Roboto or in
    /// Dynamic Background's Inter, on a screen of `pixels_per_point`.
    fn lines(text: &str, size: f32, width: f32, inter: bool, pixels_per_point: f32) -> usize {
        let ctx = egui::Context::default();
        let mut fonts = theme::install(&ctx);
        fonts.set_face(if inter {
            theme::Face::Inter
        } else {
            theme::Face::Roboto
        });
        ctx.set_pixels_per_point(pixels_per_point);
        let mut count = 0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            count = ui
                .fonts_mut(|f| {
                    f.layout(
                        text.to_string(),
                        theme::regular(size),
                        PALETTE.secondary,
                        width,
                    )
                })
                .rows
                .len();
        });
        output.textures_delta.clear();
        count
    }

    /// Settings' words take one line in Dynamic Background's font as in
    /// Roboto, the updates' on Windows and on a Mac (whose words differ),
    /// at the owner's screens' scales: so choosing that look moves no
    /// setting (on the Mac the updates' once took a line more).
    #[test]
    fn settings_words_take_one_line_in_every_look() {
        // A switch's explanation: 13, in the 570 the column leaves it.
        let explanations = UPDATES_ABOUT
            .iter()
            .chain(&KEEP_RUNNING_ABOUT)
            .chain(&OPEN_AT_LOGIN_ABOUT)
            .chain([&EQUALIZER_ABOUT, &DISCORD_ABOUT])
            .chain([&SONGS_FIRST_ABOUT, &KEEP_QUEUE_ABOUT])
            .map(|text| (*text, 13.0, 570.0));
        // Words beside a button: 14; the crossfade's, beside its slider.
        let beside = [
            (LOG_WORDS, 13.0, 500.0),
            (RADAR_ABOUT, 13.0, 500.0),
            (
                CROSSFADE_ABOUT,
                13.0,
                MOST_WIDE - 2.0 * PAD - CROSSFADE_ROOM,
            ),
        ];
        for (text, size, width) in explanations.chain(beside) {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                for inter in [false, true] {
                    assert_eq!(lines(text, size, width, inter, scale), 1, "{scale}: {text}");
                }
            }
        }
    }
}
