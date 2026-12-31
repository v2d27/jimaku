//! Jimaku: live Vietnamese subtitles for Japanese, English, Korean and Chinese speech.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod config;
mod cutter;
mod engine;
mod i18n;
mod models;
mod overlay;
mod sentences;
mod slower;
mod sound;
mod store;
mod subtitle;
mod system;
mod translate;
mod tray;
mod update;

use system::Control;

slint::include_modules!();

pub const VERSION: &str = env!("JIMAKU_VERSION");
/// Before another command: the old version is just ending.
pub const AFTER_UPGRADE: &str = "after-upgrade";
const HELP: &str = "Live Vietnamese subtitles for Japanese, English, Korean and Chinese speech.

  jimaku            open the window
  jimaku start      start the subtitles
  jimaku stop       stop them
  jimaku toggle     start or stop, for a keyboard shortcut
  jimaku status     on or off
  jimaku quit       end the program";

fn serve(control: &Control) {
    control.serve(|command, answer| {
        let _ = slint::invoke_from_event_loop(move || answer(app::command(command.trim())));
    });
}

struct Handler;

impl slint::winit_030::CustomApplicationHandler for Handler {
    fn resumed(&mut self, event_loop: &slint::winit_030::winit::event_loop::ActiveEventLoop) -> slint::winit_030::EventResult {
        // Without this, winit asks for every mouse movement and key press of the whole desktop.
        event_loop.listen_device_events(slint::winit_030::winit::event_loop::DeviceEvents::Never);
        slint::winit_030::EventResult::Propagate
    }

    fn window_event(
        &mut self,
        _event_loop: &slint::winit_030::winit::event_loop::ActiveEventLoop,
        _id: slint::winit_030::winit::window::WindowId,
        window: Option<&slint::winit_030::winit::window::Window>,
        _slint: Option<&slint::Window>,
        event: &slint::winit_030::winit::event::WindowEvent,
    ) -> slint::winit_030::EventResult {
        // Before the first picture, and only then: this comes for every one.
        if let (Some(w), slint::winit_030::winit::event::WindowEvent::RedrawRequested) = (window, event) {
            system::before_drawing(w);
        }
        slint::winit_030::EventResult::Propagate
    }
}

fn run() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == AFTER_UPGRADE) {
        args.remove(0);
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let command = args.first().map_or("open", String::as_str);
    match command {
        "-h" | "--help" | "help" => {
            println!("{HELP}");
            return Ok(());
        }
        "-V" | "--version" | "version" => {
            println!("jimaku {VERSION}");
            return Ok(());
        }
        "open" | "start" | "stop" | "toggle" | "status" | "quit" => {}
        other => return Err(format!("unknown command \"{other}\"\n\n{HELP}")),
    }
    if let Some(answer) = system::ask(command) {
        if !answer.is_empty() {
            println!("{answer}");
        }
        return Ok(());
    }
    if matches!(command, "stop" | "status" | "quit") {
        println!("off");
        return Ok(());
    }

    let control = Control::open()?;
    system::prepare();
    let mut events = slint::winit_030::winit::event_loop::EventLoop::with_user_event();
    system::prepare_events(&mut events);
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_event_loop_builder(events)
        .with_winit_custom_application_handler(Handler)
        .with_winit_window_attributes_hook(|a| system::window(a, overlay::NEXT_IS_OVERLAY.get()))
        .select()
        .map_err(|e| e.to_string())?;

    app::start(matches!(command, "start" | "toggle"))?;
    std::thread::spawn(move || serve(&control));
    let result = slint::run_event_loop_until_quit().map_err(|e| e.to_string());
    let again = app::stop();
    Control::close();
    if let Some((path, command)) = again {
        system::start_again(&path, command);
    }
    result
}

fn main() {
    system::command_line();
    let result = run();
    if let Err(e) = &result {
        eprintln!("jimaku: {e}");
    }
    system::end(i32::from(result.is_err()));
}
