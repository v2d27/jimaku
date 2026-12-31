//! Cuts sound into sentences at the pauses.
//!
//! The recognizer reads a whole sentence at a time, which costs a tenth of its live mode. So the cost depends on how
//! often this asks for a reading: once per pause, and in between only as often as the user wants.

/// Samples per second.
pub const RATE: usize = 16_000;
/// Samples the speech detector looks at in one go (32 ms).
pub const BLOCK: usize = 512;
/// Kept from before the first word, because the detector notices speech a little late.
const BEFORE: usize = RATE * 3 / 10;
/// A pause after which it is worth reading what was said.
const BREATH: usize = RATE * 3 / 10;
/// Without a pause for so long, it is cut between two words.
const LONGEST: usize = RATE * 14;

#[derive(Debug, PartialEq)]
pub enum Cut {
    Nothing,
    /// Read what was said so far, it may go on.
    Draft,
    /// Too long without a pause: a part has to go, see [`Cutter::cut`].
    Full,
    /// The speaker has stopped: read it and forget it with [`Cutter::clear`].
    Done,
}

#[derive(Default)]
pub struct Cutter {
    sound: Vec<f32>,
    /// For every block of `sound`, whether somebody speaks.
    speech: Vec<bool>,
    speaking: bool,
    /// Samples since the last speech.
    quiet: usize,
    /// Length of `sound` at the last reading.
    read_at: usize,
    /// Nothing was said since the last reading.
    fresh: bool,
}

impl Cutter {
    /// The end of a sentence needs a longer pause while it is short, so that it is not torn into pieces.
    fn pause_needed(len: usize) -> usize {
        match len / RATE {
            0..=2 => RATE * 9 / 10,
            3..=7 => RATE * 6 / 10,
            _ => RATE * 4 / 10,
        }
    }

    /// The next block and how likely it is speech. `every`: samples between drafts, None is only at pauses.
    pub fn push(&mut self, block: &[f32; BLOCK], speech: f32, every: Option<usize>) -> Cut {
        self.sound.extend_from_slice(block);
        self.speech.push(speech > 0.5);
        if speech > 0.5 {
            self.speaking = true;
            self.quiet = 0;
            self.fresh = false;
        } else {
            self.quiet += block.len();
        }
        let len = self.sound.len();
        if !self.speaking {
            self.drop_front(len.saturating_sub(BEFORE).div_ceil(BLOCK));
            return Cut::Nothing;
        }
        if self.quiet >= Self::pause_needed(len - self.quiet) {
            return Cut::Done;
        }
        if len >= LONGEST {
            return Cut::Full;
        }
        // Long sentences take longer to read, so they are read less often.
        let due = every.is_some_and(|e| self.quiet == 0 && len.saturating_sub(self.read_at) >= e.max(len / if e > RATE { 3 } else { 4 }));
        if due || (self.quiet >= BREATH && !self.fresh) {
            self.read_at = len;
            self.fresh = true;
            return Cut::Draft;
        }
        Cut::Nothing
    }

    fn drop_front(&mut self, blocks: usize) {
        self.sound.drain(..blocks * BLOCK);
        self.speech.drain(..blocks);
    }

    /// Whether the last draft already holds everything that was said.
    pub fn is_fresh(&self) -> bool {
        self.fresh
    }

    pub fn is_pause(&self) -> bool {
        self.quiet >= BREATH
    }

    pub fn sound(&self) -> &[f32] {
        &self.sound
    }

    pub fn speech(&self) -> &[bool] {
        &self.speech
    }

    /// Forgets the sound before `at` (samples, rounded to a block) and goes on with the rest. Returns what was cut off.
    pub fn cut(&mut self, at: usize) -> usize {
        let blocks = ((at + BLOCK / 2) / BLOCK).min(self.speech.len());
        self.drop_front(blocks);
        self.read_at = self.read_at.saturating_sub(blocks * BLOCK);
        self.speaking = self.speech.contains(&true);
        blocks * BLOCK
    }

    pub fn clear(&mut self) {
        *self = Cutter::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Speech (true) and silence of some seconds; the result is the length of every sentence and the number of drafts.
    fn run(parts: &[(bool, f32)], every: Option<usize>) -> (Vec<f32>, usize) {
        let (mut c, mut done, mut drafts) = (Cutter::default(), vec![], 0);
        for &(speech, secs) in parts {
            for _ in 0..(secs * RATE as f32) as usize / BLOCK {
                match c.push(&[0.1; BLOCK], if speech { 0.9 } else { 0.1 }, every) {
                    Cut::Done => {
                        done.push(c.sound().len() as f32 / RATE as f32);
                        c.clear();
                    }
                    // As if a sentence had ended four seconds ago.
                    Cut::Full => done.push(c.cut(LONGEST - 4 * RATE) as f32 / RATE as f32),
                    Cut::Draft => drafts += 1,
                    Cut::Nothing => {}
                }
            }
        }
        (done, drafts)
    }

    #[test]
    fn a_short_pause_does_not_tear_a_sentence() {
        let (done, drafts) = run(&[(false, 5.0), (true, 1.5), (false, 0.5), (true, 2.5), (false, 2.0)], None);
        assert_eq!(done.len(), 1, "{done:?}");
        assert!((4.5..5.8).contains(&done[0]), "{done:?}");
        assert_eq!(drafts, 2);
    }

    #[test]
    fn silence_costs_nothing_and_is_not_kept() {
        let (done, drafts) = run(&[(false, 600.0)], Some(RATE));
        assert!(done.is_empty() && drafts == 0);
        let mut c = Cutter::default();
        (0..1000).for_each(|_| assert_eq!(c.push(&[0.0; BLOCK], 0.0, None), Cut::Nothing));
        assert!(c.sound().len() <= BEFORE);
    }

    #[test]
    fn speech_without_a_pause_is_cut_and_nothing_gets_lost() {
        let (done, _) = run(&[(true, 40.0), (false, 1.0)], None);
        assert!(done.len() >= 3 && done.iter().all(|d| *d <= 14.1), "{done:?}");
        assert!((40.0..41.0).contains(&done.iter().sum::<f32>()), "{done:?}");
    }

    #[test]
    fn drafts_get_rarer_in_a_long_sentence() {
        let (_, drafts) = run(&[(true, 13.0)], Some(RATE));
        assert!((6..=10).contains(&drafts), "{drafts}");
        // A draft reads the whole sentence again, which is most of the work. Every two seconds is meant to be cheap.
        let (_, drafts) = run(&[(true, 13.0)], Some(2 * RATE));
        assert_eq!(drafts, 4);
        assert_eq!(run(&[(true, 13.0)], None).1, 0);
    }
}
