//! Radar's station: the Radar page's one button plays new songs and ones
//! that come back, chosen one at a time, and what the listener does with
//! each steers what comes next.
//!
//! Each pick is first a kind ([`Kind`]). A session begins with a song the
//! listener surely likes, then a new one, then one they loved long ago;
//! from there each kind keeps its share ([`Listening::mix`]), and never do
//! two known songs follow each other while there are new ones. Old songs
//! and finds come from [`crate::comeback`], new ones from Radar's pool
//! ([`Radar::pool`]): first a genre, the one furthest behind its share of
//! the listener's genres ([`crate::radar::eased`]), each share leaned by the
//! session (a like raises a genre, a dislike lowers it), then the song of
//! that genre that suits best now: its score in the pool, times the
//! session's leanings toward its artist and the songs whose radios
//! suggested it. An artist just played waits. A bold pick, of any genre, is
//! drawn from further down the ranking, so the station keeps finding what
//! the listener did not know they liked, and learns from it; it comes only
//! after two songs that went well, as a new song costs more patience after
//! one that did not (Pandora's engineers, RecSys 2017).
//!
//! A song liked in the station brings its own radio (one request, asked
//! by the app), whose songs count as much as a favourite's; when few new
//! songs are left, the radio of a song liked or heard to its end in the
//! station refills it, at most once every few songs.

use std::collections::{HashMap, HashSet};

use crate::comeback::{Back, Kind, Likes, Mix};
use crate::names;
use crate::radar::{Listening, Pick, Radar, Random, eased, knows_song, track_keys};
use crate::read::{Rating, Track, TrackKind};

/// How the listener took a song the station played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Liked,
    Disliked,
    /// Skipped in its first seconds.
    Skipped,
    /// Heard to its end, or nearly.
    Finished,
}

/// A bold pick is drawn from these places of the ranking, each as likely
/// as the square root of its score...
const BOLD_FROM: usize = 5;
const BOLD_TO: usize = 40;
/// ...and comes after so many songs in a row that went well.
const WELL_BEFORE_BOLD: u32 = 2;
/// An artist waits this many picks after one of theirs; one the session
/// leans to this far (a like), only so many.
const ARTIST_GAP: usize = 9;
const LEANED: f64 = 1.5;
const LEANED_GAP: usize = 3;
/// With fewer songs than this left, the station asks for a radio...
const LOW: usize = 30;
/// ...and not again before this many more picks.
const ASK_EVERY: u32 = 3;
/// What a radio of a song liked in the station counts, as a favourite's
/// weight counts for its radio.
const LIKED_WEIGHT: f64 = 3.0;
/// How far one reaction moves the station, on the song's artist, its
/// genre, and the songs whose radios suggested it.
pub(crate) const LIKED: [f64; 3] = [1.6, 1.25, 1.3];
pub(crate) const DISLIKED: [f64; 3] = [0.15, 0.75, 0.6];
pub(crate) const SKIPPED: [f64; 3] = [0.6, 0.9, 0.85];
pub(crate) const FINISHED: [f64; 3] = [1.15, 1.05, 1.1];
/// Leanings stay within these.
const LEAST: f64 = 0.05;
const MOST: f64 = 5.0;
/// The share of songs of genres the listener does not play (or of no
/// known genre), when the listener's genres are known.
const OTHERS: f64 = 0.1;
/// An artist leaned below this (a dislike, or a few early skips) is left
/// out of the station from then on.
const SHUT_OUT: f64 = 0.3;
/// So many early skips (or dislikes) in a row, the last of a new song, mean
/// that the listener wants nothing new now: so many songs they know follow.
const NOT_NOW: u32 = 2;
const KNOWN_FOR: u32 = 3;

pub struct Station {
    pool: Vec<Pick>,
    /// Songs the station has queued (or played), and songs the listener
    /// knew from YouTube when Radar was made.
    used: HashSet<String>,
    /// Their names ([`names::song_key`]): no version of one plays too.
    used_names: HashSet<String>,
    known: HashSet<String>,
    /// Songs the listener liked at any time, and My Supermix's: by their
    /// names too, so another version of one is no new song.
    familiar: HashSet<String>,
    familiar_names: HashSet<String>,
    /// The listener's genres, eased, and how many picks each has had
    /// (the others under "").
    targets: Vec<(String, f64)>,
    picked: HashMap<String, u32>,
    new_picked: u32,
    /// The songs that may come back, each kind in the order it is taken.
    favourites: Vec<Back>,
    finds: Vec<Back>,
    olds: Vec<Back>,
    /// New songs whose clips the listener liked as they tuned Radar, each
    /// with its genre: before any other new one.
    clips: Vec<(Back, Option<String>)>,
    mix: Mix,
    /// The picks so far (without those given back), in order, and why each
    /// song plays.
    order: Vec<(String, Kind)>,
    why: HashMap<String, (Kind, String)>,
    /// Songs in a row that went well, as the listener took them.
    well: u32,
    /// Songs in a row skipped early or disliked; how many songs the
    /// listener knows come before a new one again ([`NOT_NOW`]); and those
    /// picked so, which count for nothing in the mix.
    badly: u32,
    /// (Each song once: a dislike and then Next are one.)
    bad: Option<String>,
    known_for: u32,
    aside: HashSet<String>,
    /// (Not when one of those was skipped too: they are done with then.)
    knowing: bool,
    /// The session's leanings: by artist key, by genre, by seed song. It
    /// begins with what Radar remembers ([`Listening::leanings`]).
    artists: HashMap<String, f64>,
    genres: HashMap<String, f64>,
    /// The artists' as it began.
    remembered: HashMap<String, f64>,
    seeds: HashMap<String, f64>,
    /// The artists of the last picks, newest last.
    recent: Vec<Vec<String>>,
    random: Random,
    /// Songs whose radio was asked for; songs liked, and heard to their
    /// end, in the station (newest last); picks since a radio was asked.
    asked: HashSet<String>,
    liked: Vec<String>,
    finished: Vec<String>,
    since_asked: u32,
}

impl Station {
    /// A station of `radar`'s pool, mixed as the listener's genres are now
    /// (`now`, seconds since 1970), with the songs that come back (`likes`:
    /// Liked Music as last read). `seed` makes its draws: another each time.
    pub fn new(radar: &Radar, listening: &Listening, likes: &Likes, now: u64, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let (familiar, familiar_names): (HashSet<String>, HashSet<String>) = likes
            .names()
            .map(|(id, name)| (id.to_string(), name))
            .chain(
                radar
                    .old
                    .iter()
                    .chain(listening.clips_heard())
                    .map(|t| (t.video_id.clone(), name_of(t))),
            )
            .unzip();
        let leanings = listening.leanings(now);
        let new =
            |pick: &&Pick| !knows_song(&pick.track, |id| familiar.contains(id), &familiar_names);
        Self {
            favourites: listening.favourites(now, &mut random),
            finds: listening.finds_due(now),
            olds: listening.old_loves(radar, likes, now, &mut random),
            clips: listening.clips_liked(now),
            mix: listening.mix(now),
            order: Vec::new(),
            why: HashMap::new(),
            well: 0,
            badly: 0,
            bad: None,
            known_for: 0,
            aside: HashSet::new(),
            knowing: false,
            pool: radar.pool.iter().filter(new).cloned().collect(),
            used: HashSet::new(),
            used_names: HashSet::new(),
            known: radar.known.iter().cloned().collect(),
            familiar,
            familiar_names,
            targets: listening
                .tastes(now)
                .map(|t| eased(&t.genres))
                .unwrap_or_default(),
            picked: HashMap::new(),
            new_picked: 0,
            remembered: leanings.artists.clone(),
            artists: leanings.artists,
            genres: leanings.genres,
            seeds: HashMap::new(),
            recent: Vec::new(),
            random,
            asked: HashSet::new(),
            liked: Vec::new(),
            finished: Vec::new(),
            since_asked: ASK_EVERY,
        }
    }

    /// Whether a song of the pool may still play: not played or queued
    /// by the station, new to the listener, not unwanted, and not of an
    /// artist the station turned away from ([`SHUT_OUT`]).
    fn open(&self, pick: &Pick, listening: &Listening) -> bool {
        let id = &pick.track.video_id;
        pick.track.playable
            && !self.is_used(&pick.track)
            && !self.known.contains(id)
            && !listening.knows(id)
            && !listening.unwanted(&pick.track)
            && self.leaning(&track_keys(&pick.track)) >= SHUT_OUT
    }

    /// Whether the song, or a version of it, was played or queued here.
    fn is_used(&self, track: &Track) -> bool {
        self.used.contains(&track.video_id) || self.used_names.contains(&name_of(track))
    }

    fn uses(&mut self, track: &Track) {
        self.used.insert(track.video_id.clone());
        self.used_names.insert(name_of(track));
    }

    /// The leaning toward an artist (by its keys): 1 until a reaction
    /// moves it, here or on another day.
    fn leaning(&self, keys: &[String]) -> f64 {
        keys.iter()
            .find_map(|k| self.artists.get(k))
            .copied()
            .unwrap_or(1.0)
    }

    /// The songs that may still play.
    pub fn left(&self, listening: &Listening) -> usize {
        self.pool.iter().filter(|p| self.open(p, listening)).count()
    }

    /// Whether the song came from the station.
    pub fn owns(&self, video_id: &str) -> bool {
        self.why.contains_key(video_id)
    }

    /// Why the station plays a song it queued: its kind, and the line that
    /// says so ("One of your older likes").
    pub fn why(&self, video_id: &str) -> Option<(Kind, &str)> {
        self.why
            .get(video_id)
            .map(|(kind, words)| (*kind, words.as_str()))
    }

    /// The genre a new song of the station's is played for.
    pub fn genre_of(&self, video_id: &str) -> Option<&str> {
        let pick = self.pool.iter().find(|p| p.track.video_id == video_id);
        let genre = match pick {
            Some(pick) => &pick.genre,
            None => {
                let clip = |(back, _): &&(Back, _)| back.track.video_id == video_id;
                &self.clips.iter().find(clip)?.1
            }
        };
        genre.as_deref()
    }

    /// Whether songs the listener knows come next, for they wanted nothing
    /// new ([`NOT_NOW`]).
    pub fn only_known(&self) -> bool {
        self.known_for > 0
    }

    /// The genre a song is counted under: its own when the listener plays
    /// it, else none (the others).
    fn bucket<'a>(&self, genre: Option<&'a str>) -> Option<&'a str> {
        genre.filter(|g| self.targets.iter().any(|(t, _)| t == g))
    }

    /// The genre whose turn it is: of those with songs left, the one
    /// furthest behind its share (leaned by the session), `None` for the
    /// others. Only when the listener's genres are known.
    fn turn<'a>(&self, open: &[(usize, f64, Option<&'a str>)]) -> Option<Option<&'a str>> {
        if self.targets.is_empty() {
            return None;
        }
        let mut shares: Vec<(Option<&'a str>, f64)> = Vec::new();
        for (_, _, genre) in open {
            let bucket = self.bucket(*genre);
            if shares.iter().any(|(b, _)| *b == bucket) {
                continue;
            }
            let share = match bucket {
                Some(g) => {
                    let target = self
                        .targets
                        .iter()
                        .find(|(t, _)| t == g)
                        .map_or(0.0, |(_, share)| *share);
                    target * self.genres.get(g).copied().unwrap_or(1.0)
                }
                None => OTHERS,
            };
            shares.push((bucket, share));
        }
        let sum: f64 = shares.iter().map(|(_, share)| share).sum();
        if sum <= 0.0 {
            return None;
        }
        let picks = f64::from(self.new_picked + 1);
        shares
            .into_iter()
            .map(|(bucket, share)| {
                let had = f64::from(
                    self.picked
                        .get(bucket.unwrap_or_default())
                        .copied()
                        .unwrap_or(0),
                );
                (bucket, share / sum * picks - had, share)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)))
            .map(|(bucket, _, _)| bucket)
    }

    /// How well a song suits now, within its genre.
    fn score(&self, pick: &Pick) -> f64 {
        let keys = track_keys(&pick.track);
        let artist = self.leaning(&keys);
        let genre = pick
            .genre
            .as_ref()
            .and_then(|g| self.genres.get(g))
            .copied()
            .unwrap_or(1.0);
        let seed = pick
            .seeds
            .iter()
            .map(|s| self.seeds.get(s).copied().unwrap_or(1.0))
            .reduce(f64::max)
            .unwrap_or(1.0);
        let gap = if self.waits(&keys) { 0.05 } else { 1.0 };
        pick.score * artist * genre * seed * gap
    }

    /// Whether an artist played too lately to play again.
    fn waits(&self, keys: &[String]) -> bool {
        let before = keys.iter().find_map(|k| self.remembered.get(k));
        let gap = if self.leaning(keys) / before.copied().unwrap_or(1.0) >= LEANED {
            LEANED_GAP
        } else {
            ARTIST_GAP
        };
        self.recent
            .iter()
            .rev()
            .take(gap)
            .any(|played| played.iter().any(|k| keys.contains(k)))
    }

    /// The first of `backs` that may play now: not played or queued here,
    /// not unwanted since, its artist not turned away from, nor just played
    /// (unless `any`).
    fn back<'a>(&self, backs: &'a [Back], listening: &Listening, any: bool) -> Option<&'a Back> {
        let open = |back: &&Back| {
            !self.is_used(&back.track)
                && !listening.unwanted(&back.track)
                && self.leaning(&track_keys(&back.track)) >= SHUT_OUT
        };
        backs
            .iter()
            .filter(open)
            .find(|back| any || !self.waits(&track_keys(&back.track)))
    }

    /// The kinds to try for the next pick, the best first.
    fn kinds(&self) -> Vec<Kind> {
        if self.only_known() {
            return vec![Kind::Favourite, Kind::Find, Kind::Old, Kind::New];
        }
        match self.order.len() {
            0 => return vec![Kind::Favourite, Kind::Old, Kind::New, Kind::Find],
            1 => return vec![Kind::New, Kind::Old, Kind::Find],
            2 => return vec![Kind::Old, Kind::Find, Kind::New],
            _ => {}
        }
        let last = self.order.last().map(|(_, kind)| *kind);
        let mixed = || self.order.iter().filter(|(id, _)| !self.aside.contains(id));
        let had = |kind: Kind| {
            mixed()
                .filter(|(_, k)| *k == kind || (kind == Kind::Old && *k == Kind::Favourite))
                .count() as f64
        };
        let picks = mixed().count() as f64 + 1.0;
        let behind = |kind: Kind| self.mix.share(kind) / Mix::OF * picks - had(kind);
        let mut kinds: Vec<Kind> = [Kind::New, Kind::Old, Kind::Find, Kind::Bold]
            .into_iter()
            .filter(|kind| {
                *kind != Kind::Bold || (self.well >= WELL_BEFORE_BOLD && last != Some(Kind::Bold))
            })
            .collect();
        // (New first among equals.) Two known songs never follow each other
        // while there is a new one.
        kinds.sort_by(|a, b| behind(*b).total_cmp(&behind(*a)));
        if last.is_some_and(Kind::is_known) {
            kinds.sort_by_key(|kind| kind.is_known());
        }
        kinds
    }

    /// The next new song's place in the pool: the best of the genre whose
    /// turn it is, or, `bold`, one of any genre from further down.
    fn choose(&mut self, listening: &Listening, bold: bool) -> Option<usize> {
        let mut open: Vec<(usize, f64, Option<&str>)> = self
            .pool
            .iter()
            .enumerate()
            .filter(|(_, p)| self.open(p, listening))
            .map(|(i, p)| (i, self.score(p), p.genre.as_deref()))
            .collect();
        open.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if bold {
            let range = open.get(BOLD_FROM..open.len().min(BOLD_TO))?;
            let total: f64 = range.iter().map(|(_, s, _)| s.max(0.0).sqrt()).sum();
            let mut at = self.random.unit() * total;
            for (i, score, _) in range {
                at -= score.max(0.0).sqrt();
                if at <= 0.0 {
                    return Some(*i);
                }
            }
            return range.last().map(|(i, _, _)| *i);
        }
        let turn = self.turn(&open);
        open.iter()
            .find(|(_, _, genre)| turn.is_none_or(|bucket| self.bucket(*genre) == bucket))
            .map(|(i, _, _)| *i)
    }

    /// The next song of `kind`, and the line that says why it plays; `any`,
    /// a known one though its artist was just played.
    fn next_of(&mut self, kind: Kind, listening: &Listening, any: bool) -> Option<Back> {
        match kind {
            Kind::New if let Some((back, genre)) = self.liked_clip(listening, any) => {
                self.count_new(genre.as_deref());
                Some(back)
            }
            Kind::New | Kind::Bold => {
                let i = self.choose(listening, kind == Kind::Bold)?;
                let pick = &self.pool[i];
                let why = if kind == Kind::Bold {
                    "New: a bolder pick".to_string()
                } else if pick.like.is_empty() {
                    "New for you".to_string()
                } else {
                    format!("New: like {}", pick.like)
                };
                let (track, genre) = (pick.track.clone(), pick.genre.clone());
                self.count_new(genre.as_deref());
                Some(Back { track, why })
            }
            Kind::Favourite => self.back(&self.favourites, listening, any).cloned(),
            Kind::Find => self.back(&self.finds, listening, any).cloned(),
            Kind::Old => self.back(&self.olds, listening, any).cloned(),
        }
    }

    /// A new song picked, counted for its genre.
    fn count_new(&mut self, genre: Option<&str>) {
        let bucket = self.bucket(genre).unwrap_or_default().to_string();
        *self.picked.entry(bucket).or_insert(0) += 1;
        self.new_picked += 1;
    }

    /// The next new song whose clip was liked.
    fn liked_clip(&self, listening: &Listening, any: bool) -> Option<(Back, Option<String>)> {
        self.clips
            .iter()
            .find(|(back, _)| {
                self.back(std::slice::from_ref(back), listening, any)
                    .is_some()
            })
            .cloned()
    }

    /// `picked` plays next in the station.
    fn note(&mut self, kind: Kind, Back { track, why }: Back) -> Track {
        let id = track.video_id.clone();
        self.uses(&track);
        self.since_asked += 1;
        self.recent.push(track_keys(&track));
        if self.recent.len() > 2 * ARTIST_GAP {
            self.recent.remove(0);
        }
        self.order.push((id.clone(), kind));
        self.why.insert(id, (kind, why));
        track
    }

    /// New songs for clips, to tune Radar by ([`crate::tune`]): of the
    /// genres the listener plays as the station would pick them, and every
    /// third one from further away; each with its genre.
    pub fn clips(&mut self, listening: &Listening, count: usize) -> Vec<(Track, Option<String>)> {
        self.clips.clear();
        (0..count)
            .filter_map(|n| {
                let bold = n % 3 == 2;
                let next = bold
                    .then(|| self.next_of(Kind::Bold, listening, true))
                    .flatten()
                    .or_else(|| self.next_of(Kind::New, listening, true))?;
                let track = self.note(Kind::New, next);
                let genre = self.genre_of(&track.video_id).map(String::from);
                Some((track, genre))
            })
            .collect()
    }

    /// The next `count` songs to play (fewer when nothing is left).
    pub fn pick(&mut self, listening: &Listening, count: usize) -> Vec<Track> {
        let mut picks = Vec::new();
        for _ in 0..count {
            // An artist just played waits while anything else is left.
            let kinds = self.kinds();
            let next = [false, true].into_iter().find_map(|any| {
                kinds
                    .iter()
                    .find_map(|kind| Some((*kind, self.next_of(*kind, listening, any)?)))
            });
            let Some((kind, back)) = next else {
                break;
            };
            let track = self.note(kind, back);
            if self.only_known() {
                if kind.is_known() {
                    self.known_for -= 1;
                    self.aside.insert(track.video_id.clone());
                } else {
                    // None left that they know.
                    self.known_for = 0;
                }
            }
            picks.push(track);
        }
        picks
    }

    /// The listener said more of their songs since the station began
    /// ([`crate::tune`]): what may come back, and what is new, is looked at
    /// again. The session's own leanings stay.
    pub fn retune(&mut self, radar: &Radar, listening: &Listening, likes: &Likes, now: u64) {
        let fresh = Self::new(radar, listening, likes, now, now);
        self.favourites = fresh.favourites;
        self.finds = fresh.finds;
        self.olds = fresh.olds;
        // (What the station played or queued stays, for its genre and what
        // suggested it: it is never picked again.)
        let why = &self.why;
        self.clips
            .retain(|(back, _)| why.contains_key(&back.track.video_id));
        self.clips.extend(fresh.clips);
        let (ids, names) = (&fresh.familiar, &fresh.familiar_names);
        self.pool.retain(|pick| {
            why.contains_key(&pick.track.video_id)
                || !knows_song(&pick.track, |id| ids.contains(id), names)
        });
        self.familiar = fresh.familiar;
        self.familiar_names = fresh.familiar_names;
    }

    /// None of these is picked.
    pub fn leave_out<'a>(&mut self, tracks: impl Iterator<Item = &'a Track>) {
        tracks.for_each(|track| self.uses(track));
    }

    /// Takes up a queue the station left as YTFast was closed: its songs,
    /// each with its kind and its line, in order.
    pub fn take_up(&mut self, queued: Vec<(Track, Kind, String)>) {
        for (track, kind, why) in queued {
            let id = track.video_id.clone();
            self.uses(&track);
            self.recent.push(track_keys(&track));
            self.order.push((id.clone(), kind));
            self.why.insert(id, (kind, why));
        }
        let over = self.recent.len().saturating_sub(2 * ARTIST_GAP);
        self.recent.drain(..over);
    }

    /// Songs the station queued that were taken out of the queue before
    /// they played (to be chosen again after a reaction): they may play
    /// later, and count as never picked.
    pub fn give_back(&mut self, tracks: &[Track]) {
        for track in tracks {
            let id = &track.video_id;
            if !self.used.remove(id) {
                continue;
            }
            self.used_names.remove(&name_of(track));
            self.why.remove(id);
            let kind = self
                .order
                .iter()
                .rposition(|(picked, _)| picked == id)
                .map(|at| self.order.remove(at).1);
            if self.aside.remove(id) && self.knowing {
                self.known_for += 1;
            }
            if matches!(kind, Some(Kind::New | Kind::Bold)) {
                self.new_picked = self.new_picked.saturating_sub(1);
                let genre = self.genre_of(id);
                let bucket = self.bucket(genre).unwrap_or_default().to_string();
                if let Some(had) = self.picked.get_mut(&bucket) {
                    *had = had.saturating_sub(1);
                }
            }
            let keys = track_keys(track);
            if let Some(at) = self.recent.iter().rposition(|k| *k == keys) {
                self.recent.remove(at);
            }
        }
    }

    /// The listener took `track` (a song the station played) this way:
    /// the station leans toward, or away from, its artist, its genre and
    /// the songs whose radios suggested it. For a song liked, the song
    /// whose radio to ask for now (once per song). A song the listener knew
    /// that is skipped is "not now": nothing leans away for it.
    pub fn react(&mut self, track: &Track, reaction: Reaction) -> Option<String> {
        let known = self
            .why
            .get(&track.video_id)
            .is_some_and(|(kind, _)| kind.is_known());
        match reaction {
            Reaction::Liked => self.badly = 0,
            Reaction::Finished => {
                self.well += 1;
                self.badly = 0;
            }
            Reaction::Disliked | Reaction::Skipped => {
                self.well = 0;
                if self.bad.as_ref() != Some(&track.video_id) {
                    self.badly += 1;
                    self.bad = Some(track.video_id.clone());
                }
                if known {
                    // Songs they know do not help now either.
                    self.known_for = 0;
                    self.knowing = false;
                } else if self.badly >= NOT_NOW && !self.only_known() {
                    self.badly = 0;
                    self.known_for = KNOWN_FOR;
                    self.knowing = true;
                }
            }
        }
        if known && reaction == Reaction::Skipped {
            return None;
        }
        let [artist, genre, seed] = match reaction {
            Reaction::Liked => LIKED,
            Reaction::Disliked => DISLIKED,
            Reaction::Skipped => SKIPPED,
            Reaction::Finished => FINISHED,
        };
        let lean = |map: &mut HashMap<String, f64>, key: &str, by: f64| {
            let factor = map.entry(key.to_string()).or_insert(1.0);
            *factor = (*factor * by).clamp(LEAST, MOST);
        };
        for key in track_keys(track) {
            lean(&mut self.artists, &key, artist);
        }
        if let Some(g) = self.genre_of(&track.video_id).map(String::from) {
            lean(&mut self.genres, &g, genre);
        }
        let pick = self
            .pool
            .iter()
            .find(|p| p.track.video_id == track.video_id);
        if let Some(pick) = pick {
            for s in &pick.seeds {
                lean(&mut self.seeds, s, seed);
            }
        }
        let id = &track.video_id;
        match reaction {
            Reaction::Liked => {
                // Songs its radio brings lean its way too.
                lean(&mut self.seeds, id, LIKED[2]);
                self.liked.retain(|l| l != id);
                self.liked.push(id.clone());
                if self.asked.insert(id.clone()) {
                    self.since_asked = 0;
                    return Some(id.clone());
                }
            }
            Reaction::Finished => {
                self.finished.retain(|f| f != id);
                self.finished.push(id.clone());
            }
            Reaction::Disliked | Reaction::Skipped => {}
        }
        None
    }

    /// The radio of `seed` (a song played in the station) arrived: its
    /// songs new to the listener join the pool, counted as a favourite's
    /// radio, for the genre `seed` was played for. How many joined.
    pub fn add_radio(&mut self, seed: &Track, radio: &[Track], listening: &Listening) -> usize {
        let genre = self
            .genre_of(&seed.video_id)
            .map(String::from)
            .or_else(|| listening.genre_for(seed));
        let names = listening.song_keys();
        let mut added = 0;
        for (place, track) in radio.iter().enumerate() {
            let id = &track.video_id;
            let new = !id.is_empty()
                && *id != seed.video_id
                && !knows_song(
                    track,
                    |id| self.known.contains(id) || listening.knows(id),
                    &names,
                )
                && !knows_song(track, |id| self.familiar.contains(id), &self.familiar_names);
            let wanted = track.kind == TrackKind::Song
                && track.playable
                && track.like.is_none_or(|r| r == Rating::Indifferent)
                && !listening.unwanted(track);
            if !new || !wanted {
                continue;
            }
            let gain = LIKED_WEIGHT / (1.0 + place as f64 / 10.0);
            match self.pool.iter_mut().find(|p| p.track.video_id == *id) {
                Some(pick) => {
                    pick.score += gain;
                    if !pick.seeds.contains(&seed.video_id) {
                        pick.seeds.push(seed.video_id.clone());
                    }
                }
                None => {
                    self.pool.push(Pick {
                        track: track.clone(),
                        score: gain,
                        genre: genre.clone(),
                        seeds: vec![seed.video_id.clone()],
                        like: seed.title.clone(),
                    });
                    added += 1;
                }
            }
        }
        added
    }

    /// When few new songs are left: the song whose radio would refill the
    /// station (the last liked in it, else the last heard to its end, one
    /// not asked for yet), at most once every [`ASK_EVERY`] picks.
    pub fn wants_radio(&mut self, listening: &Listening) -> Option<String> {
        if self.left(listening) >= LOW || self.since_asked < ASK_EVERY {
            return None;
        }
        let next = self
            .liked
            .iter()
            .rev()
            .chain(self.finished.iter().rev())
            .find(|id| !self.asked.contains(*id))
            .cloned()?;
        self.asked.insert(next.clone());
        self.since_asked = 0;
        Some(next)
    }
}

/// A song's name and first artist, for telling its versions
/// ([`names::song_key`]).
fn name_of(track: &Track) -> String {
    names::song_key(&track.title, &track.artists)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radar::Ending;
    use crate::read::TrackKind;

    const NOW: u64 = 1_792_497_600;

    fn song(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: id.to_uppercase(),
            artists: artist.to_string(),
            artist_id: Some(format!("UC{artist}")),
            kind: TrackKind::Song,
            playable: true,
            ..Track::default()
        }
    }

    fn pick(id: &str, artist: &str, score: f64, genre: &str, seed: &str) -> Pick {
        Pick {
            track: song(id, artist),
            score,
            genre: (!genre.is_empty()).then(|| genre.to_string()),
            seeds: vec![seed.to_string()],
            like: seed.to_uppercase(),
        }
    }

    fn radar(pool: Vec<Pick>) -> Radar {
        Radar {
            pool,
            ..Radar::default()
        }
    }

    fn ids(tracks: &[Track]) -> Vec<&str> {
        tracks.iter().map(|t| t.video_id.as_str()).collect()
    }

    /// A listener who played `jpop` J-Pop songs and `rock` Rock songs this
    /// week.
    fn listener(jpop: usize, rock: usize) -> Listening {
        let mut listening = Listening::default();
        for (n, genre) in std::iter::repeat_n("J-Pop", jpop)
            .chain(std::iter::repeat_n("Rock", rock))
            .enumerate()
        {
            let track = song(&format!("mine{n}"), &format!("Fav{n}"));
            listening.played(&track, 200.0, 200.0, Ending::Finished, NOW - 3600);
            listening.set_genre(&track.video_id, Some(genre.to_string()));
        }
        listening
    }

    #[test]
    fn picks_new_songs_best_first_never_twice() {
        let mut listening = Listening::default();
        listening.played(&song("heard", "H"), 200.0, 200.0, Ending::Finished, NOW);
        let mut gone = pick("gone", "G", 9.0, "", "s");
        gone.track.playable = false;
        let mut station = Station::new(
            &Radar {
                known: vec!["history".into()],
                ..radar(vec![
                    pick("a", "A", 3.0, "", "s"),
                    pick("heard", "H", 8.0, "", "s"),
                    pick("history", "Y", 7.0, "", "s"),
                    gone,
                    pick("b", "B", 2.0, "", "s"),
                    pick("c", "C", 1.0, "", "s"),
                ])
            },
            &listening,
            &Likes::default(),
            NOW,
            1,
        );
        assert_eq!(ids(&station.pick(&listening, 2)), ["a", "b"]);
        assert_eq!(ids(&station.pick(&listening, 5)), ["c"]);
        assert!(station.pick(&listening, 1).is_empty());
        assert!(station.owns("a") && !station.owns("elsewhere"));
    }

    #[test]
    fn an_artist_waits_a_few_songs() {
        let listening = Listening::default();
        let mut station = Station::new(
            &radar(vec![
                pick("x1", "X", 10.0, "", "s"),
                pick("x2", "X", 9.0, "", "s"),
                pick("y1", "Y", 3.0, "", "s"),
                pick("z1", "Z", 2.0, "", "s"),
            ]),
            &listening,
            &Likes::default(),
            NOW,
            1,
        );
        assert_eq!(ids(&station.pick(&listening, 3)), ["x1", "y1", "z1"]);
    }

    #[test]
    fn the_genres_are_mixed_as_the_listener_plays_them() {
        // Three J-Pop plays to one Rock: eased, about 63% and 37%.
        let listening = listener(9, 3);
        let mut pool = Vec::new();
        for n in 0..40 {
            // Rock songs score higher: the mix, not the score, decides.
            pool.push(pick(&format!("j{n}"), &format!("J{n}"), 1.0, "J-Pop", "s"));
            pool.push(pick(&format!("r{n}"), &format!("R{n}"), 2.0, "Rock", "s"));
        }
        let mut station = Station::new(&radar(pool), &listening, &Likes::default(), NOW, 7);
        let picks = station.pick(&listening, 20);
        let jpop = picks.iter().filter(|t| t.video_id.starts_with('j')).count();
        assert!(
            (10..=15).contains(&jpop),
            "{jpop} of 20 J-Pop: {:?}",
            ids(&picks)
        );
    }

    #[test]
    fn a_like_leans_toward_a_dislike_away() {
        let listening = Listening::default();
        let pool = vec![
            pick("a1", "A", 5.0, "J-Pop", "sa"),
            pick("b1", "B", 4.0, "Rock", "sb"),
            pick("a2", "A", 3.0, "J-Pop", "sa"),
            pick("b2", "B", 2.9, "Rock", "sb"),
            pick("c1", "C", 2.8, "Rock", "sc"),
            pick("d1", "D", 2.7, "J-Pop", "sa"),
        ];
        let mut liked = Station::new(&radar(pool.clone()), &listening, &Likes::default(), NOW, 1);
        let first = liked.pick(&listening, 1);
        assert_eq!(ids(&first), ["a1"]);
        // Liked: its radio is asked for, once; songs like it come first.
        assert_eq!(
            liked.react(&first[0], Reaction::Liked).as_deref(),
            Some("a1")
        );
        assert_eq!(liked.react(&first[0], Reaction::Liked), None);
        assert_eq!(
            ids(&liked.pick(&listening, 1)),
            ["d1"],
            "same genre and seed"
        );
        // Disliked: its artist, genre and seed are left behind.
        let mut disliked = Station::new(&radar(pool), &listening, &Likes::default(), NOW, 1);
        let first = disliked.pick(&listening, 1);
        assert_eq!(disliked.react(&first[0], Reaction::Disliked), None);
        let next = disliked.pick(&listening, 3);
        assert_eq!(ids(&next), ["b1", "c1", "d1"]);
        // Its artist's other song never comes; even liked first, then
        // disliked, an artist is left out.
        assert_eq!(ids(&disliked.pick(&listening, 10)), ["b2"]);
        let mut both = Station::new(
            &radar(vec![
                pick("x1", "X", 5.0, "", "s"),
                pick("y1", "Y", 1.0, "", "s"),
                pick("x2", "X", 4.0, "", "s"),
            ]),
            &listening,
            &Likes::default(),
            NOW,
            1,
        );
        let first = both.pick(&listening, 1);
        both.react(&first[0], Reaction::Liked);
        both.react(&first[0], Reaction::Disliked);
        assert_eq!(ids(&both.pick(&listening, 5)), ["y1"]);
        // A few early skips do the same.
        let mut skipped = Station::new(
            &radar(vec![
                pick("z1", "Z", 5.0, "", "s"),
                pick("z2", "Z", 4.0, "", "s"),
                pick("w1", "W", 1.0, "", "s"),
            ]),
            &listening,
            &Likes::default(),
            NOW,
            1,
        );
        let z1 = skipped.pick(&listening, 1);
        for _ in 0..3 {
            skipped.react(&z1[0], Reaction::Skipped);
        }
        assert_eq!(ids(&skipped.pick(&listening, 5)), ["w1"]);
    }

    #[test]
    fn a_liked_songs_radio_joins_the_pool_and_comes_next() {
        let listening = Listening::default();
        let mut station = Station::new(
            &radar(vec![
                pick("a1", "A", 1.0, "J-Pop", "sa"),
                pick("b1", "B", 0.5, "Rock", "sb"),
            ]),
            &listening,
            &Likes::default(),
            NOW,
            1,
        );
        let first = station.pick(&listening, 1);
        station.react(&first[0], Reaction::Liked);
        let radio = vec![song("a1", "A"), song("new1", "N"), song("b1", "B")];
        assert_eq!(station.add_radio(&first[0], &radio, &listening), 1);
        assert_eq!(ids(&station.pick(&listening, 2)), ["new1", "b1"]);
    }

    #[test]
    fn songs_given_back_may_play_later() {
        let listening = Listening::default();
        let mut station = Station::new(
            &radar(vec![
                pick("a", "A", 3.0, "", "s"),
                pick("b", "B", 2.0, "", "s"),
            ]),
            &listening,
            &Likes::default(),
            NOW,
            1,
        );
        let queued = station.pick(&listening, 2);
        station.give_back(&queued[1..]);
        assert_eq!(ids(&station.pick(&listening, 2)), ["b"]);
        assert_eq!(ids(&queued), ["a", "b"]);
    }

    /// Thirty new songs, best first, each of its own artist.
    fn new_songs() -> Radar {
        radar(
            (0..30)
                .map(|n| {
                    let score = 100.0 - f64::from(n);
                    pick(&format!("s{n:02}"), &format!("A{n}"), score, "", "s")
                })
                .collect(),
        )
    }

    #[test]
    fn a_bold_pick_comes_after_two_songs_that_went_well() {
        let listening = Listening::default();
        let kinds = |station: &Station| -> Vec<Kind> {
            station.order.iter().map(|(_, kind)| *kind).collect()
        };
        let mut station = Station::new(&new_songs(), &listening, &Likes::default(), NOW, 3);
        // Nothing heard yet, or skipped: none.
        let picks = station.pick(&listening, 12);
        assert!(!kinds(&station).contains(&Kind::Bold));
        station.react(&picks[0], Reaction::Finished);
        station.react(&picks[1], Reaction::Skipped);
        station.pick(&listening, 1);
        assert!(!kinds(&station).contains(&Kind::Bold));
        station.react(&picks[2], Reaction::Finished);
        station.react(&picks[3], Reaction::Finished);
        let bold = station.pick(&listening, 1);
        assert_eq!(station.order.last().unwrap().1, Kind::Bold);
        // Not the next best: from further down.
        let place: usize = bold[0].video_id[1..].parse().unwrap();
        assert!(place >= 13 + BOLD_FROM, "{place}");
        assert_eq!(
            station.why(&bold[0].video_id),
            Some((Kind::Bold, "New: a bolder pick"))
        );
        // Never two in a row.
        station.pick(&listening, 1);
        assert_ne!(station.order.last().unwrap().1, Kind::Bold);
    }

    /// My Supermix's songs, liked long ago.
    fn with_old(mut radar: Radar, count: usize) -> Radar {
        radar.old = (0..count)
            .map(|n| Track {
                like: Some(Rating::Like),
                ..song(&format!("old{n}"), &format!("O{n}"))
            })
            .collect();
        radar
    }

    #[test]
    fn a_session_begins_with_a_favourite_a_new_song_and_an_old_love() {
        let mut listening = Listening::default();
        let favourite = Track {
            thumbnail: Some(crate::read::Thumb {
                url: "https://x/".into(),
                width: 1,
                height: 1,
            }),
            ..song("fav", "F")
        };
        for day in 2..6 {
            let at = NOW - day * 86_400;
            listening.played(&favourite, 200.0, 200.0, Ending::Finished, at);
        }
        let radar = with_old(new_songs(), 20);
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 1);
        let picks = station.pick(&listening, 21);
        assert_eq!(picks[0].video_id, "fav");
        assert_eq!(
            station.why("fav"),
            Some((Kind::Favourite, "One you play a lot"))
        );
        assert_eq!(
            station.why(&picks[1].video_id),
            Some((Kind::New, "New: like S"))
        );
        assert_eq!(
            station.why(&picks[2].video_id),
            Some((Kind::Old, "One of your older likes"))
        );
        let kinds: Vec<Kind> = station.order.iter().map(|(_, kind)| *kind).collect();
        assert!(
            !kinds
                .windows(2)
                .any(|pair| pair[0].is_known() && pair[1].is_known()),
            "never two known songs in a row: {kinds:?}"
        );
        let known = kinds.iter().filter(|kind| kind.is_known()).count();
        // A quarter, and more as there are no finds yet.
        assert!((5..=8).contains(&known), "{known} of 21");
        // Another session has others.
        let mut other = Station::new(&radar, &listening, &Likes::default(), NOW, 2);
        assert_ne!(ids(&other.pick(&listening, 21)), ids(&picks));
    }

    #[test]
    fn without_new_songs_the_known_ones_play_on() {
        let listening = Listening::default();
        let radar = with_old(radar(Vec::new()), 4);
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 1);
        assert_eq!(station.pick(&listening, 9).len(), 4);
    }

    #[test]
    fn a_skip_of_an_old_song_turns_nothing_away() {
        let listening = Listening::default();
        let mut radar = with_old(new_songs(), 1);
        radar.pool.push(pick("same", "O0", 500.0, "", "s"));
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 1);
        let old = station.pick(&listening, 1);
        assert_eq!(old[0].video_id, "old0");
        for _ in 0..4 {
            station.react(&old[0], Reaction::Skipped);
        }
        assert_eq!(station.leaning(&track_keys(&old[0])), 1.0);
        // Disliked, its artist goes, as any.
        station.react(&old[0], Reaction::Disliked);
        assert!(station.leaning(&track_keys(&old[0])) < SHUT_OUT);
    }

    /// Another version of a song liked long ago is not new, from the pool or
    /// a radio.
    #[test]
    fn versions_of_songs_liked_long_ago_are_not_new() {
        let listening = Listening::default();
        let mut likes = Likes::default();
        likes.read(&[song("single", "X")]);
        let version = |id: &str| Track {
            title: "Single (Album Version)".into(),
            ..song(id, "X")
        };
        let mut radar = radar(vec![
            pick("a", "A", 5.0, "", "s"),
            pick("v", "X", 9.0, "", "s"),
        ]);
        radar.pool[1].track = version("v");
        let mut station = Station::new(&radar, &listening, &likes, NOW, 1);
        let first = station.pick(&listening, 5);
        assert_eq!(ids(&first), ["a"]);
        assert_eq!(station.add_radio(&first[0], &[version("w")], &listening), 0);
        // Nor of one played in this session: only one of the two.
        let twice = |id: &str| Pick {
            track: Track {
                title: "Twice".into(),
                ..song(id, "Y")
            },
            ..pick(id, "Y", 1.0, "", "s")
        };
        let radar = Radar {
            pool: vec![twice("y1"), twice("y2")],
            ..Radar::default()
        };
        let mut station = Station::new(&radar, &listening, &likes, NOW, 1);
        assert_eq!(station.pick(&listening, 5).len(), 1);
    }

    /// The only find is by the artist just played: something else first.
    #[test]
    fn a_find_waits_for_its_artist_too() {
        let mut listening = Listening::default();
        for n in 0..3 {
            let find = song(&format!("f{n}"), "X");
            let at = NOW - 6 * 86_400;
            listening.played_by_radar(&find, Kind::New, 200., 200., Ending::Finished, at);
            listening.rated(&find, Rating::Like, at);
        }
        let mut station = Station::new(&new_songs(), &listening, &Likes::default(), NOW, 1);
        let picks = station.pick(&listening, 20);
        let places: Vec<usize> = (0..20)
            .filter(|n| picks[*n].video_id.starts_with('f'))
            .collect();
        assert!(places.len() >= 2 && places.windows(2).all(|w| w[1] - w[0] > ARTIST_GAP));
    }

    #[test]
    fn a_station_goes_on_from_where_it_was_left() {
        let listening = Listening::default();
        let radar = with_old(new_songs(), 10);
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 1);
        let queued = station.pick(&listening, 4);
        let left = queued.iter().map(|t| {
            let (kind, why) = station.why(&t.video_id).unwrap();
            (t.clone(), kind, why.to_string())
        });
        let mut next = Station::new(&radar, &listening, &Likes::default(), NOW, 2);
        next.take_up(left.collect());
        assert_eq!(next.order, station.order);
        assert_eq!(
            next.why(&queued[1].video_id),
            station.why(&queued[1].video_id)
        );
        let more = next.pick(&listening, 6);
        assert!(
            more.iter()
                .all(|t| !ids(&queued).contains(&t.video_id.as_str()))
        );
    }

    #[test]
    fn songs_given_back_keep_their_kinds_shares() {
        let listening = Listening::default();
        let radar = with_old(new_songs(), 10);
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 1);
        let first = station.pick(&listening, 4);
        station.give_back(&first[1..]);
        assert_eq!(station.order.len(), 1);
        assert!(station.why(&first[2].video_id).is_none() && !station.owns(&first[2].video_id));
        assert_eq!(ids(&station.pick(&listening, 3)), ids(&first[1..]));
    }

    #[test]
    fn a_station_running_low_asks_for_a_liked_songs_radio() {
        let listening = Listening::default();
        let pool: Vec<Pick> = (0..10)
            .map(|n| pick(&format!("s{n}"), &format!("A{n}"), 10.0 - n as f64, "", "s"))
            .collect();
        let mut station = Station::new(&radar(pool), &listening, &Likes::default(), NOW, 1);
        let first = station.pick(&listening, 1);
        // Nothing liked or finished yet: nothing to ask.
        assert_eq!(station.wants_radio(&listening), None);
        station.react(&first[0], Reaction::Finished);
        assert_eq!(station.wants_radio(&listening).as_deref(), Some("s0"));
        // Not again, and not before a few more songs.
        let next = station.pick(&listening, 1);
        station.react(&next[0], Reaction::Finished);
        assert_eq!(station.wants_radio(&listening), None);
        station.pick(&listening, 2);
        assert_eq!(station.wants_radio(&listening).as_deref(), Some("s1"));
    }

    /// A listener with a few favourites, and Radar's new and old songs.
    fn with_favourites() -> (Listening, Radar) {
        let mut listening = Listening::default();
        for n in 0..6 {
            let track = Track {
                thumbnail: Some(crate::read::Thumb {
                    url: "https://x/".into(),
                    width: 1,
                    height: 1,
                }),
                ..song(&format!("fav{n}"), &format!("F{n}"))
            };
            for day in 2..6 {
                let at = NOW - day * 86_400;
                listening.played(&track, 200.0, 200.0, Ending::Finished, at);
            }
        }
        (listening, with_old(new_songs(), 20))
    }

    fn known(station: &Station, tracks: &[Track]) -> Vec<bool> {
        let kind = |t: &Track| station.why(&t.video_id).unwrap().0;
        tracks.iter().map(|t| kind(t).is_known()).collect()
    }

    #[test]
    fn two_new_songs_skipped_in_a_row_bring_known_ones_for_a_while() {
        let (listening, radar) = with_favourites();
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 5);
        let new = |station: &mut Station| loop {
            let next = station.pick(&listening, 1).remove(0);
            if !station.why(&next.video_id).unwrap().0.is_known() {
                break next;
            }
        };
        let first = new(&mut station);
        station.react(&first, Reaction::Skipped);
        assert!(!station.only_known());
        // One heard to its end between two skips: only a bad song.
        station.react(&first, Reaction::Finished);
        let second = new(&mut station);
        station.react(&second, Reaction::Skipped);
        assert!(!station.only_known());
        let third = new(&mut station);
        station.react(&third, Reaction::Skipped);
        assert!(station.only_known());
        let picks = station.pick(&listening, 5);
        assert_eq!(known(&station, &picks)[..3], [true, true, true]);
        assert!(!known(&station, &picks)[3], "then new ones again");
        assert!(picks[0].video_id.starts_with("fav"));
        // Those count for nothing in the mix: no flood of new ones after.
        let later = station.pick(&listening, 12);
        let old = known(&station, &later).iter().filter(|k| **k).count();
        assert!((3..=6).contains(&old), "{old} of 12");
    }

    #[test]
    fn a_known_song_skipped_too_ends_the_known_ones() {
        let (listening, radar) = with_favourites();
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 5);
        let picks = station.pick(&listening, 8);
        let new: Vec<&Track> = picks
            .iter()
            .filter(|t| !station.why(&t.video_id).unwrap().0.is_known())
            .collect();
        station.react(new[0], Reaction::Skipped);
        station.react(new[1], Reaction::Disliked);
        let queued = station.pick(&listening, 3);
        assert_eq!(known(&station, &queued), [true; 3]);
        // A like of one: chosen again, they are still known ones.
        station.react(&queued[0], Reaction::Liked);
        station.give_back(&queued[1..]);
        let again = station.pick(&listening, 2);
        assert_eq!(known(&station, &again), [true; 2]);
        station.react(&again[0], Reaction::Skipped);
        station.give_back(&again[1..]);
        assert!(!station.only_known());
        let next = station.pick(&listening, 1);
        assert_eq!(known(&station, &next), [false]);
    }

    #[test]
    fn a_new_session_leans_as_the_last_one_ended() {
        let mut listening = Listening::default();
        let liked = song("liked", "X");
        listening.played_by_radar(&liked, Kind::New, 200., 200., Ending::Finished, NOW);
        listening.rated(&liked, Rating::Like, NOW);
        let radar = radar(vec![
            pick("y1", "Y", 1.2, "", "s"),
            pick("x1", "X", 1.0, "", "s"),
        ]);
        let first = |now: u64| {
            let mut station = Station::new(&radar, &listening, &Likes::default(), now, 1);
            ids(&station.pick(&listening, 1))[0].to_string()
        };
        assert_eq!(first(NOW + 86_400), "x1");
        assert_eq!(first(NOW + 80 * 86_400), "y1", "it fades");
    }

    #[test]
    fn a_song_disliked_and_then_skipped_is_one() {
        let (listening, radar) = with_favourites();
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 5);
        let picks = station.pick(&listening, 2);
        station.react(&picks[1], Reaction::Disliked);
        station.react(&picks[1], Reaction::Skipped);
        assert!(!station.only_known());
    }

    #[test]
    fn with_no_song_they_know_new_ones_go_on() {
        let listening = Listening::default();
        let mut station = Station::new(&new_songs(), &listening, &Likes::default(), NOW, 5);
        let picks = station.pick(&listening, 2);
        station.react(&picks[0], Reaction::Skipped);
        station.react(&picks[1], Reaction::Skipped);
        assert_eq!(station.pick(&listening, 3).len(), 3);
        assert!(!station.only_known() && station.aside.is_empty());
    }

    /// Radar tuned while its station plays: the answers count at once.
    #[test]
    fn a_station_retuned_follows_what_was_said() {
        use crate::tune::Said;
        let mut listening = Listening::default();
        let radar = with_old(new_songs(), 3);
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 5);
        station.pick(&listening, 3);
        let queued = station.pick(&listening, 2);
        let clips = {
            let mut other = Station::new(&radar, &listening, &Likes::default(), NOW, 5);
            other.leave_out(queued.iter());
            other.clips(&listening, 3)
        };
        assert!(clips.iter().all(|(t, _)| !queued.contains(t)));
        for (n, said) in [Said::Less, Said::More, Said::Heard].iter().enumerate() {
            listening.said(&clips[n].0, *said, None, NOW);
        }
        for old in &radar.old {
            listening.said(old, Said::Gone, None, NOW);
        }
        station.give_back(&queued);
        station.retune(&radar, &listening, &Likes::default(), NOW);
        let next = station.pick(&listening, 40);
        let next = ids(&next);
        assert_eq!(next[0], clips[1].0.video_id);
        for gone in [&clips[0].0, &clips[2].0] {
            assert!(!next.contains(&gone.video_id.as_str()));
        }
        assert!(!next.iter().any(|id| id.starts_with("old")));
        // One played and liked meanwhile still says its genre for its radio.
        let listening = Listening::default();
        let radar = Radar {
            pool: vec![pick("a", "A", 1.0, "Rock", "s")],
            ..Radar::default()
        };
        let mut station = Station::new(&radar, &listening, &Likes::default(), NOW, 5);
        let played = station.pick(&listening, 1);
        let mut likes = Likes::default();
        likes.read(&played);
        station.retune(&radar, &listening, &likes, NOW);
        assert_eq!(station.genre_of("a"), Some("Rock"));
        assert!(!ids(&station.pick(&listening, 9)).contains(&"a"));
    }

    #[test]
    fn clips_are_new_songs_of_the_listeners_genres() {
        let listening = listener(6, 6);
        let mut pool = Vec::new();
        for n in 0..20 {
            pool.push(pick(&format!("j{n}"), &format!("J{n}"), 2.0, "J-Pop", "s"));
            pool.push(pick(&format!("r{n}"), &format!("R{n}"), 1.0, "Rock", "s"));
        }
        let mut station = Station::new(&radar(pool), &listening, &Likes::default(), NOW, 7);
        let clips = station.clips(&listening, 6);
        assert_eq!(clips.len(), 6);
        let distinct: HashSet<&str> = clips.iter().map(|(t, _)| t.video_id.as_str()).collect();
        assert_eq!(distinct.len(), 6);
        let rock = clips
            .iter()
            .filter(|(_, genre)| genre.as_deref() == Some("Rock"))
            .count();
        assert!((1..=5).contains(&rock), "{rock}");
    }
}
