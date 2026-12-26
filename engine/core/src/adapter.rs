//! Fluid Adaptation Engine (`FluidAdapter`, ADR-005 & Spec 04).
//!
//! Translates abstract `SymbolicGesture` into concrete `RenderCommand::PlayGesture`
//! adapted fluidly to any loaded `SoundpackManifest` while enforcing hard comfort clamps.

use crate::harmony::SymbolicGesture;
use orchestra_protocol::{RenderCommand, SoundpackManifest, SustainClass};

/// Adapts a `SymbolicGesture` to the physical capabilities of `pack`.
pub fn adapt_gesture(
    gesture: &SymbolicGesture,
    pack: &SoundpackManifest,
    seq_id: u64,
) -> RenderCommand {
    let slot = pack.voices.get(gesture.voice_slot);

    // Controlled proportional loudness: +0.0 .. +3.8 dB hard cap (never startling)
    let scaled_mag = (gesture.magnitude * gesture.weight_bias.clamp(0.5, 1.5)).clamp(0.0, 1.0);
    let mut gain_db = (scaled_mag * 3.8).clamp(-12.0, 3.8);

    // Common-tone legato softening for sustaining soundpacks
    let mut attack_ms = slot.attack_ms.max(15.0);
    if gesture.tied_count > 0 && pack.sustain_class != SustainClass::PluckedDecay {
        attack_ms = (attack_ms * 1.25).min(700.0);
        gain_db -= 0.8;
    }

    // Fluid Adaptation by SustainClass (Spec 04)
    let mut stagger_ms = pack.strum_stagger_ms;
    let mut wet_send = pack.hall.fg_wet_send;
    let release_sec = (slot.release_sec + scaled_mag * 0.6).min(4.0);

    match pack.sustain_class {
        SustainClass::PluckedDecay => {
            // Non-sustaining packs (Harp/Marimba) roll golden-ratio arpeggio + boost hall tail!
            if gesture.freqs_hz.len() >= 4 {
                stagger_ms = (stagger_ms * 1.18).min(120.0);
            }
            wet_send = (wet_send + 0.16).min(0.85);
        }
        SustainClass::BowedSustain | SustainClass::SynthPad => {
            if gesture.is_distress {
                // Step forward onto Soloist Podium (drier clarity)
                wet_send = (wet_send * 0.78).max(0.22);
            }
        }
    }

    let rr_count = slot.round_robin_count.max(1);
    let round_robin_idx = (seq_id as u32) % rr_count;

    RenderCommand::PlayGesture {
        voice_slot: gesture.voice_slot,
        freqs_hz: gesture.freqs_hz.clone(),
        gain_db: (gain_db * 100.0).round() / 100.0,
        attack_ms: (attack_ms * 10.0).round() / 10.0,
        release_sec: (release_sec * 100.0).round() / 100.0,
        stagger_ms: (stagger_ms * 10.0).round() / 10.0,
        pan: gesture.pan.clamp(-1.0, 1.0),
        wet_send: (wet_send * 100.0).round() / 100.0,
        round_robin_idx,
    }
}
