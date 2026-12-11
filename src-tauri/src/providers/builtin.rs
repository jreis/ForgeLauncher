use crate::models::{ActionPayload, InternalAction, SearchItem};
use crate::providers::Provider;

pub const BUILTIN_PROVIDER_ID: &str = "builtin";

/// Always-available launcher meta commands (reload, open config, quit).
pub struct BuiltinProvider {
    items: Vec<SearchItem>,
}

impl BuiltinProvider {
    pub fn new() -> Self {
        Self {
            items: vec![
                item(
                    "builtin:reload",
                    "reload config",
                    "Reload commands.toml and config.toml",
                    &["refresh", "reload"],
                    InternalAction::ReloadConfig,
                ),
                item(
                    "builtin:open-config",
                    "open config folder",
                    "Open %APPDATA%\\ForgeLauncher",
                    &["config", "settings"],
                    InternalAction::OpenConfigDir,
                ),
                item(
                    "builtin:edit-commands",
                    "edit commands",
                    "Open commands.toml in the default editor",
                    &["toml", "commands", "edit"],
                    InternalAction::OpenCommandsFile,
                ),
                item(
                    "builtin:enable-startup",
                    "enable start on login",
                    "Install Startup shortcut for ForgeLauncher",
                    &["startup", "autostart", "login"],
                    InternalAction::EnableStartup,
                ),
                item(
                    "builtin:disable-startup",
                    "disable start on login",
                    "Remove Startup shortcut for ForgeLauncher",
                    &["startup", "autostart"],
                    InternalAction::DisableStartup,
                ),
                item(
                    "builtin:quit",
                    "quit forgelauncher",
                    "Exit the background launcher",
                    &["exit", "quit"],
                    InternalAction::Quit,
                ),
            ],
        }
    }
}

impl Default for BuiltinProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl Provider for BuiltinProvider {
    fn id(&self) -> &str {
        BUILTIN_PROVIDER_ID
    }

    fn name(&self) -> &str {
        "Built-in"
    }

    fn refresh(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn get_items(&self) -> Vec<SearchItem> {
        self.items.clone()
    }
}

fn item(
    id: &str,
    title: &str,
    subtitle: &str,
    aliases: &[&str],
    action: InternalAction,
) -> SearchItem {
    SearchItem {
        id: id.into(),
        title: title.into(),
        subtitle: Some(subtitle.into()),
        keywords: aliases.iter().map(|s| (*s).to_string()).collect(),
        provider_id: BUILTIN_PROVIDER_ID.into(),
        payload: ActionPayload::Internal { action },
    }
}
