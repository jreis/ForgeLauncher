use std::fs;
use std::path::PathBuf;

use crate::error::{AppError, AppResult};

const APP_DIR_NAME: &str = "ForgeLauncher";

/// Resolves `%APPDATA%\ForgeLauncher` (or platform equivalent).
pub fn config_dir() -> AppResult<PathBuf> {
    let base = dirs::config_dir().ok_or_else(|| {
        AppError::Config("unable to resolve user config directory".into())
    })?;
    let dir = base.join(APP_DIR_NAME);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Resolves the local data directory for SQLite history.
pub fn data_dir() -> AppResult<PathBuf> {
    let base = dirs::data_local_dir().ok_or_else(|| {
        AppError::Config("unable to resolve user data directory".into())
    })?;
    let dir = base.join(APP_DIR_NAME);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn config_file() -> AppResult<PathBuf> {
    Ok(config_dir()?.join("config.toml"))
}

pub fn commands_file() -> AppResult<PathBuf> {
    Ok(config_dir()?.join("commands.toml"))
}

pub fn history_db() -> AppResult<PathBuf> {
    Ok(data_dir()?.join("history.db"))
}

pub fn ensure_default_files() -> AppResult<()> {
    let config_path = config_file()?;
    if !config_path.exists() {
        fs::write(
            &config_path,
            include_str!("../assets/default_config.toml"),
        )?;
        tracing::info!(path = %config_path.display(), "wrote default config.toml");
    }

    let commands_path = commands_file()?;
    if !commands_path.exists() {
        fs::write(
            &commands_path,
            include_str!("../assets/default_commands.toml"),
        )?;
        tracing::info!(path = %commands_path.display(), "wrote default commands.toml");
    }

    Ok(())
}
