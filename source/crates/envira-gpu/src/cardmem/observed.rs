//! Card use window of the last world samples (`Figures`), kept for the
//! pressure/budget line. The launcher-side observed-session writer from
//! upstream 0.8.0 stays out: the Envira launcher has its own VRAM handling.
use super::Figures;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Window {
    samples: u64,
    over_target: u64,
    peak: u32,
    pressure: u32,
    used: u32,
    budget: u32,
}

impl Window {
    pub(super) const EMPTY: Self = Self {
        samples: 0,
        over_target: 0,
        peak: 0,
        pressure: 0,
        used: 0,
        budget: 0,
    };

    pub(super) fn sample(&mut self, f: Figures, level: u32) {
        if f.used >> 20 < 3500 || f.system == 0 || f.budget == 0 {
            return;
        }
        self.samples += 1;
        self.over_target += u64::from(f.used > f.target());
        self.pressure = self.pressure.max(level);
        self.used = (f.used >> 20) as u32;
        self.peak = self.peak.max(self.used);
        // Preserve DXGI's uncapped allowance. A later launch can remove a cap.
        self.budget = (f.system >> 20) as u32;
    }

    pub(super) fn publish(self) {}
}
