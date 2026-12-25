//! Headless harness: list, search, and run configured commands.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use forge_config::{load_catalog_path, ConfigError};
use forge_core::{ActionKind, Catalog, ExecutionResult, Item, PRIMARY_ACTION_ID};
use forge_platform_win::{execute, Opener, SystemOpener};

fn main() -> ExitCode {
    match try_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(AppError::Exec(message)) => {
            println!("{message}");
            ExitCode::from(1)
        }
        Err(AppError::Usage(message)) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
        Err(AppError::NoArgs) => {
            print_help();
            ExitCode::from(2)
        }
    }
}

enum AppError {
    Exec(String),
    Usage(String),
    NoArgs,
}

enum Command {
    List,
    Search(String),
    Run(String),
    Help,
}

struct Args {
    config: Option<PathBuf>,
    command: Command,
}

fn try_main() -> Result<(), AppError> {
    let args = parse_args()?;
    if matches!(args.command, Command::Help) {
        print_help();
        return Ok(());
    }
    let config_path = match args.config {
        Some(path) => path,
        None => default_config_path().map_err(AppError::Usage)?,
    };
    let catalog = load_catalog_path(&config_path)
        .map_err(|err| AppError::Usage(format_config_error(&err)))?;
    match args.command {
        Command::List => {
            for item in &catalog.items {
                if let Some(line) = format_item(item) {
                    println!("{line}");
                }
            }
        }
        Command::Search(query) => {
            for item in forge_core::rank(&query, &catalog.items) {
                if let Some(line) = format_item(item) {
                    println!("{line}");
                }
            }
        }
        Command::Run(id) => run_command(&catalog, &id)?,
        Command::Help => unreachable!("help returns before the catalog is loaded"),
    }
    Ok(())
}

fn run_command(catalog: &Catalog, id: &str) -> Result<(), AppError> {
    if catalog.find_item(id).is_none() {
        return Err(AppError::Usage(format!("unknown command id: {id}")));
    }
    let action = catalog.primary_action(id).ok_or_else(|| {
        AppError::Usage(format!("command {id} has no action {PRIMARY_ACTION_ID}"))
    })?;
    let kind = &action.kind;
    if dry_run() {
        let result = execute(kind, &NoopOpener);
        if !result.success {
            return Err(AppError::Exec(result.message));
        }
        println!("{}", dry_run_line(kind));
        return Ok(());
    }
    let result = execute(kind, &SystemOpener);
    if result.success {
        println!("{}", result.message);
        Ok(())
    } else {
        Err(AppError::Exec(result.message))
    }
}

fn dry_run() -> bool {
    std::env::var("FORGE_DRY_RUN").ok().as_deref() == Some("1")
}

fn dry_run_line(kind: &ActionKind) -> String {
    match kind {
        ActionKind::Process { program, args, .. } => {
            let mut line = format!("dry-run: process {program}");
            for arg in args {
                line.push(' ');
                line.push_str(arg);
            }
            line
        }
        ActionKind::Url { target } => format!("dry-run: url {target}"),
        ActionKind::Directory { path } => format!("dry-run: directory {path}"),
    }
}

fn format_item(item: &Item) -> Option<String> {
    let action = item
        .actions
        .iter()
        .find(|action| action.id == PRIMARY_ACTION_ID)?;
    let (kind, target) = match &action.kind {
        ActionKind::Process { program, .. } => ("process", program.clone()),
        ActionKind::Url { target } => ("url", target.clone()),
        ActionKind::Directory { path } => ("directory", path.clone()),
    };
    Some(format!("{}\t{}\t{kind}\t{target}", item.id, item.title))
}

fn format_config_error(err: &ConfigError) -> String {
    let detail = match err {
        ConfigError::Io { path, message } => format!("{path}: {message}"),
        ConfigError::Parse { message } | ConfigError::Invalid { message } => message.clone(),
    };
    format!("config error: {detail}")
}

fn default_config_path() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        let appdata = env_path("APPDATA").ok_or_else(|| {
            "APPDATA is not set; cannot resolve the default config path".to_string()
        })?;
        Ok(appdata.join("ForgeLauncher").join("config.toml"))
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = env_path("XDG_CONFIG_HOME") {
            return Ok(xdg.join("ForgeLauncher").join("config.toml"));
        }
        let home = env_path("HOME")
            .ok_or_else(|| "HOME is not set; cannot resolve the default config path".to_string())?;
        Ok(home
            .join(".config")
            .join("ForgeLauncher")
            .join("config.toml"))
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn parse_args() -> Result<Args, AppError> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.is_empty() {
        return Err(AppError::NoArgs);
    }
    if raw.iter().any(|arg| arg == "-h") {
        return Ok(Args {
            config: None,
            command: Command::Help,
        });
    }

    let mut config = None;
    let mut positional = Vec::new();
    let mut iter = raw.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "--config" {
            let path = iter
                .next()
                .ok_or_else(|| AppError::Usage("missing path after --config".into()))?;
            if config.is_some() {
                return Err(AppError::Usage("--config specified more than once".into()));
            }
            config = Some(PathBuf::from(path));
        } else if arg.starts_with('-') {
            return Err(AppError::Usage(format!("unknown flag: {arg}")));
        } else {
            positional.push(arg);
        }
    }

    let command = match positional.as_slice() {
        [cmd] if cmd == "list" => Command::List,
        [cmd, query] if cmd == "search" => Command::Search(query.clone()),
        [cmd, id] if cmd == "run" => Command::Run(id.clone()),
        [cmd, ..] if cmd == "list" => {
            return Err(AppError::Usage("list does not take arguments".into()));
        }
        [cmd, ..] if cmd == "search" => {
            return Err(AppError::Usage("search requires exactly one query".into()));
        }
        [cmd, ..] if cmd == "run" => {
            return Err(AppError::Usage(
                "run requires exactly one command id".into(),
            ));
        }
        [cmd, ..] => return Err(AppError::Usage(format!("unknown command: {cmd}"))),
        [] => return Err(AppError::Usage("missing command".into())),
    };
    Ok(Args { config, command })
}

fn print_help() {
    println!(
        "\
ForgeLauncher

Usage:
  forge [--config PATH] list
  forge [--config PATH] search QUERY
  forge [--config PATH] run ID

Options:
  --config PATH   Config file. Default: %APPDATA%\\ForgeLauncher\\config.toml
                  on Windows, otherwise $XDG_CONFIG_HOME/ForgeLauncher/config.toml
                  or ~/.config/ForgeLauncher/config.toml
  -h              Show this help

FORGE_DRY_RUN=1 prints the action instead of launching it.
Exit codes: 0 success, 1 execution failure, 2 usage or config error."
    );
}

/// Validation-only opener. Dry-run uses this so SystemOpener never runs.
struct NoopOpener;

impl Opener for NoopOpener {
    fn spawn_process(
        &self,
        _program: &str,
        _args: &[String],
        _working_directory: Option<&Path>,
    ) -> ExecutionResult {
        ExecutionResult::success("dry-run")
    }

    fn open_url(&self, _url: &str) -> ExecutionResult {
        ExecutionResult::success("dry-run")
    }

    fn open_directory(&self, _path: &Path) -> ExecutionResult {
        ExecutionResult::success("dry-run")
    }
}
