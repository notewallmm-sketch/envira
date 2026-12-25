//! Worker threads placed by the work they are doing: heavy translation and
//! compile bursts on the P-cores while the title is held at its menu, and
//! every worker off the P-cores while the title is drawing frames.
//!
//! Placement is a hint (`SetThreadIdealProcessor`), so the scheduler can still
//! move a thread when it is the only one runnable, and on a CPU without hybrid
//! cores it costs one call per state change and nothing else.
//! `ENVIRA_WORKER_E_CORES` default on; `0` disables it.

use std::cell::Cell;
use std::sync::OnceLock;

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("ENVIRA_WORKER_E_CORES")
            .map(|v| {
                !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
            })
            .unwrap_or(true);
        if on {
            tracing::info!(
                "cpu placement: heavy work on the P-cores while the menu holds, workers off them while it plays (ENVIRA_WORKER_E_CORES)"
            );
        }
        on
    })
}

thread_local! {
    /// The last side this thread was placed on: 0 none, 1 P, 2 E.
    static LAST: Cell<u8> = const { Cell::new(0) };
}

fn place(ideal: u32) {
    // SAFETY: the calling thread and a valid processor number.
    unsafe {
        windows::Win32::System::Threading::SetThreadIdealProcessor(
            windows::Win32::System::Threading::GetCurrentThread(),
            ideal,
        );
    }
}

/// Places worker `worker` for `heavy` work. Heavy: the worker's own logical
/// processor, so a burst of 16 compiles spreads across every core the CPU has,
/// P and E alike. Light: the last logical processors, so translation and blob
/// writes stay off the P-cores while the title draws. Nothing happens on CPUs
/// too small to have two sides.
pub(crate) fn set(worker: usize, heavy: bool) {
    if !on() {
        return;
    }
    let logical = std::thread::available_parallelism().map_or(0, |n| n.get()) as u32;
    if logical <= 2 {
        return;
    }
    let want = if heavy { 1 } else { 2 };
    if LAST.with(Cell::get) == want {
        return;
    }
    LAST.with(|c| c.set(want));
    let ideal = if heavy { (worker as u32) % logical } else { logical - 1 };
    place(ideal);
}

/// At the start of a background worker: off the P-cores until [`set`] says
/// otherwise.
pub(crate) fn background() {
    set(0, false);
}
