use std::collections::HashMap;

use parking_lot::Mutex;

use tauri::{AppHandle, Manager};

use crate::config;
use crate::error::{AppError, AppResult};
use crate::history::HistoryStore;
use crate::hotkey::HotkeyBinding;
use crate::models::{ActionPayload, AppConfig, HistoryEntry, InternalAction, SearchResult};
use crate::paths;
use crate::providers::ProviderRegistry;
use crate::search::SearchEngine;
use crate::startup;

/// Shared application state behind Tauri managed state.
pub struct AppState {
    inner: Mutex<AppStateInner>,
}

struct AppStateInner {
    config: AppConfig,
    config_error: Option<String>,
    registry: ProviderRegistry,
    history: HistoryStore,
    search: SearchEngine,
    hotkey: Option<HotkeyBinding>,
}

impl AppState {
    pub fn initialize() -> AppResult<Self> {
        crate::paths::ensure_default_files()?;

        let (config, config_error) = config::load_app_config_lenient();
        let history = HistoryStore::open_default()?;
        let registry = ProviderRegistry::from_config(&config);

        if let Err(err) = startup::sync(config.start_on_login) {
            tracing::warn!(error = %err, "startup shortcut sync failed");
        }

        Ok(Self {
            inner: Mutex::new(AppStateInner {
                config,
                config_error,
                registry,
                history,
                search: SearchEngine::new(),
                hotkey: None,
            }),
        })
    }

    pub fn set_hotkey_binding(&self, binding: HotkeyBinding) {
        self.inner.lock().hotkey = Some(binding);
    }

    pub fn hotkey_binding(&self) -> Option<HotkeyBinding> {
        self.inner.lock().hotkey.clone()
    }

    pub fn app_config(&self) -> AppConfig {
        self.inner.lock().config.clone()
    }

    pub fn status_message(&self) -> Option<String> {
        let inner = self.inner.lock();
        if let Some(err) = &inner.config_error {
            return Some(err.clone());
        }
        inner
            .registry
            .provider_errors()
            .into_iter()
            .next()
            .map(|(_, msg)| msg)
    }

    pub fn reload(&self) -> AppResult<()> {
        let mut inner = self.inner.lock();
        let (config, config_error) = config::load_app_config_lenient();
        if let Err(err) = startup::sync(config.start_on_login) {
            tracing::warn!(error = %err, "startup shortcut sync failed on reload");
        }
        inner.registry = ProviderRegistry::from_config(&config);
        inner.config = config;
        inner.config_error = config_error;
        tracing::info!("configuration and providers reloaded");
        Ok(())
    }

    pub fn set_start_on_login(&self, enabled: bool) -> AppResult<()> {
        startup::sync(enabled)?;
        let mut inner = self.inner.lock();
        inner.config.start_on_login = enabled;
        config::save_app_config(&inner.config)?;
        Ok(())
    }

    pub fn search(&self, query: &str) -> Vec<SearchResult> {
        let mut inner = self.inner.lock();
        let items = inner.registry.all_items();
        let history = inner.history.stats_map().unwrap_or_default();
        let max = inner.config.max_results;
        inner.search.search(query, &items, &history, max)
    }

    pub fn execute(&self, item_id: &str, app: &AppHandle) -> AppResult<()> {
        let payload = {
            let inner = self.inner.lock();
            let item = inner
                .registry
                .all_items()
                .into_iter()
                .find(|i| i.id == item_id)
                .ok_or_else(|| AppError::Execution(format!("unknown item id: {item_id}")))?;
            item.payload.clone()
        };

        match payload {
            ActionPayload::Internal { action } => self.execute_internal(action, app)?,
            other => crate::executor::execute(&other)?,
        }

        let inner = self.inner.lock();
        inner.history.record_execution(item_id)?;
        Ok(())
    }

    fn execute_internal(&self, action: InternalAction, app: &AppHandle) -> AppResult<()> {
        match action {
            InternalAction::ReloadConfig => self.reload(),
            InternalAction::OpenConfigDir => {
                let dir = paths::config_dir()?;
                open::that(&dir).map_err(|e| {
                    AppError::Execution(format!("open config dir '{}': {e}", dir.display()))
                })
            }
            InternalAction::OpenCommandsFile => {
                let file = paths::commands_file()?;
                open::that(&file).map_err(|e| {
                    AppError::Execution(format!("open commands file '{}': {e}", file.display()))
                })
            }
            InternalAction::EnableStartup => self.set_start_on_login(true),
            InternalAction::DisableStartup => self.set_start_on_login(false),
            InternalAction::Quit => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
                app.exit(0);
                Ok(())
            }
        }
    }

    #[allow(dead_code)]
    pub fn history_snapshot(&self) -> AppResult<HashMap<String, HistoryEntry>> {
        self.inner.lock().history.stats_map()
    }
}
