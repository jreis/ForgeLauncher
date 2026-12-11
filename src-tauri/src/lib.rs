mod config;
mod error;
mod executor;
mod history;
mod hotkey;
mod ipc;
mod models;
mod paths;
mod providers;
mod search;
mod startup;
mod state;
mod tray;

use tauri::{Listener, Manager};
use tracing_subscriber::EnvFilter;

use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_logging();

    let app_state = match AppState::initialize() {
        Ok(state) => state,
        Err(err) => {
            tracing::error!(error = %err, "failed to initialize application state");
            eprintln!("ForgeLauncher failed to start: {err}");
            std::process::exit(1);
        }
    };

    let config = app_state.app_config();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            ipc::bootstrap,
            ipc::search,
            ipc::execute_item,
            ipc::hide_launcher,
            ipc::reload_config,
            ipc::toggle_window,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            if let Err(err) = tray::setup_tray(&handle) {
                tracing::warn!(error = %err, "system tray setup failed; continuing without tray");
            }

            let binding =
                hotkey::register_hotkeys(&handle, &config.hotkey, &config.fallback_hotkey);

            app.state::<AppState>().set_hotkey_binding(binding.clone());

            let toggle_handle = handle.clone();
            let _ = handle.listen(hotkey::TOGGLE_EVENT, move |_event| {
                hotkey::toggle_launcher(&toggle_handle);
            });

            // Start hidden — hotkey / tray reveals the launcher.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }

            tracing::info!(active_hotkey = %binding.active, "ForgeLauncher ready");

            Ok(())
        })
        .on_window_event(|window, event| {
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    // Hide instead of quitting — launcher stays resident for the hotkey.
                    api.prevent_close();
                    let _ = window.hide();
                }
                tauri::WindowEvent::Focused(false) => {
                    // Raycast-style: dismiss when focus leaves the launcher.
                    let _ = window.hide();
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running ForgeLauncher");
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,forge_launcher_lib=debug"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(false)
        .compact()
        .init();
}
