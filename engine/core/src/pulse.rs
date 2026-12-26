//! Harmonic-Locked Living Heartbeat Timekeeper (`PulseEngine`, ADR-002 & Spec 02).

use orchestra_protocol::{HoldingKind, LifecyclePhase, ScaleMode, Scope};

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

/// Decoupled Living Heartbeat Clock (`66–68 BPM` EMA breathing) and Adaptive Telemetry Window Governor.
#[derive(Debug, Clone)]
pub struct PulseEngine {
    pub scope: Scope,
    pub scale_mode: ScaleMode,
    pub agent_count: u32,
    pub window_ms: u32,
    pub phase: LifecyclePhase,
    pub holding: HoldingKind,
    pub holding_beats: u32,
    pub beat_index: u64,
    pub current_bpm: f32,
    pub target_bpm: f32,
    pub norm_density: f32,
    pub multiplier: f32,
    pub calm_beats_since_distress: u32,
    pub ritardando_step: u8,
    pub next_beat_ms: Option<u64>,
    pub next_window_ms: Option<u64>,
    pub blocked_backoff_ms: u64,
    pub next_blocked_reminder_ms: Option<u64>,
}

impl PulseEngine {
    pub fn new(scope: Scope) -> Self {
        let default_agents = match scope {
            Scope::Single => 1,
            Scope::Swarm => 6,
            Scope::MultiSwarm => 40,
        };
        let scale_mode = ScaleMode::from_agent_count(default_agents);
        Self {
            scope,
            scale_mode,
            agent_count: default_agents,
            window_ms: scope.default_window_ms(),
            phase: LifecyclePhase::Dormant,
            holding: HoldingKind::None,
            holding_beats: 0,
            beat_index: 0,
            current_bpm: 67.0,
            target_bpm: 67.0,
            norm_density: 0.0,
            multiplier: 1.0,
            calm_beats_since_distress: 0,
            ritardando_step: 0,
            next_beat_ms: None,
            next_window_ms: None,
            blocked_backoff_ms: 4_000,
            next_blocked_reminder_ms: None,
        }
    }

    pub fn set_agent_count(&mut self, count: u32) {
        self.agent_count = count.max(1);
        self.scale_mode = ScaleMode::from_agent_count(self.agent_count);
        self.window_ms = self.scale_mode.default_window_ms();
    }

    pub fn set_scope(&mut self, scope: Scope, override_window: Option<u32>) {
        self.scope = scope;
        let inferred = match scope {
            Scope::Single => 1,
            Scope::Swarm => 6,
            Scope::MultiSwarm => 40,
        };
        self.agent_count = inferred;
        self.scale_mode = ScaleMode::from_agent_count(inferred);
        self.window_ms = override_window
            .unwrap_or_else(|| scope.default_window_ms())
            .clamp(150, 3000);
    }

    pub fn set_window_ms(&mut self, window_ms: u32) {
        self.window_ms = window_ms.clamp(150, 3000);
    }

    /// Updates smoothed density and breathes target BPM gently in `[66.0, 68.0]` via EMA.
    pub fn update_telemetry_density(&mut self, norm_density: f32) {
        self.norm_density = norm_density.clamp(0.0, 1.0);
        self.target_bpm = 66.0 + self.norm_density * 2.0;
        self.current_bpm = self.current_bpm * 0.72 + self.target_bpm * 0.28;
    }

    /// Current live Heartbeat interval anchored to the breathing `66–68 BPM` clock (~882–909 ms).
    pub fn effective_interval_ms(&self) -> u64 {
        let base_ms = (60_000.0 / self.current_bpm.clamp(64.0, 70.0)).round();
        let raw = (base_ms / self.multiplier.max(0.5)).round() as u64;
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
            LifecyclePhase::Milestone => 0.80,
            LifecyclePhase::Blocked => 0.75,
            LifecyclePhase::Distress => 0.92,
            LifecyclePhase::Completed => match self.ritardando_step {
                0 => 0.70,
                1 => 0.42,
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
                self.next_window_ms = None;
                self.next_blocked_reminder_ms = None;
            }
            LifecyclePhase::Starting => {
                self.multiplier = custom_mult.unwrap_or(0.98);
                self.next_beat_ms.get_or_insert(now_ms);
                self.next_window_ms.get_or_insert(now_ms + self.window_ms as u64);
            }
            LifecyclePhase::Flow => {
                self.holding = HoldingKind::None;
                self.holding_beats = 0;
                self.multiplier = custom_mult.unwrap_or(1.0);
                self.next_beat_ms.get_or_insert(now_ms);
                self.next_window_ms.get_or_insert(now_ms + self.window_ms as u64);
                self.next_blocked_reminder_ms = None;
            }
            LifecyclePhase::Milestone => {
                self.multiplier = custom_mult.unwrap_or(1.02);
                self.next_beat_ms.get_or_insert(now_ms);
                self.next_window_ms.get_or_insert(now_ms + self.window_ms as u64);
            }
            LifecyclePhase::Blocked => {
                self.holding = HoldingKind::Blocked;
                self.holding_beats = 0;
                self.multiplier = custom_mult.unwrap_or(0.82);
                self.blocked_backoff_ms = 3_600;
                self.next_blocked_reminder_ms = Some(now_ms + self.blocked_backoff_ms);
                self.next_beat_ms.get_or_insert(now_ms);
                self.next_window_ms.get_or_insert(now_ms + self.window_ms as u64);
            }
            LifecyclePhase::Distress => {
                self.multiplier = custom_mult.unwrap_or(1.30).clamp(1.15, 1.55);
                self.calm_beats_since_distress = 0;
                self.next_beat_ms.get_or_insert(now_ms);
                self.next_window_ms.get_or_insert(now_ms + self.window_ms as u64);
            }
            LifecyclePhase::Completed => {
                self.holding = HoldingKind::None;
                self.holding_beats = 0;
                self.multiplier = 1.0;
                self.next_blocked_reminder_ms = None;
                self.next_window_ms = None;
                self.next_beat_ms = Some(now_ms);
            }
        }
    }

    /// Polls whether the decoupled telemetry aggregation window `w` has elapsed.
    pub fn poll_telemetry_window(&mut self, now_ms: u64) -> bool {
        if self.phase == LifecyclePhase::Dormant || self.phase == LifecyclePhase::Completed {
            return false;
        }
        if let Some(due) = self.next_window_ms
            && now_ms >= due
        {
            self.next_window_ms = Some(now_ms + self.window_ms as u64);
            return true;
        }
        false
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

        self.beat_index += 1;
        let mut recovered = false;

        if self.phase == LifecyclePhase::Completed {
            let base_ms = (60_000.0 / self.current_bpm.clamp(64.0, 70.0)).round();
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
            self.next_beat_ms = Some(now_ms + (base_ms * stretch).round() as u64);
            return (true, false, false, false);
        }

        let mut emit_holding_tint = false;
        if self.holding != HoldingKind::None {
            self.holding_beats += 1;
            if self.beat_index.is_multiple_of(4) {
                emit_holding_tint = true;
            }
        }

        if self.phase == LifecyclePhase::Distress
            && !had_distress_event
            && self.holding != HoldingKind::Escalation
        {
            self.calm_beats_since_distress += 1;
            if self.calm_beats_since_distress >= 2 {
                let excess = self.multiplier - 1.0;
                if excess <= 0.04 {
                    self.multiplier = 1.0;
                    self.phase = LifecyclePhase::Flow;
                    recovered = true;
                } else {
                    self.multiplier = 1.0 + excess * 0.72;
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
