//! Scale-invariant 3-voice Ambient Swarm Bed Synthesizer (`C3, G3, D4`).
//!
//! Renders high-frequency routine swarm activity as a continuous, non-fatiguing
//! harmonic texture. Fixed voice count (`BED_VOICE_COUNT = 3`) guarantees that
//! 40+ concurrent agents never increase raw polyphony or clip the master bus.

use crate::biquad::{Biquad, FilterKind};
use std::f32::consts::TAU;

pub const BED_VOICE_COUNT: usize = 3;
const DEFAULT_BED_FREQS: [f32; BED_VOICE_COUNT] = [130.81, 196.00, 293.66];
const LFO_RATES_HZ: [f32; BED_VOICE_COUNT] = [0.11, 0.17, 0.23];
const VOICE_PANS: [(f32, f32); BED_VOICE_COUNT] = [(0.78, 0.62), (0.707, 0.707), (0.62, 0.78)];

pub struct SwarmBedEngine {
    sample_rate: f32,
    freqs_hz: [f32; BED_VOICE_COUNT],
    phases: [f32; BED_VOICE_COUNT],
    lfo_phases: [f32; BED_VOICE_COUNT],
    gain_cur: f32,
    gain_target: f32,
    gain_step: f32,
    filter_cur: f32,
    filter_target: f32,
    filter_step: f32,
    filter_update_counter: u32,
    lpf_l: Biquad,
    lpf_r: Biquad,
    active: bool,
}

impl SwarmBedEngine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            freqs_hz: DEFAULT_BED_FREQS,
            phases: [0.0; BED_VOICE_COUNT],
            lfo_phases: [0.0, 2.1, 4.2],
            gain_cur: 0.0,
            gain_target: 0.0,
            gain_step: 0.0,
            filter_cur: 450.0,
            filter_target: 450.0,
            filter_step: 0.0,
            filter_update_counter: 0,
            lpf_l: Biquad::new(FilterKind::Lowpass, 450.0, 0.55, 0.0, sample_rate),
            lpf_r: Biquad::new(FilterKind::Lowpass, 450.0, 0.55, 0.0, sample_rate),
            active: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active || self.gain_cur > 1e-4
    }

    pub fn update(
        &mut self,
        active: bool,
        freqs_hz: &[f32],
        filter_hz: f32,
        gain: f32,
        ramp_ms: f32,
    ) {
        self.active = active;
        for (i, slot) in self.freqs_hz.iter_mut().enumerate() {
            if let Some(&f) = freqs_hz.get(i)
                && f > 20.0
            {
                *slot = f;
            }
        }
        let steps = ((ramp_ms.max(40.0) / 1000.0) * self.sample_rate).max(1.0);
        self.gain_target = if active { gain.clamp(0.0, 0.45) } else { 0.0 };
        self.gain_step = (self.gain_target - self.gain_cur) / steps;

        self.filter_target = filter_hz.clamp(350.0, 2200.0);
        self.filter_step = (self.filter_target - self.filter_cur) / steps;
    }

    #[inline]
    pub fn next_stereo(&mut self, duck_gain: f32) -> (f32, f32) {
        // Smooth linear ramp for gain
        if (self.gain_cur - self.gain_target).abs() > 1e-6 {
            self.gain_cur += self.gain_step;
            if (self.gain_step < 0.0 && self.gain_cur < self.gain_target)
                || (self.gain_step > 0.0 && self.gain_cur > self.gain_target)
            {
                self.gain_cur = self.gain_target;
            }
        }

        // Smooth linear ramp for filter cutoff (recompute biquad every 64 samples)
        if (self.filter_cur - self.filter_target).abs() > 0.25 {
            self.filter_cur += self.filter_step;
            if (self.filter_step < 0.0 && self.filter_cur < self.filter_target)
                || (self.filter_step > 0.0 && self.filter_cur > self.filter_target)
            {
                self.filter_cur = self.filter_target;
            }
            self.filter_update_counter += 1;
            if self.filter_update_counter >= 64 {
                self.filter_update_counter = 0;
                self.lpf_l.set_params(
                    FilterKind::Lowpass,
                    self.filter_cur,
                    0.55,
                    0.0,
                    self.sample_rate,
                );
                self.lpf_r.set_params(
                    FilterKind::Lowpass,
                    self.filter_cur,
                    0.55,
                    0.0,
                    self.sample_rate,
                );
            }
        }

        if self.gain_cur <= 1e-5 {
            return (0.0, 0.0);
        }

        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        let inv_sr = 1.0 / self.sample_rate;

        for i in 0..BED_VOICE_COUNT {
            let phase = self.phases[i];
            let lfo = self.lfo_phases[i].sin();
            // Warm fundamental + gentle 2nd harmonic shimmer
            let sample = (phase.sin() * 0.78 + (phase * 2.0).sin() * 0.22) * (0.90 + 0.10 * lfo);

            let (pan_l, pan_r) = VOICE_PANS[i];
            sum_l += sample * pan_l;
            sum_r += sample * pan_r;

            self.phases[i] = (phase + TAU * self.freqs_hz[i] * inv_sr) % TAU;
            self.lfo_phases[i] = (self.lfo_phases[i] + TAU * LFO_RATES_HZ[i] * inv_sr) % TAU;
        }

        // Normalize 3 voices softly into calibrated ambient headroom
        let scale = (self.gain_cur * duck_gain) * 0.14;
        let out_l = self.lpf_l.process(sum_l * scale);
        let out_r = self.lpf_r.process(sum_r * scale);
        (out_l, out_r)
    }
}
