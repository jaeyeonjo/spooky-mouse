//! The tray icon and its menu.

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, MenuBuilder, MenuItem, Submenu, SubmenuBuilder};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Wry};

use crate::settings::IDLE_MENU_CHOICES;
use crate::state::{duration_label, IconKind, View, WAVE_FRAMES};

/// "Turn off after" choices, in seconds.
const AUTO_OFF_CHOICES: [u64; 5] = [1800, 3600, 7200, 14400, 28800];

/// Shutdown timer choices, in seconds.
const SHUTDOWN_CHOICES: [u64; 4] = [1800, 3600, 7200, 10800];

pub const ID_TOGGLE: &str = "toggle";
pub const ID_PERMISSION: &str = "permission";
pub const ID_IDLE_CUSTOM: &str = "idle-custom";
pub const ID_SHOW_GHOST: &str = "show-ghost";
pub const ID_SHUTDOWN_CANCEL: &str = "shutdown-cancel";
pub const ID_QUIT: &str = "quit";
pub const PREFIX_IDLE: &str = "idle:";
pub const PREFIX_AUTO_OFF: &str = "auto-off:";
pub const PREFIX_SHUTDOWN: &str = "shutdown:";

struct IconSet {
    on: Image<'static>,
    off: Image<'static>,
    waves: Vec<Image<'static>>,
}

macro_rules! icon_set {
    ($color:literal) => {
        IconSet {
            on: decode(include_bytes!(concat!("../icons/tray/", $color, "/on.png")))?,
            off: decode(include_bytes!(concat!(
                "../icons/tray/",
                $color,
                "/off.png"
            )))?,
            waves: vec![
                decode(include_bytes!(concat!(
                    "../icons/tray/",
                    $color,
                    "/wave-0.png"
                )))?,
                decode(include_bytes!(concat!(
                    "../icons/tray/",
                    $color,
                    "/wave-1.png"
                )))?,
                decode(include_bytes!(concat!(
                    "../icons/tray/",
                    $color,
                    "/wave-2.png"
                )))?,
                decode(include_bytes!(concat!(
                    "../icons/tray/",
                    $color,
                    "/wave-3.png"
                )))?,
                decode(include_bytes!(concat!(
                    "../icons/tray/",
                    $color,
                    "/wave-4.png"
                )))?,
                decode(include_bytes!(concat!(
                    "../icons/tray/",
                    $color,
                    "/wave-5.png"
                )))?,
            ],
        }
    };
}

fn decode(png: &[u8]) -> tauri::Result<Image<'static>> {
    Ok(Image::from_bytes(png)?.to_owned())
}

impl IconSet {
    fn get(&self, kind: IconKind) -> &Image<'static> {
        match kind {
            IconKind::Off => &self.off,
            IconKind::On => &self.on,
            IconKind::Wave(frame) => &self.waves[frame % WAVE_FRAMES],
        }
    }
}

pub struct TrayUi {
    tray: TrayIcon<Wry>,
    black_icons: IconSet,
    /// Used on Windows only; macOS recolors the black set by itself.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    white_icons: IconSet,
    status: MenuItem<Wry>,
    toggle: CheckMenuItem<Wry>,
    permission: Option<MenuItem<Wry>>,
    idle_items: Vec<(u64, CheckMenuItem<Wry>)>,
    /// Opens the settings window; checked when the idle time is not one of
    /// the menu choices.
    idle_custom: CheckMenuItem<Wry>,
    show_ghost: CheckMenuItem<Wry>,
    auto_off_menu: Submenu<Wry>,
    auto_off_items: Vec<(u64, CheckMenuItem<Wry>)>,
    shutdown_menu: Submenu<Wry>,
    shutdown_cancel: MenuItem<Wry>,
}

impl TrayUi {
    pub fn build(app: &AppHandle) -> tauri::Result<Self> {
        let no_key = None::<&str>;
        let black_icons = icon_set!("black");
        let white_icons = icon_set!("white");

        let status = MenuItem::with_id(app, "status", "Starting", false, no_key)?;
        let toggle = CheckMenuItem::with_id(app, ID_TOGGLE, "Enabled", true, false, no_key)?;
        let permission = if cfg!(target_os = "macos") {
            let label = "Open Accessibility Settings…";
            Some(MenuItem::with_id(app, ID_PERMISSION, label, false, no_key)?)
        } else {
            None
        };

        let mut idle_items = Vec::new();
        let mut idle_menu = SubmenuBuilder::new(app, "Move after no input for");
        for secs in IDLE_MENU_CHOICES {
            let id = format!("{PREFIX_IDLE}{secs}");
            let item = CheckMenuItem::with_id(app, id, duration_label(secs), true, false, no_key)?;
            idle_menu = idle_menu.item(&item);
            idle_items.push((secs, item));
        }
        let idle_custom =
            CheckMenuItem::with_id(app, ID_IDLE_CUSTOM, "Custom…", true, false, no_key)?;
        let idle_menu = idle_menu.separator().item(&idle_custom).build()?;

        let show_ghost = CheckMenuItem::with_id(
            app,
            ID_SHOW_GHOST,
            "Show Ghost While Moving",
            true,
            false,
            no_key,
        )?;

        let mut auto_off_items = Vec::new();
        let mut auto_off_menu = SubmenuBuilder::new(app, "Turn off after");
        for secs in std::iter::once(0).chain(AUTO_OFF_CHOICES) {
            let id = format!("{PREFIX_AUTO_OFF}{secs}");
            let label = if secs == 0 {
                "Never".to_string()
            } else {
                duration_label(secs)
            };
            let item = CheckMenuItem::with_id(app, id, label, true, false, no_key)?;
            auto_off_menu = auto_off_menu.item(&item);
            auto_off_items.push((secs, item));
        }
        let auto_off_menu = auto_off_menu.build()?;

        let mut shutdown_menu = SubmenuBuilder::new(app, "Shut down computer");
        if cfg!(debug_assertions) {
            // Debug builds never really shut down, so offer a quick way to
            // watch the countdown.
            shutdown_menu =
                shutdown_menu.text(format!("{PREFIX_SHUTDOWN}60"), "In 1 minute (dry run)");
        }
        for secs in SHUTDOWN_CHOICES {
            shutdown_menu = shutdown_menu.text(
                format!("{PREFIX_SHUTDOWN}{secs}"),
                format!("In {}", duration_label(secs)),
            );
        }
        let shutdown_cancel =
            MenuItem::with_id(app, ID_SHUTDOWN_CANCEL, "Cancel shutdown", false, no_key)?;
        let shutdown_menu = shutdown_menu.separator().item(&shutdown_cancel).build()?;

        let mut menu = MenuBuilder::new(app).item(&status);
        if let Some(permission) = &permission {
            menu = menu.item(permission);
        }
        let menu = menu
            .separator()
            .item(&toggle)
            .item(&idle_menu)
            .item(&auto_off_menu)
            .item(&show_ghost)
            .separator()
            .item(&shutdown_menu)
            .separator()
            .text(ID_QUIT, "Quit Spooky Mouse")
            .build()?;

        let tray = TrayIconBuilder::with_id("main")
            .icon_templated(black_icons.off.clone())
            .tooltip("Spooky Mouse")
            .menu(&menu)
            .show_menu_on_left_click(true)
            .build(app)?;

        Ok(Self {
            tray,
            black_icons,
            white_icons,
            status,
            toggle,
            permission,
            idle_items,
            idle_custom,
            show_ghost,
            auto_off_menu,
            auto_off_items,
            shutdown_menu,
            shutdown_cancel,
        })
    }

    /// Brings the tray in line with `view`. Only what differs from
    /// `previous` is touched; pass `None` to redraw everything.
    pub fn apply(&self, view: &View, previous: Option<&View>) -> tauri::Result<()> {
        let changed = |differs: fn(&View, &View) -> bool| match previous {
            Some(previous) => differs(view, previous),
            None => true,
        };

        if changed(|a, b| (a.icon, a.light_icon) != (b.icon, b.light_icon)) {
            self.set_icon(view)?;
        }
        if changed(|a, b| a.status != b.status) {
            self.status.set_text(&view.status)?;
        }
        if changed(|a, b| a.needs_permission != b.needs_permission) {
            if let Some(permission) = &self.permission {
                permission.set_enabled(view.needs_permission)?;
            }
        }
        if changed(|a, b| a.auto_off_title != b.auto_off_title) {
            self.auto_off_menu.set_text(&view.auto_off_title)?;
        }
        if changed(|a, b| a.shutdown_title != b.shutdown_title) {
            self.shutdown_menu.set_text(&view.shutdown_title)?;
        }
        if changed(|a, b| a.shutdown_pending != b.shutdown_pending) {
            self.shutdown_cancel.set_enabled(view.shutdown_pending)?;
        }
        // Clicking a check item flips its mark on its own, so the marks are
        // rewritten on every full redraw rather than trusted.
        if changed(|a, b| a.enabled != b.enabled) {
            self.toggle.set_checked(view.enabled)?;
        }
        if changed(|a, b| a.idle_secs != b.idle_secs) {
            for (secs, item) in &self.idle_items {
                item.set_checked(*secs == view.idle_secs)?;
            }
            let custom = !IDLE_MENU_CHOICES.contains(&view.idle_secs);
            self.idle_custom.set_checked(custom)?;
            self.idle_custom.set_text(if custom {
                format!("Custom: {}…", duration_label(view.idle_secs))
            } else {
                "Custom…".to_string()
            })?;
        }
        if changed(|a, b| a.show_ghost != b.show_ghost) {
            self.show_ghost.set_checked(view.show_ghost)?;
        }
        if changed(|a, b| a.auto_off_choice != b.auto_off_choice) {
            for (secs, item) in &self.auto_off_items {
                item.set_checked(*secs == view.auto_off_choice)?;
            }
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn set_icon(&self, view: &View) -> tauri::Result<()> {
        // A template image: the menu bar draws it white or black to suit its
        // background.
        let icon = self.black_icons.get(view.icon).clone();
        self.tray.set_icon_templated(Some(icon))
    }

    #[cfg(not(target_os = "macos"))]
    fn set_icon(&self, view: &View) -> tauri::Result<()> {
        let icons = if view.light_icon {
            &self.white_icons
        } else {
            &self.black_icons
        };
        self.tray.set_icon(Some(icons.get(view.icon).clone()))
    }
}
