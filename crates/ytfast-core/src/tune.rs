//! "Tune Radar": a few songs shown one at a time, when the listener wants,
//! and what they say of each. First songs loved long ago (still loved, not
//! now, no longer theirs), then clips of new ones (more like this, or not).
//!
//! What was said is kept on the computer with the rest of the record
//! ([`Listening`]); nothing of it changes the account: a song that is "no
//! longer me" stays in Liked Music. A clip is no play: it says what it was
//! answered with, and nothing more, wherever the account's History shows it
//! ([`Listening::take_account`]).
//!
//! 5 to 15 seconds tell people well whether they like a song (643 people,
//! Music Perception 40/3, 2023), and a longer quiz has shown no benefit
//! (Scientific Reports, 2025), so it is short and never asked for.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::comeback::{Back, Likes};
use crate::names;
use crate::radar::{Heard, Listening, Radar, Random, Unwanted, track_keys};
use crate::read::Track;

const DAY: u64 = 86_400;
/// "Not now" lets an old song rest this long.
const NOT_NOW_DAYS: u64 = 60;
/// A song said to be loved still comes back before the others for so long,
/// and a new one whose clip was liked waits so long for its first play.
const SOON_DAYS: u64 = 30;
/// The same old song is not asked about again within a year.
const ASK_AGAIN_DAYS: u64 = 365;
/// The answers kept: the oldest go first.
const MOST_ANSWERS: usize = 1000;

/// What the listener said of a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    /// An old song, still loved.
    Love,
    /// An old song, but not now.
    NotNow,
    /// An old song that is no longer theirs.
    Gone,
    /// A clip of a new song: more like this.
    More,
    /// A clip: not for me.
    Less,
    /// A clip heard, and nothing said.
    Heard,
}

impl Said {
    /// Said of a new song's clip.
    pub fn of_clip(self) -> bool {
        matches!(self, Self::More | Self::Less | Self::Heard)
    }
}

/// One answer, with its song.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    /// In seconds since 1970.
    pub at: u64,
    pub said: Said,
    pub track: Track,
    /// The genre a new song was played for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
}

impl Listening {
    /// The listener said this of a song.
    pub fn said(&mut self, track: &Track, said: Said, genre: Option<String>, now: u64) {
        if track.video_id.is_empty() {
            return;
        }
        if said == Said::Less {
            self.not_interested(&Unwanted::Song(track.clone()));
        }
        self.answers.insert(
            track.video_id.clone(),
            Answer {
                at: now,
                said,
                track: track.clone(),
                genre,
            },
        );
        if self.answers.len() > MOST_ANSWERS {
            let oldest = self.answers.iter().min_by_key(|(_, answer)| answer.at);
            if let Some(id) = oldest.map(|(id, _)| id.clone()) {
                self.answers.remove(&id);
            }
        }
    }

    /// An old song the listener does not want back: not now, or no longer
    /// (unless they have played it themselves since).
    pub(crate) fn sent_away(&self, id: &str, now: u64) -> bool {
        self.answers.get(id).is_some_and(|answer| {
            let played = |song: &Heard| song.plays > 0 && song.last > answer.at;
            let since = self.songs().get(id).is_some_and(played);
            match answer.said {
                Said::NotNow => now.saturating_sub(answer.at) < NOT_NOW_DAYS * DAY,
                Said::Gone => !since,
                _ => false,
            }
        })
    }

    /// The names of those songs: no other version of one comes back.
    pub(crate) fn names_sent_away(&self, now: u64) -> HashSet<String> {
        self.answers
            .iter()
            .filter(|(id, _)| self.sent_away(id, now))
            .map(|(_, answer)| names::song_key(&answer.track.title, &answer.track.artists))
            .collect()
    }

    /// A clip played, and nothing was said of it (yet).
    pub fn clip_heard(&mut self, track: &Track, now: u64) {
        if !self.answers.contains_key(&track.video_id) {
            self.said(track, Said::Heard, None, now);
        }
    }

    /// An old song said lately to be loved still.
    pub(crate) fn still_loved(&self, id: &str, now: u64) -> bool {
        self.answers.get(id).is_some_and(|answer| {
            answer.said == Said::Love && now.saturating_sub(answer.at) < SOON_DAYS * DAY
        })
    }

    /// The new songs whose clips were heard: none is new again.
    pub(crate) fn clips_heard(&self) -> impl Iterator<Item = &Track> {
        self.answers
            .values()
            .filter(|answer| answer.said.of_clip())
            .map(|answer| &answer.track)
    }

    /// The new songs whose clips the listener liked and that have not
    /// played since, the last ones first; each with its genre.
    pub(crate) fn clips_liked(&self, now: u64) -> Vec<(Back, Option<String>)> {
        let mut liked: Vec<&Answer> = self
            .answers
            .iter()
            .filter(|(id, answer)| {
                answer.said == Said::More
                    && now.saturating_sub(answer.at) < SOON_DAYS * DAY
                    && !self.met.contains_key(*id)
                    && self.songs().get(*id).is_none_or(|song| song.plays == 0)
            })
            .map(|(_, answer)| answer)
            .collect();
        liked.sort_by(|a, b| {
            b.at.cmp(&a.at)
                .then_with(|| a.track.video_id.cmp(&b.track.video_id))
        });
        liked
            .into_iter()
            .map(|answer| {
                let back = Back {
                    track: answer.track.clone(),
                    why: "New: you liked its clip".into(),
                };
                (back, answer.genre.clone())
            })
            .collect()
    }

    /// The old songs to ask about: as they would come back
    /// ([`Listening::old_loves`]), one of each artist, none asked about in
    /// the last year.
    pub fn old_to_ask(
        &self,
        radar: &Radar,
        likes: &Likes,
        now: u64,
        seed: u64,
        count: usize,
    ) -> Vec<Track> {
        let mut artists: HashSet<String> = HashSet::new();
        self.old_loves(radar, likes, now, &mut Random::new(seed))
            .into_iter()
            .map(|back| back.track)
            .filter(|track| {
                self.answers
                    .get(&track.video_id)
                    .is_none_or(|a| now.saturating_sub(a.at) >= ASK_AGAIN_DAYS * DAY)
            })
            .filter(|track| {
                let keys = track_keys(track);
                let new = !keys.iter().any(|key| artists.contains(key));
                artists.extend(keys);
                new
            })
            .take(count)
            .collect()
    }
}

/// Where a clip of a song `length` seconds long begins: past its intro,
/// about where it first gets going.
pub fn clip_from(length: Option<u32>) -> f64 {
    length.map_or(30.0, |length| (f64::from(length) * 0.3).min(60.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radar::{AccountPlays, Ago, Ending};
    use crate::read::{Rating, TrackKind};
    use crate::station::Station;

    const NOW: u64 = 1_798_000_000;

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

    fn with_old(ids: &[&str]) -> Radar {
        Radar {
            old: ids
                .iter()
                .map(|id| Track {
                    like: Some(Rating::Like),
                    ..song(id)
                })
                .collect(),
            ..Radar::default()
        }
    }

    fn olds(listening: &Listening, radar: &Radar, now: u64) -> Vec<String> {
        listening
            .old_loves(radar, &Likes::default(), now, &mut Random::new(1))
            .into_iter()
            .map(|back| back.track.video_id)
            .collect()
    }

    #[test]
    fn old_songs_come_back_as_the_listener_said() {
        let radar = with_old(&["a", "b", "c", "d", "e"]);
        let mut listening = Listening::default();
        listening.said(&song("a"), Said::Love, None, NOW);
        listening.said(&song("b"), Said::NotNow, None, NOW);
        listening.said(&song("c"), Said::Gone, None, NOW);
        let back = olds(&listening, &radar, NOW + DAY);
        assert_eq!(back[0], "a", "still loved: first");
        assert_eq!(back.len(), 3);
        // "Not now" ends; "no longer me" does not.
        let mut later = olds(&listening, &radar, NOW + 61 * DAY);
        later.sort();
        assert_eq!(later, ["a", "b", "d", "e"]);
        // Played by the listener again: theirs again, once it is old.
        let at = NOW + 2 * DAY;
        listening.played(&song("c"), 200., 200., Ending::Finished, at);
        assert!(olds(&listening, &radar, at + 200 * DAY).contains(&"c".into()));
    }

    #[test]
    fn asks_about_each_old_song_once_and_one_of_an_artist() {
        let mut radar = with_old(&["a", "b", "c"]);
        radar.old[2].artists = "Artist a".into();
        let mut listening = Listening::default();
        let ask =
            |listening: &Listening, now| listening.old_to_ask(&radar, &Likes::default(), now, 1, 6);
        let first = ask(&listening, NOW);
        assert_eq!(first.len(), 2);
        for track in &first {
            listening.said(track, Said::Love, None, NOW);
        }
        // (The artist's other song may be asked about next.)
        assert_eq!(ask(&listening, NOW + DAY).len(), 1);
        assert_eq!(ask(&listening, NOW + 366 * DAY).len(), 2);
    }

    #[test]
    fn a_liked_clip_plays_first_and_the_others_never() {
        let mut listening = Listening::default();
        listening.said(&song("yes"), Said::More, Some("Rock".into()), NOW);
        listening.said(&song("no"), Said::Less, None, NOW);
        listening.said(&song("passed"), Said::Heard, None, NOW);
        let pool = ["no", "passed", "yes", "new"]
            .iter()
            .map(|id| crate::radar::Pick {
                track: song(id),
                score: 1.0,
                ..Default::default()
            })
            .collect();
        let radar = Radar {
            pool,
            // (The account's History showed its clip.)
            known: vec!["yes".into()],
            ..Radar::default()
        };
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 1);
        let picks = station.pick(&listening, 5);
        let ids: Vec<&str> = picks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["yes", "new"]);
        assert_eq!(station.why("yes").unwrap().1, "New: you liked its clip");
        assert_eq!(station.genre_of("yes"), Some("Rock"));
        // Once it has played, it is a song met as any other.
        listening.played_by_radar(
            &song("yes"),
            crate::comeback::Kind::New,
            200.,
            200.,
            Ending::Finished,
            NOW,
        );
        assert!(listening.clips_liked(NOW).is_empty());
    }

    /// YouTube's History lists a clip as a play: Radar's record does not.
    #[test]
    fn a_clip_in_the_accounts_history_is_no_play() {
        let mut listening = Listening::default();
        listening.said(&song("no"), Said::Less, None, NOW - 3600);
        listening.said(&song("later"), Said::Heard, None, NOW - 20 * DAY);
        let account = AccountPlays {
            history: vec![(song("no"), Ago::Today), (song("later"), Ago::Today)],
            ..AccountPlays::default()
        };
        listening.take_account(&account, NOW);
        assert!(!listening.knows("no"));
        // Played by the listener long after its clip: a play.
        assert!(listening.knows("later"));
        // One of the evening before, listed as yesterday's: none either, and
        // the listener still wants to hear it.
        listening.said(&song("wanted"), Said::More, None, NOW - 10 * 3600);
        let account = AccountPlays {
            history: vec![(song("wanted"), Ago::Yesterday)],
            ..AccountPlays::default()
        };
        listening.take_account(&account, NOW);
        assert!(!listening.knows("wanted"));
        assert_eq!(listening.clips_liked(NOW).len(), 1);
    }

    /// Another version of a song sent away is that song; Home naming it is
    /// no play of it.
    #[test]
    fn no_version_of_a_song_sent_away_comes_back() {
        let mut radar = with_old(&["album", "single", "other"]);
        radar.old[1] = Track {
            video_id: "single".into(),
            ..radar.old[0].clone()
        };
        let mut listening = Listening::default();
        listening.said(&radar.old[0].clone(), Said::Gone, None, NOW);
        assert_eq!(olds(&listening, &radar, NOW), ["other"]);
        let account = AccountPlays {
            often: vec![song("album")],
            ..AccountPlays::default()
        };
        listening.take_account(&account, NOW + DAY);
        assert!(listening.sent_away("album", NOW + 2 * DAY));
        // Nor does it as a find.
        let kind = crate::comeback::Kind::New;
        listening.played_by_radar(&song("find"), kind, 200., 200., Ending::Finished, NOW);
        listening.rated(&song("find"), Rating::Like, NOW);
        let later = NOW + 200 * DAY;
        assert_eq!(listening.finds_due(later).len(), 1);
        listening.said(&song("find"), Said::Gone, None, later);
        assert!(listening.finds_due(later).is_empty());
    }

    #[test]
    fn a_clip_begins_past_the_intro() {
        assert_eq!(clip_from(Some(100)), 30.0);
        assert_eq!(clip_from(Some(400)), 60.0);
        assert_eq!(clip_from(None), 30.0);
    }
}
