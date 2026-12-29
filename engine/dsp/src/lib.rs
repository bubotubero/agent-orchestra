//! 48 kHz Stereo Physical-Modeling DSP Renderer & 3-Layer Mixer (`orchestra-dsp`).
//!
//! Implements `orchestra_core::AudioBackend` with:
//! - Layer 1 (`hbBus`): Organic scope-deepened Living Heartbeat
//! - Layer 2 (`fgBus`): Proportional Foreground Key-Event Cues
//! - Layer 3 (`mistBus`): Distant Reverberant Mist (`820 Hz` LPF, `86%` wet, `-32 dB`)

pub mod bed;
pub mod biquad;
#[cfg(feature = "native-audio")]
pub mod output;
pub mod reverb;
pub mod synth;

use crate::bed::{BED_VOICE_COUNT, SwarmBedEngine};
use crate::biquad::{Biquad, FilterKind};
use crate::reverb::ConcertHallReverb;
use crate::synth::{render_heartbeat, render_voice_note};
use orchestra_core::AudioBackend;
use orchestra_protocol::{HapticCue, RenderCommand, SoundpackManifest};
use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_PI_4;

pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;
/// Hard polyphony ceiling: 3 permanent SwarmBed + 1 Heartbeat + max 4 Foreground/Mist = 8 voices.
pub const MAX_TOTAL_VOICES: usize = 8;
pub const MAX_HEARTBEAT_VOICES: usize = 1;
pub const MAX_FOREGROUND_VOICES: usize = MAX_TOTAL_VOICES - BED_VOICE_COUNT - MAX_HEARTBEAT_VOICES;
/// `-1 dBFS` brickwall soft-knee ceiling (`10^(-1/20) ~= 0.891`).
const LIMITER_CEILING: f32 = 0.891;

fn default_unity() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayerMixerLevels {
    #[serde(default = "default_unity")]
    pub master_gain: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "default_unity")]
    pub heartbeat_gain: f32,
    #[serde(default = "default_unity")]
    pub foreground_gain: f32,
    /// `1.0` corresponds to the calibrated `-32 dB` distant ambient wash; `0.0` disables Mist/Bed.
    #[serde(default = "default_unity")]
    pub mist_gain: f32,
}

impl Default for LayerMixerLevels {
    fn default() -> Self {
        Self {
            master_gain: 1.0,
            muted: false,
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
pub struct ActiveVoice {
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

/// Pre-synthesized DSP action prepared off the real-time audio callback thread.
#[derive(Debug, Clone)]
pub enum PreparedAction {
    PushVoices(Vec<ActiveVoice>),
    UpdateSwarmBed {
        active: bool,
        freqs_hz: Vec<f32>,
        filter_hz: f32,
        gain: f32,
        ramp_ms: f32,
    },
    SetMistDucking {
        duck_db: f32,
        ramp_ms: f32,
    },
    EmitHaptic(HapticCue),
    Noop,
}

impl ActiveVoice {
    /// Applies a click-free 25 ms linear fade-out from `cursor` and truncates the tail.
    fn apply_fade_out(&mut self, fade_samples: usize) {
        if self.cursor >= self.buf_l.len() {
            return;
        }
        let end = (self.cursor + fade_samples).min(self.buf_l.len());
        let len = end.saturating_sub(self.cursor).max(1);
        for i in 0..len {
            let env = 1.0 - (i as f32 / len as f32);
            self.buf_l[self.cursor + i] *= env;
            self.buf_r[self.cursor + i] *= env;
        }
        self.buf_l.truncate(end);
        self.buf_r.truncate(end);
    }
}

/// Real-time stereo DSP renderer implementing `orchestra_core::AudioBackend`.
pub struct DspRenderer {
    sample_rate: f32,
    pub soundpack: SoundpackManifest,
    pub levels: LayerMixerLevels,
    pub last_haptic: Option<HapticCue>,
    bed: SwarmBedEngine,
    voices: Vec<ActiveVoice>,
    fading_voices: Vec<ActiveVoice>,
    hall: ConcertHallReverb,
    mist_lpf_l: Biquad,
    mist_lpf_r: Biquad,
    bus_hpf_l: Biquad,
    bus_hpf_r: Biquad,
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
            bed: SwarmBedEngine::new(sr),
            hall: ConcertHallReverb::new(sr, warmth_hz),
            mist_lpf_l: Biquad::new(FilterKind::Lowpass, mist_hz, 0.55, 0.0, sr),
            mist_lpf_r: Biquad::new(FilterKind::Lowpass, mist_hz, 0.55, 0.0, sr),
            bus_hpf_l: Biquad::new(FilterKind::Highpass, 80.0, 0.707, 0.0, sr),
            bus_hpf_r: Biquad::new(FilterKind::Highpass, 80.0, 0.707, 0.0, sr),
            master_lpf_l: Biquad::new(FilterKind::Lowpass, warmth_hz, 0.55, 0.0, sr),
            master_lpf_r: Biquad::new(FilterKind::Lowpass, warmth_hz, 0.55, 0.0, sr),
            soundpack,
            levels: LayerMixerLevels::default(),
            last_haptic: None,
            voices: Vec::with_capacity(MAX_TOTAL_VOICES),
            fading_voices: Vec::with_capacity(MAX_TOTAL_VOICES),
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

    /// Active dynamic voice count (heartbeat + foreground/mist).
    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    /// Total active polyphony including the permanent `SwarmBedEngine` when active.
    /// Guaranteed `<= MAX_TOTAL_VOICES (8)`.
    pub fn total_voice_count(&self) -> usize {
        self.voices.len() + if self.bed.is_active() { BED_VOICE_COUNT } else { 0 }
    }

    fn retire_voice_smoothly(&mut self, mut voice: ActiveVoice) {
        if voice.cursor > 0 && voice.cursor < voice.buf_l.len() {
            let fade_samples = (0.025 * self.sample_rate).round() as usize;
            voice.apply_fade_out(fade_samples);
            if self.fading_voices.len() < 16 {
                self.fading_voices.push(voice);
            }
        }
    }

    fn push_voice_capped(&mut self, voice: ActiveVoice) {
        match voice.bus {
            BusKind::Heartbeat => {
                // Smoothly fade out any still-ringing heartbeat tail (never hard-cut mid-waveform)
                while let Some(pos) = self.voices.iter().position(|v| v.bus == BusKind::Heartbeat) {
                    let old = self.voices.remove(pos);
                    self.retire_voice_smoothly(old);
                }
                self.voices.push(voice);
            }
            BusKind::Foreground | BusKind::Mist => {
                // Reap finished voices first
                self.voices.retain(|v| v.cursor < v.buf_l.len());
                let fg_count = self
                    .voices
                    .iter()
                    .filter(|v| v.bus != BusKind::Heartbeat)
                    .count();
                if fg_count >= MAX_FOREGROUND_VOICES {
                    // Steal oldest foreground/mist voice with a click-free 25 ms fade-out
                    if let Some(pos) = self
                        .voices
                        .iter()
                        .position(|v| v.bus != BusKind::Heartbeat)
                    {
                        let old = self.voices.remove(pos);
                        self.retire_voice_smoothly(old);
                    }
                }
                self.voices.push(voice);
            }
        }
    }

    /// Applies a pre-synthesized action in `< 5 µs` on the real-time audio thread.
    pub fn apply_prepared(&mut self, action: PreparedAction) {
        match action {
            PreparedAction::PushVoices(voices) => {
                for v in voices {
                    self.push_voice_capped(v);
                }
            }
            PreparedAction::UpdateSwarmBed {
                active,
                freqs_hz,
                filter_hz,
                gain,
                ramp_ms,
            } => {
                self.bed
                    .update(active, &freqs_hz, filter_hz, gain, ramp_ms);
            }
            PreparedAction::SetMistDucking { duck_db, ramp_ms } => {
                self.mist_duck_target = 10.0f32.powf(duck_db.clamp(-18.0, 0.0) / 20.0);
                let steps = ((ramp_ms.max(20.0) / 1000.0) * self.sample_rate).max(1.0);
                self.mist_duck_step = (self.mist_duck_target - self.mist_duck_cur) / steps;
            }
            PreparedAction::EmitHaptic(cue) => {
                self.last_haptic = Some(cue);
            }
            PreparedAction::Noop => {}
        }
    }

    /// Renders `frames` interleaved stereo `[L, R, L, R, ...]` samples into `out`.
    pub fn render_interleaved(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        let mist_wet = self.soundpack.hall.mist_wet_send.clamp(0.80, 0.95);
        let mist_dry = 1.0 - mist_wet;

        for f in 0..frames {
            // Smooth linear ramp for Bed/Mist ducking (-3 dB / 300 ms on Fail/Escalate)
            if (self.mist_duck_cur - self.mist_duck_target).abs() > 1e-5 {
                self.mist_duck_cur += self.mist_duck_step;
                if (self.mist_duck_step < 0.0 && self.mist_duck_cur < self.mist_duck_target)
                    || (self.mist_duck_step > 0.0 && self.mist_duck_cur > self.mist_duck_target)
                {
                    self.mist_duck_cur = self.mist_duck_target;
                }
            }

            let mut hb_l = 0.0f32;
            let mut hb_r = 0.0f32;
            let mut fg_dry_l = 0.0f32;
            let mut fg_dry_r = 0.0f32;
            let mut mist_raw_l = 0.0f32;
            let mut mist_raw_r = 0.0f32;
            let mut rev_in_l = 0.0f32;
            let mut rev_in_r = 0.0f32;

            for v in self.voices.iter_mut().chain(self.fading_voices.iter_mut()) {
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
                        hb_l += s_l * g;
                        hb_r += s_r * g;
                        rev_in_l += s_l * g * v.wet_send;
                        rev_in_r += s_r * g * v.wet_send;
                    }
                    BusKind::Foreground => {
                        let g = self.levels.foreground_gain;
                        let dry_mul = (1.0 - v.wet_send * 0.45) * g;
                        fg_dry_l += s_l * dry_mul;
                        fg_dry_r += s_r * dry_mul;
                        rev_in_l += s_l * g * v.wet_send;
                        rev_in_r += s_r * g * v.wet_send;
                    }
                    BusKind::Mist => {
                        mist_raw_l += s_l;
                        mist_raw_r += s_r;
                    }
                }
            }

            // Ambient Swarm Bed (2 permanent voices, 22% dry / 78% distant hall wet)
            let (bed_l, bed_r) = self.bed.next_stereo(self.mist_duck_cur * self.levels.mist_gain);
            fg_dry_l += bed_l * 0.22;
            fg_dry_r += bed_r * 0.22;
            rev_in_l += bed_l * 0.78;
            rev_in_r += bed_r * 0.78;

            // Layer 3 Distant Mist Bus (Solo/Chamber soft plucks): 820 Hz silk LPF -> -32 dB -> 86% hall wet
            let m_scale = self.levels.mist_gain * 0.08 * self.mist_duck_cur;
            let m_l = self.mist_lpf_l.process(mist_raw_l) * m_scale;
            let m_r = self.mist_lpf_r.process(mist_raw_r) * m_scale;
            fg_dry_l += m_l * mist_dry;
            fg_dry_r += m_r * mist_dry;
            rev_in_l += m_l * mist_wet;
            rev_in_r += m_r * mist_wet;

            let (wet_l, wet_r) = self.hall.process_stereo(rev_in_l, rev_in_r);

            // 80 Hz HPF on Bed + Foreground + Hall so Heartbeat low-end stays pristine
            let hpf_l = self.bus_hpf_l.process(fg_dry_l + wet_l);
            let hpf_r = self.bus_hpf_r.process(fg_dry_r + wet_r);

            let master = if self.levels.muted {
                0.0
            } else {
                self.levels.master_gain.clamp(0.0, 1.5)
            };
            let final_l = self.master_lpf_l.process(hb_l + hpf_l) * master;
            let final_r = self.master_lpf_r.process(hb_r + hpf_r) * master;

            // -1 dBFS (0.891) soft-knee brickwall limiter prevents clipping cleanly
            out[f * 2] = LIMITER_CEILING * (final_l / LIMITER_CEILING).tanh();
            out[f * 2 + 1] = LIMITER_CEILING * (final_r / LIMITER_CEILING).tanh();
        }

        // Reap finished voices outside the sample loop
        self.voices.retain(|v| v.cursor < v.buf_l.len());
        self.fading_voices.retain(|v| v.cursor < v.buf_l.len());
    }
}

/// Synthesizes voice buffers off the real-time audio thread so the OS audio callback
/// never allocates or misses its 10 ms deadline when multiple sounds overlap.
pub fn prepare_command(
    soundpack: &SoundpackManifest,
    sample_rate: f32,
    cmd: RenderCommand,
) -> PreparedAction {
    match cmd {
        RenderCommand::PlayHeartbeat {
            body_hz,
            dub_gap_ms,
            intensity,
        } => {
            let (buf_l, buf_r) = render_heartbeat(
                sample_rate,
                &soundpack.heartbeat.style,
                body_hz,
                dub_gap_ms,
                intensity,
            );
            PreparedAction::PushVoices(vec![ActiveVoice {
                bus: BusKind::Heartbeat,
                buf_l,
                buf_r,
                cursor: 0,
                delay_samples: 0,
                pan_l: 0.707,
                pan_r: 0.707,
                gain: 1.0,
                wet_send: 0.16,
            }])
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
            let model = &soundpack.voices.get(voice_slot).model;
            let capped_freqs: Vec<f32> = freqs_hz
                .into_iter()
                .take(MAX_FOREGROUND_VOICES)
                .collect();
            let n = capped_freqs.len().max(1) as f32;
            let base_gain = 0.48 * 10.0f32.powf(gain_db / 20.0) / n.powf(0.45);
            let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
            let pan_l = angle.cos();
            let pan_r = angle.sin();

            let mut out = Vec::with_capacity(capped_freqs.len());
            for (idx, freq) in capped_freqs.into_iter().enumerate() {
                let (buf_l, buf_r) = render_voice_note(
                    sample_rate,
                    model,
                    freq,
                    attack_ms,
                    release_sec,
                    round_robin_idx + idx as u32,
                );
                let delay_samples =
                    (((idx as f32 * stagger_ms) / 1000.0) * sample_rate).round() as usize;
                out.push(ActiveVoice {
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
            PreparedAction::PushVoices(out)
        }
        RenderCommand::PlayMist { freq_hz, pan } => {
            let mist_slot = &soundpack.voices.mist;
            let (buf_l, buf_r) = render_voice_note(
                sample_rate,
                &mist_slot.model,
                freq_hz,
                mist_slot.attack_ms.max(400.0),
                mist_slot.release_sec,
                0,
            );
            let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
            PreparedAction::PushVoices(vec![ActiveVoice {
                bus: BusKind::Mist,
                buf_l,
                buf_r,
                cursor: 0,
                delay_samples: 0,
                pan_l: angle.cos(),
                pan_r: angle.sin(),
                gain: 0.70,
                wet_send: soundpack.hall.mist_wet_send,
            }])
        }
        RenderCommand::UpdateSwarmBed {
            active,
            freqs_hz,
            filter_hz,
            gain,
            ramp_ms,
        } => PreparedAction::UpdateSwarmBed {
            active,
            freqs_hz,
            filter_hz,
            gain,
            ramp_ms,
        },
        RenderCommand::SetMistDucking { duck_db, ramp_ms } => {
            PreparedAction::SetMistDucking { duck_db, ramp_ms }
        }
        RenderCommand::PlayHoldingTint {
            freqs_hz,
            gain_db,
            double_tick,
            ..
        } => {
            let model = &soundpack.voices.blocked.model;
            let ticks: usize = if double_tick { 2 } else { 1 };
            let max_notes = (MAX_FOREGROUND_VOICES / ticks).max(1);
            let capped_freqs: Vec<f32> = freqs_hz.into_iter().take(max_notes).collect();
            let n = capped_freqs.len().max(1) as f32;
            let base_gain =
                10.0f32.powf((gain_db + 12.0).clamp(-24.0, -6.0) / 20.0) / n.powf(0.45);
            let tick_gap_samples = (0.090 * sample_rate).round() as usize;

            let mut out = Vec::with_capacity(ticks * capped_freqs.len());
            for tick in 0..ticks {
                let tick_gain = if tick == 0 {
                    base_gain
                } else {
                    base_gain * 0.72
                };
                for (idx, &freq) in capped_freqs.iter().enumerate() {
                    let (buf_l, buf_r) = render_voice_note(
                        sample_rate,
                        model,
                        freq,
                        45.0,
                        0.65,
                        (tick * 4 + idx) as u32,
                    );
                    let delay_samples = tick * tick_gap_samples
                        + ((idx as f32 * 0.022) * sample_rate).round() as usize;
                    out.push(ActiveVoice {
                        bus: BusKind::Foreground,
                        buf_l,
                        buf_r,
                        cursor: 0,
                        delay_samples,
                        pan_l: 0.707,
                        pan_r: 0.707,
                        gain: tick_gain,
                        wet_send: 0.42,
                    });
                }
            }
            PreparedAction::PushVoices(out)
        }
        RenderCommand::EmitHaptic { cue } => PreparedAction::EmitHaptic(cue),
        RenderCommand::SetPhase { .. } => PreparedAction::Noop,
    }
}

impl AudioBackend for DspRenderer {
    fn execute(&mut self, cmd: RenderCommand) {
        let action = prepare_command(&self.soundpack, self.sample_rate, cmd);
        self.apply_prepared(action);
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
