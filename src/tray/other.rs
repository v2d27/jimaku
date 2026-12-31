//! macOS and Windows.

use super::{Event, SIZE, State, Tray, icon, send};
use crate::config::Spoken;
use crate::i18n::tr;
use std::cell::RefCell;
use std::sync::Arc;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub struct Handle {
    icon: TrayIcon,
    shown: RefCell<Tray>,
}

/// Names of the menu entries.
fn event(id: &str) -> Option<Event> {
    Some(match id {
        "toggle" => Event::Toggle,
        "open" => Event::Open,
        "transcript" => Event::Transcript,
        "quit" => Event::Quit,
        _ => Event::Spoken(*Spoken::ALL.get(id.parse::<usize>().ok()?)?),
    })
}

fn menu(t: &Tray) -> Result<Menu, tray_icon::menu::Error> {
    let item = |id: &str, text: &str| MenuItem::with_id(id, tr(text), true, None);
    let languages = Submenu::new(tr("Language spoken"), true);
    for (i, s) in Spoken::ALL.into_iter().enumerate() {
        languages.append(&CheckMenuItem::with_id(i.to_string(), s.name(), true, s == t.spoken, None))?;
    }
    let menu = Menu::new();
    menu.append(&MenuItem::with_id("toggle", t.text(), true, None))?;
    menu.append(&languages)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&item("open", "Open Jimaku"))?;
    menu.append(&item("transcript", "Transcript"))?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&item("quit", "Quit Jimaku"))?;
    Ok(menu)
}

fn show(place: &TrayIcon, state: State) {
    let picture = Icon::from_rgba(icon(state), SIZE as u32, SIZE as u32).ok();
    // Only the shape counts: the bar gives it the right colour.
    #[cfg(target_os = "macos")]
    let _ = place.set_icon_templated(picture);
    #[cfg(windows)]
    let _ = place.set_icon(picture);
}

impl Handle {
    pub fn start(t: Tray) -> Result<Handle, String> {
        TrayIconEvent::set_event_handler(Some(|e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                send(Event::Toggle);
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(|e: MenuEvent| {
            if let Some(e) = event(e.id().as_ref()) {
                send(e);
            }
        })));
        let menu = menu(&t).map_err(|e| e.to_string())?;
        let icon = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip(t.tip()).build().map_err(|e| e.to_string())?;
        show(&icon, t.state);
        #[cfg(windows)]
        crate::system::tray_window(icon.window_handle());
        Ok(Handle { icon, shown: RefCell::new(t) })
    }

    pub fn change(&self, new: Tray) {
        let old = self.shown.replace(new.clone());
        if old.state != new.state {
            show(&self.icon, new.state);
        }
        let _ = self.icon.set_tooltip(Some(new.tip()));
        if let Ok(m) = menu(&new) {
            self.icon.set_menu(Some(Box::new(m)));
        }
    }

    pub fn end(self) {}
}

impl Tray {
    fn tip(&self) -> String {
        format!("Jimaku: {}", self.text())
    }
}
