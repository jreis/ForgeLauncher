use tauri::{AppHandle, Manager, State};

use crate::error::AppError;
use crate::hotkey;
use crate::models::{AppConfig, SearchResult};
use crate::paths;
use crate::state::AppState;

#[derive(serde::Serialize)]
pub struct BootstrapInfo {
    pub config: AppConfig,
    pub hotkey_active: String,
    pub hotkey_preferred: String,
    pub hotkey_mode: String,
    pub commands_path: String,
    pub config_path: String,
    pub warning: Option<String>,
}

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Result<BootstrapInfo, AppError> {
    let config = state.app_config();
    let binding = state.hotkey_binding();
    Ok(BootstrapInfo {
        config,
        hotkey_active: binding
            .as_ref()
            .map(|b| b.active.clone())
            .unwrap_or_default(),
        hotkey_preferred: binding
            .as_ref()
            .map(|b| b.preferred.clone())
            .unwrap_or_default(),
        hotkey_mode: binding
            .as_ref()
            .map(|b| format!("{:?}", b.mode))
            .unwrap_or_default(),
        commands_path: paths::commands_file()?.display().to_string(),
        config_path: paths::config_file()?.display().to_string(),
        warning: state.status_message(),
    })
}

#[tauri::command]
pub fn search(query: String, state: State<'_, AppState>) -> Result<Vec<SearchResult>, AppError> {
    Ok(state.search(&query))
}

#[tauri::command]
pub fn execute_item(
    id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.execute(&id, &app)?;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn hide_launcher(app: AppHandle) -> Result<(), AppError> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn reload_config(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
    state.reload()?;
    Ok(state.status_message())
}

#[tauri::command]
pub fn toggle_window(app: AppHandle) -> Result<(), AppError> {
    hotkey::toggle_launcher(&app);
    Ok(())
}
