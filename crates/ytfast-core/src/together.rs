//! One Radar on the listener's computers: each keeps a record of its own
//! ([`Listening`]), and what Radar reads is all of them joined
//! ([`Listening::together`]), made anew whenever one of them changes. No
//! record is ever written into another, so joining twice adds nothing.
//!
//! Each computer also takes in the account's History, which lists what the
//! others played: such a play is there twice, once by the computer it was
//! played on and once from History (`elsewhere`), and must count once.

use std::collections::HashMap;

use crate::comeback::{MOST_MET, MOST_PICKS, Met};
use crate::radar::{Heard, Listening, Play, Rated};
use crate::read::Rating;
use crate::tune::CLIP_LISTED;

const HOUR: u64 = 3600;
/// Two notes nearer than this may be one play, where one is from History,
/// which says only the day (or, further back, the week: [`Play::about`]).
const SAME_PLAY: u64 = 36 * HOUR;

impl Listening {
    /// This computer's record with the others'.
    pub fn together(&self, others: &[Listening]) -> Listening {
        let mut all = self.clone();
        for other in others {
            // (Forgotten on another computer since: nothing older counts.)
            if other.forgotten < all.forgotten {
                continue;
            }
            all = if other.forgotten > all.forgotten {
                other.clone()
            } else {
                joined(&all, other)
            };
        }
        if !others.is_empty() {
            all.keep_to_limits();
        }
        all
    }

    /// As many of each as one record keeps, or the next note would cut them.
    fn keep_to_limits(&mut self) {
        let newest = self.log.last().map_or(0, |play| play.at);
        self.trim(newest);
        let over = self.picks.len().saturating_sub(MOST_PICKS);
        self.picks.drain(..over);
        while self.met.len() > MOST_MET {
            let oldest = self.met.iter().min_by_key(|(_, met)| met.last);
            let Some(id) = oldest.map(|(id, _)| id.clone()) else {
                break;
            };
            self.met.remove(&id);
        }
    }
}

fn joined(a: &Listening, b: &Listening) -> Listening {
    let mut all = a.clone();
    all.ratings.extend(b.ratings.iter().cloned());
    all.ratings
        .sort_by(|x, y| (x.at, &x.id).cmp(&(y.at, &y.id)));
    // (A like new in Liked Music is dated by each computer as it reads it.)
    let mut last: HashMap<String, Rating> = HashMap::new();
    all.ratings
        .retain(|rated| last.insert(rated.id.clone(), rated.rating) != Some(rated.rating));
    all.likes_read = a.likes_read.max(b.likes_read);

    for (id, theirs) in &b.answers {
        let clip = all.answers.get(id).is_some_and(|answer| answer.clip) || theirs.clip;
        let answer = all
            .answers
            .entry(id.clone())
            .or_insert_with(|| theirs.clone());
        if theirs.at > answer.at {
            *answer = theirs.clone();
        }
        answer.clip = clip;
    }

    for (id, theirs) in &b.songs {
        let song = match a.songs.get(id) {
            Some(ours) => one_song(ours, theirs),
            None => theirs.clone(),
        };
        all.songs.insert(id.clone(), song);
    }
    for (id, song) in &mut all.songs {
        if let Some(rating) = last.get(id) {
            song.rating = Some(*rating);
        }
    }

    let (log, mut clips) = plays_once(a, b, &all);
    all.log = log;
    // (What History showed on days the other had none is the phone's, however
    // much the other played.)
    let mut listed: HashMap<&str, u32> = HashMap::new();
    for play in all.log.iter().filter(|p| p.elsewhere && p.about > 0) {
        *listed.entry(&play.id).or_default() += 1;
    }
    for (id, count) in listed {
        if let Some(song) = all.songs.get_mut(id) {
            let more = count.saturating_sub(song.elsewhere);
            song.elsewhere += more;
            song.plays += more;
        }
    }
    // (Its play in the log goes after a month, its count stays.)
    for (id, answer) in all.answers.iter().filter(|(_, a)| a.of_clip()) {
        let alone = all.songs.get(id).is_some_and(|song| {
            song.elsewhere > 0
                && song.plays == song.elsewhere
                && song.last.abs_diff(answer.at) < CLIP_LISTED
        });
        if alone && !clips.contains(id) {
            clips.push(id.clone());
        }
    }
    // A clip heard on one computer is a play to the other, which did not
    // know: none.
    for id in clips {
        if let Some(song) = all.songs.get_mut(&id)
            && song.elsewhere > 0
        {
            song.elsewhere -= 1;
            song.plays = song.plays.saturating_sub(1);
        }
    }

    let elsewhere = |record: &Listening, id: &str| record.songs.get(id).map_or(0, |s| s.elsewhere);
    for (id, theirs) in &b.met {
        let met = match a.met.get(id) {
            Some(ours) => one_met(ours, theirs, (elsewhere(a, id), elsewhere(b, id))),
            None => theirs.clone(),
        };
        all.met.insert(id.clone(), met);
    }
    all.picks.extend(b.picks.iter().cloned());
    all.picks.sort_by(|x, y| (x.at, &x.id).cmp(&(y.at, &y.id)));

    for (id, keys) in &b.unwanted_songs {
        all.unwanted_songs
            .entry(id.clone())
            .or_insert_with(|| keys.clone());
    }
    for (id, at) in &b.unwanted_at {
        let ours = all.unwanted_at.entry(id.clone()).or_insert(*at);
        *ours = (*ours).max(*at);
    }
    // (Liked since, on either: wanted again.)
    let dated: HashMap<&str, &Rated> = all.ratings.iter().map(|r| (r.id.as_str(), r)).collect();
    let still = |id: &String| {
        let Some(rated) = dated.get(id.as_str()) else {
            return true;
        };
        if rated.rating == Rating::Dislike {
            return true;
        }
        match all.unwanted_at.get(id) {
            Some(at) => *at >= rated.at,
            // Marked before marks had dates: by the one that rated it, that
            // came after.
            None => [a, b].iter().any(|record| {
                record.unwanted_songs.contains_key(id) && record.ratings.contains(rated)
            }),
        }
    };
    let gone: Vec<String> = all
        .unwanted_songs
        .keys()
        .filter(|id| !still(id))
        .cloned()
        .collect();
    for id in gone {
        all.unwanted_songs.remove(&id);
        all.unwanted_at.remove(&id);
    }
    all.unwanted_artists
        .extend(b.unwanted_artists.iter().cloned());
    all.unwanted_releases
        .extend(b.unwanted_releases.iter().cloned());
    let keys = all.unwanted_songs.values().flatten().cloned().collect();
    all.unwant_artists_of(keys);
    all
}

/// One song both computers noted.
fn one_song(a: &Heard, b: &Heard) -> Heard {
    let here = |song: &Heard| song.plays.saturating_sub(song.elsewhere);
    // What History showed each, less what the other played itself: the
    // phone's. (Each saw the phone's, so not the sum of both.)
    let phone = a
        .elsewhere
        .saturating_sub(here(b))
        .max(b.elsewhere.saturating_sub(here(a)));
    let (newer, older) = if b.last > a.last { (b, a) } else { (a, b) };
    let or = |x: &String, y: &String| if x.is_empty() { y.clone() } else { x.clone() };
    Heard {
        title: or(&newer.title, &older.title),
        artists: or(&newer.artists, &older.artists),
        artist_id: newer.artist_id.clone().or_else(|| older.artist_id.clone()),
        album_id: newer.album_id.clone().or_else(|| older.album_id.clone()),
        plays: here(a) + here(b) + phone,
        finished: a.finished + b.finished,
        skipped: a.skipped + b.skipped,
        rating: newer.rating.or(older.rating),
        last: newer.last,
        genre: newer.genre.clone().or_else(|| older.genre.clone()),
        elsewhere: phone,
        often: a.often.max(b.often),
        thumb: newer.thumb.clone().or_else(|| older.thumb.clone()),
        length: newer.length.or(older.length),
        kind: newer.kind.clone().or_else(|| older.kind.clone()),
    }
}

/// One song the station played on both.
fn one_met(a: &Met, b: &Met, from_history: (u32, u32)) -> Met {
    let (first, second) = if b.first < a.first { (b, a) } else { (a, b) };
    // The station's play on one is, in History, the listener's own to the
    // other.
    // (At most as many as came from there.)
    let own = a
        .own
        .saturating_sub(b.times.min(from_history.0))
        .max(b.own.saturating_sub(a.times.min(from_history.1)));
    Met {
        last: a.last.max(b.last),
        times: a.times + b.times,
        skips: if b.last > a.last { b.skips } else { a.skips },
        own,
        genre: first.genre.clone().or_else(|| second.genre.clone()),
        ..first.clone()
    }
}

/// The plays of both, each once: one from the account's History goes where
/// the other computer noted it itself, or read it there too; and where it
/// was a clip's (their songs are said apart). What stands in one record was
/// told apart as it was noted.
fn plays_once(a: &Listening, b: &Listening, all: &Listening) -> (Vec<Play>, Vec<String>) {
    let near = |play: &Play, at: u64| {
        play.at.abs_diff(at) < SAME_PLAY.max(u64::from(play.about + 6) * HOUR)
    };
    let mut clips = Vec::new();
    let mut log = Vec::new();
    for (record, other, second) in [(a, b, false), (b, a, true)] {
        for play in &record.log {
            let twin = |theirs: &&Play| {
                theirs.id == play.id
                    && if theirs.elsewhere {
                        // (Once: the first's stays.)
                        second && (near(play, theirs.at) || near(theirs, play.at))
                    } else {
                        near(play, theirs.at)
                    }
            };
            if play.elsewhere {
                if other.log.iter().any(|theirs| twin(&theirs)) {
                    continue;
                }
                let answer = all.answers.get(&play.id);
                if answer.is_some_and(|answer| answer.of_clip() && near(play, answer.at)) {
                    clips.push(play.id.clone());
                    continue;
                }
            }
            log.push(play.clone());
        }
    }
    log.sort_by(|x, y| (x.at, &x.id).cmp(&(y.at, &y.id)));
    (log, clips)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comeback::Kind;
    use crate::radar::{AccountPlays, Ago, Ending, Unwanted};
    use crate::read::{Track, TrackKind};
    use crate::tune::Said;

    const NOW: u64 = 1_798_000_000;
    const DAY: u64 = 86_400;

    fn song(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: format!("Artist {id}"),
            kind: TrackKind::Song,
            playable: true,
            ..Track::default()
        }
    }

    fn finish(record: &mut Listening, id: &str, at: u64) {
        record.played(&song(id), 200., 200., Ending::Finished, at);
    }

    fn history(record: &mut Listening, ids: &[&str], now: u64) {
        let account = AccountPlays {
            history: ids.iter().map(|id| (song(id), Ago::Today)).collect(),
            ..AccountPlays::default()
        };
        record.take_account(&account, now);
    }

    #[test]
    fn a_play_counts_once_whoever_noted_it() {
        let (mut windows, mut mac) = (Listening::default(), Listening::default());
        finish(&mut windows, "w", NOW - 3 * HOUR);
        finish(&mut mac, "m", NOW - 4 * HOUR);
        // Both read the account's History, which lists all three.
        for record in [&mut windows, &mut mac] {
            history(record, &["w", "m", "phone"], NOW);
        }
        for all in [
            windows.together(&[mac.clone()]),
            mac.together(&[windows.clone()]),
        ] {
            for id in ["w", "m", "phone"] {
                assert_eq!(all.songs()[id].plays, 1, "{id}");
            }
            assert_eq!(all.songs()["phone"].elsewhere, 1);
            assert_eq!(
                (all.songs()["w"].finished, all.songs()["w"].elsewhere),
                (1, 0)
            );
            assert_eq!(all.log().len(), 3);
        }
        // Played on both: two plays.
        finish(&mut mac, "w", NOW + 3 * DAY);
        assert_eq!(windows.together(&[mac]).songs()["w"].plays, 2);
    }

    #[test]
    fn joining_adds_nothing_with_nothing_to_join() {
        let mut one = Listening::default();
        finish(&mut one, "a", NOW);
        assert_eq!(one.together(&[]), one);
        assert_eq!(one.together(&[Listening::default()]), one);
        assert_eq!(Listening::default().together(&[one.clone()]), one);
    }

    #[test]
    fn the_last_word_on_a_song_wins() {
        let (mut a, mut b) = (Listening::default(), Listening::default());
        for record in [&mut a, &mut b] {
            finish(record, "x", NOW - 9 * DAY);
        }
        a.rated(&song("x"), Rating::Dislike, NOW - 2 * DAY);
        b.rated(&song("x"), Rating::Like, NOW - DAY);
        a.said(&song("y"), Said::Gone, None, NOW - 2 * DAY);
        b.said(&song("y"), Said::Love, None, NOW - DAY);
        for all in [a.together(&[b.clone()]), b.together(&[a.clone()])] {
            assert_eq!(all.songs()["x"].rating, Some(Rating::Like));
            assert!(all.unwanted_songs.is_empty());
            assert_eq!(all.answers["y"].said, Said::Love);
        }
    }

    #[test]
    fn a_clip_on_one_is_no_play_on_the_other() {
        let (mut a, mut b) = (Listening::default(), Listening::default());
        a.clip_heard(&song("c"), NOW - 3 * HOUR);
        history(&mut b, &["c"], NOW);
        let all = b.together(&[a]);
        assert_eq!(all.songs()["c"].plays, 0);
        assert!(all.log().is_empty());
    }

    #[test]
    fn a_find_is_a_find_on_both_and_no_false_one() {
        let (mut a, mut b) = (Listening::default(), Listening::default());
        a.played_by_radar(
            &song("f"),
            Kind::New,
            200.,
            200.,
            Ending::Finished,
            NOW - 9 * DAY,
        );
        // The station plays it on the other a week later; the first sees it
        // in History, as if the listener had chosen it.
        b.played_by_radar(
            &song("f"),
            Kind::Find,
            200.,
            200.,
            Ending::Finished,
            NOW - 2 * HOUR,
        );
        history(&mut a, &["f"], NOW);
        assert_eq!(a.finds().len(), 1);
        let all = a.together(&[b.clone()]);
        assert_eq!((all.met["f"].times, all.met["f"].own), (2, 0));
        assert_eq!(all.met["f"].kind, Kind::New);
        assert!(all.finds().is_empty());
        b.rated(&song("f"), Rating::Like, NOW);
        assert_eq!(a.together(&[b]).finds().len(), 1);
    }

    #[test]
    fn forgetting_on_one_forgets_on_all() {
        let (mut a, mut b) = (Listening::default(), Listening::default());
        finish(&mut a, "a", NOW - DAY);
        finish(&mut b, "b", NOW - DAY);
        a.forget(NOW);
        assert!(a.together(&[b.clone()]).is_empty());
        assert!(b.together(&[a]).is_empty());
    }

    #[test]
    fn a_play_known_by_its_week_counts_once_and_phone_plays_stay() {
        let (mut windows, mut mac) = (Listening::default(), Listening::default());
        finish(&mut mac, "m", NOW - 144 * HOUR);
        let week = AccountPlays {
            history: vec![(song("m"), Ago::ThisWeek)],
            ..AccountPlays::default()
        };
        windows.take_account(&week, NOW);
        let all = windows.together(&[mac]);
        assert_eq!((all.log().len(), all.songs()["m"].plays), (1, 1));
        // On the phone every day: every day's stays, joined with anyone.
        let mut one = Listening::default();
        for day in (0..5).rev() {
            history(&mut one, &["p"], NOW - day * 2 * DAY);
            finish(&mut one, "p", NOW - day * 2 * DAY - 30 * HOUR);
        }
        let mut other = Listening::default();
        finish(&mut other, "else", NOW);
        let plays = one.log().len();
        assert_eq!(one.together(&[other]).log().len(), plays + 1);
    }

    #[test]
    fn forgetting_keeps_what_was_played_since() {
        let mut record = Listening::default();
        finish(&mut record, "before", NOW - 9 * DAY);
        finish(&mut record, "both", NOW - 9 * DAY);
        finish(&mut record, "both", NOW);
        record.forget_before(NOW - DAY);
        assert!(!record.knows("before"));
        assert_eq!(record.songs()["both"].plays, 1);
        // One that joins later forgets nothing for it.
        let mut late = Listening::default();
        finish(&mut late, "x", NOW - 20 * DAY);
        late.joins_at(record.forgotten());
        assert!(late.together(&[record]).knows("x"));
    }

    #[test]
    fn what_is_unwanted_stays_so_until_liked_after() {
        let mut a = Listening::default();
        let b = Listening::default();
        finish(&mut a, "x", NOW - 9 * DAY);
        a.rated(&song("x"), Rating::Like, NOW - 8 * DAY);
        a.not_interested(&Unwanted::Song(song("x")), NOW - DAY);
        assert!(
            a.together(std::slice::from_ref(&b))
                .unwanted_songs
                .contains_key("x")
        );
        let mut b = b;
        // (The other one reading the same like later says nothing new.)
        b.rated(&song("x"), Rating::Like, NOW);
        assert!(
            !a.together(std::slice::from_ref(&b))
                .unwanted_songs
                .is_empty()
        );
        b.rated(&song("x"), Rating::Indifferent, NOW + 1);
        b.rated(&song("x"), Rating::Like, NOW + 2);
        assert!(a.together(&[b]).unwanted_songs.is_empty());
        // Months on, an old like does not win over the later dislike.
        let (mut mac, mut windows) = (Listening::default(), Listening::default());
        mac.rated(&song("y"), Rating::Like, NOW);
        windows.rated(&song("y"), Rating::Dislike, NOW + 10 * DAY);
        finish(&mut windows, "z", NOW + 90 * DAY);
        let all = windows.together(&[mac]);
        assert_eq!(all.rated_lately("y"), Some(Rating::Dislike));
        // Two of an artist here, one there: three.
        let (mut a, mut b) = (Listening::default(), Listening::default());
        let same = |id: &str| Track {
            artists: "Same".into(),
            ..song(id)
        };
        a.not_interested(&Unwanted::Song(same("1")), NOW);
        a.not_interested(&Unwanted::Song(same("2")), NOW);
        b.not_interested(&Unwanted::Song(same("3")), NOW);
        assert!(a.unwanted_artists.is_empty());
        assert!(!a.together(&[b]).unwanted_artists.is_empty());
    }

    #[test]
    fn a_clip_stays_no_play_and_a_forget_brings_no_likes() {
        let (mut a, mut b) = (Listening::default(), Listening::default());
        a.said(&song("c"), Said::Gone, None, NOW - 3 * HOUR);
        a.clip_heard(&song("c"), NOW - 3 * HOUR);
        history(&mut b, &["c"], NOW);
        // Months on, its play is in no log any more.
        finish(&mut b, "z", NOW + 60 * DAY);
        let all = b.together(&[a]);
        assert_eq!(all.songs()["c"].plays, 0);
        assert!(all.sent_away("c", NOW + 60 * DAY));

        let mut far = Listening::default();
        let liked = AccountPlays {
            liked: vec![song("old")],
            ..AccountPlays::default()
        };
        far.take_account(&liked, NOW - 9 * DAY);
        let artist = Unwanted::Artist {
            id: None,
            name: "Loud".into(),
        };
        far.not_interested(&artist, NOW);
        far.forget_before(NOW - DAY);
        assert_eq!(far.unwanted_artists.len(), 1);
        far.take_account(&liked, NOW);
        assert!(far.ratings().is_empty(), "an old like is not new");
    }

    #[test]
    fn a_find_played_by_the_listener_here_stays_one() {
        let (mut a, mut b) = (Listening::default(), Listening::default());
        for (record, at) in [(&mut a, NOW - 9 * DAY), (&mut b, NOW - 5 * DAY)] {
            record.played_by_radar(&song("f"), Kind::New, 200., 200., Ending::Finished, at);
        }
        finish(&mut a, "f", NOW);
        assert_eq!(a.together(&[b]).finds().len(), 1);
    }
}
