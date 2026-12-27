//! The lyrics stage: the whole window for the words of the song playing.
//! YTFast's own (the owner's wish of 27 December 2026, after a film of two
//! other apps; none of their designs).
//!
//! Three of its styles are made of the song itself (`song.rs`): a place for
//! it (`place.rs`), posters of its lines (`poster.rs`), its cover come alive
//! (`cover.rs`). The other three are the same for every song, with a light
//! round them in the cover's colours that moves with the music.
//!
//! Where every word stands follows from the song's moment alone, so a jump,
//! a pause or a slow frame leaves nothing behind. It is drawn 30 times a
//! second while the song sounds, and not at all while it does not.

mod cover;
mod ink;
mod place;
mod poster;
mod song;
mod verse;

use std::sync::Arc;
use std::time::Duration;

use egui::epaint::{TextShape, Vertex, WHITE_UV};
use egui::{
    Align2, Color32, CornerRadius, FontId, Galley, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke,
    TextureHandle, Vec2, pos2, vec2,
};
use serde::{Deserialize, Serialize};

use crate::app::{Action, App, PlayState};
use crate::lyrics::{Line, State};
use crate::motion::mix;
use crate::theme::{self, Icon, Round};

/// How the words show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// A place made of the song, which fills as its words are sung.
    #[default]
    Place,
    /// Each line a poster.
    Poster,
    /// The cover in pieces, moved by the bass.
    Cover,
    /// A few very large words, each pushing the ones before away.
    Words,
    /// Each line a constellation, a star for each word.
    Stars,
    /// Each line a message, its words arriving.
    Messages,
}

impl Style {
    pub const ALL: [Self; 6] = [
        Self::Place,
        Self::Poster,
        Self::Cover,
        Self::Words,
        Self::Stars,
        Self::Messages,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Place => "Places",
            Self::Poster => "Posters",
            Self::Cover => "Living cover",
            Self::Words => "Big words",
            Self::Stars => "Stars",
            Self::Messages => "Messages",
        }
    }

    /// Made of the song: with a light of its own, and none round it.
    fn of_the_song(self) -> bool {
        matches!(self, Self::Place | Self::Poster | Self::Cover)
    }
}

const FRAME: Duration = Duration::from_millis(33);
/// The buttons stay so long after the pointer last moved, in seconds.
const SHOWN_FOR: f64 = 2.5;
/// Words so long over leave the stage empty, in seconds.
const OVER: f64 = 1.6;

pub fn show(app: &App, ui: &mut egui::Ui) {
    let area = ui.max_rect();
    let sounds = app.playback.state == PlayState::Playing && !app.audio_status.paused;
    let style = app.settings.stage_kind;
    if style.of_the_song() {
        if area.width() < 1.0 || area.height() < 1.0 {
            return;
        }
        if sounds {
            theme::repaint_in(ui.ctx(), FRAME);
        }
        let ink = of_the_song(app, ui, area, style, sounds);
        controls(app, ui, area, sounds, ink);
        return;
    }
    let entry = app.playback.entry.as_ref();
    let words = entry.and_then(|entry| app.lyrics.get(&entry.track.video_id));
    let follows = matches!(words, Some(State::Ready(lyrics)) if lyrics.synced);
    // (With neither words nor light nothing moves.)
    if sounds && (follows || app.settings.stage_light) {
        theme::repaint_in(ui.ctx(), FRAME);
    }
    let cover = colours(app, ui);
    background(ui, area, cover.as_ref());
    let words = ui.painter().with_clip_rect(area);
    lyrics(app, ui, &words, area.shrink2(area.size() * vec2(0.08, 0.1)));
    if app.settings.stage_light {
        light(app, ui, area, cover.as_ref(), sounds);
    }
    controls(app, ui, area, sounds, Color32::WHITE);
}

/// The words at the song's moment, or why there are none.
fn lyrics(app: &App, ui: &egui::Ui, painter: &egui::Painter, area: Rect) {
    if let Some((lines, now, at)) = sung(app) {
        said(ui, area, &lines[now]);
        match app.settings.stage_kind {
            Style::Stars => stars(painter, area, lines, now, at),
            Style::Messages => messages(painter, area, lines, now, at),
            _ => big_words(painter, area, &lines[now], at),
        }
    }
    no_words(app, ui, painter, area, soft(0.6));
}

/// The song's lines, the one it is at, and its moment, for words that
/// follow it.
fn sung(app: &App) -> Option<(&[Line], usize, f64)> {
    let entry = app.playback.entry.as_ref()?;
    let Some(State::Ready(lyrics)) = app.lyrics.get(&entry.track.video_id) else {
        return None;
    };
    let at = app.lyrics_clock()?;
    Some((&lyrics.lines, lyrics.current(at)?, at))
}

/// The line for a screen reader.
fn said(ui: &egui::Ui, area: Rect, line: &Line) {
    ui.interact(area, Id::new("stage-line"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &line.text));
}

/// Why there are no words that follow the song, when there are none.
fn no_words(app: &App, ui: &egui::Ui, painter: &egui::Painter, area: Rect, ink: Color32) {
    let Some(entry) = &app.playback.entry else {
        return;
    };
    let why = match app.lyrics.get(&entry.track.video_id) {
        Some(State::Ready(lyrics)) if lyrics.synced => return,
        Some(State::Ready(_)) => {
            "This song\u{2019}s lyrics have no times, so they cannot follow it."
        }
        Some(State::Missing) => "No lyrics were found for this song.",
        Some(State::Loading) | None => return,
    };
    let galley = theme::fit_centered(ui, why, theme::medium(18.0), ink, area.width(), 2);
    let at = area.center() - vec2(0.0, galley.size().y / 2.0);
    painter.galley(at, galley, ink);
}

// ---- The styles made of the song ----

/// What such a style draws from.
#[derive(Clone, Copy)]
struct Scene<'a> {
    painter: &'a egui::Painter,
    area: Rect,
    song: &'a song::Song,
    lines: &'a [Line],
    /// The line sung now, or last.
    now: Option<usize>,
    /// The song's moment, in seconds.
    at: f64,
    /// 0 to 1, down slowly after each beat.
    bass: f32,
    /// The brush's shapes (`ink::marks`).
    marks: egui::TextureId,
}

/// The song as the stage sees it, and what of its scene never moves, kept
/// while it plays: one song's.
#[derive(Clone)]
struct Kept {
    of: Of,
    song: Arc<song::Song>,
    /// When it came, and when its place did, by egui's clock.
    since: f64,
    placed: f64,
    ground: Option<(Rect, Arc<place::Ground>)>,
    print: Option<(Rect, Arc<cover::Print>)>,
}

/// What a stage was made of.
#[derive(Clone, PartialEq)]
struct Of {
    video_id: String,
    /// Its cover, once here.
    cover: Option<String>,
    /// Whether it has words; `None` until that is known.
    words: Option<bool>,
    length: f64,
}

/// The song playing, once its cover's colours are known.
fn kept(app: &App, ui: &egui::Ui) -> Option<Kept> {
    /// A cover that takes longer than this does not hold the words up, in
    /// seconds: the song has colours of its own until it comes.
    const WAIT: f64 = 1.2;
    let id = Id::new("stage-song");
    let track = &app.playback.entry.as_ref()?.track;
    let now = ui.input(|i| i.time);
    let before = ui.data(|data| data.get_temp::<Kept>(id));
    let same = before.filter(|kept| kept.of.video_id == track.video_id);
    let lyrics = app.lyrics.get(&track.video_id);
    let words = match lyrics {
        Some(State::Ready(_)) => Some(true),
        Some(State::Missing) => Some(false),
        // (Asked for again, as a song without words plays once more.)
        Some(State::Loading) | None => same.as_ref().and_then(|kept| kept.of.words),
    };
    // (Its row may not say how long it is; then the player does.)
    let plays = app.playback.version.as_ref() == Some(&track.video_id);
    let length = match track.duration_seconds {
        Some(seconds) => f64::from(seconds),
        None if plays => app.audio_status.length.round(),
        None => 0.0,
    };
    let url = track.thumbnail.as_ref().map(|thumb| thumb.sized(120));
    let mut of = Of {
        video_id: track.video_id.clone(),
        cover: url.clone(),
        words,
        length,
    };
    if let Some(kept) = same.as_ref().filter(|kept| kept.of == of) {
        return Some(kept.clone());
    }
    let soft = url.as_ref().and_then(|url| app.soft_cover(url));
    let palette = match soft {
        Some(soft) => song::Palette::of(&soft),
        None => {
            // Its cover is still on its way.
            of.cover = None;
            if let Some(kept) = same.as_ref().filter(|kept| kept.of == of) {
                return Some(kept.clone());
            }
            let waits = Id::new("stage-waits");
            let since = ui.data_mut(|data| {
                let (song, since) = data
                    .get_temp::<(String, f64)>(waits)
                    .filter(|(song, _)| *song == track.video_id)
                    .unwrap_or_else(|| (track.video_id.clone(), now));
                data.insert_temp(waits, (song, since));
                since
            });
            let failed = url.as_ref().is_none_or(|url| app.picture_failed(url));
            if !failed && now - since < WAIT {
                theme::repaint_in(ui.ctx(), FRAME);
                return None;
            }
            song::Palette::without(song::seed(&track.video_id))
        }
    };
    let lines = match (lyrics, words) {
        (Some(State::Ready(lyrics)), _) => Some(&lyrics.lines[..]),
        (_, Some(false)) => Some(&[][..]),
        _ => None,
    };
    let song = song::Song::new(&track.video_id, &track.title, palette, length, lines);
    // It comes out of the dark when its colours are new, and its place comes
    // up when it is.
    let recoloured = same.as_ref().is_none_or(|kept| kept.of.cover != of.cover);
    let moved = same
        .as_ref()
        .is_none_or(|kept| kept.song.place != song.place);
    let kept = Kept {
        since: match &same {
            Some(kept) if !recoloured => kept.since,
            _ => now,
        },
        placed: match &same {
            None => f64::MIN,
            Some(kept) if !moved => kept.placed,
            Some(_) => now,
        },
        of,
        song: Arc::new(song),
        ground: None,
        print: None,
    };
    ui.data_mut(|data| data.insert_temp(id, kept.clone()));
    Some(kept)
}

/// Draws one, and gives the colour words have on it.
fn of_the_song(app: &App, ui: &egui::Ui, area: Rect, style: Style, sounds: bool) -> Color32 {
    let bass = beat(app, ui, sounds).bass;
    let painter = ui.painter().with_clip_rect(area);
    let dark = Color32::from_rgb(12, 12, 14);
    let Some(mut kept) = kept(app, ui) else {
        painter.rect_filled(area, 0.0, dark);
        return Color32::WHITE;
    };
    let song = Arc::clone(&kept.song);
    let sung = sung(app);
    let marks = ink::marks(ui.ctx());
    let scene = Scene {
        painter: &painter,
        area,
        song: &song,
        lines: sung.map_or(&[], |sung| sung.0),
        now: sung.map(|sung| sung.1),
        at: app.lyrics_clock().unwrap_or(0.0),
        bass,
        marks,
    };
    let now = ui.input(|i| i.time);
    let come = coming(now, kept.since, 0.7);
    let placed = coming(now, kept.placed, 0.9);
    let track = app.playback.entry.as_ref().map(|entry| &entry.track);
    let mut made = false;
    let (ink, words) = match style {
        Style::Poster => {
            let (title, artists) = track.map_or(("", ""), |t| (&t.title, &t.artists));
            poster::show(&scene, title, artists);
            (poster::colours(&song).ink, area)
        }
        Style::Cover => {
            if kept.print.as_ref().is_none_or(|print| print.0 != area)
                && let Some(cover) = track
                    .and_then(|track| track.thumbnail.as_ref())
                    .and_then(|thumb| app.cover_pixels(&thumb.sized(150)))
            {
                let print = cover::Print::new(&song, area, &cover);
                kept.print = Some((area, Arc::new(print)));
                made = true;
            }
            let print = kept.print.as_ref().filter(|print| print.0 == area);
            cover::show(&scene, print.map(|print| &*print.1));
            (cover::ink(&song), verse::left_room(area))
        }
        _ => {
            if kept.ground.as_ref().is_none_or(|ground| ground.0 != area) {
                let ground = place::Ground::new(&song, area, marks);
                kept.ground = Some((area, Arc::new(ground)));
                made = true;
            }
            if let Some((_, ground)) = &kept.ground {
                place::show(&scene, ground, placed);
            }
            (place::ink(&song), place::sky_room(area))
        }
    };
    if made {
        ui.data_mut(|data| data.insert_temp(Id::new("stage-song"), kept));
    }
    if let Some((lines, now, _)) = sung {
        said(ui, area, &lines[now]);
    }
    no_words(app, ui, &painter, words, ink.rgb().gamma_multiply(0.7));
    // A new song comes out of the dark.
    if come < 1.0 {
        painter.rect_filled(area, 0.0, dark.gamma_multiply(1.0 - come));
    }
    if come < 1.0 || placed < 1.0 {
        theme::repaint_in(ui.ctx(), FRAME);
    }
    ink.rgb()
}

fn soft(strength: f32) -> Color32 {
    Color32::from_white_alpha((255.0 * strength.clamp(0.0, 1.0)) as u8)
}

/// From 0 to 1 in `over` seconds from `since`, quick and then slow.
fn coming(at: f64, since: f64, over: f64) -> f32 {
    let t = ((at - since) / over).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

/// The parts of a line that come one by one, with their moments: its words,
/// or the line whole where none is timed. A pause's note is none.
fn parts(line: &Line) -> Vec<(&str, f64, f64)> {
    let whole = line.text.trim();
    if whole.is_empty() || whole.chars().all(|c| "\u{266a}\u{266b} ".contains(c)) {
        return Vec::new();
    }
    if line.words.is_empty() {
        let start = line.start.unwrap_or(0.0);
        return vec![(whole, start, start + 2.0)];
    }
    // (Each with the comma or space after it, which no time names.)
    let ends = line.words.iter().skip(1).map(|word| word.from);
    let mut parts: Vec<(&str, f64, f64)> = Vec::new();
    let mut from = 0;
    let mut open = false;
    for (word, end) in line.words.iter().zip(ends.chain([line.text.len()])) {
        let end = end.max(word.to);
        // Scripts without spaces are timed by the letter: a few together
        // make a word to look at.
        let few = |text: &str| text.chars().count() <= 4 && unspaced(text);
        let joins = open && line.text.get(from..end).is_some_and(few);
        if !joins {
            from = word.from;
        }
        let Some(text) = line.text.get(from..end) else {
            continue;
        };
        open = unspaced(text);
        let text = text.trim();
        match parts.last_mut().filter(|_| joins) {
            Some(last) => (last.0, last.2) = (text, word.end),
            None if !text.is_empty() => parts.push((text, word.start, word.end)),
            None => {}
        }
    }
    parts
}

/// Of a script whose words no space parts (Chinese, Japanese, Thai).
fn unspaced(text: &str) -> bool {
    text.chars().all(|c| {
        matches!(c, '\u{0e00}'..='\u{0e7f}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}')
    })
}

/// How much of a line is left: all until it is over, then none.
fn left(parts: &[(&str, f64, f64)], at: f64) -> f32 {
    let end = parts.last().map_or(0.0, |part| part.2);
    1.0 - coming(at, end + OVER, 0.8)
}

fn laid(painter: &egui::Painter, text: &str, font: FontId) -> std::sync::Arc<Galley> {
    painter.layout_no_wrap(text.to_string(), font, Color32::WHITE)
}

/// `galley` about `centre`, `scale` of its size: laid out once at one size,
/// as every other size would be more letters to keep.
fn word(
    painter: &egui::Painter,
    galley: std::sync::Arc<Galley>,
    centre: Pos2,
    scale: f32,
    shown: f32,
) {
    if shown <= 0.0 {
        return;
    }
    let mut shape = TextShape::new(Pos2::ZERO, galley, Color32::WHITE).with_opacity_factor(shown);
    let size = shape.galley.size();
    shape.transform(egui::emath::TSTransform::new(
        centre.to_vec2() - size * scale / 2.0,
        scale,
    ));
    painter.add(shape);
}

fn big_words(painter: &egui::Painter, area: Rect, line: &Line, at: f64) {
    /// Seen at once.
    const SEEN: usize = 4;
    let parts = parts(line);
    let shown = left(&parts, at);
    let sung = parts.iter().filter(|part| part.1 <= at + 0.05).count();
    let Some(newest) = sung.checked_sub(1) else {
        return;
    };
    let come = coming(at + 0.05, parts[newest].1, 0.26);
    let tall = (area.height() * 0.30).min(area.width() * 0.17);
    // Up from the middle: each word's height at its own size, moved on as
    // the newest comes.
    let mut foot = area.center().y + tall * 1.05 + tall * 0.5 * (1.0 - come);
    for back in 0..SEEN.min(newest + 1) {
        let (text, ..) = parts[newest - back];
        // (Letters larger than this are drawn larger, not kept larger: a song
        // of many characters would fill the graphics card's memory.)
        let kept = tall.min(160.0 / painter.pixels_per_point());
        let galley = laid(painter, text, theme::bold(kept));
        let fits = (area.width() / galley.size().x.max(1.0)).min(tall / kept);
        let rank = back as f32 + come - 1.0;
        let (scale, light) = if back == 0 {
            (mix(0.55, 1.0, come), come)
        } else {
            (1.0 / (1.0 + 0.75 * rank), 1.0 - 0.28 * rank)
        };
        let scale = scale * fits;
        let height = kept * 1.12 * scale;
        let centre = pos2(area.center().x, foot - height / 2.0);
        word(painter, galley, centre, scale, light * shown);
        foot -= height;
    }
}

/// A number from 0 to 1 that is always the same for `n`.
fn odd(n: usize) -> f32 {
    ((n as f32 * 12.9898).sin() * 43_758.547).fract().abs()
}

fn stars(painter: &egui::Painter, area: Rect, lines: &[Line], now: usize, at: f64) {
    sky(painter, painter.clip_rect(), at);
    // The line before fades as this one draws itself.
    let start = lines[now].start.unwrap_or(0.0);
    let before = (0..now).rev().find(|n| !parts(&lines[*n]).is_empty());
    let gone = 1.0 - coming(at, start - 0.2, 0.7);
    if let Some(before) = before.filter(|_| gone > 0.0) {
        constellation(painter, area, &lines[before], before, at, gone * 0.6);
    }
    constellation(painter, area, &lines[now], now, at, 1.0);
}

fn constellation(painter: &egui::Painter, area: Rect, line: &Line, n: usize, at: f64, light: f32) {
    let parts = parts(line);
    let light = light * left(&parts, at);
    if parts.is_empty() || light <= 0.0 {
        return;
    }
    // From left to right, in even rows of six at most, up and down in turn.
    const ROW: usize = 6;
    let rows = parts.len().div_ceil(ROW);
    let (few, longer) = (parts.len() / rows, parts.len() % rows);
    let row_of = |i: usize| {
        let mut first = 0;
        for row in 0..rows {
            let of = few + usize::from(row < longer);
            if i < first + of {
                return (row, i - first, of);
            }
            first += of;
        }
        (0, 0, 1)
    };
    let up = |i: usize| (i + n).is_multiple_of(2);
    // (A row of few words keeps to the middle.)
    let wide = |of: usize| area.width() * (of as f32 / 4.0).min(1.0);
    let place = |i: usize| {
        let (row, at, of) = row_of(i);
        let across = (at as f32 + 0.5 + 0.2 * (odd(n * 31 + i) - 0.5)) / of as f32 - 0.5;
        let tall = area.height() / rows as f32;
        let middle = area.top() + tall * (row as f32 + 0.5);
        let away = tall.min(area.height() * 0.55) * (0.1 + 0.1 * odd(n * 17 + i));
        pos2(
            area.center().x + wide(of) * across,
            middle + if up(i) { -away } else { away },
        )
    };
    let size = (area.width() * 0.044).clamp(22.0, 72.0);
    let size = size.min(area.height() / rows as f32 * 0.2);
    for (i, (text, start, end)) in parts.iter().enumerate() {
        let come = coming(at + 0.05, *start, 0.3);
        if come <= 0.0 {
            break;
        }
        let here = place(i);
        let (_, first, of) = row_of(i);
        if first > 0 {
            let from = place(i - 1);
            let line = [from, from + (here - from) * come];
            painter.line_segment(line, Stroke::new(2.0, soft(0.4 * light)));
        }
        // (Brightest as it is sung.)
        let sung = 1.0 - coming(at, *end, 0.9);
        glow(
            painter,
            here,
            size * mix(0.7, 1.7, sung) * come,
            0.55 * light,
        );
        painter.circle_filled(here, size * mix(0.07, 0.1, sung) * come, soft(light));
        let galley = laid(painter, text, theme::bold(size));
        let fits = (wide(of) / of as f32 * 0.96 / galley.size().x.max(1.0)).min(1.0);
        // The word on the far side of its star, clear of the lines.
        let off = size * if up(i) { -0.95 } else { 0.95 };
        let shown = come * light * mix(0.62, 1.0, sung);
        word(painter, galley, here + vec2(0.0, off), fits, shown);
    }
}

/// A round light about `centre`, gone at `reach`.
fn glow(painter: &egui::Painter, centre: Pos2, reach: f32, strength: f32) {
    const ROUND: u32 = 28;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, soft(strength));
    for (out, part) in [(0.18, 0.55), (0.45, 0.16), (0.75, 0.03), (1.0, 0.0)] {
        for step in 0..ROUND {
            let way = Vec2::angled(step as f32 / ROUND as f32 * std::f32::consts::TAU);
            mesh.colored_vertex(centre + way * reach * out, soft(strength * part));
        }
    }
    for step in 0..ROUND {
        let next = (step + 1) % ROUND;
        mesh.add_triangle(0, 1 + step, 1 + next);
        for ring in 0..3 {
            let (inn, out) = (1 + ring * ROUND, 1 + (ring + 1) * ROUND);
            mesh.add_triangle(inn + step, out + step, out + next);
            mesh.add_triangle(inn + step, out + next, inn + next);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The small stars behind, each brighter and fainter at its own pace.
fn sky(painter: &egui::Painter, area: Rect, at: f64) {
    for n in 0..90 {
        let place = area.min + area.size() * vec2(odd(n * 7 + 1), odd(n * 13 + 5));
        let pace = 0.4 + f64::from(odd(n + 200));
        let turn = (at * pace + n as f64).sin() as f32;
        let light = (0.1 + 0.22 * odd(n + 40)) * (0.7 + 0.3 * turn);
        painter.circle_filled(place, 0.8 + 1.2 * odd(n + 90), soft(light));
    }
}

fn messages(painter: &egui::Painter, area: Rect, lines: &[Line], now: usize, at: f64) {
    /// Lines looked back at: more than fit.
    const BACK: usize = 9;
    let size = (area.height() * 0.045).clamp(18.0, 40.0);
    let wide = (area.width() * 0.62).min(size * 20.0);
    let column = Rect::from_center_size(
        area.center(),
        vec2(area.width().min(size * 30.0), area.height()),
    );
    let pad = vec2(size * 0.75, size * 0.5);
    let mut foot = column.bottom() - size;
    for n in (now.saturating_sub(BACK)..=now).rev() {
        let parts = parts(&lines[n]);
        let Some((_, start, _)) = parts.first().copied() else {
            continue;
        };
        let come = coming(at + 0.15, start, 0.32);
        if come <= 0.0 {
            continue;
        }
        let text = lines[n].text.trim().to_string();
        let font = theme::medium(size);
        // Its words come as they are sung, in the places they will have.
        let mine = n.is_multiple_of(2);
        let ink = if mine {
            Color32::from_rgb(0x16, 0x16, 0x1a)
        } else {
            Color32::WHITE
        };
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wide - 2.0 * pad.x;
        let trimmed = lines[n].text.len() - lines[n].text.trim_start().len();
        let words = &lines[n].words;
        let mut from = 0;
        for (i, word) in words.iter().enumerate() {
            let next = words
                .get(i + 1)
                .map_or(text.len(), |w| w.from.saturating_sub(trimmed));
            let to = next.min(text.len());
            let Some(part) = text.get(from..to) else {
                break;
            };
            let sung = coming(at + 0.05, word.start, 0.2);
            job.append(
                part,
                0.0,
                format(&font, ink.gamma_multiply(mix(0.22, 1.0, sung))),
            );
            from = to;
        }
        if from < text.len() {
            job.append(&text[from..], 0.0, format(&font, ink));
        }
        let galley = painter.layout_job(job);
        let bubble = galley.size() + 2.0 * pad;
        let height = (bubble.y + size * 0.4) * come;
        let top = foot - height;
        if top + bubble.y < area.top() {
            break;
        }
        let left = if mine {
            column.right() - bubble.x
        } else {
            column.left()
        };
        let place = Rect::from_min_size(pos2(left, top), bubble);
        // (Those at the top fade out.)
        let light = ((place.center().y - area.top()) / (area.height() * 0.3)).clamp(0.0, 1.0);
        let light = light * come;
        let fill = if mine { soft(0.92) } else { soft(0.18) };
        let round = CornerRadius::same((size * 0.85) as u8);
        painter.rect_filled(place, round, fill.gamma_multiply(light));
        painter.add(TextShape::new(place.min + pad, galley, ink).with_opacity_factor(light));
        foot = top;
    }
}

fn format(font: &FontId, color: Color32) -> egui::TextFormat {
    egui::TextFormat::simple(font.clone(), color)
}

// ---- The cover's colours ----

/// The cover as the stage takes it: soft behind the words, and the colours
/// round its edge for the light.
#[derive(Clone)]
struct Colours {
    url: String,
    behind: TextureHandle,
    /// Clockwise from the top left.
    edge: Vec<Color32>,
}

fn colours(app: &App, ui: &egui::Ui) -> Option<Colours> {
    let id = Id::new("stage-colours");
    let kept = ui.data(|data| data.get_temp::<Colours>(id));
    let thumb = app.playback.entry.as_ref()?.track.thumbnail.as_ref()?;
    let url = thumb.sized(120);
    if let Some(kept) = kept.as_ref().filter(|kept| kept.url == url) {
        return Some(kept.clone());
    }
    // (The last song's until this one's arrive.)
    let Some(soft) = app.soft_cover(&url) else {
        return kept;
    };
    let wash = crate::dynamic::wash_with(&soft, &crate::dynamic::APPLE_REFINE_WASH);
    let options = egui::TextureOptions::LINEAR;
    let made = Colours {
        behind: ui.ctx().load_texture("stage", wash, options),
        edge: edge(&soft),
        url,
    };
    ui.data_mut(|data| data.insert_temp(id, made.clone()));
    Some(made)
}

/// The colours round a cover's edge, made strong enough to be a light's.
fn edge(soft: &egui::ColorImage) -> Vec<Color32> {
    const SIDE: usize = 6;
    let small = crate::colors::shrink(soft, SIDE);
    let at = |x: usize, y: usize| small.pixels[y * SIDE + x];
    let last = SIDE - 1;
    let round = (0..last)
        .map(|n| at(n, 0))
        .chain((0..last).map(|n| at(last, n)))
        .chain((0..last).map(|n| at(last - n, last)))
        .chain((0..last).map(|n| at(0, last - n)));
    round
        .map(|color| {
            let mut hsv = egui::ecolor::HsvaGamma::from(color);
            // (A grey cover's light stays white, not some chance colour.)
            hsv.s = if hsv.s < 0.12 {
                hsv.s
            } else {
                (hsv.s * 1.2).min(0.80)
            };
            hsv.v = hsv.v.max(0.80);
            hsv.into()
        })
        .collect()
}

fn background(ui: &egui::Ui, area: Rect, cover: Option<&Colours>) {
    ui.painter()
        .rect_filled(area, 0.0, Color32::from_rgb(12, 12, 14));
    if let Some(cover) = cover {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = Color32::from_gray(215);
        ui.painter().image(cover.behind.id(), area, whole, tint);
    }
}

// ---- The light ----

/// How strong the light is, following the music: up at once, down slowly, so
/// it never flickers, and as strong for a quiet song as for a loud one.
#[derive(Clone, Copy, Default)]
struct Glow {
    bass: f32,
    all: f32,
    /// The loudest of late.
    most: (f32, f32),
    /// How far round the colours have gone, slowly.
    turn: f32,
    at: f64,
}

impl Glow {
    fn follow(self, level: ytfast_core::beat::Level, now: f64) -> Self {
        let passed = (now - self.at).clamp(0.0, 0.25) as f32;
        let most = |before: f32, new: f32, least: f32| {
            (before * (1.0 - 0.12 * passed)).max(new).max(least)
        };
        let most = (
            most(self.most.0, level.bass, 0.02),
            most(self.most.1, level.all, 0.03),
        );
        let toward = |from: f32, to: f32| {
            let pace = if to > from { 14.0 } else { 3.2 };
            from + (to - from) * (1.0 - (-pace * passed).exp())
        };
        Self {
            // (Squared: a beat stands out from the bass between.)
            bass: toward(self.bass, (level.bass / most.0).powi(2)),
            all: toward(self.all, level.all / most.1),
            most,
            turn: (self.turn + 0.02 * passed).fract(),
            at: now,
        }
    }
}

/// The music's beat now, followed from frame to frame.
fn beat(app: &App, ui: &egui::Ui, sounds: bool) -> Glow {
    let now = ui.input(|i| i.time);
    let id = Id::new("stage-glow");
    let glow = ui
        .data(|data| data.get_temp::<Glow>(id))
        .unwrap_or_default();
    let glow = glow.follow(app.audio_status.level(), now);
    // (It fades out after the last sound.)
    if !sounds && glow.bass.max(glow.all) > 0.01 {
        theme::repaint_in(ui.ctx(), FRAME);
    }
    ui.data_mut(|data| data.insert_temp(id, glow));
    glow
}

fn light(app: &App, ui: &egui::Ui, area: Rect, cover: Option<&Colours>, sounds: bool) {
    let glow = beat(app, ui, sounds);
    let white = [Color32::WHITE];
    let edge = cover.map_or(&white[..], |cover| &cover.edge);
    // (Quiet: something at the edge of sight, no frame.)
    let reach = area.size().min_elem() * mix(0.030, 0.062, glow.bass);
    let strength = 0.13 + 0.09 * glow.all + 0.16 * glow.bass;
    ui.painter()
        .add(Shape::mesh(ring(area, edge, reach, strength, glow.turn)));
}

/// A light along `area`'s edge, `reach` deep, its colours from `edge` round it.
fn ring(area: Rect, edge: &[Color32], reach: f32, strength: f32, turn: f32) -> Mesh {
    /// Steps along each side, and how strong it is on its way in.
    const STEPS: usize = 20;
    const CORNER: usize = 8;
    const DEEP: [(f32, f32); 6] = [
        (0.0, 1.0),
        (0.08, 0.72),
        (0.25, 0.38),
        (0.5, 0.14),
        (0.75, 0.04),
        (1.0, 0.0),
    ];
    let colour = |round: f32| {
        let at = (round + turn).rem_euclid(1.0) * edge.len() as f32;
        let (from, to) = (at as usize % edge.len(), (at as usize + 1) % edge.len());
        crate::dynamic::lerp(edge[from], edge[to], at.fract())
    };
    // Straight sides, and round corners inside the window's square ones, so
    // no line runs into a corner where two sides meet.
    let round = reach * 1.7;
    let inner = area.shrink(round);
    let corners = [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
    ];
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut around: Vec<(Pos2, Pos2)> = Vec::new();
    for side in 0..4 {
        for step in 0..=CORNER {
            let turn = quarter * (side as f32 - 2.0 + step as f32 / CORNER as f32);
            let way = Vec2::angled(turn);
            // (Out to the window's edge, which way it points.)
            let out = corners[side] + way * (round / way.x.abs().max(way.y.abs()));
            around.push((out, corners[side] + way * (round - reach)));
        }
        let from = around[around.len() - 1];
        let along = corners[(side + 1) % 4] - corners[side];
        for step in 1..STEPS {
            let on = along * (step as f32 / STEPS as f32);
            around.push((from.0 + on, from.1 + on));
        }
    }
    let mut mesh = Mesh::default();
    let count = around.len() as u32;
    for (deep, part) in DEEP {
        for (step, (out, inn)) in around.iter().enumerate() {
            let color = colour(step as f32 / count as f32);
            mesh.vertices.push(Vertex {
                pos: *out + (*inn - *out) * deep,
                uv: WHITE_UV,
                color: color.gamma_multiply((part * strength).min(1.0)),
            });
        }
    }
    for ring in 1..DEEP.len() as u32 {
        for step in 0..count {
            let next = (step + 1) % count;
            let (out, inn) = ((ring - 1) * count, ring * count);
            mesh.add_triangle(out + step, out + next, inn + step);
            mesh.add_triangle(out + next, inn + next, inn + step);
        }
    }
    mesh
}

// ---- The buttons ----

/// The song's name, the styles and the player's buttons, while the pointer
/// moves or the song rests.
fn controls(app: &App, ui: &mut egui::Ui, area: Rect, sounds: bool, ink: Color32) {
    let id = Id::new("stage-pointer");
    let (now, moved) = ui.input(|i| {
        (
            i.time,
            i.pointer.is_moving() || i.pointer.any_down() || i.key_pressed(egui::Key::Tab),
        )
    });
    if moved {
        ui.data_mut(|data| data.insert_temp(id, now));
    }
    let last = ui.data(|data| data.get_temp::<f64>(id));
    let focused = ui.memory(|memory| memory.focused().is_some());
    let wanted = !sounds || focused || last.is_some_and(|last| now - last < SHOWN_FOR);
    let shown = ui
        .ctx()
        .animate_bool_with_time(id.with("shown"), wanted, 0.25);
    // (Unseen, they are there for a screen reader, but take no click.)
    let unseen = shown <= 0.0;
    let inside = area.shrink(28.0);
    let ctx = ui.ctx().clone();
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside));
    ui.set_opacity(shown);
    let taken = |pressed: bool| pressed && !(unseen && ctx.input(|i| i.pointer.any_click()));
    // (Seen on any cover and any word.)
    let bar = Rect::from_min_max(pos2(inside.left(), inside.bottom() - 56.0), inside.max);
    let bar = Rect::from_center_size(bar.center(), vec2(bar.width().min(860.0), 56.0));
    ui.painter()
        .rect_filled(bar, 28.0, Color32::from_black_alpha(150));
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar.shrink2(vec2(12.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 6.0;
    let button = |ui: &mut egui::Ui, icon, name: &str| {
        taken(
            theme::round_button(ui, icon, 40.0, 24.0, Round::Plain, Color32::WHITE, name).clicked(),
        )
    };
    if button(&mut row, Icon::SkipBack, "Previous") {
        app.act(Action::Previous);
    }
    let (icon, name) = if sounds {
        (Icon::Pause, "Pause")
    } else {
        (Icon::Play, "Play")
    };
    if button(&mut row, icon, name) {
        app.act(Action::TogglePause);
    }
    if button(&mut row, Icon::SkipForward, "Next") {
        app.act(Action::Next);
    }
    row.add_space(10.0);
    for style in Style::ALL {
        let chosen = style == app.settings.stage_kind;
        if taken(theme::chip(&mut row, style.name(), chosen, 36.0).clicked()) {
            app.act(Action::StageStyle(style));
        }
    }
    let style = app.settings.stage_kind;
    if !style.of_the_song() {
        row.add_space(10.0);
        if taken(theme::chip(&mut row, "Edge light", app.settings.stage_light, 36.0).clicked()) {
            app.act(Action::StageLight);
        }
    }
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if button(ui, Icon::Close, "Leave the stage") {
            app.act(Action::ToggleStage);
        }
    });
    // (A poster has them in its small print; beside the cover, they are
    // over the words.)
    let named = app.playback.entry.as_ref();
    if let Some(entry) = named.filter(|_| style != Style::Poster) {
        let ink = ink.gamma_multiply(0.85);
        let words = format!("{} \u{2022} {}", entry.track.title, entry.track.artists);
        let (from, side) = if style == Style::Cover {
            let left = verse::left_room(area).x_range();
            let room = Rect::from_x_y_ranges(left, inside.y_range());
            (room, Align2::LEFT_TOP)
        } else {
            (inside, Align2::CENTER_TOP)
        };
        let galley = theme::fit(&ui, &words, theme::medium(15.0), ink, from.width(), 1);
        let place = side.anchor_size(side.pos_in_rect(&from), galley.size());
        ui.painter().galley(place.min, galley, ink);
    }
    if unseen {
        ctx.set_cursor_icon(egui::CursorIcon::None);
    }
}

/// The way to the stage from the player page, while it shows lyrics that
/// follow the song: at its foot, on the right.
pub fn way_in(app: &App, ui: &mut egui::Ui, page: Rect) {
    let entry = app.playback.entry.as_ref();
    let lyrics = entry.and_then(|entry| app.lyrics.get(&entry.track.video_id));
    let follows = matches!(lyrics, Some(State::Ready(lyrics)) if lyrics.synced);
    // (In full screen these two show the lyrics whatever the tab.)
    let always = app.fullscreen && (theme::apple_refine() || theme::glassy_blur());
    if !follows || !(always || app.np_tab == crate::app::NpTab::Lyrics) {
        return;
    }
    // (Darky's tabs lie at the page's foot.)
    let up = if theme::darky() { 126.0 } else { 68.0 };
    let place = Rect::from_min_size(page.right_bottom() - vec2(72.0, up), Vec2::splat(48.0));
    let response = ui.interact(place, Id::new("to-the-stage"), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Lyrics stage"));
    theme::pointing(ui, &response);
    let across = 48.0 * theme::held(ui, &response, 0.08);
    let dark = mix(0.55, 0.75, theme::lit(ui, &response));
    ui.painter().circle_filled(
        place.center(),
        across / 2.0,
        Color32::from_black_alpha((255.0 * dark) as u8),
    );
    theme::paint_icon(ui, Icon::Stage, place, 24.0, Color32::WHITE);
    if response.has_focus() {
        theme::focus_ring(ui, place, CornerRadius::same(24));
    }
    if theme::tip(response, "Lyrics stage").clicked() {
        app.act(Action::ToggleStage);
    }
}
