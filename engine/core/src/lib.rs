//! Pure, deterministic, zero-OS-dependency Agent Orchestra core engine (`orchestra-core`).
//!
//! Strictly adheres to ADR-001..007 and Spec 01..06:
//! - Zero knowledge of AI harnesses, IDEs, shells, or OS audio drivers.
//! - Pure unidirectional pipeline: `OrchestraSignal -> EngineCore::tick() -> Vec<RenderCommand> -> AudioBackend`.

pub mod adapter;
pub mod harmony;
pub mod prng;
pub mod pulse;
pub mod window;

use crate::adapter::adapt_gesture;
use crate::harmony::{
    SymbolicGesture, count_common_tone_ties, mist_pitch_for_seq, resolve_builtin_voicing,
    resolve_custom_intent, transpose_hz,
};
use crate::pulse::PulseEngine;
use crate::window::{AccumulatedEvent, WindowAccumulator, proportional_magnitude};
use orchestra_protocol::{
    CustomSignalIntent, HarnessManifest, HoldingKind, LifecyclePhase, OrchestraSignal,
    ProtocolError, RenderCommand, Salience, Scope, SignalType, SoundpackManifest,
};
use std::collections::BTreeMap;

/// Universal 1-method trait implemented by every audio renderer (`kira+fundsp`,
/// WebAudio WASM, future MIDI/OSC, and deterministic test verifiers).
pub trait AudioBackend {
    fn execute(&mut self, cmd: RenderCommand);
}

/// Isolated workspace overlay (`.orchestra.toml`) scoped strictly to one `scope_id`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkspaceOverlay {
    pub window_ms: Option<u32>,
    pub root_midi: Option<i32>,
    pub mist_enabled: Option<bool>,
}

/// Pure deterministic compositional brain of Agent Orchestra.
#[derive(Debug, Clone)]
pub struct EngineCore {
    pub soundpack: SoundpackManifest,
    pub pulse: PulseEngine,
    pub root_midi: i32,
    pub focused_scope_id: Option<String>,
    accumulator: WindowAccumulator,
    custom_signals: BTreeMap<String, CustomSignalIntent>,
    workspace_overlays: BTreeMap<String, WorkspaceOverlay>,
    pending_mist: Vec<(String, f32)>,
    prev_chord_freqs: Vec<f32>,
    mist_ducked: bool,
    active_holding: HoldingKind,
    seq_id: u64,
    active_scope_id: String,
}

impl EngineCore {
    pub fn new(soundpack: SoundpackManifest, initial_scope: Scope) -> Result<Self, ProtocolError> {
        soundpack.validate()?;
        Ok(Self {
            soundpack,
            pulse: PulseEngine::new(initial_scope),
            root_midi: 60, // C4 Major / Warm Lydian default
            focused_scope_id: None,
            accumulator: WindowAccumulator::default(),
            custom_signals: BTreeMap::new(),
            workspace_overlays: BTreeMap::new(),
            pending_mist: Vec::new(),
            prev_chord_freqs: Vec::new(),
            mist_ducked: false,
            active_holding: HoldingKind::None,
            seq_id: 0,
            active_scope_id: "default".to_string(),
        })
    }

    /// Handshake registration for a harness manifest (`POST /v1/register`).
    pub fn register_harness(&mut self, manifest: HarnessManifest) -> Result<(), ProtocolError> {
        manifest.validate()?;
        for (name, intent) in manifest.custom_signals {
            self.custom_signals.insert(name, intent);
        }
        Ok(())
    }

    /// Applies an isolated `.orchestra.toml` overlay strictly to `scope_id`.
    pub fn apply_workspace_overlay(&mut self, scope_id: impl Into<String>, overlay: WorkspaceOverlay) {
        self.workspace_overlays.insert(scope_id.into(), overlay);
    }

    /// Sets multi-harness focus (`Some(scope_id)` solos that scope; `None` restores rollup).
    pub fn focus_scope(&mut self, scope_id: Option<String>) {
        self.focused_scope_id = scope_id;
    }

    /// Swaps the active Soundpack fluidly at runtime.
    pub fn set_soundpack(&mut self, soundpack: SoundpackManifest) -> Result<(), ProtocolError> {
        soundpack.validate()?;
        self.soundpack = soundpack;
        Ok(())
    }

    /// Ingests one canonical `OrchestraSignal` into the accumulator or Distant Mist queue.
    pub fn ingest(&mut self, signal: OrchestraSignal) {
        self.active_scope_id = signal.scope_id.clone();

        // Update listening scope when higher scope appears (or matches active scope)
        if signal.scope != self.pulse.scope {
            let overlay_w = self
                .workspace_overlays
                .get(&signal.scope_id)
                .and_then(|o| o.window_ms);
            self.pulse.set_scope(signal.scope, overlay_w);
        }

        // Focus isolation: unfocused scopes dim silently into Distant Mist!
        if let Some(ref focused) = self.focused_scope_id
            && focused != &signal.scope_id
        {
            self.pending_mist.push((signal.scope_id, signal.pan_hint));
            return;
        }

        // Resolve salience (checking custom registered harness intents if applicable)
        let (effective_salience, priority_rank) = match &signal.signal_type {
            SignalType::Custom(alias) => {
                if let Some(intent) = self.custom_signals.get(alias) {
                    (intent.salience, intent.priority_rank)
                } else {
                    (Salience::DistantMist, 6)
                }
            }
            other => (signal.salience, other.default_priority_rank()),
        };

        if effective_salience == Salience::DistantMist
            || signal.signal_type == SignalType::RoutineMist
        {
            let mist_allowed = self
                .workspace_overlays
                .get(&signal.scope_id)
                .and_then(|o| o.mist_enabled)
                .unwrap_or(true);
            if mist_allowed {
                self.pending_mist.push((signal.scope_id, signal.pan_hint));
            }
            if self.pulse.phase == LifecyclePhase::Dormant {
                self.pulse.enter_phase(LifecyclePhase::Flow, None, signal.t_ms);
            }
            return;
        }

        if self.pulse.phase == LifecyclePhase::Dormant {
            let init_phase = if signal.signal_type == SignalType::Startup {
                LifecyclePhase::Starting
            } else {
                LifecyclePhase::Flow
            };
            self.pulse.enter_phase(init_phase, None, signal.t_ms);
        }

        self.accumulator.push(
            signal.signal_type,
            signal.count,
            signal.pan_hint,
            priority_rank,
            signal.scope_idle,
            signal.scope_id,
        );
    }

    /// Advances the deterministic simulation to `now_ms` and returns pure `RenderCommand`s.
    pub fn tick(&mut self, now_ms: u64) -> Vec<RenderCommand> {
        let mut cmds = Vec::new();

        // 1. Flush any queued Distant Mist notes (always softly blurred, zero interruption)
        for (scope_id, pan) in std::mem::take(&mut self.pending_mist) {
            self.seq_id += 1;
            let root = self.effective_root_midi(&scope_id);
            cmds.push(RenderCommand::PlayMist {
                freq_hz: mist_pitch_for_seq(self.seq_id, root),
                pan: pan.clamp(-1.0, 1.0),
            });
        }

        // 2. Check Phase 4 Blocked exponential backoff reminder (`4s -> 8s -> 16s -> 32s`)
        if self.pulse.poll_blocked_reminder(now_ms) {
            let (slot, freqs) = resolve_builtin_voicing(&SignalType::Blocked, 1, self.root_midi);
            self.seq_id += 1;
            let gesture = SymbolicGesture {
                voice_slot: slot,
                freqs_hz: freqs,
                tied_count: 0,
                magnitude: 0.45,
                weight_bias: 1.0,
                pan: -0.35,
                is_distress: false,
            };
            cmds.push(adapt_gesture(&gesture, &self.soundpack, self.seq_id));
        }

        // 3. Fire Heartbeat `Lub` downbeat + flush accumulated Window `W` event
        if let Some(due_ms) = self.pulse.next_beat_ms
            && now_ms >= due_ms
        {
            let flushed = self.accumulator.flush_on_lub();
            let had_distress = flushed.as_ref().is_some_and(|ev| {
                matches!(
                    ev.signal_type,
                    SignalType::AgentKilled | SignalType::EscalateHuman | SignalType::BudgetCritical
                )
            });

            if let Some(ev) = flushed {
                self.handle_flushed_event(ev, now_ms, &mut cmds);
            }

            let prev_phase = self.pulse.phase;
            let intensity = self.pulse.heartbeat_intensity();
            let dub_gap_ms = self.pulse.dub_gap_ms();
            let body_hz = self.soundpack.heartbeat.body_hz_for_scope(self.pulse.scope);

            let (emit_hb, reached_dormant, recovered) =
                self.pulse.advance_beat(now_ms, had_distress);

            if emit_hb {
                cmds.push(RenderCommand::PlayHeartbeat {
                    body_hz,
                    dub_gap_ms,
                    intensity,
                });
            }
            if recovered && self.mist_ducked {
                self.mist_ducked = false;
                cmds.push(RenderCommand::SetMistDucking {
                    duck_db: 0.0,
                    ramp_ms: 650.0,
                });
            }
            if reached_dormant || self.pulse.phase != prev_phase {
                cmds.push(RenderCommand::SetPhase {
                    scope_id: self.active_scope_id.clone(),
                    phase: self.pulse.phase.as_u8(),
                    effective_bpm: (self.pulse.effective_bpm() * 10.0).round() / 10.0,
                });
            }
        }

        cmds
    }

    /// Convenience helper dispatching `tick(now_ms)` directly into any `AudioBackend`.
    pub fn tick_into(&mut self, now_ms: u64, backend: &mut dyn AudioBackend) {
        for cmd in self.tick(now_ms) {
            backend.execute(cmd);
        }
    }

    fn effective_root_midi(&self, scope_id: &str) -> i32 {
        self.workspace_overlays
            .get(scope_id)
            .and_then(|o| o.root_midi)
            .unwrap_or(self.root_midi)
    }

    fn handle_flushed_event(
        &mut self,
        ev: AccumulatedEvent,
        now_ms: u64,
        cmds: &mut Vec<RenderCommand>,
    ) {
        let root = self.effective_root_midi(&ev.scope_id);
        let mag = proportional_magnitude(ev.count, 9);

        let (slot, freqs, weight_bias, target_phase, distress_mult, is_distress) =
            match &ev.signal_type {
                SignalType::Custom(alias) => {
                    if let Some(intent) = self.custom_signals.get(alias) {
                        let (s, f) = resolve_custom_intent(intent, root);
                        let p = intent.base_phase.to_lifecycle_phase();
                        let d = p == LifecyclePhase::Distress;
                        (s, f, intent.weight_bias, p, if d { Some(1.45) } else { None }, d)
                    } else {
                        return;
                    }
                }
                SignalType::Startup => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (s, f, 1.0, LifecyclePhase::Starting, None, false)
                }
                SignalType::AgentCompleted => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    let phase = if ev.scope_idle {
                        LifecyclePhase::Completed
                    } else {
                        LifecyclePhase::Milestone
                    };
                    (s, f, 1.0, phase, None, false)
                }
                SignalType::AgentKilled => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    let mult = if ev.count <= 1 {
                        1.30
                    } else if ev.count <= 4 {
                        1.45
                    } else {
                        1.65
                    };
                    (s, f, 1.0, LifecyclePhase::Distress, Some(mult), true)
                }
                SignalType::EscalateHuman => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (s, f, 1.0, LifecyclePhase::Distress, Some(1.50), true)
                }
                SignalType::BudgetCritical => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (s, f, 1.0, LifecyclePhase::Distress, Some(1.50), true)
                }
                SignalType::Blocked => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (s, f, 1.0, LifecyclePhase::Blocked, None, false)
                }
                SignalType::AttentionResolved => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (s, f, 1.0, LifecyclePhase::Flow, Some(1.0), false)
                }
                SignalType::RoutineMist => return,
            };

        let next_holding = match &ev.signal_type {
            SignalType::Blocked => HoldingKind::Blocked,
            SignalType::EscalateHuman => HoldingKind::Escalation,
            SignalType::AttentionResolved => HoldingKind::None,
            SignalType::AgentCompleted if ev.scope_idle => HoldingKind::None,
            _ => self.active_holding,
        };

        let should_duck = is_distress || target_phase == LifecyclePhase::Blocked;
        if should_duck && !self.mist_ducked {
            self.mist_ducked = true;
            cmds.push(RenderCommand::SetMistDucking {
                duck_db: -8.0,
                ramp_ms: 80.0,
            });
        } else if !should_duck
            && self.mist_ducked
            && (target_phase == LifecyclePhase::Completed
                || ev.signal_type == SignalType::AttentionResolved)
        {
            self.mist_ducked = false;
            cmds.push(RenderCommand::SetMistDucking {
                duck_db: 0.0,
                ramp_ms: 450.0,
            });
        }

        // Do not downgrade Phase 5 Distress on a staggered secondary milestone
        if !(self.pulse.phase == LifecyclePhase::Distress
            && target_phase == LifecyclePhase::Milestone)
        {
            self.pulse.enter_phase(target_phase, distress_mult, now_ms);
            self.pulse.holding = next_holding;
            cmds.push(RenderCommand::SetPhase {
                scope_id: ev.scope_id,
                phase: self.pulse.phase.as_u8(),
                effective_bpm: (self.pulse.effective_bpm() * 10.0).round() / 10.0,
            });
        }

        if next_holding != self.active_holding {
            self.active_holding = next_holding;
            let breath_hz = (self.pulse.effective_bpm() / 120.0).clamp(0.15, 0.75);
            let pedal_cmd = match next_holding {
                HoldingKind::Blocked => RenderCommand::SetHoldingPedal {
                    kind: HoldingKind::Blocked,
                    freqs_hz: transpose_hz(&[196.00, 261.63], root), // G3 + C4 warm suspended 4th
                    gain_db: -23.0,
                    lpf_hz: 1100.0,
                    breath_hz,
                    ramp_ms: 450.0,
                },
                HoldingKind::Escalation => RenderCommand::SetHoldingPedal {
                    kind: HoldingKind::Escalation,
                    freqs_hz: transpose_hz(&[130.81, 196.00], root), // C3 + G3 warm gravity pedal
                    gain_db: -21.0,
                    lpf_hz: 950.0,
                    breath_hz,
                    ramp_ms: 350.0,
                },
                HoldingKind::None => RenderCommand::SetHoldingPedal {
                    kind: HoldingKind::None,
                    freqs_hz: Vec::new(),
                    gain_db: -48.0,
                    lpf_hz: 900.0,
                    breath_hz: 0.25,
                    ramp_ms: 350.0,
                },
            };
            cmds.push(pedal_cmd);
        }

        let tied_count = count_common_tone_ties(&self.prev_chord_freqs, &freqs);
        self.prev_chord_freqs = freqs.clone();
        self.seq_id += 1;

        let gesture = SymbolicGesture {
            voice_slot: slot,
            freqs_hz: freqs,
            tied_count,
            magnitude: mag,
            weight_bias,
            pan: ev.pan,
            is_distress,
        };
        cmds.push(adapt_gesture(&gesture, &self.soundpack, self.seq_id));
    }
}
