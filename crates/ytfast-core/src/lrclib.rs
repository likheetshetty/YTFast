//! LRCLIB (lrclib.net): a free and open lyrics database its users fill, for
//! any app to ask, without an account.
//!
//! It holds most songs many times over (each release, each person's own
//! timing), and the times differ: of 100 well-known songs, the record
//! nearest the song's length was timed more than half a second off the
//! others in one of seven, and nearly five seconds off in one. So YTFast
//! reads all the records one search brings and takes the timing most of
//! them agree on ([`by_agreement`]).
//!
//! Many records also have a file with each word timed, in LRCLIB's own
//! format (Lyricsfile, YAML: [`lines_with_words`]). It is another timing
//! than the record's LRC text, by the line: a fifth of them were more than
//! 0.3 s off what most LRC texts say. So the two are compared as any two
//! records are.

use serde_json::Value;

use crate::lyrics::{
    LyricLine, Lyrics, Starts, Word, parse_lrc, plain_lines, same_version, with_breaks,
};
use crate::redact;

const LRCLIB: &str = "https://lrclib.net/api";
/// LRCLIB asks apps to say who they are (and YTFast says so to Google
/// Translate too).
pub(crate) const USER_AGENT: &str = "YTFast (https://github.com/likheetshetty/YTFast)";
/// How far a record's length may be from the song's, in seconds.
const CLOSE_ENOUGH_SECONDS: f64 = 5.0;
/// Records this near the song's length are the same recording as a rule.
/// Of those further off a third are timed more than a second apart from
/// them (of the nearer ones, one in fourteen), so they are neither chosen
/// nor counted while there are nearer ones.
const SAME_LENGTH_SECONDS: f64 = 2.0;
/// Two records agree when their lines are this near each other, in
/// milliseconds.
const AGREE_MS: f64 = 300.0;
/// The most a record can differ from another in the count, in milliseconds:
/// far off is wrong, however far.
const FAR_MS: f64 = 1000.0;
/// The shortest a line's last word lights, in milliseconds: many records
/// give it no length of its own.
const SHORTEST_LAST_MS: u64 = 300;
/// The one line shown for a song without words.
const INSTRUMENTAL: &str = "♪ Instrumental ♪";

/// One timing of a song on LRCLIB (a record can hold two: by the word and
/// by the line), or its words without times.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub lyrics: Lyrics,
    /// How far the record's length is from the song's, in seconds.
    pub off: f64,
}

/// A song's records on LRCLIB of about its length: those a search by title
/// and artist finds (LRCLIB compares both itself). Only when none of them
/// is timed, the one record LRCLIB has for exactly this song too (title,
/// artist, album and length). Empty when LRCLIB has nothing for the song.
pub async fn find(
    http: &reqwest::Client,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_secs: Option<f64>,
) -> Result<Vec<Record>, String> {
    let duration = duration_secs.filter(|s| s.is_finite() && *s > 0.0);
    let mut query = vec![
        ("track_name", title.to_string()),
        ("artist_name", artist.to_string()),
    ];
    let (mut found, refused) = match ask(http, "search", &query).await? {
        (200, results) => (records(results.as_ref(), title, duration), None),
        (status, _) => (Vec::new(), Some(status)),
    };
    let enough = |record: &Record| record.lyrics.synced || is_instrumental(&record.lyrics);
    if found.iter().any(enough) {
        return Ok(found);
    }
    if let Some(album) = album.filter(|a| !a.trim().is_empty()) {
        query.push(("album_name", album.to_string()));
    }
    if let Some(seconds) = duration {
        query.push(("duration", (seconds.round() as u64).to_string()));
    }
    match ask(http, "get", &query).await {
        Ok((200, Some(exact))) => found.extend(record(&exact, title, duration)),
        // The search's words are better than nothing.
        _ if !found.is_empty() => {}
        Err(e) => return Err(e),
        // Not found, or not enough to look it up by.
        Ok((200 | 400 | 404, _)) => {
            if let Some(status) = refused {
                return Err(format!("LRCLIB answered with HTTP {status}"));
            }
        }
        Ok((status, _)) => return Err(format!("LRCLIB answered with HTTP {status}")),
    }
    Ok(found)
}

/// One LRCLIB request: its HTTP status, and its JSON when it succeeded.
async fn ask(
    http: &reqwest::Client,
    path: &str,
    query: &[(&str, String)],
) -> Result<(u16, Option<Value>), String> {
    let failed =
        |e: reqwest::Error| format!("could not reach LRCLIB: {}", redact::urls(&e.to_string()));
    let response = http
        .get(format!("{LRCLIB}/{path}"))
        .query(query)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .send()
        .await
        .map_err(failed)?;
    let status = response.status().as_u16();
    if status != 200 {
        return Ok((status, None));
    }
    let text = response.text().await.map_err(failed)?;
    Ok((status, serde_json::from_str(&text).ok()))
}

/// The search results that can be the song, in LRCLIB's order.
fn records(results: Option<&Value>, title: &str, duration: Option<f64>) -> Vec<Record> {
    results
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|result| record(result, title, duration))
        .collect()
}

/// What one of LRCLIB's records has, when it can be the song: of about its
/// length, and not another version of it by its name (a remix, a live
/// recording).
fn record(value: &Value, title: &str, duration: Option<f64>) -> Vec<Record> {
    let name = value.get("trackName").and_then(Value::as_str);
    let another = name.is_some_and(|name| !same_version(title, name));
    let length = value.get("duration").and_then(Value::as_f64);
    let off = match (duration, length) {
        (Some(seconds), Some(length)) => (length - seconds).abs(),
        (Some(_), None) => f64::INFINITY,
        (None, _) => 0.0,
    };
    if another || off > CLOSE_ENOUGH_SECONDS {
        return Vec::new();
    }
    [by_word(value), by_line(value)]
        .into_iter()
        .flatten()
        .map(|lyrics| Record { lyrics, off })
        .collect()
}

/// `lines` as LRCLIB's lyrics.
fn lyrics(lines: Vec<LyricLine>, synced: bool, timed_words: bool) -> Option<Lyrics> {
    (!lines.is_empty()).then(|| Lyrics {
        lines,
        synced,
        timed_words,
        source: "LRCLIB".to_string(),
        ..Lyrics::default()
    })
}

/// A record's lyrics timed word by word, when it has them.
fn by_word(record: &Value) -> Option<Lyrics> {
    let has_words = record.get("hasWordSync").and_then(Value::as_bool);
    let file = record.get("lyricsfile").and_then(Value::as_str);
    lyrics(
        lines_with_words(file.filter(|_| has_words == Some(true))?)?,
        true,
        true,
    )
}

/// A record's lyrics timed by the line, else plain ones, and one
/// "♪ Instrumental ♪" line for a song without words. `None` when it has
/// none.
fn by_line(record: &Value) -> Option<Lyrics> {
    let words = |key: &str| record.get(key).and_then(Value::as_str);
    if record.get("instrumental").and_then(Value::as_bool) == Some(true) {
        return lyrics(plain_lines(INSTRUMENTAL), false, false);
    }
    if let Some(timed) = words("syncedLyrics") {
        let lines = parse_lrc(timed);
        if lines.iter().all(|l| l.start_ms.is_some())
            && let Some(timed) = lyrics(lines, true, false)
        {
            return Some(timed);
        }
    }
    lyrics(plain_lines(words("plainLyrics")?), false, false)
}

/// Whether `lyrics` is the one line LRCLIB's lyrics are for a song
/// without words.
pub(crate) fn is_instrumental(lyrics: &Lyrics) -> bool {
    matches!(&lyrics.lines[..], [line] if line.text == INSTRUMENTAL)
}

/// The timed records, the best timed first, each with how many of the
/// others are timed as it is (within [`AGREE_MS`]). People time songs one
/// by one, so those that agree are right, and one apart from the rest is
/// not, whatever its length says. Copies of one timing count once.
///
/// Measured on LRCLIB's records for 85 songs, chosen from one half of a
/// song's records and judged by the other: more than half a second off for
/// 11% of songs (17% by the nearest length, as before), more than a second
/// for 3% (6%).
pub fn by_agreement(records: &[Record]) -> Vec<(&Lyrics, usize)> {
    let mut timed: Vec<&Record> = Vec::new();
    for record in records.iter().filter(|r| r.lyrics.synced) {
        let starts = |r: &Record| -> Vec<Option<u64>> {
            r.lyrics.lines.iter().map(|line| line.start_ms).collect()
        };
        match timed.iter_mut().find(|kept| starts(kept) == starts(record)) {
            Some(kept) if !kept.lyrics.timed_words && record.lyrics.timed_words => *kept = record,
            Some(_) => {}
            None => timed.push(record),
        }
    }
    if timed.iter().any(|r| r.off <= SAME_LENGTH_SECONDS) {
        timed.retain(|r| r.off <= SAME_LENGTH_SECONDS);
    }
    let count = timed.len();
    let starts: Vec<Starts> = timed.iter().map(|r| Starts::of(&r.lyrics)).collect();
    let mut far = vec![0.0; count];
    let mut agree = vec![0; count];
    for a in 0..count {
        for b in a + 1..count {
            let ms = starts[a].against(&starts[b]).map_or(FAR_MS, |d| d.ms.abs());
            for k in [a, b] {
                far[k] += ms.min(FAR_MS);
                agree[k] += usize::from(ms <= AGREE_MS);
            }
        }
    }
    let mut order: Vec<usize> = (0..count).collect();
    // The first of equals: the nearest in length, then LRCLIB's order.
    order.sort_by(|&a, &b| {
        far[a]
            .total_cmp(&far[b])
            .then(timed[a].off.total_cmp(&timed[b].off))
    });
    order
        .into_iter()
        .map(|k| (&timed[k].lyrics, agree[k]))
        .collect()
}

/// A line or a word of a Lyricsfile.
#[derive(Default)]
struct Item {
    text: String,
    start: Option<u64>,
    end: Option<u64>,
}

/// The lines of a Lyricsfile (LRCLIB's own format, a YAML document:
/// github.com/tranxuanthang/lyricsfile) with their words' times. Only the
/// shape LRCLIB's files have is read: a list of lines, each with a list of
/// words, a name and its value in a row. `None` for anything else (the
/// record's LRC text stands in).
fn lines_with_words(file: &str) -> Option<Vec<LyricLine>> {
    let mut lines: Vec<(Item, Vec<Item>)> = Vec::new();
    // How far in the names of a line's own values stand.
    let mut column = None;
    let rows = file.lines().skip_while(|row| row.trim_end() != "lines:");
    for row in rows.skip(1).filter(|row| !row.trim().is_empty()) {
        let inner = row.trim_start();
        let (begins, inner) = match inner.strip_prefix("- ") {
            Some(inner) => (true, inner),
            None => (false, inner),
        };
        let at = row.len() - inner.len();
        if at == 0 {
            // The file's next part.
            break;
        }
        let of_line = at == *column.get_or_insert(at);
        if begins && of_line {
            lines.push(Default::default());
        } else if begins {
            lines.last_mut()?.1.push(Item::default());
        }
        let (line, words) = lines.last_mut()?;
        let item = if of_line { line } else { words.last_mut()? };
        let (name, value) = inner.split_once(':')?;
        match name {
            "text" => item.text = yaml_text(value)?,
            "start_ms" => item.start = Some(value.trim().parse().ok()?),
            "end_ms" => item.end = value.trim().parse().ok(),
            _ => {}
        }
    }
    if lines.is_empty() || lines.iter().any(|(line, _)| line.start.is_none()) {
        return None;
    }
    lines.sort_by_key(|(line, _)| line.start);
    let starts: Vec<Option<u64>> = lines.iter().skip(1).map(|(line, _)| line.start).collect();
    let lines = lines
        .into_iter()
        .enumerate()
        .map(|(i, (line, words))| {
            let next = starts.get(i).copied().flatten();
            let end = line.end.or(next);
            let text = line.text.trim().to_string();
            LyricLine {
                start_ms: line.start,
                end_ms: end,
                words: placed(&text, &words, end, next).unwrap_or_default(),
                text,
            }
        })
        .collect();
    Some(with_breaks(lines))
}

/// A line's words where they are in its text, each until the next starts.
/// The last lasts until the line's `end`, but no less than
/// [`SHORTEST_LAST_MS`] where the `next` line leaves room for it. `None`
/// when they are not the line's words (their times are then estimated).
fn placed(text: &str, words: &[Item], end: Option<u64>, next: Option<u64>) -> Option<Vec<Word>> {
    let mut placed: Vec<Word> = Vec::new();
    let mut from = 0;
    for (k, word) in words.iter().enumerate() {
        let letters = word.text.trim();
        if letters.is_empty() {
            continue;
        }
        from += text[from..].find(letters)?;
        let start = word.start?;
        let ends = word
            .end
            .or_else(|| words.get(k + 1)?.start)
            .or(end)
            .unwrap_or(start);
        placed.push(Word {
            start_ms: start,
            end_ms: ends.max(start),
            from,
            to: from + letters.len(),
        });
        from += letters.len();
    }
    if let Some(last) = placed.last_mut() {
        let held = last.start_ms + SHORTEST_LAST_MS;
        let room = next.unwrap_or(held).max(last.start_ms);
        last.end_ms = last.end_ms.max(held.min(room));
    }
    Some(placed)
}

/// A value of a YAML row: as it stands, or in quotes. `None` for the kinds
/// that run over several rows, and others LRCLIB's files do not have.
fn yaml_text(value: &str) -> Option<String> {
    let value = value.trim();
    match value.chars().next() {
        Some('\'') => {
            let inside = value.strip_prefix('\'')?.strip_suffix('\'')?;
            Some(inside.replace("''", "'"))
        }
        // Its escapes are JSON's, but for a few LRCLIB does not write.
        Some('"') => serde_json::from_str(value).ok(),
        Some('|' | '>' | '[' | '{' | '&' | '*' | '!') => None,
        _ => Some(value.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SONG: [&str; 6] = [
        "Paper planes tonight",
        "Over the harbour lights",
        "Nobody knows",
        "Where they will land",
        "Until the morning",
        "Folded by hand",
    ];

    /// The made-up song as LRC, a line every four seconds, `late` hundredths
    /// of a second late.
    fn lrc(late: u64) -> String {
        let line = |(i, text): (usize, &&str)| {
            let at = 1000 + 400 * i as u64 + late;
            format!("[00:{:02}.{:02}] {text}\n", at / 100, at % 100)
        };
        SONG.iter().enumerate().map(line).collect()
    }

    fn found(results: &Value, duration: Option<f64>) -> Vec<Record> {
        records(Some(results), "Paper Planes", duration)
    }

    /// The starts of each result's first line, best first.
    fn first_starts(records: &[Record]) -> Vec<u64> {
        by_agreement(records)
            .iter()
            .map(|(lyrics, _)| lyrics.lines[0].start_ms.unwrap())
            .collect()
    }

    #[test]
    fn what_a_record_has() {
        let timed = by_line(&json!({
            "trackName": "Paper Planes", "duration": 233.0, "instrumental": false,
            "plainLyrics": "Paper planes tonight\nOver the harbour lights",
            "syncedLyrics": "[00:17.12] Paper planes tonight\n[00:20.50] Over the harbour lights"
        }))
        .unwrap();
        assert!(timed.synced && !timed.timed_words);
        assert_eq!(timed.source, "LRCLIB");
        assert_eq!(timed.lines[0].start_ms, Some(17_120));
        assert_eq!(timed.lines[0].end_ms, Some(20_500));

        let plain =
            by_line(&json!({"plainLyrics": "Only words\nNo times", "syncedLyrics": null})).unwrap();
        assert!(!plain.synced);
        assert_eq!(plain.lines.len(), 2);
        assert_eq!(plain.lines[0].start_ms, None);

        let instrumental =
            by_line(&json!({"instrumental": true, "plainLyrics": null, "syncedLyrics": null}))
                .unwrap();
        assert!(is_instrumental(&instrumental));
        assert_eq!(instrumental.lines[0].text, "♪ Instrumental ♪");

        assert_eq!(
            by_line(&json!({"plainLyrics": "", "syncedLyrics": null})),
            None
        );
        assert_eq!(
            by_line(&json!({"code": 404, "name": "TrackNotFound"})),
            None
        );
    }

    /// Each word's time from a Lyricsfile, as LRCLIB writes them.
    #[test]
    fn words_timed_one_by_one() {
        let file = "version: '1.0'\nmetadata:\n  title: Paper Planes\n  duration_ms: 200000\n\
                    lines:\n\
                    - text: Paper planes don't land\n  start_ms: 10000\n  end_ms: 12400\n  words:\n  \
                    - text: 'Paper '\n    start_ms: 10000\n  \
                    - text: 'planes '\n    start_ms: 10500\n    end_ms: 11000\n  \
                    - text: 'don''t '\n    start_ms: 11500\n  \
                    - text: land\n    start_ms: 12350\n\
                    - text: \"He said \\\"go\\\"\"\n  start_ms: 12500\n  end_ms: 14000\n  words: []\n\
                    - text: 夜空に\n  start_ms: 20000\n  end_ms: 21000\n  words:\n  \
                    - text: 夜\n    start_ms: 20000\n  \
                    - text: 空に\n    start_ms: 20400\n\
                    plain: |\n  Paper planes don't land\n";
        let record = json!({"hasWordSync": true, "lyricsfile": file, "syncedLyrics": lrc(0)});
        let lyrics = by_word(&record).unwrap();
        assert!(lyrics.synced && lyrics.timed_words);
        let words = |line: &LyricLine| -> Vec<(String, u64, u64)> {
            line.words
                .iter()
                .map(|w| (line.text[w.from..w.to].to_string(), w.start_ms, w.end_ms))
                .collect()
        };
        assert_eq!(
            words(&lyrics.lines[0]),
            [
                ("Paper".into(), 10_000, 10_500),
                ("planes".into(), 10_500, 11_000),
                ("don't".into(), 11_500, 12_350),
                // Held to the next line's start, not the 0.05 s given.
                ("land".into(), 12_350, 12_500)
            ]
        );
        // A line without words of its own: estimated later.
        assert_eq!(lyrics.lines[1].text, "He said \"go\"");
        assert!(lyrics.lines[1].words.is_empty());
        // Six seconds without words: a line of its own.
        assert_eq!(lyrics.lines[2].text, "");
        assert_eq!(lyrics.lines[2].start_ms, Some(14_000));
        assert_eq!(
            words(&lyrics.lines[3]),
            [
                ("夜".into(), 20_000, 20_400),
                ("空に".into(), 20_400, 21_000)
            ]
        );
        // The same file as its writer may lay it out: further in, the
        // words before the line's own times.
        let other = "lines:\n  - text: Paper planes\n    words:\n      - text: \"Paper \"\n        \
                     start_ms: 900\n      - text: planes\n        start_ms: 1500\n    \
                     start_ms: 900\n    end_ms: 2000\n";
        let lines = lines_with_words(other).unwrap();
        assert_eq!(
            words(&lines[0]),
            [
                ("Paper".into(), 900, 1_500),
                ("planes".into(), 1_500, 2_000)
            ]
        );
        // Something else: the record's LRC text.
        for odd in [
            "lines:\n- text: |\n    Paper\n  start_ms: 1\n",
            "lines:\n- text: Paper\n",
            "lines: []\n",
            "not a file",
            "",
        ] {
            assert_eq!(lines_with_words(odd), None, "{odd:?}");
        }
        // A record's two timings are two (its own LRC text may be another
        // person's); one without word times has none of them.
        let two = json!([{"duration": 200.0, "hasWordSync": true, "lyricsfile": file, "syncedLyrics": lrc(0)}]);
        assert_eq!(found(&two, Some(200.0)).len(), 2);
        let one = json!([{"duration": 200.0, "hasWordSync": false, "lyricsfile": file, "syncedLyrics": lrc(0)}]);
        assert!(!found(&one, Some(200.0))[0].lyrics.timed_words);
    }

    /// The record of exactly the song's length is timed 3.2 s late; the
    /// three others agree. Taken by its length, as until 1.19.2, the late
    /// one showed.
    #[test]
    fn the_timing_most_agree_on() {
        let results = json!([
            {"id": 1, "duration": 200.0, "syncedLyrics": lrc(320)},
            {"id": 2, "duration": 200.4, "syncedLyrics": lrc(0)},
            {"id": 3, "duration": 201.0, "syncedLyrics": lrc(10)},
            {"id": 4, "duration": 199.0, "syncedLyrics": lrc(6)},
            // A copy of the late one has no say of its own.
            {"id": 5, "duration": 200.0, "syncedLyrics": lrc(320)},
            // Nor have those of another length.
            {"id": 6, "duration": 204.0, "syncedLyrics": lrc(321)},
            {"id": 7, "duration": 204.0, "syncedLyrics": lrc(322)},
            {"id": 8, "duration": 204.0, "syncedLyrics": lrc(323)}
        ]);
        let records = found(&results, Some(200.0));
        assert_eq!(records.len(), 8);
        let best = by_agreement(&records);
        assert_eq!(first_starts(&records), [10_060, 10_100, 10_000, 13_200]);
        assert_eq!(best.iter().map(|b| b.1).collect::<Vec<_>>(), [2, 2, 2, 0]);
        // None of them near the song's length: what there is.
        assert_eq!(first_starts(&records[5..])[0], 13_220);
        // Two that disagree: the nearer in length.
        assert_eq!(first_starts(&records[..2])[0], 13_200);
    }

    #[test]
    fn records_that_can_be_the_song() {
        let results = json!([
            {"trackName": "Paper Planes", "duration": 194.0, "syncedLyrics": lrc(0)},
            {"trackName": "Paper Planes (Live)", "duration": 200.0, "syncedLyrics": lrc(0)},
            {"trackName": "Paper Planes", "duration": 201.0, "plainLyrics": "Paper planes"},
            {"trackName": "Paper Planes", "duration": 200.0, "instrumental": true},
            {"trackName": "Paper Planes", "duration": 200.0}
        ]);
        let records = found(&results, Some(200.0));
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].off, 1.0);
        assert!(is_instrumental(&records[1].lyrics));
        // Without the song's length, any.
        assert_eq!(found(&results, None).len(), 3);
        assert!(found(&json!({"error": "x"}), None).is_empty());
        assert!(by_agreement(&records).is_empty());
    }

    /// Asks LRCLIB itself when `YTFAST_TEST_LRCLIB` is set (no account
    /// needed); otherwise does nothing. Lemon (Kenshi Yonezu) is timed word
    /// by word there, by several people who agree.
    #[tokio::test]
    async fn lrclib_itself() {
        if std::env::var_os("YTFAST_TEST_LRCLIB").is_none() {
            return;
        }
        let http = crate::net::download_client();
        let started = std::time::Instant::now();
        let records = find(&http, "Lemon", "Kenshi Yonezu", None, Some(256.0))
            .await
            .unwrap();
        eprintln!("{} timings in {:?}", records.len(), started.elapsed());
        let (_, agree) = by_agreement(&records)[0];
        assert!(agree >= 2, "{agree} agree");
        let chosen = crate::lyrics::choose(crate::lyrics::Sources {
            lrclib: records,
            ..Default::default()
        })
        .unwrap();
        assert!(chosen.timed_words && chosen.lines.len() > 20);
        // Nothing to find.
        let none = find(&http, "Qzxv Wjkpl", "Nobody Qzxv", None, Some(100.0)).await;
        assert_eq!(none, Ok(Vec::new()));
    }
}
