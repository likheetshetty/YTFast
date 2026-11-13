//! The lyrics of two looks from Better Lyrics' theme store, both by
//! ankit008-mishra, which share Apple Music's lyrics: Glassy Blur (on
//! Dynamic Background's background) and Apple Music Refine (on its own,
//! darker one, `dynamic::APPLE_REFINE_WASH`). Each look's lines, in SF Pro
//! Display Bold, as its [`Style`] says. The player page they are drawn on
//! is every look's (`views::now_playing`): until 1.15.0 these two looks
//! had a page of their own (another cover size, tabs as icons, a full
//! screen of their own), which moved every part when the look changed.
//! Measured on music.youtube.com wearing the themes as Better Lyrics
//! compiles them (`docs/look/better-lyrics-themes.md`).

use std::sync::Arc;

use egui::{Color32, Galley, Painter, Pos2, Sense, pos2, vec2};

use crate::app::{Action, App};
use crate::lyrics::{Lyrics, Word};
use crate::theme::{self, PALETTE};
use crate::views::{lyric_lines, page};

/// How a look sets its lyrics here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Style {
    /// The lyrics' size (`--blyrics-font-size`).
    pub size: f32,
    /// How much wider than the panel the lyrics' lines are.
    pub wider: f32,
    /// The words rise into place as they are sung for lyrics timed by the
    /// line too, not only for those timed word by word.
    pub rise_always: bool,
    /// Before any line is sung, every line at this.
    pub waiting: f32,
    /// What is under a line (in Latin letters, in English), at this share
    /// of the inactive white.
    pub under: f32,
    /// How long the words' colour takes to change, in seconds
    /// (`--blyrics-lyric-scroll-duration`).
    pub lit_seconds: f32,
}

/// Glassy Blur's: the lyrics 50 (the Dynamic Background part's `:root`
/// comes after the Apple part's 3rem and 5rem), every word rising as sung,
/// all lines at 40% before the first (Dynamic Background's `opacity:
/// 0.4`); the words' colour over 0.5 s.
pub(super) const GLASSY: Style = Style {
    size: 50.0,
    wider: WIDER,
    rise_always: true,
    waiting: 0.4,
    under: 1.0,
    lit_seconds: 0.5,
};

/// Apple Music Refine's: the lyrics `5.8rem` (58), words rising only when
/// timed word by word (`translateY(0px) !important` for lyrics timed by
/// the line), every line at full before the first, on lines as wide as
/// the panel less the room Chrome keeps for the scroll bar on Windows;
/// what is under a line at 55% (`opacity: 0.55`); the words' colour over
/// 0.4 s.
pub(super) const APPLE_REFINE: Style = Style {
    size: 58.0,
    wider: -page::CHROME_SCROLL_BAR,
    rise_always: false,
    waiting: 1.0,
    under: 0.55,
    lit_seconds: 0.4,
};

/// The look being drawn's.
pub(super) fn style() -> &'static Style {
    if theme::apple_refine() {
        &APPLE_REFINE
    } else {
        &GLASSY
    }
}

/// Glassy Blur's lyrics' scroll area is 10 wider than the panel
/// (`#tab-renderer`, measured: 474 beside a panel 464 wide), its scroll bar
/// hidden.
const WIDER: f32 = 10.0;

/// The lyrics' lines are 1.333 times their size apart, with `2rem` above
/// and below each line and `0.25em` at its sides.
const LINE_SPACING: f32 = 1.333;
const PAD_Y: f32 = 20.0;
const PAD_EM: f32 = 0.25;
/// Above the first line (`.blyrics-container { padding-top: 2rem }`).
const TOP: f32 = 20.0;
/// Every line is drawn at 95% from its left middle (`scale(0.95)`): the
/// theme's rule for the line being sung loses to its rule for all lines.
const SCALE: f32 = 0.95;
/// Where the line being sung sits: its middle 37% of the way down (Better
/// Lyrics' `blyrics-target-scroll-pos-ratio`).
const AT: f32 = 0.37;
/// Words not being sung: white at 20% (`--blyrics-lyric-inactive-color`).
const INACTIVE: f32 = 0.2;
/// How far a word sits below its place until it is sung
/// (`translateY(3px)`), and how long after its own length it takes to rise
/// (`calc(var(--blyrics-duration) + 200ms)`, from 0.05 s before it starts).
const DROP: f32 = 3.0;
const RISE_MORE: f64 = 0.2;
const RISE_EARLY: f64 = 0.05;
/// The blur of the lines after the one being sung, in points: 2, 3.5, 5,
/// 6.5, 8, then 9.5 (the theme's "progressive blur").
const AHEAD_BLUR: [f32; 6] = [2.0, 3.5, 5.0, 6.5, 8.0, 9.5];
/// Before any line is sung, every line blurred 9.5 (at the look's
/// `waiting` opacity); a line already sung goes (`opacity: 0`,
/// `blur(5px)`).
const WAITING_BLUR: f32 = 9.5;
const SUNG_BLUR: f32 = 5.0;
/// Chrome thickens SF Pro Display Bold once more for the theme's
/// `font-weight: 600` (the font is declared as one plain face): about 0.75
/// points at the lyrics' size.
const BOLDER: f32 = 0.7;

/// How one line is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LineLook {
    /// Its opacity.
    pub opacity: f32,
    /// Its blur, in points (before the line's 95%).
    pub blur: f32,
    /// Its words lit (white), not at the inactive 20%.
    pub lit: bool,
    /// How long it takes to get there, in seconds.
    pub seconds: f32,
}

/// How line `i` looks with line `current` being sung: the line sung white
/// and sharp; those after it at 20%, blurred more the further they are
/// (2, 3.5, 5, 6.5, 8, then 9.5); those already sung gone. Before any line
/// is sung, every line at `waiting`, blurred 9.5. Lyrics without times, a
/// line under the pointer, and every line while scrolled by hand show
/// sharp.
pub(super) fn line_look(
    i: usize,
    current: Option<usize>,
    synced: bool,
    plain: bool,
    waiting: f32,
) -> LineLook {
    if !synced {
        // Without times nothing is being sung: every line white.
        return LineLook {
            opacity: 1.0,
            blur: 0.0,
            lit: true,
            seconds: 0.3,
        };
    }
    let lit = current == Some(i);
    if plain {
        return LineLook {
            opacity: 1.0,
            blur: 0.0,
            lit,
            seconds: 0.3,
        };
    }
    match current {
        Some(c) if i == c => LineLook {
            opacity: 1.0,
            blur: 0.0,
            lit: true,
            seconds: 0.3,
        },
        Some(c) if i < c => LineLook {
            opacity: 0.0,
            blur: SUNG_BLUR,
            lit: false,
            seconds: 0.9,
        },
        Some(c) => LineLook {
            opacity: 1.0,
            blur: AHEAD_BLUR[(i - c - 1).min(AHEAD_BLUR.len() - 1)],
            lit: false,
            seconds: 0.5,
        },
        None => LineLook {
            opacity: waiting,
            blur: WAITING_BLUR,
            lit: false,
            seconds: 0.5,
        },
    }
}

/// Better Lyrics' lines as these themes set them: SF Pro Display Bold at
/// the look's size on lines 1.333 times as tall, each with 20 above and
/// below and a quarter of the size at the sides, all drawn at 95%; the line
/// being sung white (its words lit one by one as they are sung when their
/// times are the source's own), its words rising 3 points into place as
/// they are sung (as the look has it); the lines after it at 20% and
/// blurred more the further they are; those sung fading away. The line
/// sung sits 37% of the way down, gliding there (`lyric_lines::Follower`).
/// A click on a line jumps there; the pointer on a line shows it sharp.
/// Under each line, with Translate on, it in Latin letters (20) and in
/// English (20, 16 under Latin letters), at 20% (of the look's share).
pub(super) fn lines(app: &App, ui: &mut egui::Ui, lyrics: &Lyrics, video_id: &str) {
    let style = style();
    // The look's size where the panel has room for it (449 wide at 1280,
    // as measured); in a smaller window smaller, so a line stays a few
    // rows of words, not one word a row.
    let size = style.size.min((ui.available_width() / 7.7).max(24.0));
    let line_height = size * LINE_SPACING;
    let pad_x = size * PAD_EM;
    let id = ui.id().with(("glassy-lyrics", video_id));
    let now = ui.input(|i| i.time);
    let clock = app.lyrics_clock();
    let current = clock.and_then(|position| lyrics.current(position));
    let translated = lyric_lines::translation(app, lyrics, video_id);
    let viewport = ui.available_height();
    let playing = app.audio_status.entry.is_some() && !app.audio_status.paused;
    if playing && let Some(wait) = clock.and_then(|position| lyrics.next_change(position)) {
        theme::repaint_in(
            ui.ctx(),
            std::time::Duration::from_secs_f64(wait.max(crate::lyrics::WORD_FRAME)),
        );
    }
    // Scrolling by hand pauses following for a few seconds, and shows every
    // line sharp meanwhile (`blyrics-user-scrolling`).
    let scrolled = ui.input(|i| i.smooth_scroll_delta.y != 0.0);
    if scrolled && ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        ui.data_mut(|d| d.insert_temp(id.with("manual"), now + 4.0));
    }
    let middles: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let manual_until: f64 = ui.data(|d| d.get_temp(id.with("manual"))).unwrap_or(0.0);
    let manual = now <= manual_until;
    let follow = lyrics.synced && !manual;
    let target = match current {
        Some(i) => middles
            .get(i)
            .map(|middle| (middle - viewport * AT).max(0.0)),
        None => Some(0.0),
    };
    let offset = lyric_lines::follow(ui, id.with("scroll"), target, follow);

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
        ui.add_space(TOP);
        let width = ui.available_width();
        // Laid out at 95% so the lines wrap where the full size wraps.
        let inner = (width + style.wider - 2.0 * pad_x).max(0.0) * SCALE;
        let font = fastframe_fonts::Weight::Bold.font_id(size * SCALE);
        let latin_font = fastframe_fonts::Weight::Bold.font_id(20.0 * SCALE);
        let english_font = fastframe_fonts::Weight::Bold.font_id(16.0 * SCALE);
        let mut new_middles = Vec::with_capacity(lyrics.lines.len());
        let mut rising = false;
        for (i, line) in lyrics.lines.iter().enumerate() {
            let text = if line.text.trim().is_empty() {
                if lyrics.synced { "♪" } else { " " }
            } else {
                line.text.as_str()
            };
            let galley =
                lyric_lines::layout_as_browser(ui, text, &font, inner, Some(line_height * SCALE));
            // In Latin letters at 20, in English at 20 (16 under Latin
            // letters), 8 under the line.
            let unders: Vec<&str> = lyric_lines::under(translated, i).collect();
            let under: Vec<Arc<Galley>> = unders
                .iter()
                .enumerate()
                .map(|(k, words)| {
                    let font = if unders.len() == 2 && k == 1 {
                        &english_font
                    } else {
                        &latin_font
                    };
                    lyric_lines::layout_as_browser(ui, words, font, inner, None)
                })
                .collect();
            let under_height: f32 = under.iter().map(|g| 8.0 * SCALE + g.size().y).sum();
            // The line's own box, at full size: its text, what is under it,
            // and 20 above and below.
            let height = (galley.size().y + under_height) / SCALE + 2.0 * PAD_Y;
            let sense = if line.start.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
            lyric_lines::name(&response, text, line.start.is_some());
            new_middles.push(rect.center().y - origin);
            let plain = manual || response.hovered();
            let look = line_look(i, current, lyrics.synced, plain, style.waiting);
            let ctx = ui.ctx();
            let opacity =
                lyric_lines::ease(ctx, id.with(("opacity", i)), look.opacity, look.seconds);
            let blur =
                lyric_lines::ease(ctx, id.with(("blur", i)), look.blur, look.seconds.min(0.5));
            // The words' colour changes over the look's time
            // (`--blyrics-lyric-scroll-duration`).
            let lit = lyric_lines::ease(
                ctx,
                id.with(("lit", i)),
                f32::from(u8::from(look.lit)),
                style.lit_seconds,
            );
            if opacity > 0.004 && ui.is_rect_visible(rect) {
                // Drawn at 95% from the box's left middle.
                let text_top = rect.center().y - (rect.height() / 2.0 - PAD_Y) * SCALE;
                let at = pos2(rect.left() + pad_x * SCALE, text_top);
                let painter = ui.painter();
                let sung_now = current == Some(i) && blur < 0.05;
                match clock {
                    Some(position) if sung_now && !line.words.is_empty() => {
                        let (shaped, moving) = sung_line(
                            &galley,
                            &line.words,
                            Sung {
                                position,
                                lit,
                                opacity,
                                by_word: lyrics.timed_words,
                                rise: style.rise_always || lyrics.timed_words,
                                size,
                            },
                        );
                        rising |= moving;
                        bold(painter, at, &shaped.lit_only, None);
                        painter.galley(at, shaped.drawn, Color32::WHITE);
                    }
                    _ => {
                        let alpha = opacity * (INACTIVE + (1.0 - INACTIVE) * lit);
                        // Words not sung sit 3 lower (as the look has it).
                        let drop = if style.rise_always || lyrics.timed_words {
                            DROP * SCALE * (1.0 - lit)
                        } else {
                            0.0
                        };
                        let at = at + vec2(0.0, drop);
                        if blur < 0.05 && lit > 0.99 {
                            bold(painter, at, &galley, Some(alpha));
                        }
                        blurred(painter, at, &galley, alpha, blur * SCALE);
                    }
                }
                let mut y = at.y + galley.size().y;
                for (k, under) in under.iter().enumerate() {
                    y += 8.0 * SCALE;
                    blurred(
                        painter,
                        pos2(at.x, y),
                        under,
                        opacity * under_share(k, lit, style.under),
                        blur * SCALE,
                    );
                    y += under.size().y;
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
        if rising && playing {
            theme::repaint_in(ui.ctx(), lyric_lines::lyric_frame());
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
        ui.add_space(if lyrics.synced { viewport * 0.7 } else { 40.0 });
        ui.data_mut(|d| d.insert_temp(id, new_middles));
    });
    lyric_lines::drawn(ui, id.with("scroll"), drawn.state.offset.y);
}

/// How much of white a line under a lyric line shows (the first: in Latin
/// letters, or in English when that is all there is; the second: in
/// English), by how far its line has lit (0 to 1). Under a line not sung
/// it is the look's quiet share (white@0.20 times `under`, as the themes
/// have it for every line); under the line being sung it lights with it,
/// to 78% and 62%, so the line can be read along with. (The themes leave
/// it at the quiet share there too: 11% in Apple Music Refine, which
/// nobody could read beside a line 58 high.)
fn under_share(k: usize, lit: f32, under: f32) -> f32 {
    let quiet = INACTIVE * under;
    let most = if k == 0 { 0.78 } else { 0.62 };
    quiet + (most - quiet) * lit.clamp(0.0, 1.0)
}

/// The line being sung, ready to draw: in its colours (`drawn`), and only
/// its lit part (`lit_only`, for the thicker strokes).
struct SungLine {
    drawn: Arc<Galley>,
    lit_only: Arc<Galley>,
}

/// How the line being sung is drawn this frame.
#[derive(Clone, Copy, Debug)]
struct Sung {
    /// Where the song is.
    position: f64,
    /// How far the whole line has lit (for lyrics timed by the line).
    lit: f32,
    /// The line's opacity.
    opacity: f32,
    /// Its words lit one by one (their times the source's own).
    by_word: bool,
    /// Its words rising into place as they are sung.
    rise: bool,
    /// The lyrics' size.
    size: f32,
}

/// The line being sung, as `sung` says: white where lit (word by word when
/// the times are the source's own, else the whole line, `lit` of the way
/// from 20%), each word rising 3 points into place as it is sung (when the
/// look has it). Also whether a word is still rising.
fn sung_line(galley: &Arc<Galley>, words: &[Word], sung: Sung) -> (SungLine, bool) {
    let Sung {
        position,
        lit,
        opacity,
        by_word,
        rise: rises,
        size,
    } = sung;
    let white = |share: f32| {
        Color32::from_white_alpha(((share * opacity).clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    let feather = size * SCALE * 0.5;
    let (drawn, lit_only) = if by_word {
        (
            lyric_lines::sung(
                galley,
                words,
                position,
                white(1.0),
                white(INACTIVE),
                feather,
            ),
            lyric_lines::sung(
                galley,
                words,
                position,
                white(1.0),
                Color32::TRANSPARENT,
                feather,
            ),
        )
    } else {
        let share = INACTIVE + (1.0 - INACTIVE) * lit;
        (recolor(galley, white(share)), recolor(galley, white(lit)))
    };
    if !rises {
        return (SungLine { drawn, lit_only }, false);
    }
    let mut moving = false;
    let mut rise = |word: &Word| -> f32 {
        let t =
            (position - (word.start - RISE_EARLY)) / (word.end - word.start + RISE_MORE).max(0.01);
        let t = t.clamp(0.0, 1.0) as f32;
        if t > 0.0 && t < 1.0 {
            moving = true;
        }
        // CSS's `ease`.
        theme::bezier(0.25, 0.1, 0.25, 1.0, t)
    };
    let drops: Vec<f32> = words
        .iter()
        .map(|w| DROP * SCALE * (1.0 - rise(w)))
        .collect();
    (
        SungLine {
            drawn: lowered(&drawn, words, &drops),
            lit_only: lowered(&lit_only, words, &drops),
        },
        moving,
    )
}

/// `galley` in one colour.
fn recolor(galley: &Arc<Galley>, color: Color32) -> Arc<Galley> {
    let mut each = (**galley).clone();
    for placed in &mut each.rows {
        let row = Arc::make_mut(&mut placed.row);
        let letters = row.visuals.glyph_vertex_range.clone();
        for vertex in row
            .visuals
            .mesh
            .vertices
            .get_mut(letters)
            .unwrap_or_default()
        {
            vertex.color = color;
        }
    }
    Arc::new(each)
}

/// `galley` with each word moved down by its `drops` (what lies between
/// words moves with the word before it).
fn lowered(galley: &Arc<Galley>, words: &[Word], drops: &[f32]) -> Arc<Galley> {
    let mut moved = (**galley).clone();
    for placed in &mut moved.rows {
        let row = Arc::make_mut(&mut placed.row);
        let letters = row.visuals.glyph_vertex_range.clone();
        let mut before = drops.first().copied().unwrap_or(0.0);
        let count = row.glyphs.len();
        for k in 0..count {
            let glyph = &row.glyphs[k];
            let at = glyph.cluster as usize;
            let drop = match words.iter().position(|w| (w.from..w.to).contains(&at)) {
                Some(word) => {
                    before = drops[word];
                    before
                }
                None => before,
            };
            let from = (glyph.first_vertex as usize).max(letters.start);
            let to = row
                .glyphs
                .get(k + 1)
                .map_or(letters.end, |next| next.first_vertex as usize)
                .min(letters.end);
            for vertex in row
                .visuals
                .mesh
                .vertices
                .get_mut(from..to)
                .unwrap_or_default()
            {
                vertex.pos.y += drop;
            }
        }
    }
    Arc::new(moved)
}

/// The thicker strokes Chrome gives the lyrics (`BOLDER`): `galley` again
/// a little to each side, in white at `alpha`, or in its own colours.
fn bold(painter: &Painter, at: Pos2, galley: &Arc<Galley>, alpha: Option<f32>) {
    for offset in [
        vec2(-BOLDER, 0.0),
        vec2(BOLDER, 0.0),
        vec2(0.0, -BOLDER),
        vec2(0.0, BOLDER),
    ] {
        match alpha {
            Some(alpha) => painter.galley_with_override_text_color(
                at + offset,
                galley.clone(),
                Color32::WHITE.gamma_multiply(alpha.clamp(0.0, 1.0)),
            ),
            None => painter.galley(at + offset, galley.clone(), Color32::WHITE),
        }
    }
}

/// `galley` in white at `alpha`, blurred `sigma` points as CSS's
/// `blur()`: the text itself and three rings of fainter copies round it
/// (at 0.7, 1.45 and 2.3 sigma), each ring's share of a Gaussian's.
fn blurred(painter: &Painter, at: Pos2, galley: &Arc<Galley>, alpha: f32, sigma: f32) {
    let white = |a: f32| Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0).round() as u8);
    if alpha <= 0.004 {
        return;
    }
    if sigma < 0.3 {
        painter.galley_with_override_text_color(at, galley.clone(), white(alpha));
        return;
    }
    // A Gaussian's weight within each band, spread over a ring's copies;
    // copies over each other add up less than light does, so a little more.
    const RINGS: [(f32, usize, f32); 3] = [(0.7, 6, 0.364), (1.45, 8, 0.396), (2.3, 10, 0.17)];
    const MIDDLE: f32 = 0.06;
    const GAIN: f32 = 1.25;
    // A soft line keeps more of itself.
    let sharp = (1.0 - sigma / 2.0).clamp(0.0, 1.0);
    let middle = MIDDLE + (1.0 - MIDDLE) * sharp;
    painter.galley_with_override_text_color(at, galley.clone(), white(alpha * middle));
    let spread = (1.0 - sharp) * GAIN;
    for (radius, copies, share) in RINGS {
        let each = alpha * share * spread / copies as f32;
        if each < 0.002 {
            continue;
        }
        for k in 0..copies {
            let angle = std::f32::consts::TAU * (k as f32 + radius) / copies as f32;
            let offset = vec2(angle.cos(), angle.sin()) * radius * sigma;
            painter.galley_with_override_text_color(at + offset, galley.clone(), white(each));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_sung_is_sharp_and_the_next_ones_blur_more_and_more() {
        let look = |i| line_look(i, Some(3), true, false, GLASSY.waiting);
        assert_eq!(look(3).opacity, 1.0);
        assert_eq!(look(3).blur, 0.0);
        assert!(look(3).lit);
        let blurs: Vec<f32> = (4..12).map(|i| look(i).blur).collect();
        assert_eq!(blurs, [2.0, 3.5, 5.0, 6.5, 8.0, 9.5, 9.5, 9.5]);
        assert!((4..12).all(|i| look(i).opacity == 1.0 && !look(i).lit));
        // Those already sung go.
        assert!((0..3).all(|i| look(i).opacity == 0.0));
    }

    #[test]
    fn before_any_line_every_line_waits_blurred() {
        for i in 0..5 {
            // Glassy Blur's at 40% (Dynamic Background's), Apple Music
            // Refine's at full.
            let look = line_look(i, None, true, false, GLASSY.waiting);
            assert_eq!(
                (look.opacity, look.blur, look.lit),
                (0.4, WAITING_BLUR, false)
            );
            let look = line_look(i, None, true, false, APPLE_REFINE.waiting);
            assert_eq!(
                (look.opacity, look.blur, look.lit),
                (1.0, WAITING_BLUR, false)
            );
        }
    }

    #[test]
    fn scrolled_by_hand_or_without_times_every_line_shows_sharp() {
        for i in 0..6 {
            let scrolled = line_look(i, Some(3), true, true, GLASSY.waiting);
            assert_eq!((scrolled.opacity, scrolled.blur), (1.0, 0.0));
            assert_eq!(scrolled.lit, i == 3);
            let untimed = line_look(i, None, false, false, GLASSY.waiting);
            assert_eq!(
                (untimed.opacity, untimed.blur, untimed.lit),
                (1.0, 0.0, true)
            );
        }
    }

    #[test]
    fn each_look_has_its_own_lyrics() {
        // Glassy Blur 50, Apple Music Refine 58 (`5.8rem`), a quarter of
        // the size at the sides; only Glassy Blur's words rise as sung in
        // lyrics timed by the line.
        assert_eq!(GLASSY.size, 50.0);
        assert_eq!(APPLE_REFINE.size, 58.0);
        assert_eq!(APPLE_REFINE.size * PAD_EM, 14.5);
        assert_eq!(
            (GLASSY.rise_always, APPLE_REFINE.rise_always),
            (true, false)
        );
        assert_eq!(APPLE_REFINE.lit_seconds, 0.4);
        assert!((INACTIVE * APPLE_REFINE.under - 0.11).abs() < 1e-6);
    }

    /// The demo's lyrics break where Chrome breaks them wearing Apple Music
    /// Refine at 1280 by 820 on the owner's screen (150%): SF Pro Display
    /// Bold 58 at 95% on lines 449 wide (the panel's 464 less Chrome's
    /// scroll bar on Windows), less 14.5 at each side.
    #[test]
    fn apple_music_refines_lines_break_where_chromes_do() {
        const MEASURED: [&str; 12] = [
            "Streetlights / hum a song we / used to know",
            "Every window / glowing soft / and slow",
            "We ran the / harbour roads / till morning / came",
            "And every echo / seemed to call / your name",
            "Hold on, hold / on, the night is / young",
            "A thousand / lights and only / one",
            "We keep the / radio low, we / keep it near",
            "The city sings / the things we / never hear",
            "Paper planes / above the / sleeping town",
            "We never / learned the way / to settle down",
            "So turn it up, / the chorus / coming through",
            "Every road I / take comes / back to you",
        ];
        if cfg!(windows) {
            assert_eq!(464.0 + APPLE_REFINE.wider, 449.0);
        }
        let ctx = egui::Context::default();
        let mut fonts = theme::install(&ctx);
        fonts.set_face(theme::Face::SfPro);
        ctx.set_pixels_per_point(1.5);
        let size = APPLE_REFINE.size;
        let font = fastframe_fonts::Weight::Bold.font_id(size * SCALE);
        let inner = (449.0 - 2.0 * size * PAD_EM) * SCALE;
        let mut broken = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for measured in MEASURED {
                let text = measured.replace(" / ", " ");
                let galley = lyric_lines::layout_as_browser(
                    ui,
                    &text,
                    &font,
                    inner,
                    Some(size * LINE_SPACING * SCALE),
                );
                let rows: Vec<String> = galley
                    .rows
                    .iter()
                    .map(|placed| {
                        let row: String = placed.row.glyphs.iter().map(|g| g.chr).collect();
                        row.trim().to_string()
                    })
                    .collect();
                broken.push(rows.join(" / "));
            }
        });
        output.textures_delta.clear();
        assert_eq!(broken, MEASURED);
    }

    /// The words under a lyric line (in Latin letters, in English) are
    /// quiet under a line not sung, as the themes have them, and light with
    /// the line being sung, the first more than the second, so they can be
    /// read along with.
    #[test]
    fn a_translation_lights_with_its_line() {
        for style in [&GLASSY, &APPLE_REFINE] {
            let quiet = INACTIVE * style.under;
            assert!((under_share(0, 0.0, style.under) - quiet).abs() < 1e-6);
            assert!((under_share(1, 0.0, style.under) - quiet).abs() < 1e-6);
            assert!((under_share(0, 1.0, style.under) - 0.78).abs() < 1e-6);
            assert!((under_share(1, 1.0, style.under) - 0.62).abs() < 1e-6);
            // Part way, between the two; never past them.
            let half = under_share(0, 0.5, style.under);
            assert!(half > quiet && half < 0.78, "{half}");
            assert_eq!(
                under_share(0, 2.0, style.under),
                under_share(0, 1.0, style.under)
            );
        }
    }
}
