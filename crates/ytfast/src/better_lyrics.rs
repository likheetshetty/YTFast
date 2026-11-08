//! Looks from Better Lyrics' theme store (Settings, Appearance), at the
//! owner's word (8 November 2026): Apple Music Refine, Glassy Blur and
//! Darky, by ankit008-mishra. A Better Lyrics theme is CSS laid over
//! YouTube Music's own page, so these looks are YouTube Music's look with
//! what each theme's CSS changes; everything else stays where YouTube
//! Music puts it. Their values were read from the themes' CSS and measured
//! on music.youtube.com wearing them (`docs/look/better-lyrics-themes.md`).
//!
//! This file holds what they share: their colours, the playing song's
//! cover made into a background, and the floating bars' shapes. The views
//! ask [`crate::theme::apple_refine`] and the others where they draw differently.

use egui::{Color32, ColorImage, CornerRadius, Painter, Rect, Shadow, Stroke, TextureHandle};

use crate::app::App;
use crate::theme::{Palette, Theme};

/// White at `alpha` (0 to 255), premultiplied as egui wants.
const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// `rgba(r, g, b, a)`, premultiplied as egui wants.
const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    let alpha = (a * 255.0 + 0.5) as u8;
    Color32::from_rgba_premultiplied(times(r, alpha), times(g, alpha), times(b, alpha), alpha)
}

/// `c` times `alpha` (both 0 to 255), rounded.
const fn times(c: u8, alpha: u8) -> u8 {
    ((c as u16 * alpha as u16 + 127) / 255) as u8
}

/// The room Chrome's scroll bar takes at a page's right on Windows (a
/// Mac's floats): the measured page was 1264.6 wide in a window 1280 wide.
const PAGE_SCROLL_BAR: f32 = if cfg!(windows) { 15.4 } else { 0.0 };

/// Apple Music Refine's colours: YouTube Music's, the window and the bars
/// clear so the cover behind every page shows (`background: transparent`
/// on the nav bar's and player bar's backgrounds), no hairlines.
pub const APPLE_REFINE: Palette = Palette {
    window: Color32::TRANSPARENT,
    panel: Color32::TRANSPARENT,
    surface: white(26),
    surface_hover: white(51),
    field: white(26),
    outline: white(26),
    divider: Color32::TRANSPARENT,
    text: Color32::WHITE,
    secondary: white(179),
    dim: Color32::from_rgb(0xaa, 0xaa, 0xaa),
    faint: white(77),
    accent: Color32::WHITE,
    subscribe: Color32::from_rgb(0xff, 0xff, 0xff),
    switch: Color32::from_rgb(0x3e, 0xa6, 0xff),
    // egui's own pop-ups (tooltips): the theme's menus' dark glass.
    menu: rgba(18, 18, 18, 0.92),
    danger: Color32::from_rgb(0xff, 0x4e, 0x45),
    quiet: Color32::from_rgb(0x90, 0x90, 0x90),
    disabled: Color32::from_rgb(0x71, 0x71, 0x71),
    thumb: Color32::from_rgb(0x60, 0x60, 0x60),
    hint: white(128),
    button: Color32::from_rgb(0xf1, 0xf1, 0xf1),
    ink: Color32::from_rgb(0x03, 0x03, 0x03),
};

/// How a cover is made into a background: CSS's `filter` on
/// `background-size: cover`, in this order (`blur`, then the colours).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    /// The side the cover is decoded at.
    pub side: u32,
    /// The blur, in the decoded cover's own pixels.
    pub blur: f32,
    pub saturate: f32,
    pub brightness: f32,
    pub contrast: f32,
}

/// Apple Music Refine's background: `transform: scale(1.6)`, `filter:
/// blur(12px) saturate(0.5) brightness(0.55) contrast(1.3)`. The cover is
/// drawn about 2000 across on a laptop's window, so 12 points of blur are
/// about one pixel of a cover decoded 160 across.
pub const APPLE_REFINE_BACKGROUND: Recipe = Recipe {
    side: 160,
    blur: 1.0,
    saturate: 0.5,
    brightness: 0.55,
    contrast: 1.3,
};

/// Apple Music Refine's zoom of its background (`--bg-scale`).
pub const APPLE_REFINE_SCALE: f32 = 1.6;

/// Darky's player page: Better Lyrics' moving background (`shader.json`:
/// kawarp, opacity 0.57, saturation 2, 7 blur passes) over the cover at 30%
/// (`ytmusic-player-page:before`), on the page's black; still here, its
/// broad colours matched by eye to the theme's picture. (Glassy Blur's is
/// Dynamic Background's: its CSS carries that theme.)
pub const GLASSY_BACKGROUND: Recipe = Recipe {
    side: 64,
    blur: 4.0,
    saturate: 2.0,
    brightness: 0.85,
    contrast: 1.0,
};

/// How strongly Darky's background shows (the shader's 0.57 over the
/// cover's 0.30).
pub const GLASSY_OPACITY: f32 = 0.7;

/// A new song's background comes in over this long (`--anim-bg-duration`).
const FADE: f64 = 0.3;

/// Behind the cover, and the whole background before anything plays.
const BASE: Color32 = Color32::from_rgb(0x03, 0x03, 0x03);

/// The background's recipe for the look worn, if it has one.
pub fn recipe(look: Theme) -> Option<Recipe> {
    match look {
        Theme::AppleMusicRefine => Some(APPLE_REFINE_BACKGROUND),
        Theme::Darky => Some(GLASSY_BACKGROUND),
        _ => None,
    }
}

/// `image` (a cover, decoded) made into a background by `recipe`: shrunk
/// to `recipe.side`, blurred, its colours changed as CSS's `saturate`,
/// `brightness` and `contrast` change them.
pub fn tone(image: &ColorImage, recipe: &Recipe) -> ColorImage {
    let side = recipe.side as usize;
    let [width, height] = image.size;
    if width == 0 || height == 0 || side == 0 {
        return ColorImage::new([1, 1], vec![BASE]);
    }
    // Shrunk by averaging (a box filter over each new pixel's area).
    let mut pixels = vec![[0.0f32; 3]; side * side];
    for (i, out) in pixels.iter_mut().enumerate() {
        let (x, y) = (i % side, i / side);
        let x0 = x * width / side;
        let x1 = ((x + 1) * width / side).max(x0 + 1).min(width);
        let y0 = y * height / side;
        let y1 = ((y + 1) * height / side).max(y0 + 1).min(height);
        let mut sum = [0.0f32; 3];
        for sy in y0..y1 {
            for sx in x0..x1 {
                let p = image.pixels[sy * width + sx];
                sum[0] += f32::from(p.r());
                sum[1] += f32::from(p.g());
                sum[2] += f32::from(p.b());
            }
        }
        let count = ((x1 - x0) * (y1 - y0)) as f32;
        *out = sum.map(|s| s / count);
    }
    if recipe.blur > 0.0 {
        blur(&mut pixels, side, recipe.blur);
    }
    let image = pixels
        .into_iter()
        .map(|rgb| {
            let rgb = saturate(rgb, recipe.saturate)
                .map(|c| c * recipe.brightness)
                .map(|c| (c - 127.5) * recipe.contrast + 127.5);
            let [r, g, b] = rgb.map(|c| c.clamp(0.0, 255.0).round() as u8);
            Color32::from_rgb(r, g, b)
        })
        .collect();
    ColorImage::new([side, side], image)
}

/// A Gaussian blur of `sigma` pixels over a square image `side` across,
/// its edges carried on.
fn blur(pixels: &mut [[f32; 3]], side: usize, sigma: f32) {
    let reach = (sigma * 3.0).ceil() as isize;
    let weights: Vec<f32> = (-reach..=reach)
        .map(|d| (-(d * d) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = weights.iter().sum();
    let clamp = |i: isize| i.clamp(0, side as isize - 1) as usize;
    for across in [true, false] {
        let source = pixels.to_vec();
        for y in 0..side {
            for x in 0..side {
                let mut sum = [0.0; 3];
                for (k, weight) in weights.iter().enumerate() {
                    let d = k as isize - reach;
                    let (sx, sy) = if across {
                        (clamp(x as isize + d), y)
                    } else {
                        (x, clamp(y as isize + d))
                    };
                    let p = source[sy * side + sx];
                    for c in 0..3 {
                        sum[c] += p[c] * weight;
                    }
                }
                pixels[y * side + x] = sum.map(|s| s / total);
            }
        }
    }
}

/// CSS's `saturate(amount)` (Filter Effects, `feColorMatrix` saturate).
fn saturate([r, g, b]: [f32; 3], s: f32) -> [f32; 3] {
    [
        (0.213 + 0.787 * s) * r + (0.715 - 0.715 * s) * g + (0.072 - 0.072 * s) * b,
        (0.213 - 0.213 * s) * r + (0.715 + 0.285 * s) * g + (0.072 - 0.072 * s) * b,
        (0.213 - 0.213 * s) * r + (0.715 - 0.715 * s) * g + (0.072 + 0.928 * s) * b,
    ]
}

/// The background kept from frame to frame (in egui's memory).
#[derive(Clone, Default)]
struct Backdrop {
    /// The cover shown: its address, the look it was made for, its
    /// texture.
    current: Option<(String, Theme, TextureHandle)>,
    /// The one before, while the new one comes in.
    previous: Option<TextureHandle>,
    /// When the current one arrived.
    arrived: f64,
    /// The cover asked of the backend (not yet arrived), and for which look.
    asked: Option<(String, Theme)>,
}

fn backdrop_id() -> egui::Id {
    egui::Id::new("better-lyrics-background")
}

/// Takes in a background the backend made (`Event::Backdrop`, kept in
/// `App::store_backdrop`), when it is the one asked for: it comes in over
/// [`FADE`] from now.
fn take_arrived(app: &App, ctx: &egui::Context, state: &mut Backdrop, now: f64) {
    let Some((url, look, image)) = app.store_backdrop.borrow_mut().take() else {
        return;
    };
    if state.asked.as_ref() != Some(&(url.clone(), look)) {
        return;
    }
    state.asked = None;
    if let Some(image) = image {
        let texture = ctx.load_texture(
            "better-lyrics-background",
            image,
            egui::TextureOptions::LINEAR,
        );
        state.previous = state.current.take().map(|(_, _, texture)| texture);
        state.current = Some((url, look, texture));
        state.arrived = now;
    }
}

/// Paints the look's background behind everything (the window's own
/// colour first): the playing song's cover, toned by the look's recipe,
/// covering the window zoomed `scale` times; a new song's coming in over
/// [`FADE`]. Asks the backend for the cover when the song or the look
/// changes. Call each frame before the views.
pub fn paint(app: &App, ui: &egui::Ui, look: Theme, scale: f32) {
    let ctx = ui.ctx();
    let screen = ctx.content_rect();
    let state = update(app, ctx, look);
    let painter = ctx.layer_painter(egui::LayerId::background());
    draw(&painter, screen, &state, look, scale, 1.0, true);
}

/// The look's background inside `rect` only (Glassy Blur's and Darky's
/// player page), at `opacity`, over what is already there.
pub fn paint_in(app: &App, painter: &Painter, rect: Rect, look: Theme, scale: f32, opacity: f32) {
    let state = update(app, painter.ctx(), look);
    draw(
        &painter.with_clip_rect(rect),
        rect,
        &state,
        look,
        scale,
        opacity,
        false,
    );
}

/// Keeps the background up to date: takes in a cover that arrived, asks
/// for the playing song's when the song or the look changed, and lets the
/// one before go once the new one is in.
fn update(app: &App, ctx: &egui::Context, look: Theme) -> Backdrop {
    let now = ctx.input(|i| i.time);
    let mut state: Backdrop = ctx.data(|d| d.get_temp(backdrop_id())).unwrap_or_default();
    take_arrived(app, ctx, &mut state, now);
    let wanted = app
        .playback
        .entry
        .as_ref()
        .and_then(|entry| entry.track.thumbnail.as_ref())
        .map(|thumb| thumb.sized(226));
    if let (Some(url), Some(recipe)) = (wanted, recipe(look)) {
        let have = state
            .current
            .as_ref()
            .is_some_and(|(had, made_for, _)| *had == url && *made_for == look);
        let asked = state.asked.as_ref() == Some(&(url.clone(), look));
        if !have && !asked {
            app.backend.send(crate::backend::Request::Backdrop {
                url: url.clone(),
                look,
                recipe,
            });
            state.asked = Some((url, look));
        }
    }
    let fade = ((now - state.arrived) / FADE).clamp(0.0, 1.0);
    if fade < 1.0 {
        ctx.request_repaint();
    } else {
        state.previous = None;
    }
    ctx.data_mut(|d| d.insert_temp(backdrop_id(), state.clone()));
    state
}

/// Draws `state`'s cover covering `area` zoomed `scale` times, at
/// `opacity`, the one before under it while the new one comes in; `whole`
/// for the window's own background (its base first, and kept for glass).
fn draw(
    painter: &Painter,
    area: Rect,
    state: &Backdrop,
    look: Theme,
    scale: f32,
    opacity: f32,
    whole: bool,
) {
    let now = painter.ctx().input(|i| i.time);
    let fade = ((now - state.arrived) / FADE).clamp(0.0, 1.0) as f32;
    if whole {
        painter.rect_filled(area, 0.0, BASE);
        SHOWN.with(|cell| cell.set(None));
    }
    let cover = Rect::from_center_size(
        area.center(),
        egui::Vec2::splat(area.width().max(area.height()) * scale),
    );
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let tint = |share: f32| white((share * opacity * 255.0).round() as u8);
    if let Some(previous) = &state.previous {
        painter.image(previous.id(), cover, uv, tint(1.0));
    }
    if let Some((_, made_for, texture)) = &state.current
        && *made_for == look
    {
        let alpha = tint(fade);
        painter.image(texture.id(), cover, uv, alpha);
        if whole {
            SHOWN.with(|cell| cell.set(Some((texture.id(), cover, alpha.a()))));
        }
    }
}

/// A capsule or a pill floating over the page: its fill, a 1 edge and its
/// shadow.
#[derive(Clone, Copy, Debug)]
pub struct Floating {
    pub fill: Color32,
    pub edge: Color32,
    pub shadow: Shadow,
}

impl Floating {
    /// Paints it in `rect`, its ends round.
    pub fn paint(&self, painter: &Painter, rect: Rect) {
        let corners = CornerRadius::same((rect.height() / 2.0).min(255.0) as u8);
        painter.add(self.shadow.as_shape(rect, corners));
        painter.rect_filled(rect, corners, self.fill);
        painter.rect_stroke(
            rect,
            corners,
            Stroke::new(1.0, self.edge),
            egui::StrokeKind::Inside,
        );
    }
}

/// Apple Music Refine's top bar: `rgba(30, 30, 30, 0.75)`, a 1 edge of
/// white@0.08, shadow `0 10px 30px` black@0.40.
pub const APPLE_REFINE_TOP: Floating = Floating {
    fill: rgba(30, 30, 30, 0.75),
    edge: white(20),
    shadow: Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_rgba_premultiplied(0, 0, 0, 102),
    },
};

/// Apple Music Refine's player bar: `rgba(30, 30, 30, 0.85)`, a 1 edge of
/// white@0.08, shadow `0 10px 40px` black@0.50.
pub const APPLE_REFINE_PLAYER: Floating = Floating {
    fill: rgba(30, 30, 30, 0.85),
    edge: white(20),
    shadow: Shadow {
        offset: [0, 10],
        blur: 40,
        spread: 0,
        color: Color32::from_rgba_premultiplied(0, 0, 0, 128),
    },
};

/// Where Apple Music Refine's top bar floats in the window `bar` (the top
/// bar's whole strip): 4 from the top, 54 high, 95% of the page's width
/// (the window less the room YouTube Music keeps for a scroll bar), at
/// most 1400, centred; on Windows it stops 8 before the window's buttons.
pub fn apple_refine_top_bar(bar: Rect, buttons: f32) -> Rect {
    let page = bar.width() - PAGE_SCROLL_BAR;
    let width = (page * 0.95).min(1400.0);
    let left = bar.left() + (page - width) / 2.0;
    let mut right = left + width;
    if buttons > 0.0 {
        right = right.min(bar.right() - buttons - 8.0);
    }
    Rect::from_min_max(
        egui::pos2(left, bar.top() + 4.0),
        egui::pos2(right, bar.top() + 58.0),
    )
}

/// Where Apple Music Refine's player bar floats: 20 from the window's foot,
/// 60 high, 92% of the area right of the menu (`area`), at most 1200,
/// centred in it.
pub fn apple_refine_player_bar(area: Rect) -> Rect {
    let width = (area.width() * 0.92).min(1200.0);
    Rect::from_min_size(
        egui::pos2(area.center().x - width / 2.0, area.bottom() - 20.0 - 60.0),
        egui::vec2(width, 60.0),
    )
}

/// Apple Music Refine's menu on the left (`#guide-wrapper`): glass,
/// `rgba(10, 10, 10, 0.15)` over the cover, with a 1 edge of white@0.06 at
/// its right.
pub fn apple_refine_guide(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, rgba(10, 10, 10, 0.15));
    painter.vline(
        rect.right() - 0.5,
        rect.y_range(),
        Stroke::new(1.0, white(15)),
    );
}

/// Apple Music Refine's menus: clear (glass is painted behind them,
/// [`apple_refine_menu_glass`]), a 1 edge of white@0.15, corners 16, shadow
/// `0 15px 50px` black@0.75, 4 above and below the entries.
pub fn apple_refine_menu_frame() -> egui::Frame {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, white(38)))
        .corner_radius(CornerRadius::same(16))
        .shadow(Shadow {
            offset: [0, 15],
            blur: 50,
            spread: 0,
            color: Color32::from_rgba_premultiplied(0, 0, 0, 191),
        })
        .inner_margin(egui::Margin::symmetric(0, 4))
}

/// Glass behind a menu as large as it was last frame: the background as
/// it lies there, under `rgba(10, 10, 10, 0.25)` (the theme's
/// `backdrop-filter: blur(80px)`, which leaves little but the colours
/// behind). Call first inside the menu.
pub fn apple_refine_menu_glass(ui: &egui::Ui) {
    let layer = ui.layer_id();
    if let Some(rect) = ui.ctx().memory(|m| m.area_rect(layer.id)) {
        let painter = ui.ctx().layer_painter(layer);
        glass(
            &painter,
            rect,
            CornerRadius::same(16),
            rgba(10, 10, 10, 0.25),
        );
    }
}

/// Glass in `rect`: the background drawn there as it lies behind
/// ([`paint`]), then `veil` over it.
pub fn glass(painter: &Painter, rect: Rect, corners: CornerRadius, veil: Color32) {
    painter.rect_filled(rect, corners, BASE);
    if let Some((texture, cover, alpha)) = SHOWN.with(std::cell::Cell::get) {
        let uv = Rect::from_min_max(
            egui::pos2(
                (rect.left() - cover.left()) / cover.width(),
                (rect.top() - cover.top()) / cover.height(),
            ),
            egui::pos2(
                (rect.right() - cover.left()) / cover.width(),
                (rect.bottom() - cover.top()) / cover.height(),
            ),
        );
        painter.add(
            egui::epaint::RectShape::filled(rect, corners, white(alpha)).with_texture(texture, uv),
        );
    }
    painter.rect_filled(rect, corners, veil);
}

thread_local! {
    /// What the background showed this frame (its texture, where the cover
    /// lay, its opacity), for glass to show again.
    static SHOWN: std::cell::Cell<Option<(egui::TextureId, Rect, u8)>> =
        const { std::cell::Cell::new(None) };
}

/// Apple Music Refine's veil over its player page: `linear-gradient(to
/// right, rgba(0, 0, 0, 0.15), rgba(0, 0, 0, 0.45))`.
pub fn apple_refine_veil(painter: &Painter, rect: Rect) {
    let left = Color32::from_black_alpha(38);
    let right = Color32::from_black_alpha(115);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// The look's colours, for a look of this file.
pub fn palette(look: Theme) -> Option<&'static Palette> {
    match look {
        Theme::AppleMusicRefine => Some(&APPLE_REFINE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_is_toned_as_the_theme_filters_it() {
        // Mid grey stays grey (saturate), darker (brightness), then pulled
        // from the middle (contrast): (128 × 0.55 - 127.5) × 1.3 + 127.5.
        let grey = ColorImage::new([8, 8], vec![Color32::from_rgb(128, 128, 128); 64]);
        let toned = tone(&grey, &APPLE_REFINE_BACKGROUND);
        assert_eq!(toned.size, [160, 160]);
        let p = toned.pixels[0];
        assert_eq!((p.r(), p.g(), p.b()), (53, 53, 53));
        // A red stays red, greyed half way (saturate 0.5) and darker:
        // (200 × 0.6065 × 0.55 - 127.5) × 1.3 + 127.5 ≈ 48.
        let red = ColorImage::new([8, 8], vec![Color32::from_rgb(200, 0, 0); 64]);
        let p = tone(&red, &APPLE_REFINE_BACKGROUND).pixels[0];
        assert!(p.r() > p.g() && (45..=52).contains(&p.r()), "{p:?}");
    }

    #[test]
    fn the_floating_bars_sit_as_the_theme_measured() {
        // At 1280 wide (the page 1264.6 wide less YouTube's scroll bar
        // room): 31.6 in, 1201.4 wide, 4 from the top, 54 high.
        let bar = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 64.0));
        let top = apple_refine_top_bar(bar, 0.0);
        let page = 1280.0 - PAGE_SCROLL_BAR;
        assert!((top.left() - page * 0.025).abs() < 0.01, "{top:?}");
        assert!((top.width() - page * 0.95).abs() < 0.01, "{top:?}");
        if cfg!(windows) {
            assert!((top.left() - 31.6).abs() < 0.2 && (top.width() - 1201.4).abs() < 0.3);
        }
        assert_eq!((top.top(), top.height()), (4.0, 54.0));
        // With the window's own buttons, it stops 8 before them.
        let narrowed = apple_refine_top_bar(bar, 138.0);
        assert_eq!(narrowed.right(), 1280.0 - 138.0 - 8.0);
        // The player bar: 92% of the 1040 right of the menu, centred in it,
        // 20 from the foot.
        let area = Rect::from_min_max(egui::pos2(240.0, 0.0), egui::pos2(1280.0, 820.0));
        let pill = apple_refine_player_bar(area);
        assert!((pill.left() - 281.6).abs() < 0.1 && (pill.width() - 956.8).abs() < 0.1);
        assert_eq!((pill.bottom(), pill.height()), (800.0, 60.0));
    }
}
