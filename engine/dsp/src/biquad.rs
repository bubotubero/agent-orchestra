//! RBJ Audio EQ Cookbook biquad filters (`Lowpass`, `Highpass`, `Peaking`).

use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Lowpass,
    Highpass,
    Peaking,
}

#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    pub fn new(kind: FilterKind, freq_hz: f32, q: f32, gain_db: f32, sample_rate: f32) -> Self {
        let mut b = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        b.set_params(kind, freq_hz, q, gain_db, sample_rate);
        b
    }

    pub fn set_params(
        &mut self,
        kind: FilterKind,
        freq_hz: f32,
        q: f32,
        gain_db: f32,
        sample_rate: f32,
    ) {
        let f = freq_hz.clamp(20.0, sample_rate * 0.45);
        let w0 = (2.0 * PI * f) / sample_rate;
        let cosw = w0.cos();
        let sinw = w0.sin();
        let alpha = sinw / (2.0 * q.max(0.05));
        let amp = 10.0f32.powf(gain_db / 40.0);

        let (b0, b1, b2, a0, a1, a2) = match kind {
            FilterKind::Lowpass => (
                (1.0 - cosw) * 0.5,
                1.0 - cosw,
                (1.0 - cosw) * 0.5,
                1.0 + alpha,
                -2.0 * cosw,
                1.0 - alpha,
            ),
            FilterKind::Highpass => (
                (1.0 + cosw) * 0.5,
                -(1.0 + cosw),
                (1.0 + cosw) * 0.5,
                1.0 + alpha,
                -2.0 * cosw,
                1.0 - alpha,
            ),
            FilterKind::Peaking => (
                1.0 + alpha * amp,
                -2.0 * cosw,
                1.0 - alpha * amp,
                1.0 + alpha / amp,
                -2.0 * cosw,
                1.0 - alpha / amp,
            ),
        };

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}
