//! The lyrics stage: the whole window for the words of the song playing.
//! YTFast's own (the owner's wish of 27 December 2026, after a film of two
//! other apps; none of their designs).
//!
//! Its styles are made of the song itself (`song.rs`): a place for it
//! (`place.rs`), posters of its lines (`poster.rs`), its cover come alive
//! (`cover.rs`), a record of it (`record.rs`), its phrases composed as they
//! are sung (`titles.rs`), all of it on one page (`page.rs`), a night sky
//! (`stars.rs`). Messages alone is the same for every song.
//!
//! Where every word stands follows from the song's moment alone, so a jump,
//! a pause or a slow frame leaves nothing behind. It is drawn 30 times a
//! second while the song sounds, and not at all while it does not.

mod cover;
mod ink;
mod page;
mod place;
mod poster;
mod record;
mod song;
mod stars;
mod titles;
mod verse;

use std::sync::Arc;
use std::time::Duration;

use egui::epaint::{TextShape, Vertex, WHITE_UV};
use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Mesh, Pos2, Rect, Sense, Shape, TextureHandle, Vec2,
    pos2, vec2,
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
    /// A record turning, the lines round it.
    Record,
    /// Each phrase composed anew. (In place of Big words, `Words` until
    /// 1.28.0, which the owner found not needed.)
    #[serde(alias = "Words")]
    Titles,
    /// The whole song on one page, the view flying over it.
    Page,
    /// Each line a constellation, a star for each word.
    Stars,
    /// Each line a message, its words arriving.
    Messages,
}

impl Style {
    pub const ALL: [Self; 8] = [
        Self::Place,
        Self::Record,
        Self::Titles,
        Self::Page,
        Self::Poster,
        Self::Cover,
        Self::Stars,
        Self::Messages,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Place => "Places",
            Self::Poster => "Posters",
            Self::Cover => "Living cover",
            Self::Record => "Record",
            Self::Titles => "Moving words",
            Self::Page => "One page",
            Self::Stars => "Stars",
            Self::Messages => "Messages",
        }
    }

    /// Dark at its edge, where the light can go round it.
    fn has_edge(self) -> bool {
        matches!(self, Self::Stars | Self::Messages)
    }

    /// The one so many further on, round and round.
    fn after(self, steps: usize) -> Self {
        let own = Self::ALL.iter().position(|style| *style == self);
        Self::ALL[(own.unwrap_or(0) + steps) % Self::ALL.len()]
    }
}

const FRAME: Duration = Duration::from_millis(33);
/// The buttons stay so long after the pointer last moved, in seconds.
const SHOWN_FOR: f64 = 2.5;
/// Room for the longest of the styles' names on its button.
const STYLE_WIDE: f32 = 136.0;
/// Words so long over leave the stage empty, in seconds.
const OVER: f64 = 1.6;

pub fn show(app: &App, ui: &mut egui::Ui) {
    let area = ui.max_rect();
    if area.width() < 1.0 || area.height() < 1.0 {
        return;
    }
    let sounds = app.playback.state == PlayState::Playing && !app.audio_status.paused;
    let style = app.settings.stage_kind;
    // (With neither words that follow the song nor light, messages rest.)
    let moves = style != Style::Messages || app.settings.stage_light || sung(app).is_some();
    if sounds && moves {
        theme::repaint_in(ui.ctx(), FRAME);
    }
    let glow = beat(app, ui, sounds);
    if style == Style::Messages {
        let cover = colours(app, ui);
        background(ui, area, cover.as_ref());
        let words = ui.painter().with_clip_rect(area);
        let room = area.shrink2(area.size() * vec2(0.08, 0.1));
        if let Some((lines, now, at)) = sung(app) {
            said(ui, area, &lines[now]);
            messages(&words, room, lines, now, at);
        }
        no_words(app, ui, &words, room, soft(0.6));
    } else {
        of_the_song(app, ui, area, style, glow.bass);
    }
    if style.has_edge() && app.settings.stage_light {
        light(app, ui, area, glow);
    }
    controls(app, ui, area, sounds);
}

/// The song's lines, when they follow it.
fn lines(app: &App) -> &[Line] {
    let entry = app.playback.entry.as_ref();
    match entry.and_then(|entry| app.lyrics.get(&entry.track.video_id)) {
        Some(State::Ready(lyrics)) if lyrics.synced => &lyrics.lines,
        _ => &[],
    }
}

/// The line it is at, and its moment.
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
    title: &'a str,
    artists: &'a str,
    /// The cover, and its middle square, where it is drawn as it is.
    cover: Option<(egui::TextureId, Rect)>,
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
    page: Option<Arc<page::Page>>,
    figures: Arc<egui::mutex::Mutex<stars::Figures>>,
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
    /// Its name and artists, and the screen's pixels in a point: letters are
    /// laid out by them.
    names: [String; 2],
    dots: f32,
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
        names: [track.title.clone(), track.artists.clone()],
        dots: ui.ctx().pixels_per_point(),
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
        page: None,
        figures: Arc::default(),
    };
    ui.data_mut(|data| data.insert_temp(id, kept.clone()));
    Some(kept)
}

fn of_the_song(app: &App, ui: &egui::Ui, area: Rect, style: Style, bass: f32) {
    let painter = ui.painter().with_clip_rect(area);
    let dark = Color32::from_rgb(12, 12, 14);
    let Some(mut kept) = kept(app, ui) else {
        painter.rect_filled(area, 0.0, dark);
        return;
    };
    let song = Arc::clone(&kept.song);
    let sung = sung(app);
    // (A note alone is no line yet: the song's name stays until its words.)
    let worded = |(lines, now, _): &(&[Line], usize, f64)| lines[..=*now].iter().any(has_words);
    let track = app.playback.entry.as_ref().map(|entry| &entry.track);
    let (title, artists) = track.map_or(("", ""), |t| (&t.title, &t.artists));
    let thumb = track.and_then(|track| track.thumbnail.as_ref());
    let label = thumb.filter(|_| style == Style::Record);
    let label = label.and_then(|thumb| app.picture(&thumb.sized(720)));
    let scene = Scene {
        painter: &painter,
        area,
        song: &song,
        title,
        artists,
        cover: label
            .as_ref()
            .map(|label| (label.id(), square(label.size_vec2()))),
        lines: lines(app),
        now: sung.filter(worded).map(|sung| sung.1),
        at: app.lyrics_clock().unwrap_or(0.0),
        bass,
        marks: ink::marks(ui.ctx()),
    };
    let now = ui.input(|i| i.time);
    let come = coming(now, kept.since, 0.7);
    let placed = coming(now, kept.placed, 0.9);
    let mut made = false;
    // (Where nothing is, for a word on why there are none.)
    let foot = Rect::from_min_max(
        area.min + area.size() * vec2(0.1, 0.78),
        area.max - area.size() * vec2(0.1, 0.10),
    );
    let (ink, room) = match style {
        Style::Poster => {
            poster::show(&scene);
            (poster::colours(&song).ink, foot)
        }
        Style::Cover => {
            if kept.print.as_ref().is_none_or(|print| print.0 != area)
                && let Some(cover) = thumb.and_then(|thumb| app.cover_pixels(&thumb.sized(150)))
            {
                let print = cover::Print::new(&song, area, &cover);
                kept.print = Some((area, Arc::new(print)));
                made = true;
            }
            let print = kept.print.as_ref().filter(|print| print.0 == area);
            cover::show(&scene, print.map(|print| &*print.1));
            (cover::ink(&song), verse::left_room(area))
        }
        Style::Record => {
            record::show(&scene);
            (record::ink(&song), record::words_room(area))
        }
        Style::Titles => {
            titles::show(&scene);
            (titles::ink(&song), foot)
        }
        Style::Page => {
            let page = kept.page.get_or_insert_with(|| {
                made = true;
                Arc::new(page::Page::new(
                    &painter,
                    &song,
                    [title, artists],
                    scene.lines,
                ))
            });
            page::show(&scene, page);
            (poster::colours(&song).ink, foot)
        }
        Style::Stars => {
            stars::show(&scene, &mut kept.figures.lock());
            (ink::Lab::WHITE, foot)
        }
        Style::Place | Style::Messages => {
            if kept.ground.as_ref().is_none_or(|ground| ground.0 != area) {
                let ground = place::Ground::new(&song, area, scene.marks);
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
    no_words(app, ui, &painter, room, ink.rgb().gamma_multiply(0.7));
    // A new song comes out of the dark.
    if come < 1.0 {
        painter.rect_filled(area, 0.0, dark.gamma_multiply(1.0 - come));
    }
    if come < 1.0 || placed < 1.0 {
        theme::repaint_in(ui.ctx(), FRAME);
    }
}

/// The middle square of a picture, as a part of it.
fn square(size: Vec2) -> Rect {
    let part = Vec2::splat(size.min_elem()) / size.max(Vec2::splat(1.0));
    Rect::from_center_size(pos2(0.5, 0.5), part)
}

fn soft(strength: f32) -> Color32 {
    Color32::from_white_alpha((255.0 * strength.clamp(0.0, 1.0)) as u8)
}

/// From 0 to 1 in `over` seconds from `since`, quick and then slow.
fn coming(at: f64, since: f64, over: f64) -> f32 {
    let t = ((at - since) / over).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

/// Whether there is more in a line than a pause's note.
fn has_words(line: &Line) -> bool {
    let quiet = |c: char| c.is_whitespace() || "\u{266a}\u{266b}".contains(c);
    !line.text.chars().all(quiet)
}

/// The parts of a line that come one by one, with their moments: its words,
/// or the line whole where none is timed. A pause's note is none.
fn parts(line: &Line) -> Vec<(&str, f64, f64)> {
    let whole = line.text.trim();
    if !has_words(line) {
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
    let letter = |c: Option<char>| {
        c.is_some_and(|c| !c.is_whitespace() && !unspaced(c.encode_utf8(&mut [0; 4])))
    };
    for (word, end) in line.words.iter().zip(ends.chain([line.text.len()])) {
        let end = end.max(word.to);
        // Scripts without spaces are timed by the letter: a few together
        // make a word to look at, and none stands alone at the end.
        let last = line.text[end..].trim().is_empty();
        let few = |text: &str| text.chars().count() <= 4 + usize::from(last) && unspaced(text);
        // (And Korean's syllables, each with a time, are its words again:
        // whatever has no space between.)
        let tight = !parts.is_empty()
            && letter(
                line.text
                    .get(..word.from)
                    .and_then(|text| text.chars().last()),
            )
            && letter(
                line.text
                    .get(word.from..)
                    .and_then(|text| text.chars().next()),
            );
        let joins = tight || open && line.text.get(from..end).is_some_and(few);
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

fn light(app: &App, ui: &egui::Ui, area: Rect, glow: Glow) {
    let cover = colours(app, ui);
    let white = [Color32::WHITE];
    let edge = cover.as_ref().map_or(&white[..], |cover| &cover.edge);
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

/// The player's buttons, the song's name and the styles, while the pointer
/// moves or the song rests.
fn controls(app: &App, ui: &mut egui::Ui, area: Rect, sounds: bool) {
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
    let choosing = egui::Popup::is_any_open(ui.ctx());
    let near = last.is_some_and(|last| now - last < SHOWN_FOR);
    let shown = ui.ctx().animate_bool_with_time(
        id.with("shown"),
        !sounds || focused || choosing || near,
        0.25,
    );
    // (Unseen, they are there for a screen reader, but take no click: nor the
    // one that brings them, over only once they begin to show.)
    let unseen = shown <= 0.0;
    let (was, blind) = (id.with("was"), id.with("blind"));
    let pressed = ui.input(|i| i.pointer.any_pressed());
    let blind = ui.data_mut(|data| {
        let before = data.get_temp::<bool>(was).unwrap_or(true);
        data.insert_temp(was, unseen);
        if pressed {
            data.insert_temp(blind, before);
        }
        unseen || data.get_temp::<bool>(blind).unwrap_or(false)
    });
    let inside = area.shrink(28.0);
    let ctx = ui.ctx().clone();
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside));
    ui.set_opacity(shown);
    let taken = |pressed: bool| pressed && !(blind && ctx.input(|i| i.pointer.any_click()));
    // (Seen on any cover and any word.)
    let bar = Rect::from_min_max(pos2(inside.left(), inside.bottom() - 56.0), inside.max);
    let bar = Rect::from_center_size(bar.center(), vec2(bar.width().min(820.0), 56.0));
    ui.painter()
        .rect_filled(bar, 28.0, Color32::from_black_alpha(165));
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
    let style = app.settings.stage_kind;
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if button(ui, Icon::Close, "Leave the stage") {
            app.act(Action::ToggleStage);
        }
        // The styles: one after another by the arrows, or all in a menu. The
        // arrows stay where they are whatever the style, for one press after
        // another: its name has room for the longest, and the light's button,
        // which not all have, comes after them.
        if button(ui, Icon::Forward, "Next style") {
            app.act(Action::StageStyle(style.after(1)));
        }
        let middle = egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
        let slot = ui.allocate_ui_with_layout(vec2(STYLE_WIDE, 36.0), middle, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                theme::chip(ui, style.name(), true, 36.0)
            })
        });
        let chosen = slot.inner.inner;
        chosen.widget_info(|| {
            let name = format!("Style: {}", style.name());
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
        });
        if !chosen.clicked() || taken(true) {
            theme::menu_popup(&chosen)
                .align(egui::RectAlign::TOP)
                .gap(14.0)
                .show(|ui| {
                    theme::menu(ui);
                    for one in Style::ALL {
                        if theme::menu_choice(ui, one == style, one.name()).clicked() {
                            app.act(Action::StageStyle(one));
                        }
                    }
                });
        }
        if button(ui, Icon::Back, "Previous style") {
            app.act(Action::StageStyle(style.after(Style::ALL.len() - 1)));
        }
        if style.has_edge()
            && taken(theme::chip(ui, "Edge light", app.settings.stage_light, 36.0).clicked())
        {
            app.act(Action::StageLight);
        }
        ui.add_space(8.0);
        // The song, in what is left.
        let room = ui.available_rect_before_wrap().shrink2(vec2(10.0, 0.0));
        if let Some(entry) = &app.playback.entry {
            let words = format!("{} \u{2022} {}", entry.track.title, entry.track.artists);
            let galley = theme::fit(ui, &words, theme::medium(14.0), soft(0.85), room.width(), 1);
            let place = Align2::LEFT_CENTER.anchor_size(room.left_center(), galley.size());
            ui.painter().galley(place.min, galley, soft(0.85));
        }
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A line's parts are its words, however its letters are timed.
    #[test]
    fn a_line_comes_by_its_words_in_any_script() {
        let timed = |text: &str, joined: bool| {
            // A moment for each letter, or for each run between spaces.
            let mut words: Vec<crate::lyrics::Word> = Vec::new();
            for (from, c) in text.char_indices().filter(|(_, c)| *c != ' ') {
                let to = from + c.len_utf8();
                match words.last_mut().filter(|word| joined && word.to == from) {
                    Some(word) => word.to = to,
                    None => {
                        let start = words.len() as f64;
                        let end = start + 1.0;
                        words.push(crate::lyrics::Word {
                            start,
                            end,
                            from,
                            to,
                        });
                    }
                }
            }
            let start = Some(0.0);
            let text = text.to_string();
            Line { start, text, words }
        };
        let words = |line: &Line| -> Vec<String> {
            parts(line).iter().map(|part| part.0.to_string()).collect()
        };
        let korean = timed("너와 나의 바다", false);
        assert_eq!(words(&korean), ["너와", "나의", "바다"]);
        // Each from its first letter's moment to its last one's.
        let moments: Vec<_> = parts(&korean).iter().map(|p| (p.1, p.2)).collect();
        assert_eq!(moments, [(0.0, 2.0), (2.0, 4.0), (4.0, 6.0)]);
        assert_eq!(words(&timed("Over the sea", true)), ["Over", "the", "sea"]);
        assert_eq!(words(&timed("海へ行こうよ", false)), ["海へ行こ", "うよ"]);
        let alone = timed("山の向こうへ歌おう", false);
        assert_eq!(words(&alone), ["山の向こ", "うへ歌おう"]);
        assert_eq!(words(&timed("海 baby", true)), ["海", "baby"]);
        for quiet in ["", " ", "\u{266a}", "\u{266a} \u{266b}"] {
            assert!(parts(&timed(quiet, true)).is_empty());
        }
    }
}
