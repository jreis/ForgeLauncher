# Parallel contract (v0.1)

Frozen interface for the first parallel pass. Implement these names so the crates compile together. Behavior that this file does not specify stays inside the owning crate.

The existing Tauri app under `src/` and `src-tauri/` is a prior implementation. Do not edit it. Do not delete it. The new crates are the spec's headless core.

Host for this pass: Linux, rustc 1.100.1. Windows APIs compile only behind `cfg(windows)`. Do not claim a Windows or Morph run that did not happen.

## forge-core

```rust
pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;
pub const PRIMARY_ACTION_ID: &str = "run";

pub struct Item {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub source_id: String,
    pub tags: Vec<String>,
    pub actions: Vec<Action>,
}

pub struct Action {
    pub id: String,
    pub label: String,
    pub kind: ActionKind,
}

pub enum ActionKind {
    Process { program: String, args: Vec<String>, working_directory: Option<String> },
    Url { target: String },
    Directory { path: String },
}

pub struct ExecutionRequest {
    pub item_id: String,
    pub action_id: String,
    pub user_arguments: Vec<String>,
}

pub struct ExecutionResult {
    pub success: bool,
    pub message: String,
    pub diagnostic_code: Option<String>,
}

pub struct Catalog {
    pub schema_version: u32,
    pub items: Vec<Item>,
}

pub struct CommandInput {
    pub id: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub kind: String,
    pub program: Option<String>,
    pub args: Vec<String>,
    pub target: Option<String>,
    pub working_directory: Option<String>,
}

pub enum ValidateError {
    UnsupportedSchema { found: u32 },
    DuplicateId { id: String },
    EmptyId,
    EmptyName { id: String },
    UnknownKind { id: String, kind: String },
    EmptyProgram { id: String },
    InvalidUrl { id: String, target: String },
    EmptyDirectory { id: String },
    EmptyWorkingDirectory { id: String },
}

pub fn catalog_from_commands(schema_version: u32, commands: &[CommandInput]) -> Result<Catalog, ValidateError>;
pub fn rank<'a>(query: &str, items: &'a [Item]) -> Vec<&'a Item>;
```

`Catalog::find_item(&self, id: &str) -> Option<&Item>`.

`Catalog::primary_action(&self, item_id: &str) -> Option<&Action>` returns the action whose id is `PRIMARY_ACTION_ID`.

`ExecutionResult::success(message)` and `ExecutionResult::failure(code, message)`.

`ValidateError` implements `Display` with a sentence that names the command id when the variant has one.

`catalog_from_commands` rules:

- `schema_version` must equal `SUPPORTED_SCHEMA_VERSION`.
- Reject duplicate ids, empty ids, and empty names.
- `kind` is `process`, `url`, or `directory`. Anything else is `UnknownKind`.
- `process` requires a non-empty `program`. `args` may be empty. A present `working_directory` must be non-empty.
- `url` requires `target` to be an absolute `http` or `https` URL with a host. Reject other schemes, empty targets, and unparseable strings.
- `directory` requires a non-empty `target`. Do not check that the path exists here.
- Each accepted command becomes one `Item`. `source_id` is `"config"`. `title` is the command name. `tags` are the keywords. `subtitle` is the program, the URL, or the directory path. One action, id `run`, label `Open`, kind mapped from the command. Do not join `program` and `args` into one string.

`rank` rules:

- Trim the query. Unicode-lowercase the query, titles, and tags before comparing. An empty trimmed query returns every item.
- A non-empty query keeps items whose title or any tag matches. Best tier wins: exact, then prefix, then substring, then subsequence. A subsequence match requires every query character to appear in order in that one field.
- Tie-break by lowercased title, then id. No recency and no network.

## forge-config

```rust
pub enum ConfigError {
    Io { path: String, message: String },
    Parse { message: String },
    Invalid { message: String },
}

pub fn load_catalog_str(input: &str) -> Result<Catalog, ConfigError>;
pub fn load_catalog_path(path: &Path) -> Result<Catalog, ConfigError>;
```

TOML shape is the spec example: `schema_version`, then `[[commands]]` tables with `id`, `name`, `keywords`, `kind`, and kind-specific `program` / `args` / `target` / `working_directory`. Missing `schema_version` is a parse or invalid error. Map fields into `CommandInput` and call `catalog_from_commands`. Put that function's `Display` text into `ConfigError::Invalid`.

Checked-in example: `config/example.toml`, copied from the spec, including the non-portable VS Code entry.

## forge-platform-win

```rust
pub trait Opener {
    fn spawn_process(&self, program: &str, args: &[String], working_directory: Option<&Path>) -> ExecutionResult;
    fn open_url(&self, url: &str) -> ExecutionResult;
    fn open_directory(&self, path: &Path) -> ExecutionResult;
}

pub struct SystemOpener;
pub fn execute(kind: &ActionKind, opener: &dyn Opener) -> ExecutionResult;
```

`execute` checks safety, then calls the opener:

- `process`: call `spawn_process`. Never use a shell, `cmd /c`, or `pwsh -Command`.
- `url`: if the scheme is not `http` or `https`, return failure `invalid-url` and do not call the opener. Otherwise `open_url`.
- `directory`: if the path is missing or is not a directory, return failure `directory-not-found` and do not call the opener. Otherwise `open_directory`.

`SystemOpener::spawn_process` uses `std::process::Command::new(program).args(args)` and `current_dir` when set. Spawn and do not wait. Success means the OS accepted the process. Failure code `process-spawn-failed`.

`SystemOpener::open_url` and `open_directory` on non-Windows return failure `unsupported-platform` and must not launch a browser or file manager. On Windows, open the URL with the Win32 shell (`ShellExecuteW`, operation `open`) and open a directory with `explorer.exe` and the path as one argument. Add the `windows` crate only as a Windows-target dependency.

## forge-cli binary `forge`

```text
forge [--config PATH] list
forge [--config PATH] search <QUERY>
forge [--config PATH] run <ID>
```

Default config path: on Windows, `%APPDATA%\ForgeLauncher\config.toml`; elsewhere, `$XDG_CONFIG_HOME/ForgeLauncher/config.toml` or `~/.config/ForgeLauncher/config.toml`. Missing default path or missing file is exit 2.

`list` and `search` print tab-separated `id`, `title`, `kind`, `target`. Search prints ranked matches only. No matches is empty stdout and exit 0. An empty search query lists every command in rank order.

`run` loads the catalog, finds the item, and executes its `run` action through `execute` and `SystemOpener`. Print the result message to stdout. Exit 0 on success, 1 on execution failure, 2 on usage or config errors.

`FORGE_DRY_RUN=1` skips `SystemOpener`. After the same validation, print one stdout line: `dry-run: process <program> <args...>`, `dry-run: url <url>`, or `dry-run: directory <path>`. A missing directory still fails before that line.

Help on `-h` or no args. Exit 2 for unknown flags.

## Out of scope for this pass

Morph UI wiring, global hotkeys, file watching, Azure DevOps, shell actions, credentials, and plugin SDKs.
