use std::fs;
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::models::{AppConfig, CommandsFile};
use crate::paths;

/// Load application settings from `config.toml`.
pub fn load_app_config() -> AppResult<AppConfig> {
    let path = paths::config_file()?;
    load_app_config_from(&path)
}

pub fn load_app_config_from(path: &Path) -> AppResult<AppConfig> {
    if !path.exists() {
        return Ok(AppConfig::default());
    }

    let raw = fs::read_to_string(path).map_err(|e| {
        AppError::Config(format!("failed to read {}: {e}", path.display()))
    })?;

    parse_app_config(&raw)
}

pub fn parse_app_config(raw: &str) -> AppResult<AppConfig> {
    toml::from_str(raw).map_err(|e| {
        AppError::Config(format!(
            "malformed config.toml — using defaults is safer than crashing. Parse error: {e}"
        ))
    })
}

/// Load static commands, returning a friendly error for malformed TOML.
pub fn load_commands() -> AppResult<CommandsFile> {
    let path = paths::commands_file()?;
    load_commands_from(&path)
}

pub fn load_commands_from(path: &Path) -> AppResult<CommandsFile> {
    if !path.exists() {
        return Ok(CommandsFile::default());
    }

    let raw = fs::read_to_string(path).map_err(|e| {
        AppError::Config(format!("failed to read {}: {e}", path.display()))
    })?;

    parse_commands(&raw)
}

pub fn parse_commands(raw: &str) -> AppResult<CommandsFile> {
    toml::from_str::<CommandsFile>(raw).map_err(|e| {
        AppError::Config(format!(
            "malformed commands.toml: {e}. Fix the file and reload — ForgeLauncher did not crash."
        ))
    })
}

/// Attempt to load commands; on parse failure return empty set + error message.
pub fn load_commands_lenient() -> (CommandsFile, Option<String>) {
    match load_commands() {
        Ok(file) => (file, None),
        Err(err) => {
            tracing::error!(error = %err, "failed to load commands.toml");
            (CommandsFile::default(), Some(err.to_string()))
        }
    }
}

/// Attempt to load app config; on parse failure return defaults + error message.
pub fn load_app_config_lenient() -> (AppConfig, Option<String>) {
    match load_app_config() {
        Ok(cfg) => (cfg, None),
        Err(err) => {
            tracing::error!(error = %err, "failed to load config.toml");
            (AppConfig::default(), Some(err.to_string()))
        }
    }
}

/// Persist the current app config (comments in the file may be rewritten).
pub fn save_app_config(config: &AppConfig) -> AppResult<()> {
    let path = paths::config_file()?;
    let raw = toml::to_string_pretty(config).map_err(|e| {
        AppError::Config(format!("serialize config.toml: {e}"))
    })?;
    fs::write(&path, raw).map_err(|e| {
        AppError::Config(format!("write {}: {e}", path.display()))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CommandKind;

    #[test]
    fn parses_valid_commands_toml() {
        let raw = r#"
[[command]]
name = "repo watchlist"
kind = "url"
target = "https://example.com"
aliases = ["rw"]

[[command]]
name = "pwsh"
kind = "exec"
target = "pwsh"
"#;
        let file = parse_commands(raw).expect("parse");
        assert_eq!(file.command.len(), 2);
        assert_eq!(file.command[0].name, "repo watchlist");
        assert_eq!(file.command[0].kind, CommandKind::Url);
        assert_eq!(file.command[0].aliases, vec!["rw"]);
        assert_eq!(file.command[1].kind, CommandKind::Exec);
    }

    #[test]
    fn rejects_malformed_commands_toml() {
        let err = parse_commands("command = not-valid").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("malformed commands.toml"));
        assert!(!msg.is_empty());
    }

    #[test]
    fn parses_all_command_kinds() {
        let raw = r#"
[[command]]
name = "u"
kind = "url"
target = "https://x"

[[command]]
name = "e"
kind = "exec"
target = "pwsh"

[[command]]
name = "d"
kind = "directory"
target = "C:\\"

[[command]]
name = "s"
kind = "shell"
target = "Get-Date"
"#;
        let file = parse_commands(raw).unwrap();
        assert_eq!(file.command.len(), 4);
        assert_eq!(file.command[0].kind, CommandKind::Url);
        assert_eq!(file.command[1].kind, CommandKind::Exec);
        assert_eq!(file.command[2].kind, CommandKind::Directory);
        assert_eq!(file.command[3].kind, CommandKind::Shell);
    }

    #[test]
    fn parses_app_config() {
        let raw = r#"
hotkey = "Alt+Space"
fallback_hotkey = "Ctrl+Space"
max_results = 12
"#;
        let cfg = parse_app_config(raw).unwrap();
        assert_eq!(cfg.hotkey, "Alt+Space");
        assert_eq!(cfg.max_results, 12);
    }
}
