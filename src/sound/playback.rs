//! A sound file instead of the computer, for tests and pictures.

use super::Sound;
use crate::cutter::RATE;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::time::{Duration, Instant};

/// Silence after the end, or again from the start with `JIMAKU_LOOP`. `JIMAKU_SPEED` hours in one, to try a long time.
pub struct Playback {
    file: File,
    at: u64,
    start: Instant,
    speed: f64,
    again: bool,
}

impl Playback {
    /// Bytes before the sound.
    const HEAD: u64 = 44;

    pub fn open(path: &std::ffi::OsStr) -> std::io::Result<Playback> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(Self::HEAD))?;
        let speed = std::env::var("JIMAKU_SPEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        Ok(Playback { file, at: 0, start: Instant::now(), speed, again: std::env::var_os("JIMAKU_LOOP").is_some() })
    }

    /// Seconds of real time until the next byte exists; less than 0 when it waits already.
    fn ahead(&self) -> f64 {
        self.at as f64 / (RATE * 2) as f64 / self.speed - self.start.elapsed().as_secs_f64()
    }
}

impl Read for Playback {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::thread::sleep(Duration::from_secs_f64(self.ahead().max(0.0)));
        let mut n = self.file.read(buf)?;
        if n == 0 && self.again {
            self.file.seek(SeekFrom::Start(Self::HEAD))?;
            n = self.file.read(buf)?;
        }
        if n == 0 {
            buf.fill(0);
            n = buf.len();
        }
        self.at += n as u64;
        Ok(n)
    }
}

impl Sound for Playback {
    fn late(&self) -> f32 {
        (-self.ahead() * self.speed) as f32
    }
}
