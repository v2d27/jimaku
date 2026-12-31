//! Linux: the StatusNotifierItem protocol.
//!
//! Ubuntu opens the menu on a left click too. The small extension in `packaging/gnome-extension` changes that.

use super::{Event, SIZE, Tray, icon, send};
use crate::config::Spoken;
use crate::i18n::tr;
use ksni::blocking::TrayMethods;
use ksni::menu::{RadioGroup, RadioItem, StandardItem, Submenu};
use ksni::{Icon, MenuItem};

pub struct Handle(ksni::blocking::Handle<Tray>);

impl Handle {
    pub fn start(t: Tray) -> Result<Handle, String> {
        t.assume_sni_available(true).spawn().map(Handle).map_err(|e| e.to_string())
    }

    pub fn change(&self, new: Tray) {
        self.0.update(move |t| *t = new);
    }

    pub fn end(self) {
        self.0.shutdown().wait();
    }
}

fn item(label: &str, e: Event) -> MenuItem<Tray> {
    StandardItem { label: label.replace('_', "__"), activate: Box::new(move |_, _| send(e)), ..Default::default() }.into()
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "jimaku".into()
    }
    fn title(&self) -> String {
        "Jimaku".into()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        let mut data = icon(self.state);
        // Alpha comes first here.
        data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.rotate_right(1));
        vec![Icon { width: SIZE as i32, height: SIZE as i32, data }]
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: "Jimaku".into(), description: self.text(), ..Default::default() }
    }
    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        send(Event::Toggle);
    }
    fn secondary_activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        send(Event::Toggle);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let languages = RadioGroup {
            selected: self.spoken as usize,
            select: Box::new(|_, i, _| send(Event::Spoken(Spoken::ALL[i.min(3)]))),
            options: Spoken::ALL.map(|s| RadioItem { label: s.name(), ..Default::default() }).into(),
        };
        vec![
            item(&self.text(), Event::Toggle),
            Submenu { label: tr("Language spoken"), submenu: vec![languages.into()], ..Default::default() }.into(),
            MenuItem::Separator,
            item(&tr("Open Jimaku"), Event::Open),
            item(&tr("Transcript"), Event::Transcript),
            MenuItem::Separator,
            item(&tr("Quit Jimaku"), Event::Quit),
        ]
    }
}
