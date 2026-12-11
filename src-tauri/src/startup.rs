//! Install / remove a Startup-folder shortcut so ForgeLauncher launches at login.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{AppError, AppResult};

const SHORTCUT_NAME: &str = "ForgeLauncher.lnk";

pub fn startup_shortcut_path() -> AppResult<PathBuf> {
    let appdata = dirs::data_dir().ok_or_else(|| {
        AppError::Config("unable to resolve AppData directory for Startup shortcut".into())
    })?;
    Ok(appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
        .join(SHORTCUT_NAME))
}

pub fn is_enabled() -> bool {
    startup_shortcut_path()
        .map(|p| p.exists())
        .unwrap_or(false)
}

/// Create or remove the Startup shortcut to match `desired`.
pub fn sync(desired: bool) -> AppResult<bool> {
    if desired {
        install()?;
        Ok(true)
    } else {
        remove()?;
        Ok(false)
    }
}

pub fn install() -> AppResult<()> {
    let exe = std::env::current_exe().map_err(|e| {
        AppError::Other(format!("current_exe for startup shortcut: {e}"))
    })?;
    let exe = dunce_canonicalize(&exe)?;
    let shortcut = startup_shortcut_path()?;

    if let Some(parent) = shortcut.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // COM shortcut creation via PowerShell — no admin required for per-user Startup.
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut({shortcut})
$sc.TargetPath = {exe}
$sc.WorkingDirectory = {workdir}
$sc.Description = 'ForgeLauncher'
$sc.Save()
"#,
        shortcut = ps_quote(&shortcut),
        exe = ps_quote(&exe),
        workdir = ps_quote(
            exe.parent()
                .unwrap_or_else(|| Path::new("."))
        ),
    );

    run_powershell(&script)?;
    tracing::info!(path = %shortcut.display(), "startup shortcut installed");
    Ok(())
}

pub fn remove() -> AppResult<()> {
    let shortcut = startup_shortcut_path()?;
    if shortcut.exists() {
        std::fs::remove_file(&shortcut).map_err(|e| {
            AppError::Other(format!(
                "remove startup shortcut '{}': {e}",
                shortcut.display()
            ))
        })?;
        tracing::info!(path = %shortcut.display(), "startup shortcut removed");
    }
    Ok(())
}

fn run_powershell(script: &str) -> AppResult<()> {
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .status()
        .map_err(|e| AppError::Other(format!("powershell startup shortcut: {e}")))?;

    if status.success() {
        Ok(())
    } else {
        Err(AppError::Other(format!(
            "powershell startup shortcut failed with {status}"
        )))
    }
}

fn ps_quote(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\'', "''");
    format!("'{s}'")
}

fn dunce_canonicalize(path: &Path) -> AppResult<PathBuf> {
    // Prefer absolute path without \\?\ prefix when possible for shortcut TargetPath.
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| AppError::Other(format!("cwd: {e}")))?
            .join(path)
    };
    match std::fs::canonicalize(&abs) {
        Ok(p) => Ok(strip_verbatim_prefix(p)),
        Err(_) => Ok(abs),
    }
}

fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_path_ends_with_shortcut_name() {
        let path = startup_shortcut_path().unwrap();
        assert_eq!(path.file_name().unwrap(), SHORTCUT_NAME);
    }
}
