//! Looks from Better Lyrics' theme store (Settings, Appearance), at the
//! owner's word (8 November 2026): Apple Music Refine, Glassy Blur and
//! Darky, by ankit008-mishra. A Better Lyrics theme is CSS laid over
//! YouTube Music's own page, so these looks are YouTube Music's look with
//! what each theme's CSS changes; everything else stays where YouTube
//! Music puts it. Their values were read from the themes' CSS and measured
//! on music.youtube.com wearing them (`docs/look/better-lyrics-themes.md`).
//!
//! Apple Music Refine keeps only that theme's idea (the song's colours
//! behind everything, Apple's lyrics): its bars, menu, panels and lyrics are
//! YTFast's own, in the manner of Apple Music's desktop app (23 December
//! 2026; the theme's capsules looked out of place in the owner's window).
//!
//! This file holds what they share: their colours, the playing song's
//! cover made into a background, and Apple Music Refine's glass. The views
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

/// Apple Music Refine's colours: YouTube Music's, the window clear so the
/// cover behind every page shows (`background: transparent` on the nav
/// bar's and player bar's backgrounds), no hairlines. Its panels (the
/// small surfaces that lie over a page: the bar for ticked songs, a row
/// being dragged, the time under the pointer) are all but solid: clear, as
/// they were until 1.14.0, their words lay on the page's.
pub const APPLE_REFINE: Palette = Palette {
    window: Color32::TRANSPARENT,
    panel: rgba(38, 38, 42, 0.96),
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
    subscribe: Color32::WHITE,
    // Apple Music's key colour is white on dark (measured on its web player,
    // December 2026): nothing here is YouTube's blue.
    switch: Color32::WHITE,
    // egui's own pop-ups (tooltips): the look's glass, all but solid.
    menu: rgba(38, 38, 42, 0.96),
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
pub const GLASSY_OPACITY: f32 = 0.30;

/// A new song's background comes in over this long (`--anim-bg-duration`).
const FADE: f64 = 0.3;

/// Behind the cover, and the whole background before anything plays.
const BASE: Color32 = Color32::from_rgb(0x03, 0x03, 0x03);

/// The background's recipe for the look worn, if it has one.
pub fn recipe(look: Theme) -> Option<Recipe> {
    match look {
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

/// The look's background inside `rect` only (Darky's player page), at
/// `opacity`, over what is already there: the playing song's cover, toned
/// by the look's recipe, covering `rect` zoomed `scale` times; a new
/// song's coming in over [`FADE`]. Asks the backend for the cover when the
/// song or the look changes.
pub fn paint_in(app: &App, painter: &Painter, rect: Rect, look: Theme, scale: f32, opacity: f32) {
    let state = update(app, painter.ctx(), look);
    draw(
        &painter.with_clip_rect(rect),
        rect,
        &state,
        look,
        scale,
        opacity,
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
/// `opacity`, the one before under it while the new one comes in.
fn draw(painter: &Painter, area: Rect, state: &Backdrop, look: Theme, scale: f32, opacity: f32) {
    let now = painter.ctx().input(|i| i.time);
    let fade = ((now - state.arrived) / FADE).clamp(0.0, 1.0) as f32;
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
        painter.image(texture.id(), cover, uv, tint(fade));
    }
}

/// Apple Music Refine's one glass: Apple Music's own dark material
/// (`#262628` at 60%, measured on its web player) over the song's colours.
/// The menu, the player bar and everything that opens over a page are made
/// of it, so the window reads as one thing. White words on it have at least
/// 11:1, second lines 6:1, whatever the cover.
const GLASS: Color32 = rgba(38, 38, 40, 0.60);

/// The edge of that glass: white@0.10.
const GLASS_EDGE: Color32 = white(26);

/// The corners of what opens over a page: menus, dialogs, the search box's
/// suggestions, short messages.
pub const REFINE_PANEL: u8 = 14;
/// An entry or a row under the pointer.
pub const REFINE_ROW: u8 = 8;
/// Cards' covers, chips and the search box.
pub const REFINE_CARD: u8 = 10;

/// The shadow under what opens over a page: soft, `0 6px 24px` black@0.25, as
/// the other looks' menus. (Bars
/// joined to the window have none: a shadow under see-through glass shows
/// through it as a stain.)
const PANEL_SHADOW: Shadow = Shadow {
    offset: [0, 6],
    blur: 24,
    spread: 0,
    color: Color32::from_rgba_premultiplied(0, 0, 0, 64),
};

/// Apple Music Refine's bars, joined to the window's edges: its glass with
/// no corner, edge or shadow. The song's colours are painted right behind.
pub fn apple_refine_bar(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, GLASS);
}

/// Apple Music Refine's menu on the left: the look's glass, a 1 edge at its
/// right.
pub fn apple_refine_guide(painter: &Painter, rect: Rect) {
    apple_refine_bar(painter, rect);
    painter.vline(
        rect.right() - 0.5,
        rect.y_range(),
        Stroke::new(1.0, GLASS_EDGE),
    );
}

/// The frame of what opens over a page in Apple Music Refine, `margin`
/// above and below what it holds: clear (its glass is painted behind it,
/// [`apple_refine_panel_glass`]), a 1 edge, corners 14 and a shadow.
pub fn apple_refine_panel_frame(margin: i8) -> egui::Frame {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, GLASS_EDGE))
        .corner_radius(CornerRadius::same(REFINE_PANEL))
        .shadow(PANEL_SHADOW)
        .inner_margin(egui::Margin::symmetric(0, margin))
}

/// Glass behind a menu, a dialog or another pop-up of Apple Music Refine,
/// as large as it was last frame. Call first inside it.
pub fn apple_refine_panel_glass(ui: &egui::Ui) {
    glass_behind(ui, CornerRadius::same(REFINE_PANEL), GLASS);
}

/// Apple Music Refine's glass painted at once in `rect`, hiding wholly what
/// lies under it, with its edge and, when it `floats`, its shadow: a short
/// message, the bar for ticked songs, the time under the pointer, a row
/// carried in Up next, the small window's buttons over the song's words.
pub fn apple_refine_panel(painter: &Painter, rect: Rect, corners: u8, floats: bool) {
    let corners = CornerRadius::same(corners);
    if floats {
        painter.add(PANEL_SHADOW.as_shape(rect, corners));
    }
    glass(painter, rect, corners, GLASS);
    painter.rect_stroke(
        rect,
        corners,
        Stroke::new(1.0, GLASS_EDGE),
        egui::StrokeKind::Inside,
    );
}

/// How dark Apple Music Refine's background goes while the player page is
/// open, of 255 (a quarter), so the lyrics' quiet lines read on any cover.
const PLAYER_VEIL: f32 = 64.0;

/// How much of white Apple Music Refine's lyrics are until sung: enough to
/// read over any cover under that veil, quiet beside the line sung.
pub const REFINE_QUIET: f32 = 0.42;

/// Apple Music Refine's background goes darker as the player page opens:
/// all of it, behind the bars and the menu too, so the window stays one
/// surface with no seam. Call before anything else is painted.
pub fn apple_refine_veil(app: &App, ctx: &egui::Context) {
    let open = player_page_open(ctx, app);
    if open > 0.0 {
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            ctx.content_rect(),
            0.0,
            Color32::from_black_alpha((PLAYER_VEIL * open).round() as u8),
        );
    }
}

/// The same over the background painted again in `rect` (the player page
/// rising over the page before it).
pub fn apple_refine_veil_again(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(PLAYER_VEIL as u8));
}

/// Glassy Blur's menus: clear (glass is painted behind them,
/// [`glassy_menu_glass`]), a 1 edge of white@0.15, corners 16, 4 above and
/// below the entries, and a soft shadow (the theme's own, `0 15px 50px`
/// black@0.75, was a dark cloud over the page around every menu).
pub fn glassy_menu_frame() -> egui::Frame {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, white(38)))
        .corner_radius(CornerRadius::same(16))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(64),
        })
        .inner_margin(egui::Margin::symmetric(0, 4))
}

/// Glass behind Glassy Blur's menus as large as they were last frame: the
/// background as it lies there, under `rgba(10, 10, 10, 0.25)` (the theme's
/// `backdrop-filter: blur(80px)`, which leaves little but the colours
/// behind). Call first inside the menu.
pub fn glassy_menu_glass(ui: &egui::Ui) {
    glass_behind(ui, CornerRadius::same(16), rgba(10, 10, 10, 0.25));
}

/// Glass behind what is being drawn in a menu, a dialog or another pop-up,
/// as large as it was last frame, under `veil`.
fn glass_behind(ui: &egui::Ui, corners: CornerRadius, veil: Color32) {
    let layer = ui.layer_id();
    if let Some(rect) = ui.ctx().memory(|m| m.area_rect(layer.id)) {
        let painter = ui.ctx().layer_painter(layer);
        glass(&painter, rect, corners, veil);
    }
}

/// Glass in `rect`: the background drawn there as it lies behind
/// (Dynamic Background's, [`crate::dynamic::glass_with`]), then `veil`
/// over it.
pub fn glass(painter: &Painter, rect: Rect, corners: CornerRadius, veil: Color32) {
    crate::dynamic::glass_with(painter, rect, corners, veil);
}

/// How far the player page is open, 0 to 1, as `views::show` slides it up
/// (the same animation, by its name).
pub fn player_page_open(ctx: &egui::Context, app: &App) -> f32 {
    ctx.animate_bool_with_time(egui::Id::new("player-page-open"), app.now_playing, 0.3)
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

    /// `blur(12px) saturate(0.5) brightness(0.55) contrast(1.3)`, Apple
    /// Music Refine's CSS for its background, decoded 160 across.
    const FILTERED: Recipe = Recipe {
        side: 160,
        blur: 1.0,
        saturate: 0.5,
        brightness: 0.55,
        contrast: 1.3,
    };

    #[test]
    fn a_cover_is_toned_as_the_theme_filters_it() {
        // Mid grey stays grey (saturate), darker (brightness), then pulled
        // from the middle (contrast): (128 × 0.55 - 127.5) × 1.3 + 127.5.
        let grey = ColorImage::new([8, 8], vec![Color32::from_rgb(128, 128, 128); 64]);
        let toned = tone(&grey, &FILTERED);
        assert_eq!(toned.size, [160, 160]);
        let p = toned.pixels[0];
        assert_eq!((p.r(), p.g(), p.b()), (53, 53, 53));
        // A red stays red, greyed half way (saturate 0.5) and darker:
        // (200 × 0.6065 × 0.55 - 127.5) × 1.3 + 127.5 ≈ 48.
        let red = ColorImage::new([8, 8], vec![Color32::from_rgb(200, 0, 0); 64]);
        let p = tone(&red, &FILTERED).pixels[0];
        assert!(p.r() > p.g() && (45..=52).contains(&p.r()), "{p:?}");
    }

    /// Apple Music Refine's panels can be seen: what YouTube Music's look
    /// fills with its panel colour (the bar for ticked songs, a row being
    /// dragged, the time under the pointer) lies over the page, so a clear
    /// panel left its words on the page's; and its dialogs are framed
    /// (their glass is painted behind them).
    #[test]
    fn apple_music_refines_panels_and_dialogs_can_be_seen() {
        assert!(APPLE_REFINE.panel.a() >= 230, "{:?}", APPLE_REFINE.panel);
        // The window itself stays clear, for the song's colours.
        assert_eq!(APPLE_REFINE.window, Color32::TRANSPARENT);
        let frame = apple_refine_panel_frame(0);
        assert!(frame.stroke.width >= 1.0 && frame.stroke.color.a() > 0);
        assert_eq!(frame.corner_radius, CornerRadius::same(REFINE_PANEL));
        assert_eq!(frame.inner_margin, egui::Margin::ZERO);
    }

    /// Words read in Apple Music Refine whatever the cover: on the page and
    /// on its glass, white words and second lines (white@0.70) have the
    /// 4.5:1 that small words need, and the lyrics' quiet lines, large and
    /// bold, the 3:1 that large ones need, on the player page's darker
    /// background.
    #[test]
    fn apple_music_refines_words_read_on_any_cover() {
        type Rgb = [f32; 3];
        let linear = |c: f32| {
            let c = c / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let light =
            |c: Rgb| 0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2]) + 0.05;
        let over =
            |top: f32, share: f32, under: Rgb| under.map(|c| top * share + c * (1.0 - share));
        let ratio = |words: Rgb, under: Rgb| light(words) / light(under);
        let glass = |under: Rgb| {
            let left = 1.0 - f32::from(GLASS.a()) / 255.0;
            [
                f32::from(GLASS.r()) + under[0] * left,
                f32::from(GLASS.g()) + under[1] * left,
                f32::from(GLASS.b()) + under[2] * left,
            ]
        };
        let second = f32::from(APPLE_REFINE.secondary.a()) / 255.0;
        for r in [0, 64, 128, 192, 255] {
            for g in [0, 64, 128, 192, 255] {
                for b in [0, 64, 128, 192, 255] {
                    let cover = ColorImage::new([24, 24], vec![Color32::from_rgb(r, g, b); 576]);
                    let wash =
                        crate::dynamic::wash_with(&cover, &crate::dynamic::APPLE_REFINE_WASH);
                    let p = wash.pixels[0];
                    let page = [f32::from(p.r()), f32::from(p.g()), f32::from(p.b())];
                    for surface in [page, glass(page)] {
                        assert!(ratio([255.0; 3], surface) >= 7.0, "{r} {g} {b}");
                        let words = over(255.0, second, surface);
                        let found = ratio(words, surface);
                        assert!(found >= 4.5, "{r} {g} {b}: {found}");
                    }
                    let player = over(0.0, PLAYER_VEIL / 255.0, page);
                    let quiet = over(255.0, REFINE_QUIET, player);
                    let found = ratio(quiet, player);
                    assert!(found >= 3.0, "{r} {g} {b}: {found}");
                }
            }
        }
    }
}
