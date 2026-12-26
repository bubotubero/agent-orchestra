//! Canonical, harness-agnostic protocol types mirroring `protocol/schemas/*.schema.json`.
//!
//! This crate is the ONLY legal contract connecting `integrations/` (AI harnesses)
//! and `engine/` (pure sound & composition engine).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Protocol validation errors.
#[derive(Debug, Clone, PartialEq)]
pub enum ProtocolError {
    InvalidWeightBias { signal: String, value: f32 },
    InvalidPriorityRank { signal: String, value: u8 },
    InvalidWindowMs(u32),
    InvalidAttackMs { voice: String, value: f32 },
    InvalidMistSettings { mist_wet_send: f32, mist_lpf_hz: f32 },
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWeightBias { signal, value } => {
                write!(f, "custom signal '{signal}' weight_bias {value} outside [0.5, 1.5]")
            }
            Self::InvalidPriorityRank { signal, value } => {
                write!(f, "custom signal '{signal}' priority_rank {value} outside [1, 5]")
            }
            Self::InvalidWindowMs(w) => write!(f, "window_ms {w} outside [150, 3000]"),
            Self::InvalidAttackMs { voice, value } => {
                write!(f, "voice '{voice}' attack_ms {value} < 15.0 ms anti-click floor")
            }
            Self::InvalidMistSettings {
                mist_wet_send,
                mist_lpf_hz,
            } => write!(
                f,
                "invalid distant mist settings: wet_send={mist_wet_send} (must be >=0.80), lpf_hz={mist_lpf_hz} (must be <=900)"
            ),
        }
    }
}

impl std::error::Error for ProtocolError {}

// ============================================================================
// 1. OrchestraSignal (protocol/schemas/orchestra-signal.schema.json)
// ============================================================================

/// Listening scope summarized by the Living Heartbeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Single,
    Swarm,
    MultiSwarm,
}

impl Scope {
    /// Spec 01 default accumulation window `W` in milliseconds.
    pub const fn default_window_ms(self) -> u32 {
        match self {
            Self::Single => 600,
            Self::Swarm => 1100,
            Self::MultiSwarm => 1800,
        }
    }

    /// Spec 01 default Heartbeat biological body resonance in Hz.
    pub const fn default_heartbeat_hz(self) -> f32 {
        match self {
            Self::Single => 72.0,
            Self::Swarm => 60.0,
            Self::MultiSwarm => 48.0,
        }
    }
}

/// Two-tier acoustic salience classification (ADR-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Salience {
    ForegroundKey,
    DistantMist,
}

/// Canonical semantic signal taxonomy + custom registered harness aliases.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SignalType {
    Startup,
    AgentCompleted,
    AgentKilled,
    EscalateHuman,
    Blocked,
    AttentionResolved,
    BudgetCritical,
    RoutineMist,
    Custom(String),
}

impl SignalType {
    /// Default salience priority rank (`1` = highest, `5` = lowest).
    pub fn default_priority_rank(&self) -> u8 {
        match self {
            Self::AgentKilled | Self::EscalateHuman => 1,
            Self::BudgetCritical => 2,
            Self::Blocked | Self::AttentionResolved => 3,
            Self::AgentCompleted => 4,
            Self::Startup => 5,
            Self::RoutineMist => 6,
            Self::Custom(_) => 4,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Startup => "startup",
            Self::AgentCompleted => "agent_completed",
            Self::AgentKilled => "agent_killed",
            Self::EscalateHuman => "escalate_human",
            Self::Blocked => "blocked",
            Self::AttentionResolved => "attention_resolved",
            Self::BudgetCritical => "budget_critical",
            Self::RoutineMist => "routine_mist",
            Self::Custom(s) => s.as_str(),
        }
    }
}

impl Serialize for SignalType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for SignalType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Ok(match s.as_str() {
            "startup" => Self::Startup,
            "agent_completed" => Self::AgentCompleted,
            "agent_killed" => Self::AgentKilled,
            "escalate_human" => Self::EscalateHuman,
            "blocked" => Self::Blocked,
            "attention_resolved" => Self::AttentionResolved,
            "budget_critical" => Self::BudgetCritical,
            "routine_mist" => Self::RoutineMist,
            _ => Self::Custom(s),
        })
    }
}

fn default_count() -> u32 {
    1
}

/// Canonical signal emitted by `integrations/` and ingested by `engine/`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrchestraSignal {
    pub schema_version: String,
    pub t_ms: u64,
    pub scope: Scope,
    pub scope_id: String,
    pub source_id: String,
    pub salience: Salience,
    pub signal_type: SignalType,
    #[serde(default = "default_count")]
    pub count: u32,
    #[serde(default)]
    pub pan_hint: f32,
    #[serde(default)]
    pub scope_idle: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

// ============================================================================
// 2. Lifecycle Phase (Spec 01)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum LifecyclePhase {
    Dormant = 0,
    Starting = 1,
    Flow = 2,
    Milestone = 3,
    Blocked = 4,
    Distress = 5,
    Completed = 6,
}

impl LifecyclePhase {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

// ============================================================================
// 3. SoundpackManifest (protocol/schemas/soundpack-manifest.schema.json)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SustainClass {
    BowedSustain,
    PluckedDecay,
    SynthPad,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeartbeatProfile {
    pub style: String,
    pub single_hz: f32,
    pub swarm_hz: f32,
    pub multi_swarm_hz: f32,
    pub wood_overtone_ratio: f32,
    pub lpf_hz: f32,
}

impl HeartbeatProfile {
    pub fn body_hz_for_scope(&self, scope: Scope) -> f32 {
        match scope {
            Scope::Single => self.single_hz,
            Scope::Swarm => self.swarm_hz,
            Scope::MultiSwarm => self.multi_swarm_hz,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HallProfile {
    pub decay_sec: f32,
    pub warmth_lpf_hz: f32,
    pub fg_wet_send: f32,
    pub mist_wet_send: f32,
    pub mist_lpf_hz: f32,
}

fn default_rr() -> u32 {
    2
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceSlot {
    pub model: String,
    pub attack_ms: f32,
    pub release_sec: f32,
    pub stage_depth: f32,
    pub formant_hz: f32,
    #[serde(default = "default_rr")]
    pub round_robin_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceSlotKind {
    Startup,
    Milestone,
    Gravity,
    Blocked,
    Mist,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceMap {
    pub startup: VoiceSlot,
    pub milestone: VoiceSlot,
    pub gravity: VoiceSlot,
    pub blocked: VoiceSlot,
    pub mist: VoiceSlot,
}

impl VoiceMap {
    pub fn get(&self, kind: VoiceSlotKind) -> &VoiceSlot {
        match kind {
            VoiceSlotKind::Startup => &self.startup,
            VoiceSlotKind::Milestone => &self.milestone,
            VoiceSlotKind::Gravity => &self.gravity,
            VoiceSlotKind::Blocked => &self.blocked,
            VoiceSlotKind::Mist => &self.mist,
        }
    }
}

fn default_strum_ms() -> f32 {
    36.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundpackManifest {
    pub id: String,
    pub name: String,
    pub sustain_class: SustainClass,
    pub base_centroid_hz: f32,
    #[serde(default = "default_strum_ms")]
    pub strum_stagger_ms: f32,
    pub heartbeat: HeartbeatProfile,
    pub hall: HallProfile,
    pub voices: VoiceMap,
}

impl SoundpackManifest {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.hall.mist_wet_send < 0.80 || self.hall.mist_lpf_hz > 900.0 {
            return Err(ProtocolError::InvalidMistSettings {
                mist_wet_send: self.hall.mist_wet_send,
                mist_lpf_hz: self.hall.mist_lpf_hz,
            });
        }
        for (name, slot) in [
            ("startup", &self.voices.startup),
            ("milestone", &self.voices.milestone),
            ("gravity", &self.voices.gravity),
            ("blocked", &self.voices.blocked),
            ("mist", &self.voices.mist),
        ] {
            if slot.attack_ms < 15.0 {
                return Err(ProtocolError::InvalidAttackMs {
                    voice: name.to_string(),
                    value: slot.attack_ms,
                });
            }
        }
        Ok(())
    }
}

// ============================================================================
// 4. HarnessManifest & Bounded Musical Intents (harness-manifest.schema.json)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceType {
    CliAudioOnly,
    IdeSidePanel,
    DesktopApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Luminous,
    Warm,
    Suspended,
    Gravity,
    Urgent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contour {
    Ascending,
    Resolving,
    Floating,
    Descending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimbreHint {
    SoloPluck,
    WarmSwell,
    LowHorn,
    Bell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BasePhase {
    Starting,
    Flow,
    Milestone,
    Blocked,
    Distress,
    Completed,
}

impl BasePhase {
    pub const fn to_lifecycle_phase(self) -> LifecyclePhase {
        match self {
            Self::Starting => LifecyclePhase::Starting,
            Self::Flow => LifecyclePhase::Flow,
            Self::Milestone => LifecyclePhase::Milestone,
            Self::Blocked => LifecyclePhase::Blocked,
            Self::Distress => LifecyclePhase::Distress,
            Self::Completed => LifecyclePhase::Completed,
        }
    }
}

fn default_weight_bias() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomSignalIntent {
    pub salience: Salience,
    pub base_phase: BasePhase,
    pub mood: Mood,
    pub contour: Contour,
    pub timbre_hint: TimbreHint,
    #[serde(default = "default_weight_bias")]
    pub weight_bias: f32,
    pub priority_rank: u8,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarnessManifest {
    pub harness_id: String,
    pub display_name: String,
    pub surface_type: SurfaceType,
    pub default_scope: Scope,
    #[serde(default)]
    pub default_window_ms: Option<u32>,
    #[serde(default)]
    pub custom_signals: BTreeMap<String, CustomSignalIntent>,
}

impl HarnessManifest {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if let Some(w) = self.default_window_ms
            && !(150..=3000).contains(&w)
        {
            return Err(ProtocolError::InvalidWindowMs(w));
        }
        for (name, intent) in &self.custom_signals {
            if !(0.5..=1.5).contains(&intent.weight_bias) {
                return Err(ProtocolError::InvalidWeightBias {
                    signal: name.clone(),
                    value: intent.weight_bias,
                });
            }
            if !(1..=5).contains(&intent.priority_rank) {
                return Err(ProtocolError::InvalidPriorityRank {
                    signal: name.clone(),
                    value: intent.priority_rank,
                });
            }
        }
        Ok(())
    }
}

// ============================================================================
// 5. RenderCommand (protocol/schemas/render-command.schema.json)
// ============================================================================

/// Active scale regime derived from concurrent agent count `n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    Solo,
    #[default]
    Chamber,
    MultiTeam,
}

impl ScaleMode {
    pub const fn from_agent_count(n: u32) -> Self {
        if n <= 1 {
            Self::Solo
        } else if n <= 8 {
            Self::Chamber
        } else {
            Self::MultiTeam
        }
    }

    pub const fn default_window_ms(self) -> u32 {
        match self {
            Self::Solo => 200,
            Self::Chamber => 500,
            Self::MultiTeam => 1000,
        }
    }

    pub const fn max_foreground_per_beat(self) -> usize {
        match self {
            Self::Solo => 2,
            Self::Chamber => 2,
            Self::MultiTeam => 3,
        }
    }
}

/// Synchronized haptic cue dispatched alongside downbeats and foreground state transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HapticCue {
    SoftThud,
    TactileFootprint,
    TactileDoubleFootprint,
    SharpTap,
    StrongDoubleThud,
}

/// Active continuous holding-state clue (4th-beat harmonic hint).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldingKind {
    #[default]
    None,
    Blocked,
    Escalation,
}

/// Pure deterministic commands emitted by `EngineCore::tick()` and executed by any `AudioBackend`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd")]
pub enum RenderCommand {
    PlayHeartbeat {
        body_hz: f32,
        dub_gap_ms: f32,
        intensity: f32,
    },
    PlayGesture {
        voice_slot: VoiceSlotKind,
        freqs_hz: Vec<f32>,
        gain_db: f32,
        attack_ms: f32,
        release_sec: f32,
        stagger_ms: f32,
        pan: f32,
        wet_send: f32,
        round_robin_idx: u32,
    },
    PlayMist {
        freq_hz: f32,
        pan: f32,
    },
    SetMistDucking {
        duck_db: f32,
        ramp_ms: f32,
    },
    UpdateSwarmBed {
        active: bool,
        freqs_hz: Vec<f32>,
        filter_hz: f32,
        gain: f32,
        ramp_ms: f32,
    },
    PlayHoldingTint {
        kind: HoldingKind,
        freqs_hz: Vec<f32>,
        gain_db: f32,
        lpf_hz: f32,
        double_tick: bool,
        holding_count: usize,
        beat_index: u64,
    },
    EmitHaptic {
        cue: HapticCue,
    },
    SetPhase {
        scope_id: String,
        phase: u8,
        effective_bpm: f32,
    },
}
