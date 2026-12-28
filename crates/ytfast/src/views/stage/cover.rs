//! The cover comes alive: made of dots, tiles, lines or rings (each song
//! its own kind), whole on the right, coming apart on the left where the
//! words are. The bass runs through it as a ring.

use egui::{Color32, ColorImage, Pos2, Rect, TextureId, Vec2, pos2, vec2};

use super::Scene;
use super::ink::{Brush, Lab, Mark, chance, faint, smooth};
use super::place::shades;
use super::song::{Hour, Song};
use super::verse::{Look, left_room, verse, waiting};
use crate::motion::mix;

pub fn paper(song: &Song) -> Lab {
    match song.hour {
        Hour::Mist => song.palette.light.tone(0.93, 0.01, 0.02),
        _ => song.palette.deep.tone(0.13, 0.02, 0.05),
    }
}

pub fn ink(song: &Song) -> Lab {
    match song.hour {
        Hour::Mist => song.palette.deep.tone(0.30, 0.03, 0.06),
        _ => Lab::WHITE,
    }
}

/// One dot, tile, or point of a line.
struct Piece {
    at: Pos2,
    /// Half as wide as it is; along `across` for a line's.
    size: f32,
    across: Vec2,
    color: Color32,
    /// How far it has come loose, 0 to 1.
    loose: f32,
    /// Its own moment in its swaying.
    phase: f32,
}

/// The cover in pieces, made once for a song and a size.
pub struct Print {
    /// Lines, each its points; else one list of pieces that stand alone.
    lines: Vec<Vec<Piece>>,
    /// The pieces' shape; `None` for lines.
    mark: Option<Mark>,
    centre: Pos2,
    side: f32,
}

/// The cover's side of the window: a square on its right.
fn square(area: Rect) -> Rect {
    let side = area.height();
    Rect::from_min_size(pos2(area.right() - side, area.top()), Vec2::splat(side))
}

impl Print {
    pub fn new(song: &Song, area: Rect, cover: &ColorImage) -> Self {
        let place = square(area);
        let side = place.height();
        let pale = song.hour == Hour::Mist;
        let [wide, high] = cover.size;
        let own = wide.min(high).max(1);
        let mut lights: Vec<f32> = cover.pixels.iter().map(|c| Lab::of(*c).l).collect();
        lights.sort_by(f32::total_cmp);
        let light = |part: f32| lights.get((lights.len() as f32 * part) as usize);
        let low = light(0.02).copied().unwrap_or(0.0);
        let high_light = light(0.98).copied().unwrap_or(1.0);
        // What the cover (its middle square) is at a place: how much of it
        // there is, and its colour. A dark cover's lights and darks, or a
        // pale one's, are told apart as far as they go.
        let seen = |at: Pos2| {
            let from = ((at - place.min) / side).clamp(Vec2::ZERO, Vec2::splat(0.999));
            let x = (wide - own) / 2 + (from.x * own as f32) as usize;
            let y = (high - own) / 2 + (from.y * own as f32) as usize;
            let color = cover.pixels.get(y * wide + x).copied();
            let color = Lab::of(color.unwrap_or(Color32::GRAY));
            let level = ((color.l - low) / (high_light - low).max(0.12)).clamp(0.0, 1.0);
            if pale {
                let ink = color.tone(mix(0.36, 0.80, level), 0.045, 0.13);
                (1.0 - level, ink.rgb())
            } else {
                let own = Lab {
                    l: color.l.clamp(0.27, 0.96),
                    a: color.a * 1.12,
                    b: color.b * 1.12,
                };
                (level, own.rgb())
            }
        };
        let whole = |at: Pos2| smooth(place.left() - side * 0.42, place.left() + side * 0.38, at.x);
        let cell = side / 72.0;
        let piece = |at: Pos2, across: Vec2, key: u64, size: &dyn Fn(f32) -> f32| {
            let keep = whole(at);
            let loose = (1.0 - keep).powi(2);
            // (Loose pieces have come from further in.)
            let from = if across == Vec2::ZERO {
                let off = vec2(0.55 * chance(key + 1), 0.25 * (chance(key + 2) - 0.5));
                at + off * loose * side
            } else {
                at
            };
            let (much, color) = seen(from);
            Piece {
                at,
                size: size(much) * cell * mix(0.35, 1.0, keep),
                across,
                color: faint(color, keep.powf(0.6)),
                loose,
                phase: chance(key + 3) * std::f32::consts::TAU,
            }
        };
        let kind = (song.seed >> 4) % 4;
        let mut lines = Vec::new();
        match kind {
            0 | 1 => {
                let mut all = Vec::new();
                let size = |much: f32| 0.23 + 0.33 * much.powf(0.8);
                for row in 0..=(area.height() / cell) as u64 {
                    for column in 0..=(area.width() / cell) as u64 {
                        let key = song.seed.wrapping_add((row * 4_001 + column) * 8);
                        let off = if row % 2 == 1 { 0.5 } else { 0.0 };
                        let at = area.min + vec2(column as f32 + off, row as f32 + 0.5) * cell;
                        if chance(key) < whole(at) * 1.15 {
                            all.push(piece(at, Vec2::ZERO, key, &size));
                        }
                    }
                }
                lines.push(all);
            }
            2 => {
                let size = |much: f32| 0.05 + 0.40 * much.powf(1.2);
                for row in 0..(area.height() / cell) as u64 {
                    let y = area.top() + (row as f32 + 0.5) * cell;
                    let count = (area.width() / cell / 1.1) as u64;
                    let point = |n: u64| {
                        let x = area.left() + area.width() * n as f32 / count as f32;
                        piece(pos2(x, y), Vec2::DOWN, row * 8, &size)
                    };
                    lines.push((0..=count).map(point).collect());
                }
            }
            _ => {
                let size = |much: f32| 0.10 + 0.36 * much;
                let centre = place.center();
                let far = (area.left_top() - centre).length();
                for ring in 0..(far / cell) as u64 {
                    let round = (ring as f32 + 0.5) * cell;
                    let count = ((std::f32::consts::TAU * round / cell / 1.2) as u64).max(12);
                    let mut line = Vec::new();
                    for n in 0..=count {
                        let way = Vec2::angled(n as f32 / count as f32 * std::f32::consts::TAU);
                        let at = centre + way * round;
                        // (Only what is in the window, and some of it left.)
                        if area.expand(cell * 2.0).contains(at) && whole(at) > 0.01 {
                            line.push(piece(at, way, ring * 8, &size));
                        } else if !line.is_empty() {
                            lines.push(std::mem::take(&mut line));
                        }
                    }
                    lines.push(line);
                }
            }
        }
        Self {
            lines,
            mark: match kind {
                0 => Some(Mark::Disc),
                1 => Some(Mark::Square),
                _ => None,
            },
            centre: place.center(),
            side,
        }
    }

    fn paint(&self, scene: &Scene<'_>, marks: TextureId) -> Brush {
        let Scene { at, bass, .. } = *scene;
        let cell = self.side / 72.0;
        let mut brush = Brush::new(marks);
        // The bass goes out from the middle as a ring, as it fades.
        let ring = mix(0.46, 0.10, bass) * self.side;
        let wide = self.side * 0.10;
        let rise = |at: Pos2| {
            let from = ((at - self.centre).length() - ring).abs() / wide;
            if from > 2.5 {
                0.0
            } else {
                bass * (-from * from).exp()
            }
        };
        let slow = |pace: f64| (at * pace) as f32;
        let (first, second) = (slow(0.7), slow(0.5));
        let lit = |color: Color32, rise: f32| {
            if rise > 0.02 {
                color.lerp_to_gamma(Color32::WHITE, 0.16 * rise)
            } else {
                color
            }
        };
        for line in &self.lines {
            if let Some(mark) = self.mark {
                for piece in line {
                    let rise = rise(piece.at);
                    let sway = vec2(
                        (first + piece.phase).sin(),
                        (second + 2.0 * piece.phase).cos(),
                    );
                    let at = piece.at + sway * piece.loose * cell * 0.7;
                    let mut size = piece.size * (1.0 + 0.45 * rise);
                    let mut turn = 0.0;
                    if mark == Mark::Square {
                        // On a corner, turning as it comes loose.
                        size *= 0.92;
                        turn = std::f32::consts::FRAC_PI_4
                            + piece.loose * (piece.phase - 3.0) * 0.5
                            + 0.35 * rise;
                    }
                    brush.mark(mark, at, Vec2::splat(size), turn, lit(piece.color, rise));
                }
            } else {
                brush.ribbon(line.iter().map(|piece| {
                    let rise = rise(piece.at);
                    let along = piece.at.x + piece.at.y;
                    let sway = (along / cell * 0.17 + first).sin() * piece.loose * 1.3
                        + (along / cell * 0.35 + 2.0 * first).sin() * rise * 0.55;
                    (
                        piece.at + piece.across * sway * cell,
                        piece.across * piece.size * (1.0 + 0.3 * rise),
                        lit(piece.color, rise),
                    )
                }));
            }
        }
        brush
    }
}

pub fn show(scene: &Scene<'_>, print: Option<&Print>) {
    let Scene {
        painter,
        area,
        song,
        ..
    } = *scene;
    let paper = paper(song).rgb();
    painter.rect_filled(area, 0.0, paper);
    if let Some(print) = print {
        let mut brush = print.paint(scene, scene.marks);
        // The words' side is quieter.
        let quiet = faint(paper, 0.66);
        let [from, to] = [0.50, 0.72].map(|at| area.left() + area.width() * at);
        let part = |from: f32, to: f32| Rect::from_x_y_ranges(from..=to, area.y_range());
        brush.block(part(area.left(), from), quiet, quiet);
        let end = part(from, to);
        let corners = [
            end.left_top(),
            end.right_top(),
            end.right_bottom(),
            end.left_bottom(),
        ];
        let gone = Color32::TRANSPARENT;
        brush.quad(corners, [quiet, gone, gone, quiet]);
        brush.paint(painter);
    }
    let pale = song.hour == Hour::Mist;
    let ink = ink(song).rgb();
    let (w, h) = (area.width(), area.height());
    let look = Look {
        size: (h * 0.125).min(w * 0.08),
        ink,
        now: song
            .palette
            .accent
            .tone(if pale { 0.52 } else { 0.86 }, 0.10, 0.17)
            .rgb(),
        waits: waiting(song.letters, ink, paper, 0.36),
        centred: false,
    };
    verse(scene, left_room(area), &look, |shape, size| {
        shades(painter, shape, paper, (size * 0.03).clamp(1.5, 5.0));
    });
}

#[cfg(test)]
mod tests {
    use super::super::ink::contrast;
    use super::super::song::some_songs;
    use super::*;

    #[test]
    fn the_words_can_be_read_beside_every_cover() {
        for song in some_songs() {
            let found = contrast(ink(&song).rgb(), paper(&song).rgb());
            assert!(found >= 7.0, "{found}: {:?}", song.palette);
        }
    }

    /// Every kind, from a cover of any shape; few enough pieces to move
    /// thirty times a second.
    #[test]
    fn a_cover_of_any_shape_comes_apart() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1707.0, 1019.0));
        for size in [[150, 150], [150, 84], [1, 1]] {
            let cover = ColorImage::filled(size, Color32::from_rgb(180, 60, 20));
            for song in some_songs().iter().take(12) {
                let print = Print::new(song, area, &cover);
                let count: usize = print.lines.iter().map(Vec::len).sum();
                assert!((2_000..14_000).contains(&count), "{count}");
            }
        }
    }
}
