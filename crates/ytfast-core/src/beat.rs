//! How loud the song is, moment by moment, and its bass apart: for the light
//! that moves with the music (the lyrics stage). Measured as the samples are
//! given to the device, before the volume, and read for the moment heard.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Measures in a second, and how many are kept: more than a device holds.
pub const RATE: u32 = 100;
const KEPT: usize = 256;
/// Read together: one alone is shorter than a deep note's wave, and trembles.
const TOGETHER: u64 = 4;
/// The bass is what lies under about this many Hz.
const BASS_HZ: f32 = 140.0;

/// The last measures, written by the device's thread and read by the
/// window's; neither ever waits.
#[derive(Debug)]
pub struct Meter {
    measures: [AtomicU32; KEPT],
    written: AtomicU64,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            measures: [const { AtomicU32::new(0) }; KEPT],
            written: AtomicU64::new(0),
        }
    }
}

/// How strong the sound is, 0 to 1 of the loudest there can be.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    pub bass: f32,
    pub all: f32,
}

impl Meter {
    fn write(&self, level: Level) {
        let share = |x: f32| (x.clamp(0.0, 1.0) * 65_535.0) as u32;
        let at = self.written.load(Ordering::Relaxed);
        let both = share(level.bass) << 16 | share(level.all);
        self.measures[at as usize % KEPT].store(both, Ordering::Relaxed);
        self.written.store(at + 1, Ordering::Release);
    }

    /// The sound `seconds` into what was given; `None` once it is gone, or
    /// before it is there.
    pub fn at(&self, seconds: f64) -> Option<Level> {
        let hop = (seconds.max(0.0) * f64::from(RATE)) as u64;
        let written = self.written.load(Ordering::Acquire);
        if hop >= written || written - hop + TOGETHER > KEPT as u64 {
            return None;
        }
        let mut sum = (0.0, 0.0);
        for back in 0..TOGETHER {
            let hop = hop.saturating_sub(back) as usize;
            let both = self.measures[hop % KEPT].load(Ordering::Relaxed);
            let square = |x: u32| (x as f32 / 65_535.0).powi(2) / TOGETHER as f32;
            sum.0 += square(both >> 16);
            sum.1 += square(both & 0xffff);
        }
        Some(Level {
            bass: sum.0.sqrt(),
            all: sum.1.sqrt(),
        })
    }
}

/// The device's side: every sample passes through it.
pub struct Measure {
    meter: Arc<Meter>,
    /// Samples in a measure (all channels), and taken of this one.
    of: u32,
    taken: u32,
    /// How far the bass follows each sample.
    follow: f32,
    low: f32,
    bass: f32,
    all: f32,
}

impl Measure {
    pub fn new(meter: Arc<Meter>, rate: u32, channels: u16) -> Self {
        let samples = (rate * u32::from(channels.max(1))).max(RATE);
        let turn = std::f32::consts::TAU * BASS_HZ;
        Self {
            meter,
            of: samples / RATE,
            taken: 0,
            follow: turn / (turn + samples as f32),
            low: 0.0,
            bass: 0.0,
            all: 0.0,
        }
    }

    #[inline]
    pub fn take(&mut self, sample: f32) {
        self.low += (sample - self.low) * self.follow;
        self.bass += self.low * self.low;
        self.all += sample * sample;
        self.taken += 1;
        if self.taken == self.of {
            let root = |sum: f32| (sum / self.of as f32).sqrt();
            self.meter.write(Level {
                bass: root(self.bass),
                all: root(self.all),
            });
            (self.taken, self.bass, self.all) = (0, 0.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bass_is_told_from_the_rest_at_its_moment() {
        let meter = Arc::new(Meter::default());
        let mut measure = Measure::new(Arc::clone(&meter), 48_000, 2);
        // A second of a low tone, then half a second of a high one.
        for frame in 0..72_000 {
            let hz = if frame < 48_000 { 60.0 } else { 4000.0 };
            let turn = frame as f32 / 48_000.0 * hz * std::f32::consts::TAU;
            for _ in 0..2 {
                measure.take(turn.sin() * 0.5);
            }
        }
        let low = meter.at(0.9).unwrap();
        let high = meter.at(1.3).unwrap();
        assert!((low.all - 0.354).abs() < 0.02 && (high.all - 0.354).abs() < 0.02);
        assert!(low.bass > 0.28 && high.bass < 0.03, "{low:?} {high:?}");
        assert!(meter.at(1.6).is_none(), "not given yet");
        for _ in 0..48_000 * 4 {
            measure.take(0.0);
        }
        assert!(meter.at(0.5).is_none(), "gone");
    }
}
