# ForgeLauncher Architecture

## Design principles

1. **Providers are data sources** — they refresh and expose `SearchItem`s. They do not execute actions or rank results.
2. **Search is centralized** — `SearchEngine` fuzzy-matches and ranks with history.
3. **Execution is centralized** — `executor` resolves `ActionPayload` into OS operations.
4. **UI is thin** — keyboard navigation + IPC only.
5. **Config is reloadable** — TOML on disk; no rebuild for command changes.

## Module map

| Module | Responsibility |
|--------|----------------|
| `models` | `Command`, `CommandKind`, `SearchItem`, `SearchResult`, `HistoryEntry`, `ActionPayload`, `AppConfig` |
| `providers` | `Provider` trait, `ProviderRegistry`, static / apps / ADO / builtin |
| `startup` | Per-user Startup-folder `.lnk` install/remove |
| `search` | nucleo-matcher ranking |
| `history` | SQLite usage counters + timestamps |
| `executor` | url / exec / directory / shell |
| `config` / `paths` | Lenient TOML load, AppData paths |
| `hotkey` | Caps+Space hook + Alt+Space shortcut |
| `state` | Shared `AppState` |
| `ipc` | Tauri commands for the UI |

## Adding a provider (e.g. Azure DevOps)

```rust
pub struct AzureDevOpsProvider { /* client, cache */ }

impl Provider for AzureDevOpsProvider {
    fn id(&self) -> &str { "ado" }
    fn name(&self) -> &str { "Azure DevOps" }
    fn refresh(&mut self) -> Result<(), String> { /* fetch repos/wikis */ Ok(()) }
    fn get_items(&self) -> Vec<SearchItem> { /* cached items */ vec![] }
}
```

Register in `AppState::initialize`:

```rust
registry.register(Box::new(AzureDevOpsProvider::new(settings)?));
```

Optionally extend `ActionPayload` with new variants (`OpenWorkItem`, `CheckoutBranch`, …) and handle them in `executor`.

## Search ranking

For non-empty queries:

1. nucleo fuzzy score (desc)
2. `execution_count` (desc)
3. `last_executed` (desc)

Empty query shows history-ordered favorites.

## Why nucleo-matcher

- Built for editor/launcher embedding (Helix)
- Multi-atom queries (`wi dlq`) and abbreviations (`rw`)
- Faster path than pulling in the full `skim` TUI stack
