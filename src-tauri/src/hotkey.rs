//! Global hotkey registration.
//!
//! - `Caps+Space` uses a Win32 low-level keyboard hook so Caps Lock can act as a modifier.
//! - Other chords (`Alt+Space`, `Ctrl+Shift+Space`, …) use `tauri-plugin-global-shortcut`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

static CAPS_HELD: AtomicBool = AtomicBool::new(false);
static CAPS_USED_AS_MODIFIER: AtomicBool = AtomicBool::new(false);

/// Event name emitted when the launcher should toggle visibility.
pub const TOGGLE_EVENT: &str = "forge://toggle";

#[derive(Debug, Clone)]
pub struct HotkeyBinding {
    pub preferred: String,
    pub active: String,
    pub mode: HotkeyMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyMode {
    CapsSpaceHook,
    GlobalShortcut,
}

/// Register the preferred hotkey, falling back if needed.
pub fn register_hotkeys(app: &AppHandle, preferred: &str, fallback: &str) -> HotkeyBinding {
    let preferred = preferred.trim();
    let fallback = fallback.trim();

    if is_caps_space(preferred) {
        match start_caps_space_hook(app.clone()) {
            Ok(()) => {
                tracing::info!("registered Caps+Space via keyboard hook");
                return HotkeyBinding {
                    preferred: preferred.to_string(),
                    active: "Caps+Space".into(),
                    mode: HotkeyMode::CapsSpaceHook,
                };
            }
            Err(err) => {
                tracing::warn!(error = %err, "Caps+Space hook failed; trying fallback");
            }
        }
    } else if let Err(err) = register_global_shortcut(app, preferred) {
        tracing::warn!(hotkey = preferred, error = %err, "preferred hotkey failed");
    } else {
        tracing::info!(hotkey = preferred, "registered preferred global shortcut");
        return HotkeyBinding {
            preferred: preferred.to_string(),
            active: preferred.to_string(),
            mode: HotkeyMode::GlobalShortcut,
        };
    }

    // Fallback path
    if is_caps_space(fallback) {
        if let Err(err) = start_caps_space_hook(app.clone()) {
            tracing::error!(error = %err, "fallback Caps+Space also failed");
        } else {
            return HotkeyBinding {
                preferred: preferred.to_string(),
                active: "Caps+Space".into(),
                mode: HotkeyMode::CapsSpaceHook,
            };
        }
    }

    match register_global_shortcut(app, fallback) {
        Ok(()) => {
            tracing::info!(hotkey = fallback, "registered fallback global shortcut");
            HotkeyBinding {
                preferred: preferred.to_string(),
                active: fallback.to_string(),
                mode: HotkeyMode::GlobalShortcut,
            }
        }
        Err(err) => {
            tracing::error!(hotkey = fallback, error = %err, "failed to register any hotkey");
            HotkeyBinding {
                preferred: preferred.to_string(),
                active: String::new(),
                mode: HotkeyMode::GlobalShortcut,
            }
        }
    }
}

fn is_caps_space(hotkey: &str) -> bool {
    let normalized = hotkey.replace(' ', "").to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "caps+space" | "capslock+space" | "caps-space"
    )
}

fn register_global_shortcut(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcut = parse_shortcut(hotkey)?;
    let app_handle = app.clone();

    app.global_shortcut()
        .on_shortcut(shortcut, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app_handle.emit(TOGGLE_EVENT, ());
            }
        })
        .map_err(|e| e.to_string())
}

fn parse_shortcut(hotkey: &str) -> Result<Shortcut, String> {
    let mut mods = Modifiers::empty();
    let mut key: Option<Code> = None;

    for part in hotkey.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "alt" | "option" => mods |= Modifiers::ALT,
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "super" | "meta" | "win" | "windows" | "cmd" | "command" => {
                mods |= Modifiers::SUPER
            }
            "space" => key = Some(Code::Space),
            "enter" | "return" => key = Some(Code::Enter),
            "escape" | "esc" => key = Some(Code::Escape),
            other if other.len() == 1 => {
                let c = other.chars().next().unwrap();
                key = Some(letter_code(c)?);
            }
            other => return Err(format!("unsupported hotkey token: {other}")),
        }
    }

    let key = key.ok_or_else(|| format!("hotkey '{hotkey}' is missing a key"))?;
    Ok(Shortcut::new(Some(mods), key))
}

fn letter_code(c: char) -> Result<Code, String> {
    Ok(match c.to_ascii_lowercase() {
        'a' => Code::KeyA,
        'b' => Code::KeyB,
        'c' => Code::KeyC,
        'd' => Code::KeyD,
        'e' => Code::KeyE,
        'f' => Code::KeyF,
        'g' => Code::KeyG,
        'h' => Code::KeyH,
        'i' => Code::KeyI,
        'j' => Code::KeyJ,
        'k' => Code::KeyK,
        'l' => Code::KeyL,
        'm' => Code::KeyM,
        'n' => Code::KeyN,
        'o' => Code::KeyO,
        'p' => Code::KeyP,
        'q' => Code::KeyQ,
        'r' => Code::KeyR,
        's' => Code::KeyS,
        't' => Code::KeyT,
        'u' => Code::KeyU,
        'v' => Code::KeyV,
        'w' => Code::KeyW,
        'x' => Code::KeyX,
        'y' => Code::KeyY,
        'z' => Code::KeyZ,
        _ => return Err(format!("unsupported key: {c}")),
    })
}

fn emit_toggle(app: &AppHandle) {
    let _ = app.emit(TOGGLE_EVENT, ());
}

#[cfg(windows)]
fn start_caps_space_hook(app: AppHandle) -> Result<(), String> {
    use std::sync::OnceLock;

    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return Ok(());
    }

    let app = Arc::new(app);
    thread::Builder::new()
        .name("caps-space-hook".into())
        .spawn(move || {
            if let Err(err) = run_caps_hook_loop(app) {
                tracing::error!(error = %err, "Caps+Space hook loop exited");
            }
        })
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[cfg(not(windows))]
fn start_caps_space_hook(_app: AppHandle) -> Result<(), String> {
    Err("Caps+Space hook is only supported on Windows".into())
}

#[cfg(windows)]
fn run_caps_hook_loop(app: Arc<AppHandle>) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
        MSG, WH_KEYBOARD_LL,
    };

    // Store app handle for the hook callback via a thread-local / static.
    HOOK_APP.with(|slot| {
        *slot.borrow_mut() = Some(app);
    });

    unsafe {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), None, 0)
            .map_err(|e| format!("SetWindowsHookExW failed: {e}"))?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnhookWindowsHookEx(hook);
    }

    Ok(())
}

#[cfg(windows)]
thread_local! {
    static HOOK_APP: std::cell::RefCell<Option<Arc<AppHandle>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(windows)]
unsafe extern "system" fn low_level_keyboard_proc(
    code: i32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CAPITAL, VK_SPACE};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, KBDLLHOOKSTRUCT, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    if code >= 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let vk = kb.vkCode as u16;
        let msg = wparam.0 as u32;

        match (vk, msg) {
            (vk, WM_KEYDOWN | WM_SYSKEYDOWN) if vk == VK_CAPITAL.0 => {
                CAPS_HELD.store(true, Ordering::SeqCst);
                CAPS_USED_AS_MODIFIER.store(false, Ordering::SeqCst);
                // Swallow Caps Lock keydown so it does not toggle LED when used as modifier.
                return LRESULT(1);
            }
            (vk, WM_KEYUP | WM_SYSKEYUP) if vk == VK_CAPITAL.0 => {
                let used = CAPS_USED_AS_MODIFIER.swap(false, Ordering::SeqCst);
                CAPS_HELD.store(false, Ordering::SeqCst);
                if used {
                    // Caps was used as a modifier — do not toggle Caps Lock.
                    return LRESULT(1);
                }
                // Bare Caps tap: allow default toggle behavior by synthesizing nothing and
                // swallowing (LED already suppressed on keydown). Users who want Caps Lock
                // for typing should switch hotkey to Alt+Space in config.toml.
                return LRESULT(1);
            }
            (vk, WM_KEYDOWN | WM_SYSKEYDOWN) if vk == VK_SPACE.0 => {
                if CAPS_HELD.load(Ordering::SeqCst) {
                    CAPS_USED_AS_MODIFIER.store(true, Ordering::SeqCst);
                    HOOK_APP.with(|slot| {
                        if let Some(app) = slot.borrow().as_ref() {
                            emit_toggle(app);
                        }
                    });
                    return LRESULT(1);
                }
            }
            _ => {}
        }
    }

    CallNextHookEx(None, code, wparam, lparam)
}

/// Toggle launcher window visibility and focus the search box when showing.
pub fn toggle_launcher(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        tracing::warn!("main window missing");
        return;
    };

    match window.is_visible() {
        Ok(true) => {
            let _ = window.hide();
        }
        Ok(false) | Err(_) => {
            show_window(&window);
        }
    }
}

/// Always show + focus the launcher (used by tray).
pub fn show_launcher(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        tracing::warn!("main window missing");
        return;
    };
    show_window(&window);
}

fn show_window(window: &tauri::WebviewWindow) {
    center_on_cursor_monitor(window);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit("forge://focus-search", ());
}

fn center_on_cursor_monitor(window: &tauri::WebviewWindow) {
    // Tauri's center() uses the monitor containing the window; move near cursor first.
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};

        unsafe {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                let _monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                // Position roughly at cursor then let Tauri center on that monitor.
                let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
                    x: pt.x,
                    y: pt.y,
                }));
            }
        }
    }

    let _ = window.center();
}
