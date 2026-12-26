//! Harmonic-Locked Living Heartbeat Timekeeper (`PulseEngine`, ADR-002 & Spec 02).

use orchestra_protocol::{HoldingKind, LifecyclePhase, Scope};

/// Clean musical ratio locking user-configured `window_ms` into `[800, 1500] ms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicRatio {
    OneToOne,
    Multiply(u32),
    Divide(u32),
}

/// Computes `T_hb_base(W)` strictly inside the `[800, 1500] ms` biological comfort zone.
pub fn compute_harmonic_base_ms(window_ms: u32) -> (u32, HarmonicRatio) {
    let mut t = window_ms.clamp(150, 3000);
    if t < 800 {
        let mut mul = 1u32;
        while t < 800 {
            t *= 2;
            mul *= 2;
        }
        (t, HarmonicRatio::Multiply(mul))
    } else if t > 1500 {
        let mut div = 1u32;
        while t > 1500 {
            t /= 2;
            div *= 2;
        }
        (t, HarmonicRatio::Divide(div))
    } else {
        (t, HarmonicRatio::OneToOne)
    }
}

/// Manages Living Heartbeat timing, Phase `0..6` multipliers, gradual physiological
/// recovery cooldown, Phase 6 ritardando sign-off, and Phase 4 blocked backoff.
#[derive(Debug, Clone)]
pub struct PulseEngine {
    pub scope: Scope,
    pub window_ms: u32,
    pub phase: LifecyclePhase,
    pub holding: HoldingKind,
    pub holding_beats: u32,
    pub multiplier: f32,
    pub calm_beats_since_distress: u32,
    pub ritardando_step: u8,
    pub next_beat_ms: Option<u64>,
    pub blocked_backoff_ms: u64,
    pub next_blocked_reminder_ms: Option<u64>,
}

impl PulseEngine {
    pub fn new(scope: Scope) -> Self {
        Self {
            scope,
            window_ms: scope.default_window_ms(),
            phase: LifecyclePhase::Dormant,
            holding: HoldingKind::None,
            holding_beats: 0,
            multiplier: 1.0,
            calm_beats_since_distress: 0,
            ritardando_step: 0,
            next_beat_ms: None,
            blocked_backoff_ms: 4_000,
            next_blocked_reminder_ms: None,
        }
    }

    pub fn set_scope(&mut self, scope: Scope, override_window: Option<u32>) {
        self.scope = scope;
        self.window_ms = override_window
            .unwrap_or_else(|| scope.default_window_ms())
            .clamp(150, 3000);
    }

    pub fn set_window_ms(&mut self, window_ms: u32) {
        self.window_ms = window_ms.clamp(150, 3000);
    }

    /// Current live Heartbeat interval clamped strictly to `[560, 1600] ms`.
    pub fn effective_interval_ms(&self) -> u64 {
        let (base, _) = compute_harmonic_base_ms(self.window_ms);
        let raw = (base as f32 / self.multiplier.max(0.5)).round() as u64;
        raw.clamp(560, 1600)
    }

    pub fn effective_bpm(&self) -> f32 {
        if self.phase == LifecyclePhase::Dormant {
            return 0.0;
        }
        60_000.0 / self.effective_interval_ms() as f32
    }

    /// `Lub-Dub` spacing clamped to `[185, 310] ms`.
    pub fn dub_gap_ms(&self) -> f32 {
        (self.effective_interval_ms() as f32 * 0.24).clamp(185.0, 310.0)
    }

    pub fn heartbeat_intensity(&self) -> f32 {
        match self.phase {
            LifecyclePhase::Dormant => 0.0,
            LifecyclePhase::Starting => 0.55,
            LifecyclePhase::Flow => 0.75,
            LifecyclePhase::Milestone => 0.82,
            LifecyclePhase::Blocked => 0.68,
            LifecyclePhase::Distress => 1.08,
            LifecyclePhase::Completed => match self.ritardando_step {
                0 => 0.72,
                1 => 0.44,
                _ => 0.20,
            },
        }
    }

    pub fn enter_phase(&mut self, phase: LifecyclePhase, custom_mult: Option<f32>, now_ms: u64) {
        self.phase = phase;
        self.ritardando_step = 0;
        match phase {
            LifecyclePhase::Dormant => {
                self.holding = HoldingKind::None;
                self.holding_beats = 0;
                self.multiplier = 1.0;
                self.next_beat_ms = None;
                self.next_blocked_reminder_ms = None;
            }
            LifecyclePhase::Starting => {
                self.multiplier = custom_mult.unwrap_or(0.95);
                self.next_beat_ms.get_or_insert(now_ms);
            }
            LifecyclePhase::Flow => {
                self.holding = HoldingKind::None;
                self.holding_beats = 0;
                self.multiplier = custom_mult.unwrap_or(1.0);
                self.next_beat_ms.get_or_insert(now_ms);
                self.next_blocked_reminder_ms = None;
            }
            LifecyclePhase::Milestone => {
                self.multiplier = custom_mult.unwrap_or(1.04);
                self.next_beat_ms.get_or_insert(now_ms);
            }
            LifecyclePhase::Blocked => {
                self.holding = HoldingKind::Blocked;
                self.holding_beats = 0;
                self.multiplier = custom_mult.unwrap_or(0.75);
                self.blocked_backoff_ms = 4_000;
                self.next_blocked_reminder_ms = Some(now_ms + self.blocked_backoff_ms);
                self.next_beat_ms.get_or_insert(now_ms);
            }
            LifecyclePhase::Distress => {
                self.multiplier = custom_mult.unwrap_or(1.50).clamp(1.25, 1.65);
                self.calm_beats_since_distress = 0;
                self.next_beat_ms.get_or_insert(now_ms);
            }
            LifecyclePhase::Completed => {
                self.holding = HoldingKind::None;
                self.holding_beats = 0;
                self.multiplier = 1.0;
                self.next_blocked_reminder_ms = None;
                self.next_beat_ms = Some(now_ms);
            }
        }
    }

    /// Advances the clock by one Heartbeat `Lub` beat, returning
    /// `(should_emit_hb, reached_dormant, recovered_from_distress, emit_holding_tint)`.
    pub fn advance_beat(
        &mut self,
        now_ms: u64,
        had_distress_event: bool,
    ) -> (bool, bool, bool, bool) {
        if self.phase == LifecyclePhase::Dormant {
            return (false, false, false, false);
        }

        let mut recovered = false;

        if self.phase == LifecyclePhase::Completed {
            let (base, _) = compute_harmonic_base_ms(self.window_ms);
            if self.ritardando_step >= 3 {
                self.enter_phase(LifecyclePhase::Dormant, None, now_ms);
                return (false, true, false, false);
            }
            let stretch = match self.ritardando_step {
                0 => 1.00,
                1 => 1.15,
                _ => 1.45,
            };
            self.ritardando_step += 1;
            self.next_beat_ms = Some(now_ms + (base as f32 * stretch).round() as u64);
            return (true, false, false, false);
        }

        let mut emit_holding_tint = false;
        if self.holding != HoldingKind::None {
            self.holding_beats += 1;
            if self.holding_beats.is_multiple_of(4) {
                emit_holding_tint = true;
            }
        }

        if self.phase == LifecyclePhase::Distress
            && !had_distress_event
            && self.holding != HoldingKind::Escalation
        {
            self.calm_beats_since_distress += 1;
            if self.calm_beats_since_distress >= 2 {
                // Smooth physiological deceleration: reduce remaining excess by 25% per beat
                let excess = self.multiplier - 1.0;
                if excess <= 0.06 {
                    self.multiplier = 1.0;
                    self.phase = LifecyclePhase::Flow;
                    recovered = true;
                } else {
                    self.multiplier = 1.0 + excess * 0.75;
                }
            }
        } else if self.phase == LifecyclePhase::Milestone || self.phase == LifecyclePhase::Starting {
            self.phase = LifecyclePhase::Flow;
            self.multiplier = 1.0;
        }

        self.next_beat_ms = Some(now_ms + self.effective_interval_ms());
        (true, false, recovered, emit_holding_tint)
    }

    /// Checks whether a Phase 4 Blocked exponential backoff reminder (`4s -> 8s -> 16s -> 32s`) is due.
    pub fn poll_blocked_reminder(&mut self, now_ms: u64) -> bool {
        if self.phase != LifecyclePhase::Blocked {
            return false;
        }
        if let Some(due) = self.next_blocked_reminder_ms
            && now_ms >= due
        {
            self.blocked_backoff_ms = (self.blocked_backoff_ms * 2).min(32_000);
            self.next_blocked_reminder_ms = Some(now_ms + self.blocked_backoff_ms);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmonic_lock_stays_in_biological_bounds() {
        assert_eq!(compute_harmonic_base_ms(1100), (1100, HarmonicRatio::OneToOne));
        assert_eq!(compute_harmonic_base_ms(600), (1200, HarmonicRatio::Multiply(2)));
        assert_eq!(compute_harmonic_base_ms(200), (800, HarmonicRatio::Multiply(4)));
        assert_eq!(compute_harmonic_base_ms(1800), (900, HarmonicRatio::Divide(2)));
        assert_eq!(compute_harmonic_base_ms(3000), (1500, HarmonicRatio::Divide(2)));
    }
}
