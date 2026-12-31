//! macOS. Jimaku has no icon in the Dock: only such a program may show something over the full screen of another one.

pub use super::socket::{Control, ask};
use super::{Area, OVERLAY, home, output, program};
use crate::Overlay;
use crate::config::Spoken;
use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSApplication, NSEvent, NSScreen, NSStatusWindowLevel, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask};
use objc2_foundation::NSLocale;
use slint::winit_030::{WinitWindowAccessor, winit};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::Duration;
use winit::event_loop::EventLoopBuilder;
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS, WindowAttributesExtMacOS};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

pub const WINDOW_FONT: &str = "Helvetica Neue";
pub const VIETNAMESE_FONT: &str = "Helvetica Neue";

/// Without its own font, a language might get the shape that the characters have in another one.
pub fn font(spoken: Spoken) -> &'static str {
    match spoken {
        Spoken::Japanese => "Hiragino Sans",
        Spoken::English => VIETNAMESE_FONT,
        Spoken::Korean => "Apple SD Gothic Neo",
        Spoken::Chinese => "PingFang SC",
    }
}

/// Lets the program write to the command line it was started from.
pub fn command_line() {}

pub fn prepare() {}

pub fn give_memory_back() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // SAFETY: only returns free memory to the system; no zone means all of them.
    unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
}

pub fn prepare_events<T: 'static>(events: &mut EventLoopBuilder<T>)
where
    EventLoopBuilder<T>: EventLoopBuilderExtMacOS,
{
    events.with_activation_policy(ActivationPolicy::Accessory);
}

pub fn window(a: WindowAttributes, overlay: bool) -> WindowAttributes {
    // A shadow would follow the letters and stay behind when they change.
    if overlay { a.with_active(false).with_has_shadow(false) } else { a }
}

fn native(w: &Window) -> Option<Retained<NSWindow>> {
    match w.window_handle().ok()?.as_raw() {
        // SAFETY: the view of a window that exists, on the main thread.
        RawWindowHandle::AppKit(h) => unsafe { h.ns_view.cast::<NSView>().as_ref() }.window(),
        _ => None,
    }
}

/// The subtitles are over everything, on every desktop, and let the mouse through.
pub fn before_drawing(w: &Window) {
    if w.title() != OVERLAY {
        return;
    }
    let Some(n) = native(w).filter(|n| n.level() != NSStatusWindowLevel) else { return };
    n.setLevel(NSStatusWindowLevel);
    n.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
    n.setIgnoresMouseEvents(true);
    // Showing a window gives it the keyboard. The big one gets it back.
    if let Some(m) = MainThreadMarker::new().filter(|_| n.isKeyWindow()) {
        let windows = NSApplication::sharedApplication(m).windows();
        if let Some(big) = windows.iter().find(|b| b.isVisible() && b.styleMask().contains(NSWindowStyleMask::Titled)) {
            big.makeKeyWindow();
        }
    }
}

/// After the windows and the icon exist: opening Jimaku again, for example in the Finder, shows its window.
pub fn started() {
    unsafe extern "C-unwind" fn reopen(_: &AnyObject, _: Sel, _: &AnyObject, _: Bool) -> Bool {
        let _ = slint::invoke_from_event_loop(|| drop(crate::app::command("open")));
        Bool::NO
    }
    let Some(m) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(m);
    // SAFETY: adds a method with the types it is declared with. Setting the delegate again makes the program look for it.
    unsafe {
        let delegate: Option<Retained<AnyObject>> = msg_send![&app, delegate];
        let Some(delegate) = delegate else { return };
        let class: *const AnyClass = delegate.class();
        let method: unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, Bool) -> Bool = reopen;
        class_addMethod(class.cast_mut(), sel!(applicationShouldHandleReopen:hasVisibleWindows:), std::mem::transmute::<_, Imp>(method), c"B@:@B".as_ptr());
        let _: () = msg_send![&app, setDelegate: &*delegate];
    }
}

pub fn settings() -> PathBuf {
    home().join("Library/Application Support")
}

pub fn data() -> PathBuf {
    settings()
}

/// For what the program remembers by itself.
pub fn state() -> PathBuf {
    settings()
}

pub fn documents() -> PathBuf {
    home().join("Documents")
}

/// `2026-12-31 08:41`
pub fn now() -> String {
    output("date", &["+%Y-%m-%d %H:%M"]).unwrap_or_default()
}

pub fn is_vietnamese() -> bool {
    NSLocale::preferredLanguages().firstObject().is_some_and(|l| l.to_string().starts_with("vi"))
}

/// A message of the desktop, for when the window is closed.
pub fn notify(title: String, text: String) {
    std::thread::spawn(move || {
        let script = "on run a\ndisplay notification (item 2 of a) with title (item 1 of a)\nend run";
        let _ = program("osascript").args(["-e", script, &title, &text]).status();
    });
}

/// Where the mouse is, and which part of the subtitles takes it.
///
/// macOS only knows all or nothing for a window, so while the user places the subtitles, this looks where the mouse is.
#[derive(Default)]
pub struct Mouse {
    shape: Option<Area>,
    scale: Cell<f64>,
    look: RefCell<Timer>,
}

/// In points from the upper left corner of the main screen.
fn mouse() -> Option<(f64, f64)> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    let p = NSEvent::mouseLocation();
    Some((p.x, screens.firstObject()?.frame().size.height - p.y))
}

impl Mouse {
    /// In pixels, like the places of windows.
    pub fn on_screen(&self) -> Option<(i32, i32)> {
        let (p, scale) = (mouse()?, self.scale.get());
        Some(((p.0 * scale) as i32, (p.1 * scale) as i32))
    }

    pub fn forget(&mut self) {
        self.shape = None;
        self.look.borrow().stop();
    }

    /// The mouse goes through to what is behind, except in this part of the window.
    pub fn only(&mut self, o: &Overlay, shape: Area) {
        let scale = f64::from(o.window().scale_factor());
        self.scale.set(scale);
        if self.shape == Some(shape) || o.window().with_winit_window(before_drawing).is_none() {
            return;
        }
        self.shape = Some(shape);
        let window = o.as_weak();
        let look = move || {
            window.upgrade().map(|o| {
                o.window().with_winit_window(|w| {
                    let (n, p) = (native(w)?, mouse()?);
                    let at = w.outer_position().ok()?;
                    let (x, y) = (p.0 * scale - f64::from(at.x), p.1 * scale - f64::from(at.y));
                    let inside = |v: f64, from: i32, length: i32| v >= f64::from(from) && v < f64::from(from + length);
                    // Not while a button is down: a drag must not lose its window.
                    if NSEvent::pressedMouseButtons() == 0 {
                        n.setIgnoresMouseEvents(!(inside(x, shape.0, shape.2) && inside(y, shape.1, shape.3)));
                    }
                    Some(())
                })
            });
        };
        look();
        if shape.3 > 0 {
            self.look.borrow().start(TimerMode::Repeated, Duration::from_millis(50), look);
        } else {
            self.look.borrow().stop();
        }
    }
}
