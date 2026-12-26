//! Functional Harmony, Bounded Musical Intent Resolver & Common-Tone Tie Solver (Spec 03 & Spec 06).

use orchestra_protocol::{
    Contour, CustomSignalIntent, Mood, SignalType, TimbreHint, VoiceSlotKind,
};

/// Abstract symbolic musical gesture before Soundpack-specific `FluidAdapter` resolution.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolicGesture {
    pub voice_slot: VoiceSlotKind,
    pub freqs_hz: Vec<f32>,
    pub tied_count: usize,
    pub magnitude: f32,
    pub weight_bias: f32,
    pub pan: f32,
    pub is_distress: bool,
}

/// Transposes frequencies by `semitones` relative to default C Major (`root_midi = 60`).
pub fn transpose_hz(freqs: &[f32], root_midi: i32) -> Vec<f32> {
    let shift = root_midi - 60;
    if shift == 0 {
        return freqs.to_vec();
    }
    let ratio = 2.0f32.powf(shift as f32 / 12.0);
    freqs.iter().map(|&f| (f * ratio * 100.0).round() / 100.0).collect()
}

/// Permanent 3-voice Open-5th/9th Swarm Bed (`C3, G3, D4` — MIDI 48, 55, 62).
pub const BED_VOICES_HZ: [f32; 3] = [130.81, 196.00, 293.66];
/// 4th-beat holding suspension (`F4` — MIDI 65) creating gentle `sus4` tension over C bed.
pub const HOLD_HINT_F4_HZ: f32 = 349.23;
/// Gentle upper fifth (`C5` — MIDI 72) added when multiple agents are simultaneously holding.
pub const HOLD_MULTI_C5_HZ: f32 = 523.25;
/// Half-step voice-leading resolution (`F4 -> E4`, MIDI 64) when all human gates clear.
pub const RESOLVE_E4_HZ: f32 = 329.63;
/// Lush `Cadd9` completion cadence (`C3, G3, D4, E4, G4` — MIDI 48, 55, 62, 64, 67).
pub const COMPLETE_CADD9_HZ: [f32; 5] = [130.81, 196.00, 293.66, 329.63, 392.00];

/// Computes warm consonant voicings for built-in signals across `x = 1`, `2..=4`, `x >= 5` tiers.
pub fn resolve_builtin_voicing(
    signal_type: &SignalType,
    count: u32,
    root_midi: i32,
) -> (VoiceSlotKind, Vec<f32>) {
    let (slot, base): (VoiceSlotKind, &[f32]) = match signal_type {
        SignalType::Startup => {
            if count <= 1 {
                (VoiceSlotKind::Startup, &[130.81, 196.00, 293.66])
            } else if count <= 4 {
                (VoiceSlotKind::Startup, &[130.81, 196.00, 293.66, 329.63])
            } else {
                (VoiceSlotKind::Startup, &[130.81, 196.00, 293.66])
            }
        }
        SignalType::AgentCompleted => {
            if count <= 1 {
                (VoiceSlotKind::Milestone, &[261.63, 329.63, 392.00])
            } else if count <= 4 {
                (VoiceSlotKind::Milestone, &[261.63, 329.63, 392.00, 493.88])
            } else {
                (VoiceSlotKind::Milestone, &COMPLETE_CADD9_HZ)
            }
        }
        SignalType::AgentKilled => {
            if count <= 1 {
                (VoiceSlotKind::Gravity, &[196.00, 369.99]) // G3 + F#4 brief tritone accent
            } else if count <= 4 {
                (VoiceSlotKind::Gravity, &[130.81, 196.00, 369.99])
            } else {
                (VoiceSlotKind::Gravity, &[130.81, 196.00, 293.66, 369.99, 466.16])
            }
        }
        SignalType::EscalateHuman => {
            if count <= 1 {
                (VoiceSlotKind::Gravity, &[196.00, 739.99]) // G3 + upper-register F#5
            } else {
                (VoiceSlotKind::Gravity, &[130.81, 196.00, 739.99])
            }
        }
        SignalType::Blocked => (VoiceSlotKind::Blocked, &[196.00, 261.63, HOLD_HINT_F4_HZ]),
        SignalType::AttentionResolved => (VoiceSlotKind::Milestone, &[RESOLVE_E4_HZ, 392.00]),
        SignalType::BudgetCritical => (VoiceSlotKind::Gravity, &[110.00, 164.81, 246.94, 261.63]),
        SignalType::RoutineMist | SignalType::Custom(_) => {
            (VoiceSlotKind::Mist, &[130.81, 196.00, 261.63])
        }
    };
    (slot, transpose_hz(base, root_midi))
}

/// Resolves a harness-registered Bounded Musical Intent safely into consonant project-key pitches.
pub fn resolve_custom_intent(
    intent: &CustomSignalIntent,
    root_midi: i32,
) -> (VoiceSlotKind, Vec<f32>) {
    let slot = match intent.timbre_hint {
        TimbreHint::SoloPluck | TimbreHint::Bell => VoiceSlotKind::Milestone,
        TimbreHint::WarmSwell => VoiceSlotKind::Startup,
        TimbreHint::LowHorn => VoiceSlotKind::Gravity,
    };
    let mut base: Vec<f32> = match intent.mood {
        Mood::Luminous => vec![261.63, 329.63, 392.00, 493.88], // Cmaj7
        Mood::Warm => vec![130.81, 196.00, 293.66, 329.63],     // Cadd9
        Mood::Suspended => vec![196.00, 261.63, 293.66, 392.00], // Gsus4
        Mood::Gravity => vec![130.81, 155.56, 196.00, 293.66],  // Cm(add9)
        Mood::Urgent => vec![65.41, 130.81, 146.83, 155.56, 196.00],
    };
    if intent.contour == Contour::Descending {
        base.reverse();
    }
    (slot, transpose_hz(&base, root_midi))
}

/// Counts shared pivot tones within ~14 cents (`|f - f_prev|/f < 0.008`) for legato tie smoothing.
pub fn count_common_tone_ties(prev_freqs: &[f32], next_freqs: &[f32]) -> usize {
    next_freqs
        .iter()
        .filter(|&&f| prev_freqs.iter().any(|&pf| (pf - f).abs() / f.max(1.0) < 0.008))
        .count()
}

/// Deterministic mist pitch selection across open `Cmaj9` degrees.
pub fn mist_pitch_for_seq(seq_id: u64, root_midi: i32) -> f32 {
    const MIST_POOL: [f32; 5] = [130.81, 196.00, 261.63, 293.66, 329.63];
    let f = MIST_POOL[(seq_id as usize) % MIST_POOL.len()];
    transpose_hz(&[f], root_midi)[0]
}
