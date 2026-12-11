use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Supported static command kinds (MVP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommandKind {
    Url,
    Exec,
    Directory,
    Shell,
}

impl CommandKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Url => "url",
            Self::Exec => "exec",
            Self::Directory => "directory",
            Self::Shell => "shell",
        }
    }
}

/// A command defined in the static TOML configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Command {
    pub name: String,
    pub kind: CommandKind,
    pub target: String,
    /// Optional aliases that also participate in fuzzy matching.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Optional subtitle shown in the results list.
    #[serde(default)]
    pub subtitle: Option<String>,
}

/// Built-in launcher meta actions (not defined in TOML).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InternalAction {
    ReloadConfig,
    OpenConfigDir,
    OpenCommandsFile,
    EnableStartup,
    DisableStartup,
    Quit,
}

/// Opaque action payload attached to a search item.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionPayload {
    Url { target: String },
    Exec { target: String },
    Directory { target: String },
    Shell { target: String },
    Internal { action: InternalAction },
}

impl ActionPayload {
    pub fn from_command(command: &Command) -> Self {
        match command.kind {
            CommandKind::Url => Self::Url {
                target: command.target.clone(),
            },
            CommandKind::Exec => Self::Exec {
                target: command.target.clone(),
            },
            CommandKind::Directory => Self::Directory {
                target: command.target.clone(),
            },
            CommandKind::Shell => Self::Shell {
                target: command.target.clone(),
            },
        }
    }

    #[allow(dead_code)]
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Url { .. } => "url",
            Self::Exec { .. } => "exec",
            Self::Directory { .. } => "directory",
            Self::Shell { .. } => "shell",
            Self::Internal { .. } => "builtin",
        }
    }
}

/// Unified searchable item produced by any [`crate::providers::Provider`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchItem {
    /// Stable identifier used for history tracking (e.g. `static:repo-watchlist`).
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    /// Extra tokens included in fuzzy matching (aliases, keywords).
    pub keywords: Vec<String>,
    pub provider_id: String,
    pub payload: ActionPayload,
}

/// Ranked search hit returned to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub item: SearchItem,
    pub score: u32,
    pub execution_count: u64,
    pub last_executed: Option<DateTime<Utc>>,
}

/// Persisted usage statistics for a command/item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub command_id: String,
    pub execution_count: u64,
    pub last_executed: DateTime<Utc>,
}

/// Azure DevOps provider settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AzureDevOpsConfig {
    #[serde(default)]
    pub enabled: bool,
    /// Organization name (the `{org}` in `dev.azure.com/{org}`).
    #[serde(default)]
    pub organization: String,
    /// Optional project allow-list. Empty = all projects visible to the PAT.
    #[serde(default)]
    pub projects: Vec<String>,
    /// Optional PAT. Prefer the `FORGE_ADO_PAT` environment variable instead.
    #[serde(default)]
    pub pat: Option<String>,
}

/// App-level settings loaded from `config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Preferred global hotkey, e.g. `Caps+Space` or `Alt+Space`.
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    /// Fallback hotkey if the preferred one cannot be registered.
    #[serde(default = "default_fallback_hotkey")]
    pub fallback_hotkey: String,
    /// Maximum results shown in the launcher.
    #[serde(default = "default_max_results")]
    pub max_results: usize,
    /// Create a Startup-folder shortcut so ForgeLauncher runs at login.
    #[serde(default)]
    pub start_on_login: bool,
    /// Index Start Menu `.lnk` apps into search results.
    #[serde(default = "default_true")]
    pub enable_apps_provider: bool,
    #[serde(default)]
    pub azure_devops: AzureDevOpsConfig,
}

fn default_hotkey() -> String {
    // Alt+Space is the reliable Windows default and coexists with HyperForge Caps→Hyper.
    // Set hotkey = "Caps+Space" in config.toml if you want the Caps modifier hook instead.
    "Alt+Space".into()
}

fn default_fallback_hotkey() -> String {
    "Ctrl+Space".into()
}

fn default_max_results() -> usize {
    12
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            hotkey: default_hotkey(),
            fallback_hotkey: default_fallback_hotkey(),
            max_results: default_max_results(),
            start_on_login: false,
            enable_apps_provider: true,
            azure_devops: AzureDevOpsConfig::default(),
        }
    }
}

/// Root TOML document for static commands.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommandsFile {
    #[serde(default)]
    pub command: Vec<Command>,
}
