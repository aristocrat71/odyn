//! Recorded sound without a microphone: the change of rate, the WAV file, and the tap rule.

use odyn_core::audio::resample::resample;
use odyn_core::audio::{self, SPEECH_RATE, Take, wav};
use std::f64::consts::TAU;
use std::time::Duration;

fn sine(hz: f64, rate: u32, seconds: f64, level: f64) -> Vec<f32> {
    let count = (f64::from(rate) * seconds) as usize;
    let at = |n: usize| (level * (TAU * hz * n as f64 / f64::from(rate)).sin()) as f32;
    (0..count).map(at).collect()
}

/// The level of the tone `hz` in the sound, 1 for a full sine. The ends are left out.
fn level_at(sound: &[f32], hz: f64, rate: u32) -> f64 {
    let middle = &sound[sound.len() / 8..sound.len() * 7 / 8];
    let turn = |n: usize| TAU * hz * n as f64 / f64::from(rate);
    let parts = middle.iter().enumerate();
    let (sin, cos) = parts.fold((0.0, 0.0), |(sin, cos), (n, sample)| {
        let sample = f64::from(*sample);
        (sin + sample * turn(n).sin(), cos + sample * turn(n).cos())
    });
    2.0 * sin.hypot(cos) / middle.len() as f64
}

fn rms(sound: &[f32]) -> f64 {
    let middle = &sound[sound.len() / 8..sound.len() * 7 / 8];
    let squares: f64 = middle.iter().map(|s| f64::from(*s).powi(2)).sum();
    (squares / middle.len() as f64).sqrt()
}

fn floats(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|s| f32::from(*s) / 32767.0).collect()
}

#[test]
fn a_tone_in_the_speech_band_keeps_its_frequency_and_level() {
    for rate in [8_000, 22_050, 44_100, 48_000, 96_000] {
        for hz in [200.0, 1_000.0, 3_000.0] {
            let out = resample(&sine(hz, rate, 1.0, 0.5), rate, SPEECH_RATE);
            assert!(
                out.len().abs_diff(16_000) <= 1,
                "{rate}: {} samples",
                out.len()
            );
            let level = level_at(&out, hz, SPEECH_RATE);
            assert!((level - 0.5).abs() < 0.005, "{hz} Hz from {rate}: {level}");
            // All of the sound is that one tone: nothing was added beside it.
            let all = rms(&out) * 2f64.sqrt();
            assert!((all - 0.5).abs() < 0.005, "{hz} Hz from {rate}: rms {all}");
        }
    }
}

#[test]
fn a_tone_near_the_top_of_the_band_still_passes() {
    for rate in [44_100, 48_000] {
        let out = resample(&sine(6_500.0, rate, 1.0, 0.5), rate, SPEECH_RATE);
        let level = level_at(&out, 6_500.0, SPEECH_RATE);
        assert!((level - 0.5).abs() < 0.01, "from {rate}: {level}");
    }
}

#[test]
fn a_tone_above_8_khz_does_not_fold_into_the_band() {
    for rate in [44_100, 48_000, 96_000] {
        for hz in [9_000.0, 10_000.0, 15_000.0, 20_000.0] {
            let out = resample(&sine(hz, rate, 1.0, 0.5), rate, SPEECH_RATE);
            // 70 dB under the tone.
            assert!(
                rms(&out) < 0.5 * 0.0003,
                "{hz} Hz from {rate}: {}",
                rms(&out)
            );
        }
    }
}

#[test]
fn the_same_rate_changes_nothing_and_silence_stays_silence() {
    let sound = sine(440.0, SPEECH_RATE, 0.1, 0.3);
    assert_eq!(resample(&sound, SPEECH_RATE, SPEECH_RATE), sound);
    assert!(resample(&[], 48_000, SPEECH_RATE).is_empty());
    assert!(
        resample(&[0.0; 4_800], 48_000, SPEECH_RATE)
            .iter()
            .all(|s| *s == 0.0)
    );
    let steady = resample(&[0.25; 4_800], 48_000, SPEECH_RATE);
    assert!((steady[800] - 0.25).abs() < 1e-6);
}

#[test]
fn a_stereo_take_at_48_khz_becomes_one_channel_at_16_khz() {
    let mut take = Take::new(48_000, 2);
    let tone = sine(1_000.0, 48_000, 1.0, 0.5);
    // The microphone gives the sound in pieces.
    let both: Vec<f32> = tone.iter().flat_map(|sample| [*sample, *sample]).collect();
    for piece in both.chunks(1_024) {
        take.push(piece.iter().copied());
    }
    assert!((take.seconds() - 1.0).abs() < 1e-9);
    let speech = take.speech();
    assert_eq!(speech.len(), 16_000);
    let level = level_at(&floats(&speech), 1_000.0, SPEECH_RATE);
    assert!((level - 0.5).abs() < 0.005, "{level}");
}

#[test]
fn channels_are_mixed_with_equal_weight() {
    let mut take = Take::new(SPEECH_RATE, 2);
    take.push([0.5, -0.5, 1.0, 0.0, 0.2, 0.2]);
    assert_eq!(take.speech(), [0, 16_384, 6_553]);
}

#[test]
fn a_sound_that_is_too_loud_is_cut_off_and_does_not_wrap() {
    let mut take = Take::new(SPEECH_RATE, 1);
    take.push([2.0, -2.0, 1.0, -1.0]);
    assert_eq!(take.speech(), [32_767, -32_767, 32_767, -32_767]);
}

#[test]
fn the_model_gets_the_samples_of_the_wav_file_from_memory() {
    let mut take = Take::new(48_000, 1);
    take.push(sine(440.0, 48_000, 0.5, 1.5));
    let samples = take.samples();
    assert_eq!(samples.len(), 8_000);
    assert!(samples.iter().all(|sample| (-1.0..=1.0).contains(sample)));
    let near = |(a, b): (&f32, &f32)| (a - b).abs() <= 0.5 / f32::from(i16::MAX);
    assert!(samples.iter().zip(&floats(&take.speech())).all(near));
}

#[test]
fn a_take_stops_at_its_longest_length() {
    let mut take = Take::new(1_000, 1);
    take.push(std::iter::repeat_n(0.1, 61_000));
    assert_eq!(take.seconds(), audio::LONGEST.as_secs_f64());
}

#[test]
fn only_a_take_of_zeros_is_silent() {
    let mut take = Take::new(48_000, 1);
    assert!(take.is_silent());
    take.push([0.0; 480]);
    assert!(take.is_silent());
    take.push([0.001]);
    assert!(!take.is_silent());
}

#[test]
fn a_short_press_is_a_tap() {
    assert!(audio::is_tap(Duration::ZERO));
    assert!(audio::is_tap(Duration::from_millis(120)));
    assert!(audio::is_tap(Duration::from_millis(299)));
    assert!(!audio::is_tap(Duration::from_millis(300)));
    assert!(!audio::is_tap(Duration::from_secs(5)));
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

#[test]
fn the_wav_header_says_16_khz_one_channel_16_bits() {
    let samples = [0i16, 1, -1, i16::MAX, i16::MIN];
    let bytes = wav::encode(&samples, SPEECH_RATE);
    assert_eq!(bytes.len(), wav::HEADER + 10);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(u32_at(&bytes, 4) as usize, bytes.len() - 8);
    assert_eq!(&bytes[8..16], b"WAVEfmt ");
    assert_eq!(u32_at(&bytes, 16), 16);
    assert_eq!(u16_at(&bytes, 20), 1, "PCM");
    assert_eq!(u16_at(&bytes, 22), 1, "channels");
    assert_eq!(u32_at(&bytes, 24), 16_000, "rate");
    assert_eq!(u32_at(&bytes, 28), 32_000, "bytes a second");
    assert_eq!(u16_at(&bytes, 32), 2, "bytes a frame");
    assert_eq!(u16_at(&bytes, 34), 16, "bits");
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(u32_at(&bytes, 40), 10);
    let data: Vec<i16> = bytes[wav::HEADER..]
        .chunks(2)
        .map(|b| u16_at(b, 0) as i16)
        .collect();
    assert_eq!(data, samples);
}

#[test]
fn an_empty_wav_is_only_its_header() {
    let bytes = wav::encode(&[], SPEECH_RATE);
    assert_eq!(bytes.len(), wav::HEADER);
    assert_eq!(u32_at(&bytes, 4), 36);
    assert_eq!(u32_at(&bytes, 40), 0);
}

#[test]
fn a_wav_file_replaces_the_one_before_and_makes_its_folder() {
    let folder = std::env::temp_dir().join(format!("odyn-wav-{}", std::process::id()));
    let path = folder.join("recordings").join("last.wav");
    wav::write(&path, &[1; 1_000], SPEECH_RATE).unwrap();
    wav::write(&path, &[2; 10], SPEECH_RATE).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(bytes, wav::encode(&[2; 10], SPEECH_RATE));
}
