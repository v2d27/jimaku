//! State on the UI thread: connects the window, the subtitles on the screen and the engine.

use crate::config::{self, Config, Place, Quality, Source, Spoken, Updates};
use crate::engine::{Engine, Update};
use crate::i18n::{self, tr, trf};
use crate::overlay::{self, Row};
use crate::subtitle::{Line, Subtitles, Talk};
use crate::system;
use crate::tray::{Event, State, Handle, Tray};
use crate::update::{self, Updates as Releases};
use crate::{Api, Dashboard, LineView, LookView, Overlay, TalkView, VERSION, models, store};
use slint::winit_030::WinitWindowAccessor;
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const APPEARANCE: i32 = 1;
const TRANSCRIPT: i32 = 3;
/// Sentences on the first page.
const LATEST: usize = 4;
/// Only so many of the last sentences are looked at after a change, see `show_late`.
const CHANGING: usize = 12;
/// The pages that About can open, in the order of its buttons.
const LINKS: [&str; 4] =
    ["https://github.com/v2d27", "https://github.com/v2d27/jimaku", "https://github.com/v2d27/jimaku/releases", "https://github.com/v2d27/jimaku/issues"];

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct Download {
    quality: Quality,
    stop: Arc<AtomicBool>,
}

struct App {
    config: Config,
    window: Dashboard,
    overlay: overlay::Subtitles,
    /// Tidies up after the sentences have moved.
    settle: Timer,
    /// None: this desktop has no place for it.
    tray: Option<Handle>,
    tray_shown: Tray,
    /// Said once: where the program is after its window was closed.
    told: bool,
    latest: Rc<VecModel<LineView>>,
    transcript: Rc<VecModel<LineView>>,
    talks: Rc<VecModel<TalkView>>,
    /// The conversation on the page Transcript, and how many of its first sentences are gone.
    open_talk: u64,
    open_dropped: usize,
    engine: Option<Engine>,
    /// Tells updates of an engine that was replaced from the ones of the current.
    round: u64,
    /// Added to the numbers of the engine, which start again at 0.
    first_id: u64,
    subtitles: Subtitles,
    hide: Timer,
    message: Timer,
    download: Option<Download>,
    fonts: Vec<String>,
    tab: i32,
    releases: Releases,
    /// Looks from time to time whether it is time to ask for a newer version.
    daily: Timer,
    asking: bool,
    /// Somebody asked, and there was no answer.
    no_answer: bool,
    upgrading: bool,
    /// The new version, to be started when this one ends, and its command.
    again: Option<(PathBuf, &'static str)>,
}

/// Runs later on the UI thread, so a callback never meets an `App` that is in use.
fn post(f: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        with(f);
    });
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn start(listen: bool) -> Result<(), String> {
    let (config, problem) = match Config::load(&Config::path()) {
        Ok(c) => (c, None),
        Err(e) => (Config::default(), Some(e)),
    };
    let window = Dashboard::new().map_err(|e| e.to_string())?;
    i18n::select(&config.language);
    connect(&window);
    let listen = listen || config.start_listening;
    let app = App {
        latest: Rc::default(),
        transcript: Rc::default(),
        talks: Rc::default(),
        open_talk: 0,
        open_dropped: 0,
        overlay: overlay::Subtitles::default(),
        settle: Timer::default(),
        tray: None,
        tray_shown: Tray::default(),
        told: false,
        engine: None,
        round: 0,
        first_id: 0,
        subtitles: Subtitles::kept_in(system::folder("XDG_STATE_HOME", system::state).join("transcripts")),
        hide: Timer::default(),
        message: Timer::default(),
        download: None,
        fonts: vec![],
        tab: 0,
        releases: Releases::load(),
        daily: Timer::default(),
        asking: false,
        no_answer: false,
        upgrading: false,
        again: None,
        window,
        config,
    };
    let w = &app.window;
    w.set_version(VERSION.into());
    w.set_windows(cfg!(windows));
    w.set_command(system::toggle_command().into());
    let (path, home) = (Config::path(), std::env::var("HOME").unwrap_or_default());
    let short = path.strip_prefix(&home).map_or(path.display().to_string(), |p| format!("~/{}", p.display()));
    w.set_config_path(short.into());
    w.set_latest(ModelRc::from(app.latest.clone()));
    w.set_transcript(ModelRc::from(app.transcript.clone()));
    w.set_talks(ModelRc::from(app.talks.clone()));
    app.show_settings();
    w.show().map_err(|e| e.to_string())?;
    let folder = app.subtitles.folder.clone();
    APP.set(Some(app));
    std::thread::spawn(move || {
        let found = folder.map_or(vec![], |f| store::list(&f));
        post(move |a| {
            a.subtitles.found(found);
            a.show_transcript(true);
        });
    });
    post(move |a| {
        // macOS wants the icon to come after everything else has started.
        a.tray_shown = a.icon(State::Off);
        a.tray = Handle::start(a.tray_shown.clone()).map_err(|e| eprintln!("jimaku: no icon: {e}")).ok();
        system::started();
        if let Some(p) = problem {
            // The file is only written after the next change, so it can still be corrected.
            a.say(&trf("Settings file has a mistake: {}", &[&p]), true);
        }
        if listen {
            a.listen(true);
        }
        // A copy that somebody has built is theirs to renew.
        if update::is_a_release(VERSION) {
            a.daily.start(slint::TimerMode::Repeated, Duration::from_secs(15 * 60), || post(App::look_for_update));
            a.look_for_update();
        }
    });
    Ok(())
}

/// Ends the engine before the program ends. Returns what to start then: a new version of this program.
pub fn stop() -> Option<(PathBuf, &'static str)> {
    with(|a| {
        a.engine = None;
        a.subtitles.finish();
        if let Some(t) = a.tray.take() {
            t.end();
        }
        if let Some(d) = &a.download {
            d.stop.store(true, Ordering::Relaxed);
        }
        a.again.take()
    })
    .flatten()
}

/// Commands of a second `jimaku`.
pub fn command(name: &str) -> String {
    with(|a| {
        match name {
            "open" => {
                a.open_window();
                return String::new();
            }
            "start" => a.listen(true),
            "stop" => a.listen(false),
            "toggle" => a.listen(a.engine.is_none()),
            "quit" => {
                let _ = slint::quit_event_loop();
                return String::new();
            }
            _ => {}
        }
        if a.engine.is_some() { "on".into() } else { "off".into() }
    })
    .unwrap_or_default()
}

pub fn tray_event(e: Event) {
    with(|a| match e {
        Event::Toggle => a.listen(a.engine.is_none()),
        Event::Spoken(s) => a.set("spoken", s as i32),
        Event::Open => a.open_window(),
        Event::Transcript => {
            a.window.set_tab(TRANSCRIPT);
            a.open_window();
        }
        Event::Quit => {
            let _ = slint::quit_event_loop();
        }
    });
}

fn connect(w: &Dashboard) {
    w.window().on_close_requested(|| {
        // While it listens, the icon at the top of the screen is enough. Somebody who has listened may want to go on.
        if with(|a| a.tray.is_some() && (a.engine.is_some() || a.newest_first().any(|t| !t.earlier))) == Some(true) {
            post(App::tell_where);
        } else {
            let _ = slint::quit_event_loop();
        }
        slint::CloseRequestResponse::HideWindow
    });
    w.on_copy_transcript(|| post(App::copy_transcript));
    let api = w.global::<Api>();
    api.on_toggle(|| post(|a| a.listen(a.engine.is_none())));
    api.on_page(|tab| post(move |a| a.open_page(tab)));
    api.on_set(|name, value| post(move |a| a.set(&name, value)));
    api.on_set_color(|name, color| post(move |a| a.set_color(&name, color)));
    api.on_set_font(|i| {
        post(move |a| {
            // The first one is the standard font.
            let font = if i > 0 { a.fonts.get(i as usize).cloned().unwrap_or_default() } else { String::new() };
            a.change(|c| c.look.font = font);
        });
    });
    api.on_download(|q| post(move |a| a.start_download(if q == 1 { Quality::Best } else { Quality::Light })));
    api.on_stop_download(|| {
        post(|a| {
            if let Some(d) = &a.download {
                d.stop.store(true, Ordering::Relaxed);
            }
        });
    });
    api.on_save_transcript(|kind| post(move |a| a.save_transcript(&kind)));
    api.on_open_talk(|i| {
        post(move |a| {
            let id = a.newest_first().nth(i as usize).map(|t| t.id);
            a.open_talk = id.unwrap_or(a.open_talk);
            a.say_problem();
            a.show_transcript(true);
        });
    });
    api.on_remove_talk(|| {
        post(|a| {
            a.subtitles.remove(a.open_talk, a.engine.is_some());
            a.say_problem();
            a.show_transcript(true);
            a.show_lines();
        });
    });
    api.on_upgrade(|| post(App::upgrade));
    api.on_look_for_update(|| post(|a| a.ask_github(true)));
    api.on_open_link(|i| {
        if let Some(l) = LINKS.get(i as usize) {
            system::open_page(l);
        }
    });
}

impl App {
    /// Every start is a new conversation.
    fn listen(&mut self, on: bool) {
        if on && !models::is_ready(self.config.spoken, self.config.quality) {
            self.open_window();
            self.say(&tr("The translation has to be downloaded first"), true);
        } else if on {
            self.open_talk = self.subtitles.begin(system::now(), self.config.spoken, Instant::now());
            self.start_engine();
        } else {
            self.engine = None;
            self.round += 1;
            self.subtitles.finish();
        }
        self.show_state(if self.engine.is_some() { State::Starting } else { State::Off });
        self.show_transcript(true);
        self.show_lines();
    }

    fn start_engine(&mut self) {
        self.engine = None;
        self.round += 1;
        self.first_id = self.subtitles.next_line;
        let (round, c) = (self.round, &self.config);
        self.engine = Some(Engine::start(&models::home(), c.spoken, c.source, c.quality, c.updates, move |u| post(move |a| a.update(round, u))));
    }

    fn icon(&self, state: State) -> Tray {
        Tray { state, spoken: self.config.spoken, vietnamese: i18n::active() }
    }

    fn show_state(&mut self, state: State) {
        self.window.set_state(state as i32);
        let new = self.icon(state);
        if new != self.tray_shown {
            if let Some(t) = &self.tray {
                t.change(new.clone());
            }
            self.tray_shown = new;
        }
    }

    fn open_window(&mut self) {
        self.window.window().set_minimized(false);
        let _ = self.window.show();
        self.window.window().with_winit_window(|w| w.focus_window());
    }

    fn tell_where(&mut self) {
        if std::mem::replace(&mut self.told, true) {
            return;
        }
        if self.engine.is_some() {
            system::notify(tr("Jimaku still listens"), if cfg!(windows) { tr("Use the icon next to the clock to stop it.") } else { tr("Use the icon at the top of the screen to stop it.") });
        } else {
            system::notify(tr("Jimaku is still open"), if cfg!(windows) { tr("Use the icon next to the clock to quit.") } else { tr("Use the icon at the top of the screen to quit.") });
        }
    }

    fn update(&mut self, round: u64, update: Update) {
        if round != self.round {
            return;
        }
        let (now, first) = (Instant::now(), self.first_id);
        match update {
            Update::Listening => return self.show_state(State::Listening),
            Update::Original { id, text, ago } => self.subtitles.original(first + id, text, now, Duration::from_secs_f32(ago.max(0.0))),
            Update::Vietnamese { id, text, done } => {
                self.subtitles.vietnamese(first + id, text, done, now);
                self.show_late(first + id);
            }
            Update::Failed(e) => {
                self.listen(false);
                if !self.window.window().is_visible() {
                    system::notify("Jimaku".into(), e.clone());
                }
                return self.say(&e, true);
            }
        }
        self.say_problem();
        self.show_transcript(false);
        self.show_lines();
    }

    /// Something is wrong with the files of the conversations.
    fn say_problem(&mut self) {
        if let Some(p) = self.subtitles.problem.take() {
            self.say(&trf("The conversation cannot be kept: {}", &[&p]), true);
        }
    }

    /// The translation of a sentence that had to wait for many others.
    fn show_late(&self, id: u64) {
        let Some(talk) = self.subtitles.talks.last().filter(|t| self.tab == TRANSCRIPT && self.open_talk == t.id) else { return };
        if let Some(i) = talk.lines.iter().rposition(|l| l.id == id)
            && i + CHANGING < talk.lines.len()
            && i < self.transcript.row_count()
        {
            self.transcript.set_row_data(i, line_view(talk, &talk.lines[i]));
        }
    }

    fn newest_first(&self) -> impl Iterator<Item = &Talk> {
        self.subtitles.talks.iter().rev().filter(|t| t.sentences > 0)
    }

    /// The page Transcript. `all`: another conversation than before may be open. Otherwise only its last sentences are
    /// looked at, because there can be thousands and this happens every second.
    fn show_transcript(&mut self, all: bool) {
        if self.tab != TRANSCRIPT {
            return;
        }
        if self.subtitles.talk(self.open_talk).is_none_or(|t| t.sentences == 0) {
            let newest = self.newest_first().next().map(|t| t.id);
            self.open_talk = newest.unwrap_or(0);
        }
        self.subtitles.open(self.open_talk);
        let talks: Vec<TalkView> = self
            .newest_first()
            .map(|t| TalkView {
                started: t.started.as_str().into(),
                about: trf("{}, sentences: {}", &[&t.spoken.name(), &t.sentences.to_string()]).into(),
                open: t.id == self.open_talk,
            })
            .collect();
        put(&self.talks, 0, talks);
        let Some(talk) = self.subtitles.talk(self.open_talk) else { return put(&self.transcript, 0, vec![]) };
        let from = if all {
            0
        } else {
            for _ in self.open_dropped..talk.dropped.min(self.open_dropped + self.transcript.row_count()) {
                self.transcript.remove(0);
            }
            self.transcript.row_count().saturating_sub(CHANGING)
        };
        self.open_dropped = talk.dropped;
        put(&self.transcript, from, talk.lines.iter().skip(from).map(|l| line_view(talk, l)).collect());
    }

    /// Brings the screen and the first page up to date.
    fn show_lines(&mut self) {
        let now = Instant::now();
        let latest = self.subtitles.talks.last().map_or(vec![], |t| self.subtitles.latest(LATEST).into_iter().map(|l| line_view(t, l)).collect());
        put(&self.latest, 0, latest);

        let look = &self.config.look;
        let hide = (look.hide_after > 0).then(|| Duration::from_secs(look.hide_after as u64));
        let mut rows: Vec<Row> = if self.engine.is_some() {
            let visible = self.subtitles.visible(look.lines as usize, hide, now);
            visible.into_iter().map(|l| Row { id: l.id, original: l.original.clone(), vietnamese: l.vietnamese.clone() }).collect()
        } else {
            vec![]
        };
        // Nothing would be visible of a sentence that is not translated yet.
        rows.retain(|l| look.original || !l.vietnamese.is_empty());
        let example = self.tab == APPEARANCE && self.window.window().is_visible();
        if example && rows.is_empty() {
            rows = examples(self.config.spoken, look.lines as usize);
        }
        if let Some(rest) = hide.filter(|_| !rows.is_empty() && !example).and_then(|h| self.subtitles.until_hidden(h, now)) {
            self.hide.start(slint::TimerMode::SingleShot, rest + Duration::from_millis(20), || post(App::show_lines));
        } else {
            self.hide.stop();
        }
        let view = self.look();
        self.overlay.screen = overlay::main_screen(self.window.window()).or(self.overlay.screen);
        if self.overlay.show(rows, &self.config.look, view, example, connect_overlay) {
            self.settle_later();
        }
    }

    fn settle_later(&mut self) {
        // A new window exists a moment later.
        post(|a| a.overlay.mouse());
        self.settle.start(slint::TimerMode::SingleShot, overlay::MOVING, || {
            post(|a| {
                if a.overlay.settle() {
                    a.settle_later();
                }
            });
        });
    }

    fn dropped(&mut self) {
        let Some((x, y)) = self.overlay.dropped() else { return };
        self.change(|c| {
            c.look.place = Place::Free;
            (c.look.x, c.look.y) = (x, y);
        });
    }

    fn look(&self) -> LookView {
        let l = &self.config.look;
        LookView {
            size: l.size as f32,
            color: paint(&l.color),
            weight: if l.bold { 700 } else { 400 },
            outline: l.outline,
            font: if l.font.is_empty() { system::VIETNAMESE_FONT } else { &l.font }.into(),
            original: l.original,
            original_font: system::font(self.config.spoken).into(),
            original_size: l.size as f32 * l.original_size as f32 / 100.0,
            original_color: paint(&l.original_color),
            background: paint(&l.background).with_alpha(l.opacity as f32 / 100.0),
        }
    }

    fn open_page(&mut self, tab: i32) {
        self.tab = tab;
        if tab == APPEARANCE && self.fonts.is_empty() {
            std::thread::spawn(|| {
                let fonts = fonts();
                post(move |a| {
                    a.fonts = fonts;
                    a.show_settings();
                });
            });
        }
        if tab == TRANSCRIPT {
            self.show_transcript(true);
        } else {
            put(&self.transcript, 0, vec![]);
            // Only the current conversation has to stay in memory.
            self.subtitles.open(0);
        }
        self.show_lines();
    }

    fn set(&mut self, name: &str, value: i32) {
        let on = value != 0;
        let before = self.config.clone();
        self.change(|c| match name {
            "spoken" => c.spoken = Spoken::ALL[value.clamp(0, 3) as usize],
            "source" => c.source = if on { Source::Microphone } else { Source::Computer },
            "updates" => c.updates = [Updates::Pauses, Updates::Normal, Updates::Fast][value.clamp(0, 2) as usize],
            "quality" => c.quality = if on { Quality::Best } else { Quality::Light },
            "language" => c.language = ["auto", "en", "vi"][value.clamp(0, 2) as usize].into(),
            "theme" => c.theme = if on { "light" } else { "dark" }.into(),
            "start_listening" => c.start_listening = on,
            "sidebar" => c.sidebar_collapsed = on,
            "check_updates" => c.check_updates = on,
            "place" => c.look.place = [Place::Bottom, Place::Top, Place::Free][value.clamp(0, 2) as usize],
            "margin" => c.look.margin = value,
            "width" => c.look.width = value,
            "lines" => c.look.lines = value,
            "hide_after" => c.look.hide_after = value,
            "size" => c.look.size = value,
            "bold" => c.look.bold = on,
            "outline" => c.look.outline = on,
            "original" => c.look.original = on,
            "original_size" => c.look.original_size = value,
            "opacity" => c.look.opacity = value,
            _ => {}
        });
        if name == "place" && value == 2 && before.look.place != Place::Free {
            // Starts from where the subtitles are now.
            self.config.look.place = before.look.place;
            self.show_lines();
            self.dropped();
        }
        if name == "language" {
            i18n::select(&self.config.language);
            self.show_settings();
            self.show_state(self.tray_shown.state);
            self.show_transcript(true);
        }
        let c = &self.config;
        if c.spoken != before.spoken {
            // Another language is another conversation. Without its models, the page offers to download them.
            let on = self.engine.is_some();
            if on {
                self.listen(false);
            }
            if on && models::is_ready(self.config.spoken, self.config.quality) {
                self.listen(true);
            }
            self.show_state(self.tray_shown.state);
        } else if self.engine.is_some() && (c.source, c.updates, c.quality) != (before.source, before.updates, before.quality) {
            // The same conversation goes on.
            if models::is_ready(c.spoken, c.quality) {
                self.start_engine();
                self.show_state(State::Starting);
            } else {
                self.listen(false);
            }
        }
    }

    fn set_color(&mut self, name: &str, color: Color) {
        let text = format!("#{:02x}{:02x}{:02x}", color.red(), color.green(), color.blue());
        self.change(|c| match name {
            "color" => c.look.color = text,
            "original_color" => c.look.original_color = text,
            _ => c.look.background = text,
        });
    }

    /// Every change is saved and shown at once.
    fn change(&mut self, f: impl FnOnce(&mut Config)) {
        f(&mut self.config);
        if let Err(e) = self.config.save(&Config::path()) {
            self.say(&e, true);
        }
        self.show_settings();
        self.show_lines();
    }

    fn show_settings(&self) {
        let (w, c, l) = (&self.window, &self.config, &self.config.look);
        w.set_font(if i18n::active() { system::VIETNAMESE_FONT } else { system::WINDOW_FONT }.into());
        w.set_dark(c.theme != "light");
        w.set_spoken(c.spoken as i32);
        w.set_source(c.source as i32);
        w.set_updates(c.updates as i32);
        w.set_quality(c.quality as i32);
        w.set_light_ready(models::is_ready(c.spoken, Quality::Light));
        w.set_best_ready(models::is_ready(c.spoken, Quality::Best));
        w.set_light_size(size(models::to_download(c.spoken, Quality::Light)));
        w.set_best_size(size(models::to_download(c.spoken, Quality::Best)));
        w.set_loading(self.download.as_ref().map_or(-1, |d| d.quality as i32));
        w.set_size(l.size);
        w.set_bold(l.bold);
        w.set_outline(l.outline);
        w.set_ink(paint(&l.color));
        w.set_original(l.original);
        w.set_original_size(l.original_size);
        w.set_original_color(paint(&l.original_color));
        w.set_back(paint(&l.background));
        w.set_opacity_percent(l.opacity);
        w.set_lines(l.lines);
        w.set_wide(l.width);
        w.set_place(l.place as i32);
        w.set_margin(l.margin);
        w.set_hide_after(l.hide_after);
        let mut fonts: Vec<SharedString> = self.fonts.iter().map(Into::into).collect();
        match fonts.first_mut() {
            Some(first) => *first = tr("Standard font").into(),
            None => fonts.push(if l.font.is_empty() { tr("Standard font") } else { l.font.clone() }.into()),
        }
        w.set_fonts(ModelRc::new(VecModel::from(fonts)));
        w.set_font_index(self.fonts.iter().position(|f| *f == l.font).unwrap_or(0) as i32);
        w.set_language(match c.language.as_str() {
            "en" => 1,
            "vi" => 2,
            _ => 0,
        });
        w.set_theme(i32::from(c.theme == "light"));
        w.set_start_listening(c.start_listening);
        w.set_collapsed(c.sidebar_collapsed);
        self.show_update();
    }

    /// Once a day.
    fn look_for_update(&mut self) {
        if self.config.check_updates && self.releases.due() {
            self.ask_github(false);
        }
    }

    fn ask_github(&mut self, by_hand: bool) {
        if std::mem::replace(&mut self.asking, true) {
            return;
        }
        self.releases.start();
        self.no_answer = false;
        self.show_update();
        std::thread::spawn(move || {
            let answer = update::latest();
            post(move |a| {
                a.asking = false;
                match answer {
                    Ok(latest) => a.releases.found(latest),
                    // Often there is just no connection; it is tried again later.
                    Err(e) => {
                        a.no_answer = by_hand;
                        eprintln!("jimaku: no answer about new versions: {e}");
                    }
                }
                a.show_update();
            });
        });
    }

    fn show_update(&self) {
        let (w, newer) = (&self.window, self.releases.newer_than(VERSION));
        w.set_check_updates(self.config.check_updates);
        w.set_newer(newer.is_some());
        w.set_asking(self.asking);
        w.set_upgrading(self.upgrading);
        let state = match (newer, self.releases.last()) {
            _ if self.asking => tr("Asking GitHub…"),
            _ if self.no_answer => tr("GitHub did not answer. Is there a connection?"),
            (Some(v), _) => trf("Version {} is available.", &[v]),
            (None, None) => tr("Not checked yet."),
            (None, Some((_, v))) if !update::is_a_release(VERSION) => trf("Built from the source code. The newest release is {}.", &[v]),
            _ => tr("This is the newest version."),
        };
        w.set_update_state(state.into());
        let when = |hours: u64| if hours == 0 { tr("Last checked: less than an hour ago") } else { trf("Last checked: {} hours ago", &[&hours.to_string()]) };
        w.set_update_checked(self.releases.last().map_or(String::new(), |(hours, _)| when(hours)).into());
    }

    fn upgrade(&mut self) {
        let Some(release) = self.releases.newer_than(VERSION).map(String::from) else { return };
        if std::mem::replace(&mut self.upgrading, true) {
            return;
        }
        self.show_update();
        std::thread::spawn(move || {
            let result = update::install(&release);
            post(move |a| {
                a.upgrading = false;
                match result {
                    // The conversation is in its file. The new version goes on listening with another one.
                    Ok(path) => {
                        a.again = Some((path, if a.engine.is_some() { "start" } else { "open" }));
                        let _ = slint::quit_event_loop();
                    }
                    Err(e) => {
                        eprintln!("jimaku: upgrade: {e}");
                        a.say(&trf("The upgrade did not work: {}", &[e.lines().last().unwrap_or_default()]), true);
                    }
                }
                a.show_update();
            });
        });
    }

    fn start_download(&mut self, quality: Quality) {
        if self.download.is_some() {
            return;
        }
        let (spoken, stop) = (self.config.spoken, Arc::new(AtomicBool::new(false)));
        self.download = Some(Download { quality, stop: stop.clone() });
        self.window.set_progress(0.0);
        self.show_settings();
        std::thread::spawn(move || {
            let result = models::download(spoken, quality, &stop, |p| post(move |a| a.window.set_progress(p)));
            post(move |a| {
                a.download = None;
                match result {
                    Ok(()) => a.say(&tr("Downloaded"), false),
                    Err(e) => a.say(&e, !stop.load(Ordering::Relaxed)),
                }
                a.show_settings();
            });
        });
    }

    fn copy_transcript(&mut self) {
        let Some(talk) = self.subtitles.talk(self.open_talk) else { return };
        self.window.invoke_copy(talk.text().into());
        self.say(&tr("Copied"), false);
    }

    /// `kind`: srt or md
    fn save_transcript(&mut self, kind: &str) {
        let Some(talk) = self.subtitles.talk(self.open_talk) else { return };
        let text = if kind == "md" { talk.markdown(&tr("Transcript")) } else { talk.srt() };
        let folder = system::documents();
        let path = unused(&folder, &format!("Jimaku {}", talk.started.replace(':', ".")), kind);
        match std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, text)) {
            Ok(()) => self.say(&trf("Saved: {}", &[&path.display().to_string()]), false),
            Err(e) => self.say(&format!("{}: {e}", path.display()), true),
        }
    }

    /// A line at the top of the window for some seconds.
    fn say(&mut self, text: &str, bad: bool) {
        self.window.set_message(text.into());
        self.window.set_message_bad(bad);
        self.message.start(slint::TimerMode::SingleShot, Duration::from_secs(if bad { 15 } else { 6 }), || post(|a| a.window.set_message("".into())));
    }
}

fn line_view(talk: &Talk, l: &Line) -> LineView {
    LineView { time: talk.at(l).into(), original: l.original.as_str().into(), vietnamese: l.vietnamese.as_str().into(), font: system::font(talk.spoken).into(), done: l.done }
}

fn connect_overlay(o: &Overlay) {
    o.on_taken(|| post(|a| a.overlay.take()));
    o.on_dragged(|| post(|a| a.overlay.drag()));
    o.on_dropped(|| post(App::dropped));
}

/// A file name that is still free, so that nothing gets overwritten.
fn unused(folder: &std::path::Path, name: &str, kind: &str) -> std::path::PathBuf {
    let names = std::iter::once(format!("{name}.{kind}")).chain((2..1000).map(|i| format!("{name} ({i}).{kind}")));
    names.map(|n| folder.join(n)).find(|p| !p.exists()).unwrap_or_else(|| folder.join(format!("{name}.{kind}")))
}

/// Replaces the rows after `from`. Changes only those that are different, so the rest is not drawn again.
fn put<T: Clone + PartialEq + 'static>(model: &VecModel<T>, from: usize, rows: Vec<T>) {
    while model.row_count() > from + rows.len() {
        model.remove(model.row_count() - 1);
    }
    for (i, row) in rows.into_iter().enumerate() {
        match model.row_data(from + i) {
            Some(old) if old == row => {}
            Some(_) => model.set_row_data(from + i, row),
            None => model.push(row),
        }
    }
}

fn examples(spoken: Spoken, count: usize) -> Vec<Row> {
    // The same sentences as in `Spoken`, and at last in Vietnamese.
    const TEXTS: [[&str; 5]; 5] = [
        ["おはようございます。", "Good morning.", "좋은 아침입니다.", "早上好。", "Chào buổi sáng."],
        ["今日はいい天気ですね。", "Nice weather today.", "오늘 날씨가 좋네요.", "今天天气真好。", "Hôm nay trời đẹp nhỉ."],
        ["一緒に散歩しませんか。", "Would you like to go for a walk with me?", "같이 산책할까요?", "要一起去散步吗？", "Bạn có muốn đi dạo cùng tôi không?"],
        ["駅の前で会いましょう。", "Let's meet in front of the station.", "역 앞에서 만나요.", "我们在车站前见吧。", "Hẹn gặp nhau trước nhà ga nhé."],
        ["字幕はこのように表示されます。", "This is how the subtitles look.", "자막은 이렇게 보입니다.", "字幕会这样显示。", "Phụ đề sẽ hiển thị như thế này."],
    ];
    // Numbers that no real sentence has.
    let rows = (0u64..).zip(TEXTS).map(|(i, t)| Row { id: u64::MAX - 5 + i, original: t[spoken as usize].into(), vietnamese: t[4].into() });
    rows.skip(TEXTS.len() - count.min(TEXTS.len())).collect()
}

fn paint(text: &str) -> Color {
    let (r, g, b) = config::color(text).unwrap_or((255, 255, 255));
    Color::from_rgb_u8(r, g, b)
}

/// Megabytes, or gigabytes with one digit.
fn size(bytes: u64) -> SharedString {
    if bytes >= 1_000_000_000 { format!("{:.1} GB", bytes as f64 / 1e9) } else { format!("{} MB", bytes.div_ceil(1_000_000)) }.into()
}

/// Fonts that can write Vietnamese. The first place is for the standard one.
fn fonts() -> Vec<String> {
    let mut fonts: Vec<String> = system::fonts().into_iter().filter(|f| !f.starts_with('.')).collect();
    fonts.sort();
    fonts.dedup();
    fonts.insert(0, String::new());
    fonts
}
