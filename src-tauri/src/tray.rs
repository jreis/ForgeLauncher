use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::hotkey;
use crate::paths;
use crate::startup;
use crate::state::AppState;

/// Install the always-available system tray for a resident launcher.
pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show ForgeLauncher", true, None::<&str>)?;
    let reload = MenuItem::with_id(app, "reload", "Reload config", true, None::<&str>)?;
    let open_config =
        MenuItem::with_id(app, "open-config", "Open config folder", true, None::<&str>)?;
    let edit_commands =
        MenuItem::with_id(app, "edit-commands", "Edit commands.toml", true, None::<&str>)?;
    let startup_item = CheckMenuItem::with_id(
        app,
        "startup",
        "Start on login",
        true,
        startup::is_enabled(),
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show,
            &reload,
            &open_config,
            &edit_commands,
            &startup_item,
            &sep,
            &quit,
        ],
    )?;

    let Some(icon) = app.default_window_icon().cloned() else {
        tracing::warn!("no default window icon; skipping tray");
        return Ok(());
    };

    let _tray = TrayIconBuilder::with_id("forge-tray")
        .icon(icon)
        .tooltip("ForgeLauncher")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => hotkey::show_launcher(app),
            "reload" => {
                if let Err(err) = app.state::<AppState>().reload() {
                    tracing::error!(error = %err, "tray reload failed");
                }
            }
            "open-config" => {
                if let Ok(dir) = paths::config_dir() {
                    let _ = open::that(dir);
                }
            }
            "edit-commands" => {
                if let Ok(file) = paths::commands_file() {
                    let _ = open::that(file);
                }
            }
            "startup" => {
                let enabled = !startup::is_enabled();
                if let Err(err) = app.state::<AppState>().set_start_on_login(enabled) {
                    tracing::error!(error = %err, "toggle start on login failed");
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                hotkey::show_launcher(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}
