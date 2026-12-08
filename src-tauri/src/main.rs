// Keeps a console window from opening next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod settings;
mod state;
mod tray;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use spooky_core::platform;
use spooky_core::shutdown::{ShutdownEvent, ShutdownState};
use tauri::menu::MenuEvent;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

use settings::Settings;
use state::{whole_seconds_left, Model, View};
use tray::TrayUi;

/// Set this environment variable to log input and shutdown instead of
/// performing them.
const DRY_RUN_VAR: &str = "SPOOKY_MOUSE_DRY_RUN";

/// One animation frame: 8 frames per second.
const TICK: Duration = Duration::from_millis(125);
/// The machine is sampled every this many ticks (twice a second).
const POLL_EVERY: u64 = 4;
/// Permission and tray theme are re-checked every this many ticks (2 s).
const SLOW_CHECK_EVERY: u64 = 16;

const COUNTDOWN_WINDOW: &str = "countdown";
const SETTINGS_WINDOW: &str = "settings";
const GHOST_WINDOW: &str = "ghost";
/// Width and height of the ghost overlay, in points.
const GHOST_SIZE: f64 = 160.0;

struct Shared {
    /// Reading of the platform clock at startup.
    started: Duration,
    model: Mutex<Model>,
    settings_path: PathBuf,
    /// Log mouse movement instead of performing it.
    dry_run_input: bool,
    /// Log the shutdown instead of performing it. Always on in debug builds,
    /// so that development can never switch the machine off.
    dry_run_shutdown: bool,
    /// Asks the worker to rewrite the whole tray on its next tick.
    redraw: AtomicBool,
}

impl Shared {
    /// Time since startup, on a clock that keeps counting while the machine
    /// is asleep, so that timers notice a sleep instead of resuming as if
    /// nothing had happened.
    fn now(&self) -> Duration {
        platform::monotonic_now().saturating_sub(self.started)
    }

    fn model(&self) -> MutexGuard<'_, Model> {
        // The state stays usable even if a thread panicked while holding it.
        self.model
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn save_settings(&self, settings: Settings) {
        settings.save(&self.settings_path);
    }

    /// Changes the idle time, if `secs` is one the app offers.
    fn set_idle_secs(&self, secs: u64) -> bool {
        if !settings::is_idle_stop(secs) {
            return false;
        }
        let settings = {
            let mut model = self.model();
            model.set_idle_secs(secs);
            model.settings()
        };
        self.save_settings(settings);
        self.redraw.store(true, Ordering::Relaxed);
        true
    }
}

#[derive(serde::Serialize)]
struct IdleSettings {
    /// Every idle time the slider can stop at, in seconds.
    stops: &'static [u64],
    current: u64,
}

#[tauri::command]
fn idle_settings(shared: State<'_, Arc<Shared>>) -> IdleSettings {
    IdleSettings {
        stops: &settings::IDLE_STOPS,
        current: shared.model().settings().idle_secs,
    }
}

#[tauri::command]
fn set_idle_secs(shared: State<'_, Arc<Shared>>, secs: u64) -> Result<(), String> {
    if shared.set_idle_secs(secs) {
        Ok(())
    } else {
        Err(format!("{secs} seconds is not an offered idle time"))
    }
}

/// Seconds left on the final countdown, or `null` when none is running.
#[tauri::command]
fn shutdown_countdown_remaining(shared: State<'_, Arc<Shared>>) -> Option<u64> {
    match shared.model().shutdown.state(shared.now()) {
        ShutdownState::Countdown { remaining } => Some(whole_seconds_left(remaining)),
        _ => None,
    }
}

#[tauri::command]
fn cancel_shutdown(shared: State<'_, Arc<Shared>>) {
    shared.model().shutdown.cancel();
    shared.redraw.store(true, Ordering::Relaxed);
}

fn on_menu_event(app: &AppHandle, shared: &Shared, event: &MenuEvent) {
    let id = event.id().as_ref();
    let now = shared.now();
    let parse = |prefix: &str| id.strip_prefix(prefix).and_then(|n| n.parse::<u64>().ok());

    if id == tray::ID_QUIT {
        app.exit(0);
        return;
    }
    if id == tray::ID_PERMISSION {
        if let Err(error) = platform::open_input_permission_settings() {
            eprintln!("spooky-mouse: could not open settings: {error}");
        }
    } else if id == tray::ID_TOGGLE {
        let settings = {
            let mut model = shared.model();
            model.toggle_enabled();
            model.settings()
        };
        shared.save_settings(settings);
        if settings.enabled && !shared.dry_run_input && !platform::can_synthesize_input() {
            platform::request_input_permission();
        }
    } else if id == tray::ID_SHUTDOWN_CANCEL {
        shared.model().shutdown.cancel();
    } else if id == tray::ID_SHOW_GHOST {
        let settings = {
            let mut model = shared.model();
            model.toggle_show_ghost();
            model.settings()
        };
        shared.save_settings(settings);
    } else if id == tray::ID_IDLE_CUSTOM {
        show_settings_window(app);
    } else if let Some(secs) = parse(tray::PREFIX_IDLE) {
        shared.set_idle_secs(secs);
    } else if let Some(secs) = parse(tray::PREFIX_AUTO_OFF) {
        let settings = {
            let mut model = shared.model();
            model.set_auto_off(now, secs);
            model.settings()
        };
        shared.save_settings(settings);
    } else if let Some(secs) = parse(tray::PREFIX_SHUTDOWN) {
        shared.model().shutdown.arm(now, Duration::from_secs(secs));
    }
    shared.redraw.store(true, Ordering::Relaxed);
}

/// Returns false if the window could not be shown.
fn show_countdown_window(app: &AppHandle) -> bool {
    if let Some(window) = app.get_webview_window(COUNTDOWN_WINDOW) {
        let _ = window.show();
        let _ = window.set_focus();
        return true;
    }
    // Not closable: the only ways out are the Cancel button and the tray
    // menu, so closing the window cannot be mistaken for cancelling.
    let window = WebviewWindowBuilder::new(
        app,
        COUNTDOWN_WINDOW,
        WebviewUrl::App("countdown.html".into()),
    )
    .title("Spooky Mouse")
    .inner_size(380.0, 210.0)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .closable(false)
    .always_on_top(true)
    .visible_on_all_workspaces(true)
    .center()
    .focused(true)
    .build();
    match window {
        Ok(window) => {
            let _ = window.set_focus();
            true
        }
        Err(error) => {
            eprintln!("spooky-mouse: could not open the countdown window: {error}");
            false
        }
    }
}

fn show_settings_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let window = WebviewWindowBuilder::new(
        app,
        SETTINGS_WINDOW,
        WebviewUrl::App("settings.html".into()),
    )
    .title("Spooky Mouse Settings")
    .inner_size(460.0, 190.0)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .center()
    .focused(true)
    .build();
    match window {
        Ok(window) => {
            let _ = window.set_focus();
        }
        Err(error) => eprintln!("spooky-mouse: could not open the settings window: {error}"),
    }
}

/// Shows or hides the see-through ghost in the middle of the screen. The
/// window never takes focus and lets clicks through to whatever is below.
fn set_ghost_visible(app: &AppHandle, visible: bool) {
    if let Some(window) = app.get_webview_window(GHOST_WINDOW) {
        let _ = if visible {
            window.show()
        } else {
            window.hide()
        };
        return;
    }
    if !visible {
        return;
    }
    let window = WebviewWindowBuilder::new(app, GHOST_WINDOW, WebviewUrl::App("ghost.html".into()))
        .title("Spooky Mouse")
        .inner_size(GHOST_SIZE, GHOST_SIZE)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .center()
        .build();
    match window {
        Ok(window) => {
            if let Err(error) = window.set_ignore_cursor_events(true) {
                eprintln!("spooky-mouse: the ghost could not let clicks through: {error}");
                let _ = window.destroy();
            }
        }
        Err(error) => eprintln!("spooky-mouse: could not open the ghost window: {error}"),
    }
}

fn close_countdown_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(COUNTDOWN_WINDOW) {
        let _ = window.destroy();
    }
}

fn shut_down(shared: &Arc<Shared>) {
    if shared.dry_run_shutdown {
        eprintln!("spooky-mouse: dry run, the computer would shut down now");
        shared
            .model()
            .set_notice(shared.now(), "Dry run: shutdown skipped");
        return;
    }
    // On its own thread: the OS may show a permission prompt and hold the
    // request until it is answered, which must not freeze the tray.
    let shared = shared.clone();
    std::thread::spawn(move || {
        if let Err(error) = platform::shut_down() {
            eprintln!("spooky-mouse: shutdown failed: {error}");
            shared.model().set_notice(shared.now(), "Shutdown failed");
        }
    });
}

fn jiggle(shared: &Shared, cursor_before: spooky_core::Point) {
    // Last look before touching the mouse: the user may have switched the
    // app off or grabbed the mouse since the sample was taken.
    let still_wanted = shared.model().settings().enabled
        && platform::cursor_position() == Some(cursor_before)
        && !platform::mouse_button_down();
    if !still_wanted {
        return;
    }
    let cursor_after = if shared.dry_run_input {
        eprintln!("spooky-mouse: dry run, the mouse would move now");
        None
    } else {
        platform::nudge_mouse()
    };
    let cursor = cursor_after
        .or_else(platform::cursor_position)
        .unwrap_or(cursor_before);
    shared.model().jiggled(shared.now(), cursor);
}

/// The app's heartbeat: watches the machine, runs the timers and keeps the
/// tray up to date.
fn run_worker(app: AppHandle, shared: Arc<Shared>, tray: TrayUi) {
    let mut shown: Option<View> = None;
    let mut ghost_shown = false;
    let mut tick: u64 = 0;
    loop {
        let now = shared.now();
        let mut expired_settings = None;
        let mut jiggle_from = None;
        let shutdown_event;
        {
            let mut model = shared.model();
            if tick.is_multiple_of(SLOW_CHECK_EVERY) {
                model.can_synthesize = shared.dry_run_input || platform::can_synthesize_input();
                model.light_tray_icon = platform::tray_wants_light_icon();
            }
            if tick.is_multiple_of(POLL_EVERY) {
                if model.expire_auto_off(now) {
                    expired_settings = Some(model.settings());
                }
                jiggle_from = model.poll_engine(now);
            }
            shutdown_event = model.shutdown.tick(now);
        }

        if let Some(settings) = expired_settings {
            shared.save_settings(settings);
        }
        if let Some(cursor) = jiggle_from {
            jiggle(&shared, cursor);
        }
        match shutdown_event {
            ShutdownEvent::Nothing => {}
            ShutdownEvent::CountdownStarted => {
                if !show_countdown_window(&app) {
                    // No visible countdown, no shutdown.
                    let mut model = shared.model();
                    model.shutdown.cancel();
                    model.set_notice(
                        shared.now(),
                        "Shutdown cancelled: countdown could not be shown",
                    );
                }
            }
            ShutdownEvent::ShutDownNow => {
                close_countdown_window(&app);
                shut_down(&shared);
            }
        }

        let view = {
            let mut model = shared.model();
            model.advance_frame();
            let now = shared.now();
            if !matches!(model.shutdown.state(now), ShutdownState::Countdown { .. }) {
                // Cancelled from the tray or from the window itself.
                close_countdown_window(&app);
            }
            model.view(now)
        };
        if view.ghost_visible != ghost_shown {
            set_ghost_visible(&app, view.ghost_visible);
            ghost_shown = view.ghost_visible;
        }
        if shared.redraw.swap(false, Ordering::Relaxed) {
            shown = None;
        }
        if shown.as_ref() != Some(&view) {
            if let Err(error) = tray.apply(&view, shown.as_ref()) {
                eprintln!("spooky-mouse: could not update the tray: {error}");
            }
            shown = Some(view);
        }

        tick += 1;
        std::thread::sleep(TICK);
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // A tray app: no Dock icon and no main window.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    let dry_run = std::env::var_os(DRY_RUN_VAR).is_some();
    let settings_path = app.path().app_config_dir()?.join("settings.json");
    let settings = Settings::load(&settings_path);
    let shared = Arc::new(Shared {
        started: platform::monotonic_now(),
        model: Mutex::new(Model::new(settings)),
        settings_path,
        dry_run_input: dry_run,
        dry_run_shutdown: dry_run || cfg!(debug_assertions),
        redraw: AtomicBool::new(false),
    });
    app.manage(shared.clone());

    if settings.enabled && !shared.dry_run_input && !platform::can_synthesize_input() {
        platform::request_input_permission();
    }

    let tray = TrayUi::build(app.handle())?;
    let for_menu = shared.clone();
    app.on_menu_event(move |app, event| on_menu_event(app, &for_menu, &event));

    let handle = app.handle().clone();
    std::thread::Builder::new()
        .name("spooky-worker".into())
        .spawn(move || run_worker(handle, shared, tray))?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            shutdown_countdown_remaining,
            cancel_shutdown,
            idle_settings,
            set_idle_secs
        ])
        .build(tauri::generate_context!())
        .expect("failed to start Spooky Mouse")
        .run(|_app, event| {
            // Closing a window must not quit the tray app. Only
            // an explicit Quit carries an exit code.
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
