//! Lyrics: a song's lines, with when each is sung when that is known.
//!
//! Lyrics timed word by word come first: Musixmatch's (`musixmatch.rs`),
//! then LRCLIB's (`lrclib.rs`: lrclib.net, a free and open lyrics
//! database). Then those timed by the line: YouTube Music's own
//! (`Session::lyrics`, in `library.rs`), and LRCLIB's. [`choose`] takes
//! the best of them, checked against each other. LRC text
//! (`[01:02.03]A line`) is read by [`parse_lrc`]. Lyrics timed by the line
//! get their words' times estimated ([`estimate_words`]), so every timed
//! song's words light as they are sung.

use std::collections::{HashMap, HashSet};

use crate::lrclib::{self, Record};

/// One line of lyrics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LyricLine {
    /// When the line is sung, in milliseconds from the start of the song.
    /// `None` for lyrics without times.
    pub start_ms: Option<u64>,
    /// When it ends (usually when the next line starts). `None` for the
    /// last line and for lyrics without times.
    pub end_ms: Option<u64>,
    /// The words. Empty for a pause, or the gap between two verses.
    pub text: String,
    /// Its words' times, in order, when they are known: the source's own
    /// (Musixmatch's or LRCLIB's), or estimated from the line's
    /// ([`estimate_words`]).
    /// Empty for lyrics without times.
    pub words: Vec<Word>,
}

/// A word of a line (or a few letters of one), and when it is sung.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Word {
    /// When it starts and ends, in milliseconds from the start of the song.
    pub start_ms: u64,
    pub end_ms: u64,
    /// Where it is in the line's text, in bytes.
    pub from: usize,
    pub to: usize,
}

/// A song's lyrics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
    /// Every line has its time, so the lyrics can follow the song.
    pub synced: bool,
    /// Where they come from, to show with them: "Musixmatch", "LRCLIB".
    pub source: String,
    /// The words' times are the source's own (Musixmatch's or LRCLIB's word
    /// by word), not estimated.
    pub timed_words: bool,
    /// Their language, when the source says (ISO 639-1: "ja").
    pub language: Option<String>,
    /// The song on Musixmatch, whose people's translations can be asked
    /// for.
    pub musixmatch: Option<crate::musixmatch::Song>,
}

/// How long a syllable takes when a song's own pace cannot be read from
/// its lines, in milliseconds.
const DEFAULT_PACE_MS: f64 = 300.0;
/// Which of a song's lines give its pace: the 30% quickest. The time from
/// a line to the next holds its pauses as well as its singing, so the
/// quicker lines are nearer to how long a syllable is sung.
const PACE_QUANTILE: f64 = 0.3;
/// How many times that pace a line may take a syllable, at most.
const SLOWEST: f64 = 1.2;
/// How many syllables longer a line's last word is held: singers hold a
/// line's last note (in people's markings of 79 songs, its last word took
/// 28% of the line's singing, as the middle value).
const HELD_LAST: f64 = 2.0;

/// How much of our words must be in another source's lyrics for them to be
/// the same song's (of 1). Of LRCLIB's records for 100 songs, two of one
/// song share less in 1 pair of 80 (one of them translated or in Latin
/// letters, nearly always), two of different songs never this much.
const SAME_WORDS: f64 = 0.4;

/// Whether `ours` are the same song's words as `theirs` (another source's
/// lyrics for it): [`SAME_WORDS`] of our pairs of neighbouring words or
/// more are among theirs, whatever the capitals and punctuation, and
/// however each breaks them into lines (compared line by line, which was
/// the way before, 1 right pair in 19 failed). With nothing to compare,
/// they are taken to be. Musixmatch can hold another language's version
/// under the same name ("Idol", YOASOBI's アイドル sung in English), and
/// YouTube's own lyrics are always the song's.
pub fn same_words(ours: &Lyrics, theirs: &Lyrics) -> bool {
    let (ours, theirs) = (sung_words(ours), sung_words(theirs));
    if ours.is_empty() || theirs.is_empty() {
        return true;
    }
    let pairs = |words: &[String]| -> HashSet<(String, String)> {
        words
            .windows(2)
            .map(|pair| (pair[0].clone(), pair[1].clone()))
            .collect()
    };
    let (our_pairs, their_pairs) = (pairs(&ours), pairs(&theirs));
    if our_pairs.is_empty() {
        return theirs.contains(&ours[0]);
    }
    let shared = our_pairs.intersection(&their_pairs).count();
    shared as f64 >= our_pairs.len() as f64 * SAME_WORDS
}

/// The words of all the lines, in order, in small letters: each character
/// of Chinese, Japanese and Korean one of its own. "don't" is one word.
fn sung_words(lyrics: &Lyrics) -> Vec<String> {
    let mut words = Vec::new();
    for line in &lyrics.lines {
        let mut word = String::new();
        for c in line.text.chars().filter(|c| !matches!(c, '\'' | '’')) {
            if !c.is_alphanumeric() || is_cjk(c) {
                words.extend((!word.is_empty()).then(|| std::mem::take(&mut word)));
            }
            if is_cjk(c) {
                words.push(c.to_string());
            } else if c.is_alphanumeric() {
                word.extend(c.to_lowercase());
            }
        }
        words.extend((!word.is_empty()).then_some(word));
    }
    words
}

/// Whether `found` names the version asked for: a word in it that marks
/// another version ("Idol (English Version)" for "Idol", a remix, a live
/// recording) must be in the name asked for too.
pub(crate) fn same_version(asked: &str, found: &str) -> bool {
    const OTHER: [&str; 20] = [
        "english",
        "japanese",
        "korean",
        "chinese",
        "spanish",
        "french",
        "german",
        "italian",
        "portuguese",
        "remix",
        "live",
        "acoustic",
        "instrumental",
        "karaoke",
        "cover",
        "sped",
        "slowed",
        "nightcore",
        "reverb",
        "orchestral",
    ];
    let words = |name: &str| -> HashSet<String> {
        name.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (asked, found) = (words(asked), words(found));
    OTHER
        .iter()
        .all(|word| !found.contains(*word) || asked.contains(*word))
}

/// How one source's lines are timed against another's
/// ([`Starts::against`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Apart {
    /// How much later ours start than theirs, in milliseconds: the middle
    /// value of the lines both have.
    pub ms: f64,
    /// How far the lines are from that, in milliseconds: the middle value.
    pub spread: f64,
}

/// How many lines two sources must share for their times to be compared.
const COMPARED_LINES: usize = 5;

/// When each line is sung (every time it is), by its letters.
pub(crate) struct Starts(HashMap<String, Vec<u64>>);

impl Starts {
    pub fn of(lyrics: &Lyrics) -> Self {
        let mut starts: HashMap<String, Vec<u64>> = HashMap::new();
        for line in &lyrics.lines {
            let letters: String = line
                .text
                .chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect();
            if let Some(start) = line.start_ms
                && letters.chars().count() >= 4
            {
                starts.entry(letters).or_default().push(start);
            }
        }
        Self(starts)
    }

    /// How these are timed against `theirs`, by the lines both have, each
    /// sung as often in both. `None` when they share too few.
    pub fn against(&self, theirs: &Self) -> Option<Apart> {
        fn middle(values: &mut [f64]) -> f64 {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        }
        let mut late: Vec<f64> = self
            .0
            .iter()
            .filter_map(|(line, ours)| Some((ours, theirs.0.get(line)?)))
            .filter(|(ours, theirs)| ours.len() == theirs.len())
            .flat_map(|(ours, theirs)| ours.iter().zip(theirs))
            .map(|(ours, theirs)| *ours as f64 - *theirs as f64)
            .collect();
        if late.len() < COMPARED_LINES {
            return None;
        }
        let ms = middle(&mut late);
        let mut off: Vec<f64> = late.iter().map(|late| (late - ms).abs()).collect();
        Some(Apart {
            ms,
            spread: middle(&mut off),
        })
    }
}

/// How `ours` are timed against `theirs` ([`Starts::against`]).
fn apart(ours: &Lyrics, theirs: &Lyrics) -> Option<Apart> {
    Starts::of(ours).against(&Starts::of(theirs))
}

/// Lines timed with this much spread against another source's are timed
/// as steadily as people do; more, and one of the two is another
/// arrangement of the song.
const STEADY_MS: f64 = 400.0;
/// LRCLIB's words are taken when their lines are this near the best times
/// known, in milliseconds.
const WORDS_NEAR_MS: f64 = 500.0;
/// Musixmatch's words this far from the song's own lines, in milliseconds,
/// are timed to another cut of it.
const ANOTHER_CUT_MS: f64 = 1000.0;
/// How many of LRCLIB's records must be timed as its best one is for it to
/// tell that Musixmatch's times are another cut's.
const SURE: usize = 3;

/// What each source has for a song, to [`choose`] from.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    /// Musixmatch's, timed word by word.
    pub musixmatch: Option<Lyrics>,
    /// Musixmatch's song is by an artist of another name: its words are
    /// taken only when another source has them too.
    pub musixmatch_unsure: bool,
    /// YouTube Music's own: always the song's words, and its times when
    /// they have any.
    pub youtube: Option<Lyrics>,
    pub lrclib: Vec<Record>,
}

/// The best lyrics for a song: timed word by word (Musixmatch's, else
/// LRCLIB's), else by the line (YouTube Music's, else LRCLIB's), else
/// without times. A source is taken only when its words are the song's own
/// ([`same_words`] as YouTube's, or, without those, as LRCLIB's best), and
/// word times only when they fit the song's lines.
///
/// People's words on LRCLIB against the estimate ([`estimate_words`]),
/// each judged by another person's for the same song (28 songs): 0.20 s
/// from them on average, and 0.45 s.
pub fn choose(sources: Sources) -> Option<Lyrics> {
    let Sources {
        musixmatch,
        musixmatch_unsure,
        youtube,
        lrclib: mut records,
    } = sources;
    if let Some(own) = &youtube {
        records.retain(|r| lrclib::is_instrumental(&r.lyrics) || same_words(&r.lyrics, own));
    }
    let timed = lrclib::by_agreement(&records);
    let best = timed.first();
    let plain = records
        .iter()
        .filter(|r| !r.lyrics.synced)
        // Words before "Instrumental".
        .min_by(|a, b| {
            let rank = |r: &Record| (lrclib::is_instrumental(&r.lyrics), r.off);
            let ((a, a_off), (b, b_off)) = (rank(a), rank(b));
            a.cmp(&b).then(a_off.total_cmp(&b_off))
        })
        .map(|r| &r.lyrics);
    // The song's own times.
    let own_times = youtube.as_ref().filter(|own| own.synced);

    if let Some(mut words) = musixmatch {
        let judge = youtube
            .as_ref()
            .or(best.map(|(lyrics, _)| *lyrics))
            .or(plain.filter(|lyrics| !lrclib::is_instrumental(lyrics)));
        let song = match judge {
            Some(theirs) => same_words(&words, theirs),
            None => !musixmatch_unsure,
        };
        let times = own_times.or(best
            .filter(|(_, agree)| *agree >= SURE)
            .map(|(lyrics, _)| *lyrics));
        let cut = times
            .and_then(|theirs| apart(&words, theirs))
            .filter(|apart| apart.ms.abs() >= ANOTHER_CUT_MS);
        match cut {
            _ if !song => log::info!("Musixmatch's lyrics are another version's"),
            None => return Some(words),
            // The same singing, later or earlier: its words, moved.
            Some(cut) if cut.spread <= STEADY_MS => {
                log::info!("Musixmatch's lyrics are {:.0} ms off: moved", cut.ms);
                move_by(&mut words, -cut.ms);
                return Some(words);
            }
            Some(_) => log::info!("Musixmatch's lyrics are timed to another cut of the song"),
        }
    }
    let fits = |lyrics: &Lyrics| match own_times.or(best.map(|(lyrics, _)| *lyrics)) {
        Some(times) if times == lyrics => true,
        Some(times) => apart(lyrics, times)
            .is_some_and(|d| d.ms.abs() <= WORDS_NEAR_MS && d.spread <= STEADY_MS),
        None => true,
    };
    let by_word = timed
        .iter()
        .map(|(lyrics, _)| *lyrics)
        .find(|lyrics| lyrics.timed_words && fits(lyrics));
    let chosen = by_word
        .or(own_times)
        .or(best.map(|(lyrics, _)| *lyrics))
        .or(youtube.as_ref())
        .or(plain)
        .cloned();
    if let Some(chosen) = &chosen {
        log::info!(
            "lyrics from {} ({}), of {} timings on LRCLIB",
            chosen.source,
            match (chosen.timed_words, chosen.synced) {
                (true, _) => "each word timed",
                (_, true) => "each line timed",
                _ => "not timed",
            },
            timed.len()
        );
    }
    chosen
}

/// Moves every time in `lyrics` by `ms` (never before the song's start).
fn move_by(lyrics: &mut Lyrics, ms: f64) {
    let moved = |at: &mut u64| *at = (*at as f64 + ms).max(0.0).round() as u64;
    for line in &mut lyrics.lines {
        line.start_ms.iter_mut().for_each(moved);
        line.end_ms.iter_mut().for_each(moved);
        for word in &mut line.words {
            moved(&mut word.start_ms);
            moved(&mut word.end_ms);
        }
    }
}

/// A pause this long between two lines, in milliseconds, shows as a line
/// of its own (♪), as YouTube Music's lyrics have.
const BREAK_MS: u64 = 4000;

/// `lines` timed word by word, each long pause between two of them a line
/// of its own.
pub(crate) fn with_breaks(lines: Vec<LyricLine>) -> Vec<LyricLine> {
    let mut all: Vec<LyricLine> = Vec::with_capacity(lines.len());
    for line in lines {
        if let Some(before) = all.last()
            && let (Some(end), Some(start)) = (before.end_ms, line.start_ms)
            && start.saturating_sub(end) >= BREAK_MS
            && !before.text.is_empty()
            && !line.text.is_empty()
        {
            all.push(LyricLine {
                start_ms: Some(end),
                end_ms: Some(start),
                ..LyricLine::default()
            });
        }
        all.push(line);
    }
    all
}

/// Gives each timed line without word times estimated ones, so its words
/// light one after another as it is sung (the lyrics of every source but
/// Musixmatch's word by word are timed by the line only). A line's time is
/// shared among its words by their syllables (a character each in
/// Chinese, Japanese and Korean), its last word held [`HELD_LAST`]
/// syllables longer, sung at the song's own pace ([`PACE_QUANTILE`],
/// [`SLOWEST`]), so a line before a long pause is not drawn out over it,
/// and until the next line starts at most.
///
/// Measured against JamendoLyrics (79 songs in English, German, French and
/// Spanish, each word's time marked by people), given each line's start:
/// words start 0.335 s from the singing on average, 60% of them within a
/// quarter of a second (the even share of nine tenths of the time to the
/// next line, before: 0.366 s, 57%). Text alone can do little better:
/// knowing when each line's singing ends, words still start 0.24 s off.
pub fn estimate_words(lines: &mut [LyricLine]) {
    let units: Vec<Vec<Unit>> = lines.iter().map(|line| units(&line.text)).collect();
    let weight = |units: &[Unit]| units.iter().map(|u| u.weight).sum::<f64>();
    // Milliseconds a syllable takes, line by line.
    let mut paces: Vec<f64> = lines
        .iter()
        .zip(&units)
        .filter_map(|(line, units)| {
            let time = line.end_ms?.checked_sub(line.start_ms?)? as f64;
            let weight = weight(units);
            (weight >= 3.0 && (500.0..=15_000.0).contains(&time)).then(|| time / weight)
        })
        .collect();
    paces.sort_by(f64::total_cmp);
    let pace = paces
        .get((paces.len() as f64 * PACE_QUANTILE) as usize)
        .copied()
        .unwrap_or(DEFAULT_PACE_MS);
    for (line, units) in lines.iter_mut().zip(units) {
        let total = weight(&units);
        let Some(start) = line.start_ms else {
            continue;
        };
        if !line.words.is_empty() || total <= 0.0 {
            continue;
        }
        let room = line
            .end_ms
            .map_or(f64::INFINITY, |end| end.saturating_sub(start) as f64);
        let length = (total * pace * SLOWEST).min(room).max(1.0);
        // The line's time in shares: a syllable each, and the last word's
        // hold.
        let shares = total + HELD_LAST;
        let at = |done: f64| start + (length * done / shares).round() as u64;
        let last = units.len() - 1;
        let mut done = 0.0;
        line.words = units
            .iter()
            .enumerate()
            .map(|(k, unit)| {
                let start_ms = at(done);
                done += unit.weight;
                if k == last {
                    done += HELD_LAST;
                }
                Word {
                    start_ms,
                    end_ms: at(done),
                    from: unit.from,
                    to: unit.to,
                }
            })
            .collect();
    }
}

/// A word to light, where it is in its line (bytes), and about how long it
/// takes to sing (its syllables).
#[derive(Debug, PartialEq)]
struct Unit {
    from: usize,
    to: usize,
    weight: f64,
}

/// A line's words: each run of letters between spaces, and each character
/// of Chinese, Japanese and Korean (written without spaces). Punctuation
/// on its own, and theirs (。「」), goes with the word before it (or,
/// first in the line, the word after it).
fn units(text: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    // Where punctuation that opens the line starts.
    let mut opening: Option<usize> = None;
    let mut add = |units: &mut Vec<Unit>, from: usize, to: usize, weight: f64| {
        if weight > 0.0 {
            units.push(Unit {
                from: opening.take().unwrap_or(from),
                to,
                weight,
            });
        } else if let Some(last) = units.last_mut() {
            last.to = to;
        } else {
            opening = opening.or(Some(from));
        }
    };
    let mut word: Option<(usize, usize)> = None;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        let cjk_mark = is_cjk_mark(c);
        if c.is_whitespace() || is_cjk(c) || cjk_mark {
            if let Some((from, to)) = word.take() {
                add(&mut units, from, to, syllables(&text[from..to]));
            }
            if is_cjk(c) {
                add(&mut units, i, end, 1.0);
            } else if cjk_mark {
                add(&mut units, i, end, 0.0);
            }
        } else {
            word = Some(word.map_or((i, end), |(from, _)| (from, end)));
        }
    }
    if let Some((from, to)) = word {
        add(&mut units, from, to, syllables(&text[from..to]));
    }
    units
}

/// About how many syllables a word has: its groups of vowels, in the
/// Latin, Greek and Cyrillic alphabets; a third of its letters in other
/// scripts. None for punctuation.
fn syllables(word: &str) -> f64 {
    let letters: Vec<char> = word
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    if letters.is_empty() {
        return 0.0;
    }
    let (mut groups, mut in_vowel, mut alphabet) = (0, false, false);
    for &c in &letters {
        let vowel = is_vowel(c);
        if vowel && !in_vowel {
            groups += 1;
        }
        in_vowel = vowel;
        let code = c as u32;
        alphabet |= c.is_alphabetic() && (code < 0x0530 || (0x1E00..0x2000).contains(&code));
    }
    // A silent "e" at the end, as in English "love" and "time" (not
    // "little").
    if let [.., before, 'e'] = letters[..]
        && groups > 1
        && !is_vowel(before)
        && before != 'l'
    {
        groups -= 1;
    }
    if alphabet {
        groups.max(1) as f64
    } else {
        (letters.len() as f64 / 3.0).max(1.0)
    }
}

/// A vowel of the Latin, Greek or Cyrillic alphabet, with or without its
/// marks.
fn is_vowel(c: char) -> bool {
    const VOWELS: &str = "aeiouyàáâãäåæèéêëìíîïòóôõöøùúûüýÿœāăąēĕėęěīĭįıōŏőūŭůűųơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹαεηιουωάέήίόύώϊϋΐΰаеёиоуыэюяіїєў";
    c.to_lowercase().any(|lower| VOWELS.contains(lower))
}

/// Chinese, Japanese and Korean punctuation (。、「」！), and their
/// spaces.
fn is_cjk_mark(c: char) -> bool {
    matches!(c as u32, 0x3000..=0x303F | 0xFE30..=0xFE4F | 0xFF00..=0xFF65) && !c.is_alphanumeric()
}

/// Chinese, Japanese or Korean, sung a character at a time.
fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF // Hiragana, Katakana
        | 0x31F0..=0x31FF // Katakana's small letters
        | 0x3400..=0x4DBF // Han, extension A
        | 0x4E00..=0x9FFF // Han
        | 0xAC00..=0xD7AF // Hangul
        | 0xF900..=0xFAFF // Han, compatibility
        | 0xFF66..=0xFF9F // half-width Katakana
        | 0x20000..=0x2FFFF) // Han, extensions B on
}

/// Reads LRC text: lines that start with their times (`[mm:ss.xx]`,
/// `[mm:ss.xxx]` or `[mm:ss]`, several for a line sung more than once).
/// Tags such as `[ar:Artist]` are skipped, except `[offset:...]`, which
/// moves every line. Lines come out in time order, each ending when the
/// next starts (two at the same time, sung together or one the other's
/// translation, both when the one after them starts); a time with no words (a pause) is kept as an empty line.
/// Text without any times comes out as lines without times.
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut offset_ms: i64 = 0;
    let mut timed: Vec<(u64, String)> = Vec::new();
    let mut untimed: Vec<String> = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        let mut tagged = false;
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = rest[1..end].trim();
            if let Some(ms) = lrc_time(tag) {
                times.push(ms);
            } else if let Some((name, value)) = tag.split_once(':')
                && is_tag_name(name)
            {
                if name.eq_ignore_ascii_case("offset") {
                    offset_ms = value.trim().parse().unwrap_or(0);
                }
            } else {
                // "[Chorus]": words, not a tag.
                break;
            }
            tagged = true;
            rest = rest[end + 1..].trim_start();
        }
        let words = rest.trim();
        if !times.is_empty() {
            timed.extend(times.into_iter().map(|t| (t, words.to_string())));
        } else if !tagged && !words.is_empty() {
            untimed.push(words.to_string());
        }
    }
    if timed.is_empty() {
        return untimed
            .into_iter()
            .map(|text| LyricLine {
                text,
                ..LyricLine::default()
            })
            .collect();
    }
    // Stable: lines at the same time keep the file's order.
    timed.sort_by_key(|(t, _)| *t);
    // A positive offset shows the lyrics earlier.
    let starts: Vec<u64> = timed
        .iter()
        .map(|(t, _)| (*t as i64).saturating_sub(offset_ms).max(0) as u64)
        .collect();
    timed
        .into_iter()
        .enumerate()
        .map(|(i, (_, text))| LyricLine {
            start_ms: Some(starts[i]),
            end_ms: starts[i..].iter().find(|s| **s > starts[i]).copied(),
            text,
            words: Vec::new(),
        })
        .collect()
}

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx` or `mm:ss.xxx` (some files write
/// `mm:ss:xx`) in milliseconds.
fn lrc_time(tag: &str) -> Option<u64> {
    let number = |s: &str| -> Option<u64> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    };
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, fraction) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    let minutes = number(minutes.trim())?;
    let seconds = number(seconds)?;
    let millis = if fraction.is_empty() {
        0
    } else {
        number(fraction)?;
        // Tenths, hundredths or thousandths of a second; finer is cut.
        let digits = &fraction[..fraction.len().min(3)];
        number(digits)? * 10u64.pow(3 - digits.len() as u32)
    };
    minutes
        .checked_mul(60_000)?
        .checked_add(seconds.checked_mul(1000)?)?
        .checked_add(millis)
}

/// `ar`, `ti`, `length`, `#`: the name of an LRC tag.
fn is_tag_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic() || c == '#')
}

/// Lyrics without times, a line each. Blank lines between verses are
/// kept; those before and after the lyrics are not.
pub(crate) fn plain_lines(text: &str) -> Vec<LyricLine> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let first = lines.iter().position(|l| !l.is_empty());
    let last = lines.iter().rposition(|l| !l.is_empty());
    let (Some(first), Some(last)) = (first, last) else {
        return Vec::new();
    };
    lines[first..=last]
        .iter()
        .map(|l| LyricLine {
            text: l.to_string(),
            ..LyricLine::default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: u64, end: Option<u64>, text: &str) -> LyricLine {
        LyricLine {
            start_ms: Some(start),
            end_ms: end,
            text: text.into(),
            words: Vec::new(),
        }
    }

    /// The words a line was split into.
    fn words_of(line: &LyricLine) -> Vec<&str> {
        line.words
            .iter()
            .map(|w| &line.text[w.from..w.to])
            .collect()
    }

    #[test]
    fn a_lines_words_by_their_syllables_and_scripts() {
        let pieces = |text: &str| -> Vec<(String, f64)> {
            units(text)
                .into_iter()
                .map(|u| (text[u.from..u.to].to_string(), u.weight))
                .collect()
        };
        assert_eq!(
            pieces("Beautiful day, isn't it?"),
            [
                ("Beautiful".into(), 3.0),
                ("day,".into(), 1.0),
                ("isn't".into(), 1.0),
                ("it?".into(), 1.0)
            ]
        );
        // Punctuation alone goes with the word before; first in the line,
        // with the one after.
        assert_eq!(
            pieces("— oh — yeah"),
            [("— oh —".into(), 1.0), ("yeah".into(), 1.0)]
        );
        // A character at a time in Japanese, its punctuation with the one
        // before it; Latin words among them as words.
        assert_eq!(
            pieces("君の名は。Love"),
            [
                ("君".into(), 1.0),
                ("の".into(), 1.0),
                ("名".into(), 1.0),
                ("は。".into(), 1.0),
                ("Love".into(), 1.0)
            ]
        );
        assert_eq!(
            pieces("「愛して」る"),
            [
                ("「愛".into(), 1.0),
                ("し".into(), 1.0),
                ("て」".into(), 1.0),
                ("る".into(), 1.0)
            ]
        );
        assert_eq!(
            pieces("사랑해 Привет"),
            [
                ("사".into(), 1.0),
                ("랑".into(), 1.0),
                ("해".into(), 1.0),
                ("Привет".into(), 2.0)
            ]
        );
        assert!(pieces("").is_empty() && pieces("♪").is_empty() && pieces(" ... ").is_empty());
    }

    /// Estimated words follow one another through the line, by their
    /// syllables, the last held longer, at the song's pace: a line before
    /// a long pause is not drawn out over it, and no line runs into the
    /// next.
    #[test]
    fn words_are_estimated_at_the_songs_pace() {
        let mut lines = vec![
            line(10_000, Some(13_000), "Hold on, hold on, the night is young"),
            line(13_000, Some(16_000), "A thousand lights and only one"),
            // Then a long pause.
            line(16_000, Some(40_000), "Such a beautiful day"),
            line(40_000, Some(40_400), "Quick words here"),
            line(40_400, None, "The end"),
            line(41_000, Some(42_000), ""),
        ];
        estimate_words(&mut lines);
        assert_eq!(
            words_of(&lines[0]),
            ["Hold", "on,", "hold", "on,", "the", "night", "is", "young"]
        );
        for line in &lines[..5] {
            let words = &line.words;
            let start = line.start_ms.unwrap();
            assert_eq!(words[0].start_ms, start);
            // Each word starts as the one before it ends.
            for pair in words.windows(2) {
                assert_eq!(pair[0].end_ms, pair[1].start_ms);
                assert!(pair[0].start_ms < pair[0].end_ms);
            }
            let end = words.last().unwrap().end_ms;
            if let Some(next) = line.end_ms {
                assert!(end <= next, "{}", line.text);
            }
        }
        // "beautiful" (three syllables) takes three times as long as "a"
        // (one); "day", the last word, as long again: it is held.
        let length = |w: &Word| w.end_ms - w.start_ms;
        let words = &lines[2].words;
        let (a, beautiful, day) = (&words[1], &words[2], &words[3]);
        assert!(length(beautiful).abs_diff(3 * length(a)) <= 2);
        assert!(length(day).abs_diff(3 * length(a)) <= 2);
        // A quick line runs until the next starts, not further.
        assert_eq!(lines[3].words.last().unwrap().end_ms, 40_400);
        // Before the pause, the line takes about what a line of its size
        // takes elsewhere in the song, not the 24 seconds to the next.
        assert!(lines[2].words.last().unwrap().end_ms < 16_000 + 3_000);
        // A line without words has none to light.
        assert!(lines[5].words.is_empty());
        // Words given by the source are left as they are.
        let mut given = vec![LyricLine {
            words: vec![Word {
                start_ms: 1,
                end_ms: 2,
                from: 0,
                to: 2,
            }],
            ..line(0, Some(5_000), "Hi there")
        }];
        estimate_words(&mut given);
        assert_eq!(given[0].words.len(), 1);
    }

    #[test]
    fn the_same_songs_words_or_another_versions() {
        let lyrics = |lines: &[&str]| Lyrics {
            lines: lines.iter().map(|text| line(0, None, text)).collect(),
            ..Lyrics::default()
        };
        let original = lyrics(&["夜空に星が光る", "", "君の声が聞こえる", "♪"]);
        let english = lyrics(&["Stars shine in the night sky", "I can hear your voice"]);
        assert!(!same_words(&english, &original));
        // Capitals, spaces and punctuation aside, the same.
        let youtube = lyrics(&[
            "Hold on, hold on",
            "The night is young",
            "A thousand lights",
        ]);
        let musixmatch = lyrics(&[
            "Hold on hold on",
            "the night is young!",
            "A thousand lights",
        ]);
        assert!(same_words(&musixmatch, &youtube));
        // Half is enough (a line split another way).
        let split = lyrics(&["Hold on, hold on, the night is young", "A thousand lights"]);
        assert!(same_words(&split, &youtube));
        assert!(same_words(&english, &lyrics(&[])));
    }

    /// The same words broken into lines another way are the song's: line by
    /// line none of these were the same.
    #[test]
    fn the_same_words_however_they_are_broken() {
        let lyrics = |lines: &[&str]| Lyrics {
            lines: lines.iter().map(|text| line(0, None, text)).collect(),
            ..Lyrics::default()
        };
        let whole = lyrics(&[
            "Paper planes tonight, over the harbour lights",
            "Nobody knows where they don't land",
        ]);
        let split = lyrics(&[
            "Paper planes tonight",
            "Over the harbour lights",
            "Nobody knows",
            "Where they don’t land",
        ]);
        assert!(same_words(&split, &whole) && same_words(&whole, &split));
        assert!(same_words(
            &lyrics(&["夜空に星が", "光る"]),
            &lyrics(&["夜空に 星が光る"])
        ));
        // In Latin letters, or common words alone, they are not.
        assert!(!same_words(
            &lyrics(&["yozora ni hoshi ga"]),
            &lyrics(&["夜空に星が"])
        ));
        let other = lyrics(&["I know you know the way", "You and I tonight"]);
        assert!(!same_words(&other, &whole));
        // One word is a song's words too.
        assert!(same_words(&lyrics(&["Yeah"]), &lyrics(&["Oh, yeah"])));
        assert!(!same_words(&lyrics(&["Yeah"]), &lyrics(&["Oh no"])));
    }

    const SONG: [&str; 6] = [
        "Paper planes tonight",
        "Over the harbour lights",
        "Nobody knows",
        "Where they will land",
        "Until the morning",
        "Folded by hand",
    ];

    /// The made-up song, a line every four seconds, `late` ms late.
    fn song(source: &str, late: u64, by_word: bool) -> Lyrics {
        let mut lines: Vec<LyricLine> = SONG
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let start = 10_000 + 4_000 * i as u64 + late;
                line(start, Some(start + 4_000), text)
            })
            .collect();
        if by_word {
            estimate_words(&mut lines);
        }
        Lyrics {
            lines,
            synced: true,
            source: source.into(),
            timed_words: by_word,
            ..Lyrics::default()
        }
    }

    fn plain(source: &str, lines: &[&str]) -> Lyrics {
        Lyrics {
            lines: plain_lines(&lines.join("\n")),
            source: source.into(),
            ..Lyrics::default()
        }
    }

    fn on_lrclib(lyrics: Lyrics) -> Record {
        Record { lyrics, off: 0.5 }
    }

    /// What is chosen: its source, whether by word, and its first start.
    fn chosen(sources: Sources) -> Option<(String, bool, Option<u64>)> {
        choose(sources).map(|l| (l.source, l.timed_words, l.lines[0].start_ms))
    }

    #[test]
    fn word_times_come_first_then_the_songs_own_lines() {
        let youtube = Some(song("YouTube", 0, false));
        // Musixmatch's words, then LRCLIB's, then YouTube's lines.
        let mut sources = Sources {
            musixmatch: Some(song("Musixmatch", 100, true)),
            youtube: youtube.clone(),
            lrclib: vec![
                on_lrclib(song("LRCLIB", 50, false)),
                on_lrclib(song("LRCLIB", 120, true)),
            ],
            ..Sources::default()
        };
        let is = |source: &str, by_word, at| Some((source.to_string(), by_word, Some(at)));
        assert_eq!(chosen(sources.clone()), is("Musixmatch", true, 10_100));
        sources.musixmatch = None;
        assert_eq!(chosen(sources.clone()), is("LRCLIB", true, 10_120));
        // LRCLIB's words timed to another cut: the song's own lines.
        sources.lrclib = vec![on_lrclib(song("LRCLIB", 900, true))];
        assert_eq!(chosen(sources.clone()), is("YouTube", false, 10_000));
        // Without YouTube's times: LRCLIB's, the ones most agree on.
        sources.youtube = Some(plain("YouTube", &SONG));
        sources.lrclib.push(on_lrclib(song("LRCLIB", 60, false)));
        sources.lrclib.push(on_lrclib(song("LRCLIB", 0, false)));
        assert_eq!(chosen(sources.clone()), is("LRCLIB", false, 10_060));
        sources.lrclib.clear();
        assert_eq!(chosen(sources.clone()).unwrap().0, "YouTube");
        assert_eq!(chosen(Sources::default()), None);
        // Instrumental only when nothing has words.
        let instrumental = Record {
            lyrics: plain("LRCLIB", &["♪ Instrumental ♪"]),
            off: 0.0,
        };
        sources.lrclib = vec![instrumental.clone()];
        assert_eq!(chosen(sources).unwrap().0, "YouTube");
        let alone = Sources {
            lrclib: vec![instrumental, on_lrclib(plain("LRCLIB", &SONG))],
            ..Sources::default()
        };
        assert_eq!(choose(alone).unwrap().lines.len(), 6);
    }

    /// YouTube's words are always the song's: another song's on LRCLIB are
    /// left out, and do not judge Musixmatch's.
    #[test]
    fn another_songs_words_are_left_out() {
        let other = |by_word| {
            let mut other = song("LRCLIB", 0, by_word);
            for line in &mut other.lines {
                line.text = "Something else is sung here".into();
                line.words.clear();
            }
            other
        };
        let mut sources = Sources {
            musixmatch: Some(song("Musixmatch", 0, true)),
            youtube: Some(plain("YouTube", &SONG)),
            lrclib: vec![on_lrclib(other(true)), on_lrclib(other(false))],
            ..Sources::default()
        };
        assert_eq!(chosen(sources.clone()).unwrap().0, "Musixmatch");
        sources.musixmatch = None;
        let shown = choose(sources).unwrap();
        assert!(shown.source == "YouTube" && !shown.synced);
        // Another version on Musixmatch: the song's own.
        let english = Sources {
            musixmatch: Some(Lyrics {
                source: "Musixmatch".into(),
                ..other(true)
            }),
            youtube: Some(song("YouTube", 0, false)),
            ..Sources::default()
        };
        assert_eq!(chosen(english).unwrap().0, "YouTube");
        // Another artist's song of that name, with nothing to tell by.
        let mut unsure = Sources {
            musixmatch: Some(song("Musixmatch", 0, true)),
            musixmatch_unsure: true,
            ..Sources::default()
        };
        assert_eq!(chosen(unsure.clone()), None);
        unsure.lrclib = vec![on_lrclib(song("LRCLIB", 0, false))];
        assert_eq!(chosen(unsure).unwrap().0, "Musixmatch");
    }

    /// Musixmatch's words timed to another cut of the song (its first note
    /// later) are moved to where the song's own lines are.
    #[test]
    fn words_timed_to_another_cut_are_moved() {
        let words = song("Musixmatch", 2_500, true);
        let word = words.lines[1].words[2];
        let sources = |youtube, lrclib| Sources {
            musixmatch: Some(words.clone()),
            youtube,
            lrclib,
            ..Sources::default()
        };
        let moved = choose(sources(Some(song("YouTube", 0, false)), Vec::new())).unwrap();
        assert!(moved.source == "Musixmatch" && moved.timed_words);
        assert_eq!(moved.lines[0].start_ms, Some(10_000));
        assert_eq!(moved.lines[1].words[2].start_ms, word.start_ms - 2_500);
        assert_eq!(moved.lines[1].words[2].end_ms, word.end_ms - 2_500);
        // One of LRCLIB's alone does not tell; four that agree do.
        let one = vec![on_lrclib(song("LRCLIB", 0, false))];
        let left = choose(sources(None, one)).unwrap();
        assert_eq!(left.lines[0].start_ms, Some(12_500));
        let four = (0..4).map(|k| on_lrclib(song("LRCLIB", k * 10, false)));
        let moved = choose(sources(None, four.collect())).unwrap();
        assert!(moved.lines[0].start_ms.unwrap().abs_diff(10_000) <= 30);
        // Lines sung elsewhere altogether: the song's own.
        let mut odd = song("YouTube", 0, false);
        for (i, line) in odd.lines.iter_mut().enumerate() {
            line.start_ms = Some(3_000 * (i * i) as u64);
        }
        assert_eq!(chosen(sources(Some(odd), Vec::new())).unwrap().0, "YouTube");
    }

    #[test]
    fn lrc_times_tags_and_order() {
        let lines = parse_lrc(
            "\u{feff}[ar:Someone]\n[ti:A song]\n[length: 03:20]\n\n\
             [00:12.34]First\r\n\
             [00:15.5] Second \n\
             [00:20.123][01:02.00]Twice\n\
             [00:30]\n\
             [00:31:50]Colon\n\
             [01:00.00][Chorus] words\n",
        );
        assert_eq!(
            lines,
            [
                line(12_340, Some(15_500), "First"),
                line(15_500, Some(20_123), "Second"),
                line(20_123, Some(30_000), "Twice"),
                // A pause: it ends the line before on time.
                line(30_000, Some(31_500), ""),
                line(31_500, Some(60_000), "Colon"),
                line(60_000, Some(62_000), "[Chorus] words"),
                line(62_000, None, "Twice"),
            ]
        );
    }

    #[test]
    fn lrc_offset_and_odd_input() {
        // A positive offset shows lines earlier, never before the start.
        let lines = parse_lrc("[offset:+500]\n[00:00.20]Early\n[00:01.00]Late");
        assert_eq!(
            lines,
            [line(0, Some(500), "Early"), line(500, None, "Late")]
        );
        // Words without any times: lines without times.
        let plain = parse_lrc("One\n\nTwo\n[ar:Tag]");
        assert_eq!(plain.len(), 2);
        assert!(plain.iter().all(|l| l.start_ms.is_none()));
        assert_eq!(plain[1].text, "Two");
        assert!(parse_lrc("").is_empty());
        // Not times: words.
        assert_eq!(parse_lrc("[1:2x]Hey")[0].text, "[1:2x]Hey");
        assert_eq!(lrc_time("99999999999999999:00"), None);
        assert_eq!(lrc_time("02:03.4"), Some(123_400));
        assert_eq!(lrc_time("02:03.4567"), Some(123_456));
    }

    #[test]
    fn plain_text_keeps_verse_gaps() {
        let lines = plain_lines("\n  One\nTwo  \n\nThree\n\n");
        let words: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(words, ["One", "Two", "", "Three"]);
        assert!(plain_lines(" \n ").is_empty());
    }
}
