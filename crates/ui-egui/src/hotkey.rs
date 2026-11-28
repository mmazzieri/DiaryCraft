//! The shortcut that works from any program: it brings DiaryCraft to the front, ready for a
//! quick thought. Only while DiaryCraft runs; nothing is installed in the system.

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Ctrl+Alt+D, or ⌃⌥D on a Mac.
fn key() -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyD)
}

/// The key combination as the menu shows it.
pub fn label() -> &'static str {
    if cfg!(target_os = "macos") { "⌃⌥D" } else { "Ctrl+Alt+D" }
}

pub struct Hotkey {
    manager: Option<GlobalHotKeyManager>,
    registered: bool,
    pressed: Arc<AtomicBool>,
}

impl Hotkey {
    /// Ready to register the shortcut; presses wake the window up even when it is in the
    /// background. A system without global shortcuts gives one that always refuses.
    pub fn new(ctx: &egui::Context) -> Self {
        let pressed = Arc::new(AtomicBool::new(false));
        // On Wayland a program cannot take a key from the others; through XWayland it would only
        // hear the keys typed in other X11 programs, which is worse than saying it is not there.
        let wayland = cfg!(unix) && std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t.eq_ignore_ascii_case("wayland"));
        let manager = if wayland { None } else { GlobalHotKeyManager::new().ok() };
        if manager.is_some() {
            let (flag, ctx) = (pressed.clone(), ctx.clone());
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    flag.store(true, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            }));
        }
        Self { manager, registered: false, pressed }
    }

    /// Turns the shortcut on or off. `false` when it was wanted and the system refused it:
    /// another program holds it, or the desktop has no global shortcuts (Wayland).
    pub fn set(&mut self, on: bool) -> bool {
        let Some(manager) = &self.manager else { return !on };
        if on == self.registered {
            return true;
        }
        let done = if on { manager.register(key()) } else { manager.unregister(key()) };
        if done.is_ok() {
            self.registered = on;
        }
        done.is_ok() || !on
    }

    /// Whether the shortcut was pressed since the last call.
    pub fn take_pressed(&self) -> bool {
        self.pressed.swap(false, Ordering::Relaxed)
    }
}
