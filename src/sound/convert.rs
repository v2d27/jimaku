//! From what a sound card delivers (any rate, several channels) to 16 kHz with one channel, and a place where it waits.

use crate::cutter::RATE;
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::io::{Error, ErrorKind, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Zero crossings of the filter on each side: enough to keep what is above 8 kHz out of the speech.
const CROSSINGS: f32 = 10.0;
/// Older sound is left out when nobody reads.
const MOST: usize = RATE * 30;

pub struct Converter {
    channels: usize,
    /// Reduced: `from` samples in give `to` samples out.
    from: usize,
    to: usize,
    /// For each of the `to` positions between two samples, the weights of the samples around it.
    filters: Vec<Vec<f32>>,
    /// Samples still needed, and where the next output is: whole samples and `to`ths of one.
    heard: Vec<f32>,
    at: (usize, usize),
}

impl Converter {
    pub fn new(rate: usize, channels: usize) -> Converter {
        let common = (1..=rate.min(RATE)).rev().find(|n| rate.is_multiple_of(*n) && RATE.is_multiple_of(*n)).unwrap_or(1);
        let (from, to) = (rate / common, RATE / common);
        // Part of the band of the input that also fits into the output.
        let band = (RATE as f32 / rate as f32).min(1.0) * 0.92;
        let half = (CROSSINGS / band).ceil() as usize;
        let filters = (0..to).map(|part| {
            let middle = half as f32 - 1.0 + part as f32 / to as f32;
            let weights: Vec<f32> = (0..half * 2).map(|i| {
                let x = i as f32 - middle;
                let wave = if x.abs() < 1e-6 { 1.0 } else { (PI * x * band).sin() / (PI * x * band) };
                wave * (0.5 + 0.5 * (PI * x / half as f32).clamp(-PI, PI).cos())
            }).collect();
            let sum: f32 = weights.iter().sum();
            weights.into_iter().map(|w| w / sum).collect()
        });
        Converter { channels: channels.max(1), from, to, filters: filters.collect(), heard: vec![0.0; half], at: (0, 0) }
    }

    pub fn push(&mut self, sound: impl ExactSizeIterator<Item = f32>, mut out: impl FnMut(i16)) {
        let (mut sum, mut n) = (0.0, 0);
        for s in sound {
            sum += s;
            n += 1;
            if n == self.channels {
                self.heard.push(sum / n as f32);
                (sum, n) = (0.0, 0);
            }
        }
        let size = self.filters[0].len();
        while self.at.0 + size <= self.heard.len() {
            let s: f32 = self.heard[self.at.0..][..size].iter().zip(&self.filters[self.at.1]).map(|(a, b)| a * b).sum();
            out((s.clamp(-1.0, 1.0) * 32767.0) as i16);
            let part = self.at.1 + self.from;
            self.at = (self.at.0 + part / self.to, part % self.to);
        }
        let used = self.at.0.min(self.heard.len());
        self.heard.drain(..used);
        self.at.0 -= used;
    }
}

/// Between the sound card and the reader.
#[derive(Default)]
pub struct Waiting {
    sound: Mutex<(VecDeque<i16>, Option<String>)>,
    changed: Condvar,
}

impl Waiting {
    pub fn put(&self, sound: &[i16]) {
        let mut s = self.sound.lock().unwrap();
        s.0.extend(sound);
        let over = s.0.len().saturating_sub(MOST);
        s.0.drain(..over);
        self.changed.notify_one();
    }

    /// The recording is over, and why.
    pub fn end(&self, why: String) {
        self.sound.lock().unwrap().1.get_or_insert(why);
        self.changed.notify_one();
    }

    pub fn seconds(&self) -> f32 {
        self.sound.lock().unwrap().0.len() as f32 / RATE as f32
    }
}

/// Reads what is waiting. Windows delivers nothing at all while nothing plays; then this makes silence, as long as it
/// really lasts, because a sentence ends with one.
pub struct Reader {
    pub waiting: Arc<Waiting>,
    stop: Arc<AtomicBool>,
    /// Up to here there was sound or silence.
    until: Instant,
}

impl Reader {
    /// Sound arrives in pieces, so a short wait is not silence yet.
    const PATIENCE: Duration = Duration::from_millis(200);

    pub fn new(waiting: Arc<Waiting>, stop: Arc<AtomicBool>) -> Reader {
        Reader { waiting, stop, until: Instant::now() }
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut s = self.waiting.sound.lock().unwrap();
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Ok(0);
            }
            if !s.0.is_empty() {
                let n = (buf.len() / 2).min(s.0.len());
                for (to, from) in buf.chunks_exact_mut(2).zip(s.0.drain(..n)) {
                    to.copy_from_slice(&from.to_le_bytes());
                }
                self.until = Instant::now();
                return Ok(n * 2);
            }
            if let Some(why) = &s.1 {
                return Err(Error::new(ErrorKind::BrokenPipe, why.clone()));
            }
            if self.until.elapsed() > Self::PATIENCE {
                let n = buf.len() / 2;
                buf[..n * 2].fill(0);
                self.until += Duration::from_secs_f64(n as f64 / RATE as f64);
                return Ok(n * 2);
            }
            s = self.waiting.changed.wait_timeout(s, Duration::from_millis(20)).unwrap().0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How loud a tone is after converting, compared with before.
    fn tone(hertz: f32, rate: usize, channels: usize) -> (f32, usize) {
        let sound: Vec<f32> = (0..rate).flat_map(|i| std::iter::repeat_n((2.0 * PI * hertz * i as f32 / rate as f32).sin() * 0.5, channels)).collect();
        let (mut c, mut out) = (Converter::new(rate, channels), vec![]);
        // In uneven pieces, as a sound card does it.
        for piece in sound.chunks(channels * 441) {
            c.push(piece.iter().copied(), |s| out.push(s));
        }
        let middle = &out[2000..14000];
        let power = middle.iter().map(|s| (f32::from(*s) / 32767.0).powi(2)).sum::<f32>() / middle.len() as f32;
        ((power * 2.0).sqrt() / 0.5, out.len())
    }

    #[test]
    fn speech_stays_and_what_is_too_high_goes() {
        for (rate, channels) in [(48000, 2), (44100, 2), (96000, 6), (16000, 1), (8000, 1)] {
            let (loud, length) = tone(1000.0, rate, channels);
            assert!((0.97..1.03).contains(&loud), "{rate}: {loud}");
            assert!((15950..=16010).contains(&length), "{rate}: {length}");
        }
        // Without the filter these would come back as 4 and 5 kHz.
        assert!(tone(12000.0, 48000, 2).0 < 0.02);
        assert!(tone(11000.0, 44100, 2).0 < 0.02);
    }

    #[test]
    fn silence_is_made_when_nothing_arrives() {
        let waiting = Arc::new(Waiting::default());
        let stop = Arc::new(AtomicBool::new(false));
        let mut r = Reader::new(waiting.clone(), stop.clone());
        let mut buf = [1u8; 1024];
        waiting.put(&[7; 512]);
        r.read_exact(&mut buf).unwrap();
        assert_eq!(buf[..2], 7i16.to_le_bytes());
        let start = Instant::now();
        for _ in 0..10 {
            r.read_exact(&mut buf).unwrap();
        }
        assert!(buf.iter().all(|b| *b == 0));
        // 10 x 32 ms, never shorter than real silence. The computers of GitHub are sometimes late.
        assert!((250..3000).contains(&start.elapsed().as_millis()), "{:?}", start.elapsed());
        waiting.end("unplugged".into());
        assert_eq!(r.read(&mut buf).unwrap_err().to_string(), "unplugged");
        stop.store(true, Ordering::Relaxed);
        assert_eq!(r.read(&mut buf).unwrap(), 0);
    }

    #[test]
    fn old_sound_is_left_out() {
        let w = Waiting::default();
        (0..40).for_each(|_| w.put(&[0; RATE]));
        assert_eq!(w.seconds(), 30.0);
    }
}
