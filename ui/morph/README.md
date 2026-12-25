# ui/morph

M0 feasibility only. Nothing in this directory was built, compiled, or run.

Morph is not installed on this host (`command -v morph` fails). The host is Linux, with no `rustup` and no MinGW Windows cross compiler, so no Windows executable was produced. No `.mx` source is checked in. An official example was not copied, because this pass did not compile one and a local hello-world would imply APIs that were only read, not executed.

The decision and the evidence table are in `docs/MORPH_FEASIBILITY.md`. Decision: **CONDITIONAL**. Do not wire this folder to the Rust core until a Windows 11 spike passes the keyboard and command-execution checks in that document. Slint, egui, and Tauri are fallback names only. They are not started here. The existing Tauri app under `src/` and `src-tauri/` was left untouched and is not a Morph result.
