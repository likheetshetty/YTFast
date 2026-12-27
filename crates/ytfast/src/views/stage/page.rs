//! The whole song on one page: each line set against the side of all the
//! ones before, as long as they are together, so that the letters grow and
//! the page with them. The view flies from line to line and turns to read
//! it; where the words rest, it draws back to show the page.

use egui::epaint::TextShape;
use egui::text::LayoutJob;
use egui::{Color32, FontId, Painter, Rect, Shape, Stroke, TextFormat, pos2, vec2};

use super::ink::{Lab, chance, faint, smooth};
use super::poster::{self, Colours};
use super::song::Song;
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
    /// Its words, of the line's parts.
    words: std::ops::Range<usize>,
    top: f64,
    /// How much larger its letters are than they are kept.
    scale: f64,
}

struct Block {
    line: usize,
    turns: i32,
    from: Point,
    size: [f64; 2],
    rows: Vec<Row>,
    /// Set in its own colour, its letters in the page's.
    filled: bool,
    /// The page's corners once this line is on it.
    page: [Point; 2],
}

/// Every line in its place, made once for a song.
pub struct Page(Vec<Block>);

fn words_of(line: &Line, song: &Song) -> Vec<String> {
    let parts = parts(line);
    let word = |part: &(&str, f64, f64)| poster::cased(song, part.0);
    parts.iter().map(word).collect()
}

fn font(painter: &Painter, song: &Song, line: &Line) -> FontId {
    poster::font(painter, song, line)
}

impl Page {
    pub fn new(painter: &Painter, song: &Song, lines: &[Line]) -> Self {
        const WIDE: f64 = 1000.0;
        let mut blocks: Vec<Block> = Vec::new();
        let mut turns = 0;
        for (n, line) in lines.iter().enumerate() {
            let words = words_of(line, song);
            if words.is_empty() {
                continue;
            }
            let key = song.seed.wrapping_add(n as u64 * 4 + 300);
            let page = blocks.last().map(|block| block.page);
            if page.is_some() && chance(key) < 0.42 {
                turns = match turns {
                    0 if chance(key + 1) < 0.5 => 1,
                    0 => -1,
                    _ => 0,
                };
            }
            let (read, down) = ways(turns);
            // The page's side this line goes to: as long as it, just past it.
            let (from, wide) = match page {
                None => ([0.0, 0.0], WIDE),
                Some(page) => {
                    let corners = [
                        page[0],
                        [page[1][0], page[0][1]],
                        page[1],
                        [page[0][0], page[1][1]],
                    ];
                    let on = |way: Point| corners.map(|c| c[0] * way[0] + c[1] * way[1]);
                    let least = on(read).into_iter().fold(f64::MAX, f64::min);
                    let most = on(read).into_iter().fold(f64::MIN, f64::max);
                    let past = on(down).into_iter().fold(f64::MIN, f64::max);
                    let gap = (most - least) * 0.028;
                    let from = along(along([0.0; 2], read, least), down, past + gap);
                    (from, most - least)
                }
            };
            let font = font(painter, song, line);
            let joined = parts(line).iter().all(|part| unspaced(part.0));
            let filled = chance(key + 2) < 0.3 && page.is_some();
            let edge = if filled { wide * 0.035 } else { 0.0 };
            let room = vec2(1000.0, 430.0);
            let ends = poster::broken(painter, &words, joined, &font, room, 22.0, 2);
            let (mut top, mut first) = (edge, 0);
            let mut rows = Vec::new();
            for end in ends {
                let job = job(&words[first..end], joined, &font, |_| Color32::WHITE);
                let ink = painter.layout_job(job).mesh_bounds;
                if ink.is_positive() {
                    let scale = (wide - 2.0 * edge) / f64::from(ink.width());
                    rows.push(Row {
                        words: first..end,
                        top: top - f64::from(ink.top()) * scale,
                        scale,
                    });
                    top += f64::from(ink.height()) * scale + wide * 0.02;
                }
                first = end;
            }
            let tall = top - wide * 0.02 + edge;
            let to = along(along(from, read, wide), down, tall);
            let page = page.unwrap_or([from, from]);
            let low = |i: usize| page[0][i].min(from[i]).min(to[i]);
            let high = |i: usize| page[1][i].max(from[i]).max(to[i]);
            blocks.push(Block {
                line: n,
                turns,
                from,
                size: [wide, tall],
                rows,
                filled,
                page: [[low(0), low(1)], [high(0), high(1)]],
            });
        }
        Self(blocks)
    }

    /// The view of block `n`, or of the page as it is then.
    fn view(&self, n: usize, area: Rect, whole: bool) -> View {
        let block = &self.0[n];
        let (read, down) = ways(block.turns);
        let (centre, size) = if whole {
            let [low, high] = block.page;
            let size = [high[0] - low[0], high[1] - low[1]];
            let size = if block.turns == 0 { size } else { [size[1], size[0]] };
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
        let word = if last { word.clone() } else { format!("{word} ") };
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
    let Some(now) = scene.now else {
        return;
    };
    // (The last line with words, by now.)
    let Some(n) = blocks.iter().rposition(|block| block.line <= now) else {
        return;
    };
    let line = &scene.lines[blocks[n].line];
    let start = line.start.unwrap_or(0.0);
    let end = line.words.last().map_or(start, |word| word.end);
    let next = blocks.get(n + 1).and_then(|b| scene.lines[b.line].start);
    // On its way from the line before; slowly nearer while it is sung; and
    // back to see the page in a long rest.
    let t = f64::from(smooth(0.0, 1.0, ((at - start + 0.45) / 0.8) as f32));
    let mut view = page.view(n, area, false);
    view.scale *= 1.0 + 0.012 * (at - start).clamp(0.0, 6.0);
    if t < 1.0 && n > 0 {
        view = page.view(n - 1, area, rested(scene, page, n)).to(view, t);
    }
    if next.is_none_or(|next| next - end > REST) {
        let back = f64::from(smooth(0.0, 1.0, ((at - end - 1.2) / 2.4) as f32));
        view = view.to(page.view(n, area, true), back);
    }
    let edge = area.expand(8.0);
    for (i, block) in blocks[..=n].iter().enumerate().rev() {
        let (read, down) = ways(block.turns);
        let corner = |x: f64, y: f64| {
            let at = along(along(block.from, read, block.size[0] * x), down, block.size[1] * y);
            view.place(area, at)
        };
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| corner(x, y));
        // (Too small to see, and all before it smaller still.)
        if block.size[1] * view.scale < 3.0 {
            break;
        }
        if !edge.intersects(Rect::from_points(&corners)) {
            continue;
        }
        let come = if i == n { coming(at, start - 0.35, 0.4) } else { 1.0 };
        let line = &scene.lines[block.line];
        let parts = parts(line);
        let words = words_of(line, song);
        let font = font(painter, song, line);
        let joined = parts.iter().all(|part| unspaced(part.0));
        let tone = [colours.ink, colours.now, colours.ink.to(colours.figure, 0.35)];
        let own = tone[(chance(song.seed.wrapping_add(i as u64 + 900)) * 2.99) as usize];
        let (ink, sung) = if block.filled {
            let fill = tone[i % 2].rgb();
            painter.add(Shape::convex_polygon(corners.to_vec(), faint(fill, come), Stroke::NONE));
            (colours.paper.rgb(), colours.paper.rgb())
        } else if i == n {
            (colours.ink.rgb(), colours.now.rgb())
        } else {
            (own.rgb(), own.rgb())
        };
        let turn = std::f64::consts::FRAC_PI_2 * f64::from(block.turns) + view.turn;
        for row in &block.rows {
            let color = |n: usize| {
                let (_, start, end) = parts[row.words.start + n];
                let come = coming(at + 0.05, start, 0.16);
                let over = coming(at, end, 0.35);
                faint(ink, 0.24).lerp_to_gamma(sung.lerp_to_gamma(ink, over), come)
            };
            let galley = painter.layout_job(job(&words[row.words.clone()], joined, &font, color));
            let ink_left = f64::from(galley.mesh_bounds.left());
            let edge = if block.filled { block.size[0] * 0.035 } else { 0.0 };
            let from = along(
                along(block.from, read, edge - ink_left * row.scale),
                down,
                row.top,
            );
            let mut shape = TextShape::new(pos2(0.0, 0.0), galley, Color32::WHITE)
                .with_opacity_factor(come);
            let scale = (row.scale * view.scale) as f32;
            shape.transform(egui::emath::TSTransform::from_scaling(scale));
            shape.pos = view.place(area, from);
            painter.add(shape.with_angle(turn as f32));
        }
    }
}

/// A rest so long shows the page, in seconds.
const REST: f64 = 6.0;

/// Whether the page showed whole before block `n` came.
fn rested(scene: &Scene<'_>, page: &Page, n: usize) -> bool {
    let line = &scene.lines[page.0[n - 1].line];
    let end = line.words.last().map_or(0.0, |word| word.end);
    let start = scene.lines[page.0[n].line].start.unwrap_or(0.0);
    start - end > REST
}

/// The colour names have on it.
pub fn ink(song: &Song) -> Lab {
    poster::colours(song).ink
}
