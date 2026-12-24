//! Motion: a value that moves to where it is wanted, as a spring does, on
//! egui's own clock.
//!
//! What moves in YTFast moves because the listener did something (pointed,
//! pressed, opened, closed, went to another page), for a few tenths of a
//! second, and then rests. A spring is drawn again only while it moves:
//! once it rests it asks for no frame, so an idle window still draws
//! nothing (`.claude/rules/screens.md`, "The window draws only when asked").
//!
//! A spring is solved, not stepped: where it is after any time comes from
//! the formula of a damped spring, so a long frame (a window minimised
//! meanwhile, a test's tenth of a second) gives the same place as many
//! short ones, and nothing ever shoots off.
//!
//! YouTube Music's own look stays the copy of YouTube Music, which moves
//! little: [`on`] says whether the look worn takes the motion that is
//! YTFast's own. Everything here is paint: no part's place or size changes
//! while something moves (the looks' one layout, and their tests, stay).

use egui::{Context, Id, Pos2, Rect};

use crate::theme::{self, Theme};

/// Whether the look worn takes YTFast's own motion: every look but
/// YouTube Music's.
pub fn on() -> bool {
    theme::current() != Theme::YouTubeMusic
}

/// A spring: how long one swing would take with nothing to damp it
/// (`response`, in seconds: smaller is quicker), and how much it is damped
/// (`damping`: at 1 it reaches its place without passing it; under 1 it
/// passes it a little and comes back).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub response: f32,
    pub damping: f32,
}

impl Spring {
    /// Quick and exact: what answers the pointer or a press.
    pub const SNAPPY: Self = Self {
        response: 0.20,
        damping: 1.0,
    };
    /// A part that changes its place or size: alive, with no bounce to
    /// see.
    pub const SMOOTH: Self = Self {
        response: 0.36,
        damping: 0.9,
    };
}

/// A spring's state between frames.
#[derive(Clone, Copy, Debug)]
struct State {
    value: f32,
    velocity: f32,
    /// Where it was last wanted.
    target: f32,
    /// egui's time when it was last moved.
    time: f64,
}

impl State {
    fn resting(&self) -> bool {
        self.velocity == 0.0 && self.value == self.target
    }
}

/// Where a spring at `value` moving at `velocity` (a second) is `dt`
/// seconds on, drawn to `target`: its new place and speed.
pub fn step(value: f32, velocity: f32, target: f32, dt: f32, spring: Spring) -> (f32, f32) {
    let omega = std::f32::consts::TAU / spring.response.max(0.01);
    let zeta = spring.damping.clamp(0.05, 1.0);
    let x0 = value - target;
    let v0 = velocity;
    if zeta < 1.0 {
        let damped = omega * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * omega * dt).exp();
        let (sin, cos) = (damped * dt).sin_cos();
        let a = x0;
        let b = (v0 + zeta * omega * x0) / damped;
        let x = decay * (a * cos + b * sin);
        let v =
            decay * ((b * damped - zeta * omega * a) * cos - (a * damped + zeta * omega * b) * sin);
        (target + x, v)
    } else {
        let decay = (-omega * dt).exp();
        let c = v0 + omega * x0;
        let x = (x0 + c * dt) * decay;
        let v = (v0 - c * omega * dt) * decay;
        (target + x, v)
    }
}

/// The value `id` stands for, drawn to `target` by `spring`: at `target`
/// the first time it is asked for (nothing moves into a window that has
/// just opened), then moving there from wherever it is. `within` is how
/// near counts as there (0.001 for a share of 1, 0.1 for points). Asks for
/// the next frame only while it moves.
pub fn spring_within(ctx: &Context, id: Id, target: f32, spring: Spring, within: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let before = ctx.data(|data| data.get_temp::<State>(id));
    let Some(before) = before else {
        ctx.data_mut(|data| {
            data.insert_temp(
                id,
                State {
                    value: target,
                    velocity: 0.0,
                    target,
                    time: now,
                },
            );
        });
        return target;
    };
    // Resting where it is wanted: nothing to do, and no frame asked for.
    if before.resting() && before.target == target {
        return target;
    }
    // Wanted elsewhere after a rest: it sets off now (the time it rested
    // is not time it moved). A clock that went back (a film's own clock
    // ending) moves nothing.
    let dt = if before.resting() {
        0.0
    } else {
        (now - before.time).clamp(0.0, 1.0) as f32
    };
    let (mut value, mut velocity) = step(before.value, before.velocity, target, dt, spring);
    // There, and slow enough that the next frame would not leave again.
    if (value - target).abs() <= within && velocity.abs() <= within * 20.0 {
        value = target;
        velocity = 0.0;
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|data| {
        data.insert_temp(
            id,
            State {
                value,
                velocity,
                target,
                time: now,
            },
        );
    });
    value
}

/// [`spring`], beginning at `from` the first time it is asked for: for what
/// is seen to arrive as it opens. At its target at once in a look that does
/// not move ([`on`]).
pub fn spring_from(ctx: &Context, id: Id, from: f32, target: f32, spring_kind: Spring) -> f32 {
    if !on() {
        return target;
    }
    if ctx.data(|data| data.get_temp::<State>(id)).is_none() {
        put(ctx, id, from);
    }
    spring(ctx, id, target, spring_kind)
}

/// [`spring_within`] for a share (0 to 1) or a scale.
pub fn spring(ctx: &Context, id: Id, target: f32, spring: Spring) -> f32 {
    spring_within(ctx, id, target, spring, 0.001)
}

/// [`spring_within`] for a length in points.
pub fn spring_points(ctx: &Context, id: Id, target: f32, spring: Spring) -> f32 {
    spring_within(ctx, id, target, spring, 0.1)
}

/// A switch that glides: 0 while `on` is false, 1 while it is true, moving
/// between them by `spring` when it changes.
pub fn toward(ctx: &Context, id: Id, on: bool, spring_kind: Spring) -> f32 {
    spring(ctx, id, if on { 1.0 } else { 0.0 }, spring_kind)
}

/// Puts the spring `id` at `value`, at rest, whatever it was doing: for
/// what must not be seen moving (a new page's highlight).
pub fn put(ctx: &Context, id: Id, value: f32) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|data| {
        data.insert_temp(
            id,
            State {
                value,
                velocity: 0.0,
                target: value,
                time: now,
            },
        );
    });
}

/// A rectangle whose four sides glide to `target`'s, each by `spring`
/// (points). The first time, it is at `target`.
pub fn rect(ctx: &Context, id: Id, target: Rect, spring: Spring) -> Rect {
    let side = |name: &str, to: f32| spring_points(ctx, id.with(name), to, spring);
    Rect::from_min_max(
        Pos2::new(side("left", target.left()), side("top", target.top())),
        Pos2::new(
            side("right", target.right()),
            side("bottom", target.bottom()),
        ),
    )
}

/// `a` turning into `b` (`t` from 0 to 1; it may pass either end a little,
/// as a spring does).
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The rectangle `t` of the way from `a` to `b`.
#[cfg(test)]
pub fn mix_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(
        Pos2::new(mix(a.left(), b.left(), t), mix(a.top(), b.top(), t)),
        Pos2::new(mix(a.right(), b.right(), t), mix(a.bottom(), b.bottom(), t)),
    )
}

/// `rect` scaled by `scale` about its middle.
pub fn scaled(rect: Rect, scale: f32) -> Rect {
    Rect::from_center_size(rect.center(), rect.size() * scale)
}

/// A pop: 1 at both ends of `t` (0 to 1), `by` more at its middle. With a
/// `t` that runs from 0 to 1 when something is switched on, it swells once
/// and comes back.
pub fn pop(t: f32, by: f32) -> f32 {
    1.0 + by * (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A spring that passes its place and settles (a card's lift is one).
    const BOUNCY: Spring = Spring {
        response: 0.34,
        damping: 0.6,
    };

    /// A spring comes to rest where it is wanted, whatever its kind.
    #[test]
    fn a_spring_comes_to_rest_where_it_is_wanted() {
        for kind in [Spring::SNAPPY, Spring::SMOOTH, BOUNCY] {
            let (mut value, mut velocity) = (0.0, 0.0);
            for _ in 0..120 {
                (value, velocity) = step(value, velocity, 1.0, 1.0 / 60.0, kind);
            }
            assert!((value - 1.0).abs() < 0.001, "{kind:?}: {value}");
            assert!(velocity.abs() < 0.01, "{kind:?}: {velocity}");
        }
    }

    /// Fully damped, it never passes its place; the smooth one passes it
    /// by too little to see, the bouncy one by a little.
    #[test]
    fn only_a_bouncy_spring_passes_its_place() {
        let most = |kind: Spring| {
            let (mut value, mut velocity, mut most) = (0.0f32, 0.0, 0.0f32);
            for _ in 0..240 {
                (value, velocity) = step(value, velocity, 1.0, 1.0 / 240.0, kind);
                most = most.max(value);
            }
            most
        };
        assert!(most(Spring::SNAPPY) <= 1.0 + 1e-4);
        assert!(most(Spring::SMOOTH) < 1.01, "{}", most(Spring::SMOOTH));
        let bouncy = most(BOUNCY);
        assert!(bouncy > 1.03 && bouncy < 1.15, "{bouncy}");
    }

    /// One long frame gives the same place as many short ones, so a slow
    /// frame, or a test's tenth of a second, changes nothing.
    #[test]
    fn a_long_frame_is_many_short_ones() {
        for kind in [Spring::SNAPPY, Spring::SMOOTH, BOUNCY] {
            let (long, long_speed) = step(0.0, 0.0, 1.0, 0.1, kind);
            let (mut value, mut velocity) = (0.0, 0.0);
            for _ in 0..100 {
                (value, velocity) = step(value, velocity, 1.0, 0.001, kind);
            }
            assert!((long - value).abs() < 1e-3, "{kind:?}: {long} and {value}");
            assert!(
                (long_speed - velocity).abs() < 2e-2,
                "{kind:?}: {long_speed} and {velocity}"
            );
        }
    }

    /// One frame of a window at `time`, asking for the spring: its value,
    /// and whether the frame asked for another.
    fn frame(ctx: &Context, time: f64, target: f32) -> (f32, bool) {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut value = 0.0;
        let mut output = ctx.run_ui(input, |ui| {
            value = spring(ui.ctx(), Id::new("a spring"), target, Spring::SMOOTH);
        });
        output.textures_delta.clear();
        let again = output
            .viewport_output
            .values()
            .any(|viewport| viewport.repaint_delay < std::time::Duration::from_secs(1));
        (value, again)
    }

    /// A spring in a window: where it is wanted at first, with no frame
    /// asked for; moving when that changes, a frame asked for each time;
    /// and at rest again, asking for none.
    #[test]
    fn a_spring_asks_for_frames_only_while_it_moves() {
        let ctx = Context::default();
        // (A window's first frames ask for another whatever they draw.)
        assert_eq!(frame(&ctx, 0.0, 0.0).0, 0.0);
        assert_eq!(frame(&ctx, 0.5, 0.0).0, 0.0);
        assert_eq!(frame(&ctx, 1.0, 0.0), (0.0, false));
        // Wanted elsewhere: it sets off (nothing yet in the frame that
        // asks: no time has passed since it last rested).
        let (first, again) = frame(&ctx, 2.0, 1.0);
        assert!(again && first < 0.01, "{first}");
        let (next, again) = frame(&ctx, 2.05, 1.0);
        assert!(again && next > 0.05 && next < 1.0, "{next}");
        let mut value = next;
        let mut frames = 0;
        let mut time = 2.05;
        loop {
            time += 1.0 / 60.0;
            let (now, again) = frame(&ctx, time, 1.0);
            assert!(
                now >= value - 0.02,
                "it does not go back: {value} then {now}"
            );
            value = now;
            frames += 1;
            if !again {
                break;
            }
            assert!(frames < 120, "it never rests");
        }
        assert_eq!(value, 1.0);
        assert!(frames < 60, "under a second: {frames} frames");
        assert_eq!(frame(&ctx, time + 5.0, 1.0), (1.0, false));
        // Put somewhere, it is there at once, at rest.
        put(&ctx, Id::new("a spring"), 0.25);
        assert_eq!(frame(&ctx, time + 6.0, 0.25), (0.25, false));
    }

    #[test]
    fn a_pop_and_the_shapes_start_and_end_where_they_should() {
        assert!((pop(0.0, 0.3) - 1.0).abs() < 1e-6);
        assert!((pop(0.5, 0.3) - 1.3).abs() < 1e-6);
        assert!((pop(1.0, 0.3) - 1.0).abs() < 1e-5);
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(100.0, 50.0));
        assert_eq!(scaled(rect, 1.0), rect);
        assert_eq!(scaled(rect, 2.0).size(), egui::vec2(200.0, 100.0));
        assert_eq!(scaled(rect, 2.0).center(), rect.center());
        assert_eq!(
            mix_rect(rect, rect.translate(egui::vec2(10.0, 0.0)), 0.5).left(),
            15.0
        );
    }
}
