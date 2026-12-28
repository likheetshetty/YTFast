//! A night sky of the song's own: its stars, its milky way in the cover's
//! colours, turning slowly about a pole. Each line draws a constellation no
//! other line has, and goes to its place in the sky when the next one comes.

use std::sync::Arc;

use egui::epaint::TextShape;
use egui::{Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

use super::ink::{Brush, Lab, Mark, chance, faint, light, smooth, within};
use super::song::Song;
use super::titles::{NAME, Part, named, phrases};
use super::verse::kept;
use super::{Scene, coming, parts};
use crate::motion::mix;
use crate::theme::Letters;

pub fn paper(song: &Song) -> Lab {
    song.palette.deep.tone(0.11, 0.02, 0.055)
}

/// A star's own colour, by its warmth: most white, some blue, few amber.
fn warmth(n: u64) -> Color32 {
    let t = chance(n);
    let [cool, white, warm, amber] = [
        Color32::from_rgb(176, 204, 255),
        Color32::from_rgb(250, 250, 255),
        Color32::from_rgb(255, 238, 206),
        Color32::from_rgb(255, 200, 150),
    ];
    match t {
        t if t < 0.35 => cool.lerp_to_gamma(white, t / 0.35),
        t if t < 0.80 => white.lerp_to_gamma(warm, (t - 0.35) / 0.45),
        t => warm.lerp_to_gamma(amber, (t - 0.80) / 0.20),
    }
}

/// How far the ring about the star being sung goes, in the window's height.
const RING: f32 = 0.034;

/// The constellations made for the lines sung of late, for one size of
/// the window.
#[derive(Default)]
pub struct Figures(Option<Rect>, Vec<((usize, usize), Arc<Figure>)>);

impl Figures {
    fn get(&mut self, scene: &Scene<'_>, of: (usize, usize), parts: &[Part<'_>]) -> Arc<Figure> {
        const KEPT: usize = 16;
        if self.0 != Some(scene.area) {
            *self = Self(Some(scene.area), Vec::new());
        }
        if let Some((_, figure)) = self.1.iter().find(|(own, _)| *own == of) {
            return Arc::clone(figure);
        }
        let figure = Arc::new(Figure::new(scene, parts, of));
        self.1.truncate(KEPT - 1);
        self.1.insert(0, (of, Arc::clone(&figure)));
        figure
    }
}

pub fn show(scene: &Scene<'_>, figures: &mut Figures) {
    let Scene {
        painter,
        area,
        song,
        at,
        ..
    } = *scene;
    let mut brush = Brush::new(scene.marks);
    sky(&mut brush, scene);
    brush.paint(painter);
    /// Seen at once.
    const SEEN: usize = 8;
    // The newest first, a long line in parts, each a figure of its own.
    let mut sung: Vec<((usize, usize), Vec<Part<'_>>)> = Vec::new();
    let lines = scene.now.map_or(0..0, |now| 0..now + 1).rev();
    let lines = lines.map(|n| (n, parts(&scene.lines[n])));
    // (And before the first, the song's name.)
    for (n, parts) in lines.chain([(NAME, named(scene.title))]) {
        for (part, words) in phrases(&parts, 9).into_iter().enumerate().rev() {
            let begun = part == 0 || parts[words.start].1 <= at + 0.25;
            if begun && !words.is_empty() {
                sung.push(((n, part), parts[words].to_vec()));
            }
        }
        if sung.len() >= SEEN {
            break;
        }
    }
    sung.truncate(SEEN);
    // The ones before keep a small place in the sky, fainter with time.
    for (back, (of, words)) in sung.iter().enumerate().rev() {
        let figure = figures.get(scene, *of, words);
        let gone = match back {
            0 => 0.0,
            _ => {
                let next = sung[back - 1].1[0].1;
                smooth(0.0, 1.0, ((at - next + 0.3) / 1.4) as f32)
            }
        };
        let n = of.0 * 8 + of.1;
        let key = song.seed.wrapping_add(n as u64 * 8 + 5_000);
        let to = area.min + area.size() * vec2(mix(0.10, 0.90, chance(key)), away(chance(key + 1)));
        let from = area.center();
        let place = View {
            from,
            to: from.lerp(to, gone),
            scale: mix(1.0, 0.26 + 0.10 * chance(key + 2), gone),
            turn: gone * 1.6 * (chance(key + 3) - 0.5),
        };
        let shown = 1.0 - gone * mix(0.55, 0.93, back as f32 / 8.0);
        figure.paint(scene, place, shown, 1.0 - (gone * 3.0).min(1.0), back == 0);
    }
    if let Some(now) = scene.now {
        shooting(scene, now);
    }
}

/// The top or the foot of the window, clear of the words.
fn away(t: f32) -> f32 {
    if t < 0.5 {
        mix(0.08, 0.22, t * 2.0)
    } else {
        mix(0.78, 0.92, t * 2.0 - 1.0)
    }
}

fn sky(brush: &mut Brush, scene: &Scene<'_>) {
    let Scene {
        area,
        song,
        at,
        bass,
        ..
    } = *scene;
    let (w, h) = (area.width(), area.height());
    let p = &song.palette;
    let low = p.main.tone(0.21, 0.04, 0.09);
    brush.block(area, paper(song).rgb(), low.rgb());
    // The milky way: a band of clouds of light, its slope the song's.
    let seed = song.seed;
    let slope = mix(-0.75, 0.75, chance(seed + 1));
    let middle = area.min
        + area.size()
            * vec2(
                mix(0.3, 0.7, chance(seed + 2)),
                mix(0.35, 0.65, chance(seed + 3)),
            );
    let along = Vec2::angled(slope);
    let tones = [
        p.accent.tone(0.52, 0.07, 0.15),
        p.main.tone(0.48, 0.06, 0.13),
        p.second.tone(0.55, 0.06, 0.14),
    ];
    for n in 0..150u64 {
        let key = seed.wrapping_add(n * 8 + 700);
        let far = (n as f32 / 149.0 - 0.5) * 1.4 * w;
        let off = (chance(key) + chance(key + 1) + chance(key + 5) - 1.5) * h * 0.30;
        let sway = h * 0.06 * (far / w * 7.0 + 6.0 * chance(seed + 4)).sin();
        let at = middle + along * far + along.rot90() * (off + sway);
        let reach = h * mix(0.12, 0.34, chance(key + 2)) * vec2(1.7, 1.0);
        let tone = tones[(chance(key + 3) * 2.99) as usize].rgb();
        let strength = mix(0.05, 0.15, chance(key + 4)) * mix(0.9, 1.15, bass);
        let turn = slope + (chance(key + 6) - 0.5) * 0.9;
        brush.mark(Mark::Glow, at, reach, turn, light(tone, strength));
    }
    // The stars, about a pole outside the window; thicker in the band.
    let pole = area.center() + vec2(mix(-0.6, 0.6, chance(seed + 5)) * w, -0.9 * h);
    let far = (area.size() / 2.0 + (pole - area.center()).abs()).length();
    let slow = at as f32 * 0.0042;
    let view = area.expand(4.0);
    for n in 0..900u64 {
        let key = seed.wrapping_add(n * 8 + 9_000);
        let place = if n % 3 == 0 {
            let far = (chance(key) - 0.5) * 1.4 * w;
            let off = (chance(key + 1) + chance(key + 2) + chance(key + 3) - 1.5) * h * 0.22;
            let sway = h * 0.06 * (far / w * 7.0 + 6.0 * chance(seed + 4)).sin();
            let from = middle + along * far + along.rot90() * (off + sway) - pole;
            pole + Vec2::angled(from.angle() + slow) * from.length()
        } else {
            let turn = chance(key) * std::f32::consts::TAU + slow;
            pole + Vec2::angled(turn) * far * chance(key + 1).sqrt()
        };
        if !view.contains(place) {
            continue;
        }
        // (Few are bright, as in the sky.)
        let bright = chance(key + 4).powi(7);
        let pace = 0.6 + 2.0 * f64::from(chance(key + 5));
        let turn = (at * pace + n as f64).sin() as f32;
        let shown = mix(0.34, 1.0, bright) * (1.0 - 0.28 * (0.5 + 0.5 * turn));
        let size = h * mix(0.0008, 0.0022, bright);
        let color = warmth(key + 6);
        if bright > 0.35 {
            brush.glow(place, size * 9.0, light(color, 0.22 * shown));
            let core = light(Color32::WHITE, shown);
            brush.sparkle(place, size * 4.4, 0.0, core, light(color, 0.8 * shown));
        } else {
            brush.disc(place, size.max(0.7), faint(color, shown));
        }
    }
}

/// A star falls now and then, once at most in a line.
fn shooting(scene: &Scene<'_>, now: usize) {
    let Scene { area, song, at, .. } = *scene;
    let key = song.seed.wrapping_add(now as u64 * 8 + 77_000);
    if chance(key) > 0.34 {
        return;
    }
    let start = scene.lines[now].start.unwrap_or(0.0) + 0.4 + 1.6 * f64::from(chance(key + 1));
    let t = ((at - start) / 0.75) as f32;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let from = area.min
        + area.size()
            * vec2(
                mix(0.1, 0.9, chance(key + 2)),
                mix(0.02, 0.25, chance(key + 3)),
            );
    let way = Vec2::angled(mix(0.35, 0.9, chance(key + 4)));
    let way = if chance(key + 5) < 0.5 {
        way
    } else {
        vec2(-way.x, way.y)
    };
    let h = area.height();
    let head = from + way * h * 0.55 * t;
    let long = h * 0.20 * (std::f32::consts::PI * t).sin();
    let mut brush = Brush::new(scene.marks);
    let side = way.rot90() * h * 0.0014;
    let (gone, lit) = (Color32::TRANSPARENT, light(Color32::WHITE, 0.9 * (1.0 - t)));
    brush.quad(
        [
            head - way * long,
            head - side,
            head + way * h * 0.002,
            head + side,
        ],
        [gone, lit, lit, lit],
    );
    brush.glow(head, h * 0.02, light(Color32::WHITE, 0.5 * (1.0 - t)));
    brush.paint(scene.painter);
}

struct View {
    from: Pos2,
    to: Pos2,
    scale: f32,
    turn: f32,
}

impl View {
    fn place(&self, at: Pos2) -> Pos2 {
        let off = (at - self.from) * self.scale;
        let (sin, cos) = self.turn.sin_cos();
        self.to + vec2(off.x * cos - off.y * sin, off.x * sin + off.y * cos)
    }
}

struct Star {
    at: Pos2,
    /// The star it is joined to, before it.
    joined: Option<usize>,
    word: Rect,
    /// The letters' size.
    size: f32,
    bright: f32,
}

/// A line's constellation.
struct Figure {
    stars: Vec<Star>,
    /// Joined once the line is over.
    last: Vec<(usize, usize)>,
    key: u64,
    words: Vec<(String, f64, f64)>,
    letters: Letters,
}

impl Figure {
    /// The best of many made by chance (always the same for the song and
    /// the line): one whose words keep clear of each other and its lines.
    fn new(scene: &Scene<'_>, parts: &[Part<'_>], (line, part): (usize, usize)) -> Self {
        let Scene {
            painter,
            area,
            song,
            ..
        } = *scene;
        let h = area.height();
        let count = parts.len();
        let n = (line * 8 + part) as u64;
        let key = song.seed.wrapping_mul(31).wrapping_add(n * 4_096);
        let base = (h * 0.068).min(area.width() * 0.040)
            * song.letters.size()
            * mix(1.12, 0.78, smooth(4.0, 14.0, count as f32));
        let own = kept(
            painter,
            parts.iter().map(|part| part.0).collect::<String>().as_str(),
        );
        let font = song.letters.font(own);
        let longest = parts
            .iter()
            .map(|part| part.2 - part.1)
            .fold(0.05, f64::max);
        // A word sung long has a bright star and larger letters.
        let bright: Vec<f32> = parts
            .iter()
            .map(|part| ((part.2 - part.1) / longest) as f32)
            .collect();
        let sizes: Vec<Vec2> = parts
            .iter()
            .zip(&bright)
            .map(|(part, bright)| {
                let galley =
                    painter.layout_no_wrap(part.0.to_string(), font.clone(), Color32::WHITE);
                galley.size() * (base * mix(0.85, 1.45, bright.powi(2)) / own)
            })
            .collect();
        let room = area.shrink2(area.size() * vec2(0.09, 0.17));
        let mut best: Option<(f32, Vec<Star>)> = None;
        for turn in 0..56u64 {
            let mut dice = key.wrapping_add(turn * 64);
            let mut roll = || {
                dice = dice.wrapping_add(1);
                chance(dice.wrapping_mul(0x9e37_79b9))
            };
            let (places, joined) = figure(count, chance(key + 9), &mut roll);
            let places = fit(&places, room);
            let mut stars: Vec<Star> = Vec::with_capacity(count);
            let mut bad = 0.0;
            for i in 0..count {
                let (at, size) = (places[i], sizes[i]);
                let off = (base * 0.42).max(h * (RING + 0.007));
                // Its word on the side with the most room.
                let sides = [
                    vec2(0.0, -off - size.y / 2.0),
                    vec2(0.0, off + size.y / 2.0),
                    vec2(off + size.x / 2.0, 0.0),
                    vec2(-off - size.x / 2.0, 0.0),
                ];
                let choice = sides.map(|side| {
                    let word = Rect::from_center_size(at + side, size);
                    let mut cost = roll() * 0.4;
                    for star in &stars {
                        let over = star.word.expand(base * 0.12).intersect(word);
                        if over.is_positive() {
                            cost += 6.0 + over.area() / (base * base);
                        }
                        if word.expand(base * 0.25).contains(star.at) {
                            cost += 5.0;
                        }
                        if let Some(from) = star.joined.map(|n| places[n]) {
                            cost += crossed(from, star.at, word) * 3.0;
                        }
                    }
                    for (n, to) in joined.iter().enumerate() {
                        if let Some(to) = to.filter(|to| n == i || *to == i) {
                            cost += crossed(places[n], places[to], word) * 3.0;
                        }
                    }
                    let out = area.shrink(base * 0.5);
                    if !out.contains_rect(word) {
                        cost += 8.0;
                    }
                    (cost, word)
                });
                let (cost, word) = choice
                    .into_iter()
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap_or((0.0, Rect::NOTHING));
                bad += cost;
                stars.push(Star {
                    at,
                    joined: joined[i],
                    word,
                    size: base * mix(0.85, 1.45, bright[i].powi(2)),
                    bright: bright[i],
                });
            }
            // Read on: mostly to the right, or down.
            for pair in places.windows(2) {
                let step = pair[1] - pair[0];
                if step.x < 0.0 && step.y < room.height() * 0.2 {
                    bad += 1.6;
                }
                if step.length() < base * 2.2 {
                    bad += 3.0;
                }
            }
            for a in 0..count {
                for b in a + 1..count {
                    let ends = |n: usize| joined[n].map(|to| (places[n], places[to]));
                    if let (Some(a), Some(b)) = (ends(a), ends(b))
                        && cross(a.0, a.1, b.0, b.1)
                    {
                        bad += 2.5;
                    }
                }
            }
            if best.as_ref().is_none_or(|best| bad < best.0) {
                best = Some((bad, stars));
            }
        }
        let mut stars = best.map(|best| best.1).unwrap_or_default();
        // (Whatever chance does, a word is in the window.)
        for star in &mut stars {
            let room = area.shrink(base * 0.5);
            let size = star.word.size().max(Vec2::splat(1.0));
            let fit = (room.width() / size.x).min(room.height() / size.y).min(1.0);
            star.size *= fit;
            let at = within(star.word.center(), size * fit, room);
            star.word = Rect::from_center_size(at, size * fit);
        }
        // A line or two more, to near stars, once the words are over.
        let mut near: Vec<(f32, usize, usize)> = Vec::new();
        for a in 0..count {
            for b in a + 2..count {
                let far = (stars[a].at - stars[b].at).length();
                let clear = (0..count).all(|n| {
                    let own = stars[n].joined.map(|to| (stars[n].at, stars[to].at));
                    !own.is_some_and(|own| cross(stars[a].at, stars[b].at, own.0, own.1))
                        && crossed(stars[a].at, stars[b].at, stars[n].word) == 0.0
                });
                if clear && stars[b].joined != Some(a) && far < room.width() * 0.4 {
                    near.push((far, a, b));
                }
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let more = (chance(key + 3) * 2.99) as usize;
        Self {
            stars,
            last: near
                .into_iter()
                .take(more)
                .map(|(_, a, b)| (a, b))
                .collect(),
            key,
            words: parts.iter().map(|p| (p.0.to_string(), p.1, p.2)).collect(),
            letters: song.letters,
        }
    }

    fn paint(&self, scene: &Scene<'_>, view: View, shown: f32, words: f32, live: bool) {
        let Scene {
            painter,
            area,
            at,
            bass,
            ..
        } = *scene;
        let h = area.height();
        let end = self.words.last().map_or(0.0, |word| word.2);
        let whole = coming(at, end, 0.8);
        let thin = (h * 0.0016).max(1.0) * view.scale.sqrt();
        let line = |from: usize, to: usize, t: f32, strength: f32| {
            let (a, b) = (
                view.place(self.stars[from].at),
                view.place(self.stars[to].at),
            );
            let color = faint(Color32::from_rgb(214, 226, 255), strength * shown);
            painter.line_segment([a, a + (b - a) * t], Stroke::new(thin, color));
        };
        for (n, star) in self.stars.iter().enumerate() {
            let come = coming(at + 0.05, self.words[n].1, 0.35);
            if come <= 0.0 {
                continue;
            }
            if let Some(to) = star.joined {
                line(to, n, come, 0.5);
            }
        }
        for (a, b) in &self.last {
            line(*a, *b, whole, 0.26);
        }
        // (The cover's own light in them.)
        let tint = scene.song.palette.accent.tone(0.84, 0.07, 0.14).rgb();
        let mut brush = Brush::new(scene.marks);
        for (n, star) in self.stars.iter().enumerate() {
            let (_, start, end) = &self.words[n];
            let come = coming(at + 0.05, *start, 0.3);
            if come <= 0.0 {
                continue;
            }
            let singing = if live {
                1.0 - coming(at, *end, 0.6)
            } else {
                0.0
            };
            let place = view.place(star.at);
            let color = warmth(self.key + n as u64 * 3 + 1).lerp_to_gamma(tint, 0.6);
            let small = view.scale.sqrt();
            // (Each twinkles in its own time.)
            let pace = 1.1 + 1.6 * f64::from(chance(self.key + n as u64 * 7));
            let twinkle = 1.0 + 0.10 * (at * pace + n as f64 * 2.4).sin() as f32;
            let full = whole * (1.0 - coming(at, end + 0.4, 1.6));
            let halo = mix(0.16, 0.34 + 0.12 * bass, singing.max(0.5 * full));
            let round = h * mix(0.030, 0.062, singing) * small;
            brush.glow(place, round, light(color, halo * shown));
            // Its rays flash as it comes, and stay short while it is sung.
            let flash = 1.0 - coming(at + 0.05, *start, 0.55);
            let long = mix(mix(0.018, 0.027, star.bright), 0.052, singing) + 0.080 * flash;
            let wide = (h * 0.0011).max(0.7) * mix(0.8, 1.25, singing);
            let strength = mix(0.55, 0.95, singing) * shown * come;
            brush.rays(
                place,
                h * long * small * twinkle,
                wide,
                light(color, strength),
            );
            let reach = h * mix(mix(0.0100, 0.0140, star.bright), 0.0225, singing);
            let core = faint(Color32::WHITE, shown);
            let tips = faint(color, shown);
            brush.sparkle(place, reach * small * come * twinkle, 0.0, core, tips);
            brush.glow(
                place,
                reach * small * 0.9,
                light(Color32::WHITE, 0.55 * shown * come),
            );
            // A fine ring opens about it, there while it is sung.
            if singing > 0.0 {
                let open = mix(0.35, 1.0, coming(at + 0.05, *start, 0.45));
                let round = h * RING * (open + 0.05 * bass + 0.25 * (1.0 - singing));
                let ring = Stroke::new((h * 0.0014).max(1.0), faint(color, 0.62 * singing * shown));
                painter.circle_stroke(place, round, ring);
            }
            // A spark draws the line to it, turning as it flies.
            let drawn = coming(at + 0.05, *start, 0.35);
            if let Some(from) = star.joined.filter(|_| live && drawn < 1.0) {
                let from = view.place(self.stars[from].at);
                let head = from + (place - from) * drawn;
                brush.glow(head, h * 0.020, light(color, 0.35 * shown));
                brush.sparkle(head, h * 0.0115, 5.0 * drawn, core, tips);
            }
        }
        brush.paint(painter);
        if words <= 0.0 {
            return;
        }
        for (n, star) in self.stars.iter().enumerate() {
            let (text, start, end) = &self.words[n];
            let come = coming(at + 0.05, *start, 0.35);
            if come <= 0.0 {
                continue;
            }
            let sung = 1.0 - coming(at, *end, 0.9);
            let own = kept(painter, text);
            let galley =
                painter.layout_no_wrap(text.clone(), self.letters.font(own), Color32::WHITE);
            let scale = star.size / own * view.scale;
            let mut shape = TextShape::new(pos2(0.0, 0.0), galley, Color32::WHITE)
                .with_opacity_factor(come * words * mix(0.80, 1.0, sung));
            let half = shape.galley.size() * scale / 2.0;
            shape.transform(egui::emath::TSTransform::from_scaling(scale));
            shape.pos = view.place(star.word.center()) - half;
            painter.add(shape);
        }
    }
}

/// So many places in a made-up shape, 0 to 1 each way, and what each is
/// joined to: a walk that wanders, a bow, a ring, or a branch.
fn figure(
    count: usize,
    kind: f32,
    roll: &mut impl FnMut() -> f32,
) -> (Vec<Pos2>, Vec<Option<usize>>) {
    use std::f32::consts::{PI, TAU};
    let mut joined: Vec<Option<usize>> = (0..count).map(|n| n.checked_sub(1)).collect();
    let mut places = Vec::with_capacity(count);
    if kind < 0.46 || count < 4 {
        // Each step its own length, each turn its own way.
        let mut at = pos2(0.0, 0.0);
        let mut way = mix(-0.7, 0.7, roll());
        for _ in 0..count {
            places.push(at);
            at += Vec2::angled(way) * mix(0.55, 1.6, roll().powf(1.4));
            let turn = mix(0.35, 1.75, roll()) * if roll() < 0.5 { 1.0 } else { -1.0 };
            way = (way * 0.45 + turn).clamp(-1.35, 1.35);
        }
    } else if kind < 0.64 {
        // A bow, or half a wheel.
        let (from, round) = (
            mix(-PI, -PI * 0.75, roll()),
            mix(PI * 0.7, PI * 1.35, roll()),
        );
        for n in 0..count {
            let t = n as f32 / (count - 1) as f32;
            let turn = from + round * t;
            places
                .push(pos2(turn.cos() * 1.7, turn.sin()) + vec2(roll() - 0.5, roll() - 0.5) * 0.32);
        }
    } else if kind < 0.80 {
        // A ring, not round.
        for n in 0..count {
            let turn = -PI * 0.95 + TAU * 0.88 * n as f32 / count as f32;
            let out = mix(0.72, 1.2, roll());
            places.push(pos2(turn.cos() * 1.6 * out, turn.sin() * out));
        }
    } else {
        // A stem, and a branch from its middle.
        let stem = (count * 3).div_ceil(5);
        let fork = 1 + (roll() * (stem - 2).max(1) as f32) as usize;
        let mut at = pos2(0.0, 0.0);
        let lean = mix(-0.5, 0.5, roll());
        for (n, joined) in joined.iter_mut().enumerate() {
            if n == stem {
                at = places[fork] + Vec2::angled(lean + 1.15) * mix(0.8, 1.2, roll());
                *joined = Some(fork);
            }
            places.push(at);
            let way = if n < stem { lean } else { lean + 0.55 };
            at += Vec2::angled(way + mix(-0.75, 0.75, roll())) * mix(0.6, 1.4, roll());
        }
    }
    (places, joined)
}

/// The places in `room`, as large as they go, not drawn out of shape much.
fn fit(places: &[Pos2], room: Rect) -> Vec<Pos2> {
    let own = Rect::from_points(places);
    let (x, y) = (
        room.width() / own.width().max(0.01),
        room.height() / own.height().max(0.01),
    );
    let (x, y) = (x.min(y * 2.2), y.min(x * 2.0));
    // (Few stars keep nearer together.)
    let near = mix(0.42, 1.0, smooth(1.0, 5.0, places.len() as f32));
    let (x, y) = (x * near, y * near);
    places
        .iter()
        .map(|at| room.center() + (*at - own.center()) * vec2(x, y))
        .collect()
}

fn cross(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    let side = |a: Pos2, b: Pos2, p: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    side(a, b, c) * side(a, b, d) < -1e-3 && side(c, d, a) * side(c, d, b) < -1e-3
}

/// 1 where a line goes through a word, else 0.
fn crossed(a: Pos2, b: Pos2, word: Rect) -> f32 {
    let inside = (1..16).any(|n| word.contains(a.lerp(b, n as f32 / 16.0)));
    f32::from(u8::from(inside))
}

#[cfg(test)]
mod tests {
    use super::super::ink::contrast;
    use super::super::song::some_songs;
    use super::*;

    #[test]
    fn the_words_can_be_read_on_every_night() {
        for song in some_songs() {
            let found = contrast(Color32::WHITE, paper(&song).rgb());
            assert!(found >= 7.0, "{found}: {:?}", song.palette);
        }
    }
}
