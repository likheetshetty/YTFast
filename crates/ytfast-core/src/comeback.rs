//! Songs that come back in Radar's station ([`crate::station`]): good
//! finds, songs the listener loved long ago, and one they surely like to
//! begin with. And the count of how the station's songs did.
//!
//! What this rests on (read on 24 December 2026; the numbers are guesses
//! where no study gives one):
//!
//! - A new song that is liked is played again more by who hears it again
//!   some days later (a trial with 19 people, ISMIR 2020, paper 13), so a
//!   find returns after [`FIND_RETURNS`].
//! - Songs loved and not heard for long please as new ones do; YouTube
//!   Music brings back in My Supermix songs once played often and quiet for
//!   about five months ([`QUIET_DAYS`]). It is where most of them come from
//!   ([`crate::radar::Radar::old`]: those of its songs the listener liked).
//! - Hearing the same songs again is what listeners complain of most, so
//!   one that came back rests for as long again.
//! - An early skip of a song once loved means "not now": it rests longer
//!   and nothing is held against its artist.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::names;
use crate::radar::{Listening, Outcome, Radar, Random, track_keys};
use crate::read::{Rating, Thumb, Track, TrackKind};

const DAY: u64 = 86_400;
/// A liked find returns this many days after it was last heard: the first
/// time, the second and the third; then it is one of the listener's own.
const FIND_RETURNS: [u64; 3] = [5, 16, 40];
/// One heard to its end and neither liked nor disliked gets one more
/// chance, after so many days.
const SECOND_CHANCE: u64 = 14;
/// A song not heard for this long may come back as an old one.
const QUIET_DAYS: u64 = 150;
/// (One that came back was heard again, so it rests as long.) After a
/// second early skip in a row, it rests so much longer.
const LONG_REST_DAYS: u64 = 365;
/// A liked find skipped early on its return rests so long.
const FIND_RESTS: u64 = 90;
/// The song a session begins with was not heard for a day and a half, nor
/// begins one again for two weeks. It is drawn from this many of the best.
const FAVOURITE_QUIET: u64 = DAY * 3 / 2;
const FAVOURITE_REST_DAYS: u64 = 14;
const FAVOURITES: usize = 12;
/// Of Liked Music (newest first), the newest quarter, and at least this
/// many, are no older likes.
const NEW_LIKES: usize = 100;
/// The likes kept, and the songs and picks of the station's.
const MOST_LIKES: usize = 5000;
pub(crate) const MOST_MET: usize = 2000;
pub(crate) const MOST_PICKS: usize = 3000;
const PICKS_DAYS: u64 = 180;
/// How much likelier an old song is to come back when YouTube Music brings
/// it back too (it was played often), and when only the record shows that
/// it was played to its end more than once.
const BROUGHT_BACK: f64 = 3.0;
const PLAYED_OFTEN: f64 = 2.0;
/// New songs that must have been heard before the mix follows how they do
/// ([`Listening::mix`]), over this many days.
const ENOUGH_NEW: usize = 50;
const MIX_DAYS: u64 = 60;

/// Why Radar's station plays a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// New to the listener, close to what they play.
    New,
    /// New, from further away.
    Bold,
    /// First heard in the station, and good: back for another hearing.
    Find,
    /// Loved once, and not heard for long.
    Old,
    /// One they play a lot: what a session begins with.
    Favourite,
}

impl Kind {
    /// A song the listener knows.
    pub fn is_known(self) -> bool {
        matches!(self, Self::Find | Self::Old | Self::Favourite)
    }
}

/// A song the station played, for its next time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Met {
    /// As the station had it, to play it again.
    pub track: Track,
    /// What it was the first time, and when.
    pub kind: Kind,
    pub first: u64,
    /// When the station last played it, and how often it did.
    pub last: u64,
    pub times: u32,
    /// Early skips in the station since it was last heard on.
    #[serde(default)]
    pub skips: u32,
    /// Plays the listener began themselves since the first time, on any
    /// device.
    #[serde(default)]
    pub own: u32,
    /// The genre it was played for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
}

/// One song the station played, for counting how its choices do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picked {
    pub at: u64,
    pub id: String,
    pub kind: Kind,
    pub outcome: Outcome,
}

/// How many of each kind a session of [`Mix::OF`] songs has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub new: f64,
    pub bold: f64,
    pub find: f64,
    pub old: f64,
}

impl Mix {
    pub const OF: f64 = 20.0;
    const USUAL: Self = Self {
        new: 10.0,
        bold: 2.0,
        find: 3.0,
        old: 5.0,
    };

    pub(crate) fn share(&self, kind: Kind) -> f64 {
        match kind {
            Kind::New => self.new,
            Kind::Bold => self.bold,
            Kind::Find => self.find,
            // (A session's first song counts as one of the old ones.)
            Kind::Old | Kind::Favourite => self.old,
        }
    }
}

/// A song that may come back, and the line that says why.
#[derive(Clone, Debug, PartialEq)]
pub struct Back {
    pub track: Track,
    pub why: String,
}

/// How the station's new songs did over a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    pub new: u32,
    pub finished: u32,
    /// Liked, or played again by the listener themselves.
    pub kept: u32,
}

impl Listening {
    /// A song of the station stopped playing: noted as any play
    /// ([`Listening::played`]), and for the station. Played there again the
    /// same day (Previous, Repeat, a click in Up next), it is the listener's
    /// own play: the station plays no song twice within days.
    pub fn played_by_radar(
        &mut self,
        track: &Track,
        kind: Kind,
        heard: f64,
        length: f64,
        ending: crate::radar::Ending,
        now: u64,
    ) -> Option<Outcome> {
        let met = self.met.get(&track.video_id);
        if met.is_some_and(|met| now.saturating_sub(met.last) < DAY) {
            let outcome = self.played(track, heard, length, ending, now);
            self.heard_out(track, outcome);
            return outcome;
        }
        let own = met.map_or(0, |met| met.own);
        let outcome = self.played(track, heard, length, ending, now)?;
        self.picks.push(Picked {
            at: now,
            id: track.video_id.clone(),
            kind,
            outcome,
        });
        let since = now.saturating_sub(PICKS_DAYS * DAY);
        self.picks.retain(|pick| pick.at >= since);
        let over = self.picks.len().saturating_sub(MOST_PICKS);
        self.picks.drain(..over);
        let met = self
            .met
            .entry(track.video_id.clone())
            .or_insert_with(|| Met {
                track: track.clone(),
                kind,
                first: now,
                last: now,
                times: 0,
                skips: 0,
                own: 0,
                genre: None,
            });
        // (Not the listener's own choice, as `played` took it.)
        met.own = own;
        met.last = now;
        met.times += 1;
        if outcome == Outcome::Skipped {
            met.skips += 1;
        } else {
            met.skips = 0;
        }
        if self.met.len() > MOST_MET {
            let oldest = self.met.iter().min_by_key(|(_, met)| met.last);
            if let Some(id) = oldest.map(|(id, _)| id.clone()) {
                self.met.remove(&id);
            }
        }
        Some(outcome)
    }

    /// The rest of a hearing noted already stopped: the song went on after
    /// a restart, or as its video. Noted as any play, but for the station it
    /// is still the same one: not the listener's own, and finished if now it
    /// was.
    pub fn played_on(
        &mut self,
        track: &Track,
        heard: f64,
        length: f64,
        ending: crate::radar::Ending,
        now: u64,
    ) -> Option<Outcome> {
        let own = self.met.get(&track.video_id).map(|met| met.own);
        let outcome = self.played(track, heard, length, ending, now)?;
        if let Some(own) = own
            && let Some(met) = self.met.get_mut(&track.video_id)
        {
            met.own = own;
        }
        self.heard_out(track, Some(outcome));
        Some(outcome)
    }

    /// A song the station played was heard on, or to its end, after all: a
    /// skip by mistake holds nothing against it, and it counts as finished.
    fn heard_out(&mut self, track: &Track, outcome: Option<Outcome>) {
        let Some(outcome) = outcome.filter(|o| *o != Outcome::Skipped) else {
            return;
        };
        if let Some(met) = self.met.get_mut(&track.video_id) {
            met.skips = 0;
        }
        if outcome == Outcome::Finished
            && let Some(pick) = self.picks.iter_mut().rfind(|p| p.id == track.video_id)
        {
            pick.outcome = outcome;
        }
    }

    /// The genre a song the station played was played for.
    pub fn met_for(&mut self, id: &str, genre: Option<String>) {
        if let Some(met) = self.met.get_mut(id)
            && genre.is_some()
        {
            met.genre = genre;
        }
    }

    /// The songs first met in the station that the listener kept, the last
    /// found first: liked, or played again by themselves.
    pub fn finds(&self) -> Vec<Track> {
        let mut kept: Vec<(&String, &Met)> = self
            .met
            .iter()
            .filter(|(id, met)| {
                matches!(met.kind, Kind::New | Kind::Bold)
                    && (met.own > 0 || self.liked(id))
                    && !self.unwanted(&met.track)
            })
            .collect();
        kept.sort_by(|a, b| b.1.first.cmp(&a.1.first).then(a.0.cmp(b.0)));
        kept.into_iter()
            .map(|(id, met)| Track {
                like: Some(if self.liked(id) {
                    Rating::Like
                } else {
                    Rating::Indifferent
                }),
                ..met.track.clone()
            })
            .collect()
    }

    /// The songs the station played, by ID.
    pub fn met(&self) -> &BTreeMap<String, Met> {
        &self.met
    }

    fn liked(&self, id: &str) -> bool {
        self.songs()
            .get(id)
            .is_some_and(|song| song.rating == Some(Rating::Like))
    }

    /// When the listener last heard a song, on any device: `None` when that
    /// is not known (a like or a mix alone says nothing of it).
    fn last_heard(&self, id: &str) -> Option<u64> {
        let song = self.songs().get(id)?;
        let played = (song.plays > 0).then_some(song.last);
        played.max(song.often)
    }

    /// The finds whose time has come, the liked ones first, then those that
    /// waited longest.
    pub fn finds_due(&self, now: u64) -> Vec<Back> {
        let mut due: Vec<(bool, f64, &Met)> = self
            .met
            .iter()
            .filter(|(_, met)| matches!(met.kind, Kind::New | Kind::Bold))
            .filter(|(id, met)| !self.unwanted(&met.track) && !self.sent_away(id, now))
            .filter_map(|(id, met)| {
                let liked = self.liked(id);
                let returns = met.times.saturating_sub(1) as usize;
                let days = if liked {
                    let days = *FIND_RETURNS.get(returns)?;
                    if met.skips > 0 { FIND_RESTS } else { days }
                } else {
                    let finished = self.songs().get(id).is_some_and(|song| song.finished > 0);
                    (finished && returns == 0 && met.skips == 0).then_some(SECOND_CHANCE)?
                };
                let last = self.last_heard(id).unwrap_or(0).max(met.last);
                let waited = now.saturating_sub(last) as f64 / (days * DAY) as f64;
                (waited >= 1.0).then_some((liked, waited, met))
            })
            .collect();
        due.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
        due.into_iter()
            .map(|(liked, _, met)| Back {
                track: as_liked(&met.track, liked),
                why: format!("Found in Radar {}", ago(now.saturating_sub(met.first))),
            })
            .collect()
    }

    /// Skipped early each time it came back lately: not now, and not soon.
    fn turned_away(&self, id: &str, now: u64) -> bool {
        self.met.get(id).is_some_and(|met| {
            met.skips >= 2 && now.saturating_sub(met.last) < LONG_REST_DAYS * DAY
        })
    }

    /// Songs the listener loved and has not heard for long, in the order
    /// the station takes them: drawn, the surest likelier first, so each
    /// session has others. From My Supermix as this Radar read it, the older
    /// part of Liked Music (`likes`), and the record.
    pub(crate) fn old_loves(
        &self,
        radar: &Radar,
        likes: &Likes,
        now: u64,
        random: &mut Random,
    ) -> Vec<Back> {
        let quiet = |id: &str| {
            self.last_heard(id)
                .is_none_or(|last| now.saturating_sub(last) >= QUIET_DAYS * DAY)
        };
        // Any version of a song heard lately counts.
        let lately: HashSet<String> = self
            .songs()
            .iter()
            .filter(|(id, song)| !quiet(id) && !song.title.is_empty())
            .map(|(_, song)| names::song_key(&song.title, &song.artists))
            .collect();
        let known: HashSet<&str> = radar.known.iter().map(String::as_str).collect();
        let away = self.names_sent_away(now);
        let mut taken: HashSet<String> = HashSet::new();
        let mut found: Vec<(f64, Back)> = Vec::new();
        let mut take = |track: Track, weight: f64, why: String| {
            let key = names::song_key(&track.title, &track.artists);
            let id = track.video_id.as_str();
            let fits = !id.is_empty()
                && track.playable
                && track.kind == TrackKind::Song
                // (There for its clip alone, it was not heard: a play since is
                // in the record.)
                && (!known.contains(id) || self.clip_played(id))
                && quiet(id)
                && !lately.contains(&key)
                && !self.turned_away(id, now)
                && !away.contains(&key)
                && !self.unwanted(&track);
            let fits = fits && taken.insert(key);
            if fits {
                found.push((weight, Back { track, why }));
            }
            fits
        };
        let mut brought_back = 0;
        const OLDER: &str = "One of your older likes";
        // (What was rated since says more than the mix's row did.)
        let liked = |track: &Track| {
            let rated = self
                .songs()
                .get(&track.video_id)
                .and_then(|song| song.rating)
                .or_else(|| self.rated_lately(&track.video_id));
            match rated {
                Some(rating) => rating == Rating::Like,
                None => track.like == Some(Rating::Like) || likes.has(track),
            }
        };
        for track in radar
            .old
            .iter()
            .filter(|track| liked(track) && !likes.newest(track))
        {
            brought_back += usize::from(take(as_liked(track, true), BROUGHT_BACK, OLDER.into()));
        }
        // Songs the record saw played to their end, more than once, and then
        // no more.
        for (id, song) in self.songs() {
            if song.finished < 2 || song.kind != Some(TrackKind::Song) {
                continue;
            }
            let why = format!("Not played here since {}", month(song.last, now));
            take(song.track(id), PLAYED_OFTEN, why);
        }
        // One like may have been all there was: together, however many, the
        // older likes come half as often as the mix's songs.
        let older = likes.older();
        let weight = if brought_back > 0 {
            (BROUGHT_BACK * brought_back as f64 / (2 * older.len().max(1)) as f64).min(1.0)
        } else {
            1.0
        };
        for song in older {
            take(song.track(), weight, OLDER.into());
        }
        // Efraimidis and Spirakis' draw: each as likely as its weight.
        let mut drawn: Vec<(f64, Back)> = found
            .into_iter()
            .map(|(weight, back)| (random.unit().powf(1.0 / weight), back))
            .collect();
        drawn.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Those the listener said they still love come first, one in two.
        let (loved, others): (Vec<Back>, Vec<Back>) = drawn
            .into_iter()
            .map(|(_, back)| back)
            .partition(|back| self.still_loved(&back.track.video_id, now));
        let mut others = others.into_iter();
        let mut backs: Vec<Back> = Vec::new();
        for back in loved {
            backs.push(Back {
                why: "You said you still love it".into(),
                ..back
            });
            backs.extend(others.next());
        }
        backs.extend(others);
        backs
    }

    /// Songs the listener surely likes, for a session's start and for when
    /// they want nothing new: some of their favourites now, not heard since
    /// yesterday, one of each artist.
    pub(crate) fn favourites(&self, now: u64, random: &mut Random) -> Vec<Back> {
        let mut best: Vec<(f64, &String)> =
            self.songs()
                .iter()
                .filter(|(id, song)| {
                    song.kind == Some(TrackKind::Song)
                        && song.thumb.is_some()
                        && (song.plays >= 2 || song.rating == Some(Rating::Like))
                        && song.plays > song.skipped * 2
                        && now.saturating_sub(song.last) >= FAVOURITE_QUIET
                        && self.met.get(*id).is_none_or(|met| {
                            now.saturating_sub(met.last) >= FAVOURITE_REST_DAYS * DAY
                        })
                        && !self.unwanted(&song.track(id))
                        && !self.sent_away(id, now)
                })
                .map(|(id, song)| (song.weight(now), id))
                .filter(|(weight, _)| *weight > 0.0)
                .collect();
        best.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
        best.truncate(FAVOURITES);
        let mut drawn: Vec<(f64, &String)> = best
            .into_iter()
            .map(|(weight, id)| (random.unit().powf(1.0 / weight), id))
            .collect();
        drawn.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut artists: HashSet<String> = HashSet::new();
        drawn
            .into_iter()
            .map(|(_, id)| {
                let song = &self.songs()[id];
                let why = if song.plays >= 4 {
                    "One you play a lot"
                } else if song.rating == Some(Rating::Like) {
                    "One you like"
                } else {
                    "One you played lately"
                };
                Back {
                    track: song.track(id),
                    why: why.into(),
                }
            })
            .filter(|back| {
                let keys = track_keys(&back.track);
                let new = !keys.iter().any(|key| artists.contains(key));
                artists.extend(keys);
                new
            })
            .collect()
    }

    /// The mix of a session: the usual one, with a little more or less new
    /// in it once enough new songs show how they do.
    pub fn mix(&self, now: u64) -> Mix {
        let since = now.saturating_sub(MIX_DAYS * DAY);
        let new: Vec<&Picked> = self
            .picks
            .iter()
            .filter(|pick| pick.at >= since && matches!(pick.kind, Kind::New | Kind::Bold))
            .collect();
        let mut mix = Mix::USUAL;
        if new.len() < ENOUGH_NEW {
            return mix;
        }
        let finished = new
            .iter()
            .filter(|pick| pick.outcome == Outcome::Finished)
            .count();
        let share = finished as f64 / new.len() as f64;
        let more = if share < 0.35 {
            -2.0
        } else if share > 0.65 {
            2.0
        } else {
            0.0
        };
        mix.new += more;
        mix.old -= more;
        mix
    }

    /// How the station's new songs did from `since` to `now`.
    pub fn score(&self, since: u64, now: u64) -> Score {
        let mut score = Score::default();
        let mut counted: HashSet<&str> = HashSet::new();
        for pick in self
            .picks
            .iter()
            .filter(|pick| (since..=now).contains(&pick.at))
            .filter(|pick| matches!(pick.kind, Kind::New | Kind::Bold))
        {
            if !counted.insert(&pick.id) {
                continue;
            }
            score.new += 1;
            score.finished += u32::from(pick.outcome == Outcome::Finished);
            let again = self.met.get(&pick.id).is_some_and(|met| met.own > 0);
            score.kept += u32::from(again || self.liked(&pick.id));
        }
        score
    }
}

/// `track` as its row shows it: liked or not.
fn as_liked(track: &Track, liked: bool) -> Track {
    Track {
        like: if liked {
            Some(Rating::Like)
        } else {
            track.like
        },
        ..track.clone()
    }
}

/// "today", "yesterday", "5 days ago", "3 weeks ago", "2 months ago".
fn ago(seconds: u64) -> String {
    let days = seconds / DAY;
    match days {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..=13 => format!("{days} days ago"),
        14..=59 => format!("{} weeks ago", days / 7),
        60..=364 => format!("{} months ago", days / 30),
        _ => "over a year ago".into(),
    }
}

/// The month of a moment ("August"), with its year when that is not this
/// year's.
fn month(at: u64, now: u64) -> String {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let (year, month) = crate::radar::year_and_month(at);
    let name = NAMES[(month as usize - 1).min(11)];
    if year == crate::radar::year_of(now) {
        name.into()
    } else {
        format!("{name} {year}")
    }
}

/// The account's Liked Music, newest first, as its page last showed it:
/// noted whenever that page loads, never asked for by itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Likes {
    songs: Vec<LikedSong>,
}

/// A liked song, as short as playing it again allows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LikedSong {
    id: String,
    title: String,
    artists: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    artist_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    album: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    album_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thumb: Option<Thumb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    length: Option<u32>,
    kind: TrackKind,
    /// YouTube still offers it.
    playable: bool,
    explicit: bool,
}

impl LikedSong {
    fn of(track: &Track) -> Self {
        Self {
            id: track.video_id.clone(),
            title: track.title.clone(),
            artists: track.artists.clone(),
            artist_id: track.artist_id.clone(),
            album: track.album.clone(),
            album_id: track.album_id.clone(),
            thumb: track.thumbnail.clone(),
            length: track.duration_seconds,
            kind: track.kind.clone(),
            playable: track.playable,
            explicit: track.explicit(),
        }
    }

    fn track(&self) -> Track {
        Track {
            video_id: self.id.clone(),
            title: self.title.clone(),
            artists: self.artists.clone(),
            artist_id: self.artist_id.clone(),
            album: self.album.clone(),
            album_id: self.album_id.clone(),
            thumbnail: self.thumb.clone(),
            duration_seconds: self.length,
            kind: self.kind.clone(),
            playable: self.playable,
            like: Some(Rating::Like),
            more: self.explicit.then(|| {
                Box::new(crate::read::TrackMore {
                    explicit: true,
                    ..Default::default()
                })
            }),
            ..Track::default()
        }
    }
}

impl Likes {
    pub fn len(&self) -> usize {
        self.songs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    /// Takes in Liked Music from its newest song down, as far as it was
    /// read (`top`). What was known below that stays; what was known above
    /// and is not there now is liked no more. True when something changed.
    pub fn read(&mut self, top: &[Track]) -> bool {
        let top: Vec<&Track> = top.iter().filter(|t| !t.video_id.is_empty()).collect();
        if top.is_empty() {
            return false;
        }
        let read: HashSet<&str> = top.iter().map(|t| t.video_id.as_str()).collect();
        // Where the part read ends in what was known: at its last song known
        // before. (Not at the lowest one known: a song liked again comes to
        // the top from anywhere.)
        let below = top
            .iter()
            .rev()
            .find_map(|t| self.songs.iter().position(|song| song.id == t.video_id))
            .map_or(0, |place| place + 1);
        let rest = self.songs[below..]
            .iter()
            .filter(|song| !read.contains(song.id.as_str()));
        let songs: Vec<LikedSong> = top
            .iter()
            .map(|track| LikedSong::of(track))
            .chain(rest.cloned())
            .take(MOST_LIKES)
            .collect();
        let changed = songs != self.songs;
        self.songs = songs;
        changed
    }

    /// The same, from the first part Radar reads each day: only where the
    /// list was read before, as that part alone would pass for all of it.
    pub fn read_newest(&mut self, top: &[Track]) -> bool {
        !self.is_empty() && self.read(top)
    }

    /// A song's rating changed here. True when the list did.
    pub fn rated(&mut self, track: &Track, rating: Rating) -> bool {
        // Nothing read yet: one like alone would pass for the whole list.
        if self.songs.is_empty() || track.video_id.is_empty() {
            return false;
        }
        let before = self.songs.len();
        self.songs.retain(|song| song.id != track.video_id);
        if rating == Rating::Like {
            self.songs.insert(0, LikedSong::of(track));
            self.songs.truncate(MOST_LIKES);
            return true;
        }
        self.songs.len() != before
    }

    /// The older likes: without the newest quarter, and [`NEW_LIKES`] at
    /// least.
    fn older(&self) -> &[LikedSong] {
        let newest = (self.songs.len() / 4).max(NEW_LIKES);
        self.songs.get(newest..).unwrap_or_default()
    }

    /// Every liked song's ID, and its name and first artist
    /// ([`names::song_key`]).
    pub(crate) fn names(&self) -> impl Iterator<Item = (&str, String)> {
        self.songs.iter().map(|song| {
            (
                song.id.as_str(),
                names::song_key(&song.title, &song.artists),
            )
        })
    }

    fn has(&self, track: &Track) -> bool {
        self.songs.iter().any(|song| song.id == track.video_id)
    }

    /// Whether `track` stands among the newest likes ([`Likes::older`]).
    fn newest(&self, track: &Track) -> bool {
        let newest = (self.songs.len() / 4).max(NEW_LIKES);
        self.songs
            .iter()
            .take(newest)
            .any(|song| song.id == track.video_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radar::{AccountPlays, Ago, Ending};

    const NOW: u64 = 1_798_000_000;

    fn song(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: format!("Artist {id}"),
            kind: TrackKind::Song,
            playable: true,
            thumbnail: Some(Thumb {
                url: format!("https://x/{id}"),
                width: 1,
                height: 1,
            }),
            ..Track::default()
        }
    }

    fn by_radar(listening: &mut Listening, id: &str, ending: Ending, at: u64) {
        let heard = match ending {
            Ending::Skipped => 5.0,
            Ending::Stopped => 60.0,
            Ending::Finished => 200.0,
        };
        listening.played_by_radar(&song(id), Kind::New, heard, 200.0, ending, at);
    }

    fn ids(backs: &[Back]) -> Vec<&str> {
        backs.iter().map(|b| b.track.video_id.as_str()).collect()
    }

    fn old(listening: &Listening, radar: &Radar, likes: &Likes) -> Vec<String> {
        let mut backs = listening.old_loves(radar, likes, NOW, &mut Random::new(1));
        backs.sort_by(|a, b| a.track.video_id.cmp(&b.track.video_id));
        ids(&backs).into_iter().map(String::from).collect()
    }

    #[test]
    fn a_liked_find_returns_three_times_further_and_further_apart() {
        let mut listening = Listening::default();
        let mut at = NOW;
        by_radar(&mut listening, "a", Ending::Finished, at);
        listening.rated(&song("a"), Rating::Like, at);
        assert!(listening.finds_due(at + 4 * DAY).is_empty());
        for (days, why) in [
            (5, "Found in Radar 5 days ago"),
            (16, "Found in Radar 3 weeks ago"),
            (40, "Found in Radar 2 months ago"),
        ] {
            assert!(listening.finds_due(at + (days - 1) * DAY).is_empty());
            at += days * DAY;
            let due = listening.finds_due(at);
            assert_eq!(ids(&due), ["a"]);
            assert_eq!(due[0].why, why);
            assert_eq!(due[0].track.like, Some(Rating::Like));
            listening.played_by_radar(&song("a"), Kind::Find, 200., 200., Ending::Finished, at);
        }
        assert!(listening.finds_due(at + 300 * DAY).is_empty());
        assert_eq!(listening.met()["a"].times, 4);
        assert_eq!(listening.met()["a"].own, 0);
    }

    #[test]
    fn which_finds_return() {
        let mut listening = Listening::default();
        // Heard to its end, no word: once, after two weeks.
        by_radar(&mut listening, "quiet", Ending::Finished, NOW);
        // Skipped: never.
        by_radar(&mut listening, "skipped", Ending::Skipped, NOW);
        // Disliked: never.
        by_radar(&mut listening, "no", Ending::Finished, NOW);
        listening.rated(&song("no"), Rating::Dislike, NOW);
        // Liked, and played by the listener since: later.
        by_radar(&mut listening, "own", Ending::Finished, NOW);
        listening.rated(&song("own"), Rating::Like, NOW);
        let at = NOW + 4 * DAY;
        listening.played(&song("own"), 200.0, 200.0, Ending::Finished, at);
        assert_eq!(listening.met()["own"].own, 1);
        assert!(listening.finds_due(NOW + 6 * DAY).is_empty());
        assert_eq!(ids(&listening.finds_due(NOW + 9 * DAY)), ["own"]);
        let later = NOW + 14 * DAY;
        assert_eq!(ids(&listening.finds_due(later)), ["own", "quiet"]);
        listening.played_by_radar(
            &song("quiet"),
            Kind::Find,
            200.,
            200.,
            Ending::Finished,
            later,
        );
        assert_eq!(ids(&listening.finds_due(later + 90 * DAY)), ["own"]);
        // A liked find skipped on its return rests.
        listening.played_by_radar(&song("own"), Kind::Find, 5., 200., Ending::Skipped, later);
        assert!(listening.finds_due(later + 60 * DAY).is_empty());
        assert_eq!(ids(&listening.finds_due(later + 90 * DAY)), ["own"]);
    }

    /// Liked as it plays for the first time, before the play is noted.
    #[test]
    fn a_like_during_the_first_play_counts() {
        let mut listening = Listening::default();
        listening.rated(&song("a"), Rating::Like, NOW - 60);
        by_radar(&mut listening, "a", Ending::Finished, NOW);
        assert_eq!(listening.score(0, NOW).kept, 1);
        assert_eq!(ids(&listening.finds_due(NOW + 5 * DAY)), ["a"]);
    }

    /// Played over and over the same day, or on after a restart: one play of
    /// the station's, and the returns still to come.
    #[test]
    fn a_find_on_repeat_still_returns() {
        let mut listening = Listening::default();
        for n in 0..5 {
            by_radar(&mut listening, "a", Ending::Finished, NOW + n * 200);
        }
        listening.rated(&song("a"), Rating::Like, NOW);
        let met = &listening.met()["a"];
        assert_eq!((met.times, met.own, listening.picks.len()), (1, 4, 1));
        assert_eq!(ids(&listening.finds_due(NOW + 6 * DAY)), ["a"]);

        let mut listening = Listening::default();
        by_radar(&mut listening, "b", Ending::Stopped, NOW);
        assert_eq!(listening.score(0, NOW).finished, 0);
        let later = NOW + 2 * DAY;
        listening.played_on(&song("b"), 60., 200., Ending::Finished, later);
        let met = &listening.met()["b"];
        assert_eq!((met.times, met.own), (1, 0));
        assert_eq!(
            listening.score(0, later),
            Score {
                new: 1,
                finished: 1,
                kept: 0
            }
        );
    }

    /// Skipped by mistake, then gone back to and heard.
    #[test]
    fn a_skip_taken_back_holds_nothing_against_a_song() {
        let mut listening = Listening::default();
        by_radar(&mut listening, "a", Ending::Skipped, NOW);
        by_radar(&mut listening, "a", Ending::Finished, NOW + 210);
        listening.rated(&song("a"), Rating::Like, NOW + 210);
        assert_eq!(listening.score(0, NOW + 300).finished, 1);
        assert_eq!(ids(&listening.finds_due(NOW + 6 * DAY)), ["a"]);
    }

    /// Of thousands of old likes, the ones My Supermix brings back still
    /// come most; and one no longer liked never.
    #[test]
    fn the_mixs_old_songs_come_before_thousands_of_likes() {
        let mut likes = Likes::default();
        let all: Vec<Track> = (0..3300).map(|n| song(&format!("l{n}"))).collect();
        likes.read(&all);
        let mut listening = Listening::default();
        let radar = Radar {
            old: (0..60)
                .map(|n| as_liked(&song(&format!("m{n}")), true))
                .collect(),
            ..Radar::default()
        };
        let mut from_mix = 0;
        for seed in 0..20 {
            let backs = listening.old_loves(&radar, &likes, NOW, &mut Random::new(seed));
            let first = &backs[..5];
            from_mix += ids(first).iter().filter(|id| id.starts_with('m')).count();
        }
        assert!((50..=85).contains(&from_mix), "{from_mix} of 100");
        listening.played(&song("m0"), 200., 200., Ending::Finished, NOW - 200 * DAY);
        listening.rated(&song("m0"), Rating::Indifferent, NOW);
        let backs = listening.old_loves(&radar, &likes, NOW, &mut Random::new(1));
        assert!(!ids(&backs).contains(&"m0"));
        // Nor one never played here.
        listening.rated(&song("m1"), Rating::Indifferent, NOW);
        let backs = listening.old_loves(&radar, &likes, NOW, &mut Random::new(1));
        assert!(!ids(&backs).contains(&"m1"));
    }

    /// A song played on the phone counts as the listener's own, but not
    /// one that is only the station's own play in History.
    #[test]
    fn a_find_played_on_the_phone_is_the_listeners_own() {
        let mut listening = Listening::default();
        by_radar(&mut listening, "a", Ending::Finished, NOW - 5 * DAY);
        by_radar(&mut listening, "b", Ending::Finished, NOW - 3600);
        let account = AccountPlays {
            history: vec![(song("a"), Ago::Today), (song("b"), Ago::Today)],
            ..AccountPlays::default()
        };
        listening.take_account(&account, NOW);
        listening.take_account(&account, NOW);
        assert_eq!(listening.met()["a"].own, 1);
        assert_eq!(listening.met()["b"].own, 0);
        let score = listening.score(NOW - 7 * DAY, NOW);
        assert_eq!(
            score,
            Score {
                new: 2,
                finished: 2,
                kept: 1
            }
        );
    }

    #[test]
    fn old_loves_are_liked_and_not_heard_for_long() {
        let liked = |id: &str| as_liked(&song(id), true);
        let mut listening = Listening::default();
        // Heard last week, and another version of one that was.
        listening.played(&song("week"), 200., 200., Ending::Finished, NOW - 7 * DAY);
        let version = Track {
            title: "Song week (Remastered)".into(),
            artists: "Artist week".into(),
            ..liked("version")
        };
        // Not Interested in, and one skipped twice as it came back.
        listening.rated(&song("no"), Rating::Dislike, NOW - 400 * DAY);
        for days in [330, 170] {
            let at = NOW - days * DAY;
            listening.played_by_radar(&song("twice"), Kind::Old, 5., 200., Ending::Skipped, at);
        }
        // Played often once, then no more: the record alone knows.
        for days in [200, 190] {
            let at = NOW - days * DAY;
            listening.played(&song("once"), 200., 200., Ending::Finished, at);
        }
        let radar = Radar {
            known: vec!["history".into()],
            old: vec![
                liked("week"),
                version,
                liked("no"),
                liked("twice"),
                liked("history"),
                song("not liked"),
                liked("good"),
                Track {
                    kind: TrackKind::Other("UGC".into()),
                    ..liked("fan's video")
                },
            ],
            ..Radar::default()
        };
        assert_eq!(old(&listening, &radar, &Likes::default()), ["good", "once"]);
        let backs = listening.old_loves(&radar, &Likes::default(), NOW, &mut Random::new(1));
        let once = backs.iter().find(|b| b.track.video_id == "once").unwrap();
        assert_eq!(
            once.why,
            format!("Not played here since {}", month(NOW - 190 * DAY, NOW))
        );
        // Heard now, it is an old one no more, for as long again.
        listening.played_by_radar(&liked("good"), Kind::Old, 200., 200., Ending::Finished, NOW);
        assert_eq!(old(&listening, &radar, &Likes::default()), ["once"]);
        // Liked Music as last read: its older part, and it says which of the
        // mix's songs are liked (or were lately).
        let all: Vec<Track> = (0..NEW_LIKES + 2)
            .map(|n| match n {
                3 => song("good"),
                101 => song("not liked"),
                n => song(&format!("l{n:03}")),
            })
            .collect();
        let mut likes = Likes::default();
        likes.read(&all);
        assert_eq!(
            old(&Listening::default(), &radar, &likes),
            // (One of the two versions of a song.)
            ["l100", "no", "not liked", "twice", "week"]
        );
    }

    #[test]
    fn liked_music_is_kept_as_it_was_read() {
        let songs = |ids: &[&str]| ids.iter().map(|id| song(id)).collect::<Vec<_>>();
        let kept =
            |likes: &Likes| -> Vec<String> { likes.songs.iter().map(|s| s.id.clone()).collect() };
        let mut likes = Likes::default();
        // A like before the list was ever read says nothing of it.
        assert!(!likes.rated(&song("x"), Rating::Like));
        assert!(likes.read(&songs(&["e", "d", "c", "b", "a"])));
        assert!(!likes.read(&songs(&["e", "d"])));
        // One liked since at the top, one no longer liked gone, what lies
        // below what was read kept.
        assert!(likes.read(&songs(&["f", "e", "c"])));
        assert_eq!(kept(&likes), ["f", "e", "c", "b", "a"]);
        // An old one liked again on the phone comes first; nothing is lost.
        let mut again = likes.clone();
        assert!(again.read(&songs(&["a", "f"])));
        assert_eq!(kept(&again), ["a", "f", "e", "c", "b"]);
        assert!(likes.rated(&song("b"), Rating::Like));
        assert!(likes.rated(&song("a"), Rating::Dislike));
        assert!(!likes.rated(&song("a"), Rating::Indifferent));
        assert_eq!(kept(&likes), ["b", "f", "e", "c"]);
        let text = serde_json::to_string(&likes).unwrap();
        assert_eq!(serde_json::from_str::<Likes>(&text).unwrap(), likes);
        assert_eq!(likes.songs[0].track(), as_liked(&song("b"), true));
    }

    #[test]
    fn a_favourite_begins_a_session_and_rests() {
        let mut listening = Listening::default();
        let mut random = Random::new(1);
        for days in [2, 3, 4, 5] {
            let at = NOW - days * DAY;
            listening.played(&song("a"), 200., 200., Ending::Finished, at);
        }
        // Played once and not liked; heard today; mostly skipped.
        listening.played(&song("b"), 200., 200., Ending::Finished, NOW - 3 * DAY);
        for _ in 0..5 {
            listening.played(&song("c"), 200., 200., Ending::Finished, NOW - 3600);
        }
        let favourites = listening.favourites(NOW, &mut random);
        let back = favourites.iter().find(|b| b.track.video_id == "a");
        let back = back.expect("a").clone();
        assert_eq!(favourites.len(), 1, "one of each artist, none heard today");
        assert_eq!(back.track.video_id, "a");
        assert_eq!(back.why, "One you play a lot");
        listening.played_by_radar(
            &back.track,
            Kind::Favourite,
            200.,
            200.,
            Ending::Finished,
            NOW,
        );
        let next = listening.favourites(NOW + 3 * DAY, &mut random);
        assert!(!ids(&next).contains(&"a"));
        let later = NOW + 15 * DAY;
        assert!(!listening.favourites(later, &mut random).is_empty());
        let none = Listening::default().favourites(NOW, &mut random);
        assert!(none.is_empty());
    }

    #[test]
    fn finds_are_the_new_songs_kept_the_last_first() {
        let mut listening = Listening::default();
        by_radar(&mut listening, "liked", Ending::Finished, NOW - 9 * DAY);
        listening.rated(&song("liked"), Rating::Like, NOW - 9 * DAY);
        by_radar(&mut listening, "again", Ending::Finished, NOW - 6 * DAY);
        let at = NOW - 2 * DAY;
        listening.played(&song("again"), 200., 200., Ending::Finished, at);
        by_radar(&mut listening, "once", Ending::Finished, NOW - 5 * DAY);
        by_radar(&mut listening, "gone", Ending::Finished, NOW - 4 * DAY);
        listening.rated(&song("gone"), Rating::Dislike, NOW - 4 * DAY);
        // An old love is no find.
        listening.played_by_radar(&song("old"), Kind::Old, 200., 200., Ending::Finished, NOW);
        listening.rated(&song("old"), Rating::Like, NOW);
        let finds =
            |l: &Listening| -> Vec<String> { l.finds().into_iter().map(|t| t.video_id).collect() };
        assert_eq!(finds(&listening), ["again", "liked"]);
        // No longer liked: gone from them.
        listening.rated(&song("liked"), Rating::Indifferent, NOW);
        assert_eq!(finds(&listening), ["again"]);
    }

    #[test]
    fn the_mix_follows_how_new_songs_do_once_there_are_enough() {
        let after = |finished: usize, skipped: usize| {
            let mut listening = Listening::default();
            for n in 0..finished + skipped {
                let ending = if n < finished {
                    Ending::Finished
                } else {
                    Ending::Skipped
                };
                by_radar(&mut listening, &format!("s{n}"), ending, NOW - DAY);
            }
            listening.mix(NOW)
        };
        assert_eq!(after(0, 49), Mix::USUAL);
        assert_eq!(after(25, 25), Mix::USUAL);
        assert_eq!((after(10, 40).new, after(10, 40).old), (8.0, 7.0));
        assert_eq!((after(40, 10).new, after(40, 10).old), (12.0, 3.0));
        let sum = |mix: Mix| mix.new + mix.bold + mix.find + mix.old;
        for mix in [after(0, 0), after(10, 40), after(40, 10)] {
            assert_eq!(sum(mix), Mix::OF);
        }
    }

    #[test]
    fn times_ago_and_months_are_said_plainly() {
        for (days, words) in [
            (0, "today"),
            (1, "yesterday"),
            (13, "13 days ago"),
            (14, "2 weeks ago"),
            (60, "2 months ago"),
            (400, "over a year ago"),
        ] {
            assert_eq!(ago(days * DAY + 5), words);
        }
        // 23 December 2026.
        assert_eq!(month(NOW, NOW), "December");
        assert_eq!(month(NOW - 23 * DAY, NOW), "November");
        assert_eq!(month(NOW - 365 * DAY, NOW), "December 2025");
    }

    /// A record of an older YTFast reads, and one read by it would too.
    #[test]
    fn an_older_record_reads() {
        let older =
            r#"{"songs":{"a":{"title":"A","artists":"X","plays":2,"finished":2,"last":5}}}"#;
        let listening: Listening = serde_json::from_str(older).unwrap();
        assert_eq!(listening.songs()["a"].kind, None);
        assert!(listening.met().is_empty());
    }
}
