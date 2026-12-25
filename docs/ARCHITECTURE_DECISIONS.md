# Architecture decisions

Status: spec v0.1 headless pass. These decisions stay in effect until a later record supersedes them. They do not rewrite the existing Tauri app.

## 1. Keep the Tauri app until the Morph gate is an explicit GO

**Decision.** The pre-existing Tauri app under `src/` and `src-tauri/` stays. This pass does not switch UI frameworks.

**Reason.** Spec section 3 makes Morph a feasibility gate, not an assumed UI. If that gate cannot show keyboard input and a working command-execution boundary, integration stops. A fallback UI is documented, not swapped in silently. Agent A owns the gate (`ui/morph/` and `docs/MORPH_FEASIBILITY.md`). The current feasibility record is CONDITIONAL, not an explicit GO, and this pass did not run Morph. The Tauri app is the prior implementation named in `docs/PARALLEL_CONTRACT.md`. Leaving it in place keeps a working launcher while the headless core is built. Moving to Slint, egui, or any other toolkit would be a new decision.

## 2. M1 is a headless workspace beside that app

**Decision.** Milestone M1 is a separate Rust workspace (`crates/*`, `tests/harness`, `config/example.toml`). The workspace manifest excludes `src-tauri`. Shared types are the frozen contract in `docs/PARALLEL_CONTRACT.md`.

**Reason.** Spec section 4 says to build and test the core as a Rust library plus a small CLI before tying it to a UI. The contract freezes the names the crates share (`Item`, `Action`, `ActionKind`, `catalog_from_commands`, `rank`, `execute`, and the `forge` CLI) so they compile together without taking types from the Tauri app. Tauri models (`Command`, `ActionPayload`, nucleo search, SQLite history) are a different surface and are not the spec contract.

## 3. Config reload is a new process, not a file watcher

**Decision.** The MVP CLI loads configuration when the process starts (`forge --config PATH`, or the default path). It does not watch the TOML file.

**Reason.** Spec section 5 says not to execute commands merely because a configuration file changed. Spec section 13 leaves reload open (manual command, file watcher, or restart). File watching is out of scope for this pass. Starting the process again is the reload. The Tauri app's Ctrl+R and tray reload are unchanged and are not the CLI mechanism.

## 4. The CLI prints the result and exits

**Decision.** `forge run` prints the execution message to stdout and exits: 0 on success, 1 on execution failure, 2 on usage or config errors. Palette close-on-success is deferred to M2.

**Reason.** M1 has no palette. Spec section 6 requires execution failures to be visible and not silently dismissed. Spec section 13 asks whether a future palette should close on success and stay open on error. That behavior needs a UI and is not decided here. The CLI cannot close a window it does not own.

## 5. Hotkeys are out of scope

**Decision.** This pass does not add global hotkeys and does not change the Tauri app's Caps+Space / Alt+Space behavior.

**Reason.** The parallel contract lists global hotkeys as out of scope. Spec section 6 puts a configurable global shortcut in a later milestone and says not to hard-code CapsLock+Space until Windows conflicts are tested. Spec section 13 leaves hotkey ownership open (native adapter versus HyperForge/AutoHotkey). The existing bindings stay as implemented in `src-tauri`.

## 6. No shell action, credentials, or Azure DevOps in the new crates

**Decision.** The new crates implement only `process`, `url`, and `directory`. They do not run a shell, store credentials or tokens, or call Azure DevOps.

**Reason.** Spec section 7 forbids implicit `cmd /c` and `pwsh -Command`, and forbids secrets in TOML. Azure DevOps, shell actions, and credentials are out of scope for this pass (non-goals or later roadmap). `ActionKind` has no shell variant. A process is `std::process::Command::new(program).args(args)` with an optional working directory, never a shell string.

## 7. Directory existence is an execution check

**Decision.** A directory command must have a non-empty path when the TOML is parsed. The path is not required to exist until `execute`. A missing path, or a path that is not a directory, fails with `directory-not-found` and does not call the opener.

**Reason.** The checked-in example includes a non-portable local path (`C:\Users\jreis\code\registrations-web` on the VS Code command). The contract also says `catalog_from_commands` must not check that a directory exists. Existence is a fact about the machine, so it is checked at execution. A parse-time check would reject a catalog that names a local directory on any machine that does not have that path. The example can therefore load anywhere. Opening a missing directory still fails clearly at `execute`.

## Gap in the existing Tauri executor (not rewritten)

Compared with spec section 7 and the frozen contract, `src-tauri/src/executor.rs` does not match the headless rules:

- It has a `shell` kind. `execute_shell` launches `pwsh` (or `powershell` when `pwsh` is absent) with `-NoProfile -Command` and the command text. The spec rejects that implicit shell. The new crates do not add a shell kind to match the old app.
- Exec targets are one string. `split_exec_target` splits `target` on whitespace, with quote handling, into a program and arguments. The spec says not to concatenate `program` and `args` through a shell, and the contract says not to join them into one string. The new catalog keeps `program` and `args` as separate fields.

That is a gap in the old app. This pass does not edit `src-tauri` to close it.

## Explicitly not decided

- Morph native boundary: C ABI, IPC, or unsupported. Waiting on Agent A's gate. This pass does not claim Morph is integrated.
- Hotkey ownership for a future palette.
- Whether an M2 palette closes on success.
- Repository indexing and its privacy model (post-MVP).
