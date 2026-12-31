//! Linux: `pw-record` of PipeWire.

use super::Sound;
use crate::config::Source;
use crate::cutter::RATE;
use crate::i18n::trf;
use std::io::Read;
use std::os::fd::{AsRawFd, RawFd};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct Recording {
    recorder: Child,
    sound: ChildStdout,
    stop: Arc<AtomicBool>,
}

impl Drop for Recording {
    fn drop(&mut self) {
        let _ = self.recorder.kill();
        let _ = self.recorder.wait();
    }
}

pub fn open(source: Source, stop: &Arc<AtomicBool>) -> Result<Box<dyn Sound>, String> {
    let mut command = Command::new("pw-record");
    command.args(["--rate", "16000", "--channels", "1", "--format", "s16", "--latency", "100ms"]);
    if source == Source::Computer {
        // Listens at the way out to the speakers, whichever they are, also when they change.
        command.args(["-P", "{ stream.capture.sink = true, node.name = jimaku }"]);
    } else {
        command.args(["-P", "{ node.name = jimaku }"]);
    }
    let missing = |e| trf("Cannot record sound with pw-record: {}", &[&format!("{e}")]);
    let mut recorder = command.arg("-").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(missing)?;
    let sound = recorder.stdout.take().expect("stdout is piped");
    // Room for half a minute: reading a long sentence takes longer than the usual 2 seconds of a pipe.
    // SAFETY: changes only the size of our own pipe; if that fails, the usual size stays.
    unsafe { libc::fcntl(sound.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20) };
    Ok(Box::new(Recording { recorder, sound, stop: stop.clone() }))
}

impl Read for Recording {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut pipe = libc::pollfd { fd: self.sound.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        while !self.stop.load(Ordering::Relaxed) {
            // SAFETY: one entry, which lives longer than the call.
            if unsafe { libc::poll(&mut pipe, 1, 200) } > 0 {
                return self.sound.read(buf);
            }
        }
        Ok(0)
    }
}

impl Sound for Recording {
    fn late(&self) -> f32 {
        let (fd, mut bytes): (RawFd, libc::c_int) = (self.sound.as_raw_fd(), 0);
        // SAFETY: writes one number, how much is in our own pipe.
        unsafe { libc::ioctl(fd, libc::FIONREAD, &mut bytes) };
        bytes as f32 / (RATE * 2) as f32
    }
}
