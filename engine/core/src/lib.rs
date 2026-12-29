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
    BED_VOICES_HZ, COMPLETE_CADD9_HZ, HOLD_HINT_F4_HZ, HOLD_MULTI_C5_HZ, SymbolicGesture,
    count_common_tone_ties, mist_pitch_for_seq, resolve_builtin_voicing, resolve_custom_intent,
    transpose_hz,
};
use crate::pulse::PulseEngine;
use crate::window::{AccumulatedEvent, WindowAccumulator, proportional_magnitude};
use orchestra_protocol::{
    CustomSignalIntent, HapticCue, HarnessManifest, HoldingKind, LifecyclePhase, OrchestraSignal,
    ProtocolError, RenderCommand, Salience, ScaleMode, Scope, SignalType, SoundpackManifest,
};
use std::collections::{BTreeMap, BTreeSet};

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
    pub mist_enabled: bool,
    accumulator: WindowAccumulator,
    custom_signals: BTreeMap<String, CustomSignalIntent>,
    workspace_overlays: BTreeMap<String, WorkspaceOverlay>,
    registered_harnesses: BTreeSet<String>,
    active_scopes: BTreeSet<String>,
    pending_mist: Vec<(String, f32)>,
    holding_agents: BTreeSet<String>,
    routine_count_in_window: u32,
    bed_active: bool,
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
            mist_enabled: true,
            accumulator: WindowAccumulator::default(),
            custom_signals: BTreeMap::new(),
            workspace_overlays: BTreeMap::new(),
            registered_harnesses: BTreeSet::new(),
            active_scopes: BTreeSet::new(),
            pending_mist: Vec::new(),
            holding_agents: BTreeSet::new(),
            routine_count_in_window: 0,
            bed_active: false,
            prev_chord_freqs: Vec::new(),
            mist_ducked: false,
            active_holding: HoldingKind::None,
            seq_id: 0,
            active_scope_id: "default".to_string(),
        })
    }

    /// Number of agents currently paused at a human approval or escalation gate.
    pub fn holding_count(&self) -> usize {
        self.holding_agents.len()
    }

    /// Handshake registration for a harness manifest (`POST /v1/register`).
    pub fn register_harness(&mut self, manifest: HarnessManifest) -> Result<(), ProtocolError> {
        manifest.validate()?;
        self.registered_harnesses.insert(manifest.harness_id.clone());
        for (name, intent) in manifest.custom_signals {
            self.custom_signals.insert(name, intent);
        }
        Ok(())
    }

    /// Returns sorted list of registered harness IDs.
    pub fn registered_harnesses(&self) -> Vec<String> {
        self.registered_harnesses.iter().cloned().collect()
    }

    /// Returns sorted list of observed `scope_id`s.
    pub fn active_scopes(&self) -> Vec<String> {
        self.active_scopes.iter().cloned().collect()
    }

    /// Applies an isolated `.orchestra.toml` overlay strictly to `scope_id`.
    pub fn apply_workspace_overlay(&mut self, scope_id: impl Into<String>, overlay: WorkspaceOverlay) {
        self.workspace_overlays.insert(scope_id.into(), overlay);
    }

    /// Sets multi-harness focus (`Some(scope_id)` solos that scope; `None` restores rollup).
    pub fn focus_scope(&mut self, scope_id: Option<String>) {
        self.focused_scope_id = scope_id;
    }

    /// Sets global root MIDI pitch (clamped to C2..C6) for musical key transposition.
    pub fn set_root_midi(&mut self, root_midi: i32) {
        self.root_midi = root_midi.clamp(36, 84);
    }

    /// Enables or disables Distant Mist globally (`scope_id == None | "all" | "default"`) or for one scope.
    pub fn set_mist_enabled(&mut self, scope_id: Option<&str>, enabled: bool) {
        match scope_id {
            None | Some("all") | Some("default") => {
                self.mist_enabled = enabled;
            }
            Some(id) => {
                self.workspace_overlays.entry(id.to_string()).or_default().mist_enabled =
                    Some(enabled);
            }
        }
    }

    /// Updates active agent count and adapts telemetry coalescing window `w` & `ScaleMode`.
    pub fn set_agent_count(&mut self, count: u32) {
        self.pulse.set_agent_count(count);
    }

    /// Swaps the active Soundpack fluidly at runtime.
    pub fn set_soundpack(&mut self, soundpack: SoundpackManifest) -> Result<(), ProtocolError> {
        soundpack.validate()?;
        self.soundpack = soundpack;
        Ok(())
    }

    /// Ingests one canonical `OrchestraSignal` into the accumulator or Two-Tier Swarm Bed.
    pub fn ingest(&mut self, signal: OrchestraSignal) {
        self.active_scope_id = signal.scope_id.clone();
        self.active_scopes.insert(signal.scope_id.clone());

        // Update listening scope when higher scope appears (or matches active scope)
        if signal.scope != self.pulse.scope {
            let overlay_w = self
                .workspace_overlays
                .get(&signal.scope_id)
                .and_then(|o| o.window_ms);
            self.pulse.set_scope(signal.scope, overlay_w);
        }

        if signal.signal_type == SignalType::Startup && signal.count > 1 {
            self.pulse.set_agent_count(signal.count);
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
            self.routine_count_in_window = self
                .routine_count_in_window
                .saturating_add(signal.count.max(1));

            let mist_allowed = self
                .workspace_overlays
                .get(&signal.scope_id)
                .and_then(|o| o.mist_enabled)
                .unwrap_or(self.mist_enabled);
            // Solo & Chamber retain soft articulated plucks; MultiTeam dissolves fully into SwarmBed.
            if mist_allowed && self.pulse.scale_mode != ScaleMode::MultiTeam {
                self.pending_mist.push((signal.scope_id, signal.pan_hint));
            }
            if self.pulse.phase == LifecyclePhase::Dormant {
                self.pulse.enter_phase(LifecyclePhase::Flow, None, signal.t_ms);
            }
            return;
        }

        // Track holding_agents set immediately so Resolve stops 4th-beat hints with zero leak.
        match &signal.signal_type {
            SignalType::Blocked => {
                self.holding_agents.insert(signal.source_id.clone());
            }
            SignalType::EscalateHuman => {
                self.holding_agents.insert(signal.source_id.clone());
            }
            SignalType::AttentionResolved => {
                let removed = self.holding_agents.remove(&signal.source_id);
                if !removed
                    && (signal.source_id == "all"
                        || signal.source_id == "default"
                        || self.holding_agents.len() <= 1)
                {
                    self.holding_agents.clear();
                }
                if self.holding_agents.is_empty() {
                    self.pulse.holding = HoldingKind::None;
                    self.active_holding = HoldingKind::None;
                    self.pulse.holding_beats = 0;
                    self.pulse.next_blocked_reminder_ms = None;
                } else {
                    // Other agents are still holding; stay in holding state without emitting F4->E4 yet.
                    return;
                }
            }
            SignalType::AgentCompleted if signal.scope_idle => {
                self.holding_agents.clear();
                self.pulse.holding = HoldingKind::None;
                self.active_holding = HoldingKind::None;
                self.pulse.holding_beats = 0;
            }
            _ => {}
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

        // 1. Flush any queued Distant Mist plucks (Solo / Chamber modes or unfocused scopes)
        for (scope_id, pan) in std::mem::take(&mut self.pending_mist) {
            self.seq_id += 1;
            let root = self.effective_root_midi(&scope_id);
            cmds.push(RenderCommand::PlayMist {
                freq_hz: mist_pitch_for_seq(self.seq_id, root),
                pan: pan.clamp(-1.0, 1.0),
            });
        }

        // 2. Decoupled Telemetry Window tick: fold routine density into SwarmBed + breathing BPM
        if self.pulse.poll_telemetry_window(now_ms) {
            let denom = (1.0 + (self.pulse.agent_count.max(1) * 4) as f32).ln();
            let norm_density = if denom > 0.0 {
                ((1.0 + self.routine_count_in_window as f32).ln() / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            self.pulse.update_telemetry_density(norm_density);
            self.routine_count_in_window = 0;

            let root = self.effective_root_midi(&self.active_scope_id);
            let bed_freqs = transpose_hz(&BED_VOICES_HZ, root);
            if self.pulse.scale_mode != ScaleMode::Solo || self.bed_active {
                self.bed_active = true;
                cmds.push(RenderCommand::UpdateSwarmBed {
                    active: true,
                    freqs_hz: bed_freqs,
                    filter_hz: (450.0 + norm_density * 1350.0).round(),
                    gain: ((0.18 + norm_density * 0.22) * 1000.0).round() / 1000.0,
                    ramp_ms: self.pulse.window_ms as f32,
                });
            }
        }

        // 3. Check Phase 4 Blocked exponential backoff reminder (`4s -> 8s -> 16s -> 32s`)
        if self.pulse.poll_blocked_reminder(now_ms) && !self.holding_agents.is_empty() {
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

        // 4. Fire Heartbeat `Lub` downbeat + flush accumulated Window `W` event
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

            let (emit_hb, reached_dormant, recovered, emit_holding_tint) =
                self.pulse.advance_beat(now_ms, had_distress);

            if emit_hb {
                cmds.push(RenderCommand::PlayHeartbeat {
                    body_hz,
                    dub_gap_ms,
                    intensity,
                });
                cmds.push(RenderCommand::EmitHaptic {
                    cue: HapticCue::SoftThud,
                });
            }
            if emit_holding_tint && !self.holding_agents.is_empty() {
                let root = self.effective_root_midi(&self.active_scope_id);
                let holding_count = self.holding_agents.len();
                let mut base_freqs = vec![196.00, 261.63, HOLD_HINT_F4_HZ];
                if holding_count > 1 {
                    base_freqs.push(HOLD_MULTI_C5_HZ);
                }
                let freqs = transpose_hz(&base_freqs, root);
                let cycle_lift_db =
                    ((self.pulse.holding_beats / 4).saturating_sub(1) as f32 * 0.8).min(2.4);
                let (base_db, lpf_hz) = match self.pulse.holding {
                    HoldingKind::Escalation => (-20.0, 1100.0),
                    _ => (-22.0, 1200.0),
                };
                cmds.push(RenderCommand::PlayHoldingTint {
                    kind: self.pulse.holding,
                    freqs_hz: freqs,
                    gain_db: (base_db + cycle_lift_db).min(-18.0),
                    lpf_hz,
                    double_tick: false,
                    holding_count,
                    beat_index: self.pulse.beat_index,
                });
                cmds.push(RenderCommand::EmitHaptic {
                    cue: HapticCue::TactileDoubleFootprint,
                });
            }
            if recovered && self.mist_ducked {
                self.mist_ducked = false;
                cmds.push(RenderCommand::SetMistDucking {
                    duck_db: 0.0,
                    ramp_ms: 300.0,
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

        let (slot, freqs, weight_bias, target_phase, distress_mult, is_distress, haptic) =
            match &ev.signal_type {
                SignalType::Custom(alias) => {
                    if let Some(intent) = self.custom_signals.get(alias) {
                        let (s, f) = resolve_custom_intent(intent, root);
                        let p = intent.base_phase.to_lifecycle_phase();
                        let d = p == LifecyclePhase::Distress;
                        let h = if d {
                            HapticCue::SharpTap
                        } else {
                            HapticCue::TactileFootprint
                        };
                        (
                            s,
                            f,
                            intent.weight_bias,
                            p,
                            if d { Some(1.18) } else { None },
                            d,
                            h,
                        )
                    } else {
                        return;
                    }
                }
                SignalType::Startup => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    if self.pulse.scale_mode != ScaleMode::Solo {
                        self.bed_active = true;
                        cmds.push(RenderCommand::UpdateSwarmBed {
                            active: true,
                            freqs_hz: transpose_hz(&BED_VOICES_HZ, root),
                            filter_hz: 520.0,
                            gain: 0.20,
                            ramp_ms: 900.0,
                        });
                    }
                    (
                        s,
                        f,
                        1.0,
                        LifecyclePhase::Starting,
                        None,
                        false,
                        HapticCue::SoftThud,
                    )
                }
                SignalType::AgentCompleted => {
                    let (s, f) = if ev.scope_idle {
                        (
                            orchestra_protocol::VoiceSlotKind::Milestone,
                            transpose_hz(&COMPLETE_CADD9_HZ, root),
                        )
                    } else {
                        resolve_builtin_voicing(&ev.signal_type, ev.count, root)
                    };
                    let phase = if ev.scope_idle {
                        if self.bed_active {
                            self.bed_active = false;
                            cmds.push(RenderCommand::UpdateSwarmBed {
                                active: false,
                                freqs_hz: transpose_hz(&BED_VOICES_HZ, root),
                                filter_hz: 450.0,
                                gain: 0.0,
                                ramp_ms: 1800.0,
                            });
                        }
                        LifecyclePhase::Completed
                    } else {
                        LifecyclePhase::Milestone
                    };
                    (
                        s,
                        f,
                        1.0,
                        phase,
                        None,
                        false,
                        HapticCue::TactileFootprint,
                    )
                }
                SignalType::AgentKilled => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    let mult = if ev.count <= 1 {
                        1.10
                    } else if ev.count <= 4 {
                        1.18
                    } else {
                        1.28
                    };
                    (
                        s,
                        f,
                        1.0,
                        LifecyclePhase::Distress,
                        Some(mult),
                        true,
                        HapticCue::SharpTap,
                    )
                }
                SignalType::EscalateHuman => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (
                        s,
                        f,
                        1.0,
                        LifecyclePhase::Distress,
                        Some(1.22),
                        true,
                        HapticCue::StrongDoubleThud,
                    )
                }
                SignalType::BudgetCritical => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (
                        s,
                        f,
                        1.0,
                        LifecyclePhase::Distress,
                        Some(1.22),
                        true,
                        HapticCue::StrongDoubleThud,
                    )
                }
                SignalType::Blocked => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (
                        s,
                        f,
                        1.0,
                        LifecyclePhase::Blocked,
                        None,
                        false,
                        HapticCue::TactileDoubleFootprint,
                    )
                }
                SignalType::AttentionResolved => {
                    let (s, f) = resolve_builtin_voicing(&ev.signal_type, ev.count, root);
                    (
                        s,
                        f,
                        1.0,
                        LifecyclePhase::Flow,
                        Some(1.0),
                        false,
                        HapticCue::TactileFootprint,
                    )
                }
                SignalType::RoutineMist => return,
            };

        let next_holding = match &ev.signal_type {
            SignalType::Blocked if !self.holding_agents.is_empty() => HoldingKind::Blocked,
            SignalType::EscalateHuman if !self.holding_agents.is_empty() => {
                HoldingKind::Escalation
            }
            SignalType::AttentionResolved if self.holding_agents.is_empty() => HoldingKind::None,
            SignalType::AgentCompleted if ev.scope_idle => HoldingKind::None,
            _ => self.active_holding,
        };

        // Duck ambient bed by -3 dB for 300 ms ONLY on Fail / Escalate (never on Holding!)
        if is_distress {
            self.mist_ducked = true;
            cmds.push(RenderCommand::SetMistDucking {
                duck_db: -3.0,
                ramp_ms: 300.0,
            });
        } else if self.mist_ducked
            && (target_phase == LifecyclePhase::Completed
                || ev.signal_type == SignalType::AttentionResolved)
        {
            self.mist_ducked = false;
            cmds.push(RenderCommand::SetMistDucking {
                duck_db: 0.0,
                ramp_ms: 300.0,
            });
        }

        // Do not downgrade Phase 5 Distress on a staggered secondary milestone
        if !(self.pulse.phase == LifecyclePhase::Distress
            && target_phase == LifecyclePhase::Milestone)
        {
            self.pulse.enter_phase(target_phase, distress_mult, now_ms);
            if next_holding != self.active_holding {
                self.pulse.holding_beats = 0;
            }
            self.pulse.holding = next_holding;
            self.active_holding = next_holding;
            cmds.push(RenderCommand::SetPhase {
                scope_id: ev.scope_id,
                phase: self.pulse.phase.as_u8(),
                effective_bpm: (self.pulse.effective_bpm() * 10.0).round() / 10.0,
            });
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
        cmds.push(RenderCommand::EmitHaptic { cue: haptic });
    }
}
