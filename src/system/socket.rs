//! Linux and macOS: how a second `jimaku` talks to the running one.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

fn path() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from).join("jimaku.sock")
}

/// Asks the running program. None: there is none.
pub fn ask(command: &str) -> Option<String> {
    let mut s = UnixStream::connect(path()).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    writeln!(s, "{command}").ok()?;
    let mut answer = String::new();
    BufReader::new(s).read_line(&mut answer).ok()?;
    Some(answer.trim().into())
}

pub struct Control(UnixListener);

impl Control {
    pub fn open() -> Result<Control, String> {
        let _ = std::fs::remove_file(path()); // left over from a crash: nobody answered
        UnixListener::bind(path()).map(Control).map_err(|e| format!("{}: {e}", path().display()))
    }

    /// `answer` gets every command, and what to do with the answer.
    pub fn serve(&self, answer: impl Fn(String, Box<dyn FnOnce(String) + Send>)) {
        for mut s in self.0.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let mut command = String::new();
            let Ok(copy) = s.try_clone() else { continue };
            if BufReader::new(copy).read_line(&mut command).is_ok() {
                answer(command, Box::new(move |text| drop(writeln!(s, "{text}"))));
            }
        }
    }

    pub fn close() {
        let _ = std::fs::remove_file(path());
    }
}
