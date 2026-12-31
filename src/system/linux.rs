//! Linux with GNOME: X11 through XWayland, because Wayland does not let a program choose where a window appears or keep it
//! on top.

pub use super::socket::{Control, ask};
use super::{Area, home, output, program};
use crate::Overlay;
use crate::config::Spoken;
use slint::ComponentHandle;
use slint::winit_030::{WinitWindowAccessor, winit};
use std::path::PathBuf;
use winit::event_loop::EventLoopBuilder;
use winit::platform::x11::{EventLoopBuilderExtX11, WindowAttributesExtX11, WindowType};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::WindowAttributes;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{self, ConnectionExt};
use x11rb::protocol::{shape::SK, xproto::{ConnectionExt as _, Rectangle}};
use x11rb::rust_connection::RustConnection;

pub const WINDOW_FONT: &str = "Ubuntu Sans";
/// The Ubuntu font has no complete set of Vietnamese letters.
pub const VIETNAMESE_FONT: &str = "Noto Sans";

/// Without its own font, a language might get the shape that the characters have in another one.
pub fn font(spoken: Spoken) -> &'static str {
    match spoken {
        Spoken::Japanese => "Noto Sans CJK JP",
        Spoken::English => VIETNAMESE_FONT,
        Spoken::Korean => "Noto Sans CJK KR",
        Spoken::Chinese => "Noto Sans CJK SC",
    }
}

pub fn prepare() {
    // Few threads use much memory at the same time, so few separate heaps are enough.
    // SAFETY: a setting of the allocator, before other threads start.
    unsafe { libc::mallopt(libc::M_ARENA_MAX, 2) };
}

pub fn give_memory_back() {
    // SAFETY: only returns free memory to the system.
    unsafe { libc::malloc_trim(0) };
}

pub fn prepare_events<T: 'static>(events: &mut EventLoopBuilder<T>) {
    events.with_x11();
}

pub fn window(a: WindowAttributes, overlay: bool) -> WindowAttributes {
    if overlay {
        // Not managed by the desktop: never takes the keyboard, and stays over full-screen videos.
        a.with_override_redirect(true).with_x11_window_type(vec![WindowType::Notification])
    } else {
        a.with_name("jimaku", "jimaku")
    }
}

/// Lets the program write to the command line it was started from.
pub fn command_line() {}

pub fn before_drawing(_: &winit::window::Window) {}

/// After the windows and the icon exist.
pub fn started() {}

pub fn settings() -> PathBuf {
    home().join(".config")
}

pub fn data() -> PathBuf {
    home().join(".local/share")
}

/// For what the program remembers by itself.
pub fn state() -> PathBuf {
    home().join(".local/state")
}

pub fn documents() -> PathBuf {
    output("xdg-user-dir", &["DOCUMENTS"]).map_or_else(home, PathBuf::from)
}

/// `2026-12-31 08:41`
pub fn now() -> String {
    output("date", &["+%Y-%m-%d %H:%M"]).unwrap_or_default()
}

pub fn is_vietnamese() -> bool {
    let set = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
    set.is_some_and(|v| v.starts_with("vi"))
}

/// A message of the desktop, for when the window is closed.
pub fn notify(title: String, text: String) {
    std::thread::spawn(move || {
        let _ = program("notify-send").args(["--app-name=Jimaku", "--icon=jimaku", &title, &text]).status();
    });
}

/// Families that can write Vietnamese.
pub fn fonts() -> Vec<String> {
    let list = output("fc-list", &[":lang=vi", "family"]).unwrap_or_default();
    list.lines().filter_map(|l| l.split(',').next()).map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect()
}

/// Which part of the subtitles takes the mouse. winit only knows all or nothing.
#[derive(Default)]
pub struct Mouse {
    x11: Option<RustConnection>,
    shape: Option<Area>,
}

impl Mouse {
    /// Where the mouse is on the whole desktop.
    pub fn on_screen(&self) -> Option<(i32, i32)> {
        let c = self.x11.as_ref()?;
        let p = c.query_pointer(c.setup().roots.first()?.root).ok()?.reply().ok()?;
        Some((p.root_x.into(), p.root_y.into()))
    }

    /// The window is gone, and a new one starts without a shape.
    pub fn forget(&mut self) {
        self.shape = None;
    }

    /// The mouse goes through to what is behind, except in this part of the window.
    pub fn only(&mut self, o: &Overlay, shape: Area) {
        if self.shape == Some(shape) {
            return;
        }
        let window = o.window().with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(h) => u32::try_from(h.window).ok(),
            RawWindowHandle::Xcb(h) => Some(h.window.get()),
            _ => None,
        });
        let Some(window) = window.flatten() else { return };
        if self.x11.is_none() {
            self.x11 = x11rb::connect(None).ok().map(|(c, _)| c);
            if let Some(c) = &self.x11 {
                let _ = c.xfixes_query_version(5, 0).map(|a| a.reply());
            }
        }
        let Some(c) = &self.x11 else { return };
        let part = Rectangle { x: shape.0 as i16, y: shape.1 as i16, width: shape.2 as u16, height: shape.3 as u16 };
        let done = (|| {
            let region = c.generate_id().ok()?;
            xfixes::create_region(c, region, &[part]).ok()?;
            xfixes::set_window_shape_region(c, window, SK::INPUT, 0, 0, region).ok()?;
            xfixes::destroy_region(c, region).ok()?;
            c.flush().ok()
        })();
        self.shape = done.map(|()| shape);
    }
}
