//! Messages: the song as a chat. Every line is a message, most of them a
//! bubble, some a picture of the song's place, a voice message, a note gone
//! over with a marker, or words cut out and taped down. A word lands with
//! weight as it is sung, and some do what they say; then all of it rests.

use std::sync::Arc;

use egui::epaint::TextShape;
use egui::{Color32, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use super::ink::{Brush, Lab, chance, faint, light, smooth};
use super::place::Ground;
use super::song::{Land, Song, names_of, told};
use super::titles::Part;
use super::{Scene, emoji, parts, unspaced};
use crate::lyrics::Line;
use crate::motion::mix;
use crate::theme::{self, Letters};

/// What a word does as it is sung, by what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Shake,
    Jump,
    Fall,
    Rise,
    Run,
    Dance,
    Loud,
    Quiet,
    Burn,
    Break,
    Wave,
    Stop,
    Gone,
    Love,
    Turn,
}

impl Act {
    const ALL: [(Self, &str); 15] = [
        (
            Self::Shake,
            "shake shaking shiver tremble cold scared nervous crazy mad afraid thunder frio thand \
             震",
        ),
        (
            Self::Jump,
            "jump jumping bounce hop kick yeah yes hey boom beat drum salta 跳",
        ),
        (
            Self::Fall,
            "fall falling fell drop down drown rain tear cry crying cae lluvia baarish girte \
             落 涙 雨",
        ),
        (
            Self::Rise,
            "rise rising up high higher fly flying sky over above climb float heaven vuela subir \
             udd aasman 飛 空 昇",
        ),
        (
            Self::Run,
            "run running ran go going drive driving fast chase race rush corre bhaag 走",
        ),
        (
            Self::Dance,
            "dance dancing swing sway party move groove baila bailar naach nacho 踊 舞",
        ),
        (
            Self::Loud,
            "loud louder scream shout big all everything never forever thunder grita zor 叫",
        ),
        (
            Self::Quiet,
            "quiet whisper hush small little soft softly alone silence secret poco akela 静",
        ),
        (
            Self::Burn,
            "burn burning fire flame hot light lights shine shining glow gold star stars sun neon \
             spark bright fuego aag roshni 燃 火 光 星 輝",
        ),
        (
            Self::Break,
            "break breaking broke broken crash crack shatter hurt apart torn rota toota 壊",
        ),
        (
            Self::Wave,
            "wave waves sea ocean water river wind flow swim tide ola mar samundar lehrein 波 海 \
             風",
        ),
        (
            Self::Stop,
            "stop stay wait hold still freeze enough para ruk ruko 止",
        ),
        (
            Self::Gone,
            "gone goodbye bye lost leave leaving left disappear vanish ghost forget fade adios \
             alvida 消",
        ),
        (
            Self::Love,
            "love loved loving lover heart kiss baby darling amor corazon dil pyaar ishq 愛 恋",
        ),
        (
            Self::Turn,
            "turn turned turning around spin round roll twist gira ghoom 回",
        ),
    ];

    /// By the word itself; of a script without spaces, by a letter in it.
    fn of(word: &str) -> Option<Self> {
        let small = word.to_lowercase();
        let bare = small.trim_matches(|c: char| !c.is_alphanumeric());
        let says = |name: &str| {
            if name.chars().all(|c| c < '\u{2e80}') {
                name == bare
            } else {
                small.contains(name)
            }
        };
        let found = |(_, names): &&(Self, &str)| names.split_whitespace().any(says);
        Self::ALL.iter().find(found).map(|act| act.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The song itself, shared at the start.
    Shared,
    Bubble,
    Picture,
    /// A voice message: a line's, or of a rest without words.
    Voice,
    Scraps,
    Paper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum React {
    Heart,
    Strong,
    What,
}

struct Word {
    text: String,
    start: f64,
    end: f64,
    /// When the next one lands, and this one is let down.
    next: f64,
    /// Where its letters begin, on their line, from the message's corner.
    at: Vec2,
    wide: f32,
    act: Option<Act>,
    strong: bool,
    /// The letter drawn out as long as it is held, and how often at most.
    held: Option<(usize, usize)>,
    letters: Letters,
    /// The emoji it is sent as.
    emoji: Option<usize>,
    key: u64,
}

struct Item {
    kind: Kind,
    mine: bool,
    /// The last of those one side sends together: it has the tail.
    last: bool,
    start: f64,
    end: f64,
    size: Vec2,
    words: Vec<Word>,
    react: Option<React>,
    key: u64,
}

/// The whole song's messages, made once for a song and a size.
pub struct Chat {
    items: Vec<Item>,
    photo: Option<Ground>,
    photo_size: Vec2,
    names: [String; 2],
    /// The letters' size.
    s: f32,
    /// How often the song has had each emoji, and their pictures.
    used: Vec<(usize, u32)>,
    emoji: Option<emoji::Sheet>,
}

/// An emoji's size, in the letters'.
const EMOJI: f32 = 1.24;

/// A spring let go at 0: where it is on its way to 1.
fn spring(t: f64, response: f32, damping: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let pace = std::f32::consts::TAU / response;
    let swing = pace * (1.0 - damping * damping).sqrt();
    let t = t as f32;
    let left = (-damping * pace * t).exp();
    1.0 - left * ((swing * t).cos() + damping * pace / swing * (swing * t).sin())
}

fn size_of(area: Rect) -> f32 {
    (area.height() * 0.046).min(area.width() * 0.030).max(15.0)
}

fn wide_of(p: &Painter, font: &FontId, text: &str) -> f32 {
    p.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
}

/// The vowel a singer holds: the last one that is heard.
fn held_letter(word: &str) -> Option<usize> {
    let bare = word.trim_end_matches(|c: char| !c.is_alphabetic());
    let silent = bare.len() > 3 && bare.ends_with('e');
    let bare = if silent {
        &bare[..bare.len() - 1]
    } else {
        bare
    };
    let vowel = |c: char| "aeiouAEIOUáéíóúàèìòùäöüâêîôû".contains(c);
    bare.char_indices()
        .rev()
        .find(|(_, c)| vowel(*c))
        .map(|at| at.0)
}

impl Chat {
    pub fn new(
        scene: &Scene<'_>,
        lines: &[Line],
        // Whether the words' times are the singer's own.
        timed: bool,
    ) -> Self {
        let Scene {
            painter,
            area,
            song,
            ..
        } = *scene;
        let s = size_of(area);
        let mut chat = Self {
            items: Vec::new(),
            photo: None,
            photo_size: vec2(s * 13.2, s * 6.6),
            names: [scene.title.to_string(), scene.artists.to_string()],
            s,
            used: Vec::new(),
            emoji: None,
        };
        chat.items.push(Item {
            kind: Kind::Shared,
            mine: true,
            last: true,
            start: 0.0,
            end: 0.0,
            size: vec2(s * 13.0, s * 4.4),
            words: Vec::new(),
            react: None,
            key: song.seed,
        });
        let land = song.place.map(|place| place.0);
        let sung: Vec<(usize, Vec<Part<'_>>)> = lines
            .iter()
            .enumerate()
            .map(|(n, line)| (n, parts(line)))
            .filter(|(_, parts)| !parts.is_empty())
            .collect();
        let often = |text: &str| lines.iter().filter(|l| l.text.trim() == text).count();
        let (mut mine, mut together, mut plain, mut before) = (true, 0, 0, 0.0);
        for (i, (n, words)) in sung.iter().enumerate() {
            let line = &lines[*n];
            let text = line.text.trim();
            let key = song.seed.wrapping_add(*n as u64 * 64 + 40_000);
            let (start, end) = (words[0].1, words[words.len() - 1].2);
            let rest = start - before;
            // Another speaks after a breath, or once one has said enough.
            if i == 0 || rest > 0.9 || together >= 2 + usize::from(chance(key) < 0.4) {
                mine = !mine;
                together = 0;
                if let Some(item) = chat.items.last_mut() {
                    item.last = true;
                }
            } else if let Some(item) = chat.items.last_mut() {
                item.last = false;
            }
            together += 1;
            // A rest without words is a voice message.
            if i > 0 && rest > 7.0 {
                chat.items.push(Item {
                    kind: Kind::Voice,
                    mine: !mine,
                    last: true,
                    start: before + 0.9,
                    end: start - 1.9,
                    size: vec2(s * 13.2, s * 2.5),
                    words: Vec::new(),
                    react: None,
                    key,
                });
                plain = 0;
            }
            let small = text.to_lowercase();
            let says = |list: &str| told(&small, list) > 0;
            let few = words.len() <= 7 && text.chars().count() <= 40;
            let first = !lines[..*n].iter().any(|l| l.text.trim() == text);
            let kind = if chat.photo.is_none() && land.is_some_and(|land| says(names_of(land))) {
                Kind::Picture
            } else if few && words.len() <= 3 && text.ends_with('!') {
                // (A shout is always one.)
                Kind::Scraps
            } else if plain < 2 {
                Kind::Bubble
            } else if few
                && (text.ends_with('!') || often(text) > 1 && (first || chance(key + 1) < 0.5))
            {
                Kind::Scraps
            } else if says(VOICES) {
                Kind::Voice
            } else if says(NOTES) || chance(key + 2) < 0.16 {
                Kind::Paper
            } else {
                Kind::Bubble
            };
            // (Emoji keep the same distance as every other kind of message.)
            let emoji = kind == Kind::Bubble && plain >= 2;
            plain = if kind == Kind::Bubble { plain + 1 } else { 0 };
            if kind == Kind::Picture {
                let place = Rect::from_min_size(Pos2::ZERO, chat.photo_size);
                chat.photo = Some(Ground::new(song, place, scene.marks));
            }
            let item = chat.item(painter, kind, mine, words, timed, emoji, key, (start, end));
            if item.words.iter().any(|word| word.emoji.is_some()) {
                plain = 0;
            }
            chat.items.push(item);
            before = end;
        }
        let used = chat.used.iter().map(|used| used.0).collect();
        chat.emoji = emoji::Sheet::new(painter.ctx(), used);
        chat
    }

    /// Whether an emoji is sent for its word: now and then, and seldom the
    /// same one over and over.
    fn sends(&mut self, emoji: usize, key: u64) -> bool {
        let known = self.used.iter().position(|used| used.0 == emoji);
        let times = known.map_or(0, |at| self.used[at].1);
        if chance(key) >= 0.60 / (1.0 + times as f32) {
            return false;
        }
        match known {
            Some(at) => self.used[at].1 += 1,
            None => self.used.push((emoji, 1)),
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        &mut self,
        p: &Painter,
        kind: Kind,
        mine: bool,
        words: &[Part<'_>],
        timed: bool,
        // Whether a word may be an emoji.
        emoji: bool,
        key: u64,
        (start, end): (f64, f64),
    ) -> Item {
        let s = self.s;
        let joined = words.iter().all(|word| unspaced(word.0));
        let latin = words.iter().all(|w| {
            w.0.chars().all(|c| {
                c < '\u{250}'
                    || "\u{2019}\u{2018}\u{201c}\u{201d}\u{2026}\u{2014}\u{2013}".contains(c)
            })
        });
        let average = (end - start) / words.len() as f64;
        let (size, room, row) = match kind {
            Kind::Scraps => (s * 1.55, s * 19.0, s * 2.25),
            Kind::Paper => (s * 1.22, s * 16.0, s * 1.75),
            Kind::Picture | Kind::Voice => (s, self.photo_size.x - s * 1.7, s * 1.34),
            _ => (s, s * 16.0, s * 1.34),
        };
        let pad = match kind {
            Kind::Paper => vec2(s * 1.1, s * 0.85),
            Kind::Scraps => vec2(s * 0.3, s * 0.3),
            _ => vec2(s * 0.85, s * 0.55),
        };
        let mut placed: Vec<Word> = Vec::with_capacity(words.len());
        // The one emoji it has: said twice, a word is the same both times.
        let mut sent: Option<usize> = None;
        let mut asked: Vec<usize> = Vec::new();
        let (mut x, mut y, mut widest) = (0.0f32, 0.0f32, 0.0f32);
        for (n, (text, from, to)) in words.iter().enumerate() {
            let own = key.wrapping_add(n as u64 * 7 + 11);
            let letters = match kind {
                Kind::Scraps if latin => CUT[(chance(own) * 8.99) as usize],
                Kind::Paper if latin => Letters::Fashion,
                _ => Letters::Plain,
            };
            let font = word_font(kind, letters, size);
            let long = to - from;
            let strong = text.ends_with('!') || timed && long > 0.45 && long > average * 1.6;
            let held =
                (timed && latin && kind == Kind::Bubble && long > 0.62 && long > average * 1.4)
                    .then(|| held_letter(text))
                    .flatten()
                    .map(|at| (at, ((long / 0.17) as usize).clamp(2, 6)));
            let named = emoji::of(text).filter(|_| emoji);
            if let Some(named) = named
                && sent.is_none()
                && !asked.contains(&named)
            {
                asked.push(named);
                sent = self.sends(named, own + 3).then_some(named);
            }
            let emoji = named.filter(|_| named == sent);
            let held = held.filter(|_| emoji.is_none());
            let mut wide = match emoji {
                Some(_) => size * EMOJI,
                None => wide_of(p, &font, text),
            };
            if let Some((at, often)) = held {
                let letter = &text[at..at + text[at..].chars().next().map_or(0, char::len_utf8)];
                wide += wide_of(p, &font, letter) * often as f32;
            }
            if kind == Kind::Scraps {
                wide += s * 0.62;
            }
            let space = match kind {
                Kind::Scraps => -s * 0.10,
                _ if joined => 0.0,
                _ => size * 0.27,
            };
            if x > 0.0 && x + wide > room {
                (x, y) = (0.0, y + row);
            }
            placed.push(Word {
                text: text.to_string(),
                start: *from,
                end: *to,
                next: words.get(n + 1).map_or(f64::MAX, |next| next.1),
                at: pad + vec2(x, y + size * 0.92),
                wide,
                act: Act::of(text).filter(|_| matches!(kind, Kind::Bubble | Kind::Picture)),
                strong,
                held,
                letters,
                emoji,
                key: own,
            });
            // (Room for one that swells, where nothing follows it.)
            let act = placed[n].act;
            let swell = if strong || act == Some(Act::Loud) {
                0.46
            } else {
                0.13
            };
            widest = widest.max(x + wide + wide.min(s * 6.0) * swell - s * 0.42);
            x += wide + space;
            widest = widest.max(x - space);
        }
        let mut size = vec2(widest, y + row) + 2.0 * pad - vec2(0.0, row - size * 1.18);
        if kind == Kind::Picture {
            let down = self.photo_size.y + s * 0.10;
            placed.iter_mut().for_each(|word| word.at.y += down);
            size = vec2(self.photo_size.x, size.y + down + s * 0.95);
        }
        if kind == Kind::Voice {
            placed.iter_mut().for_each(|word| word.at.y += s * 1.75);
            size = vec2(self.photo_size.x, size.y + s * 1.75);
        }
        // Not on every one: a chat where all is liked is none.
        let any = |act: Act| placed.iter().any(|word| word.act == Some(act));
        let react = if chance(key + 5) > 0.72 || kind == Kind::Scraps {
            None
        } else if any(Act::Love) {
            Some(React::Heart)
        } else if words[words.len() - 1].0.ends_with('?') {
            Some(React::What)
        } else if any(Act::Loud) || placed.iter().any(|word| word.text.ends_with('!')) {
            Some(React::Strong)
        } else {
            None
        };
        Item {
            kind,
            mine,
            last: true,
            start,
            end,
            size,
            words: placed,
            react,
            key,
        }
    }
}

/// The fonts scraps are cut from.
const CUT: [Letters; 9] = [
    Letters::Fashion,
    Letters::Loud,
    Letters::Soft,
    Letters::Fat,
    Letters::Tall,
    Letters::Groovy,
    Letters::Sign,
    Letters::Round,
    Letters::Retro,
];

const VOICES: &str = "sing singing sang song voice call calling phone hear listen radio music hum \
                      whisper talk talking say canta voz gaana awaaz 歌 声 聞";
const NOTES: &str = "remember letter write writing wrote word words read page book story name \
                     promise truth lie lies dream memory carta nombre naam yaad khat 名前 手紙";

fn word_font(kind: Kind, letters: Letters, size: f32) -> FontId {
    match kind {
        Kind::Bubble | Kind::Voice | Kind::Shared => theme::medium(size),
        Kind::Picture => theme::bold(size),
        Kind::Scraps => letters.font(size * letters.size()),
        Kind::Paper => letters.font(size),
    }
}

/// How a message is turned and swelled about its corner.
#[derive(Clone, Copy)]
struct Turn {
    from: Pos2,
    /// Where its own corner is.
    at: Pos2,
    angle: f32,
    scale: f32,
}

impl Turn {
    fn spot(&self, at: Vec2) -> Pos2 {
        let off = (self.at + at - self.from) * self.scale;
        let (sin, cos) = self.angle.sin_cos();
        self.from + vec2(off.x * cos - off.y * sin, off.x * sin + off.y * cos)
    }
}

/// How letters are put: about a spot of theirs (how far along, and how high
/// over the line they stand on, in their size).
#[derive(Clone, Copy)]
struct Put {
    by: Vec2,
    at: Vec2,
    scale: f32,
    angle: f32,
    shown: f32,
}

fn write(p: &Painter, galley: &Arc<Galley>, size: f32, color: Color32, put: Put, turn: &Turn) {
    if put.shown <= 0.003 || put.scale <= 0.01 {
        return;
    }
    let base = galley.rows[0].row.glyphs.first().map_or(0.0, |g| g.pos.y);
    let own = vec2(galley.size().x * put.by.x, base - put.by.y * size);
    let (scale, angle) = (put.scale * turn.scale, put.angle + turn.angle);
    let mut shape = TextShape::new(Pos2::ZERO, Arc::clone(galley), color)
        .with_override_text_color(color)
        .with_opacity_factor(put.shown.min(1.0));
    shape.transform(egui::emath::TSTransform::from_scaling(scale));
    let (sin, cos) = angle.sin_cos();
    let own = own * scale;
    let own = vec2(own.x * cos - own.y * sin, own.x * sin + own.y * cos);
    shape.pos = turn.spot(put.at) - own;
    p.add(shape.with_angle(angle));
}

/// A message's shape: a block with round corners, and a tail at its foot.
fn outline(size: Vec2, round: f32, tail: Option<bool>, grown: f32) -> Vec<Vec2> {
    let r = (round + grown).min((size.y / 2.0 + grown).max(1.0));
    let (lo, hi) = (Vec2::splat(-grown), size + Vec2::splat(grown));
    let corners = [
        (vec2(hi.x - r, lo.y + r), -0.25),
        (vec2(hi.x - r, hi.y - r), 0.0),
        (vec2(lo.x + r, hi.y - r), 0.25),
        (vec2(lo.x + r, lo.y + r), 0.5),
    ];
    let mut points = Vec::with_capacity(44);
    for (corner, (centre, from)) in corners.into_iter().enumerate() {
        // The tail: a small curl past the corner on the sender's side.
        let mine = corner == 1 && tail == Some(true);
        if mine || corner == 2 && tail == Some(false) {
            let way = if mine { 1.0 } else { -1.0 };
            let side = if mine { hi.x } else { lo.x };
            let at = |x: f32, y: f32| vec2(side + way * x * r, hi.y + y * r);
            let mut curl = vec![
                at(0.0, -1.0),
                at(0.0, -0.55),
                at(0.05, -0.32),
                at(0.17, -0.13),
                at(0.42, 0.03),
                at(0.08, 0.035),
                // (No notch where it meets the foot: the middle sees all of it.)
                at(-0.45, 0.0),
            ];
            if !mine {
                curl.reverse();
            }
            points.extend(curl);
            continue;
        }
        for step in 0..=9 {
            let turn = (from + step as f32 / 9.0 * 0.25) * std::f32::consts::TAU;
            points.push(centre + Vec2::angled(turn) * r);
        }
    }
    points
}

/// Fills a shape every corner of which its middle sees, its edge soft.
fn fill(brush: &mut Brush, points: &[Vec2], middle: Vec2, turn: &Turn, color: Color32) {
    let centre = brush.point(turn.spot(middle), color);
    let first = centre + 1;
    for at in points {
        let at = turn.spot(*at);
        let out = (at - turn.spot(middle)).normalized() * 0.9;
        brush.point(at, color);
        brush.point(at + out, Color32::TRANSPARENT);
    }
    let count = points.len() as u32;
    for n in 0..count {
        let (at, next) = (first + n * 2, first + (n + 1) % count * 2);
        brush.0.add_triangle(centre, at, next);
        brush.0.add_triangle(at, at + 1, next + 1);
        brush.0.add_triangle(at, next + 1, next);
    }
}

fn mine_colour(song: &Song) -> Lab {
    song.palette.accent.tone(0.56, 0.12, 0.20)
}
const THEIRS: Color32 = Color32::from_rgb(44, 44, 49);

pub fn show(scene: &Scene<'_>, chat: &Chat) {
    let Scene {
        painter: p,
        area,
        at,
        ..
    } = *scene;
    let s = chat.s;
    let column = Rect::from_center_size(
        area.center(),
        vec2((s * 27.0).min(area.width() * 0.90), area.height()),
    );
    let newest = chat.items.iter().rposition(|item| item.start - 0.12 <= at);
    let Some(newest) = newest else { return };
    // In a long rest the chat steps back.
    let rest = at - chat.items[newest].end.max(chat.items[newest].start);
    let next = chat.items.get(newest + 1).map(|item| item.start - at);
    let far = smooth(5.0, 7.0, rest as f32) * smooth(0.6, 2.0, next.unwrap_or(9.0) as f32);
    let awake = 1.0 - 0.45 * far;
    let mut foot = area.bottom() - area.height() * 0.13;
    // Someone types, when the next one takes its time.
    if let Some(next) = chat.items.get(newest + 1) {
        let before = &chat.items[newest];
        let quiet = next.start - before.end.max(before.start);
        let from = next.start - (quiet - 0.35).min(1.7);
        if quiet > 1.1 && at > from && !matches!(next.kind, Kind::Voice if next.words.is_empty()) {
            let come = spring(at - from, 0.42, 0.72);
            let size = vec2(s * 3.1, s * 1.75);
            foot -= (size.y + s * 0.42) * come;
            let left = if next.mine {
                column.right() - size.x
            } else {
                column.left()
            };
            typing(scene, pos2(left, foot), size, next.mine, come, at - from);
        }
    }
    let mut seen: Vec<(&Item, Pos2, f32, f32)> = Vec::new();
    for (n, item) in chat.items[..=newest].iter().enumerate().rev() {
        let come = spring(at - item.start + 0.12, 0.46, 0.74);
        let after = chat.items.get(n + 1);
        let gap = if after.is_some_and(|after| after.mine == item.mine) {
            s * 0.22
        } else {
            s * 0.62
        };
        let label = if n == newest && item.mine && !item.words.is_empty() {
            s * 0.75 * smooth(0.3, 0.7, (at - item.end) as f32)
        } else {
            0.0
        };
        let top = foot - (item.size.y + gap + label) * come;
        if top + item.size.y < area.top() - s {
            break;
        }
        let left = if item.mine {
            column.right() - item.size.x
        } else {
            column.left()
        };
        let middle = top + item.size.y / 2.0;
        let clear = smooth(
            area.top() - item.size.y * 0.2,
            area.top() + area.height() * 0.24,
            middle,
        );
        let shown = clear * awake * smooth(0.0, 0.10, (at - item.start + 0.12) as f32);
        if shown > 0.004 {
            seen.push((item, pos2(left, top), shown, label));
        }
        foot = top;
    }
    for (item, corner, shown, label) in seen.into_iter().rev() {
        message(scene, chat, item, corner, shown);
        if label > 1.0 {
            let typed = next.is_some_and(|next| next < 1.2);
            let text = if typed { "Read" } else { "Delivered" };
            let galley = p.layout_no_wrap(text.into(), theme::medium(s * 0.52), Color32::WHITE);
            let left = column.right() - galley.size().x - s * 0.2;
            let place = pos2(left, corner.y + item.size.y + s * 0.18);
            p.galley(place, galley, Color32::from_white_alpha(105));
        }
    }
}

fn typing(scene: &Scene<'_>, at: Pos2, size: Vec2, mine: bool, come: f32, age: f64) {
    let s = size.y / 1.75;
    let corner = at + vec2(if mine { size.x } else { 0.0 }, size.y);
    let turn = Turn {
        from: corner,
        at,
        angle: 0.0,
        scale: mix(0.4, 1.0, come),
    };
    let color = if mine {
        mine_colour(scene.song).rgb()
    } else {
        THEIRS
    };
    let mut brush = Brush::new(scene.marks);
    let points = outline(size, s * 0.86, Some(mine), 0.0);
    fill(&mut brush, &points, size / 2.0, &turn, color);
    for dot in 0..3 {
        // One after another, up and down again.
        let turn_of = (age as f32 * 1.25 - dot as f32 * 0.16).rem_euclid(1.0);
        let up = (std::f32::consts::PI * (turn_of / 0.45).min(1.0)).sin();
        let place = vec2(size.x / 2.0 + (dot as f32 - 1.0) * s * 0.62, size.y / 2.0);
        let place = turn.spot(place - vec2(0.0, up * s * 0.20));
        brush.disc(
            place,
            s * 0.19 * turn.scale,
            Color32::from_white_alpha((mix(0.42, 0.95, up) * 255.0) as u8),
        );
    }
    brush.paint(scene.painter);
}

fn message(scene: &Scene<'_>, chat: &Chat, item: &Item, corner: Pos2, shown: f32) {
    let Scene {
        painter: p,
        song,
        at,
        marks,
        ..
    } = *scene;
    let s = chat.s;
    let size = item.size;
    let age = at - item.start + 0.12;
    let side = if item.mine { 1.0 } else { -1.0 };
    let from = corner + vec2(if item.mine { size.x } else { 0.0 }, size.y);
    let quiet = matches!(item.kind, Kind::Picture | Kind::Shared);
    // It swings in about its tail, and each word knocks it a little.
    let mut angle = 0.0;
    if !quiet {
        let t = age as f32;
        angle += side * 0.085 * (-5.2 * t).exp() * (8.5 * t).cos();
        for word in &item.words {
            let t = (at - word.start) as f32;
            if (0.0..0.7).contains(&t) {
                let hard = if word.strong || word.act == Some(Act::Stop) {
                    0.016
                } else {
                    0.0065
                };
                let way = if chance(word.key + 3) < 0.5 {
                    1.0
                } else {
                    -1.0
                };
                angle += way * hard * (-7.0 * t).exp() * (17.0 * t).sin();
            }
        }
    }
    if item.kind == Kind::Paper {
        angle += 0.030 * (chance(item.key + 9) - 0.5) * 2.0;
    }
    let turn = Turn {
        from,
        at: corner,
        angle,
        scale: mix(0.62, 1.0, spring(age, 0.40, 0.66)),
    };
    let own = if item.mine {
        mine_colour(song).rgb()
    } else {
        THEIRS
    };
    let round = s * 0.86;
    let mut brush = Brush::new(marks);
    match item.kind {
        Kind::Scraps => {}
        Kind::Paper => paper(scene, item, s, &turn, shown),
        _ => {
            let points = outline(size, round, item.last.then_some(item.mine), 0.0);
            fill(&mut brush, &points, size / 2.0, &turn, faint(own, shown));
        }
    }
    brush.paint(p);
    // A ring goes out from it as it comes, and at each strong word.
    if !matches!(item.kind, Kind::Scraps | Kind::Paper) {
        let hard = item
            .words
            .iter()
            .filter(|word| word.strong || matches!(word.act, Some(Act::Loud | Act::Stop)));
        let rings = hard.map(|word| (at - word.start - 0.04, 0.85));
        for (t, strong) in rings.chain([(age, 0.40)]) {
            let t = t as f32 / 0.62;
            if (0.0..1.0).contains(&t) {
                let out = s * (0.12 + 0.62 * (1.0 - (1.0 - t).powi(3)));
                let points = outline(size, round, None, out);
                let points = points.into_iter().map(|at| turn.spot(at)).collect();
                let color = Lab::of(own).to(Lab::WHITE, 0.45).rgb();
                let color = faint(color, strong * (1.0 - t).powf(1.4) * shown);
                p.add(Shape::closed_line(points, Stroke::new(s * 0.055, color)));
            }
        }
    }
    match item.kind {
        Kind::Shared => shared(scene, chat, &turn, shown),
        Kind::Picture => picture(scene, chat, item, &turn, shown),
        Kind::Voice => voice(scene, chat, item, &turn, shown),
        _ => {}
    }
    match item.kind {
        Kind::Scraps => scraps(scene, item, s, &turn, shown),
        Kind::Paper => {
            // (Over the marker, under the pen.)
            for word in &item.words {
                let font = word_font(item.kind, word.letters, s * 1.22);
                let galley = p.layout_no_wrap(word.text.clone(), font, Color32::WHITE);
                let sung = smooth(0.0, 0.25, (at - word.start) as f32);
                let ink = Color32::from_rgb(38, 34, 40);
                let put = Put {
                    by: Vec2::ZERO,
                    at: word.at,
                    scale: 1.0,
                    angle: 0.0,
                    shown: mix(0.30, 1.0, sung) * shown,
                };
                write(p, &galley, s * 1.22, ink, put, &turn);
            }
        }
        _ => {
            let mut before: Option<&Word> = None;
            for word in &item.words {
                let near = before.filter(|before| before.at.y == word.at.y);
                let push = near.map_or(0.0, |one| {
                    one.wide * (lift(one) * held_up(one, at)).max(0.0)
                });
                land(scene, chat, item, word, push, &turn, shown);
                before = Some(word);
            }
        }
    }
    if let Some(react) = item.react {
        reaction(scene, item, react, s, &turn, shown);
    }
}

/// How far a word is held up while it is sung, let down as the next lands.
fn held_up(word: &Word, at: f64) -> f32 {
    let over = (word.next.min(word.end + 0.15) - 0.06).max(word.start + 0.12);
    let come = smooth(0.02, 0.14, (at - word.start + 0.05) as f32);
    come * (1.0 - smooth(0.0, 0.22, (at - over) as f32))
}

/// How much larger it is then.
fn lift(word: &Word) -> f32 {
    match word.act {
        Some(Act::Loud) => 0.46,
        Some(Act::Quiet) => -0.16,
        _ if word.strong => 0.36,
        _ => 0.13,
    }
}

/// A word as it lands: up from under its line, a little too large, and then
/// at rest. Some do what they say.
fn land(
    scene: &Scene<'_>,
    chat: &Chat,
    item: &Item,
    word: &Word,
    // How far the one before it, still large, moves it along.
    push: f32,
    turn: &Turn,
    shown: f32,
) {
    let Scene {
        painter: p,
        song,
        at,
        ..
    } = *scene;
    let s = chat.s;
    let voice = item.kind == Kind::Voice;
    let age = at - word.start + 0.05;
    let font = word_font(item.kind, word.letters, s);
    let galley = p.layout_no_wrap(word.text.clone(), font.clone(), Color32::WHITE);
    let ink = Color32::WHITE;
    if voice {
        // (A transcript: it only lights.)
        let sung = smooth(0.0, 0.2, age as f32);
        let put = Put {
            by: Vec2::ZERO,
            at: word.at,
            scale: 1.0,
            angle: 0.0,
            shown: mix(0.30, 0.95, sung) * shown,
        };
        return write(p, &galley, s, ink, put, turn);
    }
    if age <= 0.0 {
        return;
    }
    let act = word.act;
    let t = age as f32;
    let come = spring(age, if act == Some(Act::Stop) { 0.16 } else { 0.34 }, 0.60);
    let held = held_up(word, at);
    let sung = 1.0 - smooth(0.0, 0.5, (at - word.end.max(word.start + 0.35)) as f32);
    let lift = lift(word);
    let mut put = Put {
        by: Vec2::ZERO,
        at: word.at + vec2(push, s * (0.72 * (1.0 - come) - 0.07 * held)),
        scale: mix(0.50, 1.0, come) * (1.0 + lift * held),
        angle: 0.0,
        shown: shown * smooth(0.0, 0.08, t),
    };
    // (It keeps inside its message.)
    let spare = item.size.x - s * 0.42 - word.at.x;
    let wide = word.emoji.map_or(galley.size().x, |_| word.wide);
    put.at.x -= (wide * put.scale - spare).max(0.0);
    let hot = song
        .palette
        .accent
        .tone(0.88, 0.09, 0.16)
        .to(Lab::WHITE, 0.15);
    match act {
        Some(Act::Shake) => {
            put.at.x += s * 0.075 * (t * 62.0).sin() * (-2.6 * t).exp();
            put.angle = 0.05 * (t * 47.0).sin() * (-2.6 * t).exp();
        }
        Some(Act::Jump) => {
            let hop = (t - 0.12).max(0.0);
            put.at.y -= s * 0.42 * (hop * 10.5).sin().abs() * (-3.2 * hop).exp();
        }
        Some(Act::Run) => {
            // In from behind, leaning, its last places still seen.
            let run = 1.0 - (1.0 - (t / 0.34).min(1.0)).powi(3);
            put.at = word.at - vec2(s * 0.85 * (1.0 - run), 0.0);
            put.angle = -0.10 * (1.0 - smooth(0.2, 0.5, t));
            put.scale = 1.0 + 0.10 * held;
            for back in 1..4 {
                let mut trail = put;
                trail.at.x -= s * 0.22 * back as f32 * (1.0 - smooth(0.12, 0.42, t));
                trail.shown *= 0.20 / back as f32 * (1.0 - smooth(0.2, 0.45, t));
                write(p, &galley, s, ink, trail, turn);
            }
        }
        Some(Act::Stop) => {
            put.at = word.at;
            put.scale = mix(1.85, 1.0, 1.0 - (1.0 - (t / 0.13).min(1.0)).powi(2));
            put.shown = shown * smooth(0.0, 0.10, t);
        }
        Some(Act::Love) => {
            // Two beats of a heart.
            let beat = |from: f32| (-((t - from) / 0.055).powi(2)).exp();
            put.scale *= 1.0 + 0.17 * beat(0.34) + 0.11 * beat(0.52);
        }
        _ => {}
    }
    if let Some((emoji, sheet)) = word.emoji.zip(chat.emoji.as_ref()) {
        // It rocks as it lands, and a dancer goes on.
        let way = if chance(word.key + 4) < 0.5 {
            1.0
        } else {
            -1.0
        };
        let mut angle = put.angle + way * 0.42 * (-4.6 * t).exp() * (13.0 * t).cos();
        if act == Some(Act::Dance) {
            angle += 0.20 * (t * 9.4).sin() * sung;
        }
        let middle = vec2(word.wide / 2.0, -0.35 * s) * put.scale;
        let side = s * EMOJI * put.scale * turn.scale;
        let place = turn.spot(put.at + middle);
        return sheet.paint(p, emoji, place, side, angle + turn.angle, put.shown);
    }
    let letters = matches!(
        act,
        Some(
            Act::Fall
                | Act::Rise
                | Act::Dance
                | Act::Burn
                | Act::Break
                | Act::Wave
                | Act::Gone
                | Act::Turn
        )
    );
    let glyphs = &galley.rows[0].row.glyphs;
    if letters && glyphs.len() > 1 && glyphs.iter().all(|glyph| glyph.chr < '\u{250}') {
        let count = glyphs.len() as f32;
        for (n, glyph) in glyphs.iter().enumerate() {
            let (i, x) = (n as f32, n as f32 / (count - 1.0));
            let late = t - 0.045 * i;
            let odd = if n % 2 == 0 { 1.0 } else { -1.0 };
            let own = chance(word.key + n as u64 * 5) - 0.5;
            let one = p.layout_no_wrap(glyph.chr.to_string(), font.clone(), Color32::WHITE);
            let spot = vec2(glyph.pos.x + one.size().x / 2.0, -0.34 * s) * put.scale;
            let mut letter = Put {
                by: vec2(0.5, 0.34),
                at: put.at + spot,
                ..put
            };
            let mut color = ink;
            match act {
                Some(Act::Fall) => {
                    // Down from over its line, one after another.
                    let down = spring(f64::from(late), 0.42, 0.52);
                    letter.at = word.at + spot / put.scale - vec2(0.0, s * 1.15 * (1.0 - down));
                    letter.angle = own * 1.3 * (1.0 - down);
                    letter.scale = 1.0;
                    letter.shown = shown * smooth(0.0, 0.07, late);
                }
                Some(Act::Rise) => {
                    let up = spring(f64::from(late), 0.62, 0.70);
                    let float = 0.10 * (t * 3.4 - i * 0.6).sin() + 0.14;
                    letter.at = word.at
                        + spot / put.scale
                        + vec2(0.0, s * (0.95 * (1.0 - up) - float * sung));
                    letter.scale = 1.0;
                    letter.shown = shown * smooth(0.0, 0.16, late);
                }
                Some(Act::Dance) => {
                    letter.angle = odd * 0.24 * (t * 9.4).cos() * sung;
                    letter.at.y -= s * 0.09 * (t * 9.4 + i).sin().abs() * sung;
                }
                Some(Act::Wave) => letter.at.y -= s * 0.17 * (t * 7.6 - i * 0.95).sin() * sung,
                Some(Act::Turn) => {
                    // Each letter swings round into its place.
                    let round = spring(f64::from(t - 0.055 * i), 0.44, 0.58);
                    letter.angle = -1.9 * (1.0 - round);
                    letter.shown *= smooth(0.0, 0.10, t - 0.055 * i);
                }
                Some(Act::Burn) => {
                    // A glint goes through it, and it stays a little warm.
                    let glint = (-((t * 2.1 - x * 0.9 - 0.25) / 0.22).powi(2)).exp();
                    let warm = (0.55 * sung + 0.45 * glint).min(1.0);
                    color = Lab::WHITE.to(hot, warm.max(0.35)).rgb();
                    let mut brush = Brush::new(scene.marks);
                    let glow = light(hot.rgb(), 0.30 * (glint + 0.4 * sung) * letter.shown);
                    brush.glow(turn.spot(letter.at), s * 0.95, glow);
                    brush.paint(p);
                }
                Some(Act::Break) => {
                    // It cracks, and stays a little crooked.
                    let crack = spring(f64::from(t - 0.20), 0.22, 0.42);
                    let wide = mix(0.55, 1.0, sung);
                    letter.angle = own * 0.62 * crack * wide;
                    letter.at += vec2((x - 0.5) * 0.30, own * 0.34) * s * crack * wide;
                }
                Some(Act::Gone) => {
                    // Once sung it comes apart, and most of it goes.
                    let gone = 1.0 - sung;
                    letter.at += vec2((x - 0.3) * 0.28, -0.20 * (0.5 + own)) * s * gone;
                    letter.shown *= mix(1.0, 0.36, gone);
                }
                _ => {}
            }
            write(p, &one, s, color, letter, turn);
        }
        return;
    }
    // (Seen on its way up, as a quick thing is.)
    if t < 0.13 && !matches!(act, Some(Act::Run | Act::Stop)) {
        for ghost in 1..4 {
            let mut under = put;
            under.at.y += s * 0.12 * ghost as f32;
            under.shown *= 0.22;
            write(p, &galley, s, ink, under, turn);
        }
    }
    let Some((from, often)) = word.held.filter(|_| act.is_none()) else {
        return write(p, &galley, s, ink, put, turn);
    };
    // Its vowel drawn out for as long as it is held.
    let long = word.text[from..].chars().next().map_or(1, char::len_utf8);
    let (head, tail) = word.text.split_at(from + long);
    let vowel = &head[from..];
    let set = |text: &str| p.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let (head, vowel, tail) = (set(head), set(vowel), set(tail));
    let out = ((t - 0.20) / 0.17).clamp(0.0, often as f32);
    let warm = Lab::WHITE.to(hot, 0.75 * sung).rgb();
    write(p, &head, s, ink, put, turn);
    let mut x = head.size().x;
    for n in 0..often {
        let grown = smooth(0.0, 1.0, out - n as f32);
        let mut one = put;
        one.at.x += (x - vowel.size().x * 0.5 * (1.0 - grown)) * put.scale;
        one.shown *= grown;
        write(p, &vowel, s, warm, one, turn);
        x += vowel.size().x * grown;
    }
    put.at.x += x * put.scale;
    write(p, &tail, s, ink, put, turn);
}

/// The song itself: its cover, its name and who sings it.
fn shared(scene: &Scene<'_>, chat: &Chat, turn: &Turn, shown: f32) {
    let p = scene.painter;
    let s = chat.s;
    let side = s * 3.3;
    if let Some((texture, uv)) = scene.cover {
        let place = Rect::from_two_pos(
            turn.spot(Vec2::splat(s * 0.55)),
            turn.spot(Vec2::splat(s * 0.55 + side)),
        );
        let tint = Color32::from_white_alpha((255.0 * shown) as u8);
        let rect = egui::epaint::RectShape::filled(
            place,
            egui::CornerRadius::same((s * 0.45) as u8),
            tint,
        );
        p.add(rect.with_texture(texture, uv));
    }
    let wide = s * 13.0 - side - s * 1.9;
    for (n, (text, size, strong)) in [(&chat.names[0], 1.0, 1.0), (&chat.names[1], 0.72, 0.72)]
        .into_iter()
        .enumerate()
    {
        let font = if n == 0 {
            theme::bold(s * size)
        } else {
            theme::medium(s * size)
        };
        let mut job = egui::text::LayoutJob::single_section(
            text.clone(),
            egui::TextFormat::simple(font, Color32::WHITE),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(wide);
        let galley = p.layout_job(job);
        let at = vec2(side + s * 1.2, s * (2.05 + 1.12 * n as f32));
        let put = Put {
            by: Vec2::ZERO,
            at,
            scale: 1.0,
            angle: 0.0,
            shown: strong * shown,
        };
        write(p, &galley, s * size, Color32::WHITE, put, turn);
    }
}

/// A picture of the song's place, as it is at that moment.
fn picture(scene: &Scene<'_>, chat: &Chat, item: &Item, turn: &Turn, shown: f32) {
    let p = scene.painter;
    let s = chat.s;
    let Some(photo) = &chat.photo else { return };
    let rim = s * 0.24;
    let place = Rect::from_min_size(Pos2::ZERO, chat.photo_size);
    let (ctx, layer) = (p.ctx(), p.layer_id());
    let from = ctx.graphics_mut(|g| g.entry(layer).next_idx());
    let small = Scene {
        painter: &p.with_clip_rect(place),
        area: place,
        lines: &[],
        now: None,
        ..*scene
    };
    super::place::show(&small, photo, 1.0);
    // Its corners round, in the message's own colour.
    let own = if item.mine {
        mine_colour(scene.song).rgb()
    } else {
        THEIRS
    };
    let mut brush = Brush::new(scene.marks);
    let r = s * 0.62;
    for (corner, way) in [
        (place.left_top(), vec2(1.0, 1.0)),
        (place.right_top(), vec2(-1.0, 1.0)),
        (place.right_bottom(), vec2(-1.0, -1.0)),
        (place.left_bottom(), vec2(1.0, -1.0)),
    ] {
        let centre = corner + way * r;
        let tip = brush.point(corner - way, own);
        for step in 0..=8 {
            let turn = step as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
            let at = brush.point(centre - way * vec2(turn.cos(), turn.sin()) * r, own);
            if step > 0 {
                brush.0.add_triangle(tip, at - 1, at);
            }
        }
    }
    brush.paint(p);
    let scale = (chat.photo_size.x - 2.0 * rim) / chat.photo_size.x * turn.scale;
    let to = turn.spot(Vec2::splat(rim));
    let moved = egui::emath::TSTransform::new(to.to_vec2(), scale);
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let end = list.next_idx();
        list.transform_range(from, end, moved);
    });
    if shown < 0.99 {
        let place = moved.mul_rect(place).expand(1.0);
        p.rect_filled(place, 0.0, faint(own, 1.0 - shown));
    }
    // Where it is, under the words.
    let where_to = match scene.song.place.map(|place| place.0) {
        Some(Land::City) => "Downtown, late",
        Some(Land::Sea) => "By the water",
        Some(Land::Mountains) => "Up in the mountains",
        Some(Land::Dunes) => "Somewhere on the road",
        Some(Land::Forest) => "Out in the garden",
        _ => "Above the clouds",
    };
    let font = theme::medium(s * 0.66);
    let galley = p.layout_no_wrap(where_to.into(), font, Color32::WHITE);
    let foot = item.size.y - s * 0.62;
    let put = Put {
        by: Vec2::ZERO,
        at: vec2(s * 1.55, foot),
        scale: 1.0,
        angle: 0.0,
        shown: 0.55 * shown,
    };
    write(p, &galley, s * 0.66, Color32::WHITE, put, turn);
    let pin = turn.spot(vec2(s * 1.10, foot - s * 0.30));
    let mut brush = Brush::new(scene.marks);
    let grey = Color32::from_white_alpha((140.0 * shown) as u8);
    brush.disc(pin, s * 0.20, grey);
    brush.sparkle(pin + vec2(0.0, s * 0.14), s * 0.30, 0.0, grey, grey);
    brush.disc(pin, s * 0.075, own);
    brush.paint(p);
}

/// A voice message: its sound as bars, lit as far as it has come.
fn voice(scene: &Scene<'_>, chat: &Chat, item: &Item, turn: &Turn, shown: f32) {
    let Scene {
        painter: p,
        at,
        bass,
        ..
    } = *scene;
    let s = chat.s;
    const BARS: usize = 38;
    let long = (item.end - item.start).max(0.5);
    let through = (((at - item.start) / long) as f32).clamp(0.0, 1.0);
    let middle = s * 1.25;
    let mut brush = Brush::new(scene.marks);
    // Playing, or played.
    let button = turn.spot(vec2(s * 1.30, middle));
    let white = Color32::from_white_alpha((235.0 * shown) as u8);
    brush.disc(button, s * 0.66 * turn.scale, white);
    let own = if item.mine {
        mine_colour(scene.song).rgb()
    } else {
        THEIRS
    };
    let block = |brush: &mut Brush, corners: [Vec2; 4]| {
        let corners = corners.map(|at| turn.spot(vec2(s * 1.30, middle) + at * s));
        brush.quad(corners, [faint(own, shown); 4]);
    };
    if through < 1.0 {
        for x in [-0.17, 0.06] {
            block(
                &mut brush,
                [
                    vec2(x, -0.26),
                    vec2(x + 0.12, -0.26),
                    vec2(x + 0.12, 0.26),
                    vec2(x, 0.26),
                ],
            );
        }
    } else {
        block(
            &mut brush,
            [
                vec2(-0.16, -0.28),
                vec2(0.30, 0.0),
                vec2(0.30, 0.0),
                vec2(-0.16, 0.28),
            ],
        );
    }
    let (left, right) = (s * 2.45, item.size.x - s * 2.75);
    for bar in 0..BARS {
        let x = (bar as f32 + 0.5) / BARS as f32;
        let moment = item.start + long * f64::from(x);
        let rough = chance(item.key + bar as u64 * 3);
        let mut loud = 0.16 + 0.55 * rough * (0.5 + 0.5 * (x * 17.0).sin().abs());
        for word in &item.words {
            let since = (moment - word.start) as f32;
            if since >= 0.0 && moment < word.end + 0.2 {
                loud = loud.max((0.30 + 0.70 * (-4.0 * since).exp()) * mix(0.55, 1.0, rough));
            }
        }
        // (The ones just now go with the beat.)
        let near = (-((x - through) * 9.0).powi(2)).exp() * if through < 1.0 { 1.0 } else { 0.0 };
        let half = s * 0.62 * (loud * (1.0 - 0.3 * near) + 0.55 * near * bass).clamp(0.08, 1.0);
        let place = turn.spot(vec2(mix(left, right, x), middle));
        let played = smooth(x - 0.01, x + 0.02, through);
        let color = Color32::from_white_alpha((255.0 * mix(0.30, 0.96, played) * shown) as u8);
        let wide = (right - left) / BARS as f32 * 0.27;
        brush.ribbon(
            [
                (place - vec2(0.0, half), vec2(wide, 0.0), color),
                (place + vec2(0.0, half), vec2(wide, 0.0), color),
            ]
            .into_iter(),
        );
        brush.disc(place - vec2(0.0, half), wide, color);
        brush.disc(place + vec2(0.0, half), wide, color);
    }
    brush.paint(p);
    let left = ((1.0 - f64::from(through)) * long).ceil() as u64;
    let seconds = if through < 1.0 {
        left
    } else {
        long.round() as u64
    };
    let text = format!("{}:{:02}", seconds / 60, seconds % 60);
    let galley = p.layout_no_wrap(text, theme::medium(s * 0.66), Color32::WHITE);
    let put = Put {
        by: vec2(1.0, 0.34),
        at: vec2(item.size.x - s * 0.85, middle),
        scale: 1.0,
        angle: 0.0,
        shown: 0.75 * shown,
    };
    write(p, &galley, s * 0.66, Color32::WHITE, put, turn);
}

/// Words cut out of magazines, each slapped down as it is sung.
fn scraps(scene: &Scene<'_>, item: &Item, s: f32, turn: &Turn, shown: f32) {
    let Scene {
        painter: p,
        song,
        at,
        ..
    } = *scene;
    let still = Turn {
        angle: 0.0,
        scale: 1.0,
        ..*turn
    };
    let accent = song.palette.accent;
    // Paper and ink, never two alike side by side.
    let pairs: [(Color32, Color32); 6] = [
        (
            Color32::from_rgb(244, 240, 230),
            Color32::from_rgb(28, 26, 30),
        ),
        (accent.tone(0.62, 0.15, 0.22).rgb(), Color32::WHITE),
        (
            Color32::from_rgb(30, 29, 33),
            Color32::from_rgb(245, 242, 234),
        ),
        (
            Color32::from_rgb(214, 184, 140),
            Color32::from_rgb(48, 34, 24),
        ),
        (
            accent.tone(0.88, 0.09, 0.15).rgb(),
            Color32::from_rgb(30, 26, 34),
        ),
        (
            song.palette.second.tone(0.42, 0.09, 0.15).rgb(),
            Color32::WHITE,
        ),
    ];
    let first = (chance(item.key + 1) * 5.99) as usize;
    let size = s * 1.55;
    for (n, word) in item.words.iter().enumerate() {
        let t = (at - word.start + 0.05) as f32;
        if t <= 0.0 {
            continue;
        }
        let odd = |k: u64| chance(word.key + k) - 0.5;
        let fallen = 1.0 - (1.0 - (t / 0.15).min(1.0)).powi(2);
        let wobble = (-9.0 * (t - 0.15).max(0.0)).exp() * (26.0 * (t - 0.15).max(0.0)).sin();
        let lean = odd(1) * 0.21;
        let angle = lean + odd(2) * 0.9 * (1.0 - fallen) + 0.045 * wobble;
        let scale = mix(1.6, 1.0, fallen) - 0.05 * wobble;
        let middle = word.at + vec2(word.wide / 2.0, -size * 0.34 + odd(3) * s * 0.34);
        let own = Turn {
            from: still.spot(middle),
            at: still.at,
            angle,
            scale,
        };
        let half = vec2(
            word.wide / 2.0 + s * 0.02,
            size * mix(0.62, 0.74, chance(word.key + 4)),
        );
        let (paper, ink) = pairs[(first + n * (1 + 4 * (item.key as usize % 2))) % 6];
        // Its edge cut by hand.
        let edge = |out: f32| -> Vec<Vec2> {
            let corners = [
                vec2(-1.0, -1.0),
                vec2(1.0, -1.0),
                vec2(1.0, 1.0),
                vec2(-1.0, 1.0),
            ];
            let mut points = Vec::new();
            for side in 0..4 {
                let (a, b) = (corners[side], corners[(side + 1) % 4]);
                for step in 0..6 {
                    let k = word.key + (side * 6 + step) as u64 * 3 + 50;
                    let rough = (chance(k) - 0.5) * s * 0.13;
                    let at =
                        (a + (b - a) * (step as f32 / 6.0)) * (half + Vec2::splat(out + rough));
                    points.push(middle + at);
                }
            }
            points
        };
        let seen = shown * smooth(0.0, 0.06, t);
        let mut brush = Brush::new(scene.marks);
        // (Its shade draws in as it touches down.)
        let shade = Turn {
            at: own.at,
            from: own.from + vec2(0.0, s * mix(0.75, 0.12, fallen)),
            ..own
        };
        for (out, dark) in [(s * 0.16, 0.10), (s * 0.08, 0.14), (0.0, 0.20)] {
            let shade = Turn {
                at: shade.at + (shade.from - own.from),
                ..shade
            };
            fill(
                &mut brush,
                &edge(out),
                middle,
                &shade,
                faint(Color32::BLACK, dark * seen),
            );
        }
        fill(&mut brush, &edge(0.0), middle, &own, faint(paper, seen));
        brush.paint(p);
        let galley = p.layout_no_wrap(
            word.text.clone(),
            word_font(Kind::Scraps, word.letters, size),
            Color32::WHITE,
        );
        let put = Put {
            by: vec2(0.5, 0.0),
            at: middle
                + vec2(
                    0.0,
                    galley.mesh_bounds.height() * 0.5
                        - (galley.mesh_bounds.bottom()
                            - galley.rows[0].row.glyphs.first().map_or(0.0, |g| g.pos.y)),
                ),
            scale: 1.0,
            angle: 0.0,
            shown: seen,
        };
        write(p, &galley, size, ink, put, &own);
        if chance(word.key + 6) < 0.34 {
            let mut brush = Brush::new(scene.marks);
            let side = if chance(word.key + 7) < 0.5 {
                -1.0
            } else {
                1.0
            };
            let centre = middle + vec2(side * half.x * 0.86, -half.y * 0.92);
            let way = Vec2::angled(side * 0.75 + odd(8) * 0.3);
            let (a, b) = (way * s * 0.62, way.rot90() * s * 0.21);
            let color = Color32::from_rgba_unmultiplied(236, 226, 190, (120.0 * seen) as u8);
            let corners = [
                centre - a - b,
                centre + a - b,
                centre + a + b,
                centre - a + b,
            ];
            brush.quad(corners.map(|at| own.spot(at)), [color; 4]);
            brush.paint(p);
        }
    }
}

/// A note, each word gone over with a marker as it is sung.
fn paper(scene: &Scene<'_>, item: &Item, s: f32, turn: &Turn, shown: f32) {
    let Scene {
        painter: p,
        song,
        at,
        ..
    } = *scene;
    let size = item.size;
    let mut brush = Brush::new(scene.marks);
    let points = outline(size, s * 0.16, None, 0.0);
    for (down, dark) in [(0.42, 0.10), (0.24, 0.14), (0.10, 0.18)] {
        let shade = Turn {
            from: turn.from + vec2(0.0, s * down),
            at: turn.at + vec2(0.0, s * down),
            ..*turn
        };
        fill(
            &mut brush,
            &points,
            size / 2.0,
            &shade,
            faint(Color32::BLACK, dark * shown),
        );
    }
    fill(
        &mut brush,
        &points,
        size / 2.0,
        turn,
        faint(Color32::from_rgb(248, 244, 234), shown),
    );
    // The marker: the cover's colour, where it is one that marks.
    let own = song.palette.accent.tone(0.88, 0.11, 0.17);
    let marker = if own.strength() > 0.06 {
        own.rgb()
    } else {
        Color32::from_rgb(255, 226, 92)
    };
    let big = s * 1.22;
    for word in &item.words {
        let long = (word.end - word.start).clamp(0.16, 1.4);
        let swept = (((at - word.start + 0.05) / long) as f32).clamp(0.0, 1.0);
        if swept <= 0.0 {
            continue;
        }
        let swept = 1.0 - (1.0 - swept).powf(1.6);
        let odd = |k: u64| chance(word.key + k) - 0.5;
        let (from, to) = (word.at.x - s * 0.14, word.at.x + word.wide + s * 0.16);
        let middle = word.at.y - big * 0.32;
        let steps = 14;
        let strip = (0..=steps).map(|n| {
            let x = n as f32 / steps as f32 * swept;
            let rough = (x * 9.0 + odd(1) * 9.0).sin() * 0.035 + odd(2) * 0.10 * (x - 0.5);
            let at = turn.spot(vec2(mix(from, to, x), middle + big * rough));
            let half = turn.spot(vec2(0.0, big * (0.50 + 0.04 * (x * 13.0).sin())))
                - turn.spot(Vec2::ZERO);
            (at, half, faint(marker, 0.92 * shown))
        });
        brush.ribbon(strip);
    }
    brush.paint(p);
    // A word held long, or said hard, is ringed with a red pen.
    let ringed = item.words.iter().filter(|word| word.strong);
    let ringed = ringed.max_by(|a, b| (a.end - a.start).total_cmp(&(b.end - b.start)));
    let last = item.words.last().filter(|_| chance(item.key + 21) < 0.6);
    if let Some(word) = ringed.or(last) {
        let drawn = (((at - word.start - 0.12) / 0.55) as f32).clamp(0.0, 1.0);
        let centre = word.at + vec2(word.wide / 2.0, -big * 0.32);
        let half = vec2(word.wide / 2.0 + s * 0.55, big * 0.80);
        let count = (64.0 * drawn) as usize;
        if count > 1 {
            let points = (0..=count).map(|n| {
                let k = n as f32 / 64.0;
                let a = -2.3 + k * 1.12 * std::f32::consts::TAU;
                let out = 0.94 + 0.12 * k;
                turn.spot(centre + vec2(a.cos() * half.x, a.sin() * half.y) * out)
            });
            let red = faint(Color32::from_rgb(214, 48, 44), 0.90 * shown);
            p.add(Shape::line(points.collect(), Stroke::new(s * 0.085, red)));
        }
    }
}

fn reaction(scene: &Scene<'_>, item: &Item, react: React, s: f32, turn: &Turn, shown: f32) {
    let Scene {
        painter: p,
        song,
        at,
        ..
    } = *scene;
    let t = at - item.end - 0.35;
    if t <= 0.0 {
        return;
    }
    let come = spring(t, 0.36, 0.48);
    let x = if item.mine {
        -s * 0.05
    } else {
        item.size.x + s * 0.05
    };
    let at = turn.spot(vec2(x, -s * 0.12));
    let r = s * 0.78 * come;
    let mut brush = Brush::new(scene.marks);
    // (The other's: in the other's colour.)
    let own = if item.mine {
        THEIRS
    } else {
        mine_colour(song).rgb()
    };
    let way = if item.mine { 1.0 } else { -1.0 };
    brush.disc(
        at,
        r + s * 0.09,
        faint(Color32::from_rgb(18, 18, 21), shown),
    );
    brush.disc(at, r, faint(own, shown));
    brush.disc(
        at + vec2(way * r * 0.72, r * 0.80),
        r * 0.22,
        faint(own, shown),
    );
    if react == React::Heart {
        let beat = 1.0 + 0.10 * (-(((t as f32) - 0.42) / 0.07).powi(2)).exp();
        let points: Vec<Vec2> = (0..36)
            .map(|n| {
                let a = n as f32 / 36.0 * std::f32::consts::TAU;
                let x = 16.0 * a.sin().powi(3);
                let y = 13.0 * a.cos()
                    - 5.0 * (2.0 * a).cos()
                    - 2.0 * (3.0 * a).cos()
                    - (4.0 * a).cos();
                vec2(x, -y) / 17.0 * r * 0.58 * beat
            })
            .collect();
        let still = Turn {
            from: at,
            at,
            angle: -0.10 * way,
            scale: 1.0,
        };
        fill(
            &mut brush,
            &points,
            Vec2::ZERO,
            &still,
            faint(Color32::WHITE, shown),
        );
        brush.paint(p);
        return;
    }
    brush.paint(p);
    let text = if react == React::What { "?" } else { "!!" };
    let galley = p.layout_no_wrap(text.into(), theme::bold(s * 0.92), Color32::WHITE);
    let still = Turn {
        from: at,
        at,
        angle: 0.10 * way,
        scale: 1.0,
    };
    let put = Put {
        by: vec2(0.5, 0.36),
        at: Vec2::ZERO,
        scale: come,
        angle: 0.0,
        shown,
    };
    write(p, &galley, s * 0.92, Color32::WHITE, put, &still);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Word as Sung;

    #[test]
    fn a_word_does_what_it_says() {
        for (word, act) in [
            ("Fall", Some(Act::Fall)),
            ("waves,", Some(Act::Wave)),
            ("STOP!", Some(Act::Stop)),
            ("愛してる", Some(Act::Love)),
            ("table", None),
            ("falling-out", None),
            ("", None),
        ] {
            assert_eq!(Act::of(word), act, "{word}");
        }
    }

    /// The last vowel that is heard, never a silent e.
    #[test]
    fn a_singer_holds_a_vowel() {
        let held = |word: &str| held_letter(word).map(|at| word[at..].chars().next().unwrap());
        assert_eq!(held("slow,"), Some('o'));
        assert_eq!(held("home"), Some('o'));
        assert_eq!(held("me"), Some('e'));
        assert_eq!(held("mío"), Some('o'));
        assert_eq!(held("shh"), None);
        assert_eq!(held("..."), None);
    }

    /// Every word is inside its message, at its longest and its largest, and
    /// messages come one after another.
    #[test]
    fn words_keep_inside_their_messages() {
        let texts = [
            "Neon on the water, I'm coming home",
            "LOUDER!",
            "Do you remember my name?",
            "and I fall for you slow",
            "LOUDER!",
            "Extraordinarily unbelievable misunderstandings everywhere tonight",
            "夜の街に光がともる",
            "I love you",
            "sing it back to me",
        ];
        let line = |(n, text): (usize, &&str)| {
            let start = 3.0 * n as f64 + if n > 5 { 12.0 } else { 0.0 };
            let (mut at, mut from) = (start, 0);
            let mut words = Vec::new();
            for word in text.split_inclusive(' ') {
                let to = from + word.trim_end().len();
                // (Its last word is held.)
                let long = if from + word.len() == text.len() {
                    1.1
                } else {
                    0.25
                };
                words.push(Sung {
                    start: at,
                    end: at + long,
                    from,
                    to,
                });
                (at, from) = (at + long, from + word.len());
            }
            Line {
                start: Some(start),
                text: text.to_string(),
                words,
            }
        };
        let lines: Vec<Line> = texts.iter().enumerate().map(line).collect();
        let palette = super::super::song::Palette::without(4);
        let song = Song::new("id", "Name", palette, 60.0, Some(&lines));
        let ctx = egui::Context::default();
        let _fonts = theme::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for size in [(960.0, 600.0), (3440.0, 1440.0)] {
                let area = Rect::from_min_size(Pos2::ZERO, size.into());
                let scene = Scene {
                    painter: ui.painter(),
                    area,
                    song: &song,
                    title: "Name",
                    artists: "Artist",
                    cover: None,
                    lines: &lines,
                    now: None,
                    at: 0.0,
                    bass: 0.0,
                    marks: super::super::ink::marks(ui.ctx()),
                };
                let chat = Chat::new(&scene, &lines, true);
                assert!(chat.photo.is_some(), "its place is shown");
                assert!(chat.items.iter().any(|item| item.kind == Kind::Scraps));
                assert!(
                    chat.items
                        .iter()
                        .any(|item| item.words.iter().any(|w| w.held.is_some()))
                );
                let rest = |item: &Item| item.kind == Kind::Voice && item.words.is_empty();
                assert!(
                    chat.items.iter().any(rest),
                    "a long rest is a voice message"
                );
                for pair in chat.items.windows(2) {
                    assert!(pair[0].start <= pair[1].start);
                }
                for item in &chat.items {
                    assert!(item.size.x < area.width() * 0.9);
                    for word in &item.words {
                        assert!(word.at.x >= 0.0 && word.at.x + word.wide <= item.size.x + 0.5);
                        assert!(word.at.y <= item.size.y);
                    }
                }
                // And at any moment it draws, a jump back too.
                for at in [0.0, 3.2, 16.4, 9.9, 24.0, 27.0, 40.0, -1.0, 1e6] {
                    show(&Scene { at, ..scene }, &chat);
                }
            }
        });
        output.textures_delta.clear();
    }

    /// Some words are sent as emoji: by the song, always the same; one a
    /// message, a word said twice alike; never the same emoji over and over;
    /// and with two plain messages at least between them and anything else
    /// that is not plain.
    #[test]
    fn now_and_then_a_word_is_an_emoji() {
        let texts = [
            "Got diamonds in my eyes and a crown",
            "Fire, fire, fire in the sky",
            "Tell me what you want from me",
        ];
        let line = |n: usize| {
            let text = texts[n % 3];
            let start = 2.0 + 3.0 * n as f64;
            let mut from = 0;
            let words = text
                .split_inclusive(' ')
                .map(|word| {
                    let at = from;
                    from += word.len();
                    let begins = start + 0.03 * at as f64;
                    Sung {
                        start: begins,
                        end: begins + 0.1,
                        from: at,
                        to: at + word.trim_end().len(),
                    }
                })
                .collect();
            Line {
                start: Some(start),
                text: text.to_string(),
                words,
            }
        };
        let lines: Vec<Line> = (0..60).map(line).collect();
        let ctx = egui::Context::default();
        let _fonts = theme::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let sent = |id: &str| -> Vec<Vec<Option<usize>>> {
                let palette = super::super::song::Palette::without(4);
                let song = Song::new(id, "Name", palette, 200.0, Some(&lines));
                let scene = Scene {
                    painter: ui.painter(),
                    area: Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)),
                    song: &song,
                    title: "Name",
                    artists: "Artist",
                    cover: None,
                    lines: &lines,
                    now: None,
                    at: 60.0,
                    bass: 0.0,
                    marks: super::super::ink::marks(ui.ctx()),
                };
                let chat = Chat::new(&scene, &lines, true);
                show(&scene, &chat);
                assert!(chat.items.iter().all(|item| {
                    item.kind == Kind::Bubble || item.words.iter().all(|w| w.emoji.is_none())
                }));
                let words = |item: &Item| item.words.iter().map(|word| word.emoji).collect();
                chat.items.iter().map(words).collect()
            };
            let one = sent("one");
            assert!(one == sent("one") && one != sent("another"));
            let count = |emoji: &str| {
                let emoji = super::emoji::of(emoji);
                let has = |item: &&Vec<Option<usize>>| item.contains(&emoji);
                one.iter().filter(has).count()
            };
            for word in ["diamonds", "eyes", "crown", "fire"] {
                // (Each is sung in twenty lines.)
                assert!(count(word) <= 5, "{word}: {}", count(word));
            }
            let with: Vec<usize> = (0..one.len())
                .filter(|n| one[*n].iter().any(Option::is_some))
                .collect();
            assert!((4..=12).contains(&with.len()), "{} of 60", with.len());
            assert!(with.windows(2).all(|pair| pair[1] - pair[0] > 2));
            for item in &one {
                let sent: Vec<usize> = item.iter().flatten().copied().collect();
                assert!(sent.windows(2).all(|pair| pair[0] == pair[1]));
                // All three fires, or none.
                if sent.first() == super::emoji::of("fire").as_ref() {
                    assert_eq!(sent.len(), 3);
                }
            }
        });
        output.textures_delta.clear();
    }
}
