//! Stereo Wooden Concert-Hall Reverb (6 decorrelated damped combs + 2 allpass diffusers).

use crate::biquad::{Biquad, FilterKind};

#[derive(Debug, Clone)]
struct DampedComb {
    buf: Vec<f32>,
    idx: usize,
    lp: f32,
    fb: f32,
    damp: f32,
}

impl DampedComb {
    fn new(delay_samples: usize, fb: f32, damp: f32) -> Self {
        Self {
            buf: vec![0.0; delay_samples.max(1)],
            idx: 0,
            lp: 0.0,
            fb,
            damp,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let y = self.buf[self.idx];
        self.lp = y * (1.0 - self.damp) + self.lp * self.damp;
        self.buf[self.idx] = input + self.lp * self.fb;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        y
    }
}

#[derive(Debug, Clone)]
struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(delay_samples: usize) -> Self {
        Self {
            buf: vec![0.0; delay_samples.max(1)],
            idx: 0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let v = input + buf_out * 0.5;
        self.buf[self.idx] = v;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        buf_out - v * 0.5
    }
}

/// Shared 3.4s wooden concert-hall reverb with sub-clearing high-pass (`95 Hz`)
/// and air-absorption low-pass (`2250 Hz`). Zero heap allocations inside `process_stereo`.
#[derive(Debug, Clone)]
pub struct ConcertHallReverb {
    combs_l: Vec<DampedComb>,
    combs_r: Vec<DampedComb>,
    ap_l: Vec<Allpass>,
    ap_r: Vec<Allpass>,
    low_cut_l: Biquad,
    low_cut_r: Biquad,
    warm_lp_l: Biquad,
    warm_lp_r: Biquad,
}

impl ConcertHallReverb {
    pub fn new(sample_rate: f32, warmth_lpf_hz: f32) -> Self {
        let comb_ms = [29.7f32, 37.1, 41.1, 43.7, 47.9, 53.3];
        let ap_ms = [5.1f32, 1.7];

        let combs_l = comb_ms
            .iter()
            .map(|&ms| DampedComb::new(((ms / 1000.0) * sample_rate).round() as usize, 0.82, 0.34))
            .collect();
        let combs_r = comb_ms
            .iter()
            .map(|&ms| {
                DampedComb::new(
                    (((ms + 1.13) / 1000.0) * sample_rate).round() as usize,
                    0.82,
                    0.34,
                )
            })
            .collect();

        let ap_l = ap_ms
            .iter()
            .map(|&ms| Allpass::new(((ms / 1000.0) * sample_rate).round() as usize))
            .collect();
        let ap_r = ap_ms
            .iter()
            .map(|&ms| Allpass::new((((ms + 0.37) / 1000.0) * sample_rate).round() as usize))
            .collect();

        Self {
            combs_l,
            combs_r,
            ap_l,
            ap_r,
            low_cut_l: Biquad::new(FilterKind::Highpass, 95.0, 0.6, 0.0, sample_rate),
            low_cut_r: Biquad::new(FilterKind::Highpass, 95.0, 0.6, 0.0, sample_rate),
            warm_lp_l: Biquad::new(
                FilterKind::Lowpass,
                warmth_lpf_hz.min(2650.0),
                0.6,
                0.0,
                sample_rate,
            ),
            warm_lp_r: Biquad::new(
                FilterKind::Lowpass,
                warmth_lpf_hz.min(2650.0),
                0.6,
                0.0,
                sample_rate,
            ),
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let c_l = self.low_cut_l.process(in_l);
        let c_r = self.low_cut_r.process(in_r);

        let mut out_l = 0.0f32;
        let mut out_r = 0.0f32;
        for c in &mut self.combs_l {
            out_l += c.process(c_l);
        }
        for c in &mut self.combs_r {
            out_r += c.process(c_r);
        }
        out_l *= 0.22;
        out_r *= 0.22;

        for a in &mut self.ap_l {
            out_l = a.process(out_l);
        }
        for a in &mut self.ap_r {
            out_r = a.process(out_r);
        }

        (self.warm_lp_l.process(out_l), self.warm_lp_r.process(out_r))
    }
}
