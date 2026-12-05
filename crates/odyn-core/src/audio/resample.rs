//! Changes the sample rate of mono audio with a windowed-sinc low-pass filter.
//! One filter for each fraction of an input sample that an output sample can fall on.

use std::f64::consts::PI;

/// The filter's -6 dB point, as a part of the lower rate's half. Above it nothing may fold back.
const CUTOFF: f64 = 0.95;
/// The zero crossings of the sinc on each side. More give a steeper filter.
const ZEROS: f64 = 32.0;
/// The Kaiser window's shape: about 90 dB between what passes and what is stopped.
const BETA: f64 = 9.0;

/// The same sound at the rate `to`. Sound above half of the lower rate is removed.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || to == 0 {
        return input.to_vec();
    }
    let shared = gcd(from, to);
    let (up, down) = ((to / shared) as usize, (from / shared) as usize);
    let filters = filters(from, to, up);
    let half = filters[0].len() / 2;
    let sample = |at: usize| {
        // Output `at` lies `phase / up` of a sample after the input sample `base`.
        let (base, phase) = (at * down / up, at * down % up);
        // Tap 0 belongs to the input sample `base + 1 - half`. Before the start there is silence.
        let (first, skipped) = (
            (base + 1).saturating_sub(half),
            half.saturating_sub(base + 1),
        );
        let taps = input[first..].iter().zip(&filters[phase][skipped..]);
        taps.map(|(sample, weight)| sample * weight).sum::<f32>()
    };
    (0..(input.len() * up).div_ceil(down)).map(sample).collect()
}

fn filters(from: u32, to: u32, up: usize) -> Vec<Vec<f32>> {
    // In cycles for each input sample.
    let cutoff = 0.5 * CUTOFF * f64::from(from.min(to)) / f64::from(from);
    let reach = ZEROS / (2.0 * cutoff);
    let half = reach.ceil() as isize;
    let filter = |phase: usize| {
        let late = phase as f64 / up as f64;
        let taps = (1 - half..=half).map(|tap| {
            let x = tap as f64 - late;
            sinc(2.0 * cutoff * x) * kaiser(x / reach)
        });
        let taps: Vec<f64> = taps.collect();
        // A steady level must stay the same level.
        let sum: f64 = taps.iter().sum();
        taps.iter().map(|tap| (tap / sum) as f32).collect()
    };
    (0..up).map(filter).collect()
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        return 1.0;
    }
    (PI * x).sin() / (PI * x)
}

/// The Kaiser window at `x`, from -1 to 1. Outside it is 0.
fn kaiser(x: f64) -> f64 {
    if x.abs() >= 1.0 {
        return 0.0;
    }
    bessel(BETA * (1.0 - x * x).sqrt()) / bessel(BETA)
}

/// The modified Bessel function of the first kind and order 0, as its power series.
fn bessel(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= quarter / f64::from(k * k);
        sum += term;
    }
    sum
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
