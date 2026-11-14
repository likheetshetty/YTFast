//! The bar across the bottom, as YouTube Music's (`ytmusic-player-bar`,
//! measured at 1280 wide): on the left previous, play and next and the
//! time; in the middle the song (its cover, title and artist, like,
//! dislike and its menu), centred; on the right the volume, repeat,
//! shuffle and the arrow that opens the player page. The progress line
//! runs along its top edge.
//!
//! Every look puts these in the same places at the same sizes; a look
//! changes what the bar is made of ([`backing`]), its colours and its
//! cover's corners.

use egui::{Align2, Color32, CornerRadius, Frame, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::app::{Action, App, LikeState, PlayState, Repeat};
use crate::backend::Route;
use crate::motion::{self, Spring};
use crate::queue::Entry;
use crate::theme::{self, Icon, PALETTE};
use crate::views::widgets;

/// The right group's width (a song: the volume slider 100, three buttons
/// of 48 with their margins, the arrow 36 and 4 after it).
const RIGHT_WIDTH: f32 = 284.0;

/// Below this window width, volume, repeat and shuffle move into a strip
/// that a "…" button opens (YouTube Music's `@media (max-width:1149px)`,
/// `ytmusic-player-expanding-menu`).
const NARROW: f32 = 1150.0;

/// The right group's width then: the "…" button 36 and 8, the arrow 36
/// and 4 after it.
const NARROW_RIGHT_WIDTH: f32 = 36.0 + 8.0 + 36.0 + 4.0 + 16.0;

/// `#f1f1f1`: like, dislike and the menu.
const SOFT: Color32 = Color32::from_rgb(0xf1, 0xf1, 0xf1);

/// Like, dislike and the menu's colour: `#f1f1f1` (Premium: its quieter
/// grey, so play stands out).
pub(super) fn soft() -> Color32 {
    if theme::premium() {
        PALETTE.secondary
    } else {
        SOFT
    }
}

pub fn show(app: &App, ui: &mut egui::Ui) {
    // The looks with a dock, when it is on: a bar that floats (`dock`).
    if super::dock::worn(app) {
        return super::dock::show(app, ui);
    }
    // Premium and Apple Music Refine: glass, what is behind showing through
    // ([`backing`]).
    let fill = if theme::premium() || theme::apple_refine() {
        Color32::TRANSPARENT
    } else if theme::darky() {
        // Darky: `rgba(20, 20, 20, 0.2)` glass over the page's black.
        // (Glassy Blur's bar is Dynamic Background's, clear.)
        Color32::from_rgb(6, 6, 6)
    } else {
        PALETTE.panel
    };
    egui::Panel::bottom("player-bar")
        .exact_size(theme::PLAYER_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(fill))
        .show(ui, |ui| {
            let bar = ui.max_rect();
            backing(app, ui, bar);
            let Some(entry) = &app.playback.entry else {
                return;
            };
            // A click on the bar's empty parts opens (or closes) the
            // player page; the buttons, drawn after, take their own.
            let open = ui.interact(bar, ui.id().with("open-player"), Sense::click());
            if open.clicked() {
                app.act(Action::ToggleNowPlaying);
            }
            // A right-click on it opens the playing song's menu where the
            // pointer is, as its menu button does (and a song's row on a
            // right-click).
            theme::context_menu(&open)
                .show(|ui| widgets::song_menu(app, ui, &entry.track, widgets::Place::Playing));

            let narrow = ui.ctx().content_rect().width() < NARROW;
            let left_end = left_group(app, ui, bar);
            let right_start = bar.right()
                - if narrow {
                    NARROW_RIGHT_WIDTH
                } else {
                    RIGHT_WIDTH
                };
            let expand = right_group(app, ui, bar, narrow);
            middle_group(app, ui, bar, left_end, right_start, entry);
            // Over the song's words, which it covers while open.
            if let Some(expand) = expand {
                expanding_menu(app, ui, bar, expand);
            }
            // Last, so it is over the bar's own things.
            progress_line(app, ui, bar);
        });
}

/// What the bar is made of, in the looks that do not fill it with one
/// colour (the bar itself is where and as large as in every look).
/// Premium: glass, `#202024` at 90% so that the song's colours behind
/// show a little, with a white@0.07 light along its top. Apple Music
/// Refine: its glass over the song's colours, the menu's glass and the
/// player page's veil carried on under it to the window's foot, so the
/// window stays one surface.
fn backing(app: &App, ui: &egui::Ui, bar: Rect) {
    if theme::premium() {
        ui.painter().rect_filled(
            bar,
            0.0,
            Color32::from_rgba_unmultiplied(0x20, 0x20, 0x24, 230),
        );
        ui.painter().hline(
            bar.x_range(),
            bar.top() + 0.5,
            egui::Stroke::new(1.0, Color32::from_white_alpha(18)),
        );
    } else if theme::apple_refine() {
        let guide = if app.fullscreen {
            0.0
        } else {
            crate::views::sidebar::width(app)
        };
        if guide > 0.0 && !app.settings.mini_guide {
            let strip = Rect::from_min_max(bar.min, pos2(bar.left() + guide, bar.bottom()));
            crate::better_lyrics::apple_refine_guide(app, ui.painter(), strip);
        }
        let beside = Rect::from_min_max(pos2(bar.left() + guide, bar.top()), bar.max);
        crate::better_lyrics::apple_refine_veil_beside(app, ui.painter(), beside);
        crate::better_lyrics::apple_refine_bar(ui.painter(), bar);
    }
}

/// A round button `size` across with its icon `icon_size` and no disc at
/// rest; white at 20% under the pointer, `disc` across.
pub(super) fn bar_button(
    ui: &mut egui::Ui,
    rect: Rect,
    icon: Icon,
    icon_size: f32,
    disc: f32,
    color: Color32,
    name: &str,
) -> egui::Response {
    bar_button_with(ui, rect, disc, color, name, |ui, color, scale| {
        theme::paint_icon(ui, icon, rect, icon_size * scale, color);
    })
}

/// [`bar_button`] whose icon `draw` paints, in the colour and at the
/// scale it is handed. Where the look moves ([`motion::on`]), the disc
/// under the pointer comes and goes instead of switching, and the icon
/// gives a little under a press: paint only, the button is where it was.
fn bar_button_with(
    ui: &mut egui::Ui,
    rect: Rect,
    disc: f32,
    color: Color32,
    name: &str,
    draw: impl FnOnce(&egui::Ui, Color32, f32),
) -> egui::Response {
    let response = ui.interact(rect, ui.id().with(("bar-button", name)), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name));
    let over = response.hovered() && ui.is_enabled();
    let (lit, scale) = if motion::on() {
        let held = response.is_pointer_button_down_on() && ui.is_enabled();
        (
            motion::toward(ui.ctx(), response.id.with("lit"), over, Spring::SNAPPY),
            1.0 - 0.12 * motion::toward(ui.ctx(), response.id.with("held"), held, Spring::SNAPPY),
        )
    } else {
        (if over { 1.0 } else { 0.0 }, 1.0)
    };
    if lit > 0.0 {
        ui.painter().circle_filled(
            rect.center(),
            disc / 2.0 * motion::mix(0.7, 1.0, lit) * scale,
            PALETTE.surface_hover.gamma_multiply(lit),
        );
    }
    theme::pointing_or_not(ui, &response, ui.is_enabled());
    let color = if ui.is_enabled() {
        color
    } else {
        PALETTE.faint
    };
    if theme::premium() && response.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            disc / 2.0,
            egui::Stroke::new(1.0, PALETTE.accent),
        );
    }
    draw(ui, color, scale);
    theme::tip(response, name)
}

/// Previous, play or pause and next ([`transport`]), then the time 8
/// after them ([`times`]). Returns where the group ends (16 after the
/// time).
fn left_group(app: &App, ui: &mut egui::Ui, bar: Rect) -> f32 {
    let x = transport(app, ui, bar);
    times(app, ui, x, bar.center().y)
}

/// Previous (36, at 8 from `bar`'s left), play or pause (a 40 spot at 60,
/// its icon 40, a 52 disc under the pointer), next (36, at 120). Returns
/// where what follows them starts (8 after next and its margin of 4).
pub(super) fn transport(app: &App, ui: &mut egui::Ui, bar: Rect) -> f32 {
    let y = bar.center().y;
    let previous = Rect::from_min_size(pos2(bar.left() + 8.0, y - 18.0), Vec2::splat(36.0));
    if bar_button(
        ui,
        previous,
        Icon::SkipBack,
        24.0,
        36.0,
        PALETTE.text,
        "Previous",
    )
    .clicked()
    {
        app.act(Action::Previous);
    }
    let spot = Rect::from_min_size(pos2(bar.left() + 60.0, y - 20.0), Vec2::splat(40.0));
    if app.playback.state == PlayState::Preparing {
        let mut inner = ui.new_child(UiBuilder::new().max_rect(spot));
        inner.put(
            Rect::from_center_size(spot.center(), Vec2::splat(16.0)),
            egui::Spinner::new().size(16.0).color(PALETTE.dim),
        );
        inner
            .interact(spot, inner.id().with("getting-ready"), Sense::hover())
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Getting the song ready")
            });
    } else {
        let playing = app.playback.state == PlayState::Playing && !app.audio_status.paused;
        let name = if playing { "Pause" } else { "Play" };
        // Play turns into Pause, and back: one shrinks and fades as the
        // other grows (at once in YouTube Music's own look).
        let paused = if playing { 1.0 } else { 0.0 };
        let turn = if motion::on() {
            motion::spring(
                ui.ctx(),
                ui.id().with("play-turns-into-pause"),
                paused,
                Spring::SNAPPY,
            )
        } else {
            paused
        };
        let pressed = bar_button_with(ui, spot, 52.0, PALETTE.text, name, |ui, color, scale| {
            if turn < 1.0 {
                let size = 40.0 * scale * motion::mix(1.0, 0.6, turn);
                theme::paint_icon(ui, Icon::Play, spot, size, color.gamma_multiply(1.0 - turn));
            }
            if turn > 0.0 {
                let size = 40.0 * scale * motion::mix(0.6, 1.0, turn);
                theme::paint_icon(ui, Icon::Pause, spot, size, color.gamma_multiply(turn));
            }
        });
        if pressed.clicked() {
            app.act(Action::TogglePause);
        }
    }
    let next = Rect::from_min_size(pos2(bar.left() + 120.0, y - 18.0), Vec2::splat(36.0));
    if bar_button(
        ui,
        next,
        Icon::SkipForward,
        24.0,
        36.0,
        PALETTE.text,
        "Next",
    )
    .clicked()
    {
        app.act(Action::Next);
    }
    next.right() + 4.0 + 8.0
}

/// "0:00 / 4:38", 12/400 #aaa, from `x` on the line `y`; after it YTFast's
/// own "Demo" and what is wrong with the sound, when there is something.
/// Returns where they end, and 16.
pub(super) fn times(app: &App, ui: &mut egui::Ui, x: f32, y: f32) -> f32 {
    let mut x = x;
    if app.shown_length() > 0.0 {
        let time = format!(
            "{} / {}",
            theme::clock(app.shown_position()),
            theme::clock(app.shown_length())
        );
        let at = ui.painter().text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            time,
            theme::regular(12.0),
            PALETTE.dim,
        );
        x = at.right();
    }
    // YTFast's own words, which YouTube Music has no place for.
    if app.demo {
        let at = ui.painter().text(
            pos2(x + 8.0, y),
            Align2::LEFT_CENTER,
            "Demo",
            theme::regular(12.0),
            PALETTE.faint,
        );
        x = at.right();
    }
    if let Some(problem) = &app.audio_status.problem {
        let galley = theme::fit(ui, problem, theme::regular(12.0), PALETTE.danger, 200.0, 1);
        let at = pos2(x + 8.0, y - galley.size().y / 2.0);
        let rect = Rect::from_min_size(at, galley.size());
        ui.painter().galley(at, galley, PALETTE.danger);
        theme::tip(
            ui.interact(rect, ui.id().with("sound-problem"), Sense::hover()),
            problem,
        );
        x = rect.right();
    }
    x + 16.0
}

/// The song: its cover 40 (r 2), 16 after it its title (14/500 white, 16
/// from a window 1364 wide) and "Artist • Album" (14/400 white@0.70, the
/// same 16, each a link), 8 after them like
/// and dislike (36 each), then the menu (36), 16 after; the group centred
/// between the left and right groups, the words as wide as they need up
/// to what is left.
fn middle_group(app: &App, ui: &mut egui::Ui, bar: Rect, from: f32, to: f32, entry: &Entry) {
    let track = &entry.track;
    let y = bar.center().y;
    // Cover 40, 16, the words, 8, like 36, 2.5, dislike 36, 16, menu 36, 16.
    let (art_size, art_gap, menu_gap) = (40.0, 16.0, 16.0);
    let art_width = art_width(track.thumbnail.as_ref(), art_size);
    let fixed = art_width + art_gap + 8.0 + 36.0 + 2.5 + 36.0 + menu_gap + 36.0 + menu_gap;
    let room = (to - from - fixed).max(0.0);
    let (line, line_color) = match &app.playback.state {
        PlayState::Preparing => ("Getting the song ready...".to_string(), PALETTE.secondary),
        PlayState::Failed(message) => (message.clone(), PALETTE.danger),
        _ => (String::new(), PALETTE.secondary),
    };
    // Lines 1.2 times the words' size.
    let size = theme::text_size(ui);
    let line_height = size * 1.2;
    let title = theme::fit(ui, &track.title, theme::medium(size), PALETTE.text, room, 1);
    let parts = byline_parts(track);
    let under_width = if line.is_empty() {
        let joined = parts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join(" \u{2022} ");
        ui.fonts_mut(|f| {
            f.layout_no_wrap(joined, theme::regular(size), PALETTE.secondary)
                .size()
                .x
        })
    } else {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(line.clone(), theme::regular(size), line_color)
                .size()
                .x
        })
    };
    let words = title.size().x.max(under_width).min(room);
    let group = fixed + words;
    let left = from + ((to - from - group) / 2.0).max(0.0);

    let art = Rect::from_min_size(pos2(left, y - art_size / 2.0), vec2(art_width, art_size));
    // The cover's corners are the look's.
    let art_corners = if theme::dynamic() {
        crate::dynamic::RADIUS_ART
    } else if theme::premium() {
        8
    } else if theme::apple_refine() {
        10
    } else {
        2
    };
    widgets::cover_with(
        app,
        ui,
        art,
        track.thumbnail.as_ref(),
        CornerRadius::same(art_corners),
    );
    // The player page's cover sets out from here as the page opens.
    app.bar_art.set(Some((
        widgets::shape_in(art, track.thumbnail.as_ref()),
        art_corners,
    )));
    let text_left = art.right() + art_gap;
    // Two lines, together centred down.
    let top = y - line_height;
    ui.painter().galley(
        pos2(text_left, top + (line_height - title.size().y) / 2.0),
        title,
        PALETTE.text,
    );
    let under_top = top + line_height;
    if line.is_empty() {
        byline(
            app,
            ui,
            pos2(text_left, under_top),
            &parts,
            words,
            size,
            PALETTE.secondary,
        );
    } else {
        let galley = theme::fit(ui, &line, theme::regular(size), line_color, words, 1);
        ui.painter().galley(
            pos2(text_left, under_top + (line_height - galley.size().y) / 2.0),
            galley,
            line_color,
        );
    }
    // How the song was found, for whoever rests the pointer on the words.
    if !app.playback.format.is_empty() {
        let words_rect = Rect::from_min_size(pos2(text_left, top), vec2(words, 2.0 * line_height));
        theme::tip(
            ui.interact(words_rect, ui.id().with("how-found"), Sense::hover()),
            &app.playback.format,
        );
    }

    let mut x = text_left + words + 8.0;
    likes(app, ui, &mut x, y, track);
    x += menu_gap;
    let menu_rect = Rect::from_min_size(pos2(x, y - 18.0), Vec2::splat(36.0));
    let more = bar_button(
        ui,
        menu_rect,
        Icon::MoreVertical,
        24.0,
        36.0,
        soft(),
        "More",
    );
    theme::menu_popup(&more).show(|ui| widgets::song_menu(app, ui, track, widgets::Place::Playing));
}

/// The song's picture's width in the player bar, `height` high: as wide
/// as high for a song's cover, 16:9 for a video's still (a fan's video has
/// only that): YouTube Music's 71 by 40.
pub(super) fn art_width(thumb: Option<&ytfast_core::read::Thumb>, height: f32) -> f32 {
    if thumb.is_some_and(|thumb| thumb.aspect() > 1.2) {
        (height * 16.0 / 9.0).floor()
    } else {
        height
    }
}

/// The byline's parts: the artists (a link to the artist) and the album
/// (a link to it), as each is known.
pub(super) fn byline_parts(track: &ytfast_core::read::Track) -> Vec<(String, Option<Route>)> {
    let mut parts = Vec::new();
    if !track.artists.is_empty() {
        let to = track.artist_id.clone().map(|id| Route::browse(id, None));
        parts.push((track.artists.clone(), to));
    }
    if let Some(album) = track.album.as_ref().filter(|a| !a.is_empty()) {
        let to = track.album_id.clone().map(|id| Route::browse(id, None));
        parts.push((album.clone(), to));
    }
    parts
}

/// "Artist • Album", each name a link (underlined under the pointer), cut
/// at `width`, in words `size` on a line 1.2 times as tall, in `color`.
pub(super) fn byline(
    app: &App,
    ui: &mut egui::Ui,
    at: egui::Pos2,
    parts: &[(String, Option<Route>)],
    width: f32,
    size: f32,
    color: Color32,
) {
    let font = theme::regular(size);
    let line_height = size * 1.2;
    let mut x = at.x;
    let end = at.x + width;
    for (index, (text, to)) in parts.iter().enumerate() {
        if index > 0 {
            let dot = ui.painter().text(
                pos2(x, at.y + line_height / 2.0),
                Align2::LEFT_CENTER,
                " \u{2022} ",
                font.clone(),
                color,
            );
            x = dot.right();
        }
        let room = end - x;
        if room <= 0.0 {
            break;
        }
        let galley = theme::fit(ui, text, font.clone(), color, room, 1);
        let rect = Rect::from_min_size(
            pos2(x, at.y + (line_height - galley.size().y) / 2.0),
            galley.size(),
        );
        ui.painter().galley(rect.min, galley, color);
        if let Some(route) = to {
            let link = ui.interact(rect, ui.id().with(("byline", index)), Sense::click());
            link.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, text));
            if link.hovered() {
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom() - 1.0,
                    egui::Stroke::new(1.0, color),
                );
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if link.clicked() {
                app.act(Action::Navigate(route.clone()));
            }
        }
        x = rect.right();
    }
}

/// Like, then dislike (2.5 apart), 36 each, their icons 24 `#f1f1f1`
/// (filled when chosen). Moves `x` past them.
pub(super) fn likes(
    app: &App,
    ui: &mut egui::Ui,
    x: &mut f32,
    y: f32,
    track: &ytfast_core::read::Track,
) {
    // As chosen, or as YouTube said, else as the row it was played from
    // said.
    let state = app.like_of(track);
    let liked = state == LikeState::Liked;
    let disliked = state == LikeState::Disliked;
    let like = Rect::from_min_size(pos2(*x, y - 18.0), Vec2::splat(36.0));
    let dislike = Rect::from_min_size(pos2(like.right() + 2.5, y - 18.0), Vec2::splat(36.0));
    *x = dislike.right();

    let icon = if liked {
        Icon::ThumbsUpFilled
    } else {
        Icon::ThumbsUp
    };
    let color = soft();
    // Chosen, it is white.
    let tint = if liked { PALETTE.text } else { color };
    // A like pops: the thumb swells once as it is given.
    let pop = thumb_pop(ui, "liked", liked);
    let response = bar_button_with(ui, like, 36.0, tint, "Like", |ui, color, scale| {
        theme::paint_icon(ui, icon, like, 24.0 * scale * pop, color);
    });
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, liked, "Like"));
    if response.clicked() {
        let next = if liked {
            LikeState::Neutral
        } else {
            LikeState::Liked
        };
        app.act(Action::Rate(track.video_id.clone(), next));
    }
    let icon = if disliked {
        Icon::ThumbsDownFilled
    } else {
        Icon::ThumbsDown
    };
    let tint = if disliked { PALETTE.text } else { color };
    let pop = thumb_pop(ui, "disliked", disliked);
    let response = bar_button_with(ui, dislike, 36.0, tint, "Dislike", |ui, color, scale| {
        theme::paint_icon(ui, icon, dislike, 24.0 * scale * pop, color);
    });
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, disliked, "Dislike")
    });
    if response.clicked() {
        let next = if disliked {
            LikeState::Neutral
        } else {
            LikeState::Disliked
        };
        app.act(Action::Rate(track.video_id.clone(), next));
    }
}

/// How much larger a thumb is drawn just now: it swells by a third and
/// comes back, over 0.3 s, when it is given (`chosen` turning true) and a
/// little when taken back. 1 at rest, and always in YouTube Music's look.
fn thumb_pop(ui: &egui::Ui, which: &str, chosen: bool) -> f32 {
    if !motion::on() {
        return 1.0;
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with(("thumb-pop", which)), chosen, 0.3);
    if t <= 0.0 || t >= 1.0 {
        1.0
    } else {
        motion::pop(t, 0.35)
    }
}

/// From the right edge: the arrow (36, 4 in), shuffle, repeat and volume
/// (36 each, 48 apart, grey `#909090`, white when on), and the volume's
/// slider (100) left of them.
/// The player page's arrow at the right end, and before it volume, repeat
/// and shuffle; in a narrow window, the "…" button in their place, whose
/// spot is returned.
fn right_group(app: &App, ui: &mut egui::Ui, bar: Rect, narrow: bool) -> Option<Rect> {
    let y = bar.center().y;
    let arrow = Rect::from_min_size(pos2(bar.right() - 4.0 - 36.0, y - 18.0), Vec2::splat(36.0));
    page_arrow(app, ui, arrow);
    let next_to_arrow =
        Rect::from_min_size(pos2(arrow.left() - 8.0 - 36.0, y - 18.0), Vec2::splat(36.0));
    if narrow {
        return Some(next_to_arrow);
    }
    controls(app, ui, next_to_arrow, Slider::Beside);
    None
}

/// How the volume's slider shows, 100 wide left of its button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slider {
    /// Its room is kept for it, empty until the pointer is on that room or
    /// on the button (YouTube Music's bar).
    Beside,
    /// It shares its place with something else, which gives way while it
    /// shows (the dock's time): only the button brings it, and it stays
    /// while the pointer is on it or on the button.
    Shared,
    /// It shows all the while (the narrow dock's capsule, which holds
    /// nothing else).
    Stays,
}

/// How far the volume's slider shows in `ui` now (0 to 1), as [`controls`]
/// drew it there last: what shares its place ([`Slider::Shared`]) gives
/// way by as much.
pub(super) fn slider_shown(ui: &egui::Ui) -> f32 {
    let id = ui.id().with("volume");
    let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    ui.ctx().animate_bool_with_time(id.with("open"), open, 0.2)
}

/// Shuffle in `shuffle`, then repeat and volume (with its slider) 48 and
/// 96 before it.
pub(super) fn controls(app: &App, ui: &mut egui::Ui, shuffle: Rect, slider: Slider) {
    let repeat = shuffle.translate(vec2(-48.0, 0.0));
    let volume_button = repeat.translate(vec2(-48.0, 0.0));

    // Shuffle is a mode, white and filled while on (YouTube Music's
    // SHUFFLE_FILLED); repeat too (LOOP_ACTIVE, and LOOP_ONE).
    let (glyph, color, name) = if app.settings.shuffle {
        (Icon::ShuffleOn, PALETTE.text, "Shuffle is on")
    } else {
        (Icon::Shuffle, PALETTE.quiet, "Shuffle is off")
    };
    if bar_button(ui, shuffle, glyph, 24.0, 36.0, color, name).clicked() {
        app.act(Action::ShuffleQueue);
    }
    let (glyph, color, name) = match app.settings.repeat {
        Repeat::Off => (Icon::Repeat, PALETTE.quiet, "Repeat is off"),
        Repeat::All => (Icon::RepeatOn, PALETTE.text, "Repeating the queue"),
        Repeat::One => (Icon::RepeatOne, PALETTE.text, "Repeating this song"),
    };
    if bar_button(ui, repeat, glyph, 24.0, 36.0, color, name).clicked() {
        app.act(Action::CycleRepeat);
    }
    volume(app, ui, volume_button, slider);
}

/// A narrow window's "…" button (YouTube Music's expand button, ⋮ turned
/// across) and the strip it opens to its left: `#212121`, padding 0 8,
/// fading in over 0.2 s, holding volume (with its slider), repeat and
/// shuffle. A click elsewhere closes it.
fn expanding_menu(app: &App, ui: &mut egui::Ui, bar: Rect, button: Rect) {
    let id = ui.id().with("expanding-menu");
    let mut open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let response = ui.interact(button, id.with("button"), Sense::click());
    let name = if open {
        "Close the volume, repeat and shuffle"
    } else {
        "Volume, repeat and shuffle"
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    if response.hovered() {
        ui.painter()
            .circle_filled(button.center(), 18.0, PALETTE.surface_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // Three dots across, 4 apart.
    for dx in [-6.0, 0.0, 6.0] {
        ui.painter()
            .circle_filled(button.center() + vec2(dx, 0.0), 2.0, SOFT);
    }
    // The strip: volume's slider 100, 4, its button 36, 12, repeat 36, 12,
    // shuffle 36, with 8 at each end.
    let width = 8.0 + 100.0 + 4.0 + 36.0 + 12.0 + 36.0 + 12.0 + 36.0 + 8.0;
    let strip = Rect::from_min_max(
        pos2(button.left() - 8.0 - width, bar.top()),
        pos2(button.left() - 8.0, bar.bottom()),
    );
    if response.clicked() {
        open = !open;
    } else if open && ui.input(|i| i.pointer.primary_clicked()) && !ui.rect_contains_pointer(strip)
    {
        open = false;
    }
    let shown = ui.ctx().animate_bool_with_time(id.with("shown"), open, 0.2);
    if shown > 0.0 {
        // Over the song's words: the strip takes the pointer there.
        ui.interact(strip, id.with("strip"), Sense::click());
        if theme::dynamic() {
            // Dynamic Background: glass over the song's words.
            let mut faded = ui.painter().clone();
            faded.set_opacity(shown);
            crate::dynamic::glass(
                &faded,
                strip.shrink2(vec2(0.0, 10.0)),
                CornerRadius::same(crate::dynamic::RADIUS_PANEL),
            );
        } else if theme::apple_refine() {
            // Apple Music Refine: a capsule which hides the song's words
            // under it wholly (through the bar's glass they showed faintly
            // behind the buttons), with the look's edge.
            let capsule = strip.shrink2(vec2(0.0, 8.0));
            let corners = CornerRadius::same((capsule.height() / 2.0) as u8);
            let mut faded = ui.painter().clone();
            faded.set_opacity(shown);
            crate::better_lyrics::apple_refine_solid(&faded, capsule, corners);
        } else {
            ui.painter()
                .rect_filled(strip, 0.0, PALETTE.panel.gamma_multiply(shown));
        }
        if open {
            let shuffle = Rect::from_min_size(
                pos2(strip.right() - 8.0 - 36.0, bar.center().y - 18.0),
                Vec2::splat(36.0),
            );
            controls(app, ui, shuffle, Slider::Beside);
        }
    }
    ui.data_mut(|d| d.insert_temp(id, open));
}

/// The triangle that opens the player page (pointing up) and closes it
/// (pointing down), as YouTube Music draws it; it turns over 0.3 s.
pub(super) fn page_arrow(app: &App, ui: &mut egui::Ui, rect: Rect) {
    let name = if app.now_playing {
        "Close the player page"
    } else {
        "Open the player page"
    };
    let response = ui.interact(rect, ui.id().with("page-arrow"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    if response.hovered() {
        ui.painter()
            .circle_filled(rect.center(), 18.0, PALETTE.surface_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // 0 when the page is open (pointing down), 1 when closed (up).
    let turn = ui
        .ctx()
        .animate_bool_with_time(response.id.with("turn"), !app.now_playing, 0.3);
    let angle = std::f32::consts::PI * turn;
    let (sin, cos) = angle.sin_cos();
    // YouTube Music's triangle, in a 24 box: from (4, 7) and (20, 7) to
    // (12, 19), turned half a circle when closed.
    let icon = Rect::from_center_size(rect.center(), Vec2::splat(24.0));
    let point = |x: f32, y: f32| {
        let (dx, dy) = (x - 12.0, y - 13.0);
        icon.center() + vec2(dx * cos - dy * sin, dx * sin + dy * cos)
    };
    ui.painter().add(egui::Shape::convex_polygon(
        vec![point(4.0, 7.0), point(20.0, 7.0), point(12.0, 19.0)],
        PALETTE.text,
        egui::Stroke::NONE,
    ));
    if response.clicked() {
        app.act(Action::ToggleNowPlaying);
    }
    theme::tip(response, name);
}

/// The volume button (click to mute) and its slider: 100 wide to its left,
/// shown (fading over 0.2 s) as `slider` says: while the pointer is on
/// either, once the button has brought it, or all the while. The slider's
/// rail is 68 by 2, `#909090`, white up to the volume, with a white knob
/// 12 across. Scrolling over either turns the volume.
fn volume(app: &App, ui: &mut egui::Ui, button: Rect, slider: Slider) {
    let id = ui.id().with("volume");
    let slot = Rect::from_min_max(
        pos2(button.left() - 4.0 - 100.0, button.top()),
        pos2(button.left() - 4.0, button.bottom()),
    );
    let region = slot.union(button);
    let was_open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let shown = if slider == Slider::Stays {
        1.0
    } else {
        ui.ctx()
            .animate_bool_with_time(id.with("open"), was_open, 0.2)
    };

    let mut volume = app.settings.volume;
    let muted = volume <= 0.001;
    let (icon, name) = if muted {
        (Icon::Muted, "Unmute")
    } else {
        (Icon::Volume, "Mute")
    };
    let color = if was_open {
        PALETTE.text
    } else {
        PALETTE.quiet
    };
    let pressed = bar_button(ui, button, icon, 24.0, 36.0, color, name);
    let on_button = pressed.hovered();
    if pressed.clicked() {
        app.act(Action::ToggleMute);
    }

    let mut dragging = false;
    if shown > 0.0 {
        let mut response = ui.interact(slot, id.with("slider"), Sense::click_and_drag());
        dragging = response.dragged();
        let rail = Rect::from_center_size(slot.center(), vec2(68.0, 2.0));
        if let Some(pointer) = response.interact_pointer_pos()
            && (response.is_pointer_button_down_on() || response.clicked())
        {
            let value = ((pointer.x - rail.left()) / rail.width()).clamp(0.0, 1.0);
            if value != volume {
                volume = value;
                response.mark_changed();
            }
        }
        let value = volume;
        response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(value), "Volume"));
        let fade = |c: Color32| c.gamma_multiply(shown);
        let x = rail.left() + rail.width() * volume;
        ui.painter().rect_filled(rail, 0.0, fade(PALETTE.quiet));
        ui.painter().rect_filled(
            Rect::from_min_max(rail.min, pos2(x, rail.bottom())),
            0.0,
            fade(PALETTE.text),
        );
        ui.painter()
            .circle_filled(pos2(x, rail.center().y), 6.0, fade(PALETTE.text));
        if response.changed() {
            app.act(Action::SetVolume(volume));
        }
    }
    let over = match slider {
        // Its place is something else's until the button brings it.
        Slider::Shared => on_button || (was_open && ui.rect_contains_pointer(region)) || dragging,
        Slider::Beside | Slider::Stays => ui.rect_contains_pointer(region) || dragging,
    };
    if over != was_open {
        ui.data_mut(|d| d.insert_temp(id, over));
        ui.ctx().request_repaint();
    }
    if over {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let next = (volume + scroll * 0.002).clamp(0.0, 1.0);
            app.act(Action::SetVolume(next));
        }
    }
}

/// The line along the top edge (`#progress-bar`): 2 high, white@0.10,
/// played in red (`#ff0033`, its last fifth turning to `#ff2791`); 4 high
/// while the pointer is on it. Its knob (12, `#ff0033`) shows whenever the
/// pointer is over the bar, and the time under the pointer shows above
/// it. Click or drag (anywhere 15 above to 17 below its centre) to move in
/// the song.
fn progress_line(app: &App, ui: &mut egui::Ui, bar: Rect) {
    // The line's centre is 1 below the bar's top; its pointer area runs 15
    // above to 17 below, over the page's foot.
    progress_on(
        app,
        ui,
        Line {
            left: bar.left(),
            right: bar.right(),
            centre: bar.top() + 1.0,
            above: 15.0,
            below: 17.0,
            over: bar,
        },
    );
}

/// Where the song's line is drawn ([`progress_on`]).
pub(super) struct Line {
    /// Its ends.
    pub left: f32,
    pub right: f32,
    /// Its middle, down the window.
    pub centre: f32,
    /// How far above and below its middle it takes the pointer.
    pub above: f32,
    pub below: f32,
    /// Its knob shows while the pointer is anywhere in here (the bar).
    pub over: Rect,
}

/// The song's line on `line`, as [`progress_line`] draws it along the
/// bar's top edge.
pub(super) fn progress_on(app: &App, ui: &mut egui::Ui, line: Line) {
    let Line {
        left,
        right,
        centre,
        above,
        below,
        over,
    } = line;
    let width = (right - left).max(1.0);
    // The line's colours are the look's: YouTube Music's red turning pink;
    // the accent in Premium and Dynamic Background; white in Apple Music
    // Refine.
    let (red, pink) = if theme::premium() || theme::dynamic() {
        (PALETTE.accent, PALETTE.accent)
    } else if theme::apple_refine() {
        (Color32::WHITE, Color32::WHITE)
    } else {
        (
            Color32::from_rgb(0xff, 0x00, 0x33),
            Color32::from_rgb(0xff, 0x27, 0x91),
        )
    };
    let length = app.shown_length().max(0.0);
    let fraction = if length > 0.0 {
        (app.shown_position() / length).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let area_rect = Rect::from_min_max(pos2(left, centre - above), pos2(right, centre + below));
    let layer = egui::LayerId::new(egui::Order::Middle, ui.id().with("progress-line"));
    // An area of its own, so the part above the bar takes the pointer too.
    let area = egui::Area::new(ui.id().with("progress-area"))
        .order(egui::Order::Middle)
        .fixed_pos(area_rect.min)
        .show(ui.ctx(), |ui| {
            ui.allocate_exact_size(area_rect.size(), Sense::click_and_drag())
                .1
        })
        .inner
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    area.widget_info(|| {
        egui::WidgetInfo::slider(true, f64::from(fraction), "Position in the song")
    });
    let hovered = area.hovered() || area.dragged();
    // While dragging, the line follows the pointer; the song moves when
    // the button is let go.
    let shown = match area.interact_pointer_pos() {
        Some(pointer) if area.dragged() => ((pointer.x - left) / width).clamp(0.0, 1.0),
        _ => fraction,
    };
    let painter = ui.ctx().layer_painter(layer);
    // 2 high, 4 under the pointer (growing to it where the look moves).
    let half = if motion::on() {
        motion::mix(
            1.0,
            2.0,
            motion::toward(ui.ctx(), area.id.with("thick"), hovered, Spring::SNAPPY),
        )
    } else if hovered {
        2.0
    } else {
        1.0
    };
    let line = Rect::from_min_max(pos2(left, centre - half), pos2(right, centre + half));
    painter.rect_filled(line, 0.0, PALETTE.surface);
    let end = line.left() + line.width() * shown;
    if end > line.left() {
        // Red to 80% of the played part, then turning pink to its end.
        let turn = line.left() + (end - line.left()) * 0.8;
        painter.rect_filled(
            Rect::from_min_max(line.min, pos2(turn, line.bottom())),
            0.0,
            red,
        );
        let mut mesh = egui::Mesh::default();
        let fade = Rect::from_min_max(pos2(turn, line.top()), pos2(end, line.bottom()));
        mesh.colored_vertex(fade.left_top(), red);
        mesh.colored_vertex(fade.right_top(), pink);
        mesh.colored_vertex(fade.right_bottom(), pink);
        mesh.colored_vertex(fade.left_bottom(), red);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    }
    let over_bar = ui.rect_contains_pointer(over) || hovered;
    if over_bar {
        let knob = if area.dragged() {
            21.0
        } else if hovered {
            14.0
        } else {
            12.0
        };
        painter.circle_filled(pos2(end, centre), knob / 2.0, red);
    }
    // The time under the pointer, 8 above the line.
    if hovered
        && length > 0.0
        && let Some(pointer) = ui.ctx().pointer_hover_pos()
    {
        let at = ((pointer.x - left) / width).clamp(0.0, 1.0) as f64 * length;
        let galley = painter.layout_no_wrap(theme::clock(at), theme::regular(12.0), PALETTE.text);
        let size = galley.size() + vec2(16.0, 8.0);
        let label =
            Rect::from_min_size(pos2(pointer.x - size.x / 2.0, centre - 8.0 - size.y), size);
        if theme::dynamic() {
            // Dynamic Background: glass, corners 12.
            crate::dynamic::glass(
                &painter,
                label,
                CornerRadius::same(crate::dynamic::RADIUS_PANEL),
            );
        } else {
            painter.rect_filled(label, CornerRadius::same(2), PALETTE.panel);
        }
        painter.galley(label.min + vec2(8.0, 4.0), galley, PALETTE.text);
    }
    if length > 0.0
        && (area.clicked() || area.drag_stopped())
        && let Some(pointer) = area.interact_pointer_pos()
    {
        let at = ((pointer.x - left) / width).clamp(0.0, 1.0) as f64 * length;
        app.act(Action::Seek(at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player bar's picture: as wide as high for a song's cover, 16:9
    /// for a video's still (YouTube Music's 71 by 40).
    #[test]
    fn a_videos_still_is_wide_in_the_player_bar() {
        let thumb = |url: &str, width, height| ytfast_core::read::Thumb {
            url: url.into(),
            width,
            height,
        };
        let cover = thumb("https://lh3.googleusercontent.com/a=w544-h544", 544, 544);
        let still = thumb("https://i.ytimg.com/vi/abc/sddefault.jpg?sqp=x", 400, 225);
        assert_eq!(art_width(Some(&cover), 40.0), 40.0);
        assert_eq!(art_width(Some(&still), 40.0), 71.0);
        assert_eq!(art_width(None, 40.0), 40.0);
    }
}
