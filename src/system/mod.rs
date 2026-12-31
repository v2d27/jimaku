//! Everything that is different on Linux, macOS and Windows, except the sound (`src/sound`) and the icon (`src/tray`).
//!
//! Every file has the same functions.

#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(windows, path = "windows.rs")]
mod this;
#[cfg(not(target_os = "linux"))]
mod fonts;
#[cfg(not(target_os = "linux"))]
pub use fonts::fonts;
#[cfg(unix)]
mod socket;

pub use this::*;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The title of the window with the subtitles, see `ui/overlay.slint`.
#[cfg(not(target_os = "linux"))]
const OVERLAY: &str = "Jimaku subtitles";

/// Position and size on the screen in pixels: x, y, width, height.
pub type Area = (i32, i32, i32, i32);

/// A folder for this program. The variables are the ones of Linux, and choose another place on every system.
pub fn folder(variable: &str, usual: impl FnOnce() -> PathBuf) -> PathBuf {
    std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(usual).join("jimaku")
}

/// Opens a page in the browser.
pub fn open_page(address: &'static str) {
    std::thread::spawn(move || {
        let (name, args) = if cfg!(windows) { ("rundll32", vec!["url.dll,FileProtocolHandler", address]) } else { (if cfg!(target_os = "macos") { "open" } else { "xdg-open" }, vec![address]) };
        // Waits for the end, so that nothing is left over of it.
        let _ = program(name).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    });
}

/// Starts the program at `path` when this one is about to end. `command`: see `main.rs`.
pub fn start_again(path: &Path, command: &str) {
    // On macOS the system has to open it, or it would ask for the permissions in the name of the old one.
    let app = path.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).filter(|_| cfg!(target_os = "macos"));
    let mut c = program(app.map_or(path.as_os_str(), |_| "open".as_ref()));
    if let Some(app) = app {
        c.arg("-n").arg(app).arg("--args");
    }
    c.args([crate::AFTER_UPGRADE, command]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // It must not end together with the terminal of this one.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    if let Err(e) = c.spawn() {
        eprintln!("jimaku: {}: {e}", path.display());
    }
}

/// Ends the program at once. A sentence may still be on its way through the translator, which crashes when the usual
/// tidying up takes its things away.
pub fn end(code: i32) -> ! {
    #[cfg(unix)]
    // SAFETY: ends the program. Everything is written already.
    unsafe {
        libc::_exit(code)
    }
    #[cfg(not(unix))]
    std::process::exit(code)
}

/// Starts or stops the subtitles.
pub fn toggle_command() -> String {
    let own = std::env::current_exe().ok().filter(|_| !cfg!(target_os = "linux"));
    own.map_or("jimaku toggle".into(), |p| format!("\"{}\" toggle", p.display()))
}

/// Without a window for the command line on Windows.
pub fn program(name: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(name);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

#[cfg(unix)]
fn output(name: &str, args: &[&str]) -> Option<String> {
    let out = program(name).args(args).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8(out.stdout).ok()?.trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(unix)]
fn home() -> PathBuf {
    std::env::var_os("HOME").unwrap_or_default().into()
}
