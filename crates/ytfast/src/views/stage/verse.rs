//! A whole line of the song at a time, each word as strong as it has been
//! sung, the line before going as it comes.

use std::sync::Arc;

use egui::epaint::TextShape;
use egui::text::LayoutJob;
use egui::{Align, Color32, Galley, Painter, Rect, TextFormat, pos2, vec2};

use super::ink::faint;
use super::{Scene, coming, has_words, left, parts, unspaced};
use crate::lyrics::Line;
use crate::theme::{self, Letters};

pub struct Look {
    /// The letters' size where the line has room for it.
    pub size: f32,
    pub ink: Color32,
    /// A word's colour while it is sung.
    pub now: Color32,
    /// A word's to come ([`waiting`]).
    pub waits: Color32,
    /// Else from the left.
    pub centred: bool,
}

/// The colour of a word still to come: `strength` of the ink, seen through.
/// Letters that join lie over each other there, and seen through each join
/// would be a darker spot: theirs is the same shade, solid, of the ink and
/// the `ground` it is on.
pub fn waiting(letters: Letters, ink: Color32, ground: Color32, strength: f32) -> Color32 {
    if letters.joined() {
        ground.lerp_to_gamma(ink, strength)
    } else {
        faint(ink, strength)
    }
}

/// The largest letters kept, in the screen's pixels: larger ones are these
/// drawn larger. (A song in Chinese, Japanese or Korean has hundreds of
/// letters, which would fill the graphics card's memory; one in Latin
/// letters some fifty.)
pub fn kept(painter: &Painter, text: &str) -> f32 {
    let hangul = |c| matches!(c, '\u{ac00}'..='\u{d7a3}');
    let many = |c: char| hangul(c) || unspaced(c.encode_utf8(&mut [0; 4]));
    let many = text.chars().any(many);
    (if many { 160.0 } else { 208.0 }) / painter.pixels_per_point()
}

/// The size letters shown at `size` are kept at: the one all the styles
/// share, or each would keep a set of its own (350 MB in all, before); a size
/// much smaller has its own, as letters made far smaller tremble.
pub fn shared(painter: &Painter, text: &str, size: f32) -> f32 {
    let kept = kept(painter, text);
    if size * 2.0 > kept { kept } else { size }
}

/// The line sung now, in `room`; `under` paints what goes behind it (given
/// the size of its letters).
pub fn verse(scene: &Scene<'_>, room: Rect, look: &Look, under: impl Fn(&TextShape, f32)) {
    /// A line comes so long before it is sung, as it lights elsewhere.
    const LEAD: f64 = 0.2;
    let Some(now) = scene.now else {
        // The song's name, until just before its first line.
        let worded = scene.lines.iter().find(|line| has_words(line));
        let first = worded.and_then(|line| line.start);
        let Some(first) = first else {
            return;
        };
        let name = Line {
            start: Some(0.0),
            text: scene.title.to_string(),
            words: Vec::new(),
        };
        let gone = coming(scene.at, first - LEAD - 0.45, 0.4);
        let shown = coming(scene.at, 0.3, 0.6) * (1.0 - gone);
        put(scene, &name, room, look, (shown, 0.0), &under);
        return;
    };
    let from = scene.lines[now].start.unwrap_or(0.0) - LEAD;
    let come = coming(scene.at, from, 0.35);
    let gone = coming(scene.at, from, 0.25);
    let sung = |n: &usize| !parts(&scene.lines[*n]).is_empty();
    let before = (0..now).rev().find(sung).filter(|_| gone < 1.0);
    let lines = [
        (before, 1.0 - gone, -0.10 * gone),
        (Some(now), come, 0.16 * (1.0 - come)),
    ];
    for (n, shown, down) in lines {
        let Some(line) = n.map(|n| &scene.lines[n]) else {
            continue;
        };
        let shown = shown * left(&parts(line), scene.at);
        put(scene, line, room, look, (shown, down), &under);
    }
}

/// A line in the middle of `room`, so strong and so far down (of its
/// letters' size).
fn put(
    scene: &Scene<'_>,
    line: &Line,
    room: Rect,
    look: &Look,
    (shown, down): (f32, f32),
    under: &impl Fn(&TextShape, f32),
) {
    if shown <= 0.0 || !line.text.chars().any(char::is_alphanumeric) {
        return;
    }
    let (galley, scale, size) = lay(scene, line, room, look);
    let tall = galley.size().y * scale;
    let x = if look.centred {
        room.center().x
    } else {
        room.left()
    };
    let mut shape = TextShape::new(pos2(0.0, 0.0), galley, look.ink);
    if scale != 1.0 {
        shape.transform(egui::emath::TSTransform::from_scaling(scale));
    }
    shape.pos = pos2(x, room.center().y - tall / 2.0 + down * size);
    let shape = shape.with_opacity_factor(shown);
    under(&shape, size);
    scene.painter.add(shape);
}

/// The line's rows, how much larger they are drawn, and their letters' size.
/// (Always laid out at one size: every other would be more letters to keep.)
pub fn lay(scene: &Scene<'_>, line: &Line, room: Rect, look: &Look) -> (Arc<Galley>, f32, f32) {
    let painter = scene.painter;
    let letters = scene.song.letters;
    let size = look.size * letters.size();
    let own = shared(painter, &line.text, size);
    let font = letters.font(own);
    let job = |wide: f32, at: Option<f64>| {
        let mut job = LayoutJob::default();
        job.wrap.max_width = wide;
        if look.centred {
            job.halign = Align::Center;
        }
        let mut add = |text: &str, color: Color32| {
            let mut format = TextFormat::simple(font.clone(), color);
            format.line_height = Some(own * letters.row());
            job.append(text, 0.0, format);
        };
        let Some(at) = at.filter(|_| !line.words.is_empty()) else {
            add(&line.text, look.ink);
            return job;
        };
        let mut from = 0;
        for (n, word) in line.words.iter().enumerate() {
            let next = line.words.get(n + 1);
            let to = next.map_or(line.text.len(), |next| next.from);
            let Some(text) = line.text.get(from..to) else {
                break;
            };
            let sung = coming(at + 0.05, word.start, 0.2);
            let over = coming(at, word.end, 0.4);
            let color = look.now.lerp_to_gamma(look.ink, over);
            add(text, look.waits.lerp_to_gamma(color, sung));
            from = to;
        }
        job
    };
    // (No word is broken in two: its longest fits.)
    let whole = line.text.split_whitespace();
    let whole = whole.filter(|word| !word.chars().any(|c| unspaced(c.encode_utf8(&mut [0; 4]))));
    let wide = |word: &str| {
        let galley = painter.layout_no_wrap(word.to_string(), font.clone(), look.ink);
        galley.size().x * 1.02
    };
    let longest = whole.map(wide).fold(0.0, f32::max);
    let most = size / own;
    let mut scale = most.min(room.width() / longest.max(1.0));
    // How many rows there are at a scale, and how much too large they are.
    let rows = |wide: f32, scale: f32| {
        let galley = painter.layout_job(job(wide, None));
        let all = galley.size() * scale;
        let over = (all.y / room.height()).max((all.x / room.width()).powi(2));
        (galley.rows.len(), all.x / scale, over)
    };
    let mut set = rows(room.width() / scale, scale);
    for _ in 0..6 {
        if set.2 <= 1.0 {
            break;
        }
        scale *= set.2.powf(-0.5).min(0.94);
        set = rows(room.width() / scale, scale);
    }
    // Rows as alike in length as they can be: no word alone on the last.
    let mut wide = room.width() / scale;
    if set.0 > 1 {
        let mut least = (wide / set.0 as f32).max(longest);
        for _ in 0..5 {
            let half = (least + wide) / 2.0;
            let tried = rows(half, scale);
            if tried.0 > set.0 || tried.1 > half {
                least = half;
            } else {
                wide = half;
            }
        }
    }
    let galley = painter.layout_job(job(wide, Some(scene.at)));
    (galley, scale, own * scale)
}

/// A few words in small print, no wider than `wide`.
pub fn small_print(
    painter: &Painter,
    text: &str,
    size: f32,
    wide: f32,
    ink: Color32,
) -> Arc<Galley> {
    let mut job =
        LayoutJob::single_section(text.to_string(), TextFormat::simple(theme::bold(size), ink));
    job.wrap = egui::text::TextWrapping::truncate_at_width(wide);
    painter.layout_job(job)
}

/// The words' place on the left, where the picture is on the right.
pub fn left_room(area: Rect) -> Rect {
    let size = area.size();
    Rect::from_min_max(
        area.min + size * vec2(0.06, 0.12),
        area.min + size * vec2(0.54, 0.88),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In letters that join, a word to come is solid, or it is darker where
    /// each letter lies over the next; and it looks as it does in the others,
    /// where what is behind it is seen through it.
    #[test]
    fn letters_that_join_wait_in_a_solid_colour() {
        let (ink, ground) = (
            Color32::from_rgb(70, 20, 15),
            Color32::from_rgb(235, 175, 160),
        );
        for (letters, _) in Letters::FONTS {
            let waits = waiting(letters, ink, ground, 0.26);
            assert_eq!(waits.is_opaque(), letters.joined(), "{letters:?}");
            let seen = ground.blend(waits);
            let once = ground.blend(faint(ink, 0.26));
            for (a, b) in seen.to_array().into_iter().zip(once.to_array()) {
                assert!(a.abs_diff(b) <= 2, "{letters:?}: {seen:?}, {once:?}");
            }
            // Where two lie over each other.
            assert_eq!(seen.blend(waits) == seen, letters.joined(), "{letters:?}");
        }
        assert!(Letters::Script.joined());
    }
}
