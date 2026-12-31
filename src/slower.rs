//! Makes speech slower without making it deeper. The recognizer writes nothing for some speech that is very fast, and
//! hears it when it is slower.

use crate::cutter::RATE;

/// So much of the first speed.
pub const SPEED: f32 = 0.75;
/// Half a piece. Pieces of the sound are laid over each other, further apart than they were.
const HALF: usize = RATE / 50;
/// A piece may come from so many samples earlier or later, where it fits best to the one before.
const REACH: usize = RATE / 125;

pub fn slower(sound: &[f32]) -> Vec<f32> {
    let step = (HALF as f32 * SPEED) as usize;
    if sound.len() < 4 * HALF {
        return sound.to_vec();
    }
    let mut out = sound[..HALF].to_vec();
    // Where the sound would go on after what is already there.
    let mut next = HALF;
    for wanted in (step..).step_by(step) {
        let last = sound.len() - 2 * HALF;
        if wanted > last || next + HALF > sound.len() {
            break;
        }
        let goes_on = &sound[next..next + HALF];
        let fits = |at: &usize| sound[*at..at + HALF].iter().zip(goes_on).map(|(a, b)| a * b).sum::<f32>();
        let places = wanted.saturating_sub(REACH)..=(wanted + REACH).min(last);
        let at = places.max_by(|a, b| fits(a).total_cmp(&fits(b))).unwrap_or(wanted);
        out.extend((0..HALF).map(|i| {
            let new = i as f32 / HALF as f32;
            goes_on[i] * (1.0 - new) + sound[at + i] * new
        }));
        next = at + HALF;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gets_longer_and_not_deeper() {
        let tone: Vec<f32> = (0..RATE * 2).map(|i| (i as f32 * 200.0 * std::f32::consts::TAU / RATE as f32).sin()).collect();
        let slow = slower(&tone);
        let long = slow.len() as f32 / tone.len() as f32;
        assert!((1.28..1.36).contains(&long), "{long}");
        // As many waves in a second as before.
        let waves = |s: &[f32]| s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 * RATE as f32 / s.len() as f32;
        assert!((waves(&slow) - 200.0).abs() < 4.0, "{}", waves(&slow));
        assert_eq!(slower(&tone[..100]).len(), 100);
    }
}
