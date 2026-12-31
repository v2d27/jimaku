//! The subtitles on the screen: which sentences come, stay and go, and the window they are in.
//!
//! The window keeps its size while the sentences move inside, because X11 changes size, place and picture of a window one
//! after the other, which can be seen.

use crate::config::{Look, Place};
use crate::system::Mouse;
use crate::{LookView, Overlay, ScreenLine};
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, Model, ModelRc, PhysicalPosition, PhysicalSize, VecModel};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// All movements in `ui/overlay.slint` are over after this time.
pub const MOVING: Duration = Duration::from_millis(300);

thread_local! {
    /// The next window is the one with the subtitles, see `main.rs`.
    pub static NEXT_IS_OVERLAY: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: u64,
    pub original: String,
    pub vietnamese: String,
}

/// The sentences in the window. Each keeps its row for its whole life, so that it can move.
#[derive(Default)]
struct Rows {
    model: Rc<VecModel<ScreenLine>>,
    /// For every row the sentence, and since when it is leaving.
    known: Vec<(u64, Option<Instant>)>,
}

impl Rows {
    fn show(&mut self, new: Vec<Row>, now: Instant) {
        for i in 0..self.known.len() {
            let (id, leaving) = &mut self.known[i];
            if leaving.is_none() && !new.iter().any(|r| r.id == *id) {
                *leaving = Some(now);
                if let Some(old) = self.model.row_data(i) {
                    self.model.set_row_data(i, ScreenLine { leaving: true, ..old });
                }
            }
        }
        // From the newest to the oldest: a sentence that is not there yet comes right before the one after it.
        let mut at = self.known.len();
        for row in new.into_iter().rev() {
            let line = ScreenLine { original: row.original.into(), vietnamese: row.vietnamese.into(), leaving: false };
            if let Some(i) = self.known.iter().position(|(id, _)| *id == row.id) {
                self.known[i].1 = None;
                if self.model.row_data(i).as_ref() != Some(&line) {
                    self.model.set_row_data(i, line);
                }
                at = i;
            } else {
                self.known.insert(at, (row.id, None));
                self.model.insert(at, line);
            }
        }
    }

    /// Removes what has left. Returns whether something is still leaving.
    fn settle(&mut self, now: Instant) -> bool {
        for i in (0..self.known.len()).rev() {
            if self.known[i].1.is_some_and(|since| now.duration_since(since) >= MOVING) {
                self.known.remove(i);
                self.model.remove(i);
            }
        }
        self.known.iter().any(|(_, leaving)| leaving.is_some())
    }
}

/// Position and size of the main screen in pixels.
pub type Screen = (PhysicalPosition, PhysicalSize);

/// None while the window does not exist.
pub fn main_screen(w: &slint::Window) -> Option<Screen> {
    let m = w.with_winit_window(|w| w.primary_monitor().or_else(|| w.available_monitors().next())).flatten()?;
    Some((PhysicalPosition::new(m.position().x, m.position().y), PhysicalSize::new(m.size().width, m.size().height)))
}

#[derive(Default)]
pub struct Subtitles {
    window: Option<Overlay>,
    rows: Rows,
    /// As last seen by any window of the program.
    pub screen: Option<Screen>,
    look: Option<Look>,
    /// Height of the window.
    tall: i32,
    mouse: Mouse,
    movable: bool,
    /// While the user moves the subtitles: where the mouse and the window were at first, and where the window goes.
    drag: Option<Drag>,
}

struct Drag {
    mouse: (i32, i32),
    window: PhysicalPosition,
    now: Option<PhysicalPosition>,
}

impl Subtitles {
    /// Call `settle` after `MOVING` when this returns true.
    pub fn show(&mut self, rows: Vec<Row>, look: &Look, view: LookView, movable: bool, connect: impl FnOnce(&Overlay)) -> bool {
        self.rows.show(rows, Instant::now());
        if self.rows.known.is_empty() {
            return false;
        }
        self.movable = movable;
        NEXT_IS_OVERLAY.set(true);
        if self.window.is_none()
            && let Ok(o) = Overlay::new()
        {
            o.set_lines(ModelRc::from(self.rows.model.clone()));
            connect(&o);
            self.window = Some(o);
        }
        let new_look = self.look.as_ref() != Some(look);
        if new_look {
            self.look = Some(look.clone());
            self.tall = 0;
        }
        if let Some(o) = &self.window {
            if new_look {
                o.set_look(view);
                o.set_top(look.place == Place::Top);
            }
            let shown = o.window().is_visible();
            if new_look || !shown {
                self.place();
            }
            if !shown && let Some(o) = &self.window {
                let _ = o.show();
            }
        }
        NEXT_IS_OVERLAY.set(false);
        self.mouse();
        true
    }

    /// Everything has arrived where it belongs. Returns whether it has to be called again.
    pub fn settle(&mut self) -> bool {
        let again = self.rows.settle(Instant::now());
        let Some(o) = &self.window else { return false };
        if self.rows.known.is_empty() {
            // No window at all instead of an empty one: costs nothing and is in nobody's way.
            let _ = o.hide();
            self.mouse.forget();
            self.tall = 0;
            return false;
        }
        if self.needed() > self.tall {
            self.place();
        }
        self.mouse();
        again
    }

    fn needed(&self) -> i32 {
        self.window.as_ref().map_or(0, |o| (o.get_needed() * o.window().scale_factor()).ceil() as i32)
    }

    /// Size and position on the main screen.
    fn place(&mut self) {
        if self.drag.is_some() {
            return;
        }
        let (Some(o), Some(look)) = (&self.window, &self.look) else { return };
        // Slint creates the window a moment after `show`, but it takes size and place along from before.
        self.screen = main_screen(o.window()).or(self.screen);
        let Some((corner, area)) = self.screen else { return };
        let (area_w, area_h, scale) = (area.width as i32, area.height as i32, o.window().scale_factor());
        let width = area_w * look.width / 100;
        self.tall = self.tall.max(usual_height(look, scale)).max(self.needed()).min(area_h);
        let margin = area_h * look.margin / 100;
        let (x, y) = match look.place {
            Place::Bottom => (corner.x + (area_w - width) / 2, corner.y + area_h - margin - self.tall),
            Place::Top => (corner.x + (area_w - width) / 2, corner.y + margin),
            // Never completely outside, for example after a screen was unplugged.
            Place::Free => (
                (look.x - width / 2).clamp(corner.x - width / 2, corner.x + area_w - width / 2),
                look.y.clamp(corner.y + 60, corner.y + area_h) - self.tall,
            ),
        };
        o.set_wide(width as f32 / scale);
        let size = PhysicalSize::new(width as u32, self.tall as u32);
        if o.window().size() != size {
            o.window().set_size(size);
        }
        if o.window().position() != PhysicalPosition::new(x, y) {
            o.window().set_position(PhysicalPosition::new(x, y));
        }
    }

    /// The mouse goes through to the video, except on the subtitles while the user is placing them.
    pub fn mouse(&mut self) {
        let needed = self.needed();
        let (Some(o), Some(look)) = (&self.window, &self.look) else { return };
        let width = o.window().size().width as i32;
        let shape = if self.movable {
            let y = if look.place == Place::Top { 0 } else { (self.tall - needed).max(0) };
            (0, y, width, needed.min(self.tall))
        } else {
            (0, 0, 0, 0)
        };
        self.mouse.only(o, shape);
    }

    /// The mouse was pressed on the subtitles.
    pub fn take(&mut self) {
        let (Some(o), Some(mouse)) = (&self.window, self.mouse.on_screen()) else { return };
        self.drag = Some(Drag { mouse, window: o.window().position(), now: None });
    }

    /// The window goes along with the mouse. Counted on the screen, because places in a moving window are always late.
    pub fn drag(&mut self) {
        let (Some(o), Some(mouse), Some(d)) = (&self.window, self.mouse.on_screen(), &mut self.drag) else { return };
        let now = PhysicalPosition::new(d.window.x + mouse.0 - d.mouse.0, d.window.y + mouse.1 - d.mouse.1);
        d.now = Some(now);
        o.window().set_position(now);
    }

    /// Ends the drag. Middle of the lower edge of the subtitles, if they were moved.
    pub fn dropped(&mut self) -> Option<(i32, i32)> {
        // Slint does not report the last step when the window has kept up with the mouse.
        self.drag();
        let d = self.drag.take()?;
        let at = d.now.filter(|now| *now != d.window)?;
        let o = self.window.as_ref()?;
        let size = o.window().size();
        let height = if o.get_top() { self.needed() } else { size.height as i32 };
        Some((at.x + size.width as i32 / 2, at.y + height))
    }
}

/// Room for long sentences, so that the window hardly ever has to grow: three lines of Vietnamese and two of the original each.
fn usual_height(look: &Look, scale: f32) -> i32 {
    let original = if look.original { look.size * look.original_size / 100 * 2 } else { 0 };
    ((look.lines * (20 + (look.size * 3 + original) * 3 / 2)) as f32 * scale) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(ids: &[u64]) -> Vec<Row> {
        ids.iter().map(|id| Row { id: *id, original: format!("ja{id}"), vietnamese: String::new() }).collect()
    }

    fn seen(r: &Rows) -> Vec<(String, bool)> {
        assert_eq!(r.model.row_count(), r.known.len());
        r.model.iter().map(|l| (l.original.to_string(), l.leaving)).collect()
    }

    #[test]
    fn a_new_sentence_comes_last_and_the_oldest_leaves() {
        let (mut r, t) = (Rows::default(), Instant::now());
        r.show(rows(&[1, 2]), t);
        r.show(rows(&[2, 3]), t);
        assert_eq!(seen(&r), [("ja1".into(), true), ("ja2".into(), false), ("ja3".into(), false)]);
        assert!(r.settle(t), "it is still moving");
        assert!(!r.settle(t + MOVING));
        assert_eq!(seen(&r), [("ja2".into(), false), ("ja3".into(), false)]);
        r.show(vec![], t);
        r.settle(t + MOVING);
        assert!(seen(&r).is_empty());
    }

    #[test]
    fn older_ones_come_back_before_the_newer_ones() {
        let (mut r, t) = (Rows::default(), Instant::now());
        r.show(rows(&[3]), t);
        r.show(rows(&[1, 2, 3]), t);
        assert_eq!(r.known.iter().map(|k| k.0).collect::<Vec<_>>(), [1, 2, 3]);
        // One that was leaving stays after all.
        r.show(rows(&[3]), t);
        r.show(rows(&[2, 3]), t);
        assert_eq!(seen(&r), [("ja1".into(), true), ("ja2".into(), false), ("ja3".into(), false)]);
    }
}
