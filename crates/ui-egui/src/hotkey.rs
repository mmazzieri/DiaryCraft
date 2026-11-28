//! The shortcut that works from any program: it brings DiaryCraft to the front, ready for a
//! quick thought. Only while DiaryCraft runs; nothing is installed in the system.

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A key combination chosen in File › Change shortcut…, kept in the preferences of this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// ⌘ on a Mac, the Windows key elsewhere.
    pub logo: bool,
    /// The key, by its egui name (`D`, `F5`, `Space`…).
    pub key: String,
}

impl Default for Combo {
    /// Ctrl+Alt+D, ⌃⌥D on a Mac.
    fn default() -> Self {
        Self { ctrl: true, alt: true, shift: false, logo: false, key: "D".into() }
    }
}

impl Combo {
    /// The combination just pressed, if it can be a shortcut from any program: a letter, a digit,
    /// a function key or Space, with Ctrl, Alt or ⌘ (Shift alone would take a capital letter
    /// from every program).
    pub fn pressed(modifiers: egui::Modifiers, key: egui::Key) -> Option<Self> {
        let combo = Self {
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            logo: modifiers.mac_cmd,
            key: key.name().to_owned(),
        };
        (combo.ctrl || combo.alt || combo.logo).then_some(())?;
        combo.code()?;
        Some(combo)
    }

    fn code(&self) -> Option<Code> {
        let key = egui::Key::from_name(&self.key)?;
        use egui::Key as K;
        let letters = [
            (K::A, Code::KeyA),
            (K::B, Code::KeyB),
            (K::C, Code::KeyC),
            (K::D, Code::KeyD),
            (K::E, Code::KeyE),
            (K::F, Code::KeyF),
            (K::G, Code::KeyG),
            (K::H, Code::KeyH),
            (K::I, Code::KeyI),
            (K::J, Code::KeyJ),
            (K::K, Code::KeyK),
            (K::L, Code::KeyL),
            (K::M, Code::KeyM),
            (K::N, Code::KeyN),
            (K::O, Code::KeyO),
            (K::P, Code::KeyP),
            (K::Q, Code::KeyQ),
            (K::R, Code::KeyR),
            (K::S, Code::KeyS),
            (K::T, Code::KeyT),
            (K::U, Code::KeyU),
            (K::V, Code::KeyV),
            (K::W, Code::KeyW),
            (K::X, Code::KeyX),
            (K::Y, Code::KeyY),
            (K::Z, Code::KeyZ),
        ];
        let others = [
            (K::Num0, Code::Digit0),
            (K::Num1, Code::Digit1),
            (K::Num2, Code::Digit2),
            (K::Num3, Code::Digit3),
            (K::Num4, Code::Digit4),
            (K::Num5, Code::Digit5),
            (K::Num6, Code::Digit6),
            (K::Num7, Code::Digit7),
            (K::Num8, Code::Digit8),
            (K::Num9, Code::Digit9),
            (K::F1, Code::F1),
            (K::F2, Code::F2),
            (K::F3, Code::F3),
            (K::F4, Code::F4),
            (K::F5, Code::F5),
            (K::F6, Code::F6),
            (K::F7, Code::F7),
            (K::F8, Code::F8),
            (K::F9, Code::F9),
            (K::F10, Code::F10),
            (K::F11, Code::F11),
            (K::F12, Code::F12),
            (K::Space, Code::Space),
        ];
        letters.into_iter().chain(others).find(|(k, _)| *k == key).map(|(_, c)| c)
    }

    fn hotkey(&self) -> Option<HotKey> {
        let mut mods = Modifiers::empty();
        for (on, m) in [
            (self.ctrl, Modifiers::CONTROL),
            (self.alt, Modifiers::ALT),
            (self.shift, Modifiers::SHIFT),
            (self.logo, Modifiers::META),
        ] {
            if on {
                mods |= m;
            }
        }
        Some(HotKey::new(Some(mods), self.code()?))
    }

    /// The combination as the menu shows it: `Ctrl+Alt+D`, or `⌃⌥D` on a Mac.
    pub fn label(&self) -> String {
        let mac = cfg!(target_os = "macos");
        let parts = [
            (self.ctrl, if mac { "⌃" } else { "Ctrl+" }),
            (self.alt, if mac { "⌥" } else { "Alt+" }),
            (self.shift, if mac { "⇧" } else { "Shift+" }),
            (self.logo, if mac { "⌘" } else { "Win+" }),
        ];
        let mut out: String = parts.iter().filter(|(on, _)| *on).map(|(_, s)| *s).collect();
        out.push_str(&self.key);
        out
    }
}

pub struct Hotkey {
    manager: Option<GlobalHotKeyManager>,
    registered: Option<HotKey>,
    pressed: Arc<AtomicBool>,
}

impl Hotkey {
    /// Ready to register a shortcut; presses wake the window up even when it is in the
    /// background. A system without global shortcuts gives one that always refuses.
    pub fn new(ctx: &egui::Context) -> Self {
        let pressed = Arc::new(AtomicBool::new(false));
        // On Wayland a program cannot take a key from the others; through XWayland it would only
        // hear the keys typed in other X11 programs, which is worse than saying it is not there.
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let wayland = cfg!(unix)
            && !cfg!(target_os = "macos")
            && (var("XDG_SESSION_TYPE").eq_ignore_ascii_case("wayland") || !var("WAYLAND_DISPLAY").is_empty());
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
        Self { manager, registered: None, pressed }
    }

    /// No shortcut from any program, and nothing asked of the system: for tests of the window.
    #[cfg(test)]
    pub fn off() -> Self {
        Self { manager: None, registered: None, pressed: Arc::new(AtomicBool::new(false)) }
    }

    /// Registers this combination, or none. `false` when one was wanted and the system refused
    /// it: another program holds it, or the desktop has no global shortcuts (Wayland). The
    /// combination registered before stays then.
    pub fn set(&mut self, combo: Option<&Combo>) -> bool {
        let wanted = combo.and_then(Combo::hotkey);
        let Some(manager) = &self.manager else { return combo.is_none() };
        if wanted == self.registered {
            return combo.is_none() || wanted.is_some();
        }
        let Some(new) = wanted else {
            if let Some(old) = self.registered.take() {
                let _ = manager.unregister(old);
            }
            return combo.is_none();
        };
        if manager.register(new).is_err() {
            return false;
        }
        if let Some(old) = self.registered.replace(new) {
            let _ = manager.unregister(old);
        }
        true
    }

    /// Whether the shortcut was pressed since the last call.
    pub fn take_pressed(&self) -> bool {
        self.pressed.swap(false, Ordering::Relaxed)
    }
}
