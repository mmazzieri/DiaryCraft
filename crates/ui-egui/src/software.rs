//! Drawing without a graphics card: when the window is drawn by the processor, it is drawn less often.
//!
//! The flag is set once, when the window opens on a processor adapter (WARP, llvmpipe, lavapipe).
//! With a graphics card nothing changes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static SOFTWARE: AtomicBool = AtomicBool::new(false);

/// Whether the window is drawn by the processor.
pub fn is_software() -> bool {
    SOFTWARE.load(Ordering::Relaxed)
}

pub fn set_software(software: bool) {
    SOFTWARE.store(software, Ordering::Relaxed);
}

/// The shortest wait before a timed repaint while drawing by the processor.
pub const SOFTWARE_MIN_WAIT: Duration = Duration::from_millis(250);

/// The wait between two looks at the timers of the page (autosave, the file on disk, the folder,
/// the notice) when nothing happens.
pub const IDLE_WAIT: Duration = Duration::from_millis(500);

/// The same while drawing by the processor. Nothing on screen moves by itself: the file on disk is
/// compared every 2 s, the folder every 10 s, a notice goes after 6 s, so a look every second is
/// enough; a pending autosave asks for its own moment through [`idle_wait`].
pub const SOFTWARE_IDLE_WAIT: Duration = Duration::from_secs(1);

/// The wait before a timed repaint: never under [`SOFTWARE_MIN_WAIT`] while drawing by the processor.
pub fn capped(wanted: Duration, software: bool) -> Duration {
    if software { wanted.max(SOFTWARE_MIN_WAIT) } else { wanted }
}

/// Asks for a repaint after `wanted`, or later while drawing by the processor.
pub fn repaint_after(ctx: &egui::Context, wanted: Duration) {
    ctx.request_repaint_after(capped(wanted, is_software()));
}

/// The wait before the next look at the timers. With a graphics card, always [`IDLE_WAIT`]; drawn
/// by the processor, [`SOFTWARE_IDLE_WAIT`], or less when the autosave is due sooner (`save_in`),
/// so the page is written as soon after the last keystroke as with a graphics card.
pub fn idle_wait(software: bool, save_in: Option<Duration>) -> Duration {
    if !software {
        return IDLE_WAIT;
    }
    let wait = save_in.map_or(SOFTWARE_IDLE_WAIT, |s| s.min(SOFTWARE_IDLE_WAIT));
    capped(wait, true)
}

/// The time of egui's animations: none while drawing by the processor (the app has no motion
/// setting of its own).
pub fn animation_time(software: bool, usual: f32) -> f32 {
    if software { 0.0 } else { usual }
}

/// Says which adapter draws the window, and whether it is the processor.
pub fn drawn_by_processor(info: &eframe::wgpu::AdapterInfo) -> bool {
    eprintln!("diarycraft: the window is drawn by {} ({:?}, {:?})", info.name, info.backend, info.device_type);
    let software = info.device_type == eframe::wgpu::DeviceType::Cpu;
    if software {
        eprintln!(
            "diarycraft: warning: the window is drawn by the processor, without a graphics card: it is drawn less often"
        );
    }
    software
}
