//! The compile governor: when the frame is already over budget for a few
//! frames in a row, stop *starting* new pipeline compiles for a short hold,
//! and let the ones in flight finish. A draw that really needs one still
//! makes it on the spot; this only parks the background queue while the
//! title is struggling.
//!
//! The frame signal is this module's own: [`frame`] is called where the host
//! presents, so the governor does not depend on any pacing module.
//!
//! `ENVIRA_COMPILE_GOV` default on. `ENVIRA_GOV_FRAME_MS` (40), the frame
//! length that counts as over budget; `ENVIRA_GOV_FRAMES` (3) in a row;
//! `ENVIRA_GOV_HOLD_MS` (750) how long the queue is parked.

use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicBool, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::time::{Duration, Instant};

static PAUSED: AtomicBool = AtomicBool::new(false);
/// When the hold ends, in milliseconds since [`START`].
static UNTIL: AtomicU64 = AtomicU64::new(0);
static START: OnceLock<Instant> = OnceLock::new();
/// Frames presented, and when the last one was, in microseconds since
/// [`START`].
static FRAME: AtomicU64 = AtomicU64::new(0);
static AT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn now_us() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_micros() as u64
}

fn num(var: &str, default: u64) -> u64 {
    std::env::var(var).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("ENVIRA_COMPILE_GOV")
            .map(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
            .unwrap_or(true);
        if on {
            tracing::info!(
                "compile governor: on ({} ms frames x{} parks compiles {} ms; ENVIRA_COMPILE_GOV=0 off)",
                num("ENVIRA_GOV_FRAME_MS", 40),
                num("ENVIRA_GOV_FRAMES", 3),
                num("ENVIRA_GOV_HOLD_MS", 750)
            );
        }
        on
    })
}

/// At each frame presented: the governor's clock.
#[inline]
pub(crate) fn frame() {
    if !enabled() {
        return;
    }
    FRAME.fetch_add(1, Relaxed);
    AT.store(now_us(), Relaxed);
}

/// Whether background compiles are parked right now. Never during the menu
/// hold: loading is exactly when compiles must run flat out.
pub(crate) fn paused() -> bool {
    if !enabled() || crate::pipeline::startup_active() {
        return false;
    }
    if !PAUSED.load(Acquire) {
        return false;
    }
    if now_ms() >= UNTIL.load(Relaxed) {
        PAUSED.store(false, Release);
        return false;
    }
    true
}

/// Starts the watcher once.
pub(crate) fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if !enabled() {
        return;
    }
    ONCE.call_once(|| {
        let _ = std::thread::Builder::new().name("envira-compile-gov".into()).spawn(|| {
            let over_ms = num("ENVIRA_GOV_FRAME_MS", 40);
            let over_n = num("ENVIRA_GOV_FRAMES", 3) as u32;
            let hold_ms = num("ENVIRA_GOV_HOLD_MS", 750);
            let mut frame = FRAME.load(Relaxed);
            let mut at = AT.load(Relaxed);
            let mut streak = 0u32;
            loop {
                std::thread::sleep(Duration::from_millis(20));
                let now = FRAME.load(Relaxed);
                if now == frame {
                    continue;
                }
                let took = (AT.load(Relaxed).saturating_sub(at)) / 1000;
                frame = now;
                at = AT.load(Relaxed);
                if crate::pipeline::startup_active() {
                    streak = 0;
                    continue;
                }
                if took >= over_ms {
                    streak += 1;
                    if streak >= over_n {
                        streak = 0;
                        UNTIL.store(now_ms() + hold_ms, Relaxed);
                        if !PAUSED.swap(true, Release) {
                            tracing::info!(
                                took_ms = took,
                                hold_ms,
                                "compile governor: frame over budget, background compiles parked"
                            );
                        }
                    }
                } else {
                    streak = 0;
                }
            }
        });
    });
}
