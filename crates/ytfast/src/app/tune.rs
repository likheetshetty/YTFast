//! "Tune Radar" (Radar's page): a few old songs, then a few new ones, a clip
//! of each, and what the listener says of it
//! ([`ytfast_core::tune`]). The clips play in a queue of their own; what
//! played before is put aside, and goes on from where it was as the window
//! closes, however it does.

use std::cell::RefCell;
use std::collections::HashMap;

use ytfast_core::radar;
use ytfast_core::read::{Thumb, Track};
use ytfast_core::station::Station;
use ytfast_core::tune::{Said, clip_from};

use super::{Action, App, Command, Dialog, Event, LeftOff, PlayState, Playback};
use crate::queue::Queue;

/// The old songs asked about, and the new ones.
const OLD: usize = 6;
const NEW: usize = 6;
/// What it says with nothing to ask about.
const NOTHING: &str = "Radar needs to know you a little better first. Play a few songs.";

/// One song asked about, as a clip of it plays.
pub struct Asked {
    pub track: Track,
    /// A new song; else one of the listener's old ones.
    pub new: bool,
    genre: Option<String>,
}

/// The window's songs, and where it is among them.
pub struct Tune {
    pub songs: Vec<Asked>,
    pub at: usize,
    /// What was said of each song before that one (`None`: nothing).
    pub said: Vec<Option<Said>>,
    aside: Option<Aside>,
    /// The covers shrunk to a few pixels, behind the ones in front
    /// ([`App::tune_glow`]).
    glows: RefCell<HashMap<String, egui::TextureHandle>>,
}

/// How the clip of the song asked about does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    /// It is found, or downloads: a song begun partway sounds once all of it
    /// has arrived.
    Coming,
    Sounds,
    Paused,
    Failed,
}

/// What played before the clips.
struct Aside {
    queue: Queue,
    /// The clips' own queue ([`Queue::generation`]).
    clips: u64,
    left: Option<LeftOff>,
    /// It was playing, not paused; or it had ended and waited for more
    /// songs; and it was in the video mode.
    playing: bool,
    waiting: bool,
    video_mode: bool,
}

impl Tune {
    /// The song asked about now; `None` when all were.
    pub fn now(&self) -> Option<&Asked> {
        self.songs.get(self.at)
    }

    /// How many were answered with `said`.
    pub fn count(&self, said: Said) -> usize {
        self.said.iter().filter(|s| **s == Some(said)).count()
    }

    /// This opening of the window: another each time.
    pub fn opening(&self) -> u64 {
        self.aside.as_ref().map_or(0, |aside| aside.clips)
    }

    /// While the clips play: what to save of the queue they stand in for
    /// ([`App::left_off`]).
    pub(super) fn left_off(&self) -> Option<Option<LeftOff>> {
        self.aside.as_ref().map(|aside| aside.left.clone())
    }
}

impl App {
    /// Whether there is a Radar to tune.
    pub fn can_tune(&self) -> bool {
        self.radar.is_some()
    }

    pub(super) fn open_tune(&mut self) {
        let Some(made) = self.radar.as_ref().filter(|_| self.tune.is_none()) else {
            return;
        };
        let (now, likes) = (radar::now(), &self.liked_music);
        // Not of the songs playing and to come: each was chosen already.
        let queue = self.queue.entries();
        let queued = || queue.iter().map(|entry| &entry.track);
        let mut old = self
            .listening
            .old_to_ask(made, likes, now, now, OLD + queue.len());
        old.retain(|track| !queued().any(|other| other.same_song(track)));
        old.truncate(OLD);
        let mut station = Station::new(made, &self.listening, likes, now, now);
        station.leave_out(queued());
        let new = station.clips(&self.listening, NEW);
        let songs: Vec<Asked> = old
            .into_iter()
            .map(|track| Asked {
                track,
                new: false,
                genre: None,
            })
            .chain(new.into_iter().map(|(track, genre)| Asked {
                track,
                new: true,
                genre,
            }))
            .collect();
        if songs.is_empty() {
            self.notify(NOTHING);
            return;
        }
        for asked in &songs {
            self.script_fonts.want_for(&asked.track.title);
            self.script_fonts.want_for(&asked.track.artists);
        }
        self.tune = Some(Tune {
            songs,
            at: 0,
            said: Vec::new(),
            aside: None,
            glows: RefCell::default(),
        });
        self.apply(Action::OpenDialog(Dialog::Tune));
        self.play_clip();
    }

    /// The listener said this of the song shown (`None`: nothing; a clip
    /// that played is noted as it stops, [`Listening::clip_heard`]); the
    /// next one shows.
    ///
    /// [`Listening::clip_heard`]: ytfast_core::radar::Listening::clip_heard
    pub(super) fn tune_say(&mut self, said: Option<Said>) {
        let Some(tune) = &mut self.tune else {
            return;
        };
        let Some(asked) = tune.songs.get(tune.at) else {
            return;
        };
        tune.at += 1;
        tune.said.push(said);
        if let Some(said) = said {
            let genre = asked.genre.clone();
            let (track, now) = (asked.track.clone(), radar::now());
            self.note(|l| l.said(&track, said, genre.clone(), now));
        }
        self.play_clip();
    }

    /// Plays the clip shown, or, past the last one, nothing more.
    fn play_clip(&mut self) {
        let Some(tune) = &self.tune else {
            return;
        };
        match tune.now() {
            Some(asked) => {
                let from = clip_from(asked.track.duration_seconds);
                let entry = if tune.aside.is_none() {
                    self.put_music_aside();
                    let clips = self.tune.iter().flat_map(|tune| &tune.songs);
                    let clips = clips.map(|asked| asked.track.clone()).collect();
                    self.queue.replace(clips, 0, None)
                } else {
                    self.queue.advance()
                };
                let entry = entry.cloned();
                let clips = self.queue.generation();
                if let Some(aside) = self.tune.as_mut().and_then(|t| t.aside.as_mut()) {
                    aside.clips = clips;
                }
                if let Some(entry) = entry {
                    self.start_from(entry, from);
                }
            }
            None => self.stop_clips(),
        }
    }

    /// How the clip playing does, as it is heard: it is not said to play
    /// before it sounds.
    pub fn clip(&self) -> Clip {
        let status = &self.audio_status;
        let its_own = self.playback.entry.as_ref().map(|e| e.id) == status.entry;
        match self.playback.state {
            PlayState::Failed(_) => Clip::Failed,
            PlayState::LeftOff => Clip::Paused,
            PlayState::Preparing if self.playback.start_paused => Clip::Paused,
            PlayState::Playing if its_own && status.paused => Clip::Paused,
            PlayState::Playing if its_own && status.running => Clip::Sounds,
            _ => Clip::Coming,
        }
    }

    /// The colours of `thumb`, a few soft pixels, once it has arrived.
    pub fn tune_glow(&self, ctx: &egui::Context, thumb: Option<&Thumb>) -> Option<egui::TextureId> {
        let url = thumb?.sized(544);
        let mut glows = self.tune.as_ref()?.glows.borrow_mut();
        if let Some(glow) = glows.get(&url) {
            return Some(glow.id());
        }
        let colors = self.images.borrow_mut().summary(&url, &self.backend)?.tiny;
        let options = egui::TextureOptions::LINEAR;
        let glow = ctx.load_texture(format!("glow {url}"), colors, options);
        let id = glow.id();
        glows.insert(url, glow);
        Some(id)
    }

    /// The queue playing is the clips'.
    pub(super) fn clips_play(&self) -> bool {
        let aside = self.tune.as_ref().and_then(|tune| tune.aside.as_ref());
        aside.is_some_and(|aside| aside.clips == self.queue.generation())
    }

    /// The queue playing makes room for the clips.
    fn put_music_aside(&mut self) {
        let left = self.left_off();
        let playing = match self.playback.state {
            PlayState::Playing => !self.audio_status.paused,
            PlayState::Preparing => !self.playback.start_paused,
            _ => false,
        };
        let waiting = self.playback.state == PlayState::WaitingForMore;
        self.finish_report();
        // What was chosen last to play waits no more.
        self.wanted_playlist = None;
        self.station_wanted = None;
        self.radio_waits = None;
        let video_mode = std::mem::take(&mut self.video_mode);
        let queue = self.queue.put_aside();
        if let Some(tune) = &mut self.tune {
            tune.aside = Some(Aside {
                queue,
                clips: 0,
                left,
                playing,
                waiting,
                video_mode,
            });
        }
        self.playback = Playback::default();
    }

    /// The last clip stops.
    fn stop_clips(&mut self) {
        if self.playback.clip {
            self.finish_report();
            self.audio.send(Command::Stop);
            self.playback = Playback::default();
        }
    }

    /// The window is closed: what played before is back, and goes on if it
    /// was playing (with the answers in it, when it is Radar's station);
    /// with `play`, a new station then takes its place (asked first, where
    /// songs are lined up).
    pub(super) fn close_tune(&mut self, play: bool) {
        let clips = self.clips_play();
        let Some(tune) = self.tune.take() else {
            return;
        };
        if matches!(self.dialog.get_mut(), Some(Dialog::Tune)) {
            *self.dialog.get_mut() = None;
        }
        if let Some(aside) = tune.aside {
            self.stop_clips();
            // (Not over something started meanwhile.)
            if clips {
                self.queue.put_back(aside.queue);
                self.video_mode = aside.video_mode;
                let at = aside.left.map_or(0.0, |left| left.at);
                self.wait_at(self.in_its_video(at));
                if aside.playing {
                    self.toggle_pause();
                } else if aside.waiting {
                    self.playback.state = PlayState::WaitingForMore;
                    self.ask_for_more();
                }
            }
        }
        self.retune_station();
        if play {
            self.act(Action::PlayRadar);
        }
    }

    /// `at`, a moment of the queue's song, as its video's in the video mode.
    fn in_its_video(&self, at: f64) -> f64 {
        let Some(entry) = self.queue.current().filter(|_| self.video_mode) else {
            return at;
        };
        match self.video_of(&entry.track) {
            // (A video in the queue by itself has its own moments.)
            Some(Some(video)) if video != entry.track.video_id => self.moment_in(entry, at, &video),
            _ => at,
        }
    }

    /// Radar's station, when it is what plays, takes in what was said: its
    /// songs to come are chosen again.
    fn retune_station(&mut self) {
        let generation = self.queue.generation();
        let run = self.station.as_mut();
        let Some(run) = run.filter(|run| run.generation == generation) else {
            return;
        };
        if let Some(made) = &self.radar {
            let now = radar::now();
            run.station
                .retune(made, &self.listening, &self.liked_music, now);
            self.choose_again();
        }
    }

    /// Whether an answer waits until the clips are over: it is for the queue
    /// they stand in for.
    pub(super) fn waits_for_clips(&self, event: &Event) -> bool {
        self.clips_play()
            && matches!(
                event,
                Event::MoreRows { .. }
                    | Event::QueueChips { .. }
                    | Event::UpNext { .. }
                    | Event::RadioTuned { .. }
                    | Event::PlaylistQueue { .. }
                    | Event::StationRadio { .. }
            )
    }

    /// The window went another way (Escape, a click beside it, YTFast's
    /// window closed).
    pub(super) fn watch_tune(&mut self) {
        if self.tune.is_some() && !matches!(self.dialog.get_mut(), Some(Dialog::Tune)) {
            self.close_tune(false);
        }
    }
}
