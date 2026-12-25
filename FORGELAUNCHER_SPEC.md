# ForgeLauncher: Product and Implementation Specification

**Status:** Draft v0.1  
**Target:** Windows 11, keyboard-first developers  
**Initial stack:** Rust core; Morph UI candidate; PowerShell 7 integration  
**Audience:** Human maintainer and autonomous coding agents

## 1. Vision

ForgeLauncher is a programmable, keyboard-first command environment for Windows. Inspired by Executor's sense of limitless possibility, Neovim's composability, fzf's search experience, and PowerShell's automation, it lets users discover *things*, choose *actions*, and compose *workflows*.

**Product promise:** Simple to use, powerful to customize, easy to extend without rebuilding.

**Positioning:** Not another general-purpose Start-menu replacement. ForgeLauncher specializes in developer contexts: repositories, solutions, terminals, scripts, documentation, and eventually Azure DevOps resources.

## 2. Goals and non-goals

### MVP goals
1. Launch a searchable command palette with a keyboard shortcut or explicit executable invocation.
2. Load user-defined commands from a local TOML file without recompiling.
3. Search commands using deterministic, ranked matching; support keyboard selection and execution.
4. Open an executable, URL, or directory safely with clear error reporting.
5. Keep the command engine independent of the UI framework.
6. Demonstrate one complete end-to-end path on Windows 11.

### Non-goals for v0.1
- Full plugin SDK or marketplace.
- Azure DevOps authentication or live API search.
- AI-driven execution or arbitrary natural-language shell execution.
- Comprehensive filesystem indexing, Everything integration, or zoxide integration.
- Complex workflow DAGs, background job scheduling, or cloud sync.
- Production-grade installers and auto-update.

## 3. Critical feasibility gate: Morph

Morph is an early-stage native UI framework that compiles JSX/TypeScript-like source to native code. Its Windows support and API surface must be *tested*, not assumed. The Rust core / Morph UI boundary is an architectural proposal, not a verified integration.

Before implementing the full UI, produce `docs/MORPH_FEASIBILITY.md` with reproducible evidence for:

| Test | Required evidence |
|---|---|
| Windows build | Toolchain versions, exact commands, successful executable |
| Text input | Search field receives and updates typed input |
| Keyboard events | Up/Down, Enter, Escape work reliably |
| Native invocation | Proven way to call a Windows native function or external process |
| Rust boundary | Minimal verified FFI/IPC experiment, or documented failure |
| Window controls | Frameless, topmost, focus, hide/show support or gaps |
| Distribution | Output size, dependencies, startup behavior |

**Decision rule:** If Morph cannot support keyboard input and a working command-execution boundary in a bounded spike (suggested 90 minutes), stop integration work. Preserve the core and document a fallback UI evaluation (e.g., Slint, egui, or Tauri) without silently switching frameworks. A global hotkey may initially be supplied by AutoHotkey/HyperForge.

Reference: https://morph.levizr.com/ and https://github.com/levizr/morph

## 4. Architecture

Keep four concerns separate:

1. **Core domain (Rust):** command definitions, source results, action types, validation, ranking, execution request/result models.
2. **Providers (Rust):** initial static TOML command provider; future Git repository, zoxide, PowerShell, and Azure DevOps providers.
3. **Platform adapter (Windows):** launch programs with argument arrays, open URLs/folders via Windows shell, manage hotkey/window behavior where feasible.
4. **Presentation adapter (Morph candidate):** text input, results, selection, action dispatch, error display. No business rules or filesystem scanning embedded in UI components.

### Boundary strategy

First build and test the core as a Rust library plus a small CLI harness. Investigate Morph interoperability independently. Prefer a narrow, versioned request/response interface, such as a C ABI with explicit memory ownership or local IPC, **only after a working prototype proves support**. Do not assume direct Rust imports are available from Morph. Avoid a permanent extra background service solely to work around an unverified UI limitation without documenting its costs.

### Domain contracts (conceptual)

- `Item`: stable ID, title, subtitle, source ID, tags, and available actions.
- `Action`: stable ID, label, action kind, and validated target/arguments.
- `Source`: yields items for a query, initially from local configuration.
- `ExecutionRequest`: item ID, action ID, optional user arguments.
- `ExecutionResult`: success/failure, message, optional diagnostic code.

These are conceptual contracts; agents should propose idiomatic Rust types and tests before freezing public interfaces.

## 5. Configuration

Use TOML under `%APPDATA%\ForgeLauncher\config.toml` by default; permit an explicit `--config` override for testing. Include a checked-in example. Support a documented schema version.

Example:

```toml
schema_version = 1

[[commands]]
id = "powershell"
name = "PowerShell 7"
keywords = ["pwsh", "terminal"]
kind = "process"
program = "pwsh.exe"
args = []

[[commands]]
id = "github"
name = "GitHub"
keywords = ["git", "web"]
kind = "url"
target = "https://github.com/"

[[commands]]
id = "code-repo"
name = "Open repository in VS Code"
keywords = ["repo", "code"]
kind = "process"
program = "code.cmd"
args = ["C:\\Users\\jreis\\code\\registrations-web"]
```

Treat the final entry as an example requiring local path and executable resolution, not a portable default. Do not invoke a shell to concatenate `program` and `args`. Resolve executables with clear errors. Do not automatically execute commands merely because a configuration file changes.

## 6. Interaction design

- Palette defaults to a compact, dark search box with a result list.
- Input is focused when opened.
- Typing filters results immediately; empty query shows pinned or recent commands, otherwise all configured commands for MVP.
- Up/Down navigates; Enter executes; Escape dismisses; Ctrl+J/K may be added as aliases.
- Selected row displays name, subtitle/target, and action hint.
- Execution failures are visible and do not silently close the palette.
- Support keyboard-only use; mouse interaction is optional but should not be broken.
- Global shortcut is configurable in a later milestone; avoid hard-coding CapsLock+Space until conflicts and Windows handling are tested.

### Search ranking v0.1

Case-insensitive normalized matching: exact name/keyword > prefix > substring > subsequence. Stable tie-break by command name then ID. No network calls while typing. Add recency weighting only after baseline correctness is established.

## 7. Execution and safety

- `process`: launch a known executable with explicit argument vector and optional validated working directory.
- `url`: accept only `http` and `https` initially; use the OS default browser.
- `directory`: open a local existing directory with the OS shell.
- Reject duplicate IDs, unknown action kinds, malformed URLs, and invalid configuration with actionable diagnostics.
- Never use `cmd /c` or `pwsh -Command` implicitly to execute arbitrary untrusted text.
- PowerShell scripts are an explicit future action kind, opt-in and clearly identified; do not bypass execution policy or silently elevate privileges.
- Do not store credentials or tokens in TOML. Never log secrets or full environment-variable dumps.
- Show explicit confirmation for future destructive or privileged actions.

## 8. Suggested repository layout

```text
ForgeLauncher/
  FORGELAUNCHER_SPEC.md
  README.md
  Cargo.toml
  crates/
    forge-core/          # models, validation, ranking
    forge-config/        # TOML loading
    forge-platform-win/  # process/URL/directory execution
    forge-cli/           # executable test harness
  ui/
    morph/               # only after feasibility gate
  config/
    example.toml
  docs/
    MORPH_FEASIBILITY.md
    ARCHITECTURE_DECISIONS.md
  tests/
```

Layout may change after a justified architecture decision; preserve separation of concerns.

## 9. Implementation milestones and acceptance criteria

### M0: Framework spike
- [ ] Build Morph hello-world on Windows.
- [ ] Verify typing, key events, and native execution boundary.
- [ ] Record supported/unsupported window behavior.
- [ ] Decide `GO`, `CONDITIONAL`, or `NO-GO` with evidence.

### M1: Headless vertical slice
- [ ] Rust workspace builds with stable toolchain.
- [ ] CLI loads TOML, lists and searches commands, executes selected command.
- [ ] Unit tests cover parsing, validation, ranking, empty query, duplicates, and errors.
- [ ] Integration tests use safe fixture commands and temporary paths.

### M2: UI vertical slice
- [ ] Morph palette renders configured commands.
- [ ] Search updates results and preserves a valid selection.
- [ ] Keyboard-only execution works end to end.
- [ ] Errors are shown without crashing.
- [ ] UI and core remain independently testable.

### M3: Windows launcher ergonomics
- [ ] Show/hide and focus behavior tested.
- [ ] Global shortcut demonstrated, or documented AutoHotkey workaround.
- [ ] Launch latency and idle memory measured on a real Windows machine; report measurements, not invented targets.
- [ ] README contains setup, run, build, config, troubleshooting.

**MVP done:** On Windows 11, a user can add a TOML command, restart or reload configuration, find it from the palette using only the keyboard, execute it, and see success/failure feedback without recompiling the command engine.

## 10. Agent work allocation

**Agent A: Morph feasibility (owns `ui/morph/` and `docs/MORPH_FEASIBILITY.md`)**  
Deliver a minimal runnable Windows proof, documented limitations, and an interoperability recommendation. Do not fabricate API names.

**Agent B: Rust core (owns `crates/forge-core/` and `crates/forge-config/`)**  
Deliver domain models, TOML parser, validation, deterministic ranking, and unit tests. No UI dependencies.

**Agent C: Windows adapter + CLI (owns `crates/forge-platform-win/` and `crates/forge-cli/`)**  
Deliver safe process/URL/directory execution and a CLI harness. Coordinate shared contracts with Agent B before coding.

**Agent D: Integrator/reviewer (owns README, integration tests, architecture decisions)**  
After A–C produce stable interfaces, wire UI to core if feasible, run end-to-end tests, review security and build reproducibility. Avoid simultaneous edits to shared manifests; use separate branches and review integration commits.

### Agent operating rules

1. Read this spec first and report assumptions and blockers.
2. Verify Morph behavior from installed tooling or official docs; never invent undocumented APIs.
3. Make small, reviewable commits with tests and build instructions.
4. Do not change architecture or substitute a UI framework without an explicit decision record.
5. Do not introduce network access, credentials, cloud services, or AI execution in MVP.
6. For each task, report files changed, commands run, test results, and remaining limitations.
7. If blocked, deliver a minimal reproduction and a concrete proposed next step.

## 11. Initial prompt to Grok coding agents

> You are implementing ForgeLauncher according to `FORGELAUNCHER_SPEC.md`. First read the entire spec. Do not build the whole product at once. Start with M0 (Morph feasibility) and M1 (headless Rust vertical slice) in parallel with non-overlapping file ownership. Report exact environment/toolchain details, proven APIs, and failing cases. Do not claim Morph supports an API without a runnable proof. Keep the Rust domain independent of Morph. Do not introduce Azure DevOps, AI agents, or plugin SDKs yet. After the first two milestones, propose the smallest M2 integration plan and wait for architecture approval if the Rust/Morph boundary remains unproven. Every completed task must include reproducible commands and test evidence.

## 12. Future roadmap (not committed)

- Repository discovery and contextual actions: open in Visual Studio/VS Code/Neovim, terminal here, build/test.
- PowerShell 7 script discovery and explicitly configured parameterized actions.
- zoxide and fzf-inspired navigation; Vim-style modes and remappable keybindings.
- Azure DevOps work items, PRs, and wiki links with secure authentication.
- User-defined multi-step workflows with typed inputs, confirmation, and failure policies.
- Stable plugin interface and AI-assisted generation of *reviewable* command definitions.

## 13. Open decisions

1. Morph native integration: C ABI, IPC, or unsupported?
2. Hotkey ownership: native Windows adapter vs. HyperForge/AutoHotkey?
3. Configuration reload: manual command, file watcher, or restart for MVP?
4. Process launch UX: close palette immediately on success, keep open on error?
5. Repository indexing scope and privacy model for post-MVP?

**Priority:** Prove the complete command loop before expanding the feature list.
