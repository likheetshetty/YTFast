//! A poster for every line: its words as large as they go, in a few of the
//! cover's colours, over one large figure. The letters, the figure and the
//! colours are the song's.

use egui::epaint::TextShape;
use egui::text::LayoutJob;
use egui::{Color32, FontId, Rect, Shape, Stroke, TextFormat, Vec2, pos2, vec2};

use super::ink::{Lab, chance, faint};
use super::song::{Hour, Song};
use super::titles::named;
use super::verse::{kept, small_print};
use super::{Scene, coming, left, parts, unspaced};
use crate::lyrics::Line;
use crate::motion::mix;
use crate::theme::{self, Poster};

/// A poster's few colours.
pub struct Colours {
    pub paper: Lab,
    pub ink: Lab,
    pub figure: Lab,
    /// The word being sung.
    pub now: Lab,
}

pub fn colours(song: &Song) -> Colours {
    let p = &song.palette;
    let [paper, ink, figure, now] = match song.hour {
        Hour::Night => [
            p.deep.tone(0.15, 0.04, 0.07),
            p.accent.tone(0.74, 0.16, 0.25),
            p.main.tone(0.27, 0.08, 0.14),
            p.second.tone(0.92, 0.08, 0.14),
        ],
        Hour::Dusk => [
            p.main.tone(0.80, 0.07, 0.10),
            p.deep.tone(0.27, 0.10, 0.15),
            p.light.tone(0.92, 0.04, 0.07),
            p.accent.tone(0.46, 0.16, 0.22),
        ],
        Hour::Blaze => [
            p.main.tone(0.80, 0.15, 0.18),
            p.accent.tone(0.20, 0.05, 0.08),
            p.accent.tone(0.66, 0.18, 0.24),
            p.accent.tone(0.40, 0.15, 0.20),
        ],
        Hour::Mist => [
            p.light.tone(0.94, 0.01, 0.02),
            p.deep.tone(0.33, 0.04, 0.07),
            p.accent.tone(0.86, 0.05, 0.08),
            p.accent.tone(0.52, 0.12, 0.16),
        ],
    };
    Colours {
        paper,
        ink,
        figure,
        now,
    }
}

fn letters(song: &Song) -> Poster {
    match song.hour {
        Hour::Mist => Poster::Fine,
        Hour::Blaze => Poster::Loud,
        _ if song.slow => Poster::Fine,
        Hour::Night => Poster::Tall,
        Hour::Dusk => Poster::Round,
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
    let (w, h) = (area.width(), area.height());
    let colours = colours(song);
    painter.rect_filled(area, 0.0, colours.paper.rgb());
    figure(scene, &colours);
    words(scene, &colours);
    // The small print.
    let ink = colours.ink.rgb();
    let (size, edge) = ((h * 0.018).clamp(12.0, 24.0), vec2(w * 0.06, h * 0.045));
    let print = |text: &str| small_print(painter, &text.to_uppercase(), size, w * 0.42, ink);
    painter.galley(area.min + edge, print(scene.title), ink);
    let galley = print(scene.artists);
    let from = area.right() - edge.x - galley.size().x;
    painter.galley(pos2(from, area.top() + edge.y), galley, ink);
    let clock = |seconds: f64| format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60);
    let galley = print(&format!("{} / {}", clock(at), clock(song.length)));
    let from = area.max - edge - galley.size();
    painter.galley(from, galley, ink);
}

fn figure(scene: &Scene<'_>, colours: &Colours) {
    let Scene {
        painter,
        area,
        song,
        at,
        bass,
        ..
    } = *scene;
    let (w, h) = (area.width(), area.height());
    let color = colours.figure.rgb();
    // Somewhere else for each line, gliding there as it comes.
    let place = |n: usize| {
        let n = song.seed.wrapping_add(n as u64 * 2 + 40);
        area.min + area.size() * vec2(mix(0.25, 0.80, chance(n)), mix(0.30, 0.70, chance(n + 1)))
    };
    let centre = scene.now.map_or_else(
        || place(0),
        |now| {
            let start = scene.lines[now].start.unwrap_or(0.0);
            let t = coming(at, start - 0.2, 0.7);
            place(now.saturating_sub(1)).lerp(place(now), t)
        },
    );
    let beat = mix(1.0, 1.09, bass);
    let slice = |points: Vec<egui::Pos2>| {
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    match song.seed % 5 {
        0 => {
            const RAYS: usize = 18;
            let far = area.size().length();
            for ray in 0..RAYS {
                let wide = std::f32::consts::TAU / RAYS as f32;
                let turn = ray as f32 * wide + (at * 0.02) as f32;
                let to = |turn: f32| centre + Vec2::angled(turn) * far;
                slice(vec![centre, to(turn), to(turn + wide * 0.5)]);
            }
        }
        1 => {
            painter.circle_filled(centre, h * 0.36 * beat, color);
        }
        2 => {
            // The song's own outline.
            const BARS: usize = 26;
            for bar in 0..BARS {
                let through = (bar as f32 + 0.5) / BARS as f32;
                let own = mix(0.7, 1.2, chance(song.seed.wrapping_add(bar as u64)));
                let near = (-((through - song.through(at)) * 9.0).powi(2)).exp();
                let tall =
                    h * (0.12 + 0.62 * song.pace(through)) * own * mix(1.0, beat + 0.08, near);
                let wide = w * 0.4 / BARS as f32;
                let x = area.left() + w * through;
                let bar = Rect::from_x_y_ranges(
                    x - wide..=x + wide,
                    area.bottom() - tall..=area.bottom(),
                );
                painter.rect_filled(bar, 0.0, color);
            }
        }
        3 => {
            let apart = h * 0.13 * beat;
            let most = (area.size().length() / apart).ceil() as usize;
            for ring in (0..most).rev() {
                let color = if ring % 2 == 0 {
                    color
                } else {
                    colours.paper.rgb()
                };
                painter.circle_filled(centre, apart * (ring as f32 + 0.6), color);
            }
        }
        _ => {
            let apart = h * 0.16;
            let count = ((w + h) / apart) as i32 + 2;
            let wide = apart * 0.5 * beat;
            let off = (at * f64::from(h) * 0.02) as f32 % apart;
            for stripe in -1..count {
                let x = area.left() - h + stripe as f32 * apart + off;
                let (top, low) = (area.top(), area.bottom());
                slice(vec![
                    pos2(x + h, top),
                    pos2(x + h + wide, top),
                    pos2(x + wide, low),
                    pos2(x, low),
                ]);
            }
        }
    }
}

fn words(scene: &Scene<'_>, colours: &Colours) {
    let Scene {
        painter,
        area,
        song,
        at,
        ..
    } = *scene;
    // (Before the first line, the song's name.)
    let name = Line {
        start: Some(0.4),
        text: scene.title.to_string(),
        words: Vec::new(),
    };
    let (line, parts) = match scene.now {
        Some(now) => (&scene.lines[now], parts(&scene.lines[now])),
        None => (&name, named(scene.title)),
    };
    let shown = if scene.now.is_some() {
        left(&parts, at)
    } else {
        1.0
    };
    if parts.is_empty() || shown <= 0.0 {
        return;
    }
    let (w, h) = (area.width(), area.height());
    let joined = parts.iter().all(|part| unspaced(part.0));
    let words: Vec<String> = parts.iter().map(|part| cased(song, part.0)).collect();
    let font = font(painter, song, &line.text);
    let room = vec2(w * 0.88, h * 0.78);
    let gap = h * 0.026;
    let rows = broken(painter, &words, joined, &font, room, gap, 5);

    // (On a dark paper a faint word is fainter still.)
    let coming_strength = if song.hour == Hour::Night { 0.36 } else { 0.28 };
    // Each row from edge to edge, as large as that makes it.
    let mut from = 0;
    let mut set = Vec::new();
    for row in rows {
        let mut job = LayoutJob::default();
        for n in from..row {
            let (_, start, end) = parts[n];
            let sung = coming(at + 0.05, start, 0.16);
            let over = coming(at, end, 0.35);
            let color = colours.now.rgb().lerp_to_gamma(colours.ink.rgb(), over);
            let color = faint(colours.ink.rgb(), coming_strength).lerp_to_gamma(color, sung);
            let last = n + 1 == row || joined;
            let word = if last {
                words[n].clone()
            } else {
                format!("{} ", words[n])
            };
            job.append(&word, 0.0, TextFormat::simple(font.clone(), color));
        }
        from = row;
        let galley = painter.layout_job(job);
        let bounds = galley.mesh_bounds;
        if bounds.is_positive() {
            let scale = (room.x / bounds.width()).min(h * 0.5 / bounds.height());
            set.push((galley, bounds, scale));
        }
    }
    let gaps = gap * set.len().saturating_sub(1) as f32;
    let tall: f32 = set
        .iter()
        .map(|(_, bounds, scale)| bounds.height() * scale)
        .sum();
    let fit = ((room.y - gaps) / tall).min(1.0);
    let mut y = area.center().y - (tall * fit + gaps) / 2.0;
    let start = line.start.unwrap_or(0.0) - 0.2;
    for (n, (galley, bounds, scale)) in set.into_iter().enumerate() {
        let come = coming(at, start + 0.05 * n as f64, 0.28);
        let scale = scale * fit;
        let x = area.left() + w * 0.06 - bounds.left() * scale + w * 0.03 * (come - 1.0);
        let mut shape = TextShape::new(pos2(0.0, 0.0), galley, Color32::WHITE)
            .with_opacity_factor(shown * come);
        let place = vec2(x, y - bounds.top() * scale);
        shape.transform(egui::emath::TSTransform::new(place, scale));
        painter.add(shape);
        y += bounds.height() * scale + gap;
    }
}

/// A word as the song's letters have it. (The fine ones are small ones; the
/// others stand best as capitals.)
pub fn cased(song: &Song, word: &str) -> String {
    match letters(song) {
        Poster::Fine => word.to_string(),
        _ => word.to_uppercase(),
    }
}

pub fn font(painter: &egui::Painter, song: &Song, text: &str) -> FontId {
    let size = kept(painter, text);
    if text.chars().any(|c| unspaced(c.encode_utf8(&mut [0; 4]))) {
        super::verse::letters(song.japanese, size)
    } else {
        theme::poster(letters(song), size)
    }
}

/// Where each row of a line ends, `most` rows at most ([`rows`]).
pub fn broken(
    painter: &egui::Painter,
    words: &[String],
    joined: bool,
    font: &FontId,
    room: Vec2,
    gap: f32,
    most: usize,
) -> Vec<usize> {
    let wide = |text: &str| wide(painter, text, font);
    let space = if joined {
        0.0
    } else {
        wide("n n") - wide("nn")
    };
    let widths: Vec<f32> = words.iter().map(|word| wide(word)).collect();
    rows(&widths, space, font.size * 0.74, room, gap, most)
}

fn wide(painter: &egui::Painter, text: &str, font: &FontId) -> f32 {
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    galley.size().x
}

/// Where each row of a line ends: the way to break it whose rows, each made
/// as wide as the poster, cover the most of it and are most alike. `tall`
/// is how high a row is before.
fn rows(widths: &[f32], space: f32, tall: f32, room: Vec2, gap: f32, most: usize) -> Vec<usize> {
    let count = widths.len();
    let wide = |from: usize, to: usize| {
        widths[from..to].iter().sum::<f32>() + space * (to - from).saturating_sub(1) as f32
    };
    // The most even rows for each number of them: the least sum of squares
    // up to each word, and where its last row starts.
    let mut best = vec![vec![(f32::MAX, 0usize); count + 1]; most + 1];
    best[0][0].0 = 0.0;
    for row in 1..=most.min(count) {
        for to in row..=count {
            for from in row - 1..to {
                let before = best[row - 1][from].0;
                let sum = before + wide(from, to).powi(2);
                if before < f32::MAX && sum < best[row][to].0 {
                    best[row][to] = (sum, from);
                }
            }
        }
    }
    let ends = |row: usize| {
        let mut ends = vec![count];
        for row in (2..=row).rev() {
            let to = ends[ends.len() - 1];
            ends.push(best[row][to].1);
        }
        ends.reverse();
        ends
    };
    let score = |row: &usize| {
        let mut from = 0;
        let heights: Vec<f32> = ends(*row)
            .into_iter()
            .map(|to| tall * room.x / wide(std::mem::replace(&mut from, to), to).max(1.0))
            .collect();
        let whole = heights.iter().sum::<f32>() + gap * (heights.len() - 1) as f32;
        let fit = (room.y / whole).min(1.0);
        let highest = heights.iter().copied().fold(0.0, f32::max);
        let least = heights.iter().copied().fold(f32::MAX, f32::min);
        fit * fit * whole.min(room.y) / room.y * (least / highest).powf(0.35)
    };
    let row = (1..=most.min(count)).max_by(|a, b| score(a).total_cmp(&score(b)));
    ends(row.unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_poster_can_be_read() {
        use super::super::ink::contrast;
        for song in super::super::song::some_songs() {
            let colours = colours(&song);
            for under in [colours.paper, colours.figure].map(Lab::rgb) {
                let ink = contrast(colours.ink.rgb(), under);
                let now = contrast(colours.now.rgb(), under);
                assert!(ink >= 4.0, "{ink}: {:?}", song.palette);
                assert!(now >= 2.4, "{now}: {:?} {:?}", song.hour, song.palette);
            }
        }
    }

    #[test]
    fn a_line_breaks_where_it_covers_the_most() {
        let room = vec2(1500.0, 800.0);
        // One word is one row; a long line is some, all of its words in them.
        assert_eq!(rows(&[300.0], 40.0, 200.0, room, 20.0, 5), [1]);
        let long = rows(&[300.0; 12], 40.0, 200.0, room, 20.0, 5);
        assert!((2..=5).contains(&long.len()), "{long:?}");
        assert_eq!(long.last(), Some(&12));
        assert!(long.windows(2).all(|pair| pair[0] < pair[1]));
        // Rows alike in length.
        assert_eq!(
            rows(&[400.0, 380.0, 410.0, 390.0], 40.0, 300.0, room, 20.0, 5),
            [2, 4]
        );
        let many = rows(&[60.0; 40], 20.0, 200.0, room, 20.0, 5);
        assert_eq!(many.last(), Some(&40));
    }
}
