//! The whole song on one page: each line set against the side of all the
//! ones before, as long as they are together, so that the letters grow and
//! the page with them. The view flies from line to line and turns to read
//! it; where the words rest, it draws back to show the page.

use egui::epaint::TextShape;
use egui::text::LayoutJob;
use egui::{Color32, FontId, Painter, Rect, Shape, Stroke, TextFormat, pos2, vec2};

use super::ink::{chance, faint, smooth};
use super::poster::{self, Colours};
use super::song::Song;
use super::verse::waiting;
use super::{Scene, coming, parts, unspaced};
use crate::lyrics::Line;

/// A place on the page: numbers here grow with the page, past what the
/// screen's own can tell apart.
type Point = [f64; 2];

fn along(from: Point, way: Point, by: f64) -> Point {
    [from[0] + way[0] * by, from[1] + way[1] * by]
}

/// The way a line reads and the way its rows go, for its quarter turns.
fn ways(turns: i32) -> (Point, Point) {
    match turns {
        1 => ([0.0, 1.0], [-1.0, 0.0]),
        -1 => ([0.0, -1.0], [1.0, 0.0]),
        _ => ([1.0, 0.0], [0.0, 1.0]),
    }
}

struct Row {
    words: std::ops::Range<usize>,
    /// Where its letters begin in the block.
    left: f64,
    top: f64,
    /// How much larger its letters are than they are kept.
    scale: f64,
}

struct Block {
    /// Its words as they are set, and when each is sung.
    words: Vec<(String, f64, f64)>,
    joined: bool,
    font: FontId,
    start: f64,
    /// How long before that the view sets off, and how long it flies: both
    /// longer where it turns.
    lead: f64,
    flight: f64,
    turns: i32,
    from: Point,
    size: [f64; 2],
    rows: Vec<Row>,
    /// Set in its own colour, its letters in the page's.
    filled: bool,
    /// The page's corners once this line is on it.
    page: [Point; 2],
}

/// The room round the letters of a filled block, and between its rows, of
/// its length.
const EDGE: f64 = 0.035;
const GAP: f64 = 0.02;

/// Every line in its place, made once for a song.
pub struct Page(Vec<Block>);

impl Page {
    /// `names`: the song's and its artists', which come before its lines.
    pub fn new(painter: &Painter, song: &Song, names: [&str; 2], lines: &[Line]) -> Self {
        let mut page = Self(Vec::new());
        for name in names {
            // (There from the start.)
            let words = name.split_whitespace();
            let words: Vec<_> = words.map(|word| (word, -9.0, -9.0)).collect();
            page.add(painter, song, name, -9.0, &words);
        }
        for line in lines {
            page.add(
                painter,
                song,
                &line.text,
                line.start.unwrap_or(0.0),
                &parts(line),
            );
        }
        page
    }

    fn add(
        &mut self,
        painter: &Painter,
        song: &Song,
        text: &str,
        start: f64,
        parts: &[(&str, f64, f64)],
    ) {
        if parts.is_empty() {
            return;
        }
        let n = self.0.len() as u64;
        let key = song.seed.wrapping_add(n * 4 + 300);
        let page = self.0.last().map(|block| block.page);
        let before = self.0.last().map_or(0, |block| block.turns);
        // (Not the names; and not often, or it makes one giddy.)
        let turns = match before {
            0 if n < 3 || chance(key) > 0.24 => 0,
            0 if chance(key + 1) < 0.5 => 1,
            0 => -1,
            turned if chance(key) < 0.45 => turned,
            _ => 0,
        };
        let (read, down) = ways(turns);
        // The page's side this line goes to: as long as it, just past it.
        let (from, wide) = match page {
            None => ([0.0, 0.0], 1000.0),
            Some([low, high]) => {
                let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
                let on = |way: Point| corners.map(|c| c[0] * way[0] + c[1] * way[1]);
                let least = on(read).into_iter().fold(f64::MAX, f64::min);
                let most = on(read).into_iter().fold(f64::MIN, f64::max);
                let past = on(down).into_iter().fold(f64::MIN, f64::max);
                let gap = (most - least) * 0.028;
                let from = along(along([0.0; 2], read, least), down, past + gap);
                (from, most - least)
            }
        };
        let font = poster::font(painter, song, text);
        let joined = parts.iter().all(|part| unspaced(part.0));
        let words: Vec<String> = parts
            .iter()
            .map(|part| poster::cased(song, part.0))
            .collect();
        let filled = n == 0 || n > 1 && chance(key + 2) < 0.3;
        let edge = if filled { wide * EDGE } else { 0.0 };
        // (A long line has more rows, or its letters are small.)
        let long = words.iter().map(|word| word.chars().count()).sum::<usize>();
        let most = if joined { 2 } else { 2 + (long / 48).min(3) };
        let room = vec2(1000.0, 215.0 * most as f32);
        let ends = poster::broken(painter, &words, joined, &font, room, 22.0, most);
        let (mut top, mut first) = (edge, 0);
        let mut rows = Vec::new();
        for end in ends {
            let job = job(&words[first..end], joined, &font, |_| Color32::WHITE);
            let ink = painter.layout_job(job).mesh_bounds;
            if ink.is_positive() {
                let scale = (wide - 2.0 * edge) / f64::from(ink.width());
                rows.push(Row {
                    words: first..end,
                    left: edge - f64::from(ink.left()) * scale,
                    top: top - f64::from(ink.top()) * scale,
                    scale,
                });
                top += f64::from(ink.height()) * scale + wide * GAP;
            }
            first = end;
        }
        if rows.is_empty() {
            return;
        }
        let tall = top - wide * GAP + edge;
        let to = along(along(from, read, wide), down, tall);
        let page = page.unwrap_or([from, from]);
        let low = |i: usize| page[0][i].min(from[i]).min(to[i]);
        let high = |i: usize| page[1][i].max(from[i]).max(to[i]);
        let times = parts.iter().map(|part| (part.1, part.2));
        // (A turn takes the line before out of the window: not until its last
        // word is nearly over, where there is no time between.)
        let turned = turns != before;
        let last = self.0.last().and_then(|block| block.words.last());
        let over = last.map_or(-9.0, |word| word.1 + 0.6 * (word.2 - word.1));
        let lead = if turned {
            (start - over).clamp(0.66, LEAD + 0.40)
        } else {
            LEAD
        };
        self.0.push(Block {
            words: words
                .into_iter()
                .zip(times)
                .map(|(w, (a, b))| (w, a, b))
                .collect(),
            joined,
            font,
            start,
            lead,
            flight: lead + if turned { 0.45 } else { 0.20 },
            turns,
            from,
            size: [wide, tall],
            rows,
            filled,
            page: [[low(0), low(1)], [high(0), high(1)]],
        });
    }

    /// The view of block `n`, or of the page as it is then.
    fn view(&self, n: usize, area: Rect, whole: bool) -> View {
        let block = &self.0[n];
        let (read, down) = ways(block.turns);
        let (centre, size) = if whole {
            let [low, high] = block.page;
            let size = [high[0] - low[0], high[1] - low[1]];
            let size = if block.turns == 0 {
                size
            } else {
                [size[1], size[0]]
            };
            ([(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0], size)
        } else {
            let to = along(block.from, read, block.size[0] / 2.0);
            (along(to, down, block.size[1] / 2.0), block.size)
        };
        let (wide, tall) = if whole { (0.86, 0.84) } else { (0.74, 0.50) };
        let across = f64::from(area.width()) * wide / size[0];
        let up = f64::from(area.height()) * tall / size[1];
        let scale = across.min(up);
        // (Low in the window: over it is the page so far.)
        let over = if whole || n == 0 { 0.0 } else { 0.15 };
        let centre = along(centre, down, -f64::from(area.height()) * over / scale);
        View {
            centre,
            scale,
            turn: -std::f64::consts::FRAC_PI_2 * f64::from(block.turns),
        }
    }

    /// The view at a moment while block `n` is the newest: slowly nearer
    /// while it is sung, back to see the page in a long rest; and first on
    /// its way there from wherever it was, be that on its way too.
    fn seen(&self, n: usize, area: Rect, at: f64, deep: usize) -> View {
        /// Lines on their way at once: more than any song has.
        const DEEP: usize = 8;
        let block = &self.0[n];
        let end = block.words.last().map_or(0.0, |word| word.2);
        let mut view = self.view(n, area, false);
        view.scale *= 1.0 + 0.012 * (at - block.start).clamp(0.0, 6.0);
        let next = self.0.get(n + 1);
        if next.is_none_or(|next| next.start - end > REST) {
            let back = smooth(0.0, 1.0, ((at - end - 1.2) / 2.4) as f32);
            view = view.to(self.view(n, area, true), f64::from(back));
        }
        let t = (at - block.start + block.lead) / block.flight;
        let t = smooth(0.0, 1.0, t as f32);
        if t < 1.0 && n > 0 && deep < DEEP {
            let before = self.seen(n - 1, area, at, deep + 1);
            view = before.to(view, f64::from(t));
        }
        view
    }
}

#[derive(Clone, Copy)]
struct View {
    centre: Point,
    scale: f64,
    turn: f64,
}

impl View {
    /// Part of the way to another: evenly larger, over what lies between.
    fn to(self, other: Self, t: f64) -> Self {
        let scale = self.scale * (other.scale / self.scale).powf(t);
        let (near, far) = (1.0 / self.scale, 1.0 / other.scale);
        let over = if (far / near).ln().abs() < 0.01 {
            t
        } else {
            (1.0 / scale - near) / (far - near)
        };
        let part = |a: f64, b: f64| a + (b - a) * over;
        Self {
            centre: [
                part(self.centre[0], other.centre[0]),
                part(self.centre[1], other.centre[1]),
            ],
            scale,
            turn: self.turn + (other.turn - self.turn) * t,
        }
    }

    fn place(&self, area: Rect, at: Point) -> egui::Pos2 {
        let (x, y) = (at[0] - self.centre[0], at[1] - self.centre[1]);
        let (sin, cos) = self.turn.sin_cos();
        let from = vec2(
            ((x * cos - y * sin) * self.scale) as f32,
            ((x * sin + y * cos) * self.scale) as f32,
        );
        area.center() + from
    }
}

fn job(
    words: &[String],
    joined: bool,
    font: &FontId,
    color: impl Fn(usize) -> Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (n, word) in words.iter().enumerate() {
        let last = n + 1 == words.len() || joined;
        let word = if last {
            word.clone()
        } else {
            format!("{word} ")
        };
        job.append(&word, 0.0, TextFormat::simple(font.clone(), color(n)));
    }
    job
}

pub fn show(scene: &Scene<'_>, page: &Page) {
    let Scene {
        painter,
        area,
        song,
        at,
        ..
    } = *scene;
    let colours: Colours = poster::colours(song);
    painter.rect_filled(area, 0.0, colours.paper.rgb());
    let blocks = &page.0;
    let Some(n) = blocks
        .iter()
        .rposition(|block| block.start <= at + block.lead)
    else {
        return;
    };
    let (start, lead) = (blocks[n].start, blocks[n].lead);
    let view = page.seen(n, area, at, 0);
    let tones = [
        colours.ink,
        colours.now,
        colours.ink.to(colours.figure, 0.35),
    ];
    let seen = area.expand(8.0);
    for (i, block) in blocks[..=n].iter().enumerate().rev() {
        // (Too small to see, and those before it smaller still.)
        if block.size[0] * view.scale < 12.0 {
            break;
        }
        let (read, down) = ways(block.turns);
        let place = |x: f64, y: f64| view.place(area, along(along(block.from, read, x), down, y));
        let [wide, tall] = block.size;
        let corners = [
            place(0.0, 0.0),
            place(wide, 0.0),
            place(wide, tall),
            place(0.0, tall),
        ];
        if !seen.intersects(Rect::from_points(&corners)) {
            continue;
        }
        let come = if i == n && i > 0 {
            coming(at, start - lead, 0.4)
        } else {
            1.0
        };
        let own = tones[(chance(song.seed.wrapping_add(i as u64 + 900)) * 2.99) as usize];
        let (ink, now, ground) = if block.filled {
            let fill = tones[i % 2].rgb();
            let shown = faint(fill, come);
            painter.add(Shape::convex_polygon(corners.to_vec(), shown, Stroke::NONE));
            (colours.paper.rgb(), colours.paper.rgb(), fill)
        } else if i == n {
            (colours.ink.rgb(), colours.now.rgb(), colours.paper.rgb())
        } else {
            (own.rgb(), own.rgb(), colours.paper.rgb())
        };
        let waits = waiting(song.letters, ink, ground, 0.26);
        let turn = std::f64::consts::FRAC_PI_2 * f64::from(block.turns) + view.turn;
        for row in &block.rows {
            let words: Vec<String> = block.words[row.words.clone()]
                .iter()
                .map(|word| word.0.clone())
                .collect();
            let color = |n: usize| {
                let (_, start, end) = block.words[row.words.start + n];
                let sung = coming(at + 0.05, start, 0.16);
                let over = coming(at, end, 0.35);
                waits.lerp_to_gamma(now.lerp_to_gamma(ink, over), sung)
            };
            let galley = painter.layout_job(job(&words, block.joined, &block.font, color));
            let mut shape =
                TextShape::new(pos2(0.0, 0.0), galley, Color32::WHITE).with_opacity_factor(come);
            let scale = (row.scale * view.scale) as f32;
            shape.transform(egui::emath::TSTransform::from_scaling(scale));
            shape.pos = place(row.left, row.top);
            painter.add(shape.with_angle(turn as f32));
        }
    }
}

/// The view sets off so long before a line is sung, in seconds; and a rest so
/// long shows the page.
const LEAD: f64 = 0.50;
const REST: f64 = 6.0;

#[cfg(test)]
mod tests {
    use super::super::song::Palette;
    use super::*;
    use crate::lyrics::Word;

    /// The view never jumps: not as a line comes, not where lines come faster
    /// than it flies, not after a rest. And its numbers hold for a very long
    /// song.
    #[test]
    fn the_view_never_jumps() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));
        let ctx = egui::Context::default();
        let _fonts = crate::theme::install(&ctx);
        // Slow lines, then ten a third of a second apart, a rest, and many.
        let mut starts = vec![5.0, 9.0, 13.0];
        starts.extend((0..10).map(|n| 17.0 + 0.33 * f64::from(n)));
        starts.extend((0..300).map(|n| 34.0 + 2.0 * f64::from(n)));
        let line = |start: &f64| Line {
            start: Some(*start),
            text: "Over the sea and over".into(),
            words: vec![Word {
                start: *start,
                end: start + 0.3,
                from: 0,
                to: 4,
            }],
        };
        let lines: Vec<Line> = starts.iter().map(line).collect();
        let song = Song::new("id", "Name", Palette::without(4), 640.0, Some(&lines));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let page = Page::new(ui.painter(), &song, ["Name", "Artist"], &lines);
            let step = 1.0 / 60.0;
            let view = |at: f64| {
                let begun = |block: &Block| block.start <= at + block.lead;
                let n = page.0.iter().rposition(begun).unwrap();
                (n, page.seen(n, area, at, 0))
            };
            for frame in 0..(60.0 / step) as usize {
                let at = frame as f64 * step;
                let ((n, a), (_, b)) = (view(at), view(at + step));
                let larger = (b.scale / a.scale).ln().abs();
                assert!(larger < 0.12, "at {at}: {larger}");
                assert!((b.turn - a.turn).abs() < 0.16, "at {at}");
                // The middle of the line, on the screen.
                let block = &page.0[n];
                let middle = along(block.from, ways(block.turns).0, block.size[0] / 2.0);
                let far = b.place(area, middle) - a.place(area, middle);
                assert!(far.length() < 90.0, "at {at}: {far:?}");
            }
            let turns = |n: &usize| page.0[*n].turns != page.0[n - 1].turns;
            assert!((1..page.0.len()).any(|n| turns(&n)));
            let last = page.seen(page.0.len() - 1, area, 640.0, 0);
            assert!(last.scale > 0.0 && last.centre.iter().all(|at| at.is_finite()));
        });
        output.textures_delta.clear();
    }

    /// Where lines follow each other without a rest, a turn waits for the last
    /// word before it, and is there for the first one after.
    #[test]
    fn a_turn_loses_neither_word_beside_it() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));
        let ctx = egui::Context::default();
        let _fonts = crate::theme::install(&ctx);
        let lines: Vec<Line> = (0..60)
            .map(|n| {
                let start = 3.0 * f64::from(n);
                let words = [(0, 4), (5, 8), (9, 12)];
                let word = |(n, (from, to)): (usize, (usize, usize))| Word {
                    start: start + n as f64,
                    end: start + n as f64 + 1.0,
                    from,
                    to,
                };
                Line {
                    start: Some(start),
                    text: "Over the sea".into(),
                    words: words.into_iter().enumerate().map(word).collect(),
                }
            })
            .collect();
        let song = Song::new("id", "Name", Palette::without(4), 180.0, Some(&lines));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let page = Page::new(ui.painter(), &song, ["Name", "Artist"], &lines);
            let mut turned = 0;
            for n in 3..page.0.len() {
                let (before, block) = (&page.0[n - 1], &page.0[n]);
                if before.turns == block.turns {
                    continue;
                }
                turned += 1;
                // Where a part of a line is in the window, at a moment.
                let shows = |of: &Block, at: f64, x: f64, y: f64| {
                    let (read, down) = ways(of.turns);
                    let newest = if at >= block.start - block.lead {
                        n
                    } else {
                        n - 1
                    };
                    let to = along(of.from, read, x * of.size[0]);
                    let to = along(to, down, y * of.size[1]);
                    let place = page.seen(newest, area, at, 0).place(area, to);
                    assert!(area.contains(place), "at {at}: {place:?}");
                };
                // (Its last word is sung for the second before the next.)
                for early in [1.0, 0.8, 0.6, 0.4, 0.25] {
                    shows(before, block.start - early, 0.85, 0.7);
                }
                for late in [0.1, 0.3, 0.6] {
                    shows(block, block.start + late, 0.12, 0.3);
                }
            }
            assert!(turned > 5, "{turned}");
        });
        output.textures_delta.clear();
    }
}
