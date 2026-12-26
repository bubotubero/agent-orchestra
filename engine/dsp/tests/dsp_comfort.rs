use orchestra_core::{AudioBackend, EngineCore};
use orchestra_dsp::{DEFAULT_SAMPLE_RATE, DspRenderer, LayerMixerLevels, encode_wav_16bit};
use orchestra_protocol::{OrchestraSignal, RenderCommand, Scope, SoundpackManifest};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn load_soundpack(name: &str) -> SoundpackManifest {
    let path = repo_root()
        .join("engine/soundpacks")
        .join(name)
        .join("soundpack.toml");
    let raw = std::fs::read_to_string(&path).expect("soundpack.toml must exist");
    toml::from_str(&raw).expect("soundpack.toml must parse")
}

fn load_trace(filename: &str) -> Vec<OrchestraSignal> {
    let path = repo_root().join("protocol/examples").join(filename);
    let raw = std::fs::read_to_string(&path).expect("trace must exist");
    raw.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("valid OrchestraSignal"))
        .collect()
}

fn render_trace(trace_file: &str, pack_name: &str, scope: Scope, tail_ms: u64) -> Vec<f32> {
    let signals = load_trace(trace_file);
    let pack = load_soundpack(pack_name);
    let mut core = EngineCore::new(pack.clone(), scope).expect("valid core");
    let mut dsp = DspRenderer::new(pack, DEFAULT_SAMPLE_RATE);

    let max_t = signals.iter().map(|s| s.t_ms).max().unwrap_or(0) + tail_ms;
    let step_ms = 20u64;
    let frames_per_step = ((DEFAULT_SAMPLE_RATE as u64 * step_ms) / 1000) as usize;
    let mut pcm = Vec::with_capacity(((max_t / step_ms) as usize + 2) * frames_per_step * 2);
    let mut chunk = vec![0.0f32; frames_per_step * 2];

    let mut sig_idx = 0usize;
    let mut now = 0u64;
    while now <= max_t {
        while sig_idx < signals.len() && signals[sig_idx].t_ms <= now {
            core.ingest(signals[sig_idx].clone());
            sig_idx += 1;
        }
        core.tick_into(now, &mut dsp);
        dsp.render_interleaved(&mut chunk);
        pcm.extend_from_slice(&chunk);
        now += step_ms;
    }
    pcm
}

fn rms_db(interleaved: &[f32]) -> f32 {
    if interleaved.is_empty() {
        return -120.0;
    }
    let sum_sq: f64 = interleaved.iter().map(|&s| (s as f64) * (s as f64)).sum();
    let rms = (sum_sq / interleaved.len() as f64).sqrt();
    if rms <= 1e-9 {
        -120.0
    } else {
        (20.0 * rms.log10()) as f32
    }
}

fn analyze_comfort(interleaved: &[f32]) -> (f32, f32, usize) {
    let mut peak = 0.0f32;
    let mut non_finite = 0usize;
    let mut max_click_accel = 0.0f32;

    for &s in interleaved {
        if !s.is_finite() {
            non_finite += 1;
        } else if s.abs() > peak {
            peak = s.abs();
        }
    }

    // Second-derivative acceleration per channel checks for abrupt clicks / zipper noise
    let frames = interleaved.len() / 2;
    for ch in 0..2 {
        for f in 2..frames {
            let s0 = interleaved[(f - 2) * 2 + ch];
            let s1 = interleaved[(f - 1) * 2 + ch];
            let s2 = interleaved[f * 2 + ch];
            let accel = ((s2 - s1) - (s1 - s0)).abs();
            if accel > max_click_accel {
                max_click_accel = accel;
            }
        }
    }

    (peak, max_click_accel, non_finite)
}

#[test]
fn single_agent_lifecycle_meets_comfort_and_wav_contract() {
    let pcm = render_trace(
        "01-single-agent-lifecycle.jsonl",
        "chamber-orchestra",
        Scope::Single,
        1500,
    );
    assert!(!pcm.is_empty());

    let (peak, max_click_accel, non_finite) = analyze_comfort(&pcm);
    assert_eq!(non_finite, 0, "DSP output must never contain NaN or Inf");
    assert!(peak > 0.02, "expected audible signal, got peak={peak}");
    assert!(peak < 0.96, "peak must stay below 0.96 ceiling, got {peak}");
    assert!(
        max_click_accel < 0.015,
        "expected click-free second derivative < 0.015, got {max_click_accel}"
    );

    let wav = encode_wav_16bit(&pcm[..9600], DEFAULT_SAMPLE_RATE);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(wav.len(), 44 + 9600 * 2);
}

#[test]
fn distant_mist_solo_stays_below_minus_28_db_rms() {
    let pack = load_soundpack("chamber-orchestra");
    let mut dsp = DspRenderer::new(pack, DEFAULT_SAMPLE_RATE);
    dsp.levels = LayerMixerLevels {
        heartbeat_gain: 0.0,
        foreground_gain: 0.0,
        mist_gain: 1.0,
    };

    for (i, freq) in [196.0f32, 261.63, 293.66, 329.63].into_iter().enumerate() {
        dsp.execute(RenderCommand::PlayMist {
            freq_hz: freq,
            pan: if i % 2 == 0 { -0.3 } else { 0.3 },
        });
    }

    // Render 2.5 seconds of solo Distant Mist
    let mut buf = vec![0.0f32; (DEFAULT_SAMPLE_RATE as usize * 5 / 2) * 2];
    dsp.render_interleaved(&mut buf);

    let db = rms_db(&buf);
    assert!(
        db > -65.0 && db <= -28.0,
        "Distant Mist solo RMS must be gentle yet audible (-65..-28 dB), got {db:.2} dB"
    );
}

#[test]
fn proportional_kill_bursts_scale_monotonically_without_clipping() {
    let pack = load_soundpack("chamber-orchestra");

    let mut energies = Vec::new();
    for &count in &[1u32, 3, 9] {
        let mut core = EngineCore::new(pack.clone(), Scope::Swarm).unwrap();
        let mut dsp = DspRenderer::new(pack.clone(), DEFAULT_SAMPLE_RATE);
        dsp.levels.heartbeat_gain = 0.0; // isolate foreground kill gesture energy

        core.ingest(OrchestraSignal {
            schema_version: "1.0.0".to_string(),
            t_ms: 0,
            scope: Scope::Swarm,
            scope_id: "swarm-kill-test".to_string(),
            source_id: "test-harness".to_string(),
            salience: orchestra_protocol::Salience::ForegroundKey,
            signal_type: orchestra_protocol::SignalType::AgentKilled,
            count,
            pan_hint: -0.3,
            scope_idle: false,
            reason: None,
        });

        let mut pcm = Vec::new();
        let mut chunk = vec![0.0f32; 960 * 2];
        for step in 0..100u64 {
            core.tick_into(step * 20, &mut dsp);
            dsp.render_interleaved(&mut chunk);
            pcm.extend_from_slice(&chunk);
        }

        let (peak, _, non_finite) = analyze_comfort(&pcm);
        assert_eq!(non_finite, 0);
        assert!(peak < 0.96, "count={count} clipped at peak={peak}");
        energies.push(rms_db(&pcm));
    }

    assert!(
        energies[0] < energies[1] && energies[1] < energies[2],
        "expected monotonic RMS energy for x=1 < x=3 < x=9, got {:?}",
        energies
    );
}

#[test]
fn dsp_render_is_bit_exact_deterministic_across_soundpacks() {
    for pack in [
        "chamber-orchestra",
        "concert-harp-marimba",
        "warm-analog-ambient",
    ] {
        let run_a = render_trace("02-proportional-kill-window.jsonl", pack, Scope::Swarm, 1000);
        let run_b = render_trace("02-proportional-kill-window.jsonl", pack, Scope::Swarm, 1000);
        assert_eq!(
            run_a, run_b,
            "soundpack '{pack}' must render 100% bit-exact stereo PCM across repeated runs"
        );
    }
}

#[test]
fn holding_pedal_stays_calm_and_fades_to_silence_on_release() {
    let pack = load_soundpack("chamber-orchestra");
    let mut dsp = DspRenderer::new(pack, DEFAULT_SAMPLE_RATE);

    dsp.execute(RenderCommand::SetHoldingPedal {
        kind: orchestra_protocol::HoldingKind::Blocked,
        freqs_hz: vec![196.00, 261.63],
        gain_db: -23.0,
        lpf_hz: 1100.0,
        breath_hz: 0.35,
        ramp_ms: 400.0,
    });

    // Render 2 seconds of sustained holding pedal
    let mut held = vec![0.0f32; (DEFAULT_SAMPLE_RATE as usize * 2) * 2];
    dsp.render_interleaved(&mut held);

    let (peak, max_accel, non_finite) = analyze_comfort(&held);
    let held_db = rms_db(&held);
    assert_eq!(non_finite, 0);
    assert!(peak < 0.35, "holding pedal peak must stay gentle, got {peak}");
    assert!(
        max_accel < 0.015,
        "holding pedal must be click-free (<0.015), got {max_accel}"
    );
    assert!(
        (-34.0..=-18.0).contains(&held_db),
        "holding pedal RMS must be audible yet non-fatiguing (-34..-18 dB), got {held_db:.2} dB"
    );

    // Release pedal and let hall reverb tail decay for 4 seconds
    dsp.execute(RenderCommand::SetHoldingPedal {
        kind: orchestra_protocol::HoldingKind::None,
        freqs_hz: Vec::new(),
        gain_db: -48.0,
        lpf_hz: 900.0,
        breath_hz: 0.25,
        ramp_ms: 350.0,
    });
    let mut decay = vec![0.0f32; (DEFAULT_SAMPLE_RATE as usize * 4) * 2];
    dsp.render_interleaved(&mut decay);

    let tail_db = rms_db(&decay[decay.len() - (DEFAULT_SAMPLE_RATE as usize) ..]);
    assert!(
        tail_db < -60.0,
        "holding pedal must decay cleanly toward silence after release, got {tail_db:.2} dB"
    );
}

