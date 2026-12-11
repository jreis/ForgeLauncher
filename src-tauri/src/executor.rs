use std::path::Path;
use std::process::Command as ProcessCommand;

use crate::error::{AppError, AppResult};
use crate::models::{ActionPayload, InternalAction};

/// Resolves and executes an OS-level search item action.
///
/// Internal/meta actions are handled by [`crate::state::AppState`] (they need app context).
pub fn execute(payload: &ActionPayload) -> AppResult<()> {
    match payload {
        ActionPayload::Url { target } => execute_url(target),
        ActionPayload::Exec { target } => execute_exec(target),
        ActionPayload::Directory { target } => execute_directory(target),
        ActionPayload::Shell { target } => execute_shell(target),
        ActionPayload::Internal { .. } => Err(AppError::Execution(
            "internal actions must be executed via AppState".into(),
        )),
    }
}

/// Pure resolution helpers used by tests and future dry-run UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedAction {
    OpenUrl(String),
    SpawnExecutable { program: String, args: Vec<String> },
    OpenDirectory(String),
    PowerShell { command: String },
    Internal(InternalAction),
}

pub fn resolve(payload: &ActionPayload) -> AppResult<ResolvedAction> {
    match payload {
        ActionPayload::Url { target } => {
            if target.trim().is_empty() {
                return Err(AppError::Execution("url target is empty".into()));
            }
            Ok(ResolvedAction::OpenUrl(target.clone()))
        }
        ActionPayload::Exec { target } => {
            let (program, args) = split_exec_target(target)?;
            Ok(ResolvedAction::SpawnExecutable { program, args })
        }
        ActionPayload::Directory { target } => {
            if target.trim().is_empty() {
                return Err(AppError::Execution("directory target is empty".into()));
            }
            Ok(ResolvedAction::OpenDirectory(target.clone()))
        }
        ActionPayload::Shell { target } => {
            if target.trim().is_empty() {
                return Err(AppError::Execution("shell target is empty".into()));
            }
            Ok(ResolvedAction::PowerShell {
                command: target.clone(),
            })
        }
        ActionPayload::Internal { action } => Ok(ResolvedAction::Internal(*action)),
    }
}

fn execute_url(target: &str) -> AppResult<()> {
    let resolved = resolve(&ActionPayload::Url {
        target: target.to_string(),
    })?;
    match resolved {
        ResolvedAction::OpenUrl(url) => {
            open::that(&url).map_err(|e| AppError::Execution(format!("open url '{url}': {e}")))?;
            tracing::info!(%url, "opened url");
            Ok(())
        }
        _ => unreachable!(),
    }
}

fn execute_exec(target: &str) -> AppResult<()> {
    let resolved = resolve(&ActionPayload::Exec {
        target: target.to_string(),
    })?;
    match resolved {
        ResolvedAction::SpawnExecutable { program, args } => {
            // Start Menu shortcuts must be opened via ShellExecute so Windows resolves them.
            if is_shortcut_path(&program) && args.is_empty() {
                open::that(&program).map_err(|e| {
                    AppError::Execution(format!("failed to launch shortcut '{program}': {e}"))
                })?;
                tracing::info!(%program, "launched shortcut");
                return Ok(());
            }

            ProcessCommand::new(&program)
                .args(&args)
                .spawn()
                .map_err(|e| {
                    AppError::Execution(format!("failed to launch '{program}': {e}"))
                })?;
            tracing::info!(%program, ?args, "launched executable");
            Ok(())
        }
        _ => unreachable!(),
    }
}

fn is_shortcut_path(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
}

fn execute_directory(target: &str) -> AppResult<()> {
    let resolved = resolve(&ActionPayload::Directory {
        target: target.to_string(),
    })?;
    match resolved {
        ResolvedAction::OpenDirectory(path) => {
            let path_obj = Path::new(&path);
            if !path_obj.exists() {
                return Err(AppError::Execution(format!(
                    "directory does not exist: {path}"
                )));
            }
            open::that(&path)
                .map_err(|e| AppError::Execution(format!("open directory '{path}': {e}")))?;
            tracing::info!(%path, "opened directory");
            Ok(())
        }
        _ => unreachable!(),
    }
}

fn execute_shell(target: &str) -> AppResult<()> {
    let resolved = resolve(&ActionPayload::Shell {
        target: target.to_string(),
    })?;
    match resolved {
        ResolvedAction::PowerShell { command } => {
            // Prefer pwsh, fall back to Windows PowerShell.
            let shell = if which_exists("pwsh") {
                "pwsh"
            } else {
                "powershell"
            };

            ProcessCommand::new(shell)
                .args(["-NoProfile", "-Command", &command])
                .spawn()
                .map_err(|e| {
                    AppError::Execution(format!("failed to run shell via {shell}: {e}"))
                })?;
            tracing::info!(%shell, %command, "ran shell command");
            Ok(())
        }
        _ => unreachable!(),
    }
}

fn split_exec_target(target: &str) -> AppResult<(String, Vec<String>)> {
    let target = target.trim();
    if target.is_empty() {
        return Err(AppError::Execution("exec target is empty".into()));
    }

    // Simple Windows-aware split: supports `"C:\Path With Spaces\app.exe" --flag`.
    let mut chars = target.chars().peekable();
    let program;
    let args;

    if chars.peek() == Some(&'"') {
        chars.next();
        let mut prog = String::new();
        for c in chars.by_ref() {
            if c == '"' {
                break;
            }
            prog.push(c);
        }
        program = prog;
        let rest: String = chars.collect();
        args = shell_words_split(rest.trim());
    } else {
        let mut parts = target.split_whitespace();
        program = parts.next().unwrap_or_default().to_string();
        args = parts.map(|s| s.to_string()).collect();
    }

    if program.is_empty() {
        return Err(AppError::Execution("exec program is empty".into()));
    }

    Ok((program, args))
}

fn shell_words_split(input: &str) -> Vec<String> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for c in input.chars() {
        match c {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn which_exists(program: &str) -> bool {
    ProcessCommand::new("where.exe")
        .arg(program)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_url() {
        let action = resolve(&ActionPayload::Url {
            target: "https://dev.azure.com".into(),
        })
        .unwrap();
        assert_eq!(
            action,
            ResolvedAction::OpenUrl("https://dev.azure.com".into())
        );
    }

    #[test]
    fn resolves_exec_with_args() {
        let action = resolve(&ActionPayload::Exec {
            target: "pwsh -NoLogo".into(),
        })
        .unwrap();
        assert_eq!(
            action,
            ResolvedAction::SpawnExecutable {
                program: "pwsh".into(),
                args: vec!["-NoLogo".into()],
            }
        );
    }

    #[test]
    fn resolves_quoted_exec_path() {
        let action = resolve(&ActionPayload::Exec {
            target: r#""C:\Program Files\App\app.exe" --flag"#.into(),
        })
        .unwrap();
        assert_eq!(
            action,
            ResolvedAction::SpawnExecutable {
                program: r"C:\Program Files\App\app.exe".into(),
                args: vec!["--flag".into()],
            }
        );
    }

    #[test]
    fn resolves_directory_and_shell() {
        assert!(matches!(
            resolve(&ActionPayload::Directory {
                target: r"D:\Repos".into()
            })
            .unwrap(),
            ResolvedAction::OpenDirectory(_)
        ));
        assert!(matches!(
            resolve(&ActionPayload::Shell {
                target: "Get-Date".into()
            })
            .unwrap(),
            ResolvedAction::PowerShell { .. }
        ));
    }

    #[test]
    fn rejects_empty_targets() {
        assert!(resolve(&ActionPayload::Url {
            target: "  ".into()
        })
        .is_err());
        assert!(resolve(&ActionPayload::Exec {
            target: "".into()
        })
        .is_err());
    }

    #[test]
    fn resolves_internal_actions() {
        let action = resolve(&ActionPayload::Internal {
            action: crate::models::InternalAction::ReloadConfig,
        })
        .unwrap();
        assert_eq!(
            action,
            ResolvedAction::Internal(crate::models::InternalAction::ReloadConfig)
        );
    }
}
