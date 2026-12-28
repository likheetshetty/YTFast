//! A place for every song: a city, a sea, mountains... in the cover's
//! colours, its skyline as high as the words come fast. The sun or the moon
//! crosses it once while the song plays, and every word sung leaves
//! something lit behind: a window, a lantern, a star.

use std::sync::Arc;

use egui::epaint::TextShape;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2, pos2, vec2};

use super::ink::{Brush, Lab, Mark, chance, faint, light, smooth};
use super::song::{Air, Hour, Land, Song};
use super::verse::{Look, verse, waiting};
use super::{Scene, coming};
use crate::motion::mix;

/// Where the sky ends, of the height.
const HORIZON: f32 = 0.70;
/// Where the city stands on its water.
const QUAY: f32 = 0.80;
/// The words' part of the sky: nothing bright is behind it.
pub const WORDS: (f32, f32) = (0.09, 0.50);

/// The sky from its top to its horizon and what it lies on, by height.
fn sky(song: &Song) -> [(f32, Lab); 6] {
    let p = &song.palette;
    match song.hour {
        Hour::Night => [
            (0.0, p.deep.tone(0.12, 0.03, 0.06)),
            (0.4, p.main.tone(0.24, 0.06, 0.12)),
            (0.55, p.main.to(p.accent, 0.5).tone(0.33, 0.08, 0.15)),
            (0.68, p.accent.tone(0.46, 0.10, 0.20)),
            (0.74, p.accent.tone(0.62, 0.10, 0.20)),
            (1.0, p.accent.tone(0.30, 0.05, 0.10)),
        ],
        Hour::Dusk => [
            (0.0, p.deep.tone(0.27, 0.07, 0.12)),
            (0.38, p.main.tone(0.41, 0.08, 0.13)),
            (0.52, p.main.to(p.accent, 0.6).tone(0.53, 0.08, 0.13)),
            (0.64, p.accent.tone(0.68, 0.08, 0.13)),
            (0.74, p.light.tone(0.85, 0.05, 0.09)),
            (1.0, p.light.tone(0.80, 0.05, 0.09)),
        ],
        Hour::Blaze => [
            (0.0, p.accent.tone(0.24, 0.08, 0.12)),
            (0.30, p.accent.tone(0.40, 0.14, 0.18)),
            (0.50, p.accent.to(p.main, 0.28).tone(0.57, 0.16, 0.21)),
            (0.64, p.accent.to(p.main, 0.62).tone(0.74, 0.15, 0.19)),
            (0.74, p.main.tone(0.88, 0.11, 0.15)),
            (1.0, p.main.tone(0.80, 0.10, 0.15)),
        ],
        Hour::Mist => [
            (0.0, p.main.tone(0.80, 0.022, 0.04)),
            (0.4, p.main.tone(0.89, 0.012, 0.03)),
            (0.55, p.main.to(p.accent, 0.5).tone(0.91, 0.02, 0.04)),
            (0.66, p.accent.tone(0.93, 0.03, 0.05)),
            (0.74, p.accent.tone(0.95, 0.025, 0.04)),
            (1.0, p.main.tone(0.80, 0.02, 0.03)),
        ],
    }
}

fn sky_at(sky: &[(f32, Lab)], height: f32) -> Lab {
    let next = sky.iter().position(|stop| stop.0 >= height);
    match next {
        Some(0) => sky[0].1,
        Some(n) => {
            let (from, to) = (sky[n - 1], sky[n]);
            from.1.to(to.1, (height - from.0) / (to.0 - from.0))
        }
        None => sky[sky.len() - 1].1,
    }
}

/// The colour behind the words, and theirs.
pub fn paper(song: &Song) -> Lab {
    sky_at(&sky(song), 0.3)
}

pub fn ink(song: &Song) -> Lab {
    match song.hour {
        Hour::Mist => song.palette.deep.tone(0.30, 0.03, 0.06),
        _ => Lab::WHITE,
    }
}

/// Land at a distance: 0 the air's own colour, 1 dark and near.
fn earth(song: &Song, near: f32) -> Lab {
    let p = &song.palette;
    let air = match song.hour {
        Hour::Night => p.accent.tone(0.62, 0.10, 0.20),
        Hour::Dusk => p.accent.tone(0.74, 0.08, 0.12),
        Hour::Blaze => p.accent.to(p.main, 0.45).tone(0.70, 0.15, 0.19),
        Hour::Mist => p.accent.tone(0.93, 0.025, 0.04),
    };
    // (In the cover's dark colour, or in the air's where the two are far
    // apart: between red and green lies mud.)
    let kin = p.deep.a * air.a + p.deep.b * air.b > 0.3 * p.deep.strength() * air.strength();
    let dark = if kin { p.deep } else { air };
    let ground = match song.hour {
        Hour::Night => dark.tone(0.13, 0.03, 0.09),
        Hour::Dusk => dark.tone(0.15, 0.03, 0.09),
        Hour::Blaze => p.accent.tone(0.13, 0.03, 0.09),
        Hour::Mist => dark.tone(0.50, 0.015, 0.04),
    };
    air.to(ground, near)
}

/// A line of hills, always the same for `seed`: about -1 to 1.
fn hills(seed: u64, at: f32, rough: f32) -> f32 {
    let (mut sum, mut size) = (0.0, 0.5);
    let mut pace = 1.7 + 1.4 * chance(seed);
    for n in 1..=7 {
        sum += size * (std::f32::consts::TAU * (pace * at + chance(seed + n))).sin();
        size *= rough;
        pace *= 1.93;
    }
    sum
}

/// What a word leaves behind, and when.
#[derive(Clone, Copy)]
struct Left {
    when: f64,
    at: Pos2,
    size: Vec2,
    color: Color32,
}

/// What of a place never moves, made once for a song and a size.
pub struct Ground {
    behind: Arc<Mesh>,
    land: Arc<Mesh>,
    left: Vec<Left>,
    stars: Vec<Left>,
}

impl Ground {
    pub fn new(song: &Song, area: Rect, marks: TextureId) -> Self {
        let mut behind = Brush::new(marks);
        let sky = sky(song);
        const BANDS: usize = 48;
        for band in 0..BANDS {
            let (from, to) = (band as f32 / BANDS as f32, (band + 1) as f32 / BANDS as f32);
            let place = Rect::from_x_y_ranges(
                area.x_range(),
                mix(area.top(), area.bottom(), from)..=mix(area.top(), area.bottom(), to),
            );
            let (top, low) = (sky_at(&sky, from).rgb(), sky_at(&sky, to).rgb());
            behind.block(place, top, low);
        }
        let mut made = Self {
            behind: Arc::new(behind.0),
            land: Arc::default(),
            left: Vec::new(),
            stars: Vec::new(),
        };
        let Some((land, _)) = song.place else {
            return made;
        };
        // (A city's own lights outshine the stars.)
        if matches!(song.hour, Hour::Night | Hour::Dusk) && land != Land::City {
            made.stars = stars(song, area);
        }
        let mut brush = Brush::new(marks);
        made.left = match land {
            Land::City => city(&mut brush, song, area),
            Land::Sea => sea(&mut brush, song, area),
            Land::Mountains => mountains(&mut brush, song, area),
            Land::Dunes => dunes(&mut brush, song, area),
            Land::Forest => forest(&mut brush, song, area),
            Land::Clouds => clouds(&mut brush, song, area),
        };
        made.land = Arc::new(brush.0);
        made
    }
}

fn stars(song: &Song, area: Rect) -> Vec<Left> {
    let star = |(n, when): (usize, &f64)| {
        let n = song.seed.wrapping_add(n as u64 * 8);
        Left {
            when: *when,
            at: area.min + area.size() * vec2(chance(n), 0.60 * chance(n + 1).powf(1.3)),
            size: Vec2::splat(area.height() * mix(0.0009, 0.0024, chance(n + 2))),
            color: Color32::WHITE,
        }
    };
    song.marks.iter().enumerate().map(star).collect()
}

fn line(area: Rect, step: f32, height: impl Fn(f32) -> f32) -> Vec<Pos2> {
    let steps = (area.width() / step).ceil().max(1.0) as usize;
    let point = |n: usize| {
        let at = n as f32 / steps as f32;
        pos2(area.left() + area.width() * at, height(at))
    };
    (0..=steps).map(point).collect()
}

/// The lamps the words leave on a slope, where the song was then.
fn lamps(song: &Song, area: Rect, slope: impl Fn(f32) -> f32, deep: f32) -> Vec<Left> {
    let p = &song.palette;
    let colors = match song.hour {
        Hour::Mist => [
            p.accent.tone(0.70, 0.12, 0.16),
            p.accent.tone(0.66, 0.10, 0.15),
        ],
        _ => [
            p.light.tone(0.93, 0.08, 0.14),
            p.second.tone(0.88, 0.08, 0.14),
        ],
    };
    let lamp = |(n, when): (usize, &f64)| {
        let n = song.seed.wrapping_add(n as u64 * 8 + 4);
        let at = song.through(*when) + 0.05 * (chance(n) - 0.5);
        let down = chance(n + 1).powf(1.4);
        Left {
            when: *when,
            at: pos2(
                area.left() + area.width() * at,
                slope(at) + area.height() * (0.012 + deep * down),
            ),
            size: Vec2::splat(area.height() * mix(0.0016, 0.0042, down)),
            color: colors[(n % 2) as usize].rgb(),
        }
    };
    song.marks.iter().enumerate().map(lamp).collect()
}

fn city(brush: &mut Brush, song: &Song, area: Rect) -> Vec<Left> {
    let (w, h) = (area.width(), area.height());
    let water = area.top() + h * QUAY;
    let p = &song.palette;
    let lamp = match song.hour {
        Hour::Mist => [
            p.accent.tone(0.97, 0.03, 0.06),
            p.accent.tone(0.92, 0.06, 0.09),
            p.second.tone(0.95, 0.03, 0.06),
        ],
        _ => [
            p.accent.tone(0.82, 0.10, 0.18),
            p.second.tone(0.87, 0.08, 0.15),
            Lab::of(Color32::from_rgb(255, 214, 150)),
        ],
    }
    .map(Lab::rgb);
    let mut left = Vec::new();
    let mut below: Vec<(Rect, Color32)> = Vec::new();
    let (across, down) = (w * 0.0066, h * 0.0165);
    for (row, near, tall) in [(0u64, 0.40, 0.25), (1, 0.68, 0.235), (2, 0.93, 0.20)] {
        let (top, low) = (earth(song, near).rgb(), earth(song, near * 0.82).rgb());
        let dark = faint(earth(song, near * 0.55).rgb(), 0.28);
        let mut x = area.left() - w * 0.01;
        for n in 0.. {
            if x >= area.right() {
                break;
            }
            let key = song.seed.wrapping_add(row * 7_919 + n * 31);
            let wide = w * mix(0.018, 0.045, chance(key)) * (1.0 + 0.25 * row as f32);
            let at = (x + wide / 2.0 - area.left()) / w;
            // As high as the words come fast there, and each a little its own.
            let up = (0.20 + 0.72 * song.pace(at)) * mix(0.5, 1.15, chance(key + 1));
            let house = Rect::from_min_max(pos2(x, water - h * tall * up), pos2(x + wide, water));
            brush.block(house, top, low);
            let roof = chance(key + 2);
            let on_top = |wide: f32, tall: f32| {
                let centre = pos2(house.center().x, house.top() - tall / 2.0);
                Rect::from_center_size(centre, vec2(wide, tall))
            };
            if roof > 0.6 {
                brush.block(on_top(wide * 0.5, h * 0.018), top, top);
            } else if roof < 0.14 {
                brush.block(on_top(1.6, h * 0.026), top, top);
            }
            below.push((house, low));
            if row > 0 {
                let columns = ((wide - across) / across) as u64;
                let floors = ((house.height() - down) / down) as u64;
                for floor in 0..floors {
                    for column in 0..columns {
                        let key = key.wrapping_add(floor * 101 + column * 1_009 + 17);
                        let window = Rect::from_min_size(
                            house.min
                                + vec2(
                                    across * (column as f32 + 0.75),
                                    down * (floor as f32 + 0.7),
                                ),
                            vec2(across, down) * 0.5,
                        );
                        // Lit by a word sung when the song was about there.
                        let when = f64::from(at + 0.05 * (chance(key) - 0.5)) * song.length;
                        let word = song.marks.partition_point(|start| *start <= when);
                        let word = word.checked_sub(1).map(|n| song.marks[n]);
                        let word = word.filter(|start| when - start < 4.0);
                        match word.filter(|_| chance(key + 1) < 0.62) {
                            Some(when) => left.push(Left {
                                when,
                                at: window.center(),
                                size: window.size(),
                                color: lamp[(key % 3) as usize],
                            }),
                            None if chance(key + 1) < 0.8 => brush.block(window, dark, dark),
                            None => {}
                        }
                    }
                }
            }
            x += wide
                + if chance(key + 3) > 0.7 {
                    w * 0.006
                } else {
                    0.0
                };
        }
        // The streets' light, between one row of houses and the next.
        let streets = Rect::from_x_y_ranges(area.x_range(), water - h * 0.16..=water);
        let glow = p.accent.tone(0.55, 0.10, 0.20).rgb();
        brush.block(streets, Color32::TRANSPARENT, faint(glow, 0.22));
    }
    // The city again in its water.
    let deep = Rect::from_x_y_ranges(area.x_range(), water..=area.bottom());
    brush.block(deep, earth(song, 0.62).rgb(), earth(song, 0.97).rgb());
    for (house, color) in below {
        let foot = (water + house.height() * 0.8).min(area.bottom());
        let there = Rect::from_x_y_ranges(house.x_range(), water..=foot);
        brush.block(there, faint(color, 0.5), Color32::TRANSPARENT);
    }
    let edge = Rect::from_x_y_ranges(area.x_range(), water - 0.6..=water + 0.6);
    let shine = light(p.accent.tone(0.70, 0.10, 0.20).rgb(), 0.5);
    brush.block(edge, shine, shine);
    left
}

fn sea(brush: &mut Brush, song: &Song, area: Rect) -> Vec<Left> {
    let h = area.height();
    let top = area.top() + h * HORIZON;
    // Two headlands, on sides that are the song's.
    let side = |at: f32| if song.seed & 1 == 0 { at } else { 1.0 - at };
    for (n, near) in [(0u64, 0.18), (1, 0.34)] {
        let far = n == 0;
        let coast = line(area, 4.0, |at| {
            let at = side(at);
            let first = smooth(if far { 0.62 } else { 0.40 }, 0.12, at);
            let other = if far {
                0.55 * smooth(0.80, 1.0, at)
            } else {
                0.0
            };
            let tall = if far { 0.085 } else { 0.055 };
            let rough = 0.75 + 0.35 * hills(song.seed.wrapping_add(n * 9), at, 0.5);
            top - (first + other) * h * tall * rough
        });
        let (up, low) = (earth(song, near), earth(song, near * 0.7));
        brush.under(&coast, top, up.rgb(), low.rgb());
    }
    let sky = sky(song);
    let p = &song.palette;
    let (near, far) = match song.hour {
        Hour::Mist => (
            p.main.tone(0.66, 0.03, 0.05),
            p.main.tone(0.87, 0.015, 0.03),
        ),
        _ => (sky[0].1, sky_at(&sky, 0.6)),
    };
    let depth = area.bottom() - top;
    let middle = top + depth * 0.35;
    let half = far.to(near, 0.5).rgb();
    let water = |from: f32, to: f32| Rect::from_x_y_ranges(area.x_range(), from..=to);
    brush.block(water(top, middle), far.rgb(), half);
    brush.block(water(middle, area.bottom()), half, near.rgb());
    // The words leave paper lanterns.
    lanterns(song, area, 1.0, |near| {
        HORIZON + (1.0 - HORIZON) * mix(0.05, 0.93, near)
    })
}

/// Paper lanterns, smaller the further away; `height` says how high in the
/// window one so near is.
fn lanterns(song: &Song, area: Rect, large: f32, height: impl Fn(f32) -> f32) -> Vec<Left> {
    let accent = song.palette.accent;
    let color = if song.hour == Hour::Mist {
        accent.tone(0.78, 0.11, 0.15).rgb()
    } else {
        // (Paper with a flame in it is warm whatever the cover.)
        let warm = Lab::of(Color32::from_rgb(255, 196, 120));
        accent.tone(0.86, 0.08, 0.15).to(warm, 0.5).rgb()
    };
    let lantern = |(n, when): (usize, &f64)| {
        let n = song.seed.wrapping_add(n as u64 * 8 + 4);
        let near = chance(n).powf(1.5);
        let at = song.through(*when) + 0.05 * (chance(n + 1) - 0.5);
        Left {
            when: *when,
            at: area.min + area.size() * vec2(at, height(near)),
            size: Vec2::splat(area.height() * large * mix(0.0016, 0.0074, near)),
            color,
        }
    };
    song.marks.iter().enumerate().map(lantern).collect()
}

fn mountains(brush: &mut Brush, song: &Song, area: Rect) -> Vec<Left> {
    let h = area.height();
    let seed = song.seed;
    let peak = 0.25 + 0.5 * chance(seed);
    let height = |row: usize, at: f32| {
        let foot = area.top() + h * (HORIZON + [0.02, 0.06, 0.12, 0.20][row]);
        let tall = [0.15, 0.215, 0.12, 0.07][row];
        let rough = hills(seed.wrapping_add(11 * row as u64), at * 1.6, 0.55);
        let up = if row == 1 {
            let slope = (1.0 - 3.8 * (at - peak).abs()).max(0.0).powf(1.15);
            0.12 + 0.94 * slope + 0.05 * rough
        } else {
            0.45 + 0.35 * rough + 0.5 * song.pace(at)
        };
        foot - h * tall * up.max(0.02)
    };
    for (row, near) in [0.28, 0.50, 0.74, 0.93].into_iter().enumerate() {
        let ridge = line(area, 3.0, |at| height(row, at));
        let (up, low) = (earth(song, near), earth(song, near * 0.75));
        brush.under(&ridge, area.bottom(), up.rgb(), low.rgb());
        if row == 1 {
            // Snow, down to a ragged line.
            let snow = area.top() + h * (HORIZON + 0.06 - 0.215 * 0.66);
            let light = song.palette.light;
            let (up, low) = (light.tone(0.95, 0.01, 0.03), light.tone(0.86, 0.02, 0.05));
            for pair in ridge.windows(2) {
                let foot = |p: Pos2| {
                    let at = (p.x - area.left()) / area.width();
                    snow + h * 0.013 * hills(seed.wrapping_add(77), at * 26.0, 0.6)
                };
                let [a, b] = [pair[0], pair[1]];
                if a.y < foot(a) && b.y < foot(b) {
                    let corners = [a, b, pos2(b.x, foot(b)), pos2(a.x, foot(a))];
                    let (up, low) = (up.rgb(), low.rgb());
                    brush.quad(corners, [up, up, low, low]);
                }
            }
        }
    }
    lamps(song, area, |at| height(2, at), 0.16)
}

fn dunes(brush: &mut Brush, song: &Song, area: Rect) -> Vec<Left> {
    let h = area.height();
    let height = |row: usize, at: f32| {
        let foot = area.top() + h * (HORIZON + [0.02, 0.09, 0.17, 0.25][row]);
        let tall = [0.10, 0.11, 0.10, 0.08][row];
        let rough = hills(song.seed.wrapping_add(3 * row as u64), at * 0.62, 0.24);
        foot - h * tall * (0.30 + 0.75 * rough + 0.45 * song.pace(at))
    };
    for (row, near) in [0.22, 0.45, 0.72, 0.95].into_iter().enumerate() {
        let ridge = line(area, 4.0, |at| height(row, at));
        let (up, low) = (earth(song, near), earth(song, (near * 1.08).min(1.0)));
        brush.under(&ridge, area.bottom(), up.rgb(), low.rgb());
    }
    lamps(song, area, |at| height(2, at), 0.13)
}

fn forest(brush: &mut Brush, song: &Song, area: Rect) -> Vec<Left> {
    let (w, h) = (area.width(), area.height());
    let far = line(area, 4.0, |at| {
        let rough = hills(song.seed, at * 0.9, 0.4);
        area.top() + h * (HORIZON + 0.02 - 0.09 * (0.5 + 0.5 * rough))
    });
    let (up, low) = (earth(song, 0.24), earth(song, 0.16));
    brush.under(&far, area.bottom(), up.rgb(), low.rgb());
    // Rows of firs, higher where the words come fast.
    let ground = |row: usize, at: f32| {
        let rough = hills(song.seed.wrapping_add(5 + row as u64), at * 0.7, 0.35);
        area.top() + h * ([0.755, 0.80, 0.87][row] + 0.018 * rough)
    };
    for (row, near) in [0.46, 0.70, 0.94].into_iter().enumerate() {
        let apart = w * [0.011, 0.017, 0.036][row];
        let tall = h * [0.085, 0.13, 0.17][row];
        let (columns, seed) = ((w / apart) as i32, song.seed.wrapping_add(row as u64 * 977));
        let firs = line(area, [1.5, 1.5, 2.0][row], |at| {
            let x = at * w;
            let own = (x / apart) as i32;
            // (A tree reaches under its neighbours.)
            let trees = (own - 2..=own + 2).filter_map(|n| {
                let key = seed.wrapping_add_signed(i64::from(n) * 13);
                let stands = (n + 1) as f32 / (columns + 2) as f32;
                // (The near row leaves the middle open.)
                let open = row == 2 && smooth(0.12, 0.34, (stands - 0.5).abs()) < chance(key + 3);
                let up = tall
                    * (0.45 + 0.55 * song.pace(stands))
                    * mix(0.6, 1.2, chance(key))
                    * if row == 2 { 1.35 } else { 1.0 };
                let from = (x - (n as f32 + 0.5 + 0.5 * (chance(key + 1) - 0.5)) * apart).abs();
                // From its top, wider and wider, in tiers.
                let half = up * 0.21;
                let down = (from / half).min(1.0);
                let tier = 0.055 * (1.0 - (down * 4.0).fract());
                (!open && from < half).then_some(up * (1.0 - down + tier * down.min(0.5) * 2.0))
            });
            ground(row, at) - trees.fold(0.0, f32::max)
        });
        let (up, low) = (earth(song, near), earth(song, (near * 1.06).min(1.0)));
        brush.under(&firs, area.bottom(), up.rgb(), low.rgb());
    }
    // The words leave flowers in the grass.
    let p = &song.palette;
    let colors = [
        p.accent.tone(0.80, 0.10, 0.16),
        p.light.tone(0.94, 0.03, 0.08),
        p.second.tone(0.82, 0.08, 0.15),
    ]
    .map(Lab::rgb);
    let flower = |(n, when): (usize, &f64)| {
        let n = song.seed.wrapping_add(n as u64 * 8 + 4);
        let near = chance(n).powf(1.2);
        let at = song.through(*when) + 0.06 * (chance(n + 1) - 0.5);
        let from = ground(2, at) + h * 0.012;
        Left {
            when: *when,
            at: pos2(
                area.left() + w * at,
                mix(from, area.bottom() - h * 0.01, near),
            ),
            size: Vec2::splat(h * mix(0.0022, 0.0066, near)),
            color: colors[(n % 3) as usize],
        }
    };
    song.marks.iter().enumerate().map(flower).collect()
}

fn clouds(brush: &mut Brush, song: &Song, area: Rect) -> Vec<Left> {
    let (w, h) = (area.width(), area.height());
    let p = &song.palette;
    // Four banks, one before the other, each of round heads.
    let bank = |row: usize, at: f32| {
        let foot = area.top() + h * [0.77, 0.85, 0.95, 1.07][row];
        let wide = w * [0.055, 0.075, 0.10, 0.13][row];
        let x = at * w;
        let own = (x / wide) as i32;
        let heads = (own - 2..=own + 2).map(|n| {
            let key = song
                .seed
                .wrapping_add_signed((row as i64 * 501 + i64::from(n)) * 7);
            let stands = n as f32 * wide / w;
            let round = wide * mix(0.72, 1.1, chance(key)) * (0.8 + 0.35 * song.pace(stands));
            let from = x - (n as f32 + chance(key + 1)) * wide;
            let up = (round * round - from * from).max(0.0).sqrt();
            up + h * 0.03 * chance(key + 2)
        });
        foot - heads.fold(0.0, f32::max)
    };
    for row in 0..4 {
        let near = row as f32 / 3.0;
        let (up, low) = match song.hour {
            Hour::Night => (
                p.accent.tone(mix(0.60, 0.36, near), 0.05, 0.12),
                p.deep.tone(mix(0.34, 0.15, near), 0.04, 0.10),
            ),
            Hour::Dusk => (
                p.light.tone(mix(0.90, 0.76, near), 0.03, 0.08),
                p.main.tone(mix(0.70, 0.38, near), 0.06, 0.12),
            ),
            Hour::Blaze => (
                p.accent
                    .to(p.main, mix(0.80, 0.35, near))
                    .tone(mix(0.88, 0.66, near), 0.08, 0.15),
                p.accent.tone(mix(0.60, 0.24, near), 0.10, 0.16),
            ),
            Hour::Mist => (
                p.light.tone(mix(0.99, 0.96, near), 0.0, 0.015),
                p.main.tone(mix(0.90, 0.74, near), 0.015, 0.035),
            ),
        };
        let heads = line(area, 3.0, |at| bank(row, at));
        brush.under(
            &heads,
            area.top() + h * [0.93, 1.01, 1.10, 1.22][row],
            up.rgb(),
            low.rgb(),
        );
    }
    // The words let paper lanterns up.
    lanterns(song, area, 1.5, |near| 0.54 + 0.36 * (near * 97.0).fract())
}

// ---- What moves ----

/// `placed`: how far the land has come up, once the words have named it (0 to 1).
pub fn show(scene: &Scene<'_>, ground: &Ground, placed: f32) {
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
    let p = &song.palette;
    painter.add(Shape::Mesh(Arc::clone(&ground.behind)));
    let mut brush = Brush::new(scene.marks);
    for (n, star) in ground.stars.iter().enumerate() {
        let come = coming(at, star.when, 0.8);
        if come <= 0.0 {
            // There already, hardly seen.
            brush.disc(star.at, 0.8, Color32::from_white_alpha(60));
            continue;
        }
        let turn = (at * (0.5 + 0.7 * f64::from(chance(n as u64))) + n as f64).sin() as f32;
        let bright = come * (0.86 + 0.14 * turn);
        brush.glow(star.at, star.size.x * 8.0, light(star.color, 0.34 * bright));
        brush.disc(
            star.at,
            star.size.x.max(0.8),
            faint(star.color, 0.92 * bright),
        );
    }

    // The sun, or the moon.
    let through = song.through(at);
    let round = h * match song.hour {
        Hour::Mist => 0.075,
        Hour::Blaze => 0.16,
        _ => 0.10,
    };
    // (Never up among the words.)
    let highest = HORIZON - WORDS.1 - round / h;
    let up = (std::f32::consts::PI * through).sin();
    let sun = pos2(
        area.left() + w * mix(0.10, 0.90, through),
        area.top() + h * (HORIZON - 0.02 - (highest - 0.02).max(0.0) * up),
    );
    let disc = match song.hour {
        Hour::Night => p.accent.tone(0.87, 0.04, 0.10),
        Hour::Dusk => p.light.tone(0.97, 0.01, 0.03),
        Hour::Blaze => p.light.tone(0.95, 0.06, 0.12),
        Hour::Mist => p.accent.tone(0.90, 0.07, 0.10),
    };
    if pale {
        let halo = p.accent.tone(0.90, 0.05, 0.08).rgb();
        brush.glow(sun, h * mix(0.5, 0.66, bass), faint(halo, 0.8));
    } else {
        let halo = p.accent.tone(0.72, 0.08, 0.18).rgb();
        brush.glow(
            sun,
            h * mix(0.52, 0.74, bass),
            light(halo, mix(0.42, 0.72, bass)),
        );
        brush.glow(sun, round * 2.4, light(disc.rgb(), mix(0.35, 0.6, bass)));
    }
    brush.paint(painter);
    painter.circle_filled(sun, round * mix(1.0, 1.05, bass), disc.rgb());

    let Some((land, air)) = song.place else {
        words(scene);
        return;
    };
    let down = vec2(0.0, (1.0 - placed) * h * (1.0 - HORIZON + 0.3));
    if placed < 1.0 {
        let mut land = Mesh::clone(&ground.land);
        land.translate(down);
        painter.add(Shape::mesh(land));
    } else {
        painter.add(Shape::Mesh(Arc::clone(&ground.land)));
    }
    let mut brush = Brush::new(scene.marks);
    match land {
        Land::City => windows(&mut brush, scene, &ground.left),
        Land::Sea => {
            waves(&mut brush, scene, sun.x, disc);
            lit_lanterns(&mut brush, scene, &ground.left, true);
        }
        Land::Clouds => lit_lanterns(&mut brush, scene, &ground.left, false),
        Land::Forest => {
            for (n, flower) in ground.left.iter().enumerate() {
                let come = coming(at, flower.when, 0.6);
                if come <= 0.0 {
                    break;
                }
                let sway = (at * 0.8 + n as f64 * 0.9).sin() as f32 * flower.size.x * 0.3;
                let (at, size) = (flower.at + vec2(sway, 0.0), flower.size.x * come);
                let soft = if pale {
                    faint(flower.color, 0.3)
                } else {
                    light(flower.color, 0.3)
                };
                brush.glow(at, size * 4.0, soft);
                for petal in 0..5 {
                    let way = Vec2::angled(petal as f32 * std::f32::consts::TAU / 5.0 + n as f32);
                    let reach = vec2(0.62, 0.48) * size;
                    brush.mark(
                        Mark::Disc,
                        at + way * size * 0.55,
                        reach,
                        way.angle(),
                        flower.color,
                    );
                }
                brush.disc(at, size * 0.3, Color32::from_rgb(255, 236, 170));
            }
        }
        Land::Mountains | Land::Dunes => {
            for lamp in &ground.left {
                let come = coming(at, lamp.when, 0.7);
                if come <= 0.0 {
                    break;
                }
                let lit = mix(0.42, 0.72, bass) * come;
                let lit = if pale {
                    faint(lamp.color, lit)
                } else {
                    light(lamp.color, lit)
                };
                brush.glow(lamp.at, lamp.size.x * 6.0, lit);
                brush.disc(lamp.at, lamp.size.x * come, lamp.color);
            }
        }
    }
    if placed < 1.0 {
        brush.0.translate(down);
    }
    weather(&mut brush, scene, air);
    brush.paint(painter);
    if air == Air::Birds {
        birds(scene);
    }
    words(scene);
}

/// Lanterns lit, bobbing; `afloat`, with their light in the water.
fn lit_lanterns(brush: &mut Brush, scene: &Scene<'_>, lanterns: &[Left], afloat: bool) {
    let pale = scene.song.hour == Hour::Mist;
    let flame = if pale {
        scene.song.palette.accent.tone(0.94, 0.06, 0.09).rgb()
    } else {
        Color32::from_rgb(255, 246, 224)
    };
    for (n, lantern) in lanterns.iter().enumerate() {
        let come = coming(scene.at, lantern.when, 0.7);
        if come <= 0.0 {
            break;
        }
        let (color, size) = (lantern.color, lantern.size.x * come);
        // (One in the air rises to its place.)
        let bob = (scene.at * 0.9 + n as f64 * 1.7).sin() as f32 * size;
        let bob = if afloat {
            bob * 0.25
        } else {
            bob + (1.0 - come) * size * 8.0
        };
        let at = lantern.at + vec2(0.0, bob);
        let lit = mix(0.42, 0.62, scene.bass) * come;
        let lit = if pale {
            faint(color, lit)
        } else {
            light(color, lit)
        };
        brush.glow(at, size * 5.0, lit);
        if afloat {
            let size = size * vec2(1.2, 3.0);
            let under = Rect::from_min_size(at + size * vec2(-0.5, 0.17), size);
            brush.block(under, faint(color, 0.35 * come), Color32::TRANSPARENT);
        }
        let body = at - vec2(0.0, size * 0.7);
        brush.mark(
            Mark::Square,
            body,
            vec2(0.75, 0.95) * size,
            0.0,
            faint(color, come),
        );
        brush.mark(
            Mark::Disc,
            body,
            vec2(0.42, 0.6) * size,
            0.0,
            faint(flame, 0.8 * come),
        );
    }
}

fn windows(brush: &mut Brush, scene: &Scene<'_>, windows: &[Left]) {
    let Scene {
        area,
        song,
        at,
        bass,
        ..
    } = *scene;
    let h = area.height();
    let water = area.top() + h * QUAY;
    // The streets, brighter with the bass.
    let streets = Rect::from_x_y_ranges(area.x_range(), water - h * 0.18..=water);
    let glow = song.palette.accent.tone(0.55, 0.10, 0.20).rgb();
    brush.block(streets, Color32::TRANSPARENT, light(glow, 0.26 * bass));
    for (n, window) in windows.iter().enumerate() {
        let come = coming(at, window.when, 0.5);
        if come <= 0.0 {
            continue;
        }
        let color = faint(window.color, come);
        brush.block(Rect::from_center_size(window.at, window.size), color, color);
        if n % 5 == 0 {
            let lit = light(window.color, mix(0.22, 0.42, bass) * come);
            brush.glow(window.at, h * 0.026, lit);
        }
        // And in the water, in moving pieces.
        for piece in 0..2u64 {
            let key = n as u64 * 4 + piece;
            let off = (chance(key) - 0.5) * h * 0.06;
            let y = water + (water - window.at.y) * 0.8 + off;
            if y < water + 2.0 {
                continue;
            }
            let sway = (at * 1.3 + f64::from(chance(key + 2)) * 9.0).sin() as f32;
            let long = window.size.x * mix(1.2, 4.0, chance(key + 1));
            let fading = 1.0 - 0.7 * (y - water) / (area.bottom() - water);
            let place = pos2(window.at.x + sway * h * 0.003, y);
            let size = vec2(long, h * mix(0.0018, 0.0036, chance(key + 3)));
            let color = light(window.color, 0.42 * come * fading);
            brush.block(Rect::from_center_size(place, size), color, color);
        }
    }
}

fn waves(brush: &mut Brush, scene: &Scene<'_>, sun: f32, disc: Lab) {
    let Scene {
        area,
        song,
        at,
        bass,
        ..
    } = *scene;
    let pale = song.hour == Hour::Mist;
    let (w, h) = (area.width(), area.height());
    let top = area.top() + h * HORIZON;
    let depth = area.bottom() - top;
    // A long thin leaf, its ends gone.
    let mut leaf = |centre: Pos2, long: f32, thick: f32, color: Color32| {
        let (x, y) = (vec2(long / 2.0, 0.0), vec2(0.0, thick / 2.0));
        let gone = Color32::TRANSPARENT;
        brush.quad(
            [centre - x, centre - y, centre + x, centre + y],
            [gone, color, gone, color],
        );
    };
    let (up, low) = if pale {
        (
            Color32::from_white_alpha(86),
            song.palette.main.tone(0.5, 0.02, 0.06),
        )
    } else {
        (
            Color32::from_white_alpha(26),
            song.palette.deep.tone(0.12, 0.02, 0.06),
        )
    };
    let low = faint(low.rgb(), 0.22);
    for n in 0..320u64 {
        let near = chance(n * 3).powf(1.6);
        let long = w * mix(0.01, 0.16, near) * mix(0.5, 1.5, chance(n * 3 + 1));
        let drift = at * 0.012 * f64::from(1.0 + near) + f64::from(chance(n * 3 + 2));
        let x = area.left() - long + (w + 2.0 * long) * drift.fract() as f32;
        let color = if n % 2 == 0 { up } else { low };
        leaf(
            pos2(x, top + depth * near),
            long,
            h * mix(0.0008, 0.0045, near),
            color,
        );
    }
    // The sun's road.
    let road = disc
        .tone(if pale { 0.92 } else { disc.l }, 0.05, 0.10)
        .rgb();
    for n in 0..130u64 {
        let key = 5_000 + n * 4;
        let near = chance(key).powf(1.3);
        let wide = w * mix(0.012, 0.12, near);
        let sway = (at * 0.8 + n as f64).sin() as f32 * wide * 0.08;
        let x = sun + (chance(key + 1) - 0.5) * wide * 1.7 + sway;
        let long = wide * mix(0.2, 0.9, chance(key + 2)) * mix(0.9, 1.3, bass);
        let color = faint(road, mix(0.85, 0.4, near));
        leaf(
            pos2(x, top + 2.0 + depth * near),
            long,
            h * mix(0.001, 0.005, near),
            color,
        );
    }
}

fn weather(brush: &mut Brush, scene: &Scene<'_>, air: Air) {
    let Scene { area, song, at, .. } = *scene;
    let (w, h) = (area.width(), area.height());
    let pale = song.hour == Hour::Mist;
    let p = &song.palette;
    // Where one is on its way: `way` so many times a second, from a start of
    // its own.
    let along = |key: u64, way: f32| (at * f64::from(way) + f64::from(chance(key))).fract() as f32;
    // (More of it as the song goes on.)
    let there = |n: u64, of: u64| {
        let from = n as f32 / of as f32 * 0.9 - 0.3;
        smooth(from, from + 0.03, song.through(at))
    };
    let key = |n: u64| song.seed.wrapping_add(n * 8 + 90_001);
    match air {
        Air::Rain => {
            let color = p
                .second
                .tone(if pale { 0.55 } else { 0.88 }, 0.02, 0.05)
                .rgb();
            for n in 0..240 {
                let key = key(n);
                let near = chance(key);
                let y = area.top() - 0.06 * h + 1.12 * h * along(key + 1, mix(0.9, 1.7, near));
                let x = area.left() + 1.1 * w * chance(key + 2) - 0.1 * (y - area.top());
                let long = h * mix(0.016, 0.05, near);
                let strength = mix(0.10, 0.34, near);
                let color = if pale {
                    faint(color, strength)
                } else {
                    light(color, strength)
                };
                let (slant, wide) = (long * 0.1, mix(0.8, 1.6, near));
                let corners = [
                    pos2(x, y),
                    pos2(x + wide, y),
                    pos2(x + wide - slant, y + long),
                    pos2(x - slant, y + long),
                ];
                let gone = Color32::TRANSPARENT;
                brush.quad(corners, [gone, gone, color, color]);
            }
        }
        Air::Snow => {
            let color = if pale {
                p.main.tone(0.99, 0.0, 0.01).rgb()
            } else {
                Color32::WHITE
            };
            for n in 0..220 {
                let key = key(n);
                let near = chance(key).powi(2);
                let y = area.top() + 1.04 * h * along(key + 1, mix(0.025, 0.07, near)) - 0.02 * h;
                let sway = (at * 0.5 + n as f64).sin() as f32 * h * 0.012;
                let x = area.left() + w * along(key + 2, 0.006) + sway;
                let shown = there(n, 220) * mix(0.55, 0.92, near);
                brush.disc(
                    pos2(x, y),
                    h * mix(0.0014, 0.0062, near),
                    faint(color, shown),
                );
            }
        }
        Air::Petals => {
            for n in 0..150 {
                let key = key(n);
                let near = chance(key).powi(2);
                let y = area.top() + 1.04 * h * along(key + 1, mix(0.02, 0.05, near)) - 0.02 * h;
                let sway = (at * 0.7 + n as f64).sin() as f32 * w * 0.012;
                let x = area.left() + w * along(key + 2, 0.012) + sway;
                let turn = at as f32 * mix(-0.6, 0.6, chance(key + 3))
                    + std::f32::consts::TAU * chance(key + 4);
                let flat = 0.4 + 0.5 * (at * 0.8 + n as f64 * 1.7).sin().abs() as f32;
                let round = h * mix(0.0036, 0.0125, near);
                let color = p.light.to(p.accent, 0.4 * chance(key + 5));
                let color = color.tone(if pale { 0.84 } else { 0.90 }, 0.05, 0.10).rgb();
                let place = pos2(x, y);
                let reach = vec2(round, round * flat);
                brush.mark(
                    Mark::Petal,
                    place,
                    reach,
                    turn,
                    faint(color, 0.9 * there(n, 150)),
                );
            }
        }
        Air::Embers => {
            let (heart, round) = (
                p.light
                    .tone(if pale { 0.75 } else { 0.92 }, 0.10, 0.16)
                    .rgb(),
                p.accent.to(p.main, 0.5).tone(0.74, 0.14, 0.20).rgb(),
            );
            for n in 0..130 {
                let key = key(n);
                let up = along(key, mix(0.03, 0.08, chance(key + 1)));
                let sway = (at * 0.6 + n as f64).sin() as f32 * w * 0.015;
                let place = pos2(
                    area.left() + w * chance(key + 2) + sway,
                    area.bottom() - h * up,
                );
                let size = h * mix(0.0012, 0.004, chance(key + 3).powi(2)) * (1.0 - 0.5 * up);
                let shown = there(n, 130) * (1.0 - 0.6 * up) * smooth(0.0, 0.05, up);
                let warm = if pale {
                    faint(round, 0.5 * shown)
                } else {
                    light(round, 0.7 * shown)
                };
                brush.glow(place, size * 7.0, warm);
                brush.disc(place, size, faint(heart, shown));
            }
        }
        Air::Fireflies => {
            let color = if pale {
                p.accent.tone(0.83, 0.10, 0.14).rgb()
            } else {
                p.light.tone(0.93, 0.08, 0.14).rgb()
            };
            for n in 0..70 {
                let key = key(n);
                let turn = |pace: f32, part: u64| {
                    (at * f64::from(pace) + std::f64::consts::TAU * f64::from(chance(key + part)))
                        .sin() as f32
                };
                let x = chance(key) + 0.03 * turn(0.21, 1) + 0.015 * turn(0.47, 2);
                let y = mix(0.56, 0.97, chance(key + 3)) + 0.03 * turn(0.33, 4);
                let place = area.min + area.size() * vec2(x, y);
                let shown = there(n, 70) * (0.5 + 0.5 * turn(0.9, 5)).powi(2);
                let soft = if pale {
                    faint(color, 0.5 * shown)
                } else {
                    light(color, 0.6 * shown)
                };
                brush.glow(place, h * 0.018, soft);
                brush.disc(place, h * 0.0022, faint(color, shown));
            }
        }
        Air::Birds => {}
    }
}

fn birds(scene: &Scene<'_>) {
    let Scene {
        painter,
        area,
        song,
        at,
        ..
    } = *scene;
    let l = if song.hour == Hour::Mist { 0.48 } else { 0.90 };
    let color = song.palette.deep.tone(l, 0.02, 0.05).rgb();
    for n in 0..9u64 {
        let key = song.seed.wrapping_add(n * 8 + 70_001);
        let along = at * 0.006 + f64::from(0.34 * chance(key));
        let from = vec2(
            1.1 * (along + f64::from(chance(song.seed))).fract() as f32 - 0.05,
            0.54 + 0.10 * chance(key + 1),
        );
        let middle = area.min + area.size() * from;
        let size = area.height() * mix(0.006, 0.014, chance(key + 2));
        let flap = 0.42 + 0.25 * (at * f64::from(3.0 + chance(key + 3)) + n as f64).sin() as f32;
        let wing = |side: f32| {
            let point = move |t: f32| {
                let up = flap * (1.0 - (1.0 - t).powi(2)) * 1.4 - 0.5 * t * t * flap;
                middle + vec2(side * t, -up) * size
            };
            (0..=6).map(move |n| point(n as f32 / 6.0))
        };
        let points = wing(-1.0).collect::<Vec<_>>().into_iter().rev();
        let points = points.chain(wing(1.0).skip(1)).collect();
        painter.add(Shape::line(points, Stroke::new(1.5, color)));
    }
}

/// The words' part of the sky.
pub fn sky_room(area: Rect) -> Rect {
    let size = area.size();
    Rect::from_min_max(
        area.min + size * vec2(0.10, WORDS.0),
        area.min + size * vec2(0.90, WORDS.1),
    )
}

fn words(scene: &Scene<'_>) {
    let Scene {
        painter,
        area,
        song,
        ..
    } = *scene;
    let (w, h) = (area.width(), area.height());
    let ink = ink(song).rgb();
    let look = Look {
        size: (h * 0.118).min(w * 0.075),
        ink,
        now: ink,
        waits: waiting(song.letters, ink, paper(song).rgb(), 0.45),
        centred: true,
    };
    let pale = song.hour == Hour::Mist;
    let shade = paper(song).tone(0.14, 0.02, 0.09).rgb();
    verse(scene, sky_room(area), &look, |shape, size| {
        // (The words stand off a dark sky; no shape of it is seen.)
        if !pale {
            shades(painter, shape, shade, (size * 0.022).clamp(1.5, 4.0));
        }
    });
}

/// Darkens what is just behind a line's letters.
pub fn shades(painter: &Painter, shape: &TextShape, shade: Color32, out: f32) {
    for (reach, strength) in [(1.0, 0.11), (2.2, 0.06)] {
        for way in 0..8 {
            let way = Vec2::angled(way as f32 * std::f32::consts::TAU / 8.0) * out * reach;
            let mut under = shape.clone();
            under.pos += way;
            let shown = under.opacity_factor * strength;
            painter.add(
                under
                    .with_override_text_color(shade)
                    .with_opacity_factor(shown),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ink::contrast;
    use super::super::song::some_songs;
    use super::*;

    #[test]
    fn the_words_can_be_read_on_every_sky() {
        for song in some_songs() {
            let (ink, sky) = (ink(&song).rgb(), sky(&song));
            for step in 0..=20 {
                let height = mix(WORDS.0, WORDS.1, step as f32 / 20.0);
                let found = contrast(ink, sky_at(&sky, height).rgb());
                assert!(found >= 4.0, "{found} at {height}: {:?}", song.palette);
            }
        }
    }

    #[test]
    fn nothing_of_a_place_reaches_the_words() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 820.0));
        let clear = area.height() * WORDS.1;
        for land in Land::ALL {
            for n in 0..60 {
                let palette = super::super::song::Palette::without(n);
                let mut song = Song::new(&format!("s{n}"), "", palette, 200.0, Some(&[]));
                song.place = Some((land, Air::Rain));
                let ground = Ground::new(&song, area, TextureId::default());
                let shown = ground.land.vertices.iter().filter(|v| v.color.a() > 0);
                let top = shown.map(|v| v.pos.y).fold(f32::MAX, f32::min);
                assert!(top > clear, "{land:?} {n}: {top}");
                assert!(!ground.left.is_empty(), "{land:?}");
                // Light enough to draw thirty times a second.
                let points = ground.land.vertices.len();
                assert!(points < 40_000, "{land:?} {n}: {points}");
            }
        }
    }
}
