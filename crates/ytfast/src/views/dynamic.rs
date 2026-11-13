//! What the Dynamic Background theme draws its own way (see
//! `crate::dynamic` for the background, the glass and the buttons): Better
//! Lyrics' lyrics as the theme sets them, and the corners, fills and shades
//! of rows, covers and buttons. Every part stands where YouTube Music's
//! look has it, at the same size. Measured from music.youtube.com wearing
//! the theme, 1280 wide.

use egui::{Color32, CornerRadius, Rect, Sense, Shape, TextureId, pos2, vec2};

use crate::app::{Action, App};
use crate::dynamic;
use crate::lyrics::Lyrics;
use crate::theme::{self, Icon, PALETTE};
use crate::views::widgets::Row;

/// The theme's song rows: the same sizes and places as YouTube Music's (so
/// nothing moves when the look changes), covers r 4 and no hairlines
/// between rows.
pub fn row(row: Row) -> Row {
    if row == Row::LIST || row == Row::PLAYLIST || row == Row::QUEUE {
        Row {
            corner: 4,
            line: false,
            ..row
        }
    } else if row == Row::SHELF || row == Row::SEARCH_ONLY {
        Row { line: false, ..row }
    } else {
        row
    }
}

/// A cover's corners by its width: cards and large covers 20
/// (`--radius-art-lg`), middling ones 12, small ones 4; artists round.
pub fn cover_radius(width: f32, round: bool) -> CornerRadius {
    if round {
        CornerRadius::same(255)
    } else if width > 200.0 {
        CornerRadius::same(dynamic::RADIUS_ART_LG)
    } else if width > 64.0 {
        CornerRadius::same(12)
    } else {
        CornerRadius::same(4)
    }
}

/// The shade over a card's cover under the pointer (and on the album or
/// playlist playing): black at 50% fading to nothing 80% down
/// (`linear-gradient(rgba(0,0,0,.5), transparent 80%)`), its top corners
/// rounded as the cover's are, so nothing shows past them.
pub fn card_shade(ui: &egui::Ui, art: Rect, shade: f32) {
    let radius = f32::from(dynamic::RADIUS_ART_LG).min(art.width() / 2.0);
    let bottom = art.top() + art.height() * 0.8;
    let dark = |y: f32| {
        let left = 1.0 - ((y - art.top()) / (bottom - art.top())).clamp(0.0, 1.0);
        Color32::from_black_alpha((128.0 * shade * left) as u8)
    };
    // Its outline, clockwise from the foot of the left side: round the top
    // left corner, across, round the top right corner, down.
    let corner = |centre: egui::Pos2, from: f32| {
        (0..=8).map(move |i| {
            let angle = from + std::f32::consts::FRAC_PI_2 * i as f32 / 8.0;
            centre + vec2(angle.cos(), angle.sin()) * radius
        })
    };
    let mut outline = vec![pos2(art.left(), bottom)];
    outline.extend(corner(
        pos2(art.left() + radius, art.top() + radius),
        std::f32::consts::PI,
    ));
    outline.extend(corner(
        pos2(art.right() - radius, art.top() + radius),
        1.5 * std::f32::consts::PI,
    ));
    outline.push(pos2(art.right(), bottom));
    // A fan from its middle: the shade changes only down, so each
    // triangle's corners give it exactly.
    let middle = pos2(art.center().x, (art.top() + bottom) / 2.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(middle, dark(middle.y));
    for point in &outline {
        mesh.colored_vertex(*point, dark(point.y));
    }
    let last = outline.len() as u32;
    for i in 1..last {
        mesh.add_triangle(0, i, i + 1);
    }
    mesh.add_triangle(0, last, 1);
    ui.painter().add(Shape::mesh(mesh));
}

/// A square button with × (back to all results, or all of the library):
/// white@0.20 glass, corners 12, a white ×.
pub fn close_square(ui: &egui::Ui, rect: Rect, hovered: bool) {
    let fill = if hovered {
        Color32::from_white_alpha(77)
    } else {
        PALETTE.surface_hover
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(dynamic::RADIUS_BTN), fill);
    theme::paint_icon(ui, Icon::Close, rect, 24.0, PALETTE.text);
}

/// A shelf's arrow: white@0.10, corners 16 (white@0.20 under the pointer);
/// one that cannot turn at 40%.
pub fn shelf_arrow(ui: &egui::Ui, rect: Rect, icon: Icon, hovered: bool, enabled: bool) {
    let fill = if hovered {
        PALETTE.surface_hover
    } else {
        PALETTE.surface
    };
    let dim = if enabled { 1.0 } else { 0.4 };
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(dynamic::RADIUS_BTN_ALT),
        fill.gamma_multiply(dim),
    );
    theme::paint_icon(ui, icon, rect, 18.7, PALETTE.text.gamma_multiply(dim));
}

/// Explore's big buttons (New releases, Charts, Moods & genres): white@0.10
/// glass, corners 16, white@0.20 under the pointer, the icon white.
pub fn big_button_look(ui: &egui::Ui, rect: Rect, hover: f32) -> Color32 {
    let fill = dynamic::lerp(PALETTE.surface, PALETTE.surface_hover, hover);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(dynamic::RADIUS_BTN_ALT), fill);
    PALETTE.text
}

/// A mood's button: white@0.10 glass (white@0.20 under the pointer),
/// corners 12, the mood's colour a stripe 6 wide at its left.
pub fn mood_button_look(ui: &egui::Ui, rect: Rect, stripe: Color32, hovered: bool) -> Rect {
    let radius = dynamic::RADIUS_BTN;
    let fill = if hovered {
        PALETTE.surface_hover
    } else {
        PALETTE.surface
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), fill);
    let band = Rect::from_min_max(rect.min, pos2(rect.left() + 6.0, rect.bottom()));
    ui.painter().rect_filled(
        band,
        CornerRadius {
            nw: radius,
            sw: radius,
            ne: 0,
            se: 0,
        },
        stripe,
    );
    Rect::from_min_max(pos2(rect.left() + 6.0, rect.top()), rect.max)
}

/// A row's tick box: white@0.10, corners 4; ticked, white@0.20 with a
/// white tick.
pub fn tick_box_look(ui: &egui::Ui, square: Rect, ticked: bool) {
    let fill = if ticked {
        PALETTE.surface_hover
    } else {
        PALETTE.surface
    };
    ui.painter()
        .rect_filled(square, CornerRadius::same(4), fill);
    if ticked {
        theme::paint_icon(ui, Icon::Check, square, 16.0, PALETTE.text);
    }
}

/// Search's top result: two panes of glass, corners 24, 8 apart (the card
/// and its songs); its picture corners 16.
pub fn top_result_panes(ui: &egui::Ui, card: Rect, songs: Option<Rect>) {
    let corners = CornerRadius::same(dynamic::RADIUS_PANEL_LG);
    ui.painter().rect_filled(card, corners, PALETTE.surface);
    if let Some(songs) = songs {
        let songs = Rect::from_min_max(pos2(songs.left() + 8.0, songs.top()), songs.max);
        ui.painter()
            .rect_filled(songs, corners, Color32::from_white_alpha(13));
    }
}

/// How far down an artist's picture is whole, of its height; from there
/// it fades out to its foot.
pub const ARTIST_WHOLE: f32 = 0.6;

/// Behind an artist's header: the picture at 80% (and a little darker),
/// fading out over its last 40% into the background behind
/// (`mask-image: linear-gradient(black 60%, transparent)`); no fade to
/// black under it.
pub fn artist_picture(
    ui: &egui::Ui,
    slot: egui::layers::ShapeIdx,
    frame: Rect,
    texture: Option<(TextureId, [usize; 2])>,
) {
    // `brightness(0.95)` with the opacity.
    let rows = [
        (0.0, 0.8, 0.95),
        (ARTIST_WHOLE, 0.8, 0.95),
        (1.0, 0.0, 0.95),
    ];
    let shapes = picture_in_rows(frame, texture, &rows).into_iter().collect();
    ui.ctx()
        .layer_painter(egui::LayerId::background())
        .set(slot, Shape::Vec(shapes));
}

/// A picture cropped to fill `frame` (its top kept), toned row by row:
/// each row says how far down the frame it lies (0 to 1), how much of the
/// picture shows there (0 to 1) and how bright (1: as it is). Nothing
/// until the picture has arrived.
pub fn picture_in_rows(
    frame: Rect,
    texture: Option<(TextureId, [usize; 2])>,
    rows: &[(f32, f32, f32)],
) -> Option<Shape> {
    let (texture, [w, h]) = texture?;
    let picture = w as f32 / h.max(1) as f32;
    let shape = frame.width() / frame.height().max(1.0);
    let uv = if picture > shape {
        let keep = shape / picture;
        Rect::from_min_max(pos2((1.0 - keep) / 2.0, 0.0), pos2((1.0 + keep) / 2.0, 1.0))
    } else {
        Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, picture / shape))
    };
    let mut mesh = egui::Mesh::with_texture(texture);
    for (row, &(down, alpha, brightness)) in rows.iter().enumerate() {
        // The brightness with the opacity, premultiplied.
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        let c = (f32::from(a) * brightness.clamp(0.0, 1.0)) as u8;
        let color = Color32::from_rgba_premultiplied(c, c, c, a);
        let y = frame.top() + frame.height() * down;
        let v = uv.top() + uv.height() * down;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(frame.left(), y),
            uv: pos2(uv.left(), v),
            color,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(frame.right(), y),
            uv: pos2(uv.right(), v),
            color,
        });
        if row > 0 {
            let base = (row as u32 - 1) * 2;
            mesh.add_triangle(base, base + 1, base + 3);
            mesh.add_triangle(base, base + 3, base + 2);
        }
    }
    Some(Shape::mesh(mesh))
}

/// How bright a line is (white at this much): the one being sung, the
/// next (`blyrics--pre-animating`), and the others (`color: 0.3`, the
/// ones already sung at `opacity: 0.4` of that).
const LIT: f32 = 1.0;
const NEXT: f32 = 0.5;
const REST: f32 = 0.3;
const SUNG: f32 = 0.3 * 0.4;
/// The words of the line being sung not yet sung.
const UNSUNG: f32 = 0.45;
/// What is under a line (in Latin letters, in English), as a share of the
/// line's brightness.
const UNDER: f32 = 0.7;
/// The other lines' blur (`$lyrics-blur-amount: 6px`), as a share of the
/// most this draws.
const BLURRED: f32 = 1.0;

/// Better Lyrics' lines as the theme sets them: Inter 40/600 (smaller in a
/// narrow panel) on lines 1.33 times as tall, each with 20 above and below
/// and 10 at the sides; the line being sung white, the next half lit, the
/// rest at 30% and blurred (those sung fainter still), each change easing
/// over 0.6 s (the blur over 0.8 s); the line being sung glows as it
/// starts, its words lit one by one as they are sung. The sung line stays
/// a third of the way down, gliding there (`lyric_lines::Follower`). A
/// click on a line jumps there; the pointer on a line lights it. Under each line, with
/// Translate on, it in Latin letters and in English.
pub(super) fn lines(app: &App, ui: &mut egui::Ui, lyrics: &Lyrics, video_id: &str) {
    let id = ui.id().with(("lyrics", video_id));
    let now = ui.input(|i| i.time);
    // Timed to the song: while its video plays, by YouTube's map.
    let clock = app.lyrics_clock();
    let current = clock.and_then(|position| lyrics.current(position));
    let translated = super::lyric_lines::translation(app, lyrics, video_id);
    let viewport = ui.available_height();
    // Drawn again when they next look different: often only while a word
    // lights.
    if app.audio_status.entry.is_some()
        && !app.audio_status.paused
        && let Some(wait) = clock.and_then(|position| lyrics.next_change(position))
    {
        theme::repaint_in(
            ui.ctx(),
            std::time::Duration::from_secs_f64(wait.max(crate::lyrics::WORD_FRAME)),
        );
    }
    // Scrolling by hand pauses following for a few seconds, and lifts the
    // blur meanwhile (`blyrics-user-scrolling`).
    let scrolled = ui.input(|i| i.smooth_scroll_delta.y != 0.0);
    if scrolled && ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        ui.data_mut(|d| d.insert_temp(id.with("manual"), now + 4.0));
    }
    let tops: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let manual_until: f64 = ui.data(|d| d.get_temp(id.with("manual"))).unwrap_or(0.0);
    let manual = now <= manual_until;
    let follow = lyrics.synced && !manual;
    let target = match current {
        Some(i) => tops.get(i).map(|top| (top - viewport * 0.3).max(0.0)),
        None => Some(0.0),
    };
    let offset = super::lyric_lines::follow(ui, id.with("scroll"), target, follow);
    // When the line being sung changed, for its glow.
    let (lit_line, lit_at): (Option<usize>, f64) = ui
        .data(|d| d.get_temp(id.with("lit")))
        .unwrap_or((None, 0.0));
    let lit_at = if lit_line == current {
        lit_at
    } else {
        ui.data_mut(|d| d.insert_temp(id.with("lit"), (current, now)));
        now
    };
    let glow = (1.0 - (now - lit_at) as f32 / 1.0).clamp(0.0, 1.0);
    if glow > 0.0 {
        theme::repaint_in(ui.ctx(), super::lyric_lines::lyric_frame());
    }

    let mut area = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    if let Some(offset) = offset {
        area = area.vertical_scroll_offset(offset);
    }
    let drawn = area.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let origin = ui.min_rect().top();
        ui.add_space(20.0);
        let width = (ui.available_width() - 24.0).max(0.0);
        let size = (width / 11.25).clamp(24.0, 40.0);
        let font = fastframe_fonts::Weight::SemiBold.font_id(size);
        let small = fastframe_fonts::Weight::Medium.font_id((size * 0.5).clamp(14.0, 20.0));
        let feather = size * if lyrics.timed_words { 0.5 } else { 0.9 };
        let (pad_y, pad_x) = (size / 2.0, 10.0);
        let mut new_tops = Vec::with_capacity(lyrics.lines.len());
        for (i, line) in lyrics.lines.iter().enumerate() {
            let text = if line.text.trim().is_empty() {
                if lyrics.synced { "♪" } else { " " }
            } else {
                line.text.as_str()
            };
            let mut job = egui::text::LayoutJob::simple(
                text.to_string(),
                font.clone(),
                Color32::WHITE,
                (width - 2.0 * pad_x).max(0.0),
            );
            job.sections[0].format.line_height = Some(size * 1.333);
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            let inner = (width - 2.0 * pad_x).max(0.0);
            let under: Vec<_> = super::lyric_lines::under(translated, i)
                .map(|words| {
                    super::lyric_lines::layout(ui, words, &small, inner, Some(small.size * 1.3))
                })
                .collect();
            let under_height: f32 = under
                .iter()
                .map(|line| super::lyric_lines::UNDER_GAP + line.size().y)
                .sum();
            let sense = if line.start.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(
                vec2(width, galley.size().y + under_height + 2.0 * pad_y),
                sense,
            );
            super::lyric_lines::name(&response, text, line.start.is_some());
            new_tops.push(rect.top() - origin);
            let (bright, blur) = if response.hovered() || !lyrics.synced {
                (LIT, 0.0)
            } else {
                match current {
                    Some(c) if c == i => (LIT, 0.0),
                    Some(c) if i < c => (SUNG, BLURRED),
                    Some(c) if i == c + 1 => (NEXT, 0.0),
                    None if i == 0 => (NEXT, 0.0),
                    _ => (REST, BLURRED),
                }
            };
            let blur = if manual { 0.0 } else { blur };
            let ctx = ui.ctx();
            let bright = super::lyric_lines::ease(ctx, id.with(("bright", i)), bright, 0.6);
            let blur = super::lyric_lines::ease(ctx, id.with(("blur", i)), blur, 0.8);
            if ui.is_rect_visible(rect) {
                let at = rect.min + vec2(pad_x, pad_y);
                if current == Some(i) && glow > 0.0 {
                    soft_text(ui, at, &galley, glow * 0.35, 1.6);
                }
                match clock {
                    // The line being sung, word by word.
                    Some(position)
                        if current == Some(i) && !line.words.is_empty() && blur < 0.02 =>
                    {
                        let white = |share: f32| {
                            Color32::from_white_alpha((share.clamp(0.0, 1.0) * 255.0) as u8)
                        };
                        let lit = super::lyric_lines::sung(
                            &galley,
                            &line.words,
                            position,
                            white(bright),
                            white(bright.min(UNSUNG)),
                            feather,
                        );
                        ui.painter().galley(at, lit, white(bright));
                    }
                    _ => soft_text(ui, at, &galley, bright, blur),
                }
                let mut y = at.y + galley.size().y;
                for line in &under {
                    y += super::lyric_lines::UNDER_GAP;
                    soft_text(ui, egui::pos2(at.x, y), line, bright * UNDER, blur);
                    y += line.size().y;
                }
            }
            if let Some(start) = line.start {
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() {
                    app.act(Action::Seek(app.lyrics_moment(start)));
                    ui.data_mut(|d| d.insert_temp(id.with("manual"), 0.0f64));
                }
            }
        }
        ui.add_space(40.0);
        ui.horizontal(|ui| {
            ui.add_space(pad_x);
            theme::label(
                ui,
                &format!("Source: {}", lyrics.source),
                theme::regular(14.0),
                PALETTE.faint,
            );
        });
        ui.add_space(if lyrics.synced { viewport * 0.6 } else { 40.0 });
        ui.data_mut(|d| d.insert_temp(id, new_tops));
    });
    super::lyric_lines::drawn(ui, id.with("scroll"), drawn.state.offset.y);
}

/// Text in white at `bright`, blurred by `blur` (0 sharp, 1 the theme's
/// 6 points, more for a glow): copies of it round a small circle, the
/// sharp text fading as the blur grows.
fn soft_text(
    ui: &egui::Ui,
    at: egui::Pos2,
    galley: &std::sync::Arc<egui::Galley>,
    bright: f32,
    blur: f32,
) {
    let painter = ui.painter();
    let white = |share: f32| Color32::from_white_alpha((share.clamp(0.0, 1.0) * 255.0) as u8);
    if blur < 0.02 {
        painter.galley_with_override_text_color(at, galley.clone(), white(bright));
        return;
    }
    let sharp = (1.0 - blur).max(0.0);
    if sharp > 0.0 {
        painter.galley_with_override_text_color(at, galley.clone(), white(bright * sharp));
    }
    const COPIES: usize = 10;
    let reach = 4.0 * blur;
    let each = bright * blur.min(1.0) * 1.6 / COPIES as f32;
    for k in 0..COPIES {
        let angle = std::f32::consts::TAU * k as f32 / COPIES as f32;
        let radius = if k % 2 == 0 { reach } else { reach * 0.5 };
        let offset = vec2(angle.cos(), angle.sin()) * radius;
        painter.galley_with_override_text_color(at + offset, galley.clone(), white(each));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The theme's rows are YouTube Music's sizes in the theme's own look
    /// (covers r 4, no hairlines), so nothing moves when the look changes.
    #[test]
    fn rows_keep_their_places_in_the_themes_look() {
        crate::theme::set(crate::theme::Theme::DynamicBackground);
        for plain in [
            Row::LIST,
            Row::PLAYLIST,
            Row::QUEUE,
            Row::SHELF,
            Row::SEARCH,
        ] {
            let themed = plain.themed();
            assert_eq!(
                (
                    themed.height,
                    themed.gap,
                    themed.art,
                    themed.art_gap,
                    themed.pad
                ),
                (plain.height, plain.gap, plain.art, plain.art_gap, plain.pad)
            );
            // Theming twice changes nothing (lists theme their rows, and
            // each row again).
            assert_eq!(themed.themed(), themed);
        }
        assert!(!Row::QUEUE.themed().line && !Row::SHELF.themed().line);
        assert_eq!(Row::LIST.themed().corner, 4);
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
        assert_eq!(Row::LIST.themed(), Row::LIST);
    }

    #[test]
    fn the_player_page_keeps_cover_and_panel_apart_and_inside() {
        for (window, width, height) in [
            (960.0, 720.0, 464.0),
            (1280.0, 1040.0, 684.0),
            (1920.0, 1680.0, 1000.0),
        ] {
            let area = Rect::from_min_size(pos2(240.0, 64.0), vec2(width, height));
            let places = super::super::now_playing::places(window, area, false);
            let art = super::super::now_playing::cover_in(places.room, 800.0);
            assert!(area.contains_rect(art) && area.contains_rect(places.panel));
            assert!(area.contains_rect(places.switch));
            assert!(art.right() + 24.0 <= places.panel.left());
            assert!((art.width() - art.height()).abs() < 0.01);
        }
    }
}
