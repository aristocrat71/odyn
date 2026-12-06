//! What Odyn does with recorded sound: one channel at 16 kHz for the speech model,
//! kept in memory. The microphone itself is opened in the app, not here.

pub mod resample;
pub mod split;
pub mod wav;

use std::time::Duration;

/// The sample rate that the speech models take.
pub const SPEECH_RATE: u32 = 16_000;
/// A key held for less than this is a tap, and makes no recording.
pub const SHORTEST_HOLD: Duration = Duration::from_millis(300);
/// A recording stops taking sound after this long, so a stuck key cannot fill the memory.
pub const LONGEST: Duration = Duration::from_secs(60);

/// True when the key was held too short to have said something.
pub fn is_tap(held: Duration) -> bool {
    held < SHORTEST_HOLD
}

/// The sound of one recording, at the microphone's own rate, with its channels mixed to one.
#[derive(Debug, Clone)]
pub struct Take {
    rate: u32,
    channels: usize,
    mono: Vec<f32>,
    limit: usize,
}

impl Take {
    pub fn new(rate: u32, channels: u16) -> Self {
        Self {
            rate,
            channels: usize::from(channels.max(1)),
            mono: Vec::new(),
            limit: (u64::from(rate) * LONGEST.as_secs()) as usize,
        }
    }

    /// Adds sound as the microphone gives it: sample by sample, the channels in turn, from -1 to 1.
    pub fn push(&mut self, samples: impl IntoIterator<Item = f32>) {
        let mut samples = samples.into_iter();
        while self.mono.len() < self.limit {
            let Some(first) = samples.next() else { return };
            let rest: f32 = samples.by_ref().take(self.channels - 1).sum();
            self.mono.push((first + rest) / self.channels as f32);
        }
    }

    pub fn seconds(&self) -> f64 {
        self.mono.len() as f64 / f64::from(self.rate.max(1))
    }

    /// True when no sample would differ from 0 in the file. A refused microphone gives this.
    pub fn is_silent(&self) -> bool {
        self.mono.iter().all(|sample| pcm(*sample) == 0)
    }

    /// The recording for the speech model: one channel at 16 kHz, samples from -1 to 1.
    pub fn samples(&self) -> Vec<f32> {
        let resampled = resample::resample(&self.mono, self.rate, SPEECH_RATE);
        resampled.into_iter().map(|s| s.clamp(-1.0, 1.0)).collect()
    }

    /// The same recording as 16-bit samples, for a WAV file.
    pub fn speech(&self) -> Vec<i16> {
        self.samples().into_iter().map(pcm).collect()
    }
}

/// A sample from -1 to 1 as 16 bits. Louder sound is cut off at the ends.
fn pcm(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}
