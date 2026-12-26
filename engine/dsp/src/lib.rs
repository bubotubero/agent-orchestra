//! 48 kHz Stereo Physical-Modeling DSP Renderer & 3-Layer Mixer (`orchestra-dsp`).
//!
//! Implements `orchestra_core::AudioBackend` with:
//! - Layer 1 (`hbBus`): Organic scope-deepened Living Heartbeat
//! - Layer 2 (`fgBus`): Proportional Foreground Key-Event Cues
//! - Layer 3 (`mistBus`): Distant Reverberant Mist (`820 Hz` LPF, `86%` wet, `-32 dB`)

pub mod biquad;
pub mod reverb;
pub mod synth;

use crate::biquad::{Biquad, FilterKind};
use crate::reverb::ConcertHallReverb;
use crate::synth::{render_heartbeat, render_voice_note};
use orchestra_core::AudioBackend;
use orchestra_protocol::{RenderCommand, SoundpackManifest};
use std::f32::consts::FRAC_PI_4;

pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;

#[derive(Debug, Clone, Copy)]
pub struct LayerMixerLevels {
    pub heartbeat_gain: f32,
    pub foreground_gain: f32,
    /// `1.0` corresponds to the calibrated `-32 dB` distant ambient wash; `0.0` disables Mist.
    pub mist_gain: f32,
}

impl Default for LayerMixerLevels {
    fn default() -> Self {
        Self {
            heartbeat_gain: 1.0,
            foreground_gain: 1.0,
            mist_gain: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BusKind {
    Heartbeat,
    Foreground,
    Mist,
}

#[derive(Debug, Clone)]
struct ActiveVoice {
    bus: BusKind,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    cursor: usize,
    delay_samples: usize,
    pan_l: f32,
    pan_r: f32,
    gain: f32,
    wet_send: f32,
}

/// Real-time 3-layer stereo DSP renderer implementing `orchestra_core::AudioBackend`.
pub struct DspRenderer {
    sample_rate: f32,
    pub soundpack: SoundpackManifest,
    pub levels: LayerMixerLevels,
    voices: Vec<ActiveVoice>,
    hall: ConcertHallReverb,
    mist_lpf_l: Biquad,
    mist_lpf_r: Biquad,
    master_lpf_l: Biquad,
    master_lpf_r: Biquad,
    mist_duck_cur: f32,
    mist_duck_target: f32,
    mist_duck_step: f32,
}

impl DspRenderer {
    pub fn new(soundpack: SoundpackManifest, sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        let mist_hz = soundpack.hall.mist_lpf_hz.min(900.0);
        let warmth_hz = soundpack.hall.warmth_lpf_hz;
        Self {
            sample_rate: sr,
            hall: ConcertHallReverb::new(sr, warmth_hz),
            mist_lpf_l: Biquad::new(FilterKind::Lowpass, mist_hz, 0.55, 0.0, sr),
            mist_lpf_r: Biquad::new(FilterKind::Lowpass, mist_hz, 0.55, 0.0, sr),
            master_lpf_l: Biquad::new(FilterKind::Lowpass, warmth_hz, 0.55, 0.0, sr),
            master_lpf_r: Biquad::new(FilterKind::Lowpass, warmth_hz, 0.55, 0.0, sr),
            soundpack,
            levels: LayerMixerLevels::default(),
            voices: Vec::with_capacity(64),
            mist_duck_cur: 1.0,
            mist_duck_target: 1.0,
            mist_duck_step: 0.0,
        }
    }

    pub fn set_soundpack(&mut self, pack: SoundpackManifest) {
        let sr = self.sample_rate;
        self.mist_lpf_l.set_params(
            FilterKind::Lowpass,
            pack.hall.mist_lpf_hz.min(900.0),
            0.55,
            0.0,
            sr,
        );
        self.mist_lpf_r.set_params(
            FilterKind::Lowpass,
            pack.hall.mist_lpf_hz.min(900.0),
            0.55,
            0.0,
            sr,
        );
        self.master_lpf_l
            .set_params(FilterKind::Lowpass, pack.hall.warmth_lpf_hz, 0.55, 0.0, sr);
        self.master_lpf_r
            .set_params(FilterKind::Lowpass, pack.hall.warmth_lpf_hz, 0.55, 0.0, sr);
        self.soundpack = pack;
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    /// Renders `frames` interleaved stereo `[L, R, L, R, ...]` samples into `out`.
    pub fn render_interleaved(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        let mist_wet = self.soundpack.hall.mist_wet_send.clamp(0.80, 0.95);
        let mist_dry = 1.0 - mist_wet;

        for f in 0..frames {
            // Smooth linear ramp for Mist ducking (-8 dB attack / 650 ms release)
            if (self.mist_duck_cur - self.mist_duck_target).abs() > 1e-5 {
                self.mist_duck_cur += self.mist_duck_step;
                if (self.mist_duck_step < 0.0 && self.mist_duck_cur < self.mist_duck_target)
                    || (self.mist_duck_step > 0.0 && self.mist_duck_cur > self.mist_duck_target)
                {
                    self.mist_duck_cur = self.mist_duck_target;
                }
            }

            let mut dry_l = 0.0f32;
            let mut dry_r = 0.0f32;
            let mut mist_raw_l = 0.0f32;
            let mut mist_raw_r = 0.0f32;
            let mut rev_in_l = 0.0f32;
            let mut rev_in_r = 0.0f32;

            for v in &mut self.voices {
                if v.delay_samples > 0 {
                    v.delay_samples -= 1;
                    continue;
                }
                if v.cursor >= v.buf_l.len() {
                    continue;
                }
                let s_l = v.buf_l[v.cursor] * v.pan_l * v.gain;
                let s_r = v.buf_r[v.cursor] * v.pan_r * v.gain;
                v.cursor += 1;

                match v.bus {
                    BusKind::Heartbeat => {
                        let g = self.levels.heartbeat_gain;
                        dry_l += s_l * g;
                        dry_r += s_r * g;
                        rev_in_l += s_l * g * v.wet_send;
                        rev_in_r += s_r * g * v.wet_send;
                    }
                    BusKind::Foreground => {
                        let g = self.levels.foreground_gain;
                        let dry_mul = (1.0 - v.wet_send * 0.45) * g;
                        dry_l += s_l * dry_mul;
                        dry_r += s_r * dry_mul;
                        rev_in_l += s_l * g * v.wet_send;
                        rev_in_r += s_r * g * v.wet_send;
                    }
                    BusKind::Mist => {
                        mist_raw_l += s_l;
                        mist_raw_r += s_r;
                    }
                }
            }

            // Layer 3 Distant Mist Bus: 820 Hz silk LPF -> calibrated -32 dB -> auto-duck -> 86% hall wet
            let m_scale = self.levels.mist_gain * 0.08 * self.mist_duck_cur;
            let m_l = self.mist_lpf_l.process(mist_raw_l) * m_scale;
            let m_r = self.mist_lpf_r.process(mist_raw_r) * m_scale;
            dry_l += m_l * mist_dry;
            dry_r += m_r * mist_dry;
            rev_in_l += m_l * mist_wet;
            rev_in_r += m_r * mist_wet;

            let (wet_l, wet_r) = self.hall.process_stereo(rev_in_l, rev_in_r);
            let final_l = self.master_lpf_l.process(dry_l + wet_l);
            let final_r = self.master_lpf_r.process(dry_r + wet_r);

            // Soft analog tanh ceiling prevents clipping while preserving chamber dynamics
            out[f * 2] = (final_l * 0.94).tanh();
            out[f * 2 + 1] = (final_r * 0.94).tanh();
        }

        // Reap finished voices outside the sample loop
        self.voices.retain(|v| v.cursor < v.buf_l.len());
    }
}

impl AudioBackend for DspRenderer {
    fn execute(&mut self, cmd: RenderCommand) {
        match cmd {
            RenderCommand::PlayHeartbeat {
                body_hz,
                dub_gap_ms,
                intensity,
            } => {
                let (buf_l, buf_r) = render_heartbeat(
                    self.sample_rate,
                    &self.soundpack.heartbeat.style,
                    body_hz,
                    dub_gap_ms,
                    intensity,
                );
                self.voices.push(ActiveVoice {
                    bus: BusKind::Heartbeat,
                    buf_l,
                    buf_r,
                    cursor: 0,
                    delay_samples: 0,
                    pan_l: 0.707,
                    pan_r: 0.707,
                    gain: 1.0,
                    wet_send: 0.16,
                });
            }
            RenderCommand::PlayGesture {
                voice_slot,
                freqs_hz,
                gain_db,
                attack_ms,
                release_sec,
                stagger_ms,
                pan,
                wet_send,
                round_robin_idx,
            } => {
                let model = self.soundpack.voices.get(voice_slot).model.clone();
                let n = freqs_hz.len().max(1) as f32;
                let base_gain = 0.48 * 10.0f32.powf(gain_db / 20.0) / n.powf(0.45);
                let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
                let pan_l = angle.cos();
                let pan_r = angle.sin();

                for (idx, freq) in freqs_hz.into_iter().enumerate() {
                    let (buf_l, buf_r) = render_voice_note(
                        self.sample_rate,
                        &model,
                        freq,
                        attack_ms,
                        release_sec,
                        round_robin_idx + idx as u32,
                    );
                    let delay_samples = (((idx as f32 * stagger_ms) / 1000.0) * self.sample_rate)
                        .round() as usize;
                    self.voices.push(ActiveVoice {
                        bus: BusKind::Foreground,
                        buf_l,
                        buf_r,
                        cursor: 0,
                        delay_samples,
                        pan_l,
                        pan_r,
                        gain: base_gain,
                        wet_send,
                    });
                }
            }
            RenderCommand::PlayMist { freq_hz, pan } => {
                let mist_slot = &self.soundpack.voices.mist;
                let (buf_l, buf_r) = render_voice_note(
                    self.sample_rate,
                    &mist_slot.model,
                    freq_hz,
                    mist_slot.attack_ms.max(400.0),
                    mist_slot.release_sec,
                    0,
                );
                let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
                self.voices.push(ActiveVoice {
                    bus: BusKind::Mist,
                    buf_l,
                    buf_r,
                    cursor: 0,
                    delay_samples: 0,
                    pan_l: angle.cos(),
                    pan_r: angle.sin(),
                    gain: 0.70,
                    wet_send: self.soundpack.hall.mist_wet_send,
                });
            }
            RenderCommand::SetMistDucking { duck_db, ramp_ms } => {
                self.mist_duck_target = 10.0f32.powf(duck_db.clamp(-18.0, 0.0) / 20.0);
                let steps = ((ramp_ms.max(20.0) / 1000.0) * self.sample_rate).max(1.0);
                self.mist_duck_step = (self.mist_duck_target - self.mist_duck_cur) / steps;
            }
            RenderCommand::PlayHoldingTint {
                freqs_hz,
                gain_db,
                ..
            } => {
                let model = self.soundpack.voices.blocked.model.clone();
                let n = freqs_hz.len().max(1) as f32;
                let base_gain =
                    10.0f32.powf((gain_db + 12.0).clamp(-24.0, -6.0) / 20.0) / n.powf(0.45);
                for (idx, freq) in freqs_hz.into_iter().enumerate() {
                    let (buf_l, buf_r) = render_voice_note(
                        self.sample_rate,
                        &model,
                        freq,
                        65.0,
                        0.85,
                        idx as u32,
                    );
                    let delay_samples = ((idx as f32 * 0.028) * self.sample_rate).round() as usize;
                    self.voices.push(ActiveVoice {
                        bus: BusKind::Foreground,
                        buf_l,
                        buf_r,
                        cursor: 0,
                        delay_samples,
                        pan_l: 0.707,
                        pan_r: 0.707,
                        gain: base_gain,
                        wet_send: 0.45,
                    });
                }
            }
            RenderCommand::SetPhase { .. } => {}
        }
    }
}

/// Encodes interleaved stereo `f32` PCM (`[-1.0, 1.0]`) to a standard 16-bit WAV byte buffer.
pub fn encode_wav_16bit(interleaved: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (interleaved.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 4).to_le_bytes()); // byte rate
    out.extend_from_slice(&4u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in interleaved {
        let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}
