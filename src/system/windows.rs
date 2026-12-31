//! Windows 10 and 11.

use super::{Area, OVERLAY};
use crate::Overlay;
use crate::config::Spoken;
use interprocess::local_socket::{GenericNamespaced, Listener, ListenerOptions, Stream, prelude::*};
use slint::ComponentHandle;
use slint::winit_030::{WinitWindowAccessor, winit};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, S_OK, SYSTEMTIME, WPARAM};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, FOLDERID_Documents, NIF_INFO, NIIF_NONE, NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, SHGetKnownFolderPath, SetWindowSubclass,
    Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW, STYLESTRUCT, SetWindowLongPtrW, WM_STYLECHANGING, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};
use winit::event_loop::EventLoopBuilder;
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

/// The translation engine asks its library `cpuinfo` about the processor. That one does not know Windows on ARM and leaves
/// this list of abilities out, so the program could not be put together. All zero: nothing special. It is never written,
/// and only read after a start of the library, which always fails there.
#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
#[used]
#[allow(non_upper_case_globals)]
static cpuinfo_isa: [u8; 256] = [0; 256];

pub const WINDOW_FONT: &str = "Segoe UI";
pub const VIETNAMESE_FONT: &str = "Segoe UI";

/// Without its own font, a language might get the shape that the characters have in another one.
pub fn font(spoken: Spoken) -> &'static str {
    match spoken {
        Spoken::Japanese => "Yu Gothic UI",
        Spoken::English => VIETNAMESE_FONT,
        Spoken::Korean => "Malgun Gothic",
        Spoken::Chinese => "Microsoft YaHei UI",
    }
}

/// Lets the program write to the command line it was started from: a program with windows does not do it by itself.
pub fn command_line() {
    // SAFETY: fails without harm when there is none.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

pub fn prepare() {}

/// Windows gets big pieces of memory back at once.
pub fn give_memory_back() {}

pub fn prepare_events<T: 'static>(_: &mut EventLoopBuilder<T>) {}

pub fn window(a: WindowAttributes, overlay: bool) -> WindowAttributes {
    if overlay { a.with_active(false).with_skip_taskbar(true) } else { a }
}

/// The user is placing the subtitles.
static MOVABLE: AtomicBool = AtomicBool::new(false);

fn handle(w: &Window) -> Option<HWND> {
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
        _ => None,
    }
}

/// The subtitles are transparent, let the mouse through and never take the keyboard.
pub fn before_drawing(w: &Window) {
    if let Some(h) = handle(w).filter(|_| w.title() == OVERLAY) {
        // SAFETY: our own window, on the thread that made it. The same function twice changes nothing.
        unsafe {
            SetWindowSubclass(h, Some(keep_style), 1, 0);
            refresh(h);
        }
    }
}

/// SAFETY: `h` is our own window.
unsafe fn refresh(h: HWND) {
    let old = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) };
    if old as u32 != wanted(old as u32) {
        unsafe { SetWindowLongPtrW(h, GWL_EXSTYLE, old) };
    }
}

fn wanted(style: u32) -> u32 {
    let style = style | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT;
    if MOVABLE.load(Ordering::Relaxed) { style & !WS_EX_TRANSPARENT } else { style }
}

/// winit writes the whole style again whenever it changes something.
unsafe extern "system" fn keep_style(h: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if message == WM_STYLECHANGING && w as i32 == GWL_EXSTYLE {
        // SAFETY: that is what comes with this message.
        let style = unsafe { &mut *(l as *mut STYLESTRUCT) };
        style.styleNew = wanted(style.styleNew);
    }
    unsafe { DefSubclassProc(h, message, w, l) }
}

pub fn started() {}

fn variable(name: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(std::env::temp_dir, PathBuf::from)
}

pub fn settings() -> PathBuf {
    variable("APPDATA")
}

pub fn data() -> PathBuf {
    variable("LOCALAPPDATA")
}

/// For what the program remembers by itself.
pub fn state() -> PathBuf {
    data()
}

pub fn documents() -> PathBuf {
    let mut path = std::ptr::null_mut();
    // SAFETY: gives a text that ends with 0, which has to be freed also after a failure.
    unsafe {
        let found = SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut path) == S_OK;
        let text = if found { String::from_utf16_lossy(std::slice::from_raw_parts(path, (0..).take_while(|i| *path.add(*i) != 0).count())) } else { String::new() };
        CoTaskMemFree(path.cast());
        if text.is_empty() { variable("USERPROFILE") } else { text.into() }
    }
}

/// `2026-12-31 08:41`
pub fn now() -> String {
    let mut t = SYSTEMTIME::default();
    // SAFETY: only writes the time.
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

pub fn is_vietnamese() -> bool {
    // The lower ten bits are the language, the others the country.
    // SAFETY: only returns a number.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x2a }
}

/// Belongs to the icon.
static TRAY: AtomicIsize = AtomicIsize::new(0);

pub fn tray_window(h: HWND) {
    TRAY.store(h as isize, Ordering::Relaxed);
}

/// A message of the desktop, for when the window is closed.
pub fn notify(title: String, text: String) {
    let window = TRAY.load(Ordering::Relaxed) as HWND;
    if window.is_null() {
        return;
    }
    // The number of the icon is a secret of tray-icon, but it counts from the start.
    let known = |id: &u32| {
        let place = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: window, uID: *id, ..Default::default() };
        // SAFETY: only asks where the icon is.
        unsafe { Shell_NotifyIconGetRect(&place, &mut Default::default()) == S_OK }
    };
    let Some(id) = (0..16).find(known) else { return };
    let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: id, uFlags: NIF_INFO, dwInfoFlags: NIIF_NONE, ..Default::default() };
    // The last place stays 0.
    n.szInfoTitle.iter_mut().take(63).zip(title.encode_utf16()).for_each(|(to, c)| *to = c);
    n.szInfo.iter_mut().take(255).zip(text.encode_utf16()).for_each(|(to, c)| *to = c);
    // SAFETY: everything in it is complete.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &n) };
}

/// Where the mouse is, and whether the subtitles take it. Transparent places never do.
#[derive(Default)]
pub struct Mouse;

impl Mouse {
    pub fn on_screen(&self) -> Option<(i32, i32)> {
        let mut p = POINT::default();
        // SAFETY: only writes the place.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    pub fn forget(&mut self) {}

    /// The mouse goes through to what is behind, except in this part of the window.
    pub fn only(&mut self, o: &Overlay, shape: Area) {
        MOVABLE.store(shape.3 > 0, Ordering::Relaxed);
        o.window().with_winit_window(before_drawing);
    }
}

/// How a second `jimaku` talks to the running one.
pub struct Control(Listener);

fn pipe() -> String {
    format!("jimaku-{}", std::env::var("USERNAME").unwrap_or_default())
}

/// Asks the running program. None: there is none.
pub fn ask(command: &str) -> Option<String> {
    let mut s = Stream::connect(pipe().to_ns_name::<GenericNamespaced>().ok()?).ok()?;
    writeln!(s, "{command}").ok()?;
    let mut answer = String::new();
    BufReader::new(s).read_line(&mut answer).ok()?;
    Some(answer.trim().into())
}

impl Control {
    pub fn open() -> Result<Control, String> {
        let name = pipe().to_ns_name::<GenericNamespaced>();
        name.and_then(|n| ListenerOptions::new().name(n).create_sync()).map(Control).map_err(|e| e.to_string())
    }

    /// `answer` gets every command, and what to do with the answer.
    pub fn serve(&self, answer: impl Fn(String, Box<dyn FnOnce(String) + Send>)) {
        for s in self.0.incoming().flatten() {
            let (mut s, mut command) = (BufReader::new(s), String::new());
            if s.read_line(&mut command).is_ok() {
                answer(command, Box::new(move |text| drop(writeln!(s.get_mut(), "{text}"))));
            }
        }
    }

    pub fn close() {}
}
