//! Lyrics put in time by listening to the song.
//!
//! People time lyrics by tapping along: of 40 well-known songs, half the
//! words stood more than 0.2 s from the singer, some songs' by 0.4 s
//! throughout. The song itself says when each word is sung, and YTFast has
//! all of it once it has downloaded. So it is heard through once, much
//! faster than it plays: a small network (`ear.bin`, made for YTFast) says
//! of each hundredth of a second whether someone sings, whether a word or a
//! line begins, and roughly which sound it is (an "a", an "s"...). The
//! lyrics' own words are then laid over that where they fit best, near the
//! times they came with ([`Heard::fit`]).

use std::sync::Arc;

use crate::lyrics::{Lyrics, estimate_words};
use crate::stream::SongData;

/// Moments looked at in a second.
const RATE: usize = 100;
/// Bands of pitch, of the middle of the sound and of its sides.
const BANDS: usize = 40;
const SEEN: usize = 2 * BANDS;
/// What the network says of a moment: a word begins, someone sings, a line
/// begins, and nine sounds ([`QUIET`] and on).
const SAID: usize = 12;
const SOUNDS: usize = 9;
/// The network's width, and how far apart what each layer compares is.
const WIDE: usize = 96;
const REACH: [usize; 5] = [1, 2, 4, 8, 16];
const TAPS: usize = 7;
/// How far around a moment the network looks, in moments.
const AROUND: usize = 93;
/// A song longer than this is not listened to, in seconds.
const LONGEST: usize = 20 * 60;

// ---------------------------------------------------------------- the sound

/// A Fourier transform of 1,024 values.
struct Fourier {
    order: Vec<usize>,
    /// Each stage's turns, one after another: a stage of `half` at `half..`.
    turns: Vec<(f32, f32)>,
}

const POINTS: usize = 1024;

impl Fourier {
    fn new() -> Self {
        let bits = POINTS.trailing_zeros();
        let mut turns = vec![(1.0, 0.0); POINTS];
        let mut half = 1;
        while half < POINTS {
            for k in 0..half {
                let angle = -std::f64::consts::PI * k as f64 / half as f64;
                turns[half + k] = (angle.cos() as f32, angle.sin() as f32);
            }
            half *= 2;
        }
        Self {
            order: (0..POINTS)
                .map(|n| (n as u32).reverse_bits() as usize >> (32 - bits))
                .collect(),
            turns,
        }
    }

    /// `re` and `im` are in [`Self::order`].
    fn run(&self, re: &mut [f32], im: &mut [f32]) {
        let mut half = 1;
        while half < POINTS {
            let turns = &self.turns[half..2 * half];
            for (re, im) in re
                .chunks_exact_mut(2 * half)
                .zip(im.chunks_exact_mut(2 * half))
            {
                let (re0, re1) = re.split_at_mut(half);
                let (im0, im1) = im.split_at_mut(half);
                for ((((r0, r1), i0), i1), (c, s)) in
                    re0.iter_mut().zip(re1).zip(im0).zip(im1).zip(turns)
                {
                    let (r, i) = (*r1 * c - *i1 * s, *r1 * s + *i1 * c);
                    (*r1, *i1) = (*r0 - r, *i0 - i);
                    (*r0, *i0) = (*r0 + r, *i0 + i);
                }
            }
            half *= 2;
        }
    }
}

/// A band of pitch: its first point of the transform, and each one's share.
struct Band(usize, Vec<f32>);

/// The song as the network sees it, as its samples come.
pub(crate) struct Ear {
    channels: usize,
    /// Samples a second, after every other one is left out (`halve`).
    rate: f64,
    halve: bool,
    /// The last samples as they came, to halve.
    before: Vec<[f32; 2]>,
    odd: bool,
    /// The middle of the sound and its sides, from sample `from` on.
    sound: Vec<[f32; 2]>,
    from: usize,
    window: Vec<f32>,
    fourier: Fourier,
    bands: Vec<Band>,
    seen: Vec<[f32; SEEN]>,
}

/// Half of the filter that lets every other sample be left out: what
/// lies over 14 kHz goes, what is under 7.6 stays.
const HALVING: [f32; 4] = [0.309_4, -0.077_4, 0.022_6, -0.004_6];

impl Ear {
    pub fn new(rate: u32, channels: u16) -> Self {
        let halve = rate > 32_000;
        let rate = f64::from(rate) / if halve { 2.0 } else { 1.0 };
        let length = ((rate * 0.032).round() as usize).min(POINTS);
        let window: Vec<f64> = (0..length)
            .map(|n| 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / length as f64).cos())
            .collect();
        let whole: f64 = window.iter().sum();
        let mel = |hz: f64| 2595.0 * (1.0 + hz / 700.0).log10();
        let (low, high) = (mel(80.0), mel(7600.0));
        let edge = |n: usize| {
            let at = low + (high - low) * n as f64 / (BANDS + 1) as f64;
            700.0 * (10f64.powf(at / 2595.0) - 1.0) * POINTS as f64 / rate
        };
        let bands = (0..BANDS)
            .map(|band| {
                let (from, middle, to) = (edge(band), edge(band + 1), edge(band + 2));
                let first = from.ceil() as usize;
                let last = (to.floor() as usize).min(POINTS / 2 - 1);
                let share = |k: usize| {
                    let k = k as f64;
                    ((k - from) / (middle - from)).min((to - k) / (to - middle))
                };
                let shares: Vec<f64> = (first..=last).map(share).collect();
                let sum: f64 = shares.iter().sum();
                Band(first, shares.iter().map(|s| (s / sum) as f32).collect())
            })
            .collect();
        Self {
            channels: usize::from(channels.max(1)),
            rate,
            halve,
            before: vec![[0.0; 2]; 4 * HALVING.len()],
            odd: false,
            // (The first moment's window reaches back before the song.)
            sound: vec![[0.0; 2]; length / 2],
            from: 0,
            window: window.iter().map(|w| (w / whole) as f32).collect(),
            fourier: Fourier::new(),
            bands,
            seen: Vec::new(),
        }
    }

    /// The song's next samples, its channels in turn.
    pub fn hear(&mut self, samples: &[f32]) {
        for frame in samples.chunks_exact(self.channels) {
            let (left, right) = (frame[0], frame[self.channels.min(2) - 1]);
            let both = [(left + right) / 2.0, (left - right) / 2.0];
            if !self.halve {
                self.sound.push(both);
                continue;
            }
            self.before.push(both);
            self.odd = !self.odd;
            if self.odd {
                // Every other sample is nought in such a filter but the middle.
                let at = &self.before[self.before.len() + 1 - 4 * HALVING.len()..];
                let middle = at.len() / 2;
                let mut sum = [at[middle][0] * 0.5, at[middle][1] * 0.5];
                for (n, share) in HALVING.iter().enumerate() {
                    let (one, other) = (at[middle - 2 * n - 1], at[middle + 2 * n + 1]);
                    for (side, sum) in sum.iter_mut().enumerate() {
                        *sum += (one[side] + other[side]) * share;
                    }
                }
                self.sound.push(sum);
            }
            if self.before.len() > 4096 {
                self.before.drain(..4096 - 4 * HALVING.len());
            }
        }
        self.look();
    }

    /// Looks at the moments whose sound is all there.
    fn look(&mut self) {
        let length = self.window.len();
        let (mut re, mut im) = ([0.0f32; POINTS], [0.0f32; POINTS]);
        loop {
            let at = (self.seen.len() as f64 * self.rate / RATE as f64).round() as usize;
            let Some(sound) = self.sound.get(at - self.from..at - self.from + length) else {
                break;
            };
            for (place, n) in self.fourier.order.iter().enumerate() {
                (re[place], im[place]) = match (sound.get(*n), self.window.get(*n)) {
                    (Some(both), Some(share)) => (both[0] * share, both[1] * share),
                    _ => (0.0, 0.0),
                };
            }
            self.fourier.run(&mut re, &mut im);
            // Both at once: the middle as the real part, the sides as the
            // other, told apart by their symmetry.
            let mut seen = [0.0; SEEN];
            for (band, Band(first, shares)) in self.bands.iter().enumerate() {
                let (mut middle, mut sides) = (0.0, 0.0);
                for (k, share) in (*first..).zip(shares) {
                    let (a, b, c, d) = (re[k], im[k], re[POINTS - k], im[POINTS - k]);
                    middle += share * ((a + c).powi(2) + (b - d).powi(2));
                    sides += share * ((b + d).powi(2) + (a - c).powi(2));
                }
                seen[band] = (middle + 1e-9).log10();
                seen[band + BANDS] = (sides + 1e-9).log10();
            }
            self.seen.push(seen);
        }
        let next = (self.seen.len() as f64 * self.rate / RATE as f64).round() as usize;
        let done = (next - self.from).min(self.sound.len());
        if done > 1 << 16 {
            self.sound.drain(..done);
            self.from += done;
        }
    }

    /// All that was seen, each band against the song's own usual.
    pub fn seen(mut self) -> Vec<[f32; SEEN]> {
        let end = self.sound.len() + self.window.len() / 2;
        self.sound.resize(end, [0.0; 2]);
        self.look();
        let count = self.seen.len().max(1) as f64;
        for band in 0..SEEN {
            let values = || self.seen.iter().map(|seen| f64::from(seen[band]));
            let mean = values().sum::<f64>() / count;
            let spread = (values().map(|v| (v - mean).powi(2)).sum::<f64>() / count).sqrt();
            let (mean, spread) = (mean as f32, spread as f32 + 0.3);
            for seen in &mut self.seen {
                seen[band] = (seen[band] - mean) / spread;
            }
        }
        self.seen
    }
}

// -------------------------------------------------------------- the network

/// Rows of weights, one for each value that comes out, and what is added.
struct Layer {
    /// By what goes in, then by what comes out.
    weights: Vec<f32>,
    added: Vec<f32>,
}

impl Layer {
    /// Kept as a byte each, with every row's own scale.
    fn read(bytes: &mut &[u8], rows: usize, columns: usize) -> Self {
        fn number(bytes: &mut &[u8]) -> f32 {
            let (four, rest) = bytes.split_first_chunk().expect("the ear is whole");
            *bytes = rest;
            f32::from_le_bytes(*four)
        }
        let mut weights = vec![0.0; rows * columns];
        let mut added = Vec::with_capacity(rows);
        for row in 0..rows {
            let scale = number(bytes);
            added.push(number(bytes));
            let (values, rest) = bytes.split_at(columns);
            *bytes = rest;
            for (column, value) in values.iter().enumerate() {
                weights[column * rows + row] = f32::from(*value as i8) * scale;
            }
        }
        Self { weights, added }
    }

    fn through(&self, given: &[f32], out: &mut [f32]) {
        out.copy_from_slice(&self.added);
        for (value, weights) in given.iter().zip(self.weights.chunks_exact(out.len())) {
            if *value != 0.0 {
                for (out, weight) in out.iter_mut().zip(weights) {
                    *out += value * weight;
                }
            }
        }
    }
}

struct Network {
    first: Layer,
    /// Each: along the song, then across what is known of a moment.
    layers: Vec<(Layer, Layer)>,
    last: Layer,
}

impl Network {
    fn read(mut bytes: &[u8]) -> Self {
        let bytes = &mut bytes;
        Self {
            first: Layer::read(bytes, WIDE, SEEN),
            layers: REACH
                .iter()
                .map(|_| {
                    let along = Layer::read(bytes, WIDE, TAPS);
                    (along, Layer::read(bytes, WIDE, WIDE))
                })
                .collect(),
            last: Layer::read(bytes, SAID, WIDE),
        }
    }

    /// What it says of the moments `from..to`.
    fn say(&self, seen: &[[f32; SEEN]], from: usize, to: usize, said: &mut Vec<[f32; SAID]>) {
        let start = from.saturating_sub(AROUND);
        let seen = &seen[start..(to + AROUND).min(seen.len())];
        let mut known = vec![[0.0f32; WIDE]; seen.len()];
        for (seen, known) in seen.iter().zip(&mut known) {
            self.first.through(seen, known);
            known.iter_mut().for_each(|v| *v = v.max(0.0));
        }
        let mut next = known.clone();
        for ((along, across), reach) in self.layers.iter().zip(REACH) {
            let (taps, _) = along.weights.as_chunks::<WIDE>();
            for (at, next) in next.iter_mut().enumerate() {
                let mut sum = [0.0f32; WIDE];
                sum.copy_from_slice(&along.added);
                for (tap, weights) in taps.iter().enumerate() {
                    let other = (at + tap * reach).wrapping_sub(TAPS / 2 * reach);
                    if let Some(other) = known.get(other) {
                        for ((sum, value), weight) in sum.iter_mut().zip(other).zip(weights) {
                            *sum += value * weight;
                        }
                    }
                }
                let mut out = [0.0f32; WIDE];
                across.through(&sum, &mut out);
                for (next, out) in next.iter_mut().zip(out) {
                    *next += out.max(0.0);
                }
            }
            known.copy_from_slice(&next);
        }
        for known in &known[from - start..to - start] {
            let mut out = [0.0; SAID];
            self.last.through(known, &mut out);
            for chance in &mut out[..SAID - SOUNDS] {
                *chance = 1.0 / (1.0 + (-*chance).exp());
            }
            let sounds = &mut out[SAID - SOUNDS..];
            let most = sounds.iter().fold(f32::MIN, |a, b| a.max(*b));
            let sum: f32 = sounds.iter().map(|s| (s - most).exp()).sum();
            for sound in sounds {
                *sound = (*sound - most).exp() / sum;
            }
            said.push(out);
        }
    }
}

/// A song heard through: what the network says of each moment.
pub struct Heard {
    said: Vec<[f32; SAID]>,
}

/// Listens through `data` (all of it downloaded). `None` for a song that
/// cannot be decoded, or is too long.
pub fn listen(data: &Arc<SongData>) -> Option<Heard> {
    let mut ear: Option<Ear> = None;
    crate::audio::decode(data, |rate, channels, samples| {
        let ear = ear.get_or_insert_with(|| Ear::new(rate, channels));
        ear.hear(samples);
        ear.seen.len() < LONGEST * RATE
    })
    .ok()?;
    let seen = ear?.seen();
    (seen.len() < LONGEST * RATE).then(|| Heard::of(&seen, include_bytes!("ear.bin")))
}

impl Heard {
    pub(crate) fn of(seen: &[[f32; SEEN]], ear: &[u8]) -> Self {
        /// Moments at a time, so little is held.
        const AT_ONCE: usize = 2000;
        let network = Network::read(ear);
        let mut said = Vec::with_capacity(seen.len());
        for from in (0..seen.len()).step_by(AT_ONCE) {
            network.say(seen, from, (from + AT_ONCE).min(seen.len()), &mut said);
        }
        Self { said }
    }
}

// ---------------------------------------------------------------- the words

const QUIET: u8 = 0;
const A: u8 = 1;
const E: u8 = 2;
const I: u8 = 3;
const O: u8 = 4;
const U: u8 = 5;
/// s, z, ch...
const HISS: u8 = 6;
/// m, n, l, r, v
const SOFT: u8 = 7;
/// p, t, k, b, d, g
const STOP: u8 = 8;
/// Someone sings, whatever it is: a letter that does not say its sound.
const ANY: u8 = 9;

/// About which sounds `letter` stands for.
fn sounds_of(letter: char) -> [Option<u8>; 2] {
    let one = |sound| [Some(sound), None];
    match letter {
        'a' | 'à'..='å' | 'ā' | 'ă' | 'ą' | 'а' | 'я' | 'α' | 'ά' => one(A),
        'e' | 'è'..='ë' | 'æ' | 'œ' | 'ē' | 'ė' | 'ę' | 'ě' | 'е' | 'э' | 'ε' | 'έ' => {
            one(E)
        }
        'i'
        | 'y'
        | 'ì'..='ï'
        | 'ý'
        | 'ÿ'
        | 'ī'
        | 'į'
        | 'ı'
        | 'и'
        | 'й'
        | 'ы'
        | 'і'
        | 'η'
        | 'ή'
        | 'ι'
        | 'ί'
        | 'υ'
        | 'ύ' => one(I),
        'o' | 'ò'..='ö' | 'ø' | 'ō' | 'ő' | 'о' | 'ё' | 'ο' | 'ό' | 'ω' | 'ώ' => one(O),
        'u' | 'w' | 'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'у' | 'ю' => one(U),
        's' | 'z' | 'c' | 'x' | 'j' | 'f' | 'ß' | 'ç' | 'ś' | 'š' | 'ş' | 'ź' | 'ż' | 'ž' | 'ć'
        | 'č' | 'с' | 'з' | 'ш' | 'щ' | 'ж' | 'ц' | 'ч' | 'х' | 'ф' | 'σ' | 'ς' | 'ζ' | 'ξ'
        | 'χ' | 'θ' | 'φ' | 'ψ' => one(HISS),
        'm' | 'n' | 'l' | 'r' | 'v' | 'ñ' | 'ń' | 'ň' | 'ł' | 'ř' | 'м' | 'н' | 'л' | 'р' | 'в'
        | 'μ' | 'ν' | 'λ' | 'ρ' | 'β' => one(SOFT),
        'p' | 't' | 'k' | 'b' | 'd' | 'g' | 'q' | 'ğ' | 'đ' | 'п' | 'т' | 'к' | 'б' | 'д' | 'г'
        | 'π' | 'τ' | 'κ' | 'δ' | 'γ' => one(STOP),
        // Kana: a consonant, and a vowel.
        'ぁ'..='ん' | 'ァ'..='ン' => {
            let kana = letter as u32 - if letter >= 'ァ' { 'ァ' } else { 'ぁ' } as u32;
            // From ぁ on: the vowel, then the consonant.
            const VOWELS: &[u8] = b"aaiiuueeooaaiiuueeooaaiiuueeooaaiiuuueeooaiueoaaaiiiuuueeeoooaiueoaauuooaiueoaaieon";
            const FIRST: &[u8] = b"          kkkkkkkkkkssssssssssttsssssttttnnnnnhbbhbbsbbhbbhbbmmmmm      lllllwwww  ";
            let (vowel, first) = (VOWELS[kana as usize], FIRST.get(kana as usize));
            let sound = |letter: u8| sounds_of(letter as char)[0];
            [first.and_then(|first| sound(*first)), sound(vowel)]
        }
        // Hangul: put together from its parts.
        '가'..='힣' => {
            let at = letter as usize - '가' as usize;
            const FIRST: &[u8] = b"kknttrmppss sscktph";
            const VOWELS: &[u8] = b"aeaeoeoeoaeeouoeiuuui";
            let sound = |letter: u8| sounds_of(letter as char)[0];
            [sound(FIRST[at / 588]), sound(VOWELS[at % 588 / 28])]
        }
        // Devanagari: a consonant (its own "a" is put in by `sounds`).
        'अ' | 'आ' | 'ा' => one(A),
        'इ' | 'ई' | 'ि' | 'ी' | 'य' => one(I),
        'उ' | 'ऊ' | 'ु' | 'ू' => one(U),
        'ए' | 'ऐ' | 'े' | 'ै' => one(E),
        'ओ' | 'औ' | 'ो' | 'ौ' => one(O),
        'च'..='झ' | 'श'..='स' => one(HISS),
        'ङ' | 'ञ' | 'ण' | 'न'..='ऩ' | 'म' | 'र'..='व' | 'ं' | 'ँ' => one(SOFT),
        'क'..='घ' | 'ट'..='ढ' | 'त'..='ध' | 'प'..='भ' => one(STOP),
        _ => [None, None],
    }
}

/// The sounds of a word, one after another.
fn sounds(word: &str) -> Vec<u8> {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    let letters: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    let mut said: Vec<u8> = Vec::new();
    for (n, letter) in letters.iter().enumerate() {
        match letter {
            // Not heard at a word's end ("love").
            'e' if n + 1 == letters.len() && said.len() > 1 && said.iter().any(|s| *s < HISS) => {}
            // "sh", "ph", "th".
            'h' => {
                if let Some(last) = said.last_mut().filter(|s| matches!(**s, HISS | STOP)) {
                    *last = HISS;
                }
            }
            _ => {
                for sound in sounds_of(*letter).into_iter().flatten() {
                    if said.last() != Some(&sound) {
                        said.push(sound);
                    }
                }
                let next = letters.get(n + 1);
                let own_a = matches!(letter, 'क'..='ह') && *letter != 'य';
                if own_a && next.is_some_and(|next| matches!(next, 'क'..='ह' | 'ं' | 'ँ')) {
                    said.push(A);
                }
            }
        }
    }
    if said.is_empty() {
        said.push(ANY);
    }
    said
}

/// How the words are held to the times they came with, and to what is
/// heard. Tuned on JamendoLyrics (79 songs whose words people timed), given
/// the mistakes found in 40 other songs' lyrics, each song heard by a
/// network that had not learned from it.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    /// What it counts that a word begins, that a line does, and which sound
    /// it is.
    pub begins: f32,
    pub line: f32,
    pub sound: f32,
    /// How far a word is put from its time, as a rule, in seconds: a line's
    /// first, and the others.
    pub first: f32,
    pub other: f32,
    /// The furthest.
    pub furthest: f32,
    /// How far all of a song's times are off, as a rule.
    pub song: f32,
    pub floor: f32,
}

/// For lyrics timed word by word, and by the line.
pub const BY_WORD: Fit = Fit {
    begins: 7.0,
    line: 6.0,
    sound: 0.3,
    first: 0.021,
    other: 0.021,
    furthest: 1.5,
    song: 0.15,
    floor: 0.09,
};
pub const BY_LINE: Fit = Fit {
    begins: 5.0,
    line: 8.0,
    sound: 0.42,
    first: 0.018,
    other: 0.22,
    furthest: 2.5,
    song: 0.13,
    floor: 0.015,
};

/// The most all of a song's times are moved, in moments.
const SONG_OFF: i64 = 150;

/// A word to place: its line and place in it, and the time it came with.
struct Sung {
    line: usize,
    word: usize,
    first: bool,
    at: f32,
}

/// Something sung, or the rest after a word: one state of the song.
struct State {
    sound: u8,
    /// The word that begins with it.
    begins: Option<usize>,
    /// Between which moments it can be.
    from: usize,
    to: usize,
}

impl Heard {
    /// Puts `lyrics` in time with the song heard: each word where it is
    /// sung. `false` (and nothing changed) for lyrics without times, or
    /// when they cannot be laid over it.
    pub fn fit(&self, lyrics: &mut Lyrics) -> bool {
        let fit = if lyrics.timed_words { BY_WORD } else { BY_LINE };
        self.fit_with(lyrics, &fit)
    }

    pub fn fit_with(&self, lyrics: &mut Lyrics, fit: &Fit) -> bool {
        let moments = self.said.len();
        if !lyrics.synced || moments < 10 * RATE {
            return false;
        }
        let mut lines = lyrics.lines.clone();
        estimate_words(&mut lines);
        // The words in the order they are sung. A line sung over the one
        // before it only moves with the song.
        let mut sung: Vec<Sung> = Vec::new();
        for (line, words) in lines.iter().map(|line| &line.words).enumerate() {
            let last = sung.last().map_or(0.0, |last| last.at);
            if words
                .first()
                .is_none_or(|word| (word.start_ms as f32) < last)
            {
                continue;
            }
            for (word, times) in words.iter().enumerate() {
                let at = (times.start_ms as f32).max(sung.last().map_or(0.0, |last| last.at));
                let first = word == 0;
                sung.push(Sung {
                    line,
                    word,
                    first,
                    at,
                });
            }
        }
        if sung.len() < 8 {
            return false;
        }
        sung.iter_mut().for_each(|word| word.at /= 1000.0);

        let log = |what: usize| self.against_usual(what, fit.floor);
        let (word_begins, line_begins) = (log(0), log(2));
        // All of the song's times together first.
        let off = if lyrics.timed_words {
            let at: Vec<f32> = sung.iter().map(|word| word.at).collect();
            song_off(&at, &word_begins, 0.3, fit.song)
        } else {
            let at: Vec<f32> = sung.iter().filter(|w| w.first).map(|w| w.at).collect();
            song_off(&at, &line_begins, 1.0, fit.song)
        };
        sung.iter_mut().for_each(|word| word.at += off);

        let texts = sung.iter().map(|word| {
            let line = &lines[word.line];
            let place = line.words[word.word];
            sounds(line.text.get(place.from..place.to).unwrap_or_default())
        });
        let states = states(&sung, texts, fit.furthest, moments);
        let held = |word: &Sung| if word.first { fit.first } else { fit.other };
        let begins = |word: usize, at: usize| {
            let word = &sung[word];
            let line = if word.first {
                fit.line * line_begins[at]
            } else {
                0.0
            };
            let away = (at as f32 / RATE as f32 - word.at).abs();
            fit.begins * word_begins[at] + line - away / held(word)
        };
        let Some(places) = lay(&states, &self.each_sound(fit.sound), begins, moments) else {
            return false;
        };

        // The words' new times: each to where its last sound ends.
        let ms = |at: usize| (at * 1000 / RATE) as u64;
        let moved = |at: u64| (at as f32 + off * 1000.0).max(0.0).round() as u64;
        for line in &mut lines {
            line.start_ms = line.start_ms.map(moved);
            line.end_ms = line.end_ms.map(moved);
            for word in &mut line.words {
                (word.start_ms, word.end_ms) = (moved(word.start_ms), moved(word.end_ms));
            }
        }
        for (word, (from, to)) in sung.iter().zip(places) {
            let place = &mut lines[word.line].words[word.word];
            (place.start_ms, place.end_ms) = (ms(from), ms(to));
        }
        for at in 0..lines.len() {
            if let Some(first) = lines[at].words.first() {
                lines[at].start_ms = Some(first.start_ms);
            }
            // A pause between two lines begins where the first ends.
            if at > 0
                && lines[at].words.is_empty()
                && let Some(end) = lines[at - 1].words.last().map(|word| word.end_ms)
            {
                lines[at].start_ms = Some(end);
            }
        }
        for at in 0..lines.len() {
            let next = lines.get(at + 1).and_then(|next| next.start_ms);
            let last = lines[at].words.last().map(|word| word.end_ms);
            if let Some(end) = next.max(last) {
                lines[at].end_ms = Some(end);
            }
        }
        lyrics.lines = lines;
        true
    }

    /// How much likelier than it usually is something is, moment by moment.
    fn against_usual(&self, what: usize, floor: f32) -> Vec<f32> {
        let sum: f64 = self.said.iter().map(|said| f64::from(said[what])).sum();
        let usual = (sum / self.said.len() as f64) as f32;
        let against = |said: &[f32; SAID]| ((said[what] + floor) / (usual + floor)).ln();
        self.said.iter().map(against).collect()
    }

    /// The same of each sound, and of anything sung ([`ANY`]).
    fn each_sound(&self, counts: f32) -> Vec<[f32; SOUNDS + 1]> {
        let count = self.said.len() as f64;
        let usual: Vec<f32> = (0..SOUNDS)
            .map(|sound| {
                let said = self
                    .said
                    .iter()
                    .map(|s| f64::from(s[SAID - SOUNDS + sound]));
                (said.sum::<f64>() / count) as f32
            })
            .collect();
        let one = |said: &[f32; SAID]| {
            let said = &said[SAID - SOUNDS..];
            let mut all = [0.0; SOUNDS + 1];
            for sound in 0..SOUNDS {
                all[sound] = counts * ((said[sound] + 1e-5) / (usual[sound] + 1e-5)).ln();
            }
            let sung = (1.0 - said[0] + 1e-3) / (1.0 - usual[0] + 1e-3);
            all[usize::from(ANY)] = counts / 2.0 * sung.ln();
            all
        };
        self.said.iter().map(one).collect()
    }
}

/// How far all of `times` are off (seconds to add): where the most of them
/// stand at a beginning.
fn song_off(times: &[f32], begins: &[f32], counts: f32, usual: f32) -> f32 {
    let smooth: Vec<f32> = (0..begins.len())
        .map(|at| {
            let near = &begins[at.saturating_sub(2)..(at + 3).min(begins.len())];
            near.iter().sum::<f32>() / 5.0
        })
        .collect();
    let fits = |off: i64| {
        let at = |time: &f32| (time * RATE as f32).round() as i64 + off;
        let there = |time: &f32| usize::try_from(at(time)).ok().and_then(|at| smooth.get(at));
        let sum: f32 = times.iter().filter_map(there).sum();
        counts * sum - off.abs() as f32 / RATE as f32 / usual
    };
    let best = (-SONG_OFF..=SONG_OFF).max_by(|a, b| fits(*a).total_cmp(&fits(*b)));
    best.unwrap_or(0) as f32 / RATE as f32
}

/// The song as states one after another: a rest, then each word's sounds
/// and the rest after it.
fn states(
    sung: &[Sung],
    texts: impl Iterator<Item = Vec<u8>>,
    furthest: f32,
    moments: usize,
) -> Vec<State> {
    let moment = |at: f32| ((at.max(0.0) * RATE as f32) as usize).min(moments);
    let mut states = vec![State {
        sound: QUIET,
        begins: None,
        from: 0,
        to: moment(sung[0].at + furthest),
    }];
    for (n, (word, sounds)) in sung.iter().zip(texts).enumerate() {
        let from = moment(word.at - furthest);
        let to = sung
            .get(n + 1)
            .map_or(moments, |next| moment(next.at + furthest));
        for (k, sound) in sounds.into_iter().chain([QUIET]).enumerate() {
            let begins = (k == 0).then_some(n);
            states.push(State {
                sound,
                begins,
                from,
                to,
            });
        }
    }
    states
}

/// Lays the states over the song, each for as long as it fits best, and
/// says from when to when each word is sung. `None` when they do not fit in.
fn lay(
    states: &[State],
    sounds: &[[f32; SOUNDS + 1]],
    begins: impl Fn(usize, usize) -> f32,
    moments: usize,
) -> Option<Vec<(usize, usize)>> {
    const NEVER: f32 = -1e9;
    // How well the song so far fits, by the state it is in; and how each
    // came to be: 0 stayed, 1 from the state before, 2 over a rest.
    let mut fits = vec![NEVER; states.len()];
    fits[0] = 0.0;
    let mut came: Vec<(u32, Box<[u8]>)> = Vec::with_capacity(moments);
    let (mut low, mut high) = (0, 1);
    for (at, sounds) in sounds.iter().enumerate() {
        while low + 1 < states.len() && states[low].to <= at {
            fits[low] = NEVER;
            low += 1;
        }
        while high < states.len() && states[high].from <= at {
            high += 1;
        }
        high = high.max(low + 1);
        let mut how = vec![0u8; high - low].into_boxed_slice();
        // From the last: each comes from ones before it.
        for n in (low..high).rev() {
            let state = &states[n];
            let from = |back: usize| {
                if n >= back + low {
                    fits[n - back]
                } else {
                    NEVER
                }
            };
            let mut best = (fits[n], 0);
            let begins = state.begins.map(|word| begins(word, at));
            let next = from(1) + begins.unwrap_or(0.0);
            if next > best.0 {
                best = (next, 1);
            }
            if let Some(begins) = begins
                && from(2) + begins > best.0
            {
                best = (from(2) + begins, 2);
            }
            fits[n] = (best.0 + sounds[usize::from(state.sound)]).max(NEVER);
            how[n - low] = best.1;
        }
        came.push((low as u32, how));
    }
    // Back from the end.
    let words = states.iter().filter(|state| state.begins.is_some()).count();
    let mut places = vec![(0, 0); words];
    let mut n = states.len() - 1;
    if fits[n] <= NEVER / 2.0 {
        return None;
    }
    let mut word = words;
    let mut end = moments;
    for (at, (low, how)) in came.iter().enumerate().rev() {
        let how = usize::from(*how.get(n.checked_sub(*low as usize)?)?);
        if how > 0 {
            if states[n].begins.is_some() {
                word -= 1;
                places[word] = (at, end);
                end = at;
            } else if states[n].sound == QUIET {
                end = at;
            }
        }
        n -= how;
    }
    (word == 0).then_some(places)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{LyricLine, Word};

    fn tone(rate: u32, hz: f64, seconds: f64, right: f32) -> Vec<f32> {
        (0..(f64::from(rate) * seconds) as usize)
            .map(|n| (std::f64::consts::TAU * hz * n as f64 / f64::from(rate)).sin() as f32 * 0.5)
            .flat_map(|left| [left, left * right])
            .collect()
    }

    /// What is seen, before each band is set against its usual.
    fn seen(rate: u32, samples: &[f32], pieces: usize) -> Vec<[f32; SEEN]> {
        let mut ear = Ear::new(rate, 2);
        samples.chunks(pieces).for_each(|piece| ear.hear(piece));
        ear.seen
    }

    fn loudest(bands: &[f32]) -> usize {
        (0..bands.len())
            .max_by(|a, b| bands[*a].total_cmp(&bands[*b]))
            .unwrap()
    }

    #[test]
    fn a_tone_is_seen_in_its_band_whatever_the_rate() {
        for (hz, band) in [(300.0, 3), (1050.0, 13), (4000.0, 30)] {
            let all: Vec<_> = [44_100, 48_000, 32_000]
                .map(|rate| seen(rate, &tone(rate, hz, 0.6, 1.0), 2048)[30])
                .to_vec();
            for one in &all {
                assert_eq!(loudest(&one[..BANDS]), band, "{hz} Hz");
                assert!(
                    (one[band] - all[0][band]).abs() < 0.1,
                    "as loud at any rate"
                );
                // In both ears alike: nothing at the sides.
                assert!(one[BANDS..].iter().all(|side| *side < one[band] - 4.0));
            }
        }
        // Turned round in one ear: all of it is at the sides.
        let apart = seen(44_100, &tone(44_100, 1050.0, 0.6, -1.0), 2048)[30];
        assert_eq!(loudest(&apart[BANDS..]), 13);
        assert!(
            apart[..BANDS]
                .iter()
                .all(|middle| *middle < apart[BANDS + 13] - 4.0)
        );
        // What lies over what is looked at does not come back down.
        let high = seen(44_100, &tone(44_100, 17_000.0, 0.6, 1.0), 2048)[30];
        assert!(high.iter().all(|band| *band < -4.0));
    }

    #[test]
    fn a_song_is_seen_alike_however_its_samples_come() {
        let song = tone(44_100, 700.0, 3.0, 0.4);
        let whole = seen(44_100, &song, song.len());
        assert!(
            (290..=300).contains(&whole.len()),
            "{} moments",
            whole.len()
        );
        assert!(whole == seen(44_100, &song, 1000) && whole == seen(44_100, &song, 14));
        // And none is lost at the end.
        let mut ear = Ear::new(44_100, 2);
        ear.hear(&song);
        assert!((299..=301).contains(&ear.seen().len()));
    }

    /// The network's file is whole, and it says the same of a song in
    /// pieces as of all of it.
    #[test]
    fn the_network_hears_a_song_in_pieces_as_a_whole() {
        let ear = include_bytes!("ear.bin");
        let rows = |rows: usize, columns: usize| rows * (columns + 8);
        let layers = REACH.len() * (rows(WIDE, TAPS) + rows(WIDE, WIDE));
        assert_eq!(ear.len(), rows(WIDE, SEEN) + layers + rows(SAID, WIDE));
        let network = Network::read(ear);
        let seen: Vec<[f32; SEEN]> = (0..500)
            .map(|at| std::array::from_fn(|band| ((at * (band + 3)) as f32 * 0.37).sin()))
            .collect();
        let (mut whole, mut pieces) = (Vec::new(), Vec::new());
        network.say(&seen, 0, 500, &mut whole);
        for (from, to) in [(0, 130), (130, 131), (131, 400), (400, 500)] {
            network.say(&seen, from, to, &mut pieces);
        }
        assert_eq!(whole.len(), 500);
        for (one, other) in whole.iter().flatten().zip(pieces.iter().flatten()) {
            assert!((one - other).abs() < 1e-5);
        }
        for said in &whole {
            assert!((said[SAID - SOUNDS..].iter().sum::<f32>() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_word_is_known_by_its_sounds() {
        for (word, said) in [
            ("love", &[SOFT, O, SOFT][..]),
            ("Shine,", &[HISS, I, SOFT]),
            ("the", &[HISS, E]),
            ("me", &[SOFT, E]),
            ("Été", &[E, STOP, E]),
            ("ねこ", &[SOFT, E, STOP, O]),
            ("カ", &[STOP, A]),
            ("사랑", &[HISS, A, SOFT, A]),
            ("любовь", &[SOFT, U, STOP, O, SOFT]),
            ("कमल", &[STOP, A, SOFT, A, SOFT]),
            ("प्यार", &[STOP, I, A, SOFT]),
            // Its letter does not say: anything sung.
            ("愛", &[ANY]),
            ("99", &[ANY]),
        ] {
            assert_eq!(sounds(word), said, "{word}");
        }
        // Every letter of the two Japanese alphabets and of Hangul is known.
        for letter in ('ぁ'..='ん').chain('ァ'..='ン').chain('가'..='힣') {
            assert!(sounds_of(letter)[1].is_some(), "{letter}");
        }
    }

    /// A song heard perfectly: each word of `sung` ("la" and its like) at
    /// its time, in seconds, for a quarter of a second.
    fn heard(sung: &[(f64, &str, bool)], seconds: usize) -> Heard {
        let mut said = vec![[0.02; SAID]; seconds * RATE];
        for said in &mut said {
            said[SAID - SOUNDS] = 0.9;
        }
        for (start, word, first) in sung {
            let at = (start * RATE as f64).round() as usize;
            said[at][0] = 0.9;
            said[at][2] = if *first { 0.9 } else { 0.02 };
            let sounds = sounds(word);
            for (n, said) in said[at..at + 25].iter_mut().enumerate() {
                said[SAID - SOUNDS..].fill(0.02);
                said[SAID - SOUNDS + usize::from(sounds[n * sounds.len() / 25])] = 0.86;
            }
        }
        Heard { said }
    }

    const WORDS: [&str; 8] = ["so", "la", "me", "tu", "si", "no", "ma", "do"];

    /// Eight lines of four words, a line every 4 seconds: the words' true
    /// times, and the lyrics as someone timed them, `off` seconds away.
    fn song(off: impl Fn(usize) -> f64, by_word: bool) -> (Vec<(f64, &'static str, bool)>, Lyrics) {
        let pace = [0.0, 0.5, 0.8, 1.7];
        let mut sung = Vec::new();
        let mut lines = Vec::new();
        for line in 0..8 {
            let start = 3.0 + 4.0 * line as f64;
            let mut made = LyricLine::default();
            for (n, pace) in pace.iter().enumerate() {
                let text = WORDS[(line * 3 + n) % 8];
                sung.push((start + pace, text, n == 0));
                let from = made.text.len() + usize::from(n > 0);
                made.text = format!("{} {text}", made.text).trim_start().to_string();
                let ms = |at: f64| ((at + off(line * 4 + n)) * 1000.0) as u64;
                let (start_ms, end_ms) = (ms(start + pace), ms(start + pace + 0.3));
                let to = made.text.len();
                made.words.push(Word {
                    start_ms,
                    end_ms,
                    from,
                    to,
                });
            }
            made.start_ms = Some(made.words[0].start_ms);
            made.end_ms = made.words.last().map(|word| word.end_ms);
            if !by_word {
                made.words.clear();
            }
            lines.push(made);
        }
        let ends: Vec<_> = lines.iter().skip(1).map(|line| line.start_ms).collect();
        if !by_word {
            lines
                .iter_mut()
                .zip(ends)
                .for_each(|(line, end)| line.end_ms = end);
        }
        let lyrics = Lyrics {
            lines,
            synced: true,
            timed_words: by_word,
            ..Lyrics::default()
        };
        (sung, lyrics)
    }

    fn furthest_off(sung: &[(f64, &str, bool)], lyrics: &Lyrics) -> f64 {
        let words: Vec<&Word> = lyrics.lines.iter().flat_map(|line| &line.words).collect();
        assert_eq!(words.len(), sung.len());
        let off = |(word, sung): (&&Word, &(f64, &str, bool))| {
            (word.start_ms as f64 / 1000.0 - sung.0).abs()
        };
        words.iter().zip(sung).map(off).fold(0.0, f64::max)
    }

    #[test]
    fn words_tapped_early_or_late_are_put_where_they_are_sung() {
        for by_word in [true, false] {
            for early in [-0.6, -0.3, 0.0, 0.4] {
                // (And each a little by itself.)
                let hand = |n: usize| early + [0.04, -0.05, 0.02, -0.03, 0.0][n % 5];
                let (sung, mut lyrics) = song(hand, by_word);
                let texts: Vec<String> = lyrics.lines.iter().map(|l| l.text.clone()).collect();
                assert!(heard(&sung, 40).fit(&mut lyrics));
                let off = furthest_off(&sung, &lyrics);
                assert!(off <= 0.03, "{off} s, {early} s off, by word: {by_word}");
                assert!(lyrics.lines.iter().map(|l| &l.text).eq(&texts));
                assert_eq!(lyrics.timed_words, by_word);
                for line in &lyrics.lines {
                    assert_eq!(line.start_ms, Some(line.words[0].start_ms));
                    // A word is over where its sound is, not at the next.
                    for (word, next) in line.words.iter().zip(&line.words[1..]) {
                        assert!(word.start_ms < word.end_ms && word.end_ms <= next.start_ms);
                        assert!(word.end_ms - word.start_ms < 400);
                    }
                }
            }
        }
    }

    #[test]
    fn a_pause_stands_between_its_lines_and_a_second_voice_keeps_its_place() {
        let (sung, mut lyrics) = song(|_| -0.3, true);
        // A pause of its own line after the third, and an answer sung over
        // the fifth.
        let (from, to) = (lyrics.lines[2].end_ms, lyrics.lines[3].start_ms);
        lyrics.lines.insert(
            3,
            LyricLine {
                start_ms: from,
                end_ms: to,
                ..LyricLine::default()
            },
        );
        let mut over = lyrics.lines[5].clone();
        for word in &mut over.words {
            (word.start_ms, word.end_ms) = (word.start_ms + 100, word.end_ms + 100);
        }
        over.start_ms = over.start_ms.map(|at| at + 100);
        lyrics.lines.insert(6, over);
        assert!(heard(&sung, 40).fit(&mut lyrics));
        let lines = &lyrics.lines;
        assert_eq!(
            lines[3].start_ms,
            lines[2].words.last().map(|word| word.end_ms)
        );
        assert_eq!(lines[3].end_ms, lines[4].start_ms);
        let answer = lines[6].words[0].start_ms as f64 / 1000.0;
        assert!((answer - (sung[16].0 + 0.1)).abs() < 0.05, "{answer}");
        lyrics.lines.remove(6);
        assert!(furthest_off(&sung, &lyrics) <= 0.03);
    }

    #[test]
    fn lyrics_that_cannot_follow_the_song_are_left_as_they_are() {
        let (sung, lyrics) = song(|_| 0.0, true);
        let song = heard(&sung, 40);
        let mut plain = Lyrics {
            synced: false,
            ..lyrics.clone()
        };
        assert!(!song.fit(&mut plain) && plain.lines == lyrics.lines);
        // Another song's, longer than this one is.
        let short = heard(&sung[..4], 12);
        let mut other = lyrics.clone();
        assert!(!short.fit(&mut other) && other == lyrics);
        // Too few words to tell.
        let mut few = lyrics.clone();
        few.lines.truncate(1);
        let before = few.clone();
        assert!(!song.fit(&mut few) && few == before);
        // Nobody sings: nothing says where the words are, and they stay
        // near the times they came with.
        let mut silent = lyrics.clone();
        heard(&[], 40).fit(&mut silent);
        assert!(furthest_off(&sung, &silent) < 0.05);
    }

    #[test]
    fn a_song_that_is_no_song_is_not_listened_to() {
        assert!(listen(&SongData::complete(b"<html>".to_vec())).is_none());
    }
}
