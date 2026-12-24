//! What Radar's station remembers from one day to the next: how the
//! listener took the songs it played ([`crate::comeback::Picked`]), and what
//! they said as they tuned it ([`crate::tune`]), as leanings toward artists
//! and genres that a new session begins with. Nothing more is kept for it:
//! it is counted again from the record each time, and fades, by half in
//! [`HALF_LIFE_DAYS`], so that a week in one mood does not decide the next
//! month.
//!
//! It is softer than what happens in a session: no artist is shut out by
//! it, and a genre moves by how its songs did together, not by how many
//! were heard, or the main genre would only ever grow.

use std::collections::{HashMap, HashSet};

use crate::comeback::Kind;
use crate::radar::{Listening, Outcome, track_keys};
use crate::read::Rating;
use crate::station::{DISLIKED, FINISHED, LIKED, SKIPPED};
use crate::tune::Said;

const DAY: u64 = 86_400;
const HALF_LIFE_DAYS: f64 = 14.0;
/// Nothing older is counted.
const DAYS: u64 = 90;
/// What a day keeps of an artist's leaning, and the furthest it goes: over
/// the station's `SHUT_OUT`, so the next day gives each another try.
const CARRIED: f64 = 0.7;
const ARTISTS: (f64, f64) = (0.4, 2.0);
/// A genre leans by the mean of its songs, as if this many more had said
/// nothing, times this. (Little: the mix follows what is played already, and
/// twice the same would leave the smaller genres nothing.)
const UNSAID: f64 = 5.0;
const GENRE_GAIN: f64 = 3.0;
const GENRES: (f64, f64) = (0.7, 1.3);
/// What an answer as Radar is tuned moves: its artist, its genre.
const LOVE: [f64; 2] = [1.3, 1.1];
const GONE: [f64; 2] = [0.7, 0.95];
const MORE: [f64; 2] = [1.6, 1.25];
const LESS: [f64; 2] = [0.5, 0.8];

/// Leanings by artist key and by genre; 1 for those not in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leanings {
    pub artists: HashMap<String, f64>,
    pub genres: HashMap<String, f64>,
}

impl Listening {
    /// What a session begins with, at `now`.
    pub fn leanings(&self, now: u64) -> Leanings {
        let since = now.saturating_sub(DAYS * DAY);
        let genres = self.song_genres();
        let mut artists: HashMap<String, f64> = HashMap::new();
        let mut by_genre: HashMap<String, (f64, f64)> = HashMap::new();
        let mut lean = |keys: Vec<String>, genre: Option<&String>, by: [f64; 2], at: u64| {
            let days = now.saturating_sub(at) as f64 / DAY as f64;
            let fresh = 0.5f64.powf(days / HALF_LIFE_DAYS);
            for key in keys {
                *artists.entry(key).or_insert(0.0) += by[0].ln() * fresh;
            }
            if let Some(genre) = genre {
                let (sum, songs) = by_genre.entry(genre.clone()).or_insert((0.0, 0.0));
                *sum += by[1].ln() * fresh;
                *songs += fresh;
            }
        };
        // Each song as it was last taken.
        let mut counted: HashSet<&str> = HashSet::new();
        for pick in self.picks.iter().rev().filter(|pick| pick.at >= since) {
            let Some(met) = self.met.get(&pick.id) else {
                continue;
            };
            // A skip of a song they know is "not now": how it went before
            // still counts.
            let skipped = pick.outcome == Outcome::Skipped;
            if (pick.kind.is_known() && skipped) || !counted.insert(&pick.id) {
                continue;
            }
            let rating = self
                .songs()
                .get(&pick.id)
                .and_then(|song| song.rating)
                .or_else(|| self.rated_lately(&pick.id));
            let new = matches!(met.kind, Kind::New | Kind::Bold);
            let by = match (rating, pick.outcome) {
                (Some(Rating::Dislike), _) => DISLIKED,
                // (A song loved long ago was liked long ago.)
                (Some(Rating::Like), _) if new => LIKED,
                (_, Outcome::Finished) => FINISHED,
                (_, Outcome::Skipped) => SKIPPED,
                _ => [1.0; 3],
            };
            let genre = met.genre.as_ref().or_else(|| genres.get(&pick.id));
            lean(track_keys(&met.track), genre, [by[0], by[1]], pick.at);
        }
        for (id, answer) in self.answers.iter().filter(|(_, a)| a.at >= since) {
            let by = match answer.said {
                Said::Love => LOVE,
                Said::Gone => GONE,
                Said::More => MORE,
                Said::Less => LESS,
                Said::NotNow | Said::Heard => continue,
            };
            let genre = answer.genre.as_ref().or_else(|| genres.get(id));
            lean(track_keys(&answer.track), genre, by, answer.at);
        }
        Leanings {
            artists: artists
                .into_iter()
                .map(|(key, sum)| (key, (sum * CARRIED).exp().clamp(ARTISTS.0, ARTISTS.1)))
                .collect(),
            genres: by_genre
                .into_iter()
                .map(|(genre, (sum, songs))| {
                    let by = (GENRE_GAIN * sum / (songs + UNSAID)).exp();
                    (genre, by.clamp(GENRES.0, GENRES.1))
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radar::Ending;
    use crate::read::{Track, TrackKind};

    const NOW: u64 = 1_798_000_000;

    fn song(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: artist.into(),
            kind: TrackKind::Song,
            playable: true,
            ..Track::default()
        }
    }

    fn heard(listening: &mut Listening, id: &str, artist: &str, genre: &str, kind: Kind, on: bool) {
        let (seconds, ending) = if on {
            (200., Ending::Finished)
        } else {
            (5., Ending::Skipped)
        };
        listening.played_by_radar(&song(id, artist), kind, seconds, 200., ending, NOW);
        listening.met_for(id, Some(genre.into()));
    }

    #[test]
    fn a_session_begins_as_the_last_ones_went_and_it_fades() {
        let mut listening = Listening::default();
        heard(&mut listening, "a", "Loved", "Rock", Kind::New, true);
        listening.rated(&song("a", "Loved"), Rating::Like, NOW);
        for n in 0..4 {
            let id = format!("s{n}");
            heard(&mut listening, &id, "Skipped", "Pop", Kind::New, false);
        }
        let artist = |now: u64, name: &str| listening.leanings(now).artists[name];
        let (loved, skipped) = (artist(NOW, "name:loved"), artist(NOW, "name:skipped"));
        assert!((1.3..1.5).contains(&loved), "{loved}");
        // However many skips, no artist is shut out the next day.
        assert_eq!(skipped, ARTISTS.0);
        let genres = listening.leanings(NOW).genres;
        assert!(genres["Rock"] > 1.0 && genres["Pop"] < 0.9, "{genres:?}");
        let later = artist(NOW + 28 * DAY, "name:loved");
        assert!(later > 1.0 && later < 1.12, "{later}");
        assert!(listening.leanings(NOW + 91 * DAY).artists.is_empty());
    }

    #[test]
    fn a_skip_of_an_old_song_is_remembered_as_nothing() {
        let mut listening = Listening::default();
        heard(&mut listening, "a", "Old", "Rock", Kind::Old, false);
        listening.rated(&song("a", "Old"), Rating::Like, NOW);
        assert!(listening.leanings(NOW).artists.is_empty());
        // A find skipped on its return: as it went the first time.
        heard(&mut listening, "f", "Found", "Rock", Kind::New, true);
        let before = listening.leanings(NOW);
        let later = NOW + 14 * DAY;
        let find = song("f", "Found");
        listening.played_by_radar(&find, Kind::Find, 5., 200., Ending::Skipped, later);
        assert_eq!(listening.leanings(NOW), before);
    }

    #[test]
    fn a_genre_heard_much_does_not_grow_without_end() {
        let mut listening = Listening::default();
        for n in 0..200 {
            let (id, artist) = (format!("a{n}"), format!("A{n}"));
            heard(&mut listening, &id, &artist, "Pop", Kind::New, true);
        }
        let pop = listening.leanings(NOW).genres["Pop"];
        assert!((1.1..1.25).contains(&pop), "{pop}");
    }

    #[test]
    fn what_was_said_leans_too() {
        let mut listening = Listening::default();
        listening.said(&song("m", "More"), Said::More, Some("Rock".into()), NOW);
        listening.said(&song("l", "Less"), Said::Less, Some("Pop".into()), NOW);
        listening.said(&song("n", "Later"), Said::NotNow, None, NOW);
        let leanings = listening.leanings(NOW);
        assert!(leanings.artists["name:more"] > 1.3);
        assert!(leanings.artists["name:less"] < 0.7);
        assert!(!leanings.artists.contains_key("name:later"));
        assert!(leanings.genres["Rock"] > 1.0 && leanings.genres["Pop"] < 1.0);
    }
}
