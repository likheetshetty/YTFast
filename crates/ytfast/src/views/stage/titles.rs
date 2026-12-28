//! Moving words: each phrase a small poster that builds itself as it is
//! sung. A poster is a few parts put together: how its words lie, how they
//! come, how their letters are dressed, what is drawn about them, its colours
//! and how it takes the last one's place. There are few of each, but they
//! multiply; the phrase chooses among them, so a chorus comes back as itself.
//! (The way JIZURA has of building lyric videos, in small: ideas only.)

use egui::epaint::Vertex;
use egui::{Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, TextureId, Vec2, pos2, vec2};

use super::ink::{Brush, Lab, chance, contrast, faint, smooth};
use super::song::{Song, seed};
use super::verse::{kept, small_print};
use super::{Scene, left, parts, unspaced};
use crate::motion::mix;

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

/// A poster's colours: its ground, its letters, what stands out, and a second
/// ground with the letters that go on it.
#[derive(Clone, Copy)]
struct Tone {
    ground: Color32,
    ink: Color32,
    pop: Color32,
    other: Color32,
    on_other: Color32,
}

/// The song's four grounds, flat and strong, from its cover.
fn tones(song: &Song) -> [Tone; 4] {
    let p = &song.palette;
    let dark = p.deep.tone(0.17, 0.02, 0.07);
    let vivid = p.accent.tone(0.50, 0.13, 0.23);
    let pale = p.light.tone(0.94, 0.008, 0.03);
    let mid = p.second.tone(0.38, 0.08, 0.16);
    let bright = p.accent.tone(0.82, 0.12, 0.19);
    let [d, v, l, m] = [dark, vivid, pale, mid].map(Lab::rgb);
    let tone = |ground, ink, pop: Lab, other, on_other| Tone {
        ground,
        ink,
        pop: pop.rgb(),
        other,
        on_other,
    };
    [
        tone(d, l, bright, v, l),
        tone(v, l, p.deep.tone(0.20, 0.03, 0.08), d, l),
        tone(l, d, vivid, v, l),
        tone(m, l, bright, l, d),
    ]
}

pub fn ink(song: &Song) -> Lab {
    Lab::of(tones(song)[0].ink)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lay {
    /// Rows as wide as each other.
    Stack,
    Stairs,
    /// The ground in two halves, the letters changing where they cross.
    Split,
    Panels,
    /// One word as large as it goes, leaning.
    Giant,
    Curve,
    Tiles,
    /// One word a row, underlined, beside the song's time.
    Column,
    Ring,
    Echo,
    /// One word on end, the others beside it.
    Down,
    /// In a corner, before the first letter as large as the window.
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Enter {
    Stamp,
    Rise,
    Drop,
    Slide,
    Type,
    Flip,
    Swing,
    Scatter,
    Stretch,
    Fold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dress {
    Plain,
    /// A solid shadow to one side.
    Shade,
    /// Its foot in another colour.
    Halves,
    Outline,
    /// Two colours out of place behind it.
    Ghosts,
    /// One word, the longest sung, in the colour that stands out.
    Key,
    /// Each letter on a block.
    Blocks,
    /// Cut across, its two parts apart.
    Sliced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Draw {
    Nothing,
    Dots,
    Rays,
    Rings,
    Bars,
    Crosses,
    Lines,
    Confetti,
}

const LAYS: [Lay; 12] = [
    Lay::Stack,
    Lay::Stairs,
    Lay::Split,
    Lay::Panels,
    Lay::Giant,
    Lay::Curve,
    Lay::Tiles,
    Lay::Column,
    Lay::Ring,
    Lay::Echo,
    Lay::Down,
    Lay::Corner,
];
const ENTERS: [Enter; 10] = [
    Enter::Stamp,
    Enter::Rise,
    Enter::Drop,
    Enter::Slide,
    Enter::Type,
    Enter::Flip,
    Enter::Swing,
    Enter::Scatter,
    Enter::Stretch,
    Enter::Fold,
];
const DRESSES: [Dress; 8] = [
    Dress::Plain,
    Dress::Shade,
    Dress::Halves,
    Dress::Outline,
    Dress::Ghosts,
    Dress::Key,
    Dress::Blocks,
    Dress::Sliced,
];
const DRAWS: [Draw; 8] = [
    Draw::Nothing,
    Draw::Dots,
    Draw::Rays,
    Draw::Rings,
    Draw::Bars,
    Draw::Crosses,
    Draw::Lines,
    Draw::Confetti,
];

impl Lay {
    fn suits(self, count: usize) -> bool {
        match self {
            Self::Stairs | Self::Column | Self::Tiles => (2..=6).contains(&count),
            Self::Panels => (2..=4).contains(&count),
            Self::Ring | Self::Down => (2..=5).contains(&count),
            Self::Curve => count >= 2,
            Self::Stack | Self::Split | Self::Giant | Self::Echo | Self::Corner => true,
        }
    }
}

fn of<T: Copy>(all: &[T], n: u64) -> T {
    all[(chance(n) * (all.len() as f32 - 0.01)) as usize]
}

/// A letter's shape in the font's picture, and where it is in its word (in
/// letters of size 1, from where the word stands on its line).
struct Glyph {
    place: Rect,
    from: Pos2,
    to: Pos2,
}

/// A word as its letters' shapes.
struct Word {
    glyphs: Vec<Glyph>,
    /// Where its ink is.
    ink: Rect,
}

/// Every letter in the font's own picture, laid out before any is drawn: the
/// picture may grow meanwhile, and all are found by its size.
fn words(p: &Painter, font: &FontId, texts: &[String]) -> Vec<Word> {
    let galleys: Vec<_> = texts
        .iter()
        .map(|text| p.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE))
        .collect();
    let picture = p.ctx().fonts(|fonts| fonts.font_image_size());
    let picture = vec2(picture[0] as f32, picture[1] as f32);
    let word = |galley: &std::sync::Arc<egui::Galley>| {
        let mut glyphs = Vec::new();
        for placed in &galley.rows {
            let base = placed.row.glyphs.first().map_or(0.0, |glyph| glyph.pos.y);
            for four in placed.row.visuals.mesh.vertices.as_chunks::<4>().0 {
                let far =
                    |a: &&Vertex, b: &&Vertex| (a.pos.x + a.pos.y).total_cmp(&(b.pos.x + b.pos.y));
                let (Some(lo), Some(hi)) = (four.iter().min_by(far), four.iter().max_by(far))
                else {
                    continue;
                };
                let at = |pos: Pos2| pos2(pos.x, pos.y - base) / font.size;
                glyphs.push(Glyph {
                    place: Rect::from_min_max(at(lo.pos), at(hi.pos)),
                    from: (lo.uv.to_vec2() / picture).to_pos2(),
                    to: (hi.uv.to_vec2() / picture).to_pos2(),
                });
            }
        }
        let mut ink = Rect::NOTHING;
        for glyph in &glyphs {
            ink = ink.union(glyph.place);
        }
        if !ink.is_positive() {
            ink = Rect::from_min_size(pos2(0.0, -0.7), vec2(0.3, 0.7));
        }
        Word { glyphs, ink }
    };
    galleys.iter().map(word).collect()
}

/// One word in its place: the middle of its ink, how large, and its turn.
#[derive(Clone, Copy)]
struct Set {
    at: Pos2,
    size: f32,
    turn: f32,
}

/// How far a letter, or a word, is from its place.
#[derive(Clone, Copy)]
struct Off {
    by: Vec2,
    scale: Vec2,
    turn: f32,
    shown: f32,
}

const THERE: Off = Off {
    by: Vec2::ZERO,
    scale: Vec2::splat(1.0),
    turn: 0.0,
    shown: 1.0,
};

/// A spring let go at 0, on its way to 1.
fn spring(t: f32, pace: f32, damping: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let swing = pace * (1.0 - damping * damping).sqrt();
    let left = (-damping * pace * t).exp();
    1.0 - left * ((swing * t).cos() + damping * pace / swing * (swing * t).sin())
}

impl Enter {
    /// The word itself, `t` seconds from when it is sung.
    fn word(self, t: f32, key: u64) -> Off {
        let side = if chance(key) < 0.5 { -1.0 } else { 1.0 };
        let quick = 1.0 - (1.0 - (t / 0.16).clamp(0.0, 1.0)).powi(3);
        let shown = smooth(0.0, 0.05, t);
        match self {
            Self::Stamp => Off {
                scale: Vec2::splat(
                    mix(1.75, 1.0, quick) - 0.05 * (-9.0 * t).exp() * (30.0 * t).sin(),
                ),
                turn: side * 0.10 * (1.0 - quick),
                shown,
                ..THERE
            },
            Self::Slide => Off {
                by: vec2(side * 1.6 * (1.0 - spring(t, 17.0, 0.72)), 0.0),
                scale: vec2(1.0 + 0.7 * (1.0 - quick), 1.0),
                shown,
                ..THERE
            },
            Self::Stretch => Off {
                scale: vec2(mix(2.6, 1.0, spring(t, 20.0, 0.62)), 1.0),
                shown,
                ..THERE
            },
            _ => THERE,
        }
    }

    /// Its letter at `x` of the word (0 to 1), after the word's own.
    fn letter(self, t: f32, x: f32, key: u64) -> Off {
        let t = t - 0.13 * x;
        let come = spring(t, 18.0, 0.58);
        let shown = smooth(0.0, 0.06, t);
        let odd = |k: u64| chance(key + k) - 0.5;
        match self {
            Self::Stamp | Self::Slide | Self::Stretch => THERE,
            Self::Rise => Off {
                by: vec2(0.0, 0.85 * (1.0 - come)),
                shown,
                ..THERE
            },
            Self::Drop => Off {
                by: vec2(0.0, come - 1.0),
                turn: odd(1) * (1.0 - come),
                shown,
                ..THERE
            },
            Self::Type => Off {
                shown: if t > 0.0 { 1.0 } else { 0.0 },
                ..THERE
            },
            Self::Flip => Off {
                scale: vec2(1.0, come),
                shown,
                ..THERE
            },
            Self::Swing => Off {
                turn: -1.5 * (1.0 - come),
                shown,
                ..THERE
            },
            Self::Scatter => Off {
                by: vec2(odd(2) * 3.2, odd(3) * 2.6) * (1.0 - come),
                turn: odd(4) * 3.0 * (1.0 - come),
                shown,
                ..THERE
            },
            Self::Fold => Off {
                scale: vec2(come, 1.0),
                shown,
                ..THERE
            },
        }
    }
}

/// Letters put in one mesh: the whole poster's are drawn at once.
struct Sheet {
    mesh: Mesh,
}

/// A path letters lie along: a wave over the window, or a ring.
#[derive(Clone, Copy)]
enum Way {
    Wave {
        from: Pos2,
        long: f32,
        high: f32,
        turns: f32,
        phase: f32,
    },
    Ring {
        middle: Pos2,
        round: f32,
        turn: f32,
    },
}

impl Way {
    /// Where it is so far along, and which way it goes there.
    fn at(self, x: f32) -> (Pos2, f32) {
        match self {
            Self::Wave {
                from,
                long,
                high,
                turns,
                phase,
            } => {
                let a = x / long * turns + phase;
                let slope = high * a.cos() * turns / long;
                (from + vec2(x, high * a.sin()), slope.atan())
            }
            Self::Ring {
                middle,
                round,
                turn,
            } => {
                let a = turn + x / round;
                (
                    middle + Vec2::angled(a) * round,
                    a + std::f32::consts::FRAC_PI_2,
                )
            }
        }
    }
}

impl Sheet {
    fn new() -> Self {
        Self {
            mesh: Mesh::with_texture(TextureId::default()),
        }
    }

    /// One letter: about its own middle first, then with its word.
    /// `colours`: over and under `cut` (from its top, 0 to 1 of the ink), the
    /// lower part moved by `slip`.
    #[allow(clippy::too_many_arguments)]
    fn letter(
        &mut self,
        word: &Word,
        glyph: &Glyph,
        set: Set,
        whole: Off,
        own: Off,
        away: Vec2,
        colours: [Color32; 2],
        cut: f32,
        slip: f32,
    ) {
        let shown = whole.shown * own.shown;
        if shown <= 0.004 {
            return;
        }
        let middle = word.ink.center();
        let own_middle = glyph.place.center();
        let (s1, c1) = own.turn.sin_cos();
        let (s2, c2) = (set.turn + whole.turn).sin_cos();
        let to = |at: Pos2, slip: f32| {
            let q = (at - own_middle) * own.scale;
            let q = vec2(q.x * c1 - q.y * s1, q.x * s1 + q.y * c1);
            let q = (q + (own_middle - middle) + own.by) * whole.scale + whole.by + vec2(slip, 0.0);
            let q = q * set.size;
            set.at + vec2(q.x * c2 - q.y * s2, q.x * s2 + q.y * c2) + away
        };
        let line = (word.ink.top() + word.ink.height() * cut)
            .clamp(glyph.place.top(), glyph.place.bottom());
        let across = |y: f32| egui::remap(y, glyph.place.y_range(), glyph.from.y..=glyph.to.y);
        for (top, foot, color, slip) in [
            (glyph.place.top(), line, colours[0], -slip),
            (line, glyph.place.bottom(), colours[1], slip),
        ] {
            if foot - top < 1e-4 {
                continue;
            }
            let color = faint(color, shown);
            let n = self.mesh.vertices.len() as u32;
            for (x, u) in [
                (glyph.place.left(), glyph.from.x),
                (glyph.place.right(), glyph.to.x),
            ] {
                for y in [top, foot] {
                    self.mesh.vertices.push(Vertex {
                        pos: to(pos2(x, y), slip),
                        uv: pos2(u, across(y)),
                        color,
                    });
                }
            }
            self.mesh.add_triangle(n, n + 1, n + 2);
            self.mesh.add_triangle(n + 2, n + 1, n + 3);
        }
    }

    fn paint(self, p: &Painter) {
        p.add(Shape::mesh(self.mesh));
    }
}

/// A phrase's poster: its parts, and its words in their places.
struct Poster {
    lay: Lay,
    enter: Enter,
    dress: Dress,
    draw: Draw,
    tone: Tone,
    sets: Vec<Set>,
    /// The word of the phrase that counts.
    hero: usize,
    key: u64,
}

/// The rows of words whose widest is least, `rows` of them.
fn broken(wide: &[f32], space: f32, rows: usize) -> Vec<std::ops::Range<usize>> {
    let long = |r: std::ops::Range<usize>| {
        wide[r.clone()].iter().sum::<f32>() + space * (r.len() - 1) as f32
    };
    let mut most = wide.iter().copied().fold(0.0, f32::max);
    loop {
        let mut out: Vec<std::ops::Range<usize>> = Vec::new();
        let mut from = 0;
        for n in 1..=wide.len() {
            if n == wide.len() || long(from..n + 1) > most * 1.0001 {
                out.push(from..n);
                from = n;
            }
        }
        if out.len() <= rows.max(1) {
            return out;
        }
        most *= 1.06;
    }
}

const SPACE: f32 = 0.26;
/// How far a ring of words is from its middle, in the window's height.
const ROUND: f32 = 0.345;

/// Where each word goes, all of them in the window.
fn placed(lay: Lay, words: &[Word], hero: usize, joined: bool, area: Rect, key: u64) -> Vec<Set> {
    let (w, h) = (area.width(), area.height());
    let c = area.center();
    let space = if joined { 0.02 } else { SPACE };
    let wide: Vec<f32> = words.iter().map(|word| word.ink.width()).collect();
    // The height of a row: its capitals', and a little for what hangs.
    let tall = words
        .iter()
        .map(|word| word.ink.height())
        .fold(0.4, f32::max);
    let count = words.len();
    let mut sets = vec![
        Set {
            at: c,
            size: 1.0,
            turn: 0.0
        };
        count
    ];
    // A row of words from `x`, their feet on one line.
    let lower = |n: usize| words[n].ink.center().y;
    let row = |sets: &mut Vec<Set>, range: std::ops::Range<usize>, x: f32, foot: f32, size: f32| {
        let mut x = x;
        for n in range {
            sets[n] = Set {
                at: pos2(x + wide[n] * size / 2.0, foot + lower(n) * size),
                size,
                turn: 0.0,
            };
            x += (wide[n] + space) * size;
        }
    };
    let long = |r: std::ops::Range<usize>| {
        wide[r.clone()].iter().sum::<f32>() + space * (r.len() - 1) as f32
    };
    // Rows about the middle, each as wide as `room` or as large as the rest.
    let block = |sets: &mut Vec<Set>, room: Rect, rows: usize, even: bool, side: f32| {
        let ranges = broken(&wide, space, rows);
        let least = ranges
            .iter()
            .map(|r| room.width() / long(r.clone()))
            .fold(f32::MAX, f32::min);
        let sizes: Vec<f32> = ranges
            .iter()
            .map(|r| {
                if even {
                    least
                } else {
                    room.width() / long(r.clone())
                }
            })
            .map(|size| size.min(room.height() * 0.62 / tall))
            .collect();
        let gap = 0.20;
        let whole: f32 = sizes.iter().map(|size| size * (tall + gap)).sum::<f32>()
            - gap * sizes[sizes.len() - 1];
        let fit = (room.height() / whole).min(1.0);
        let mut top = room.center().y - whole * fit / 2.0;
        for (range, size) in ranges.into_iter().zip(sizes) {
            let size = size * fit;
            let over = room.width() - long(range.clone()) * size;
            let highest = range
                .clone()
                .map(|n| words[n].ink.top())
                .fold(f32::MAX, f32::min);
            row(
                sets,
                range,
                room.left() + over * side,
                top - highest * size,
                size,
            );
            top += (tall + gap) * size;
        }
    };
    let inner = area.shrink2(vec2(w * 0.09, h * 0.13));
    match lay {
        Lay::Stack => block(&mut sets, inner, count.div_ceil(2).min(4), false, 0.0),
        Lay::Split => block(
            &mut sets,
            inner.shrink2(vec2(w * 0.05, h * 0.05)),
            count.div_ceil(3).clamp(1, 3),
            true,
            0.5,
        ),
        Lay::Echo => block(
            &mut sets,
            inner.shrink2(vec2(0.0, h * 0.20)),
            count.div_ceil(4).max(1),
            true,
            0.5,
        ),
        Lay::Corner => {
            let room = Rect::from_min_max(
                pos2(area.left() + w * 0.07, area.top() + h * 0.36),
                pos2(area.left() + w * 0.80, area.bottom() - h * 0.12),
            );
            block(&mut sets, room, count.div_ceil(2).min(3), true, 0.0);
        }
        Lay::Tiles => {
            block(
                &mut sets,
                inner.shrink2(vec2(w * 0.08, h * 0.02)),
                count.div_ceil(2).min(3),
                true,
                0.5,
            );
            for (n, set) in sets.iter_mut().enumerate() {
                set.size *= 0.86;
                set.turn = (chance(key + n as u64 * 3 + 60) - 0.5) * 0.12;
            }
        }
        Lay::Column => {
            let size = (h * 0.76 / count as f32 / (tall + 0.22))
                .min(w * 0.50 / wide.iter().copied().fold(0.1, f32::max));
            let step = size * (tall + 0.24);
            let first = c.y - step * (count - 1) as f32 / 2.0;
            for n in 0..count {
                let at = pos2(
                    area.left() + w * 0.09 + wide[n] * size / 2.0,
                    first + step * n as f32 + (lower(n) + 0.35) * size,
                );
                sets[n] = Set {
                    at,
                    size,
                    turn: 0.0,
                };
            }
        }
        Lay::Stairs => {
            let up = if chance(key + 61) < 0.62 { -1.0 } else { 1.0 };
            let all: f32 = wide.iter().sum::<f32>() + 0.10 * (count - 1) as f32;
            let size = (w * 0.84 / all).min(h * 0.80 / (count as f32 * (tall + 0.12)));
            let step = (size * (tall + 0.16)).min(h * 0.76 / count as f32);
            let mut x = c.x - all * size / 2.0;
            for n in 0..count {
                let y = c.y + up * (n as f32 - (count - 1) as f32 / 2.0) * step;
                sets[n] = Set {
                    at: pos2(x + wide[n] * size / 2.0, y + (lower(n) + 0.35) * size),
                    size,
                    turn: 0.0,
                };
                x += (wide[n] + 0.10) * size;
            }
        }
        Lay::Panels => {
            let edges = panels(&wide, area);
            for n in 0..count {
                let room = edges[n + 1] - edges[n];
                let room = (room - w * 0.075).max(room * 0.5);
                let size = (room / wide[n]).min(h * 0.30 / tall);
                sets[n] = Set {
                    at: pos2((edges[n] + edges[n + 1]) / 2.0, c.y),
                    size,
                    turn: 0.0,
                };
            }
            // (All of a size, but for one much shorter.)
            let least = sets.iter().map(|set| set.size).fold(f32::MAX, f32::min);
            sets.iter_mut()
                .for_each(|set| set.size = set.size.min(least * 1.5));
        }
        Lay::Giant => {
            let lean =
                mix(0.07, 0.17, chance(key + 62)) * if chance(key + 63) < 0.7 { -1.0 } else { 1.0 };
            let size = (w * 0.76 / wide[hero])
                .min(h * if count == 1 { 0.62 } else { 0.46 } / words[hero].ink.height());
            sets[hero] = Set {
                at: c,
                size,
                turn: lean,
            };
            let (way, down) = (
                Vec2::angled(lean),
                Vec2::angled(lean + std::f32::consts::FRAC_PI_2),
            );
            let half = vec2(wide[hero], words[hero].ink.height()) * size / 2.0;
            let small = h * 0.092;
            for (range, up, from) in [(0..hero, -1.0f32, -half.x), (hero + 1..count, 1.0, half.x)] {
                if range.is_empty() {
                    continue;
                }
                let small = small.min(w * 0.72 / long(range.clone()));
                let mut x = if up < 0.0 {
                    from
                } else {
                    from - long(range.clone()) * small
                };
                for n in range {
                    let at = c
                        + way * (x + wide[n] * small / 2.0)
                        + down * (up * (half.y + small * 0.72) + (lower(n) + 0.35) * small);
                    sets[n] = Set {
                        at,
                        size: small,
                        turn: lean,
                    };
                    x += (wide[n] + space) * small;
                }
            }
        }
        Lay::Down => {
            let at_left = chance(key + 64) < 0.55;
            let size = (h * 0.80 / wide[hero]).min(w * 0.26 / words[hero].ink.height());
            let thick = words[hero].ink.height() * size;
            let side = |x: f32| {
                if at_left {
                    area.left() + x
                } else {
                    area.right() - x
                }
            };
            sets[hero] = Set {
                at: pos2(side(w * 0.10 + thick / 2.0), c.y),
                size,
                turn: if at_left { -1.0 } else { 1.0 } * std::f32::consts::FRAC_PI_2,
            };
            let others: Vec<usize> = (0..count).filter(|n| *n != hero).collect();
            let room = w * 0.78 - thick;
            let widest = others.iter().map(|n| wide[*n]).fold(0.1, f32::max);
            let small = (room / widest)
                .min(h * 0.74 / others.len() as f32 / (tall + 0.2))
                .min(h * 0.26);
            let step = small * (tall + 0.24);
            for (k, n) in others.iter().enumerate() {
                let x = w * 0.15 + thick + wide[*n] * small / 2.0;
                let y = c.y + (k as f32 - (others.len() - 1) as f32 / 2.0) * step;
                sets[*n] = Set {
                    at: pos2(side(x), y + (lower(*n) + 0.35) * small),
                    size: small,
                    turn: 0.0,
                };
            }
        }
        Lay::Ring => {
            // (Round once at most: a long line's words are smaller.)
            let others = (0..count).filter(|n| *n != hero);
            let all: f32 = others.map(|n| wide[n] + 0.5).sum();
            let small = (h * 0.115).min(std::f32::consts::TAU * h * ROUND * 0.94 / all.max(0.1));
            for (n, set) in sets.iter_mut().enumerate() {
                set.size = if n == hero {
                    (h * 0.50 / wide[n]).min(h * 0.24 / words[n].ink.height())
                } else {
                    small
                };
            }
        }
        Lay::Curve => {
            let size = (w * 0.86 / long(0..count)).min(h * 0.24);
            sets.iter_mut().for_each(|set| set.size = size);
        }
    }
    // Whatever was asked, all of it is in the window.
    let mut whole = Rect::NOTHING;
    for (set, word) in sets.iter().zip(words) {
        let own = Rect::from_center_size(Pos2::ZERO, word.ink.size() * set.size);
        whole = whole.union(
            own.rotate_bb(egui::emath::Rot2::from_angle(set.turn))
                .translate(set.at.to_vec2()),
        );
    }
    let room = area.shrink2(vec2(w * 0.035, h * 0.045));
    let fit = (room.width() / whole.width())
        .min(room.height() / whole.height())
        .min(1.0);
    let to = super::ink::within(whole.center(), whole.size() * fit, room);
    for set in &mut sets {
        set.at = to + (set.at - whole.center()) * fit;
        set.size *= fit;
    }
    sets
}

/// The edges of slanted panels, each as wide as its word asks.
fn panels(wide: &[f32], area: Rect) -> Vec<f32> {
    let (from, room) = (area.left() + area.width() * 0.035, area.width() * 0.93);
    let own: Vec<f32> = wide.iter().map(|wide| wide.max(0.8) + 0.7).collect();
    let all: f32 = own.iter().sum();
    let mut edges = vec![from];
    for own in own {
        edges.push(edges[edges.len() - 1] + own / all * room);
    }
    edges
}

impl Poster {
    fn new(
        song: &Song,
        phrase: &[Part<'_>],
        words: &[Word],
        area: Rect,
        before: Option<u64>,
        // Which of the song's phrases it is, one after another.
        nth: usize,
    ) -> Self {
        let text: String = phrase.iter().map(|part| part.0).collect();
        // (By what it says: the same words are the same poster.)
        let key = seed(&text.to_lowercase()) ^ song.seed.rotate_left(17);
        let pick = |key: u64| {
            (0..24)
                .map(|n| of(&LAYS, key.wrapping_add(n * 31)))
                .find(|lay| lay.suits(phrase.len()))
                .unwrap_or(Lay::Stack)
        };
        let mut lay = pick(key);
        // (Never the same two in a row.)
        if before.is_some_and(|before| before != key && pick(before) == lay) {
            lay = pick(key.wrapping_add(977));
        }
        let weight = |part: &Part<'_>| {
            (part.2 - part.1).min(1.4) as f32
                + 0.12 * part.0.chars().filter(|c| c.is_alphanumeric()).count() as f32
        };
        let hero = (0..phrase.len())
            .max_by(|a, b| weight(&phrase[*a]).total_cmp(&weight(&phrase[*b])))
            .unwrap_or(0);
        // The song keeps to a few ways of dressing and of coming.
        let song_has = |n: u64, few: u64| {
            song.seed
                .wrapping_add(n * 101 + (chance(key + n) * few as f32) as u64 * 13)
        };
        let mut dress = of(&DRESSES, song_has(3, 4));
        // (Not where the two would lie on each other's colours.)
        let clash = match lay {
            Lay::Split | Lay::Panels | Lay::Tiles => {
                matches!(dress, Dress::Blocks | Dress::Outline | Dress::Halves)
            }
            Lay::Corner => dress == Dress::Blocks,
            _ => false,
        };
        if clash {
            dress = Dress::Plain;
        }
        let tones = tones(song);
        // (Two and two by turns: the next one's is always another.)
        let ground = nth % 2 + 2 * usize::from(chance(key + 5) < 0.5);
        let joined = phrase.iter().all(|part| unspaced(part.0));
        Self {
            lay,
            enter: of(&ENTERS, song_has(4, 4)),
            dress,
            draw: of(&DRAWS, song_has(6, 5)),
            tone: tones[ground],
            sets: placed(lay, words, hero, joined, area, key),
            hero,
            key,
        }
    }
}

/// Letters that come and turn one by one: of the scripts whose letters stand
/// alone.
fn alone(text: &str) -> bool {
    text.chars().all(|c| matches!(c, '\0'..='\u{52f}' | '\u{1e00}'..='\u{20ff}' | '\u{3000}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{ff00}'..='\u{ffef}'))
}

pub fn show(scene: &Scene<'_>) {
    let Scene {
        painter: p,
        area,
        song,
        at,
        ..
    } = *scene;
    // The line sung now; before the first, the song's name. (A line lights a
    // little before it is sung: the one before stays until then.)
    let (mut line, mut all) = match scene.now {
        Some(now) => (now, parts(&scene.lines[now])),
        None => (NAME, named(scene.title)),
    };
    let earlier = |line: usize| {
        let before = (0..line.min(scene.lines.len())).rev();
        before
            .map(|n| (n, parts(&scene.lines[n])))
            .find(|(_, parts)| !parts.is_empty())
    };
    if line != NAME
        && (all.is_empty() || all.first().is_some_and(|word| at + 0.05 < word.1))
        && let Some(before) = earlier(line)
    {
        (line, all) = before;
    }
    if all.is_empty() {
        p.rect_filled(area, 0.0, tones(song)[0].ground);
        return;
    }
    let ranges = phrases(&all, 5);
    let current = ranges
        .iter()
        .rposition(|r| all[r.start].1 <= at + 0.05)
        .unwrap_or(0);
    let phrase = all[ranges[current].clone()].to_vec();
    // The phrase before it, and the one after.
    let before: Option<Vec<Part<'_>>> = if current > 0 {
        Some(all[ranges[current - 1].clone()].to_vec())
    } else {
        let line = if line == NAME { None } else { earlier(line) };
        line.map(|(_, parts)| {
            let last = phrases(&parts, 5).pop().unwrap_or(0..parts.len());
            parts[last].to_vec()
        })
    };
    let next: Option<Vec<Part<'_>>> = ranges
        .get(current + 1)
        .map(|r| all[r.clone()].to_vec())
        .or_else(|| {
            let from = if line == NAME { 0 } else { line + 1 };
            let parts = scene
                .lines
                .get(from..)?
                .iter()
                .map(parts)
                .find(|parts| !parts.is_empty())?;
            let first = phrases(&parts, 5)[0].clone();
            Some(parts[first].to_vec())
        });
    let shown = if scene.now.is_some() {
        left(&phrase, at)
    } else {
        1.0
    };
    let lines = scene.lines.iter().take(if line == NAME { 0 } else { line });
    let earlier = lines.map(parts).filter(|parts| !parts.is_empty());
    let nth = earlier.map(|parts| phrases(&parts, 5).len()).sum::<usize>() + current + 1;
    let nth = if line == NAME { 0 } else { nth };
    poster(scene, &phrase, before.as_deref(), shown, nth);
    // The next one's ground takes its place just before it is sung.
    let Some(next) = next else { return };
    let last = phrase[phrase.len() - 1].1 + 0.16;
    let until = next[0].1 - 0.03;
    let from = (until - 0.24).max(last.min(until - 0.10));
    let t = ((at - from) / (until - from)) as f32;
    if t > 0.0 {
        let texts = bare(&next);
        let font = song.letters.font(kept(p, &texts.concat()));
        let words = words(p, &font, &texts);
        let coming = Poster::new(
            song,
            &next,
            &words,
            area,
            Some(key_of(song, &phrase)),
            nth + 1,
        );
        wipe(p, area, coming.tone.ground, coming.key, t.min(1.0));
    }
}

fn key_of(song: &Song, phrase: &[Part<'_>]) -> u64 {
    let text: String = phrase.iter().map(|part| part.0).collect();
    seed(&text.to_lowercase()) ^ song.seed.rotate_left(17)
}

/// The words as they are set. (A comma as large as a word looks a mistake.)
fn bare(phrase: &[Part<'_>]) -> Vec<String> {
    let stops = [',', ';', '.', '\u{3001}', '\u{3002}'];
    let bare = |part: &Part<'_>| {
        let bare = part.0.trim_end_matches(stops);
        if bare.is_empty() { part.0 } else { bare }.to_string()
    };
    phrase.iter().map(bare).collect()
}

/// The next ground comes over the last one: in from a side, slanted, opening
/// from the middle, in strips, or at once.
fn wipe(p: &Painter, area: Rect, color: Color32, key: u64, t: f32) {
    let t = t * t * (3.0 - 2.0 * t);
    let (w, h) = (area.width(), area.height());
    let mut brush = Mesh::default();
    let mut quad = |corners: [Pos2; 4]| {
        let n = brush.vertices.len() as u32;
        for corner in corners {
            brush.colored_vertex(corner, color);
        }
        brush.add_triangle(n, n + 1, n + 2);
        brush.add_triangle(n, n + 2, n + 3);
    };
    let side = chance(key + 71) < 0.5;
    match (chance(key + 70) * 4.99) as u32 {
        0 => {
            let lean = h * 0.35;
            let x = mix(-lean, w, t);
            let (a, b) = (area.left() - 1.0, area.left() + x);
            let (top, foot) = (area.top(), area.bottom());
            let flip = |at: Pos2| {
                if side {
                    at
                } else {
                    pos2(area.left() + area.right() - at.x, at.y)
                }
            };
            quad(
                [
                    pos2(a - lean, top),
                    pos2(b + lean, top),
                    pos2(b, foot),
                    pos2(a - lean, foot),
                ]
                .map(flip),
            );
        }
        1 => {
            let round = area.size().length() / 2.0 * t;
            for n in 0..48 {
                let at = |n: i32| {
                    area.center() + Vec2::angled(n as f32 / 48.0 * std::f32::consts::TAU) * round
                };
                quad([area.center(), at(n), at(n + 1), at(n + 1)]);
            }
        }
        2 => {
            const STRIPS: usize = 6;
            for n in 0..STRIPS {
                let late = n as f32 / STRIPS as f32 * 0.35;
                let own = ((t - late) / 0.65).clamp(0.0, 1.0) * w;
                let (top, foot) = (
                    area.top() + h * n as f32 / STRIPS as f32,
                    area.top() + h * (n + 1) as f32 / STRIPS as f32 + 0.5,
                );
                let from = if (n % 2 == 0) == side {
                    area.left()
                } else {
                    area.right() - own
                };
                quad([
                    pos2(from, top),
                    pos2(from + own, top),
                    pos2(from + own, foot),
                    pos2(from, foot),
                ]);
            }
        }
        3 => {
            let tall = h * t;
            let top = if side {
                area.top()
            } else {
                area.bottom() - tall
            };
            quad([
                pos2(area.left(), top),
                pos2(area.right(), top),
                pos2(area.right(), top + tall),
                pos2(area.left(), top + tall),
            ]);
        }
        _ => {
            if t > 0.55 {
                quad([
                    area.left_top(),
                    area.right_top(),
                    area.right_bottom(),
                    area.left_bottom(),
                ]);
            }
        }
    }
    p.add(Shape::mesh(brush));
}

fn poster(
    scene: &Scene<'_>,
    phrase: &[Part<'_>],
    before: Option<&[Part<'_>]>,
    shown: f32,
    nth: usize,
) {
    let Scene {
        painter: p,
        area,
        song,
        at,
        bass,
        ..
    } = *scene;
    let texts = bare(phrase);
    let whole: String = phrase
        .iter()
        .map(|part| part.0)
        .collect::<Vec<_>>()
        .join(" ");
    let font = song.letters.font(kept(p, &whole));
    let words = words(p, &font, &texts);
    let it = Poster::new(
        song,
        phrase,
        &words,
        area,
        before.map(|before| key_of(song, before)),
        nth,
    );
    let Tone {
        ground,
        ink,
        pop,
        other,
        on_other,
    } = it.tone;
    p.rect_filled(area, 0.0, ground);
    let (w, h) = (area.width(), area.height());
    let start = phrase[0].1;
    let age = (at - start).max(0.0) as f32;
    drawn(scene, &it, age);
    let t_of = |n: usize| (at - phrase[n].1 + 0.05) as f32;
    // (It leans in with the bass, and nothing more: the words are at rest.)
    let near = 1.0 + 0.012 * bass + 0.004 * age.min(6.0);
    let view = |set: Set| Set {
        at: area.center() + (set.at - area.center()) * near,
        size: set.size * near,
        ..set
    };
    // What the words lie on.
    let mut under = Brush::new(scene.marks);
    let mut half: Option<Rect> = None;
    match it.lay {
        Lay::Split => {
            let across = chance(it.key + 72) < 0.6;
            let open = 1.0 - (1.0 - (age / 0.22).min(1.0)).powi(3);
            let side = if across {
                Rect::from_min_max(pos2(area.right() - w * 0.5 * open, area.top()), area.max)
            } else {
                Rect::from_min_max(pos2(area.left(), area.bottom() - h * 0.5 * open), area.max)
            };
            under.block(side, other, other);
            half = Some(side);
        }
        Lay::Panels => {
            let wide: Vec<f32> = words.iter().map(|word| word.ink.width()).collect();
            let edges = panels(&wide, area);
            let lean = |n: usize| {
                if n == 0 || n == words.len() {
                    0.0
                } else {
                    w * 0.022 * if n.is_multiple_of(2) { -1.0 } else { 1.0 }
                }
            };
            let (top, foot, gap) = (area.top() + h * 0.07, area.bottom() - h * 0.07, w * 0.0045);
            for n in 0..words.len() {
                let come = spring(t_of(n) + 0.06, 22.0, 0.75);
                if come <= 0.0 {
                    continue;
                }
                let (a, b) = (edges[n] + gap, edges[n + 1] - gap);
                let (la, lb) = (lean(n), lean(n + 1));
                let away = h * 0.10 * (1.0 - come) * if n % 2 == 0 { -1.0 } else { 1.0 };
                let corners = [
                    pos2(a + la, top + away),
                    pos2(b + lb, top + away),
                    pos2(b - lb, foot + away),
                    pos2(a - la, foot + away),
                ];
                if n % 2 == 1 {
                    under.quad(corners, [faint(other, come); 4]);
                }
                let rim = faint(ink, 0.9 * come);
                for k in 0..4 {
                    let (from, to) = (corners[k], corners[(k + 1) % 4]);
                    let side = (to - from).normalized().rot90() * h * 0.0016;
                    under.ribbon([(from, side, rim), (to, side, rim)].into_iter());
                }
            }
        }
        Lay::Tiles => {
            for (n, set) in it.sets.iter().enumerate() {
                let come = it.enter.word(t_of(n), it.key + n as u64);
                let open = spring(t_of(n), 24.0, 0.66);
                if open <= 0.0 {
                    continue;
                }
                let set = view(*set);
                let size =
                    (words[n].ink.size() + vec2(0.36, 0.34)) * set.size * vec2(open.max(0.0), 1.0);
                let (x, y) = (
                    Vec2::angled(set.turn) * size.x / 2.0,
                    Vec2::angled(set.turn + std::f32::consts::FRAC_PI_2) * size.y / 2.0,
                );
                let color = if n % 2 == 0 { other } else { ink };
                let at = set.at + come.by * set.size;
                under.quad([at - x - y, at + x - y, at + x + y, at - x + y], [color; 4]);
            }
        }
        Lay::Column => {
            let line = h * 0.0045;
            for (n, set) in it.sets.iter().enumerate() {
                let drawn = 1.0 - (1.0 - ((t_of(n) - 0.05) / 0.25).clamp(0.0, 1.0)).powi(3);
                let set = view(*set);
                let left = set.at.x - words[n].ink.width() * set.size / 2.0;
                let y = set.at.y
                    + (words[n].ink.bottom().max(0.06) - words[n].ink.center().y) * set.size;
                for k in 0..2 {
                    let y = y + set.size * 0.09 + line * 2.6 * k as f32;
                    let end = left + words[n].ink.width() * set.size * drawn;
                    under.quad(
                        [
                            pos2(left, y),
                            pos2(end, y),
                            pos2(end, y + line),
                            pos2(left, y + line),
                        ],
                        [pop; 4],
                    );
                }
            }
        }
        Lay::Stairs => {
            let line = h * 0.0024;
            for (n, set) in it.sets.iter().enumerate() {
                let drawn = 1.0 - (1.0 - (t_of(n) / 0.25).clamp(0.0, 1.0)).powi(3);
                let set = view(*set);
                let wide = (words[n].ink.width() + 0.10) * set.size;
                let left = set.at.x - wide / 2.0;
                let foot = set.at.y + (0.14 - words[n].ink.center().y) * set.size;
                under.quad(
                    [
                        pos2(left, foot),
                        pos2(left + wide * drawn, foot),
                        pos2(left + wide * drawn, foot + line),
                        pos2(left, foot + line),
                    ],
                    [pop; 4],
                );
                if let Some(next) = it
                    .sets
                    .get(n + 1)
                    .filter(|_| drawn >= 1.0 && n + 1 < it.sets.len() && t_of(n + 1) > 0.0)
                {
                    let next = view(*next);
                    let to = next.at.y + (0.14 - words[n + 1].ink.center().y) * next.size;
                    let x = left + wide;
                    under.quad(
                        [
                            pos2(x, foot.min(to)),
                            pos2(x + line, foot.min(to)),
                            pos2(x + line, foot.max(to) + line),
                            pos2(x, foot.max(to) + line),
                        ],
                        [pop; 4],
                    );
                }
            }
        }
        _ => {}
    }
    under.paint(p);
    // The first letter, as large as the window, behind a corner's words.
    if it.lay == Lay::Corner
        && let Some(glyph) = words[0].glyphs.first()
    {
        let one = Word {
            glyphs: Vec::new(),
            ink: glyph.place,
        };
        let size = (h * 0.92 / glyph.place.height()).min(w * 0.52 / glyph.place.width());
        let set = Set {
            at: pos2(area.right() - w * 0.27, area.center().y),
            size: size * near,
            turn: 0.0,
        };
        let mut sheet = Sheet::new();
        let come = Off {
            shown: smooth(0.0, 0.25, age),
            by: vec2(0.0, 0.05 * (1.0 - spring(age, 9.0, 0.9))),
            ..THERE
        };
        // (Never in the words' own colour.)
        let color = if contrast(ink, other) > 3.0 {
            other
        } else {
            ground.lerp_to_gamma(ink, 0.16)
        };
        sheet.letter(
            &one,
            glyph,
            set,
            come,
            THERE,
            Vec2::ZERO,
            [color; 2],
            1.0,
            0.0,
        );
        sheet.paint(p);
    }
    let write = |p: &Painter, main: Color32, flip: bool| {
        let mut sheet = Sheet::new();
        if it.lay == Lay::Echo {
            // Rows of itself over and under it, fainter as they go.
            let tall = it
                .sets
                .iter()
                .zip(&words)
                .map(|(set, word)| word.ink.height() * set.size)
                .fold(0.0, f32::max);
            let rows = it
                .sets
                .iter()
                .map(|set| (set.at.y / 4.0) as i32)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                .clamp(1, 3) as f32;
            for k in [3, 2, 1] {
                for way in [-1.0, 1.0] {
                    let come = spring(age - 0.05 * k as f32, 14.0, 0.8);
                    let away = vec2(
                        w * 0.012 * way * (k as f32) * (at * 0.7).sin() as f32,
                        way * k as f32 * tall * rows * 1.16 * come,
                    );
                    for (n, word) in words.iter().enumerate() {
                        let own = Off {
                            shown: if t_of(n) > 0.0 {
                                0.40 / k as f32 * come
                            } else {
                                0.0
                            },
                            ..THERE
                        };
                        for glyph in &word.glyphs {
                            sheet.letter(
                                word,
                                glyph,
                                view(it.sets[n]),
                                own,
                                THERE,
                                away,
                                [main; 2],
                                1.0,
                                0.0,
                            );
                        }
                    }
                }
            }
        }
        let mut along = 0.0;
        let total: f32 = words
            .iter()
            .enumerate()
            .map(|(n, word)| (word.ink.width() + SPACE) * it.sets[n].size)
            .sum::<f32>();
        let ring_long: f32 = words
            .iter()
            .enumerate()
            .filter(|(n, _)| *n != it.hero)
            .map(|(n, word)| (word.ink.width() + 0.5) * it.sets[n].size)
            .sum();
        for (n, word) in words.iter().enumerate() {
            let set = view(it.sets[n]);
            let t = t_of(n);
            let hero = n == it.hero;
            let path = match it.lay {
                Lay::Curve => Some(Way::Wave {
                    from: pos2(area.center().x - total / 2.0, area.center().y),
                    long: w,
                    high: h * mix(0.10, 0.19, chance(it.key + 73)),
                    turns: mix(2.6, 6.2, chance(it.key + 74)),
                    phase: std::f32::consts::TAU * chance(it.key + 75) + 0.10 * age,
                }),
                Lay::Ring if !hero => {
                    let round = h * ROUND;
                    let turn = -std::f32::consts::FRAC_PI_2 - ring_long / round / 2.0 + 0.05 * age;
                    Some(Way::Ring {
                        middle: area.center(),
                        round,
                        turn,
                    })
                }
                _ => None,
            };
            let step = (word.ink.width()
                + if path.is_some() && it.lay == Lay::Ring {
                    0.5
                } else {
                    SPACE
                })
                * it.sets[n].size;
            let from = along;
            if path.is_some() {
                along += step;
            }
            if t <= 0.0 {
                continue;
            }
            // What it is written with.
            let own = match it.lay {
                Lay::Panels if n % 2 == 1 => on_other,
                Lay::Tiles => {
                    if n % 2 == 0 {
                        on_other
                    } else {
                        ground
                    }
                }
                _ => main,
            };
            let own = if it.dress == Dress::Key
                && hero
                && !flip
                && !matches!(it.lay, Lay::Panels | Lay::Tiles)
            {
                pop
            } else {
                own
            };
            let whole = it.enter.word(t, it.key + n as u64);
            let whole = Off {
                shown: whole.shown * shown,
                ..whole
            };
            let single = alone(&texts[n]);
            let mut put = |away: Vec2,
                           colours: [Color32; 2],
                           cut: f32,
                           slip: f32,
                           strong: f32,
                           blocks: Option<Color32>| {
                for (g, glyph) in word.glyphs.iter().enumerate() {
                    let x = if single {
                        (glyph.place.center().x - word.ink.left()) / word.ink.width().max(0.01)
                    } else {
                        0.0
                    };
                    let own_key = it.key.wrapping_add((n * 40 + g) as u64 * 9);
                    let mut letter = if single {
                        it.enter.letter(t, x, own_key)
                    } else {
                        Enter::Rise.letter(t, 0.0, own_key)
                    };
                    let mut set = set;
                    let mut whole = Off {
                        shown: whole.shown * strong,
                        ..whole
                    };
                    let mut mid = word.ink;
                    if let Some(path) = path {
                        // Each letter on the path by itself.
                        let x = from + (glyph.place.center().x - word.ink.left()) * it.sets[n].size;
                        let (spot, turn) = path.at(x);
                        set.at = spot
                            + Vec2::angled(turn).rot90()
                                * -(glyph.place.center().y + 0.35)
                                * set.size
                                * -1.0;
                        set.turn = turn;
                        mid = glyph.place;
                        whole.by *= 0.4;
                        letter.by *= 0.6;
                    }
                    let one = Word {
                        glyphs: Vec::new(),
                        ink: mid,
                    };
                    if let Some(block) = blocks {
                        let grown = glyph.place.expand2(vec2(0.05, 0.0));
                        let tile = Glyph {
                            place: Rect::from_x_y_ranges(grown.x_range(), word.ink.y_range())
                                .expand(0.07),
                            from: Pos2::ZERO,
                            to: Pos2::ZERO,
                        };
                        // (The picture's first corner is plain white.)
                        sheet.letter(
                            &Word {
                                glyphs: Vec::new(),
                                ink: mid,
                            },
                            &tile,
                            set,
                            whole,
                            letter,
                            away,
                            [block; 2],
                            1.0,
                            0.0,
                        );
                        let _ = g;
                    } else {
                        sheet.letter(&one, glyph, set, whole, letter, away, colours, cut, slip);
                    }
                }
            };
            let em = set.size;
            match it.dress {
                Dress::Plain | Dress::Key => put(Vec2::ZERO, [own; 2], 1.0, 0.0, 1.0, None),
                Dress::Shade => {
                    let shade = if own == pop { other } else { pop };
                    for k in (1..=6).rev() {
                        put(
                            vec2(1.0, 1.0) * em * 0.014 * k as f32,
                            [shade; 2],
                            1.0,
                            0.0,
                            1.0,
                            None,
                        );
                    }
                    put(Vec2::ZERO, [own; 2], 1.0, 0.0, 1.0, None);
                }
                Dress::Halves => put(Vec2::ZERO, [own, pop], 0.58, 0.0, 1.0, None),
                Dress::Outline => {
                    let fill = if flip { other } else { ground };
                    for k in 0..12 {
                        put(
                            Vec2::angled(k as f32 / 12.0 * std::f32::consts::TAU) * em * 0.020,
                            [own; 2],
                            1.0,
                            0.0,
                            1.0,
                            None,
                        );
                    }
                    let inside = if hero { own } else { fill };
                    put(Vec2::ZERO, [inside; 2], 1.0, 0.0, 1.0, None);
                }
                Dress::Ghosts => {
                    let off = em * (0.030 + 0.012 * bass);
                    put(vec2(-off, off * 0.4), [pop; 2], 1.0, 0.0, 0.80, None);
                    put(vec2(off, -off * 0.4), [other; 2], 1.0, 0.0, 0.80, None);
                    put(Vec2::ZERO, [own; 2], 1.0, 0.0, 1.0, None);
                }
                Dress::Blocks => {
                    put(
                        Vec2::ZERO,
                        [other; 2],
                        1.0,
                        0.0,
                        1.0,
                        Some(if hero { pop } else { other }),
                    );
                    let on = if hero { ground } else { on_other };
                    put(Vec2::ZERO, [on; 2], 1.0, 0.0, 1.0, None);
                }
                Dress::Sliced => {
                    let slip = 0.035 + 0.05 * (-6.0 * t).exp();
                    put(Vec2::ZERO, [own; 2], 0.52, slip, 1.0, None);
                }
            }
        }
        sheet.paint(p);
    };
    match half {
        // Written twice, each time only where its ground is.
        Some(half) => {
            write(p, ink, false);
            let half = half.intersect(area);
            if half.is_positive() {
                let p = p.with_clip_rect(half);
                p.rect_filled(half, 0.0, other);
                write(&p, on_other, true);
            }
        }
        None => write(p, ink, false),
    }
    // Small print, as a poster has.
    let small = (h * 0.0155).max(9.0);
    let edge = vec2(w * 0.022, h * 0.030);
    let quiet = faint(ink, 0.72);
    let time = |s: f64| format!("{}:{:02}", s as u64 / 60, s as u64 % 60);
    p.galley(
        area.min + edge,
        small_print(p, &scene.title.to_uppercase(), small, w * 0.4, quiet),
        quiet,
    );
    let clock = small_print(p, &time(at.max(0.0)), small, w * 0.2, quiet);
    let place = pos2(area.right() - edge.x - clock.size().x, area.top() + edge.y);
    let clock_ink = if half.is_some_and(|half| half.contains(place)) {
        faint(on_other, 0.72)
    } else {
        quiet
    };
    p.galley(
        place,
        small_print(p, &time(at.max(0.0)), small, w * 0.2, clock_ink),
        clock_ink,
    );
}

/// What is drawn about the words, quiet and behind them.
fn drawn(scene: &Scene<'_>, it: &Poster, age: f32) {
    let Scene {
        painter: p,
        area,
        at,
        bass,
        ..
    } = *scene;
    let (w, h) = (area.width(), area.height());
    let mut brush = Brush::new(scene.marks);
    let key = it.key.wrapping_add(500);
    let come = 1.0 - (1.0 - (age / 0.45).min(1.0)).powi(3);
    let pop = it.tone.pop;
    let left = chance(key) < 0.5;
    let side = |x: f32| {
        if left {
            area.left() + x
        } else {
            area.right() - x
        }
    };
    match it.draw {
        Draw::Nothing => {}
        Draw::Dots => {
            for i in 0..22 {
                for j in 0..14 {
                    let far = (i as f32 + j as f32) / 30.0;
                    let r = h * 0.0095 * (1.0 - far * 1.25) * come * (1.0 + 0.35 * bass);
                    if r > 0.4 {
                        let x = (i as f32 + 0.5 * (j % 2) as f32) * h * 0.030;
                        brush.disc(
                            pos2(side(x), area.bottom() - j as f32 * h * 0.027),
                            r,
                            faint(pop, 0.75),
                        );
                    }
                }
            }
        }
        Draw::Rays => {
            for n in 0..44 {
                let a = (n as f32 + chance(key + n)) / 44.0 * std::f32::consts::TAU;
                let from = h * mix(0.62, 0.80, chance(key + n * 3)) * mix(1.25, 1.0, come);
                let way = Vec2::angled(a);
                let wide = way.rot90() * h * mix(0.0015, 0.0050, chance(key + n * 5));
                let color = faint(pop, 0.55 * come);
                let ends = [area.center() + way * from, area.center() + way * w];
                brush.quad(
                    [ends[0], ends[1] - wide, ends[1] + wide, ends[0]],
                    [Color32::TRANSPARENT, color, color, Color32::TRANSPARENT],
                );
            }
        }
        Draw::Rings => {
            let c = pos2(
                side(w * mix(0.15, 0.35, chance(key + 1))),
                area.top() + h * mix(0.25, 0.75, chance(key + 2)),
            );
            for n in 0..3 {
                let round = h * (0.24 + 0.15 * n as f32) * come * (1.0 + 0.02 * bass);
                let steps = 72;
                let turn = at as f32 * 0.12 * if n % 2 == 0 { 1.0 } else { -1.0 };
                let color = faint(pop, 0.60 - 0.14 * n as f32);
                brush.ribbon((0..=steps).map(|k| {
                    let way = Vec2::angled(
                        turn + k as f32 / steps as f32
                            * std::f32::consts::TAU
                            * if n == 1 { 0.72 } else { 1.0 },
                    );
                    (c + way * round, way * h * 0.0016, color)
                }));
            }
        }
        Draw::Bars => {
            for n in 0..9 {
                let tall = h
                    * mix(0.05, 0.34, chance(key + n * 3))
                    * come
                    * (0.85 + 0.35 * bass * chance(key + n * 7));
                let x = side(w * 0.02 + n as f32 * w * 0.018);
                let block = Rect::from_two_pos(
                    pos2(x, area.bottom()),
                    pos2(
                        x + w * 0.010 * if left { 1.0 } else { -1.0 },
                        area.bottom() - tall,
                    ),
                );
                brush.block(block, faint(pop, 0.8), faint(pop, 0.8));
            }
        }
        Draw::Crosses => {
            for i in 0..6 {
                for j in 0..4 {
                    let at = pos2(
                        side(w * 0.05 + i as f32 * h * 0.055),
                        area.top() + h * 0.12 + j as f32 * h * 0.055,
                    );
                    let r = h * 0.0085 * come;
                    let thin = h * 0.0013;
                    let color = faint(pop, 0.8);
                    brush.block(
                        Rect::from_center_size(at, vec2(2.0 * r, 2.0 * thin)),
                        color,
                        color,
                    );
                    brush.block(
                        Rect::from_center_size(at, vec2(2.0 * thin, 2.0 * r)),
                        color,
                        color,
                    );
                }
            }
        }
        Draw::Lines => {
            for n in 0..3 {
                let a = mix(-0.9, 0.9, chance(key + n * 11))
                    + if chance(key + n) < 0.3 { 1.2 } else { 0.0 };
                let c = area.center()
                    + vec2(
                        w * (chance(key + n * 13) - 0.5),
                        h * 0.7 * (chance(key + n * 17) - 0.5),
                    );
                let way = Vec2::angled(a) * w * come;
                let side = Vec2::angled(a).rot90() * h * 0.0014;
                let color = faint(pop, 0.65);
                brush.ribbon([(c - way, side, color), (c + way, side, color)].into_iter());
            }
        }
        Draw::Confetti => {
            for n in 0..34 {
                let own = key + n * 19;
                let fall = (chance(own) + at as f32 * mix(0.02, 0.06, chance(own + 1))).fract();
                let x = chance(own + 2) + 0.02 * (at as f32 * 1.3 + n as f32).sin();
                let place = area.min + vec2(w * x, h * fall);
                let turn = at as f32 * mix(-1.2, 1.2, chance(own + 3)) + n as f32;
                let size = h * mix(0.005, 0.011, chance(own + 4)) * come;
                let color = if n % 3 == 0 { it.tone.other } else { pop };
                brush.mark(
                    super::ink::Mark::Square,
                    place,
                    vec2(size, size * 0.55),
                    turn,
                    faint(color, 0.9),
                );
            }
        }
    }
    brush.paint(p);
}

#[cfg(test)]
mod tests {
    use super::super::song::some_songs;
    use super::*;

    #[test]
    fn every_poster_can_be_read() {
        for song in some_songs() {
            for tone in tones(&song) {
                for (ink, ground) in [(tone.ink, tone.ground), (tone.on_other, tone.other)] {
                    let found = contrast(ink, ground);
                    assert!(found >= 4.5, "{found}: {:?}", song.palette);
                }
            }
        }
    }

    /// Whatever the phrase, the way it lies and the window, every word is
    /// whole inside it, and a phrase is the same poster each time.
    #[test]
    fn every_word_lies_in_the_window() {
        let ctx = egui::Context::default();
        let _fonts = crate::theme::install(&ctx);
        let phrases = [
            vec!["Yes"],
            vec!["\u{200b}", "?"],
            vec!["Hold", "me"],
            vec!["Extraordinarily", "unbelievable", "misunderstandings"],
            vec!["Oooooooooooooooooooooooooooooooooooooooo", "I"],
            vec!["and", "I", "fall", "for", "you"],
            vec!["夜の街に", "光がとも", "る"],
            vec!["मुझे", "हूँ", "क्यूँ"],
        ];
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for size in [
                (960.0, 600.0),
                (1707.0, 1019.0),
                (3440.0, 1440.0),
                (700.0, 1300.0),
            ] {
                let area = Rect::from_min_size(pos2(0.0, 0.0), size.into());
                let window = area.expand(1.0);
                for phrase in &phrases {
                    let texts: Vec<String> = phrase.iter().map(|text| text.to_string()).collect();
                    let words = words(ui.painter(), &FontId::proportional(100.0), &texts);
                    for lay in LAYS {
                        for key in 0..8u64 {
                            let hero = key as usize % words.len();
                            let sets = placed(lay, &words, hero, false, area, key * 7);
                            for (set, word) in sets.iter().zip(&words) {
                                assert!(
                                    set.size.is_finite() && set.size > 0.0,
                                    "{lay:?} {phrase:?}"
                                );
                                if matches!(lay, Lay::Ring | Lay::Curve) {
                                    continue;
                                }
                                let own =
                                    Rect::from_center_size(Pos2::ZERO, word.ink.size() * set.size);
                                let turned = own.rotate_bb(egui::emath::Rot2::from_angle(set.turn));
                                let place = turned.translate(set.at.to_vec2());
                                assert!(
                                    window.contains_rect(place),
                                    "{lay:?} {phrase:?} {size:?} {place:?}"
                                );
                            }
                        }
                    }
                }
            }
        });
        output.textures_delta.clear();
    }

    /// Neighbours never have the same ground.
    #[test]
    fn the_next_poster_is_another_colour() {
        let ctx = egui::Context::default();
        let _fonts = crate::theme::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));
            for song in some_songs().iter().take(8) {
                let mut before = None;
                for (nth, text) in ["Turn", "the", "lights", "down", "low", "Turn"]
                    .iter()
                    .enumerate()
                {
                    let words = words(
                        ui.painter(),
                        &FontId::proportional(100.0),
                        &[text.to_string()],
                    );
                    let own = Poster::new(song, &[(text, 0.0, 1.0)], &words, area, None, nth);
                    assert_ne!(before, Some(own.tone.ground));
                    before = Some(own.tone.ground);
                }
            }
        });
        output.textures_delta.clear();
    }
}
