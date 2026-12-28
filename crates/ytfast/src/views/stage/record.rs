//! The song as a record: its cover on the label of a record in its colours,
//! turning slowly, the grooves as dense as the words, those
//! played lit, the needle where the song is. The lines go round it as the
//! hand of a dial, the one sung now straight across.

use std::sync::Arc;

use egui::epaint::{TextShape, Vertex};
use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, Galley, Mesh, Pos2, Rect, Shape, Stroke, TextFormat, Vec2, pos2, vec2};

use super::ink::{Brush, Lab, faint, light, smooth};
use super::song::{Hour, Song};
use super::verse::{Look, kept, lay, waiting};
use super::{Scene, has_words, left, parts};
use crate::lyrics::Line;
use crate::motion::mix;

pub fn paper(song: &Song) -> Lab {
    let p = &song.palette;
    match song.hour {
        Hour::Mist => p.light.tone(0.93, 0.01, 0.025),
        Hour::Blaze => p.accent.tone(0.24, 0.07, 0.11),
        _ => p.deep.tone(0.17, 0.03, 0.08),
    }
}

pub fn ink(song: &Song) -> Lab {
    match song.hour {
        Hour::Mist => song.palette.deep.tone(0.30, 0.03, 0.06),
        _ => Lab::WHITE,
    }
}

/// Where the record is: its middle and its rim, partly out of the window.
fn disc(area: Rect) -> (Pos2, f32) {
    let h = area.height();
    (pos2(area.left() + h * 0.20, area.center().y), h * 0.60)
}

/// The words' part of the window.
pub fn words_room(area: Rect) -> Rect {
    let (centre, rim) = disc(area);
    Rect::from_min_max(
        pos2(centre.x + rim * 1.09, area.top()),
        pos2(area.right() - area.width() * 0.04, area.bottom()),
    )
}

pub fn show(scene: &Scene<'_>) {
    let Scene {
        painter,
        area,
        song,
        bass,
        ..
    } = *scene;
    let pale = song.hour == Hour::Mist;
    let p = &song.palette;
    let paper = paper(song);
    painter.rect_filled(area, 0.0, paper.rgb());
    let (centre, rim) = disc(area);
    let mut brush = Brush::new(scene.marks);
    // The cover's light behind it, with the bass.
    let halo = p
        .accent
        .tone(if pale { 0.84 } else { 0.55 }, 0.08, 0.18)
        .rgb();
    let strength = mix(0.55, 0.9, bass);
    let halo = if pale {
        faint(halo, strength)
    } else {
        light(halo, strength)
    };
    brush.glow(centre, rim * mix(1.75, 1.95, bass), halo);
    // The record, black or in the song's colour.
    let own = match song.hour {
        Hour::Mist => p.accent.tone(0.80, 0.06, 0.10),
        Hour::Blaze => p.accent.tone(0.36, 0.13, 0.19),
        Hour::Dusk => p.main.tone(0.30, 0.07, 0.12),
        Hour::Night => p.deep.tone(0.10, 0.01, 0.04),
    };
    brush.paint(painter);
    painter.circle_filled(
        centre + vec2(0.0, rim * 0.012),
        rim * 1.012,
        faint(Color32::BLACK, 0.22),
    );
    painter.circle_filled(centre, rim, own.rgb());
    let mut brush = Brush::new(scene.marks);
    let label = rim * 0.44;
    grooves(&mut brush, scene, centre, rim, label, own);
    brush.paint(painter);
    turning_cover(scene, centre, label, own);
    needle(scene, centre, rim, label);
    dial(scene, centre);
}

/// The grooves from the rim to the label: each a moment of the song, light
/// where the words come fast, in the song's colour once played, with the
/// lamp's two gleams across them all.
fn grooves(brush: &mut Brush, scene: &Scene<'_>, centre: Pos2, rim: f32, label: f32, own: Lab) {
    const RINGS: usize = 58;
    const STEPS: usize = 132;
    let song = scene.song;
    let through = song.through(scene.at);
    let lit = song.palette.accent.tone(0.78, 0.10, 0.18).rgb();
    let line = own
        .tone(own.l + if own.l > 0.6 { -0.16 } else { 0.17 }, 0.0, 0.12)
        .rgb();
    let area = scene.area.expand(4.0);
    // (The lamp's gleams are the same for every ring.)
    let round: Vec<(Vec2, f32)> = (0..=STEPS)
        .map(|step| {
            let turn = step as f32 / STEPS as f32 * std::f32::consts::TAU;
            let gleam = (turn + 0.62).cos().abs().powf(26.0) * 0.75
                + (turn - 1.05).cos().abs().powf(60.0) * 0.35;
            (Vec2::angled(turn), gleam)
        })
        .collect();
    for ring in 0..RINGS {
        let moment = (ring as f32 + 0.5) / RINGS as f32;
        let far = mix(rim * 0.975, label * 1.09, moment);
        let pace = song.pace(moment);
        let played = moment <= through;
        let near = (-((moment - through) * 22.0).powi(2)).exp();
        let base = mix(0.16, 0.55, pace);
        let thick = rim * mix(0.0011, 0.0026, pace);
        brush.ribbon(round.iter().filter_map(|&(way, gleam)| {
            let at = centre + way * far;
            if !area.contains(at) && !area.contains(at - way * rim * 0.1) {
                return None;
            }
            let color = if played {
                line.lerp_to_gamma(lit, 0.55 + 0.45 * near)
            } else {
                line
            };
            let color = color.lerp_to_gamma(Color32::WHITE, 0.5 * gleam);
            let shown =
                (base + 0.7 * gleam + if played { 0.22 } else { 0.0 } + 0.5 * near).min(1.0);
            Some((at, way * thick, faint(color, shown)))
        }));
    }
}

/// The cover on the label, turning.
fn turning_cover(scene: &Scene<'_>, centre: Pos2, label: f32, own: Lab) {
    const STEPS: u32 = 96;
    let painter = scene.painter;
    painter.circle_filled(centre, label * 1.02, own.tone(own.l * 0.7, 0.0, 0.1).rgb());
    if let Some((texture, uv)) = scene.cover {
        let turn = (scene.at * 100.0 / 180.0 * std::f64::consts::PI % std::f64::consts::TAU) as f32;
        let mut mesh = Mesh::with_texture(texture);
        let point = |way: Vec2| Vertex {
            pos: centre + Vec2::angled(turn + way.angle()) * way.length() * label,
            uv: uv.center() + way * uv.size() / 2.0,
            color: Color32::WHITE,
        };
        mesh.vertices.push(point(Vec2::ZERO));
        for step in 0..STEPS {
            let way = Vec2::angled(step as f32 / STEPS as f32 * std::f32::consts::TAU);
            mesh.vertices.push(point(way));
            mesh.add_triangle(0, step + 1, (step + 1) % STEPS + 1);
        }
        painter.add(Shape::mesh(mesh));
    }
    let edge = Stroke::new(label * 0.012, faint(Color32::BLACK, 0.35));
    painter.circle_stroke(centre, label, edge);
    painter.circle_filled(centre, label * 0.050, faint(Color32::BLACK, 0.55));
    painter.circle_filled(centre, label * 0.036, paper(scene.song).rgb());
}

fn needle(scene: &Scene<'_>, centre: Pos2, rim: f32, label: f32) {
    let painter = scene.painter;
    let pale = scene.song.hour == Hour::Mist;
    let through = scene.song.through(scene.at);
    let round = mix(rim * 0.965, label * 1.10, through);
    let tip = centre + Vec2::angled(-0.80) * round;
    let from = centre + vec2(rim * 1.02, -rim * 0.98);
    let (metal, dark) = if pale {
        (
            Color32::from_rgb(120, 126, 134),
            Color32::from_rgb(70, 76, 84),
        )
    } else {
        (
            Color32::from_rgb(214, 216, 222),
            Color32::from_rgb(150, 152, 160),
        )
    };
    let way = (tip - from).normalized();
    let bend = tip - way * rim * 0.13 + way.rot90() * rim * -0.02;
    let wide = rim * 0.012;
    painter.add(Shape::line(vec![from, bend], Stroke::new(wide, metal)));
    painter.add(Shape::line(vec![bend, tip], Stroke::new(wide * 2.6, dark)));
    painter.circle_filled(from, rim * 0.055, dark);
    painter.circle_filled(from, rim * 0.032, metal);
    painter.circle_filled(
        tip,
        wide * 0.7,
        scene.song.palette.accent.tone(0.8, 0.12, 0.2).rgb(),
    );
}

/// The lines round the record.
fn dial(scene: &Scene<'_>, centre: Pos2) {
    let Scene {
        painter,
        area,
        song,
        at,
        ..
    } = *scene;
    // (The song's name before them all.)
    let name = Line {
        start: Some(-9.0),
        text: scene.title.to_string(),
        words: Vec::new(),
    };
    let sung = scene.lines.iter().filter(|line| has_words(line));
    let lines: Vec<&Line> = std::iter::once(&name).chain(sung).collect();
    let Some(now) = lines
        .iter()
        .rposition(|line| line.start.is_some_and(|s| s <= at + 0.2))
    else {
        return;
    };
    let h = area.height();
    let room = words_room(area);
    let round = room.left() - centre.x;
    let ink = ink(song).rgb();
    let pale = song.hour == Hour::Mist;
    let tone = song
        .palette
        .accent
        .tone(if pale { 0.52 } else { 0.85 }, 0.09, 0.17)
        .rgb();
    let (large, small) = (h * 0.104, h * 0.034);
    let start = lines[now].start.unwrap_or(0.0);
    let t = smooth(0.0, 1.0, ((at - start + 0.35) / 0.55) as f32);
    let look = Look {
        size: large,
        ink,
        now: tone,
        waits: waiting(song.letters, ink, paper(song).rgb(), 0.34),
        centred: false,
    };
    let own = Rect::from_center_size(room.center(), vec2(room.width(), h * 0.40));
    let sung = |n: usize| {
        let (galley, scale, _) = lay(scene, lines[n], own, &look);
        (galley, scale)
    };
    // How far along the rim each line is from the hand, with `n` at it.
    let gap = h * 0.030;
    let one = small * 1.2;
    let tall = |n: usize| {
        let (galley, scale) = sung(n);
        galley.size().y * scale
    };
    let far = |n: usize, hand: usize, tall: f32| {
        let away = n as f32 - hand as f32;
        away.signum()
            * (tall / 2.0 + gap + one / 2.0 + (away.abs() - 1.0).max(0.0) * (one + gap))
            * away.abs().min(1.0)
    };
    let before = now.saturating_sub(1);
    let (tall_now, tall_before) = (tall(now), tall(before));
    let near = lines
        .iter()
        .enumerate()
        .skip(now.saturating_sub(9))
        .take(18);
    for (n, line) in near {
        let along = mix(far(n, before, tall_before), far(n, now, tall_now), t);
        let turn = along / round;
        if turn.abs() > 1.25 {
            continue;
        }
        let hand = if n == now {
            t
        } else if n == before {
            1.0 - t
        } else {
            0.0
        };
        let put = |galley: Arc<Galley>, scale: f32, shown: f32| {
            let mut shape = TextShape::new(pos2(0.0, 0.0), galley, ink).with_opacity_factor(shown);
            let tall = shape.galley.size().y * scale;
            shape.transform(egui::emath::TSTransform::from_scaling(scale));
            let way = Vec2::angled(turn);
            shape.pos = centre + way * round + way.rot90() * tall / 2.0;
            painter.add(shape.with_angle(turn));
        };
        if hand > 0.0 {
            let (galley, scale) = sung(n);
            // (A line over stays, fainter, until the next.)
            let over = n == now && n > 0;
            let left = if over {
                left(&parts(line), at).max(0.45)
            } else {
                1.0
            };
            // (The small one is gone before this comes: never both.)
            let shown = smooth(0.30, 0.90, hand) * left;
            put(galley, scale * mix(0.6, 1.0, hand), shown);
        }
        if hand < 1.0 {
            let (galley, scale) = small_line(scene, line, small, room.width(), ink);
            let shown = 0.50 * (1.0 - (turn.abs() / 1.2)).max(0.0).powf(0.8);
            put(galley, scale, shown * (1.0 - smooth(0.0, 0.35, hand)));
        }
    }
}

/// A line to come or gone by, on one row, cut where it is too long.
fn small_line(
    scene: &Scene<'_>,
    line: &Line,
    size: f32,
    wide: f32,
    ink: Color32,
) -> (Arc<Galley>, f32) {
    let own = size.min(kept(scene.painter, &line.text));
    let format = TextFormat::simple(scene.song.letters.small().font(own), ink);
    let mut job = LayoutJob::single_section(line.text.trim().to_string(), format);
    job.wrap = TextWrapping::truncate_at_width(wide * own / size);
    (scene.painter.layout_job(job), size / own)
}

#[cfg(test)]
mod tests {
    use super::super::ink::contrast;
    use super::super::song::some_songs;
    use super::*;

    #[test]
    fn the_words_can_be_read_beside_every_record() {
        for song in some_songs() {
            let found = contrast(ink(&song).rgb(), paper(&song).rgb());
            assert!(found >= 7.0, "{found}: {:?}", song.palette);
        }
    }
}
