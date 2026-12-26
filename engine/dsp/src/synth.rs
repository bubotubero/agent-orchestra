//! Deterministic 48 kHz stereo physical-modeling synthesizers (Spec 04).
//!
//! Uses `orchestra_core::prng::Mulberry32` exclusively for 100% bit-exact reproducibility.

use crate::biquad::{Biquad, FilterKind};
use orchestra_core::prng::Mulberry32;
use std::f32::consts::PI;

const TABLE_SIZE: usize = 4096;

#[inline]
fn s_curve(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    0.5 - 0.5 * (PI * c).cos()
}

struct DualWavetable {
    dark: Vec<f32>,
    bright: Vec<f32>,
}

impl DualWavetable {
    fn build(partials: &[f32]) -> Self {
        let mut dark = vec![0.0f32; TABLE_SIZE];
        let mut bright = vec![0.0f32; TABLE_SIZE];
        let mut max_d = 0.0f32;
        let mut max_b = 0.0f32;
        for i in 0..TABLE_SIZE {
            let ph = (2.0 * PI * i as f32) / TABLE_SIZE as f32;
            let mut d = 0.0f32;
            let mut b = 0.0f32;
            for (h, &amp) in partials.iter().enumerate() {
                let n = (h + 1) as f32;
                let s = (n * ph).sin() * amp;
                b += s;
                d += s / n.powf(1.45);
            }
            dark[i] = d;
            bright[i] = b;
            max_d = max_d.max(d.abs());
            max_b = max_b.max(b.abs());
        }
        let inv_d = if max_d > 0.0 { 1.0 / max_d } else { 1.0 };
        let inv_b = if max_b > 0.0 { 1.0 / max_b } else { 1.0 };
        for i in 0..TABLE_SIZE {
            dark[i] *= inv_d;
            bright[i] *= inv_b;
        }
        Self { dark, bright }
    }

    #[inline]
    fn sample(tbl: &[f32], ph01: f32) -> f32 {
        let pos = (ph01 - ph01.floor()) * TABLE_SIZE as f32;
        let i0 = (pos as usize) & (TABLE_SIZE - 1);
        let i1 = (i0 + 1) & (TABLE_SIZE - 1);
        let frac = pos - pos.floor();
        tbl[i0] + frac * (tbl[i1] - tbl[i0])
    }
}

/// Synthesizes an organic Living Heartbeat (`lub-dub`) with scope-deepened sub-body
/// (`48–72 Hz`) + `2.05×` wooden cello/contrabass overtone for headphone & laptop audibility.
pub fn render_heartbeat(
    sr: f32,
    style: &str,
    body_hz: f32,
    dub_gap_ms: f32,
    intensity: f32,
) -> (Vec<f32>, Vec<f32>) {
    let len = (sr * 0.85) as usize;
    let mut out_l = vec![0.0f32; len];
    let mut out_r = vec![0.0f32; len];
    let dub_gap_sec = (dub_gap_ms / 1000.0).clamp(0.16, 0.36);

    let beats = [
        (0.0f32, body_hz, body_hz * 0.64, 0.42 * intensity, 0.27f32),
        (
            dub_gap_sec,
            body_hz * 1.14,
            body_hz * 0.74,
            0.28 * intensity,
            0.22f32,
        ),
    ];

    let cutoff = if style == "rosewood-gourd" { 210.0 } else { 185.0 };
    let wood_ratio = if style == "rosewood-gourd" { 2.20 } else { 2.05 };
    let wood_share = if style == "analog-sub" { 0.34 } else { 0.46 };

    let mut lp_l = Biquad::new(FilterKind::Lowpass, cutoff, 0.72, 0.0, sr);
    let mut lp_r = Biquad::new(FilterKind::Lowpass, cutoff, 0.72, 0.0, sr);

    for (start_sec, f0, f1, gain, dur) in beats {
        let s_idx = (start_sec * sr) as usize;
        let b_len = (dur * sr) as usize;
        let atk_s = (0.025 * sr) as usize;
        let mut ph_sub = 0.0f32;
        let mut ph_wood = 0.0f32;
        for k in 0..b_len {
            if s_idx + k >= len {
                break;
            }
            let prog = k as f32 / b_len as f32;
            let f = f0 * (f1 / f0).powf(prog.powf(0.62));
            ph_sub += (2.0 * PI * f) / sr;
            ph_wood += (2.0 * PI * f * wood_ratio) / sr;
            let atk = if k < atk_s {
                s_curve(k as f32 / atk_s as f32)
            } else {
                1.0
            };
            let dec = (1.0 - prog).powf(2.05);
            let raw = (ph_sub.sin() * (1.0 - wood_share)
                + ph_wood.sin() * wood_share * (-prog * 1.5).exp())
                * atk
                * dec
                * gain;
            out_l[s_idx + k] += raw;
            out_r[s_idx + k] += raw * 0.98;
        }
    }

    for i in 0..len {
        out_l[i] = lp_l.process(out_l[i]);
        out_r[i] = lp_r.process(out_r[i]);
    }
    (out_l, out_r)
}

/// Synthesizes one deterministic stereo physical-model voice buffer at `sr` Hz.
pub fn render_voice_note(
    sr: f32,
    model: &str,
    freq: f32,
    attack_ms: f32,
    release_sec: f32,
    round_robin_idx: u32,
) -> (Vec<f32>, Vec<f32>) {
    let dur_sec = release_sec.clamp(0.4, 4.0);
    let len = (sr * dur_sec) as usize;
    let mut out_l = vec![0.0f32; len];
    let mut out_r = vec![0.0f32; len];
    let seed = ((freq * 100.0) as u32)
        .wrapping_add(round_robin_idx.wrapping_mul(7919))
        .wrapping_add((model.len() as u32).wrapping_mul(997));
    let mut rng = Mulberry32::new(seed);
    let atk_s = ((attack_ms.max(15.0) / 1000.0) * sr) as usize;
    let tail_fade_s = (0.05 * sr) as usize;

    match model {
        "felt-piano" | "warm-rhodes" => {
            let partials: &[f32] = if model == "warm-rhodes" {
                &[1.0, 0.38, 0.16, 0.07]
            } else {
                &[1.0, 0.50, 0.24, 0.11, 0.045]
            };
            let wt = DualWavetable::build(partials);
            let det = [
                2.0f32.powf(-1.1 / 1200.0),
                1.0,
                2.0f32.powf(1.2 / 1200.0),
            ];
            let mut ph = [rng.next_f32(), rng.next_f32(), rng.next_f32()];

            for i in 0..len {
                let t = i as f32 / sr;
                let atk = if i < atk_s {
                    s_curve(i as f32 / atk_s as f32)
                } else {
                    1.0
                };
                let tail = if i + tail_fade_s > len {
                    s_curve((len - i) as f32 / tail_fade_s as f32)
                } else {
                    1.0
                };
                let morph = (-t / 0.36).exp();
                let dec = (-t / 1.95).exp();
                let mut s_l = 0.0f32;
                let mut s_r = 0.0f32;
                for s in 0..3 {
                    ph[s] += (freq * det[s]) / sr;
                    let v = (DualWavetable::sample(&wt.dark, ph[s]) * (1.0 - morph)
                        + DualWavetable::sample(&wt.bright, ph[s]) * morph)
                        * dec;
                    match s {
                        0 => s_l += v * 0.42,
                        2 => s_r += v * 0.42,
                        _ => {
                            s_l += v * 0.30;
                            s_r += v * 0.30;
                        }
                    }
                }
                out_l[i] = s_l * atk * tail * 0.52;
                out_r[i] = s_r * atk * tail * 0.52;
            }
        }
        "karplus-harp" => {
            let n = ((sr / freq).round() as usize).max(8);
            let mut d_l = vec![0.0f32; n];
            let mut d_r = vec![0.0f32; n];
            let mut ex_lp = Biquad::new(
                FilterKind::Lowpass,
                (freq * 5.8).min(2600.0),
                0.7,
                0.0,
                sr,
            );
            for k in 0..n {
                let x = k as f32 / n as f32;
                let tri = if x < 0.26 { x / 0.26 } else { (1.0 - x) / 0.74 };
                let exc = ex_lp.process(tri * 0.68 + (rng.next_f32() * 2.0 - 1.0) * 0.32);
                d_l[k] = exc;
                d_r[k] = exc * (0.97 + 0.05 * rng.next_f32());
            }
            let damp = 0.001f32.powf(1.0 / (freq * 3.3));
            let smooth = (0.28 - freq / 3200.0).max(0.14);
            let mut ptr = 0usize;
            for i in 0..len {
                let atk = if i < atk_s {
                    s_curve(i as f32 / atk_s as f32)
                } else {
                    1.0
                };
                let tail = if i + tail_fade_s > len {
                    s_curve((len - i) as f32 / tail_fade_s as f32)
                } else {
                    1.0
                };
                let c_l = d_l[ptr];
                let c_r = d_r[ptr];
                let nxt = (ptr + 1) % n;
                d_l[ptr] = ((1.0 - smooth) * c_l + smooth * d_l[nxt]) * damp;
                d_r[ptr] = ((1.0 - smooth) * c_r + smooth * d_r[nxt]) * damp;
                ptr = nxt;
                out_l[i] = c_l * atk * tail * 0.60;
                out_r[i] = (c_r * 0.8 + c_l * 0.2) * atk * tail * 0.60;
            }
        }
        "rosewood-marimba" => {
            let modes = [(1.0f32, 1.0f32, 2.0f32), (2.0, 0.14, 1.1), (3.99, 0.24, 0.36)];
            let mut ph = [
                rng.next_f32() * 2.0 * PI,
                rng.next_f32() * 2.0 * PI,
                rng.next_f32() * 2.0 * PI,
            ];
            for i in 0..len {
                let t = i as f32 / sr;
                let atk = if i < atk_s {
                    s_curve(i as f32 / atk_s as f32)
                } else {
                    1.0
                };
                let tail = if i + tail_fade_s > len {
                    s_curve((len - i) as f32 / tail_fade_s as f32)
                } else {
                    1.0
                };
                let mut s = 0.0f32;
                for m in 0..3 {
                    let (ratio, amp, tau) = modes[m];
                    ph[m] += (2.0 * PI * freq * ratio) / sr;
                    s += ph[m].sin() * amp * (-t / tau).exp();
                }
                out_l[i] = s * atk * tail * 0.48;
                out_r[i] = s * atk * tail * 0.48;
            }
        }
        _ => {
            // Bowed Chamber Strings / Muted Horn & Cello / Tape Polysynth
            let is_horn = model == "muted-horn-cello" || model == "analog-brass";
            let partials: &[f32] = if is_horn {
                &[0.76, 1.0, 0.72, 0.40, 0.18, 0.07]
            } else {
                &[1.0, 0.66, 0.42, 0.24, 0.12, 0.05]
            };
            let wt = DualWavetable::build(partials);
            let mut players: Vec<(f32, f32, f32, f32, f32, f32)> = (0..5)
                .map(|p| {
                    let det = 2.0f32.powf(((p as f32 - 2.0) * 3.5) / 1200.0);
                    let vib_r = 4.5 + p as f32 * 0.2;
                    let vib_p = rng.next_f32() * 2.0 * PI;
                    let p_l = 0.76 - (p as f32 / 4.0) * 0.52;
                    let p_r = 0.24 + (p as f32 / 4.0) * 0.52;
                    (det, vib_r, vib_p, p_l, p_r, rng.next_f32())
                })
                .collect();

            let mut notch_l = Biquad::new(FilterKind::Peaking, 1400.0, 1.6, -4.0, sr);
            let mut notch_r = Biquad::new(FilterKind::Peaking, 1420.0, 1.6, -4.0, sr);
            let atk_sec = (attack_ms.max(20.0)) / 1000.0;
            let hold_end = (dur_sec * 0.52).max(atk_sec + 0.05);
            let rel_dur = (dur_sec - hold_end).max(0.15);
            let norm = 0.36 / (players.len() as f32).sqrt();

            for i in 0..len {
                let t = i as f32 / sr;
                let env = if t < atk_sec {
                    s_curve(t / atk_sec)
                } else if t < hold_end {
                    1.0 - 0.08 * ((t - atk_sec) / (hold_end - atk_sec))
                } else {
                    0.92 * (1.0 - ((t - hold_end) / rel_dur).clamp(0.0, 1.0)).powf(2.0)
                };
                let bloom = env.powf(1.4);
                let v_fade = if t > 0.25 { ((t - 0.25) / 0.35).min(1.0) } else { 0.0 };
                let mut s_l = 0.0f32;
                let mut s_r = 0.0f32;
                for (det, vib_r, vib_p, p_l, p_r, ph) in &mut players {
                    let vib = 1.0 + v_fade * 0.0025 * (2.0 * PI * *vib_r * t + *vib_p).sin();
                    *ph += (freq * *det * vib) / sr;
                    let v = DualWavetable::sample(&wt.dark, *ph) * (1.0 - bloom)
                        + DualWavetable::sample(&wt.bright, *ph) * bloom;
                    s_l += v * *p_l;
                    s_r += v * *p_r;
                }
                out_l[i] = notch_l.process(s_l * env * norm);
                out_r[i] = notch_r.process(s_r * env * norm);
            }
        }
    }
    (out_l, out_r)
}
