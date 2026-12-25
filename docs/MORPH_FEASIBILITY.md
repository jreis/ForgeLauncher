# Morph feasibility (M0)

**Decision: CONDITIONAL**

The Morph integration gate is **not passed**. Do not start M2 (Morph palette) and do not wire `ui/morph/` to the Rust crates. Keep the Rust core (`forge-core`, `forge-config`, `forge-platform-win`, `forge-cli`) as the command engine. Slint, egui, and Tauri are fallback candidates to evaluate later. This pass does not switch the project to any of them and does not change the existing Tauri app under `src/` and `src-tauri/`. That Tauri UI predates this spec. It is not evidence about Morph.

CONDITIONAL, not NO-GO: official docs and the v0.5.1 release claim Windows x64, text input, keyboard events, and C++ calls. This Linux host could not run those claims. NO-GO would require the official docs to show that keyboard input is absent or that Windows is unsupported. They do not. A missing Windows toolchain here is not proof that Morph is impossible.

CONDITIONAL, not GO: nothing below was executed as a Morph app. There is no Windows executable, no typing test, and no Rust FFI or IPC experiment from this pass.

Research date: 2026-12-23. Morph `main` resolved to `e7f199fcf9a4d3cb44c25be39d243d1a2058b31e` (`docs: add layouts and route groups guide`, committer date 2026-12-23T17:01:24Z). Line numbers below are from raw files downloaded from `main` in this session.

## Host

Commands actually run:

| Command | Result |
|---|---|
| `uname -srm` | `Linux 7.3.10-6-omarchy x86_64` |
| `/etc/os-release` | `NAME=Omarchy` (no version string) |
| `rustc --version` | `rustc 1.100.1 (20ddd0171 2026-11-25) (Arch Linux rust 1:1.100.1-1)` |
| `cargo --version` | `cargo 1.100.1 (3acc79c0c 2026-11-05)` |
| `command -v morph`; `type morph` | not found (exit 1). No `~/.local/bin/morph`, no `~/.morph` |
| `command -v morphc`, `morph-cli` | not found |
| `node --version` / `npm --version` | `v26.14.0` / `11.21.3` (unused; Morph's installer does not need Node) |
| `command -v rustup` | not found |
| `ls /usr/lib/rustlib` | `etc`, `x86_64-unknown-linux-gnu` only. No Windows target |
| `command -v x86_64-w64-mingw32-g++` | not found |
| `pacman -Q mingw-w64-gcc` | package not found |
| `g++ --version` | `g++ (GCC) 16.2.1 20260810` (present; not used to compile Morph) |
| `command -v clang++`, `cmake`, `pkg-config` | `/usr/bin/clang++`, `/usr/bin/cmake`, `/usr/bin/pkg-config` (present; not used) |

Morph was not installed. No `morph new`, `morph doctor`, `morph build`, or `morph run` was executed. No `.mx` file in this repo was compiled.

## Evidence table

| Test | Result on this pass | What was actually observed |
|---|---|---|
| Windows build | **Unverified. Not a success.** | Release asset exists. This host cannot produce a Windows executable. No Morph binary was downloaded or run. |
| Text input | **Documented, not run.** | Production docs describe `<input>` / `<textarea>` and `value` + `onChange` / `onInput`. Not typed on this host. |
| Keyboard events | **Documented, not run. Palette Up/Down is a gap in source.** | `onKeyDown` / `onKeyUp` and `e.key` / `e.code` are documented. Runtime source maps ArrowUp, ArrowDown, Enter, and Escape, then a focused single-line input consumes the arrows before app handlers. Not executed. |
| Native invocation | **Partial documentation, not run.** | User C++ compiled into the same binary is documented. Win32 is documented for `morphDialog` only. No Morph API for launching an arbitrary process was found. |
| Rust boundary | **Documented failure of a Rust app runtime. No FFI/IPC spike.** | Shipped runtime type is `cpp`. A Rust runtime and JSX-to-Rust calls are an explicit future proposal. No cdylib, C ABI, or IPC experiment was built. |
| Window controls | **Mixed. Not run.** | `show` / `hide` / `visible` are documented. `win.focus()` is rejected. Frameless and topmost are not documented user options. |
| Distribution | **Upstream Linux numbers only. Not measured here.** | Docs publish Linux hello-world sizes and startup times. No ForgeLauncher Morph binary was built, so size, dependencies, and startup were not measured on this host or on Windows. |

## Windows build

Unverified. Docs and the GitHub release claim a Windows x64 compiler. This machine did not build or run one.

Observed from the GitHub API (`https://api.github.com/repos/Levizr/morph/releases?per_page=5`), not by downloading the archive:

- Release `v0.5.1`, name `morphc v0.5.1`, published `2026-12-15T16:33:18Z`, not a prerelease.
- Asset `morph-windows-x64.tar.gz`, size `3872625` bytes: `https://github.com/Levizr/morph/releases/download/v0.5.1/morph-windows-x64.tar.gz`
- `checksums.txt` line fetched from that release: `eafacc6e388614b34866c91c0bba1585f02b2b3bc0f9bd89c52916d231073ad6  morph-windows-x64.tar.gz`
- The archive was not downloaded, checksum-verified locally, extracted, or executed.

Quoted docs:

- Download page (`https://morph.levizr.com/download`): "Auto-detects Linux (x64/arm64), macOS (arm64), or Windows (x64)". Lists `morph-windows-x64.tar.gz`. "No Rust toolchain required" for the prebuilt installer.
- Installation (`https://morph.levizr.com/docs/getting-started/installation`): "Use MSVC (Visual Studio 2022+) or MinGW with C++23 support. GLFW, FreeType, and HarfBuzz are bundled with the runtime build — no manual installation needed." Windows archive name `morph-windows-x64.tar.gz`. Installed name is `morph.exe`.
- Shipped platform record (`https://morph.levizr.com/docs/future/shipped/platform`): "Morph ships on Linux (X11, optionally Wayland), Windows (x64, MSVC), and macOS (arm64, clang)." The release pipeline cross-compiles `x86_64-pc-windows-msvc`. Table cell for Windows compiler: "MSVC". CI release builds: "yes (+ packaging step)".
- Homepage (`https://morph.levizr.com/`): "Rust 1.85+ · C++23 · Linux x64/arm64 · macOS arm64 · Windows x64".
- README (`https://github.com/Levizr/morph`): requirements table, Windows compiler "MSVC / MinGW", GLFW "bundled", FreeType / HarfBuzz "bundled".

Doc tension, not resolved by a build: the installation page allows MSVC or MinGW; the shipped-platform table names MSVC only. The CI triple in that record is `x86_64-pc-windows-msvc`.

Compiler versus runtime, from the same installation page: Morph CLI **0.5.1**; `morph.config.json` default `runtime.version` is `"0.5.0"` and `runtime.type` is `"cpp"`. A separate release `runtime-cpp-v0.5.0` exists. This pass did not download that runtime either.

Why this row is not a success: `rustup` is absent, the only installed Rust target is `x86_64-unknown-linux-gnu`, and `x86_64-w64-mingw32-g++` is not installed. Host GCC 16 and CMake were not used. A Linux `morph build` was not attempted and would not satisfy this row anyway.

## Text input

Documented as shipped. Not run. No search field was focused and no keystrokes were applied.

Quoted docs:

- Elements overview (`https://morph.levizr.com/docs/elements/overview`): "`<input>` — Single-line text field with caret, selection, undo/redo, and clipboard support." "`<textarea>` — Multi-line text field with soft wrapping, caret/selection/undo/clipboard..." Attributes for `<input>`: `value` (string, "Initial/current text content"), `placeholder`, `type` (`"text"` or `"password"`), `disabled`, `maxLength`, `minLength`.
- DOM events FAQ (`https://morph.levizr.com/docs/api/faq/events`): "How do I read an input's value?" shows `<input value={name} onChange={(e) => setName(e.target.value)} />`. "`e.value` and `e.target.value` both hold the current field value for `input`/`change`." "Does `onChange` fire on every keystroke? Yes, for inputs. Morph follows React's model: `onInput` and `onChange` both fire per edit and both carry the current value. There is no browser-style change on blur behavior."
- DOM events reference (`https://morph.levizr.com/docs/api/events`): handler list includes `onInput`, `onChange`, `onFocus`, `onBlur`. Field `value` is "input/change only: current field value".
- Text-input record (`https://morph.levizr.com/docs/future/elements/text-input`): status line "shipped (core)". "The core below is shipped, not a proposal — `InputNode` is a real text field, and `select` / `textarea` shipped on top of it. The `:focus` pseudo-class remains future." Shipped editing list includes "typing, backspace/delete, arrows, Home/End, Ctrl+A/X/C/V, undo/redo, clipboard, `maxLength`/`password`". Open question still listed: "Composition / IME — CJK input needs an IME hook; out of scope initially?"
- Login example (`https://morph.levizr.com/docs/examples/login`): "Controlled `<input>` fields — `value` + `onInput` with `{e.value}` updates" and `type="password"`. The example was not copied into this repo and was not run.

Not documented on the pages read: an autofocus attribute, a programmatic JSX `input.focus()` call, or the `:focus` CSS pseudo-class (explicitly "not built" on the text-input page). `minLength` is listed as an attribute "for validation"; the page does not say the runtime blocks submit when it fails.

## Keyboard events

Documented, not run. Up, Down, Enter, and Escape are not proven. Source on `main` shows a focused single-line `<input>` consumes ArrowUp and ArrowDown before app `onKeyDown` handlers. That matters for a search box with a result list. It was not confirmed by running a window.

Public docs (`https://morph.levizr.com/docs/api/events`):

- Handlers include `onKeyDown` and `onKeyUp`.
- `key`: "printable key name (`"a"`, `"control"`, `"Backspace"`, …)".
- `code`: "physical key (`"KeyA"`, `"Digit1"`, `"Enter"`, …)".
- Also `repeat`, `ctrlKey`, `shiftKey`, `altKey`, `metaKey`.
- "Do events bubble? No." Same statement in the FAQ. `stopPropagation` / `preventDefault`: "there is no bubbling to stop and no documented cancelable default action."

The public event table does **not** name `ArrowUp`, `ArrowDown`, or `Escape`. `"Enter"` appears only as a `code` example. `"Backspace"` appears as a `key` example.

Runtime source, not a test run (`https://github.com/Levizr/morph/blob/e7f199fcf9a4d3cb44c25be39d243d1a2058b31e/runtime/cpp/core/window.cpp`, `keyEventName`):

- `GLFW_KEY_ESCAPE` returns `"Escape"`.
- `GLFW_KEY_ENTER` and `GLFW_KEY_KP_ENTER` return `"Enter"`.
- `GLFW_KEY_UP` returns `"ArrowUp"`.
- `GLFW_KEY_DOWN` returns `"ArrowDown"`.
- The same strings are returned for `e.code` in `keyCodeName`.

Dispatch in that file (`MorphWindow` key callback): a focused node receives `onKeyEvent` first; if that returns true, the callback returns and does not dispatch the DOM event. Comment: "A focused node (e.g. an `<input>`) gets keys first; consuming the event stops it from also reaching whatever is under the cursor."

`InputNode::onKeyEvent` (`https://github.com/Levizr/morph/blob/e7f199fcf9a4d3cb44c25be39d243d1a2058b31e/runtime/cpp/ui/input.h`):

- `"up"` / `"arrowup"` and `"down"` / `"arrowdown"` update the caret and `return true` (consumed), including for a single-line field, where they call `moveHomeEnd`.
- Single-line `"enter"` / `"return"` does not insert a newline. Comment: "the keydown must still reach app-level onKeyDown handlers so forms can submit on Enter." It `return false`.
- Escape is not a special case. Unhandled keys hit `return false` with the comment "not consumed — global onKeyDown handlers still fire".

So, if this source is what a Windows build would ship, a focused search field would eat Up/Down (list navigation would not see them) while Enter and Escape would fall through. Fall-through is not bubbling: the window code hit-tests the cursor, then may deliver an unhandled key to the `<body>` node. That path was not executed. Do not treat it as a passing keyboard test.

Global hotkeys are not this row, and they are not shipped. `https://morph.levizr.com/docs/future/windows/desktop-integration` is status "future" and says the `Hotkey` sample "can be completely different when actually implemented." It also says "Window-scoped today (key events route to the focused node); global hotkeys fire even when the app is in the background" as the motivation for a future API. The spec already allows a first global shortcut from AutoHotkey or HyperForge. That does not replace in-window Up/Down/Enter/Escape.

## Native invocation

Not proven. No Windows native function and no external process was called from a Morph app in this pass.

Documented call path (`https://morph.levizr.com/docs/guides/native-cpp`):

- "Import user C++ functions directly into your JSX code. No FFI, no bindings — the C++ is compiled into the same binary."
- Example that is in the doc, not copied here as a local app: `import { doubleIt, area } from './native.cpp'` with `int doubleIt(int x)` and `double area(double w, double h)`.
- User `.cpp` is `#include`d into the generated translation unit. Include path is `morph/api.h`.
- `morph.config.json` `native.include_dirs`, `library_dirs`, `libraries`, `cflags`, and `ldflags` are forwarded to the C++ compiler. Configuration page: "Options forwarded to g++/clang++ when importing user C++ files."
- The same guide shows `std::thread` inside user C++, clipboard calls (`morph::setClipboard` / `getClipboard`), and `app::windows::open`, `navigate`, `close`, `show`, `hide`, `set_title`, `title`, `closed`, `on_close`.
- "C++ always addresses a WID explicitly. There is no C++ `useWindow()` with no argument."

Documented OS calls that are not a command launcher:

- `morphDialog` (`https://morph.levizr.com/docs/api/morph-dialog`): Windows backend is "Win32 common file dialogs, `MessageBox`, and a native prompt dialog, after the first window is created." "macOS and Windows call AppKit and Win32 directly, also without a shell." Linux uses `zenity` via `execvp` inside the dialog backend, not as a user process API. Methods: `isAvailable`, `showOpen`, `showSave`, `showMessage`, `showConfirm`, `showPrompt`.
- External links (`https://morph.levizr.com/docs/api/windows`): "`<a href="https://example.com/help">` — external → OS browser". "Any URI scheme (`https:`, `mailto:`, …) opens the OS browser, never a Morph window."

Not documented, after reading native-cpp, morphDialog, windows, configuration, deployment, the CLI reference, and the future native-interop page, and after searching those downloaded texts for `CreateProcess`, `ShellExecute`, `popen`, `std::system`, `execve`, and `spawn`: a Morph API that launches an arbitrary executable with an argument vector. Do not invent one. User C++ being "ordinary C++ in the binary" is an inference, not a documented process API, and it was not compiled here.

`node_bridge` in `morph.config.json` is documented only as "Enables the Node bridge integration for native/JS bridge workflows" (`https://morph.levizr.com/docs/getting-started/configuration`). No function signatures were on that page. Not a command-execution boundary.

## Rust boundary

Documented failure of direct Rust interop. No FFI or IPC experiment was compiled or run. The Rust core stays outside Morph.

Quoted docs:

- Configuration (`https://morph.levizr.com/docs/getting-started/configuration`): `runtime.type` default `"cpp"`, described as "`"cpp"` (current) or `"rust"` (future)."
- Rust plan (`https://morph.levizr.com/docs/future/javascript/rust`): "**Status:** future". "This is a future plan, not a commitment. The syntax and API shown here are proposals — they can be completely different when actually implemented." The proposed commands `morph init my-app --lang rust` and JSX imports of `.rs` files are inside that proposal. They are not a shipped API.
- Native C++ guide, title and first paragraph: the shipped interop path is C++, "No FFI, no bindings" meaning the C++ is compiled into the same binary, not a Rust FFI.
- Homepage and README: the compiler is Rust (`morphc`); the app runtime shown in the pipeline is C++ ("Codegen / C++ via Tera", "Native OpenGL"). A Rust compiler does not mean app code can call Rust.

Not documented: `import` of a Rust crate or `.rs` file as a working feature, a stable C ABI header for embedding `forge-core`, a localhost IPC schema for command execution, or a worked example that links a Rust staticlib or cdylib through `native.libraries`. Dev-mode loopback TCP is described as the compiler pushing IR at the dev runtime (`https://morph.levizr.com/` and `https://morph.levizr.com/docs/concepts/dev-mode`). That is hot reload, not an application IPC API.

Spec boundary that still applies: prefer a versioned C ABI or local IPC only after a working prototype. This pass is not that prototype. Do not add a background service to paper over the gap.

## Window controls

Not run. Documented surface versus the palette needs (frameless, topmost, focus, hide/show):

| Need | Evidence |
|---|---|
| Hide / show | Documented. `win.show()` / `win.hide()` — "Visibility without destroying." (`https://morph.levizr.com/docs/api/windows`). C++ `app::windows::show(wid)` / `hide(wid)` (`https://morph.levizr.com/docs/guides/native-cpp`). |
| Start hidden | `visible` is a real `windowConfig` key in the compiler, not a docs invention. `crates/morph-parser/src/linter.rs` `WINDOW_CONFIG_KEYS` is `title`, `width`, `height`, `minWidth`, `minHeight`, `maxWidth`, `maxHeight`, `visible`, `modal`, `parent`, `role`. Error page `https://morph.levizr.com/docs/errors/mx-windowconfig-key` lists those keys and says unknown keys fail `morph check`. `window_manager.h` comment: "Show a registered-but-hidden window (created with visible=false)." Not run. |
| Focus the OS window | **Unsupported on the handle.** `https://morph.levizr.com/docs/errors/mx-window-member` example error: "Unsupported Window member `.focus` — no native lowering". Hint: "Window handles support navigate(), close(), show(), hide(), on('close'), title, and closed". FAQ (`https://morph.levizr.com/docs/api/faq/windows`): "Can I call `win.focus()`, `win.resize()`, or use `win["title"]`? No." Windows API page: "`Window.ready()`, `resize`/`focus` events, and `App.quit()` are planned." Input focus (caret inside a field) is a different mechanism and is described as shipped on the text-input page. An API that focuses the palette window when a global hotkey fires was not found. |
| Frameless / borderless | **Not documented.** Not in `WINDOW_CONFIG_KEYS`. No `GLFW_DECORATED` match in `runtime/cpp/core/window.cpp` or `window.h` as fetched. `role` is `"default"`, `"dialog"`, or `"popup"` and "Presentation hint only ... never gates behavior" (`https://morph.levizr.com/docs/api/windows`). |
| Topmost / always-on-top | **Not a documented user option.** `MorphWindow::setFloating` in `window.cpp` calls `glfwSetWindowAttrib(..., GLFW_FLOATING, ...)`. No caller of `setFloating` was found in `window.cpp`, `window.h`, `window_api.h`, or `window_manager.h`. It is not a `windowConfig` key and not a `Window` handle member. Do not treat the method as a supported API. |

Other documented window behavior, still not run: `new Window(route, config)`, `useWindow()`, `navigate`, `close`, `closed`, `title` get/set, `on('close')`, `parent`, `modal`, size overrides. Closing the last window quits the app. Operations on a closed handle are specified as no-ops rather than crashes.

## Distribution

Not measured for ForgeLauncher. Numbers below are upstream claims. They are not a local `ls` and they are not Windows measurements.

App disk size guide (`https://morph.levizr.com/docs/guides/app-size`), "measured 2026-09-23", "real build on Linux x86-64":

- Hello world, static, UPX `--lzma`: **162KB**. Raw static: 397KB.
- "routes (file routing, mounts, page cache, links, native C++)": raw 846KB, UPX 327KB.
- Dynamic hello-world: "113KB raw / 43KB UPX", plus system GLFW/FreeType/HarfBuzz/X11.

Later hello-world benchmark (`https://morph.levizr.com/docs/benchmarks/hello-world`), date 2026-12-18, host explicitly "Ubuntu Linux ... X11 session via Xwayland", Morph `morphc 0.5.1`, runtime `v0.5.0`:

- Static optimized UPX: file size 179.6 KB (183,900 B). Cold start median 1018.2 ms (n=5). Warm start median 124.8 ms (n=15). Idle RSS 80.5 MB.
- Static optimized, no UPX: 444.2 KB (454,880 B). Cold start median 1024.7 ms.
- The page says startup is "wall-clock milliseconds from just before process spawn to the app's ready signal (`BENCH_OUT` timestamp)."

The 162KB figure and the 179.6 KB figure disagree. Both are published. Neither was reproduced here. Neither is a Windows 11 number. Build-mode (`https://morph.levizr.com/docs/concepts/build-mode`) also says UPX decompression "happens in milliseconds at startup" without a table. The sample build log on that page ("Binary ... 128.5 KB", "Compile 2.3s") is an illustration of compiler output, not a ForgeLauncher measurement.

Dependencies, from installation, build-mode, and deployment (`https://morph.levizr.com/docs/guides/deployment`):

- `morph build --static` "bundles GLFW, FreeType, and HarfBuzz into a single self-contained binary."
- Build-mode platform line: the binary links OpenGL 3.3+, GLFW, FreeType, and "X11/Wayland (Linux) or native Cocoa (macOS) or Win32 (Windows)."
- Deployment: "No system libraries required (except libc/GL on Linux)." The hello-world benchmark is more specific for Linux static builds: they "still dynamically link baseline desktop/system libs such as X11/libc/libm/libstdc++/libgcc_s."
- Windows packaging in the deployment guide is a WiX MSI sketch and `zip` of `my-app.exe`, plus `signtool`. Those commands were not run. The guide says "Morph doesn't include a built-in updater."
- Compiler binary size on the installation page: "`morph` binary (~10-15 MB)". The v0.5.1 Windows archive size observed via the API is 3,872,625 bytes compressed. That is the compiler tarball, not an application, and it was not unpacked.

Startup behavior of a Morph app on this host: not observed.

## Decision rule

The spec says to stop integration work if a bounded spike cannot show keyboard input and a working command-execution boundary. The spike did not run, because Morph is not installed and this host cannot build the Windows target. Keyboard input is claimed, with a source-level risk that Up/Down never leave a focused `<input>`. A command-execution boundary into the Rust core is not documented and was not built. C++-in-the-same-binary is the only documented native call path, and process spawn is not part of that documented surface.

Therefore: **stop Morph integration**. Preserve the Rust core. Re-open Morph only after a Windows 11 spike records the commands and the results in an update to this file. Until that spike passes, do not implement the palette in `.mx`, and do not add a permanent helper process.

Fallback names to evaluate later, not in this pass: Slint, egui, Tauri. Choosing one requires its own decision record. The pre-existing Tauri app is not that evaluation.

## What the next Windows spike must show

On Windows 11, with the toolchain printed by `morph doctor -v` (MSVC or the MinGW the installation page allows; record which one actually linked):

1. Install pinned `MORPH_VERSION=0.5.1`, verify `checksums.txt`, run `morph --version` and `morph doctor -v`.
2. Build an official example (homepage counter or `examples/login`) with the exact `morph install` / `morph build` commands. Record the exe path, file size, and whether it starts. That is the first chance to mark the Windows-build row as a success.
3. Keyboard: a focused `<input>` plus a `<body onKeyDown>` (or whatever the official event docs support). Log `e.key` and `e.code` for ArrowUp, ArrowDown, Enter, and Escape. Pass only if Up/Down are observable while the caret is in the field, or if an official, documented alternative is shown. The `input.h` consumption behavior predicts a failure.
4. Command boundary: one user C++ function from the native-cpp guide (`doubleIt` or equivalent) called from a click handler. Then, separately, state whether an official process-spawn sample exists. If it still does not, the native-invocation row stays unproven for ForgeLauncher execution. Do not invent `CreateProcess` bindings in-repo until an official pattern or a reviewed C ABI experiment exists.
5. Rust: do not claim FFI because the C++ function returned an int. A Rust boundary requires a tiny cdylib or stdin/stdout harness that the Morph process actually calls, with ownership written down. If that fails, record the compiler/linker error as the documented failure mode and keep the core headless.

## Sources

- https://morph.levizr.com/
- https://morph.levizr.com/download
- https://github.com/Levizr/morph
- https://github.com/Levizr/morph/releases/tag/v0.5.1
- https://github.com/Levizr/morph/commit/e7f199fcf9a4d3cb44c25be39d243d1a2058b31e
- https://morph.levizr.com/docs/getting-started/installation
- https://morph.levizr.com/docs/getting-started/configuration
- https://morph.levizr.com/docs/elements/overview
- https://morph.levizr.com/docs/api/events
- https://morph.levizr.com/docs/api/faq/events
- https://morph.levizr.com/docs/api/windows
- https://morph.levizr.com/docs/api/faq/windows
- https://morph.levizr.com/docs/api/morph-dialog
- https://morph.levizr.com/docs/errors/mx-windowconfig-key
- https://morph.levizr.com/docs/errors/mx-window-member
- https://morph.levizr.com/docs/future/elements/text-input
- https://morph.levizr.com/docs/future/javascript/rust
- https://morph.levizr.com/docs/future/shipped/platform
- https://morph.levizr.com/docs/future/windows/desktop-integration
- https://morph.levizr.com/docs/guides/native-cpp
- https://morph.levizr.com/docs/guides/deployment
- https://morph.levizr.com/docs/guides/app-size
- https://morph.levizr.com/docs/benchmarks/hello-world
- https://morph.levizr.com/docs/concepts/build-mode
- https://morph.levizr.com/docs/examples/login
- https://github.com/Levizr/morph/blob/e7f199fcf9a4d3cb44c25be39d243d1a2058b31e/crates/morph-parser/src/linter.rs
- https://github.com/Levizr/morph/blob/e7f199fcf9a4d3cb44c25be39d243d1a2058b31e/runtime/cpp/core/window.cpp
- https://github.com/Levizr/morph/blob/e7f199fcf9a4d3cb44c25be39d243d1a2058b31e/runtime/cpp/ui/input.h
- https://github.com/Levizr/morph/blob/e7f199fcf9a4d3cb44c25be39d243d1a2058b31e/runtime/cpp/core/window_manager.h
