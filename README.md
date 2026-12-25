# ForgeLauncher

Keyboard-first developer launcher for Windows 11 — a Raycast/Alfred-style command palette that opens URLs, apps, folders, and PowerShell commands in milliseconds.

**Stack:** Rust · Tauri v2 · SQLite · TOML · nucleo fuzzy search

## Vision

Stop navigating browsers, Azure DevOps trees, Explorers, and Start menus. Press a hotkey, type a few characters, execute.

```
repo watchlist   → open ADO URL
wiki dlq         → open wiki page
pwsh / nvim      → launch tools
repos            → open D:\Repos
```

Target search latency: **&lt; 50 ms** (budget &lt; 100 ms). Cold start target: **&lt; 500 ms**.

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│  UI (vanilla HTML/JS)  — search box + results list      │
└────────────────────────────┬────────────────────────────┘
                             │ Tauri IPC
┌────────────────────────────▼────────────────────────────┐
│  AppState                                                │
│  ├─ ProviderRegistry  ← StaticTomlProvider (MVP)         │
│  ├─ SearchEngine      ← nucleo-matcher + history ranking │
│  ├─ HistoryStore      ← SQLite                           │
│  ├─ Executor          ← url | exec | directory | shell   │
│  └─ Hotkey            ← Caps+Space hook / Alt+Space      │
└─────────────────────────────────────────────────────────┘
```

### Provider abstraction

```rust
trait Provider {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn refresh(&mut self) -> Result<(), String>;
    fn get_items(&self) -> Vec<SearchItem>;
}
```

The MVP ships `StaticTomlProvider`. Future providers (Azure DevOps, Git, Windows apps, PowerShell scripts, plugins) plug into `ProviderRegistry` without redesigning search or UI.

### Fuzzy search choice: **nucleo-matcher**

| Option | Role | Fit for ForgeLauncher |
|--------|------|------------------------|
| **nucleo / nucleo-matcher** | SIMD fuzzy matcher used by Helix | **Chosen** — embeddable, fast, abbreviation-friendly |
| skim | Full TUI fuzzy finder | Heavier; nucleo is its modern matcher lineage |

Ranking order: **fuzzy score → usage frequency → last used**.

### Hotkeys

| Binding | Mechanism |
|---------|-----------|
| `Alt+Space` (default) | `tauri-plugin-global-shortcut` — coexists with HyperForge |
| `Ctrl+Space` (fallback) | Same API |
| `Caps+Space` (optional) | Win32 `WH_KEYBOARD_LL` — Caps held as a modifier |

**HyperForge users:** default Alt+Space is intentional so Caps→Hyper keeps working. Set `hotkey = "Caps+Space"` only if nothing else owns Caps.

### System tray

Right-click the tray icon for **Show**, **Reload config**, **Open config folder**, **Edit commands.toml**, **Start on login**, and **Quit**. Left-click shows the launcher. Focus loss hides the window (Raycast-style).

### Providers

| Provider | Source | Enable |
|----------|--------|--------|
| Static TOML | `%APPDATA%\ForgeLauncher\commands.toml` | always |
| Built-in | reload / config / startup / quit | always |
| Start Menu apps | `%APPDATA%` + `%ProgramData%` Start Menu `.lnk` | `enable_apps_provider = true` |
| Azure DevOps | repos + wikis via REST | `[azure_devops] enabled = true` + `FORGE_ADO_PAT` |

Azure DevOps example:

```toml
[azure_devops]
enabled = true
organization = "my-org"
projects = ["MyProject"]   # optional filter
```

```powershell
$env:FORGE_ADO_PAT = "your-pat-here"   # Code (Read) + Wiki (Read) is enough
```

### Config locations

| File | Path |
|------|------|
| Settings | `%APPDATA%\ForgeLauncher\config.toml` |
| Commands | `%APPDATA%\ForgeLauncher\commands.toml` |
| History DB | `%LOCALAPPDATA%\ForgeLauncher\history.db` |

Defaults are created on first run. Edit TOML and press **Ctrl+R** in the launcher (or restart) to reload — no rebuild.

## Project structure

```
ForgeLauncher/
├── src/                      # Launcher UI
│   ├── index.html
│   ├── main.js
│   └── styles.css
├── src-tauri/
│   ├── assets/               # Default TOML templates
│   ├── capabilities/
│   ├── src/
│   │   ├── lib.rs            # App bootstrap
│   │   ├── models.rs         # SearchItem, Command, …
│   │   ├── providers/        # Provider trait + static TOML
│   │   ├── search.rs         # nucleo ranking
│   │   ├── history.rs        # SQLite usage tracking
│   │   ├── executor.rs       # Action resolution + run
│   │   ├── hotkey.rs         # Global hotkey / Caps hook
│   │   ├── config.rs         # TOML loading (lenient)
│   │   ├── ipc.rs            # Tauri commands
│   │   └── state.rs          # Shared AppState
│   ├── Cargo.toml
│   └── tauri.conf.json
├── package.json
└── README.md
```

## Prerequisites

- Windows 11
- [Rust stable](https://rustup.rs/) (MSVC toolchain)
- [Node.js LTS](https://nodejs.org/) (for `@tauri-apps/cli`)
- WebView2 (preinstalled on Windows 11)
- Visual Studio Build Tools with C++ workload

## Build

```powershell
cd C:\Users\jason\code\ForgeLauncher
npm install
npm run build
```

Debug / iterative:

```powershell
npm run dev
```

Unit tests:

```powershell
npm run test:rust
# or
cargo test --manifest-path src-tauri/Cargo.toml
```

## Run

After a release build, launch:

```powershell
# from repo root (MSVC env required for first compile)
cd src-tauri
cargo build --release
.\target\release\forge-launcher.exe
```

Or stay in `npm run dev` during development (from repo root, with MSVC tools on `PATH`).

Installer artifacts (when using `npm run build`):

- `src-tauri\target\release\bundle\nsis\ForgeLauncher_0.1.0_x64-setup.exe`
- `src-tauri\target\release\bundle\msi\ForgeLauncher_0.1.0_x64_en-US.msi`

1. Press **Alt+Space** (active binding shown in the UI hint).
2. Type a query (`rw`, `wi dlq`, `pwsh`, `reload`, …).
3. **↑/↓** to select, **Enter** to run, **Esc** (or click away) to hide.
4. Edit commands via tray → **Edit commands.toml**, or type `edit commands`, then reload.

### Example `commands.toml`

```toml
[[command]]
name = "repo watchlist"
kind = "url"
target = "https://dev.azure.com/company/watchlist"
aliases = ["rw"]

[[command]]
name = "wiki dlq"
kind = "url"
target = "https://wiki.company.com/dlq"

[[command]]
name = "pwsh"
kind = "exec"
target = "pwsh"

[[command]]
name = "repos"
kind = "directory"
target = "D:\\Repos"

[[command]]
name = "echo hello"
kind = "shell"
target = "Write-Host 'hello from ForgeLauncher'"
```

Supported kinds: `url` · `exec` · `directory` · `shell` (PowerShell).

Malformed TOML does **not** crash the app — a warning appears in the launcher UI.

## Future extension strategy

Designed for, **not** implemented yet:

| Feature | Extension point |
|---------|-----------------|
| Azure DevOps repo / wiki / work-item search | New `Provider` impl + HTTP client |
| Git branch actions | `Provider` over local repos |
| Windows applications provider | Index Start Menu / AppX |
| PowerShell scripts provider | Scan a scripts directory |
| Clipboard utilities | New `ActionPayload` variants |
| AI command understanding | Pre-processor before `SearchEngine` |
| Plugin system | Dynamic `Provider` loading from WASM/DLL |
| Themes / aliases | UI CSS variables + `Command.aliases` (aliases already exist) |

Keep providers pure data sources; keep ranking and execution centralized.

## Cargo dependencies (core)

- `tauri` / `tauri-plugin-global-shortcut` / `tauri-plugin-opener`
- `nucleo-matcher` — fuzzy matching
- `rusqlite` (bundled) — usage history
- `toml` + `serde` — config
- `tracing` / `tracing-subscriber` — structured logs
- `windows` — Caps+Space low-level hook
- `open`, `chrono`, `parking_lot`, `thiserror`, `dirs`

## Headless core (spec v0.1)

The Tauri app above is unchanged. Spec v0.1 adds a headless Rust workspace beside it. Morph is not integrated. The UI framework stays as it is until `docs/MORPH_FEASIBILITY.md` records an explicit Morph gate GO. The current feasibility note is CONDITIONAL, not GO. Reasons are in `docs/ARCHITECTURE_DECISIONS.md`.

This host is Linux. `forge` can list, search, and spawn a process. Opening a URL or a directory is unsupported until a Windows run: the platform adapter returns `unsupported-platform` and does not launch a browser or a file manager.

The new crates have no shell action, no credentials, and no Azure DevOps client. The CLI reads config when the process starts. It does not watch the file. It prints success or failure and exits. Palette close-on-success is deferred to M2. Hotkeys are unchanged.

### Workspace layout

```
ForgeLauncher/
├── Cargo.toml                 # workspace; src-tauri is excluded
├── crates/
│   ├── forge-core/            # items, validation, ranking
│   ├── forge-config/          # TOML catalog loader
│   ├── forge-platform-win/    # process / URL / directory execution
│   └── forge-cli/             # `forge` binary
├── config/
│   └── example.toml           # spec example, including a non-portable path
├── docs/
│   ├── PARALLEL_CONTRACT.md   # frozen shared types
│   └── ARCHITECTURE_DECISIONS.md
├── tests/
│   └── harness/               # end-to-end checks (package forge-harness)
├── src/                       # existing Tauri UI
└── src-tauri/                 # existing Tauri app, excluded from the workspace
```

Shared types are the frozen contract in `docs/PARALLEL_CONTRACT.md`. Directory existence is checked at execution, not when the TOML is parsed, so `config/example.toml` can load on a machine that does not have the example path.

### Tests

From the repository root:

```bash
cargo test
cargo test -p forge-harness
```

### CLI

```bash
cargo run -p forge-cli -- --config config/example.toml list
cargo run -p forge-cli -- --config config/example.toml search github
```

After `cargo build -p forge-cli`, the binary is `target/debug/forge`:

```bash
./target/debug/forge --config config/example.toml list
./target/debug/forge --config config/example.toml search github
```

`list` and `search` print tab-separated `id`, `title`, `kind`, and `target`. Search prints ranked matches only. `run <id>` executes that command's `run` action and prints the result message. Exit 0 on success, 1 on execution failure, 2 on usage or config errors. `FORGE_DRY_RUN=1` prints one `dry-run:` line after the same validation instead of launching. A missing directory still fails before that line.

Default config path: `%APPDATA%\ForgeLauncher\config.toml` on Windows; `$XDG_CONFIG_HOME/ForgeLauncher/config.toml` or `~/.config/ForgeLauncher/config.toml` elsewhere. A missing default path exits 2. `--config` overrides it.

## License

Private / personal use unless otherwise stated.
