//! What the stage's scenes are painted with: colours by how light they look
//! (Oklab, Björn Ottosson's, public domain), and a brush that gathers a
//! whole layer in one mesh.

use egui::epaint::Vertex;
use egui::{
    Color32, ColorImage, Id, Mesh, Pos2, Rect, Shape, TextureHandle, TextureId, Vec2, pos2,
};

use crate::motion::mix;

/// A colour: how light it looks (0 to 1), and two parts of its hue.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl Lab {
    pub const WHITE: Self = Self {
        l: 0.99,
        a: 0.0,
        b: 0.0,
    };

    pub fn of(color: Color32) -> Self {
        let [r, g, b, _] = egui::Rgba::from(color).to_array();
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        Self {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        }
    }

    /// How strong the colour is: 0 a grey, about 0.3 the strongest.
    pub fn strength(self) -> f32 {
        self.a.hypot(self.b)
    }

    /// As a screen shows it: less strong when it cannot.
    pub fn rgb(self) -> Color32 {
        let linear = |k: f32| {
            let (a, b) = (self.a * k, self.b * k);
            let l = (self.l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
            let m = (self.l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
            let s = (self.l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
            [
                4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
                -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
                -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
            ]
        };
        let [r, g, b] = (0..=25)
            .map(|less| linear(1.0 - less as f32 * 0.04))
            .find(|rgb| rgb.iter().all(|part| (-0.002..=1.002).contains(part)))
            .unwrap_or_else(|| linear(0.0))
            .map(|part| part.clamp(0.0, 1.0));
        egui::Rgba::from_rgb(r, g, b).into()
    }

    /// The same hue, this light, its strength between two. (A grey stays
    /// one: made strong, it would show some chance colour. And a yellow turns
    /// to orange as it darkens, as painters have it: else it is olive.)
    pub fn tone(self, l: f32, least: f32, most: f32) -> Self {
        let own = self.strength();
        let strength = own.clamp(least, most).min(own * 3.0);
        let hue = self.b.atan2(self.a).to_degrees();
        let yellow = smooth(72.0, 88.0, hue) * (1.0 - smooth(106.0, 118.0, hue));
        let dark = smooth(0.80, 0.45, l);
        let way = egui::Vec2::angled((hue - (hue - 60.0) * yellow * dark).to_radians());
        Self {
            l,
            a: way.x * strength,
            b: way.y * strength,
        }
    }

    pub fn to(self, other: Self, t: f32) -> Self {
        Self {
            l: mix(self.l, other.l, t),
            a: mix(self.a, other.a, t),
            b: mix(self.b, other.b, t),
        }
    }
}

/// `color` seen through, `strength` of it left.
pub fn faint(color: Color32, strength: f32) -> Color32 {
    color.gamma_multiply(strength.clamp(0.0, 1.0))
}

/// `color` as light alone: it brightens what is under it.
pub fn light(color: Color32, strength: f32) -> Color32 {
    let [r, g, b, _] = faint(color, strength).to_array();
    Color32::from_rgba_premultiplied(r, g, b, 0)
}

/// 0 up to `from`, 1 past `to`, and a soft way between.
pub fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the middle of a thing so large goes to be in `room`, as near to `at`
/// as it can: the room's own middle where it does not fit. (egui's `clamp`
/// panics where rounding leaves no room at all.)
pub fn within(at: Pos2, size: Vec2, room: Rect) -> Pos2 {
    let one = |at: f32, half: f32, from: f32, to: f32| {
        if from + half < to - half && at.is_finite() {
            at.max(from + half).min(to - half)
        } else {
            (from + to) / 2.0
        }
    };
    pos2(
        one(at.x, size.x / 2.0, room.left(), room.right()),
        one(at.y, size.y / 2.0, room.top(), room.bottom()),
    )
}

/// A number from 0 to 1, always the same for `n`.
pub fn chance(n: u64) -> f32 {
    let mut x = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The shapes a brush has. They lie side by side in one small picture, so
/// that a layer of many is one mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Brightest in the middle, gone at its reach.
    Glow,
    Disc,
    Square,
    /// Round, with a notch.
    Petal,
}

/// One shape's side in the picture, in pixels.
const SIDE: usize = 32;
/// The shapes, and a plain white one for everything that has its own.
const SHAPES: usize = 5;

/// The picture of the shapes, made once a window.
pub fn marks(ctx: &egui::Context) -> TextureId {
    let id = Id::new("stage-marks");
    if let Some(made) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return made.id();
    }
    let middle = SIDE as f32 / 2.0;
    let mut image = ColorImage::filled([SIDE * SHAPES, SIDE], Color32::TRANSPARENT);
    for shape in 0..SHAPES {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let from = egui::vec2(x as f32 + 0.5 - middle, y as f32 + 0.5 - middle);
                let out = from.length() / middle;
                // (Soft over two pixels, 14 from the middle.)
                let edge = |away: f32| ((15.0 - away) / 2.0).clamp(0.0, 1.0);
                let shown = match shape {
                    0 => (1.0 - out).max(0.0).powi(3),
                    1 => edge(from.length()),
                    2 => edge(from.x.abs().max(from.y.abs())),
                    3 => {
                        let notch = (-(from.angle() / 0.4).powi(2)).exp();
                        edge(from.length() + 5.5 * notch)
                    }
                    _ => 1.0,
                };
                image.pixels[y * SIDE * SHAPES + shape * SIDE + x] =
                    Color32::from_white_alpha((shown * 255.0).round() as u8);
            }
        }
    }
    let made = ctx.load_texture("stage-marks", image, egui::TextureOptions::LINEAR);
    let marks = made.id();
    ctx.data_mut(|data| data.insert_temp(id, made));
    marks
}

/// Where the plain white is in the picture.
const PLAIN: Pos2 = pos2((SHAPES as f32 - 0.5) / SHAPES as f32, 0.5);

/// Gathers one layer of a scene.
pub struct Brush(pub Mesh);

impl Brush {
    pub fn new(marks: TextureId) -> Self {
        Self(Mesh::with_texture(marks))
    }

    pub fn point(&mut self, pos: Pos2, color: Color32) -> u32 {
        let n = self.0.vertices.len() as u32;
        self.0.vertices.push(Vertex {
            pos,
            uv: PLAIN,
            color,
        });
        n
    }

    /// Four corners in turn, each with its colour.
    pub fn quad(&mut self, corners: [Pos2; 4], colors: [Color32; 4]) {
        let n = self.0.vertices.len() as u32;
        for (corner, color) in corners.into_iter().zip(colors) {
            self.point(corner, color);
        }
        self.0.add_triangle(n, n + 1, n + 2);
        self.0.add_triangle(n, n + 2, n + 3);
    }

    /// An upright block, from one colour down to another.
    pub fn block(&mut self, block: Rect, top: Color32, low: Color32) {
        let corners = [
            block.left_top(),
            block.right_top(),
            block.right_bottom(),
            block.left_bottom(),
        ];
        self.quad(corners, [top, top, low, low]);
    }

    /// A shape about `centre`, so far each way, turned by `turn`.
    pub fn mark(&mut self, mark: Mark, centre: Pos2, reach: Vec2, turn: f32, color: Color32) {
        // (A shape with an edge has some room round it.)
        let reach = if mark == Mark::Glow {
            reach
        } else {
            reach * (16.0 / 14.0)
        };
        let (across, down) = (Vec2::angled(turn), Vec2::angled(turn).rot90());
        let half = 0.5 / (SIDE * SHAPES) as f32;
        let left = mark as usize as f32 / SHAPES as f32 + half;
        let right = (mark as usize + 1) as f32 / SHAPES as f32 - half;
        let n = self.0.vertices.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.0.vertices.push(Vertex {
                pos: centre + across * (reach.x * x) + down * (reach.y * y),
                uv: pos2(if x < 0.0 { left } else { right }, (y + 1.0) / 2.0),
                color,
            });
        }
        self.0.add_triangle(n, n + 1, n + 2);
        self.0.add_triangle(n, n + 2, n + 3);
    }

    pub fn glow(&mut self, centre: Pos2, reach: f32, color: Color32) {
        self.mark(Mark::Glow, centre, Vec2::splat(reach), 0.0, color);
    }

    pub fn disc(&mut self, centre: Pos2, round: f32, color: Color32) {
        self.mark(Mark::Disc, centre, Vec2::splat(round), 0.0, color);
    }

    /// A star as it sparkles: four sharp points, its sides drawn in between
    /// them, from `core` in its middle to `tips`. Its edge is soft.
    pub fn sparkle(&mut self, centre: Pos2, reach: f32, turn: f32, core: Color32, tips: Color32) {
        /// Steps from one point to the next.
        const STEPS: usize = 9;
        /// How far the sides are drawn in.
        const DRAWN: f32 = 4.3;
        const SOFT: f32 = 0.7;
        let middle = self.point(centre, core);
        let count = 4 * STEPS as u32;
        let first = middle + 1;
        for step in 0..4 * STEPS {
            let quarter = (step / STEPS) as f32 * std::f32::consts::FRAC_PI_2;
            let part = (step % STEPS) as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            let (x, y) = (part.cos().powf(DRAWN), part.sin().powf(DRAWN));
            let way = Vec2::angled(quarter + turn);
            let out = way * x - way.rot90() * y;
            let far = out.length();
            self.point(centre + out * reach, core.lerp_to_gamma(tips, far));
            let past = out * (reach + SOFT / far.max(1e-3));
            self.point(centre + past, Color32::TRANSPARENT);
        }
        for step in 0..count {
            let (at, next) = (first + step * 2, first + (step + 1) % count * 2);
            self.0.add_triangle(middle, at, next);
            self.0.add_triangle(at, at + 1, next + 1);
            self.0.add_triangle(at, next + 1, next);
        }
    }

    /// Two hairs of light across each other, brightest where they meet and
    /// gone at `reach`.
    pub fn rays(&mut self, centre: Pos2, reach: f32, wide: f32, color: Color32) {
        for quarter in 0..4 {
            let way = Vec2::angled(quarter as f32 * std::f32::consts::FRAC_PI_2);
            self.ribbon((0..=8).map(|step| {
                let t = step as f32 / 8.0;
                let left = (1.0 - t).powi(2);
                let half = way.rot90() * wide * (0.35 + 0.65 * left);
                (centre + way * reach * t, half, color.gamma_multiply(left))
            }));
        }
    }

    /// Everything under a line of points from the left to the right, down to
    /// `foot`: from `top` at the line to `low`. The line's edge is soft.
    pub fn under(&mut self, line: &[Pos2], foot: f32, top: Color32, low: Color32) {
        let first = self.0.vertices.len() as u32;
        for (i, at) in line.iter().enumerate() {
            let along = line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)];
            let out = Vec2::new(along.y, -along.x).normalized();
            self.point(*at + out, Color32::TRANSPARENT);
            self.point(*at, top);
            self.point(pos2(at.x, foot.max(at.y)), low);
        }
        for i in 1..line.len() as u32 {
            let (from, to) = (first + (i - 1) * 3, first + i * 3);
            for part in 0..2 {
                self.0.add_triangle(from + part, to + part, to + part + 1);
                self.0
                    .add_triangle(from + part, to + part + 1, from + part + 1);
            }
        }
    }

    /// A line of points, each with half of what it is wide there. Its edges
    /// are soft.
    pub fn ribbon(&mut self, points: impl Iterator<Item = (Pos2, Vec2, Color32)>) {
        // (Down the middle of the square.)
        let u = (Mark::Square as usize as f32 + 0.5) / SHAPES as f32;
        let first = self.0.vertices.len() as u32;
        for (at, half, color) in points {
            let half = half * (16.0 / 14.0);
            for (pos, v) in [(at - half, 0.0), (at + half, 1.0)] {
                self.0.vertices.push(Vertex {
                    pos,
                    uv: pos2(u, v),
                    color,
                });
            }
        }
        let count = (self.0.vertices.len() as u32 - first) / 2;
        for n in 1..count {
            let at = first + n * 2;
            self.0.add_triangle(at - 2, at, at + 1);
            self.0.add_triangle(at - 2, at + 1, at - 1);
        }
    }

    pub fn paint(self, painter: &egui::Painter) {
        painter.add(Shape::mesh(self.0));
    }
}

/// How far apart two colours are in light, as the web's rules for readable
/// words count it (WCAG): 1 the same, 21 black on white.
#[cfg(test)]
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |color: Color32| {
        let [r, g, b, _] = egui::Rgba::from(color).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its points are sharp and as far as they should be, its sides drawn in.
    #[test]
    fn a_star_has_four_points_and_hollow_sides() {
        let mut brush = Brush::new(TextureId::default());
        let centre = pos2(50.0, 40.0);
        brush.sparkle(centre, 10.0, 0.0, Color32::WHITE, Color32::WHITE);
        let vertices = brush.0.vertices.iter().skip(1);
        let edge = vertices.filter(|v| v.color == Color32::WHITE);
        let edge: Vec<Vec2> = edge.map(|v| v.pos - centre).collect();
        let far = |way: Vec2| edge.iter().map(|at| at.dot(way)).fold(0.0, f32::max);
        for way in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            assert!((far(way) - 10.0).abs() < 0.01);
        }
        // Halfway between two points it is well inside a square's side.
        let near = edge.iter().map(|at| at.length()).fold(f32::MAX, f32::min);
        assert!(near > 1.0 && near < 5.0, "{near}");
        assert!(brush.0.is_valid());
    }

    #[test]
    fn a_thing_is_kept_in_its_room_whatever_the_numbers() {
        let room = Rect::from_min_max(pos2(70.4, 39.0), pos2(1209.6, 561.0));
        let far = pos2(9_000.0, -9_000.0);
        assert_eq!(within(far, Vec2::splat(100.0), room), pos2(1159.6, 89.0));
        for size in [room.size(), room.size() * 2.0, Vec2::splat(f32::NAN)] {
            let middle = within(far, size, room);
            assert!((middle - room.center()).length() < 0.01, "{middle:?}");
        }
        let nowhere = within(pos2(f32::NAN, f32::INFINITY), Vec2::ZERO, room);
        assert!(room.contains(nowhere));
    }

    #[test]
    fn colours_come_back_and_a_grey_stays_grey() {
        for color in [
            Color32::from_rgb(200, 30, 90),
            Color32::from_rgb(12, 90, 240),
            Color32::from_rgb(250, 248, 240),
            Color32::BLACK,
        ] {
            let back = Lab::of(color).rgb().to_array();
            let near = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= 2;
            assert!(back.iter().zip(&color.to_array()).all(near), "{back:?}");
        }
        let grey = Lab::of(Color32::from_rgb(120, 121, 122)).tone(0.5, 0.15, 0.2);
        assert!(grey.strength() < 0.02, "{grey:?}");
        // One a screen cannot show is as light, less strong.
        let shown = Lab::of(Lab::of(Color32::RED).tone(0.9, 0.3, 0.3).rgb());
        assert!((shown.l - 0.9).abs() < 0.02 && shown.strength() > 0.03);
    }
}
