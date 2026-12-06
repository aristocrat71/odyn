//! Long sound in parts: nothing is lost, no part is too long, and a cut falls in a pause.

use odyn_core::audio::SPEECH_RATE;
use odyn_core::audio::split::parts;
use std::f32::consts::TAU;

const SECOND: usize = SPEECH_RATE as usize;
const LONGEST: usize = 30 * SECOND;

/// A tone for `seconds`, silent in each of `pauses` (from and to, in seconds).
fn speech(seconds: f32, pauses: &[(f32, f32)]) -> Vec<f32> {
    let count = (seconds * SECOND as f32) as usize;
    let sample = |n: usize| {
        let at = n as f32 / SECOND as f32;
        let quiet = pauses.iter().any(|(from, to)| (*from..*to).contains(&at));
        if quiet {
            0.0
        } else {
            0.5 * (TAU * 220.0 * at).sin()
        }
    };
    (0..count).map(sample).collect()
}

fn lengths(parts: &[&[f32]]) -> Vec<usize> {
    parts.iter().map(|part| part.len()).collect()
}

#[test]
fn a_sound_that_fits_stays_whole() {
    let sound = speech(12.0, &[(5.0, 5.5)]);
    assert_eq!(lengths(&parts(&sound, LONGEST)), [sound.len()]);
    let exact = speech(30.0, &[]);
    assert_eq!(lengths(&parts(&exact, LONGEST)), [LONGEST]);
    assert_eq!(parts(&[], LONGEST), [&[] as &[f32]]);
}

#[test]
fn the_parts_are_the_whole_sound_in_order() {
    for seconds in [30.1, 45.0, 60.0, 107.3] {
        let sound = speech(seconds, &[(11.0, 11.4), (26.0, 26.5), (52.2, 52.6)]);
        let parts = parts(&sound, LONGEST);
        assert_eq!(parts.concat(), sound, "{seconds} s");
        assert!(
            parts
                .iter()
                .all(|part| !part.is_empty() && part.len() <= LONGEST)
        );
    }
}

#[test]
fn a_cut_falls_in_the_pause() {
    let sound = speech(40.0, &[(24.0, 24.6)]);
    let parts = parts(&sound, LONGEST);
    let cut = parts[0].len() as f32 / SECOND as f32;
    assert_eq!(parts.len(), 2);
    assert!((24.0..24.6).contains(&cut), "cut at {cut} s");
}

#[test]
fn of_two_pauses_the_later_one_is_taken() {
    let sound = speech(40.0, &[(21.0, 21.5), (28.0, 28.5)]);
    let cut = parts(&sound, LONGEST)[0].len() as f32 / SECOND as f32;
    assert!((28.0..28.5).contains(&cut), "cut at {cut} s");
}

#[test]
fn a_pause_too_early_is_not_taken() {
    // A cut before 20 s would make more parts than the sound needs.
    let sound = speech(40.0, &[(8.0, 9.0)]);
    let cut = parts(&sound, LONGEST)[0].len();
    assert!((20 * SECOND..=LONGEST).contains(&cut));
}

#[test]
fn sound_with_no_pause_is_still_cut_in_time() {
    let sound = speech(60.0, &[]);
    let parts = parts(&sound, LONGEST);
    assert_eq!(parts.concat(), sound);
    assert!(parts.len() <= 3, "{} parts", parts.len());
    assert!(parts.iter().all(|part| part.len() <= LONGEST));
}

#[test]
fn a_limit_shorter_than_a_frame_still_ends() {
    let sound = speech(0.1, &[]);
    for longest in [1, 2, 100] {
        let parts = parts(&sound, longest);
        assert_eq!(parts.concat(), sound);
        assert!(parts.iter().all(|part| part.len() <= longest.max(1)));
    }
    assert_eq!(lengths(&parts(&sound, 0)), [sound.len()]);
}
