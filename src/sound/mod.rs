//! Where the sound comes from: what the speakers play, or the microphone. Always 16-bit sound with one channel and 16 kHz.
//!
//! What the speakers play is copied on its way out. The microphone is not opened for that, and nothing is played or changed.

#[cfg(any(test, not(target_os = "linux")))]
mod convert;
#[cfg(not(target_os = "linux"))]
mod device;
#[cfg(target_os = "linux")]
mod pipewire;
mod playback;

use crate::config::Source;
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub trait Sound: Read {
    /// Seconds that wait to be read.
    fn late(&self) -> f32;
}

/// `stop` ends a wait for sound.
pub fn open(source: Source, stop: &Arc<AtomicBool>) -> Result<Box<dyn Sound>, String> {
    // For tests and pictures: a sound file instead of the computer.
    if let Some(file) = std::env::var_os("JIMAKU_WAV") {
        return playback::Playback::open(&file).map(|p| Box::new(p) as Box<dyn Sound>).map_err(|e| format!("{}: {e}", file.to_string_lossy()));
    }
    #[cfg(target_os = "linux")]
    return pipewire::open(source, stop);
    #[cfg(not(target_os = "linux"))]
    device::open(source, stop)
}
