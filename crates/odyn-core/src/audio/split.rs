//! Cuts a long sound into parts for a model that hears only so much at once. A cut goes
//! where the sound is quietest, so that it falls between words.

/// The length that is measured for quiet: 0.2 s at the speech rate.
const FRAME: usize = 3_200;
/// How far the frame moves between two measurements.
const STEP: usize = FRAME / 4;

/// The sound in parts of at most `longest` samples each, in order and with nothing left out.
/// A cut is looked for in the last third of what a part may hold.
pub fn parts(samples: &[f32], longest: usize) -> Vec<&[f32]> {
    let mut parts = Vec::new();
    let mut rest = samples;
    while longest > 0 && rest.len() > longest {
        let (part, after) = rest.split_at(quietest(rest, longest));
        parts.push(part);
        rest = after;
    }
    parts.push(rest);
    parts
}

/// Where to cut `sound` at or before `longest`: the middle of its quietest frame.
fn quietest(sound: &[f32], longest: usize) -> usize {
    let frame = FRAME.min(longest);
    let first = longest - (longest / 3).max(frame);
    let energy = |start: &usize| -> f32 {
        let frame = &sound[*start..start + frame];
        frame.iter().map(|sample| sample * sample).sum()
    };
    // From the end: of equally quiet frames the last one wins, so the parts are few.
    let starts = (first..=longest - frame).rev().step_by(STEP);
    let start = starts.min_by(|a, b| energy(a).total_cmp(&energy(b)));
    (start.unwrap_or(longest - frame) + frame / 2).max(1)
}
