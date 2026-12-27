//! Moving words: each phrase composed anew as it is sung, one word of it
//! large, in one of many layouts, with line drawings that draw themselves
//! about it. The drawings, the layouts and the colours are the song's.

use std::sync::Arc;

use egui::epaint::TextShape;
use egui::text::LayoutJob;
use egui::{
    Color32, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, TextFormat, Vec2, pos2, vec2,
};

use super::ink::{Brush, Lab, chance, faint, light, smooth, within};
use super::song::{Hour, Song};
use super::verse::kept;
use super::{Scene, coming, left, parts, unspaced};
use crate::motion::mix;

pub fn paper(song: &Song) -> Lab {
    let p = &song.palette;
    match song.hour {
        Hour::Mist => p.light.tone(0.94, 0.008, 0.02),
        Hour::Blaze => p.accent.tone(0.17, 0.05, 0.09),
        _ => p.deep.tone(0.12, 0.02, 0.06),
    }
}

pub fn ink(song: &Song) -> Lab {
    match song.hour {
        Hour::Mist => song.palette.deep.tone(0.27, 0.03, 0.06),
        _ => Lab::WHITE,
    }
}

pub type Part<'a> = (&'a str, f64, f64);

/// The number the song's name has, as a line's, before the first.
pub const NAME: usize = 1 << 40;

/// The song's name, as words sung at its start.
pub fn named(title: &str) -> Vec<Part<'_>> {
    let words = title.split_whitespace().enumerate();
    let timed = words.map(|(n, word)| {
        let from = 0.4 + 0.25 * n as f64;
        (word, from, from + 0.6)
    });
    timed.collect()
}

/// A line's phrases: broken at a comma, or where it is long.
pub fn phrases(parts: &[Part<'_>], most: usize) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    for (n, part) in parts.iter().enumerate() {
        let count = n + 1 - from;
        let rest = parts.len() - n - 1;
        let stop = part
            .0
            .ends_with([',', ';', '.', '!', '?', '\u{3001}', '\u{3002}']);
        if rest > 0 && (count >= most && rest >= 2 || stop && count >= 3 && rest >= 2) {
            out.push(from..n + 1);
            from = n + 1;
        }
    }
    out.push(from..parts.len());
    out
}

/// One word in its place: the middle of its letters, how large, and its
/// quarter turn.
struct Set {
    /// Which of the phrase's words it is.
    n: usize,
    text: String,
    at: Pos2,
    size: f32,
    turn: f32,
    hero: bool,
}

struct Letters<'a> {
    painter: &'a Painter,
    font: FontId,
}

impl Letters<'_> {
    /// (Letters one under another stand close, however tall their font's own
    /// rows are.)
    fn laid(&self, text: &str) -> Arc<Galley> {
        let mut format = TextFormat::simple(self.font.clone(), Color32::WHITE);
        format.line_height = Some(self.font.size * 1.08);
        let job = LayoutJob::single_section(text.to_string(), format);
        self.painter.layout_job(job)
    }

    fn bounds(&self, text: &str) -> Rect {
        self.laid(text).mesh_bounds
    }

    /// How wide and tall a word's own ink is, in letters of size 1.
    fn ink(&self, text: &str) -> Vec2 {
        self.bounds(text).size() / self.font.size
    }

    /// How much lower the middle of its ink is than a capital's, in letters
    /// of size 1: words side by side stand on one line by it.
    fn drop(&self, text: &str) -> f32 {
        (self.bounds(text).center().y - self.bounds("H").center().y) / self.font.size
    }
}

pub fn show(scene: &Scene<'_>) {
    let Scene {
        painter,
        area,
        song,
        at,
        ..
    } = *scene;
    let pale = song.hour == Hour::Mist;
    painter.rect_filled(area, 0.0, paper(song).rgb());
    let h = area.height();
    // A light from one side, its place the song's.
    let mut brush = Brush::new(scene.marks);
    let glow = song
        .palette
        .accent
        .tone(if pale { 0.86 } else { 0.42 }, 0.07, 0.16)
        .rgb();
    let from = area.min + area.size() * vec2(chance(song.seed + 11), chance(song.seed + 12));
    let strength = mix(0.35, 0.6, scene.bass);
    brush.glow(
        from,
        h * 1.25,
        if pale {
            faint(glow, strength)
        } else {
            light(glow, strength)
        },
    );
    brush.paint(painter);
    // The line sung now; before the first, the song's name.
    let (now, parts) = match scene.now {
        // (A line lights a little before it is sung: the one before stays
        // until then.)
        Some(now) => {
            let own = parts(&scene.lines[now]);
            let waits = now > 0 && own.first().is_some_and(|word| at + 0.05 < word.1);
            let before = parts(&scene.lines[now.saturating_sub(1)]);
            if waits && !before.is_empty() {
                (now - 1, before)
            } else {
                (now, own)
            }
        }
        None => (NAME, named(scene.title)),
    };
    if parts.is_empty() {
        return;
    }
    let phrases = phrases(&parts, 6);
    let current = phrases
        .iter()
        .rposition(|p| parts[p.start].1 <= at + 0.05)
        .unwrap_or(0);
    let shown = if scene.now.is_some() {
        left(&parts, at)
    } else {
        1.0
    };
    let phrase = &parts[phrases[current].clone()];
    let key = song
        .seed
        .wrapping_mul(17)
        .wrapping_add((now as u64).wrapping_mul(512) + current as u64 * 64);
    let start = phrase[0].1;
    let end = phrases.get(current + 1).map(|next| parts[next.start].1);
    let gone = end.map_or(0.0, |end| coming(at, end - 0.10, 0.10));
    let shown = shown * (1.0 - gone);
    let own = kept(
        painter,
        parts.iter().map(|part| part.0).collect::<String>().as_str(),
    );
    let set = Letters {
        painter,
        font: song.letters.font(own),
    };
    let words = fitted(
        &set,
        composed(&set, phrase, area, key, song.letters.size()),
        area,
    );
    // The view drifts, and comes nearer.
    let t = (at - start).clamp(0.0, 8.0) as f32;
    let drift = Vec2::angled(chance(key + 1) * std::f32::consts::TAU) * h * 0.003 * t;
    let near = 1.0 + 0.006 * t + 0.012 * scene.bass;
    let middle = area.center();
    let view = |at: Pos2| middle + (at - middle) * near + drift;
    drawings(scene, &words, key, start, shown, &view);
    let ink = ink(song).rgb();
    let tones = [
        song.palette
            .accent
            .tone(if pale { 0.50 } else { 0.82 }, 0.10, 0.18)
            .rgb(),
        song.palette
            .second
            .tone(if pale { 0.45 } else { 0.86 }, 0.07, 0.15)
            .rgb(),
    ];
    for word in &words {
        let n = word.n;
        let (_, from, to) = phrase[n];
        let come = coming(at + 0.05, from, if word.hero { 0.30 } else { 0.22 });
        if come <= 0.0 {
            continue;
        }
        let sung = 1.0 - coming(at, to, 0.6);
        let galley = set.laid(&word.text);
        let bounds = galley.mesh_bounds;
        let scale = word.size / set.font.size * near * mix(1.12, 1.0, come);
        let color = if word.hero {
            ink
        } else {
            tones[(chance(key + 20 + n as u64) * 1.99) as usize].lerp_to_gamma(ink, 0.35 * sung)
        };
        let mut shape =
            TextShape::new(pos2(0.0, 0.0), galley, color).with_override_text_color(color);
        shape.transform(egui::emath::TSTransform::from_scaling(scale));
        let way = Vec2::angled(word.turn);
        let off = bounds.center().to_vec2() * scale;
        let rise = vec2(0.0, h * 0.02 * (1.0 - come));
        shape.pos = view(word.at) + rise - way * off.x + way.rot90() * off.y;
        let shape = shape
            .with_angle(word.turn)
            .with_opacity_factor(shown * come);
        if word.hero && !pale {
            // It shines.
            halo(painter, &shape, tones[0], h * 0.0042, 0.020 + 0.022 * sung);
        }
        painter.add(shape);
    }
}

fn halo(painter: &Painter, shape: &TextShape, color: Color32, out: f32, strength: f32) {
    for (reach, part) in [(1.0, 1.0), (2.4, 0.8), (4.6, 0.55), (7.5, 0.3)] {
        for way in 0..12 {
            let way =
                Vec2::angled((way as f32 + reach) * std::f32::consts::TAU / 12.0) * out * reach;
            let mut under = shape.clone();
            under.pos += way;
            let shown = under.opacity_factor * strength * part;
            let under = under.with_override_text_color(light(color, 1.0));
            painter.add(under.with_opacity_factor(shown));
        }
    }
}

/// The phrase's words in their places: the hero, and the others about it.
fn composed(set: &Letters<'_>, phrase: &[Part<'_>], area: Rect, key: u64, size: f32) -> Vec<Set> {
    let (w, h) = (area.width(), area.height());
    let joined = phrase.iter().all(|part| unspaced(part.0));
    // (Chinese and Japanese are written downwards too; Thai is not.)
    let upright = |text: &str| {
        text.chars()
            .all(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'))
    };
    let weight = |part: &Part<'_>| {
        let long = (part.2 - part.1).min(1.4) as f32;
        long + 0.10
            * part.0.chars().filter(|c| c.is_alphanumeric()).count() as f32
            * if joined { 3.0 } else { 1.0 }
    };
    let hero = (0..phrase.len())
        .max_by(|a, b| weight(&phrase[*a]).total_cmp(&weight(&phrase[*b])))
        .unwrap_or(0);
    // (A comma as large as a word looks a mistake.)
    let bare = |word: &str| {
        let stops = [',', ';', '.', '\u{3001}', '\u{3002}'];
        let bare = word.trim_end_matches(stops);
        if bare.is_empty() { word } else { bare }.to_string()
    };
    let words: Vec<String> = phrase.iter().map(|part| bare(part.0)).collect();
    let inks: Vec<Vec2> = words
        .iter()
        .map(|word| set.ink(word).max(vec2(0.05, 0.05)))
        .collect();
    let drops: Vec<f32> = words.iter().map(|word| set.drop(word)).collect();
    let mut out: Vec<Set> = Vec::new();
    let mut put = |n: usize, at: Pos2, size: f32, turn: f32, text: Option<String>| {
        out.push(Set {
            n,
            text: text.unwrap_or_else(|| words[n].clone()),
            at,
            size,
            turn,
            hero: n == hero,
        });
    };
    let small = h * 0.105 * size;
    let kind = if phrase.len() == 1 {
        0
    } else {
        (chance(key + 2) * 3.99) as usize
    };
    match kind {
        1 => {
            // The hero stands on end at one side; the others beside it, each
            // on a row of its own, in from the edge by steps.
            let left = chance(key + 3) < 0.6;
            let (text, size, wide, turn) = if upright(&words[hero]) {
                let text: Vec<String> = words[hero].chars().map(|c| c.to_string()).collect();
                let count = text.len() as f32;
                let size = (h * 0.80 / count / 1.12).min(h * 0.34);
                (Some(text.join("\n")), size, size, 0.0)
            } else {
                let ink = inks[hero];
                let size = (h * 0.82 / ink.x).min(w * 0.24 / ink.y);
                (
                    None,
                    size,
                    size * ink.y,
                    if left { -1.0 } else { 1.0 } * std::f32::consts::FRAC_PI_2,
                )
            };
            let x = if left {
                area.left() + w * 0.10 + wide / 2.0
            } else {
                area.right() - w * 0.10 - wide / 2.0
            };
            let from = if left {
                x + wide / 2.0 + w * 0.05
            } else {
                area.left() + w * 0.10
            };
            let to = if left {
                area.right() - w * 0.08
            } else {
                x - wide / 2.0 - w * 0.05
            };
            let others = phrase.len() - 1;
            let step = (h * 0.74 / others as f32).min(h * 0.20);
            let mut y = area.center().y - step * (others as f32 - 1.0) / 2.0;
            let lean = mix(0.0, 0.10, chance(key + 4)) * w;
            for (n, ink) in inks.iter().enumerate() {
                if n == hero {
                    put(n, pos2(x, area.center().y), size, turn, text.clone());
                    continue;
                }
                let row = if n < hero { n } else { n - 1 };
                let indent = lean * row as f32;
                let tall = step * mix(0.52, 0.80, chance(key + 30 + n as u64));
                let size = (tall / 0.74).min((to - from - indent).max(w * 0.1) / ink.x);
                put(
                    n,
                    pos2(from + indent + ink.x * size / 2.0, y),
                    size,
                    0.0,
                    None,
                );
                y += step;
            }
        }
        2 => {
            // Down by steps from one corner towards the other.
            let count = phrase.len();
            let down = chance(key + 3) < 0.75;
            let sizes: Vec<f32> = (0..count)
                .map(|n| {
                    let most = if n == hero {
                        h * 0.30
                    } else {
                        h * mix(0.10, 0.15, chance(key + 40 + n as u64))
                    };
                    (most / 0.74).min(w * if n == hero { 0.62 } else { 0.40 } / inks[n].x)
                })
                .collect();
            let talls: Vec<f32> = (0..count)
                .map(|n| sizes[n] * inks[n].y + h * 0.045)
                .collect();
            let whole: f32 = talls.iter().sum();
            let fit = (h * 0.84 / whole).min(1.0);
            let mut y = area.center().y - whole * fit / 2.0;
            for n in 0..count {
                let t = n as f32 / (count - 1).max(1) as f32;
                let size = sizes[n] * fit;
                let wide = inks[n].x * size;
                let (from, to) = (area.left() + w * 0.08, area.right() - w * 0.08 - wide);
                let x = mix(from, to, if down { t } else { 1.0 - t });
                put(
                    n,
                    pos2(x + wide / 2.0, y + talls[n] * fit / 2.0),
                    size,
                    0.0,
                    None,
                );
                y += talls[n] * fit;
            }
        }
        3 => {
            // The hero in the middle, the others along two arcs above and
            // under it.
            let size = (w * 0.66 / inks[hero].x).min(h * 0.34 / 0.74);
            put_arcs(&mut put, &inks, &drops, hero, area, size, small, key);
        }
        _ => {
            // The hero from edge to edge; what comes before over its left,
            // what comes after under its right.
            let size = (w * 0.84 / inks[hero].x)
                .min(h * if phrase.len() == 1 { 0.62 } else { 0.42 } / 0.74);
            let tall = inks[hero].y * size;
            let wide = inks[hero].x * size;
            let gap = h * 0.045;
            let up = chance(key + 5) * 0.10 * h;
            let centre = area.center() + vec2(0.0, up - 0.05 * h);
            let row = |range: std::ops::Range<usize>| {
                let space = small * 0.30;
                let whole: f32 = range
                    .clone()
                    .map(|n| inks[n].x * small + space)
                    .sum::<f32>()
                    - space;
                (whole, space)
            };
            let mut side = |range: std::ops::Range<usize>, over: bool| {
                if range.is_empty() {
                    return;
                }
                let (whole, space) = row(range.clone());
                let fit = (w * 0.84 / whole).min(1.0);
                let y = if over {
                    centre.y - tall / 2.0 - gap - small * 0.36
                } else {
                    centre.y + tall / 2.0 + gap + small * 0.36
                };
                let mut x = if over {
                    centre.x - wide / 2.0
                } else {
                    centre.x + wide / 2.0 - whole * fit
                };
                x = x
                    .max(area.left() + w * 0.08)
                    .min(area.right() - w * 0.08 - whole * fit);
                for n in range {
                    let long = inks[n].x * small * fit;
                    let y = y + drops[n] * small * fit;
                    put(n, pos2(x + long / 2.0, y), small * fit, 0.0, None);
                    x += long + space * fit;
                }
            };
            side(0..hero, true);
            side(hero + 1..phrase.len(), false);
            put(hero, centre, size, 0.0, None);
        }
    }
    out.sort_by_key(|set| set.n);
    out
}

/// All of it in the window, smaller if it has to be.
fn fitted(set: &Letters<'_>, mut words: Vec<Set>, area: Rect) -> Vec<Set> {
    let mut whole = Rect::NOTHING;
    for word in &words {
        let size = set.ink(&word.text) * word.size;
        let own = Rect::from_center_size(pos2(0.0, 0.0), size);
        let turned = own.rotate_bb(egui::emath::Rot2::from_angle(word.turn));
        whole = whole.union(turned.translate(word.at.to_vec2()));
    }
    // (Nothing to be seen in it: letters without ink.)
    if !whole.is_positive() {
        return words;
    }
    let room = area.shrink2(area.size() * vec2(0.055, 0.065));
    let fit = (room.width() / whole.width()).min(room.height() / whole.height());
    let fit = fit.min(1.0);
    // (Moved only as far as it is out.)
    let centre = within(whole.center(), whole.size() * fit, room);
    for word in &mut words {
        word.at = centre + (word.at - whole.center()) * fit;
        word.size *= fit;
    }
    words
}

#[allow(clippy::too_many_arguments)]
fn put_arcs(
    put: &mut impl FnMut(usize, Pos2, f32, f32, Option<String>),
    inks: &[Vec2],
    drops: &[f32],
    hero: usize,
    area: Rect,
    size: f32,
    small: f32,
    key: u64,
) {
    let h = area.height();
    let centre = area.center();
    put(hero, centre, size, 0.0, None);
    let least = h * mix(0.9, 1.4, chance(key + 6));
    for (range, up) in [(0..hero, -1.0f32), (hero + 1..inks.len(), 1.0)] {
        if range.is_empty() {
            continue;
        }
        let whole = |small: f32| {
            let words = range.clone().map(|n| inks[n].x + 0.34);
            (words.sum::<f32>() - 0.34) * small
        };
        let small = small * (area.width() * 0.80 / whole(small)).min(1.0);
        let (space, whole) = (small * 0.34, whole(small));
        // (Flat enough that its ends stay near the hero.)
        let deep = h * 0.09;
        let round = least.max((whole * whole / 4.0 + deep * deep) / (2.0 * deep));
        let mut along = -whole / 2.0;
        // (Clear of the hero at the arc's ends too.)
        let half = (whole / 2.0).min(round * 0.9);
        let sag = round - (round * round - half * half).sqrt();
        let off = inks[hero].y * size / 2.0 + h * 0.085 + sag;
        for n in range {
            let long = inks[n].x * small;
            let turn = (along + long / 2.0) / round;
            let way = Vec2::angled(turn - std::f32::consts::FRAC_PI_2);
            let middle = centre
                + vec2(
                    0.0,
                    up * off + round * if up < 0.0 { 1.0 } else { -1.0 } * 1.0,
                );
            let at = if up < 0.0 {
                middle + way * round
            } else {
                middle + vec2(way.x, -way.y) * round
            };
            let turn = if up < 0.0 { turn } else { -turn };
            let at = at - Vec2::angled(turn).rot90() * drops[n] * small;
            put(n, at, small, turn, None);
            along += long + space;
        }
    }
}

/// Line drawings about the words, drawing themselves as the phrase begins.
fn drawings(
    scene: &Scene<'_>,
    words: &[Set],
    key: u64,
    start: f64,
    shown: f32,
    view: &impl Fn(Pos2) -> Pos2,
) {
    let Scene {
        painter,
        area,
        song,
        at,
        bass,
        ..
    } = *scene;
    let (w, h) = (area.width(), area.height());
    let pale = song.hour == Hour::Mist;
    let tone = |n: u64| {
        let p = &song.palette;
        let own = if chance(key + n) < 0.6 {
            p.accent
        } else {
            p.second
        };
        own.tone(if pale { 0.62 } else { 0.72 }, 0.08, 0.17).rgb()
    };
    let hero = words
        .iter()
        .find(|word| word.hero)
        .map_or(area.center(), |word| word.at);
    let wide = (h * 0.0024).max(1.2);
    let t = (at - start) as f32;
    let drawn = |n: u64| coming(at, start - 0.1 + 0.35 * f64::from(chance(key + n)), 0.9);
    let line = |points: Vec<Pos2>, thick: f32, color: Color32| {
        painter.add(Shape::line(
            points.into_iter().map(view).collect(),
            Stroke::new(thick, color),
        ));
    };
    let arc = |centre: Pos2, round: f32, from: f32, far: f32, thick: f32, color: Color32| {
        let steps = ((round * far.abs() / 9.0) as usize).clamp(6, 200);
        let point = |n: usize| centre + Vec2::angled(from + far * n as f32 / steps as f32) * round;
        line((0..=steps).map(point).collect(), thick, color);
    };
    let tau = std::f32::consts::TAU;
    for n in 0..7u64 {
        let k = n * 12 + 100;
        let come = drawn(k);
        if come <= 0.0 {
            continue;
        }
        let color = faint(tone(k + 1), shown * mix(0.42, 0.92, chance(key + k + 2)));
        let spot = area.min
            + area.size()
                * vec2(
                    mix(0.08, 0.92, chance(key + k + 3)),
                    mix(0.10, 0.90, chance(key + k + 4)),
                );
        let size = h * mix(0.08, 0.22, chance(key + k + 5));
        match (chance(key + k + 6) * 7.99) as usize {
            0 => {
                // A large ring about the hero, a bead going round it.
                let round = h * mix(0.30, 0.52, chance(key + k + 7)) * mix(1.0, 1.03, bass);
                let from = chance(key + k + 8) * tau;
                arc(hero, round, from, tau * come, wide, color);
                let bead = hero + Vec2::angled(from + tau * come + 0.35 * t) * round;
                painter.circle_filled(view(bead), h * 0.0062, color);
            }
            1 => {
                // Open arcs, one inside the other, turning against each other.
                for ring in 0..3 {
                    let turn = chance(key + k + 7) * tau
                        + t * 0.25 * if ring % 2 == 0 { 1.0 } else { -1.0 };
                    arc(
                        spot,
                        size * (1.0 + 0.32 * ring as f32),
                        turn,
                        tau * mix(0.35, 0.7, chance(key + k + ring + 8)) * come,
                        wide * mix(1.0, 2.2, chance(key + k + ring)),
                        color,
                    );
                }
            }
            2 => {
                // A frame, its corners first.
                let frame = Rect::from_center_size(
                    hero,
                    vec2(
                        w * mix(0.45, 0.8, chance(key + k + 7)),
                        h * mix(0.45, 0.78, chance(key + k + 8)),
                    ),
                );
                let arm = mix(0.04, 0.5, smooth(0.35, 1.0, come));
                for (corner, x, y) in [
                    (frame.left_top(), 1.0, 1.0),
                    (frame.right_top(), -1.0, 1.0),
                    (frame.right_bottom(), -1.0, -1.0),
                    (frame.left_bottom(), 1.0, -1.0),
                ] {
                    let across = corner + vec2(x * frame.width() * arm, 0.0);
                    let down = corner + vec2(0.0, y * frame.height() * arm);
                    line(vec![across, corner, down], wide, color);
                }
            }
            3 => {
                // Slanting strokes in a block.
                let count = 9;
                for stroke in 0..count {
                    let part = smooth(
                        stroke as f32 / count as f32 * 0.7,
                        stroke as f32 / count as f32 * 0.7 + 0.3,
                        come,
                    );
                    let x = spot.x + size * 0.22 * (stroke as f32 - count as f32 / 2.0);
                    line(
                        vec![
                            pos2(x, spot.y + size * 0.5),
                            pos2(x + size * 0.5 * part, spot.y + size * 0.5 - size * part),
                        ],
                        wide * 1.4,
                        color,
                    );
                }
            }
            4 => {
                // A thread from one side to a point near the hero.
                let from = pos2(
                    if spot.x < hero.x {
                        area.left()
                    } else {
                        area.right()
                    },
                    spot.y,
                );
                let to = hero + (spot - hero) * 0.55;
                let bend = pos2(mix(from.x, to.x, 0.6), from.y);
                let point = |n: usize| {
                    let t = n as f32 / 40.0 * come;
                    from.lerp(bend, t).lerp(bend.lerp(to, t), t)
                };
                let points: Vec<Pos2> = (0..=40).map(point).collect();
                let head = points[40];
                line(points, wide, color);
                painter.circle_stroke(view(head), h * 0.009, Stroke::new(wide, color));
                painter.circle_filled(view(head), h * 0.0035, color);
            }
            5 => {
                // A ruler, its marks one after another.
                let count = 25;
                for mark in 0..(count as f32 * come) as usize {
                    let x = spot.x + (mark as f32 - count as f32 / 2.0) * size * 0.14;
                    let tall = size * if mark % 6 == 0 { 0.30 } else { 0.14 };
                    line(vec![pos2(x, spot.y), pos2(x, spot.y + tall)], wide, color);
                }
            }
            6 => {
                // Crosses in rows.
                for cross in 0..12 {
                    let part = smooth(cross as f32 / 16.0, cross as f32 / 16.0 + 0.25, come);
                    let at = spot
                        + vec2((cross % 4) as f32 - 1.5, (cross / 4) as f32 - 1.0) * size * 0.42;
                    let arm = size * 0.07 * part;
                    line(vec![at - vec2(arm, 0.0), at + vec2(arm, 0.0)], wide, color);
                    line(vec![at - vec2(0.0, arm), at + vec2(0.0, arm)], wide, color);
                }
            }
            _ => {
                // Arrow heads marching.
                for head in 0..5 {
                    let part = smooth(head as f32 / 8.0, head as f32 / 8.0 + 0.35, come);
                    let x = spot.x + size * 0.32 * head as f32 + size * 0.10 * (t * 1.4).sin();
                    let color = faint(color, part);
                    line(
                        vec![
                            pos2(x, spot.y - size * 0.34),
                            pos2(x + size * 0.24, spot.y),
                            pos2(x, spot.y + size * 0.34),
                        ],
                        wide * 1.5,
                        color,
                    );
                }
            }
        }
    }
    // Dust, and small four-pointed lights.
    let mut brush = Brush::new(scene.marks);
    for n in 0..70u64 {
        let k = song.seed.wrapping_add(n * 8 + 40_000);
        let way =
            Vec2::angled(chance(k) * tau) * (at * 0.004 * f64::from(0.4 + chance(k + 1))) as f32;
        let place = vec2(
            (chance(k + 2) + way.x).rem_euclid(1.0),
            (chance(k + 3) + way.y).rem_euclid(1.0),
        );
        let place = view(area.min + area.size() * place);
        let turn = (at * (0.8 + 1.4 * f64::from(chance(k + 4))) + n as f64).sin() as f32;
        let color = tone(200 + n);
        if n % 9 == 0 {
            let ray = h * mix(0.008, 0.017, chance(k + 5)) * (0.75 + 0.25 * turn);
            for arm in 0..4 {
                let way = Vec2::angled(arm as f32 * tau / 4.0);
                let side = way.rot90() * ray * 0.13;
                let lit = faint(color, 0.85);
                brush.quad(
                    [place + side, place + way * ray, place - side, place],
                    [lit, lit, lit, lit],
                );
            }
        } else {
            brush.disc(
                place,
                h * mix(0.0008, 0.0021, chance(k + 5)),
                faint(color, 0.35 + 0.25 * turn),
            );
        }
    }
    brush.paint(painter);
}

#[cfg(test)]
mod tests {
    use super::super::ink::contrast;
    use super::super::song::some_songs;
    use super::*;

    #[test]
    fn the_words_can_be_read_as_they_move() {
        for song in some_songs() {
            let found = contrast(ink(&song).rgb(), paper(&song).rgb());
            assert!(found >= 7.0, "{found}: {:?}", song.palette);
        }
    }

    /// A word said twice in a phrase keeps its own moment, whichever of the
    /// two is the large one and however they are laid.
    #[test]
    fn a_word_said_twice_is_itself_each_time() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));
        let ctx = egui::Context::default();
        let _fonts = crate::theme::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter();
            let font = FontId::proportional(200.0);
            let set = Letters { painter, font };
            for (hero, long) in [(0, [1.2, 0.2, 0.3]), (2, [0.3, 0.2, 1.2])] {
                let words = ["you", "and", "you"];
                let phrase: Vec<Part<'_>> = (0..3)
                    .map(|n| (words[n], n as f64, n as f64 + long[n]))
                    .collect();
                for key in 0..60 {
                    let sets = fitted(&set, composed(&set, &phrase, area, key * 97, 1.0), area);
                    let order: Vec<usize> = sets.iter().map(|set| set.n).collect();
                    assert_eq!(order, [0, 1, 2]);
                    for one in &sets {
                        assert_eq!(one.hero, one.n == hero);
                        assert!(area.contains(one.at));
                    }
                    let other = 2 - hero;
                    assert!(sets[hero].size > sets[other].size, "the large one is it");
                }
            }
        });
        output.textures_delta.clear();
    }
}
