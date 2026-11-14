//! The dock: the player bar as a capsule that floats over the window's
//! foot, in the looks that have one (Premium, Dynamic Background, Apple
//! Music Refine, Glassy Blur) while Settings' "Floating player bar" is on.
//!
//! The owner's word, 14 November 2026: a look may give "the current
//! playing bar" a shape of its own, "more like Apple's bottom task bar,
//! which has some animation. When you click on it, it expands into a
//! full-sized task bar". So this one part is the exception to the looks'
//! one layout: every page, the menu and the top bar stay where YouTube
//! Music's look has them, and the bar's strip keeps its height
//! (`theme::PLAYER_BAR_HEIGHT`), so nothing above it moves.
//!
//! It is one capsule, centred under the page's content (the page keeps
//! the room of a scroll bar at its right, so that is 6 left of the page's
//! own middle): the dock and what is above it stand on one middle line.
//! Wide, it holds everything the bar holds: the song at its left,
//! previous, play and next in its middle, the time after them, and volume,
//! repeat, shuffle and the player page's arrow at its right; the song's
//! line runs along its foot. While the page is scrolled down it makes
//! room: it narrows round its middle to the cover, the three buttons and
//! the arrow, on a spring, and what else it held fades out. It comes back
//! when the page is scrolled up again or the pointer comes near, so a
//! click always finds it wide. Play stays where it is all the while (the
//! capsule's middle), so the button under the pointer never moves away
//! from it.
//!
//! Its queue button opens Up next in a panel that rises out of the dock's
//! end ([`queue`]), so the songs to come are one click away without the
//! player page.

use egui::{
    Align2, Color32, CornerRadius, Frame, Rect, Sense, Stroke, UiBuilder, Vec2, pos2, vec2,
};

use crate::app::{Action, App, Auth, PlayState};
use crate::motion::{self, Spring};
use crate::queue::Entry;
use crate::theme::{self, Icon, PALETTE};
use crate::views::player_bar::Slider;
use crate::views::{player_bar, widgets};

/// The capsule's height in the bar's strip, and how far it keeps from the
/// page's sides; it is never wider than `WIDEST`.
const HEIGHT: f32 = 56.0;
const SIDE: f32 = 24.0;
const WIDEST: f32 = 1120.0;

/// Its width while it makes room: the cover (8 in, 40), previous, play and
/// next round its middle (72 either side of it), and the arrow (36, 8 in),
/// 16 between each.
const SMALL: f32 = 272.0;

/// How far the page must be scrolled down, in one go, before the dock
/// makes room, and how far back up before it returns.
const DOWN: f32 = 72.0;
const UP: f32 = 24.0;

/// How near the dock's strip the pointer brings it back (above the strip).
const NEAR: f32 = 28.0;

/// Whether the look worn has a dock.
pub fn has_one() -> bool {
    theme::premium() || theme::dynamic() || theme::apple_refine()
}

/// Whether the player bar is drawn as the dock.
pub fn worn(app: &App) -> bool {
    app.settings.floating_bar && has_one()
}

/// Where the dock's parts are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Places {
    pub capsule: Rect,
    /// The song's small cover (a square; a video's still is wider).
    pub cover: Rect,
    /// What `player_bar::transport` is handed: previous, play and next
    /// stand 8, 60 and 120 from its left, so play is on the capsule's
    /// middle.
    pub transport: Rect,
    /// The player page's arrow.
    pub arrow: Rect,
    /// The queue's button, 8 before the arrow (the wide dock's alone).
    pub queue: Rect,
    /// How much of what only the wide dock holds is seen: all of it wide,
    /// none from halfway to small.
    pub extras: f32,
}

/// The dock in the bar's `strip`, right of the menu (`guide` wide), `small`
/// of the way from wide (0) to making room (1).
pub(super) fn places(strip: Rect, guide: f32, small: f32) -> Places {
    // The page's content is centred in the page less the room of a
    // scroll bar at its right (`theme::Grid`): the dock stands on that
    // middle line, with the content.
    let page = Rect::from_min_max(
        pos2(strip.left() + guide, strip.top()),
        pos2(strip.right() - theme::SCROLL_BAR, strip.bottom()),
    );
    let wide = (page.width() - 2.0 * SIDE).clamp(SMALL, WIDEST);
    let width = motion::mix(wide, SMALL, small);
    let capsule =
        Rect::from_center_size(pos2(page.center().x, strip.center().y), vec2(width, HEIGHT));
    let y = capsule.center().y;
    let arrow = Rect::from_min_size(
        pos2(capsule.right() - 8.0 - 36.0, y - 18.0),
        Vec2::splat(36.0),
    );
    Places {
        capsule,
        cover: Rect::from_min_size(pos2(capsule.left() + 8.0, y - 20.0), Vec2::splat(40.0)),
        transport: Rect::from_min_max(pos2(capsule.center().x - 80.0, capsule.top()), capsule.max),
        arrow,
        queue: arrow.translate(vec2(-(36.0 + 8.0), 0.0)),
        extras: (1.0 - 2.0 * small).clamp(0.0, 1.0),
    }
}

/// What the dock knows from one frame to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Room {
    /// How far the page was scrolled when it was last looked at.
    offset: f32,
    /// How far it has been scrolled one way since it last turned (down
    /// counts up).
    run: f32,
    /// The page was scrolled down far enough: the dock makes room.
    pub small: bool,
}

impl Room {
    /// Takes in how far the page is scrolled now (`None`: it is at its
    /// top, or is a page that does not scroll, or the player page is over
    /// it). Scrolled [`DOWN`] in one go, the dock makes room; scrolled
    /// [`UP`] back, or at the top, it returns.
    pub(super) fn scrolled(&mut self, offset: Option<f32>) {
        let Some(offset) = offset else {
            *self = Self::default();
            return;
        };
        let moved = offset - self.offset;
        self.offset = offset;
        if moved == 0.0 {
            return;
        }
        if (moved > 0.0) != (self.run > 0.0) {
            self.run = 0.0;
        }
        self.run += moved;
        if self.run >= DOWN {
            self.small = true;
        } else if self.run <= -UP {
            self.small = false;
        }
    }
}

/// How far the dock has gone from wide (0) to making room (1), now.
fn smallness(app: &App, ui: &egui::Ui, strip: Rect, guide: f32) -> f32 {
    let id = egui::Id::new("dock-room");
    let mut room: Room = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let scrolled = app.page_scrolled.get() && !app.now_playing && !app.fullscreen;
    room.scrolled(scrolled.then(|| app.page_offset.get()));
    ui.data_mut(|data| data.insert_temp(id, room));
    // The pointer near it, a menu of its own open, its queue's panel
    // open, or something of it held: it stays wide.
    let near = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|at| at.y >= strip.top() - NEAR && at.x >= strip.left() + guide);
    let busy =
        app.queue_panel || egui::Popup::is_any_open(ui.ctx()) || ui.ctx().dragged_id().is_some();
    let was: bool = ui
        .data(|data| data.get_temp(id.with("was")))
        .unwrap_or(false);
    let small = if busy { was } else { room.small && !near };
    ui.data_mut(|data| data.insert_temp(id.with("was"), small));
    motion::toward(ui.ctx(), id.with("small"), small, Spring::SMOOTH)
}

pub fn show(app: &App, ui: &mut egui::Ui) {
    egui::Panel::bottom("player-bar")
        .exact_size(theme::PLAYER_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new())
        .show(ui, |ui| {
            let strip = ui.max_rect();
            let guide = guide_beside(app);
            under(app, ui, strip, guide);
            let Some(entry) = &app.playback.entry else {
                return;
            };
            let places = places(strip, guide, smallness(app, ui, strip, guide));
            capsule(ui, strip, places.capsule);

            // A click on the dock's empty parts opens (or closes) the
            // player page; the buttons, drawn after, take their own. A
            // right-click opens the playing song's menu.
            let open = ui.interact(places.capsule, ui.id().with("open-player"), Sense::click());
            if open.clicked() {
                app.act(Action::ToggleNowPlaying);
            }
            theme::context_menu(&open)
                .show(|ui| widgets::song_menu(app, ui, &entry.track, widgets::Place::Playing));

            let track = &entry.track;
            let y = places.capsule.center().y;
            let thumb = track.thumbnail.as_ref();
            let art = Rect::from_min_size(
                places.cover.min,
                vec2(player_bar::art_width(thumb, 40.0), 40.0),
            );
            let corners = cover_corners();
            widgets::cover_with(app, ui, art, thumb, CornerRadius::same(corners));
            // The player page's cover sets out from here as the page opens.
            app.bar_art
                .set(Some((widgets::shape_in(art, thumb), corners)));

            let after = player_bar::transport(app, ui, places.transport);
            player_bar::page_arrow(app, ui, places.arrow);

            // What only the wide dock holds, fading as it narrows (and
            // gone, with its buttons, from a third of the way).
            if places.extras > 0.3 {
                let mut extras = ui.new_child(UiBuilder::new().max_rect(places.capsule));
                extras.set_clip_rect(places.capsule.intersect(ui.clip_rect()));
                extras.set_opacity(places.extras);
                let words_end = places.transport.left() + 8.0 - 16.0;
                song(app, &mut extras, entry, art.right() + 12.0, words_end, y);
                queue_button(app, &mut extras, places.queue);
                // Shuffle, 12 before the queue's button.
                let shuffle = places.queue.translate(vec2(-(36.0 + 12.0), 0.0));
                match right_of_play(self::places(strip, guide, 0.0)) {
                    Right::TimeAndButtons => {
                        // The time and the volume's slider share one place:
                        // the time gives way while the slider shows.
                        let slider = player_bar::slider_shown(&extras);
                        if slider < 1.0 {
                            let mut time =
                                extras.new_child(UiBuilder::new().max_rect(places.capsule));
                            time.set_clip_rect(extras.clip_rect());
                            time.multiply_opacity(1.0 - slider);
                            player_bar::times(app, &mut time, after, y);
                        }
                        player_bar::controls(app, &mut extras, shuffle, Slider::Shared);
                    }
                    Right::Buttons => {
                        player_bar::controls(app, &mut extras, shuffle, Slider::Beside);
                    }
                    Right::Fewer => fewer(app, &mut extras, shuffle),
                }
            }

            // The song's line, along the capsule's foot between its round
            // ends; it takes the pointer only just above it, clear of the
            // buttons.
            let round = HEIGHT / 2.0;
            player_bar::progress_on(
                app,
                ui,
                player_bar::Line {
                    left: places.capsule.left() + round,
                    right: places.capsule.right() - round,
                    centre: places.capsule.bottom() - 1.5,
                    above: 4.0,
                    below: 7.0,
                    over: places.capsule,
                },
            );
        });
}

/// How wide the menu is beside the dock: there is none in full screen,
/// nor before signing in.
fn guide_beside(app: &App) -> f32 {
    if app.fullscreen || !matches!(app.auth, Auth::SignedIn { .. }) {
        0.0
    } else {
        super::sidebar::width(app)
    }
}

/// The dock's middle line in `window`: the middle of the page's content,
/// right of the menu. What floats over the dock (the bar for ticked
/// songs) stands on it too, so that the two are one over the other.
pub(super) fn middle(app: &App, window: Rect) -> f32 {
    let strip = Rect::from_min_max(
        pos2(window.left(), window.bottom() - theme::PLAYER_BAR_HEIGHT),
        window.max,
    );
    places(strip, guide_beside(app), 0.0).capsule.center().x
}

/// What the wide dock holds right of previous, play and next, before the
/// queue's button and the arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Right {
    /// The time, and volume, repeat and shuffle. The volume's slider
    /// shows in the time's place while the pointer is on the volume
    /// ([`Slider::Shared`]): with room kept for both, the time went from
    /// a window 1280 wide once the queue's button came.
    TimeAndButtons,
    /// The three buttons without the time, the slider in its own room:
    /// the dock is too narrow for the time.
    Buttons,
    /// A "…" button that opens the three in a capsule over the dock: too
    /// narrow for them too.
    Fewer,
}

/// The room kept for the time after the three buttons ("0:00 / 4:38", and
/// an hour's more digits).
const TIME_ROOM: f32 = 110.0;

/// What the dock holds at its right, told by its wide size alone (`wide`:
/// its places when wide): never by how wide the time's words are just
/// now, nor by how far the dock has narrowed, or the buttons would come
/// and go as a digit changes or as the dock changes size.
fn right_of_play(wide: Places) -> Right {
    // After next (and its margin): where the time starts.
    let after = wide.transport.left() + 120.0 + 36.0 + 12.0;
    // The volume's button: before repeat, shuffle and the queue's button
    // (36 each, 12 apart).
    let volume = wide.queue.left() - 3.0 * (12.0 + 36.0);
    if volume - 12.0 >= after + TIME_ROOM {
        Right::TimeAndButtons
    } else if volume - (4.0 + 100.0) >= after {
        // The slider's own room (100, 4 before the button).
        Right::Buttons
    } else {
        Right::Fewer
    }
}

/// The queue's button, before the arrow: it opens Up next in a panel over
/// the dock ([`queue`]), and closes it. White while the panel is open.
fn queue_button(app: &App, ui: &mut egui::Ui, rect: Rect) {
    let open = app.queue_panel;
    let (name, color) = if open {
        ("Close the queue", PALETTE.text)
    } else {
        ("Open the queue", PALETTE.quiet)
    };
    if player_bar::bar_button(ui, rect, Icon::Queue, 24.0, 36.0, color, name).clicked() {
        app.act(Action::QueuePanel(!open));
    }
}

/// The queue's panel is at most this wide and this high, with these
/// corners; it starts this far under its place as it rises.
const QUEUE_WIDTH: f32 = 420.0;
const QUEUE_HEIGHT: f32 = 560.0;
const QUEUE_CORNERS: u8 = 20;
const QUEUE_RISE: f32 = 28.0;

/// Where the queue's panel stands in `window`, over the wide dock's
/// `capsule`: its right end on the capsule's, [`OVER_GAP`] over it and
/// under the top bar.
fn queue_place(window: Rect, capsule: Rect) -> Rect {
    let bottom = capsule.top() - OVER_GAP;
    let ceiling = window.top() + theme::TOP_BAR_HEIGHT + OVER_GAP;
    let height = QUEUE_HEIGHT.min(bottom - ceiling).max(0.0);
    let width = QUEUE_WIDTH.min(capsule.width());
    Rect::from_min_max(
        pos2(capsule.right() - width, bottom - height),
        pos2(capsule.right(), bottom),
    )
}

/// Whether the queue's panel can show: over a dock that shows, with no
/// player page over the window (that page has Up next itself).
fn queue_can_show(app: &App) -> bool {
    worn(app)
        && app.playback.entry.is_some()
        && !app.now_playing
        && !app.fullscreen
        && matches!(app.auth, Auth::SignedIn { .. })
}

/// The queue's panel: Up next as the player page lists it (what it plays
/// from, a radio's chips, every song, moved by dragging its row, and the
/// Autoplay switch: `queue_panel::list`), in a panel that rises out of the
/// dock's end. The dock's queue button opens and closes it. So does a
/// press on the page, the menu or the top bar (not one on the dock: its
/// buttons are part of listening to a queue), Escape (`App::shortcuts`),
/// and the player page opening. It rises on a spring from behind the
/// dock, and is drawn again only while it moves.
pub fn queue(app: &App, ui: &egui::Ui) {
    let can = queue_can_show(app);
    if app.queue_panel && !can {
        app.act(Action::QueuePanel(false));
    }
    let open = app.queue_panel && can;
    let id = egui::Id::new("dock-queue");
    let shown = if motion::on() {
        motion::toward(ui.ctx(), id.with("shown"), open, Spring::SMOOTH)
    } else if open {
        1.0
    } else {
        0.0
    };
    if shown <= 0.01 {
        return;
    }
    let window = ui.ctx().content_rect();
    let strip = Rect::from_min_max(
        pos2(window.left(), window.bottom() - theme::PLAYER_BAR_HEIGHT),
        window.max,
    );
    let dock = places(strip, guide_beside(app), 0.0);
    let place = queue_place(window, dock.capsule);
    // It rises: from a little under its place, clearer as it comes.
    let lifted = place.translate(vec2(0.0, QUEUE_RISE * (1.0 - shown)));
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(lifted.min)
        .constrain(false)
        .fade_in(false)
        .interactable(open)
        .show(ui.ctx(), |ui| {
            // From behind the dock: nothing of it shows under its place.
            ui.set_clip_rect(Rect::from_min_max(
                window.min,
                pos2(window.right(), place.bottom() + 1.0),
            ));
            ui.set_opacity(shown.clamp(0.0, 1.0));
            let (rect, _) = ui.allocate_exact_size(lifted.size(), Sense::click());
            pane_over(ui.painter(), rect, CornerRadius::same(QUEUE_CORNERS));
            ui.painter().text(
                pos2(rect.left() + 20.0, rect.top() + 24.0),
                Align2::LEFT_CENTER,
                "Up next",
                theme::medium(16.0),
                PALETTE.text,
            );
            // The list, clear of the panel's round corners.
            let body = Rect::from_min_max(
                pos2(rect.left() + 12.0, rect.top() + 40.0),
                pos2(rect.right() - 12.0, rect.bottom() - 6.0),
            );
            let mut list = ui.new_child(UiBuilder::new().max_rect(body));
            list.set_clip_rect(body.intersect(ui.clip_rect()));
            super::queue_panel::list(app, &mut list);
        });
    // A press elsewhere closes it. Not one on the dock, nor one in a menu
    // its rows opened, nor the end of a row's drag.
    if open {
        let pressed = ui.input(|i| {
            i.pointer
                .any_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        if let Some(at) = pressed
            && !place.contains(at)
            && !dock.capsule.expand(4.0).contains(at)
            && !egui::Popup::is_any_open(ui.ctx())
            && ui.ctx().dragged_id().is_none()
        {
            app.act(Action::QueuePanel(false));
        }
    }
}

/// The capsule the narrow dock's "…" button opens over the dock: the
/// volume's slider (100, 4 after it), its button, repeat and shuffle (36
/// each, 12 apart), 8 at each end; and how far over the dock it stands.
const OVER: Vec2 = vec2(
    8.0 + 100.0 + 4.0 + 36.0 + 12.0 + 36.0 + 12.0 + 36.0 + 8.0,
    48.0,
);
const OVER_GAP: f32 = 8.0;

/// The narrow dock's "…" button (YouTube Music's, for a narrow window).
/// Volume (its slider shown all the while), repeat and shuffle open in a
/// capsule of their own over the dock's end, as a part of the dock that
/// rises from it. In the dock itself they would lie over play and next,
/// which stand in its middle (in the bar across the window's foot they
/// lie over the song's words). A click elsewhere closes it; while it is
/// open the dock stays as it is (`smallness`).
fn fewer(app: &App, ui: &mut egui::Ui, button: Rect) {
    let response = ui.interact(button, ui.id().with("more-controls"), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let name = if open {
        "Close the volume, repeat and shuffle"
    } else {
        "Volume, repeat and shuffle"
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    if response.hovered() || open {
        ui.painter()
            .circle_filled(button.center(), 18.0, PALETTE.surface_hover);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // Three dots across, 4 apart.
    for dx in [-6.0, 0.0, 6.0] {
        ui.painter()
            .circle_filled(button.center() + vec2(dx, 0.0), 2.0, player_bar::soft());
    }
    // The button stands (HEIGHT - 36) / 2 inside the dock's capsule.
    egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::TOP_END)
        .gap((HEIGHT - button.height()) / 2.0 + OVER_GAP)
        .frame(Frame::new())
        .show(|ui| {
            let (rect, _) = ui.allocate_exact_size(OVER, Sense::hover());
            let round = CornerRadius::same((rect.height() / 2.0) as u8);
            pane_over(ui.painter(), rect, round);
            // Its buttons' tooltips open over it, not on it.
            theme::pane_over_bar(ui.ctx(), rect);
            let shuffle = Rect::from_min_size(
                pos2(rect.right() - 8.0 - 36.0, rect.center().y - 18.0),
                Vec2::splat(36.0),
            );
            player_bar::controls(app, ui, shuffle, Slider::Stays);
        });
}

/// A pane of the dock's own over the page (the narrow dock's capsule, the
/// queue's panel), as the look makes the dock but hiding wholly what is
/// under it (the page's words and pictures), with a shadow under it.
fn pane_over(painter: &egui::Painter, rect: Rect, corners: CornerRadius) {
    let edge = |alpha: u8| Stroke::new(1.0, Color32::from_white_alpha(alpha));
    if theme::apple_refine() {
        painter.add(PREMIUM_SHADOW.as_shape(rect, corners));
        crate::better_lyrics::apple_refine_solid(painter, rect, corners);
    } else if theme::dynamic() {
        painter.add(crate::dynamic::SHADOW.as_shape(rect, corners));
        crate::dynamic::glass(painter, rect, corners);
        painter.rect_stroke(rect, corners, edge(28), egui::StrokeKind::Inside);
    } else {
        painter.add(PREMIUM_SHADOW.as_shape(rect, corners));
        painter.rect_filled(rect, corners, Color32::from_rgb(0x20, 0x20, 0x24));
        painter.rect_stroke(rect, corners, edge(22), egui::StrokeKind::Inside);
    }
}

/// The shadow under Premium's dock, and under what rises from a dock.
const PREMIUM_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 8],
    blur: 24,
    spread: 0,
    color: Color32::from_black_alpha(120),
};

/// The song at the dock's left: its title over its artists and album, and
/// after them like, dislike and its menu where there is room for them and
/// for words too. From `from` to `to`, on the line `y`.
fn song(app: &App, ui: &mut egui::Ui, entry: &Entry, from: f32, to: f32, y: f32) {
    let track = &entry.track;
    let room = (to - from).max(0.0);
    let buttons = 8.0 + 36.0 + 2.5 + 36.0 + 8.0 + 36.0;
    let with_buttons = room >= buttons + 96.0;
    let words_room = if with_buttons { room - buttons } else { room };
    let size = theme::text_size(ui);
    let line_height = size * 1.2;
    let (line, line_color) = match &app.playback.state {
        PlayState::Preparing => ("Getting the song ready...".to_string(), PALETTE.secondary),
        PlayState::Failed(message) => (message.clone(), PALETTE.danger),
        _ => (String::new(), PALETTE.secondary),
    };
    let title = theme::fit(
        ui,
        &track.title,
        theme::medium(size),
        PALETTE.text,
        words_room,
        1,
    );
    let parts = player_bar::byline_parts(track);
    let under = if line.is_empty() {
        parts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join(" \u{2022} ")
    } else {
        line.clone()
    };
    let under_width = ui.fonts_mut(|f| {
        f.layout_no_wrap(under, theme::regular(size), line_color)
            .size()
            .x
    });
    let words = title.size().x.max(under_width).min(words_room);
    let top = y - line_height;
    ui.painter().galley(
        pos2(from, top + (line_height - title.size().y) / 2.0),
        title,
        PALETTE.text,
    );
    let under_top = top + line_height;
    if line.is_empty() {
        player_bar::byline(
            app,
            ui,
            pos2(from, under_top),
            &parts,
            words,
            size,
            PALETTE.secondary,
        );
    } else {
        let galley = theme::fit(ui, &line, theme::regular(size), line_color, words, 1);
        ui.painter().galley(
            pos2(from, under_top + (line_height - galley.size().y) / 2.0),
            galley,
            line_color,
        );
    }
    if with_buttons {
        let mut x = from + words + 8.0;
        player_bar::likes(app, ui, &mut x, y, track);
        let menu = Rect::from_min_size(pos2(x + 8.0, y - 18.0), Vec2::splat(36.0));
        let more = player_bar::bar_button(
            ui,
            menu,
            Icon::MoreVertical,
            24.0,
            36.0,
            player_bar::soft(),
            "More",
        );
        theme::menu_popup(&more)
            .show(|ui| widgets::song_menu(app, ui, track, widgets::Place::Playing));
    }
}

/// The small cover's corners, the look's.
fn cover_corners() -> u8 {
    if theme::dynamic() {
        crate::dynamic::RADIUS_ART
    } else if theme::apple_refine() {
        10
    } else {
        8
    }
}

/// What lies in the bar's strip under the dock. Apple Music Refine: the
/// menu's glass carried on to the window's foot, and the player page's
/// veil beside it, so the window stays one surface. The other looks: what
/// is behind the window. In every look the menu's right edge carries on
/// to the foot, the closed menu's too (its strip is solid, with a line at
/// its right, once the page scrolls): it ended on the bar, and would end
/// in mid-air over the dock.
fn under(app: &App, ui: &egui::Ui, strip: Rect, guide: f32) {
    if guide > 0.0 && app.settings.mini_guide {
        let shown = super::sidebar::solid(app, ui.ctx());
        if shown > 0.0 {
            let column = Rect::from_min_max(strip.min, pos2(strip.left() + guide, strip.bottom()));
            ui.painter()
                .rect_filled(column, 0.0, PALETTE.window.gamma_multiply(shown));
            ui.painter().vline(
                column.right() - 0.5,
                column.y_range(),
                Stroke::new(1.0, PALETTE.outline.gamma_multiply(shown)),
            );
        }
    }
    if !theme::apple_refine() {
        // The open menu's edge.
        if guide > 0.0 && !app.settings.mini_guide {
            let edge = if theme::glassy_blur() {
                Stroke::new(0.67, Color32::from_white_alpha(26))
            } else {
                Stroke::new(1.0, PALETTE.divider)
            };
            ui.painter().vline(
                strip.left() + guide - edge.width / 2.0,
                strip.y_range(),
                edge,
            );
        }
        return;
    }
    if guide > 0.0 && !app.settings.mini_guide {
        let column = Rect::from_min_max(strip.min, pos2(strip.left() + guide, strip.bottom()));
        crate::better_lyrics::apple_refine_guide(app, ui.painter(), column);
    }
    let beside = Rect::from_min_max(pos2(strip.left() + guide, strip.top()), strip.max);
    crate::better_lyrics::apple_refine_veil_beside(app, ui.painter(), beside);
}

/// The capsule itself, as the look makes it: a shadow under it, its fill
/// (glass in the looks on glass), and one edge of light. Its shadow may
/// lie over the page's foot, above the strip.
fn capsule(ui: &egui::Ui, strip: Rect, rect: Rect) {
    let painter = ui.painter().with_clip_rect(strip.expand2(vec2(0.0, 40.0)));
    let corners = CornerRadius::same((rect.height() / 2.0) as u8);
    let edge = |alpha: u8| Stroke::new(1.0, Color32::from_white_alpha(alpha));
    if theme::apple_refine() {
        crate::better_lyrics::APPLE_REFINE_GLASS.paint(&painter, rect);
    } else if theme::dynamic() {
        painter.add(crate::dynamic::SHADOW.as_shape(rect, corners));
        crate::dynamic::glass(&painter, rect, corners);
        painter.rect_stroke(rect, corners, edge(28), egui::StrokeKind::Inside);
    } else {
        // Premium: its bar's glass (`#202024`, nearly solid), lifted.
        painter.add(PREMIUM_SHADOW.as_shape(rect, corners));
        painter.rect_filled(
            rect,
            corners,
            Color32::from_rgba_unmultiplied(0x20, 0x20, 0x24, 242),
        );
        painter.rect_stroke(rect, corners, edge(22), egui::StrokeKind::Inside);
    }
}

/// How far above the dock's strip the page dissolves.
const FADE: f32 = 40.0;

/// The page's foot (`area` is the page's place) dissolving into what is
/// behind the window, so the dock floats over nothing that is cut off. In
/// the looks on glass, the background's own pixels over the page's words
/// and pictures; in Premium, its window's colour.
pub(super) fn fade_above(ui: &egui::Ui, area: Rect) {
    let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - FADE), area.max);
    if theme::premium() {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(foot.left_top(), Color32::TRANSPARENT);
        mesh.colored_vertex(foot.right_top(), Color32::TRANSPARENT);
        mesh.colored_vertex(foot.right_bottom(), PALETTE.window);
        mesh.colored_vertex(foot.left_bottom(), PALETTE.window);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    } else {
        let clear = |_: egui::Pos2| 0.0;
        crate::dynamic::fade(ui.painter(), foot, true, 1.0, &clear);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip() -> Rect {
        Rect::from_min_max(pos2(0.0, 748.0), pos2(1280.0, 820.0))
    }

    /// The dock is centred under the page (right of the menu), inside the
    /// bar's strip, and its play button is on its middle whether it is
    /// wide or makes room: the button under the pointer never moves away
    /// as the dock changes.
    #[test]
    fn play_stays_on_the_docks_middle() {
        for guide in [240.0, 72.0, 0.0] {
            // The content's middle line: the page's, less half a scroll
            // bar's room.
            let middle = (guide + 1280.0 - theme::SCROLL_BAR) / 2.0;
            let mut widths = Vec::new();
            for step in 0..=10 {
                let small = step as f32 / 10.0;
                let p = places(strip(), guide, small);
                assert!((p.capsule.center().x - middle).abs() < 0.01, "centred");
                assert!(strip().contains_rect(p.capsule), "inside the strip");
                assert_eq!(p.capsule.height(), HEIGHT);
                // Play: a 40 spot 60 from the transport's left.
                let play = p.transport.left() + 60.0 + 20.0;
                assert!((play - middle).abs() < 0.01, "{guide} {small}: {play}");
                // The cover and the arrow keep to its ends, inside it.
                assert_eq!(p.cover.left(), p.capsule.left() + 8.0);
                assert_eq!(p.arrow.right(), p.capsule.right() - 8.0);
                assert!(p.capsule.contains_rect(p.cover) && p.capsule.contains_rect(p.arrow));
                // The queue's button stands 8 before the arrow.
                assert_eq!(p.queue.right() + 8.0, p.arrow.left());
                assert_eq!(p.queue.size(), p.arrow.size());
                widths.push(p.capsule.width());
            }
            // Wide it fills the page less its margins; it narrows evenly
            // to its small size.
            assert_eq!(
                widths[0],
                (1280.0 - theme::SCROLL_BAR - guide - 2.0 * SIDE).min(WIDEST)
            );
            assert_eq!(widths[10], SMALL);
            assert!(widths.windows(2).all(|pair| pair[1] < pair[0]));
        }
    }

    /// Making room, the dock still holds the cover, the three buttons and
    /// the arrow without one on another, evenly spaced; what else the wide
    /// dock holds is gone by then, and all there when it is wide.
    #[test]
    fn the_small_dock_holds_five_things() {
        let p = places(strip(), 240.0, 1.0);
        let previous_left = p.transport.left() + 8.0;
        let next_right = p.transport.left() + 120.0 + 36.0;
        assert_eq!(previous_left - p.cover.right(), 16.0);
        assert_eq!(p.arrow.left() - next_right, 16.0);
        assert_eq!(p.extras, 0.0);
        assert_eq!(places(strip(), 240.0, 0.0).extras, 1.0);
        assert_eq!(places(strip(), 240.0, 0.5).extras, 0.0);
        // In a window too narrow for more, the wide dock is the small one.
        let narrow = Rect::from_min_max(pos2(0.0, 500.0), pos2(300.0, 572.0));
        assert_eq!(places(narrow, 0.0, 0.0).capsule.width(), SMALL);
    }

    /// The dock makes room once the page has been scrolled down a good
    /// way in one go, and returns as soon as it is scrolled back a little,
    /// or is at its top; small movements either way change nothing.
    #[test]
    fn the_dock_makes_room_while_the_page_is_scrolled_down() {
        let mut room = Room::default();
        room.scrolled(Some(10.0));
        room.scrolled(Some(40.0));
        assert!(!room.small, "not yet");
        room.scrolled(Some(90.0));
        assert!(room.small, "scrolled {DOWN} down in one go");
        // A little back up is not enough; more is.
        room.scrolled(Some(80.0));
        assert!(room.small);
        room.scrolled(Some(60.0));
        assert!(!room.small, "scrolled {UP} back up");
        // Down again, in small steps with a step back between: the run
        // starts over each time it turns.
        room.scrolled(Some(100.0));
        room.scrolled(Some(95.0));
        room.scrolled(Some(150.0));
        assert!(!room.small);
        room.scrolled(Some(170.0));
        assert!(room.small);
        // Standing still changes nothing; the top brings it back.
        room.scrolled(Some(170.0));
        assert!(room.small);
        room.scrolled(None);
        assert_eq!(room, Room::default());
    }

    /// What the wide dock holds at its right is told by the window's width
    /// alone: the time and the three buttons from a window 1184 wide (the
    /// menu open), the buttons without the time in a little less, and the
    /// "…" button under 1148. The queue's button and the arrow are there
    /// in all three.
    #[test]
    fn the_docks_right_end_is_told_by_its_width() {
        let wide = |window: f32, guide: f32| {
            let strip = Rect::from_min_max(pos2(0.0, 748.0), pos2(window, 820.0));
            right_of_play(places(strip, guide, 0.0))
        };
        assert_eq!(wide(1707.0, 240.0), Right::TimeAndButtons);
        assert_eq!(wide(1366.0, 240.0), Right::TimeAndButtons);
        assert_eq!(wide(1280.0, 240.0), Right::TimeAndButtons);
        assert_eq!(wide(1184.0, 240.0), Right::TimeAndButtons);
        assert_eq!(wide(1160.0, 240.0), Right::Buttons);
        assert_eq!(wide(1100.0, 240.0), Right::Fewer);
        assert_eq!(wide(960.0, 240.0), Right::Fewer);
        // The menu closed leaves more room.
        assert_eq!(wide(1100.0, 72.0), Right::TimeAndButtons);
        assert_eq!(wide(1000.0, 72.0), Right::Buttons);
        assert_eq!(wide(960.0, 72.0), Right::Fewer);
        // Making room changes nothing of it: it is asked of the wide dock.
        let strip = Rect::from_min_max(pos2(0.0, 748.0), pos2(1280.0, 820.0));
        assert_eq!(right_of_play(places(strip, 240.0, 1.0)), Right::Fewer);
        // Even the narrowest dock has room for the "…" button, the queue's
        // and the arrow after next.
        let narrow = places(
            Rect::from_min_max(pos2(0.0, 528.0), pos2(960.0, 600.0)),
            240.0,
            0.0,
        );
        let after_next = narrow.transport.left() + 120.0 + 36.0;
        assert!(narrow.queue.left() - (12.0 + 36.0) >= after_next + 12.0);
    }

    /// The queue's panel stands over the dock's end: its right end on the
    /// dock's, 8 over it, under the top bar, never wider than the dock nor
    /// taller than the room there is.
    #[test]
    fn the_queues_panel_stands_over_the_docks_end() {
        for (width, height, guide) in [
            (1280.0, 820.0, 240.0),
            (1707.0, 1019.0, 240.0),
            (1280.0, 820.0, 72.0),
            (960.0, 600.0, 240.0),
        ] {
            let window = Rect::from_min_max(pos2(0.0, 0.0), pos2(width, height));
            let strip = Rect::from_min_max(pos2(0.0, height - 72.0), window.max);
            let dock = places(strip, guide, 0.0);
            let panel = queue_place(window, dock.capsule);
            assert_eq!(panel.right(), dock.capsule.right(), "{width}");
            assert_eq!(panel.bottom(), dock.capsule.top() - OVER_GAP);
            assert!(panel.top() >= theme::TOP_BAR_HEIGHT + OVER_GAP, "{width}");
            assert!(panel.left() >= guide + SIDE, "{width}: right of the menu");
            assert!(panel.width() <= QUEUE_WIDTH && panel.height() <= QUEUE_HEIGHT);
            assert!(
                panel.height() >= 360.0,
                "{width} by {height}: room for songs"
            );
            // The queue's button is under it.
            assert!(dock.queue.left() >= panel.left() && dock.queue.right() <= panel.right());
        }
        // The owner's window: the whole of it, 420 by 560.
        let window = Rect::from_min_max(pos2(0.0, 0.0), pos2(1707.0, 1019.0));
        let strip = Rect::from_min_max(pos2(0.0, 1019.0 - 72.0), window.max);
        let panel = queue_place(window, places(strip, 240.0, 0.0).capsule);
        assert_eq!(panel.size(), vec2(QUEUE_WIDTH, QUEUE_HEIGHT));
    }

    /// Only the looks that are not YouTube Music's own have a dock, and
    /// only while the switch is on.
    #[test]
    fn youtube_musics_own_look_has_no_dock() {
        use crate::theme::Theme;
        for look in Theme::ALL {
            theme::set(look);
            let has = !matches!(look, Theme::YouTubeMusic | Theme::Darky);
            assert_eq!(has_one(), has, "{look:?}");
        }
        theme::set(Theme::YouTubeMusic);
    }
}
