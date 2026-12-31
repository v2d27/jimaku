//! The icon in the bar of the desktop: shows whether Jimaku listens, starts and stops it, and has a menu.

#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "other.rs")]
mod this;

pub use this::Handle;

use crate::config::Spoken;
use crate::i18n::tr;

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Toggle,
    Spoken(Spoken),
    Open,
    Transcript,
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Off,
    Starting,
    Listening,
}

/// Everything that the icon and its menu show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tray {
    pub state: State,
    pub spoken: Spoken,
    /// Makes the menu change together with the language.
    pub vietnamese: bool,
}

const SIZE: usize = 48;
/// The icon of the program.
const SHAPE: &str = include_str!("../../ui/icon.svg");

fn send(e: Event) {
    let _ = slint::invoke_from_event_loop(move || crate::app::tray_event(e));
}

impl Tray {
    fn text(&self) -> String {
        if self.state == State::Off { tr("Start listening") } else { tr("Stop listening") }
    }
}

/// Faint while off, with a dot while listening. Red, green, blue and alpha. White like the other icons there, but on
/// Windows the bar can be white too, so there it keeps the colour of the program.
fn icon(state: State) -> Vec<u8> {
    let svg = SHAPE.replacen("<svg ", &format!("<svg width=\"{SIZE}\" height=\"{SIZE}\" "), 1);
    let picture = slint::Image::load_from_svg_data(svg.as_bytes()).ok().and_then(|i| i.to_rgba8());
    let shape: Vec<u8> = picture.filter(|p| p.width() as usize == SIZE && p.height() as usize == SIZE).map_or(vec![0; SIZE * SIZE], |p| p.as_slice().iter().map(|p| p.a).collect());
    let colour = if cfg!(windows) { [0x4a, 0x90, 0xd0] } else { [255; 3] };
    let dot = match state {
        State::Off => None,
        State::Starting => Some([0xff, 0xb4, 0x3d]),
        State::Listening => Some([0x3e, 0xcf, 0x8e]),
    };
    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    for (i, alpha) in shape.into_iter().enumerate() {
        let (x, y) = ((i % SIZE) as f32 + 0.5, (i / SIZE) as f32 + 0.5);
        // The dot with a gap around it, at the upper right corner.
        let far = ((x - 38.0).powi(2) + (y - 11.0).powi(2)).sqrt();
        let part = |radius: f32| (radius + 0.5 - far).clamp(0.0, 1.0);
        let (c, a) = match dot {
            Some(dot) if part(9.0) > 0.0 => (dot, part(9.0) * 255.0),
            Some(_) => (colour, f32::from(alpha) * (1.0 - part(12.0))),
            None => (colour, f32::from(alpha) * 0.6),
        };
        data.extend([c[0], c[1], c[2], a as u8]);
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_its_own_icon() {
        let [off, starting, on] = [State::Off, State::Starting, State::Listening].map(icon);
        assert_eq!(off.len(), SIZE * SIZE * 4);
        assert!(off != starting && starting != on);
        // Not only the dot: the shape is there too, and nothing around it.
        let seen = off.chunks(4).filter(|p| p[3] > 100).count();
        assert!((200..1200).contains(&seen), "{seen}");
        assert_eq!(off[3], 0);
    }
}
