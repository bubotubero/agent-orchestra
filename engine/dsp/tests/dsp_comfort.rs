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
        ..Default::default()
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
fn holding_tint_stays_calm_and_decays_cleanly() {
    let pack = load_soundpack("chamber-orchestra");
    let mut dsp = DspRenderer::new(pack, DEFAULT_SAMPLE_RATE);

    dsp.execute(RenderCommand::PlayHoldingTint {
        kind: orchestra_protocol::HoldingKind::Blocked,
        freqs_hz: vec![349.23],
        gain_db: -22.0,
        lpf_hz: 1250.0,
        double_tick: true,
        holding_count: 1,
        beat_index: 4,
    });

    // Render 1.5s of the rhythmic holding tint
    let mut tint = vec![0.0f32; (DEFAULT_SAMPLE_RATE as usize * 3 / 2) * 2];
    dsp.render_interleaved(&mut tint);

    let (peak, max_accel, non_finite) = analyze_comfort(&tint);
    let tint_db = rms_db(&tint);
    assert_eq!(non_finite, 0);
    assert!(peak < 0.35, "holding tint peak must stay gentle, got {peak}");
    assert!(
        max_accel < 0.015,
        "holding tint must be click-free (<0.015), got {max_accel}"
    );
    assert!(
        (-42.0..=-18.0).contains(&tint_db),
        "holding tint RMS must be subtle yet audible (-42..-18 dB), got {tint_db:.2} dB"
    );

    // Zero constant drone: after 4s of hall decay, output returns to near-silence
    let mut decay = vec![0.0f32; (DEFAULT_SAMPLE_RATE as usize * 4) * 2];
    dsp.render_interleaved(&mut decay);
    let tail_db = rms_db(&decay[decay.len() - (DEFAULT_SAMPLE_RATE as usize)..]);
    assert!(
        tail_db < -60.0,
        "holding tint must leave zero residual drone after decay, got {tail_db:.2} dB"
    );
}

#[test]
fn swarm_bed_and_polyphony_cap_stay_clean_at_40_agents() {
    let signals = load_trace("05-forty-agent-multi-team.jsonl");
    let pack = load_soundpack("chamber-orchestra");
    let mut core = EngineCore::new(pack.clone(), Scope::MultiSwarm).expect("valid core");
    let mut dsp = DspRenderer::new(pack, DEFAULT_SAMPLE_RATE);

    let max_t = signals.iter().map(|s| s.t_ms).max().unwrap_or(0) + 1_500;
    let step_ms = 20u64;
    let frames_per_step = ((DEFAULT_SAMPLE_RATE as u64 * step_ms) / 1000) as usize;
    let mut pcm = Vec::with_capacity(((max_t / step_ms) as usize + 2) * frames_per_step * 2);
    let mut chunk = vec![0.0f32; frames_per_step * 2];

    let mut sig_idx = 0usize;
    let mut now = 0u64;
    let mut max_voices_seen = 0usize;
    while now <= max_t {
        while sig_idx < signals.len() && signals[sig_idx].t_ms <= now {
            core.ingest(signals[sig_idx].clone());
            sig_idx += 1;
        }
        core.tick_into(now, &mut dsp);
        max_voices_seen = max_voices_seen.max(dsp.total_voice_count());
        assert!(
            dsp.total_voice_count() <= orchestra_dsp::MAX_TOTAL_VOICES,
            "hard polyphony ceiling violated at {now}ms: {} > {}",
            dsp.total_voice_count(),
            orchestra_dsp::MAX_TOTAL_VOICES
        );
        dsp.render_interleaved(&mut chunk);
        pcm.extend_from_slice(&chunk);
        now += step_ms;
    }

    let (peak, max_click_accel, non_finite) = analyze_comfort(&pcm);
    assert_eq!(non_finite, 0, "40-agent DSP output must be finite");
    assert!(peak > 0.02, "expected audible 40-agent score, got peak={peak}");
    assert!(peak <= 0.90, "peak must stay below -1 dBFS ceiling (<=0.90), got {peak}");
    assert!(
        max_click_accel < 0.015,
        "40-agent score must remain click-free (<0.015), got {max_click_accel}"
    );
    assert!(max_voices_seen <= 8);

    // Bit-exact determinism check on the 40-agent trace
    let pcm_b = render_trace(
        "05-forty-agent-multi-team.jsonl",
        "chamber-orchestra",
        Scope::MultiSwarm,
        1_500,
    );
    assert_eq!(pcm, pcm_b, "40-agent SwarmBed render must be bit-exact deterministic");
}

#[test]
fn overlapping_voice_stealing_remains_click_free() {
    let pack = load_soundpack("chamber-orchestra");
    let mut dsp = DspRenderer::new(pack, DEFAULT_SAMPLE_RATE);

    let mut pcm = Vec::new();
    let mut chunk = vec![0.0f32; 960 * 2]; // 20 ms chunks

    // Repeatedly trigger overlapping 5-note chords + mist bursts every 60 ms to force heavy voice stealing
    for step in 0..40 {
        if step % 3 == 0 {
            dsp.execute(RenderCommand::PlayGesture {
                voice_slot: orchestra_protocol::VoiceSlotKind::Milestone,
                freqs_hz: vec![261.63, 329.63, 392.00, 493.88, 587.33],
                gain_db: 0.0,
                attack_ms: 35.0,
                release_sec: 1.8,
                stagger_ms: 20.0,
                pan: 0.0,
                wet_send: 0.45,
                round_robin_idx: step,
            });
        }
        dsp.execute(RenderCommand::PlayMist {
            freq_hz: 261.63,
            pan: -0.2,
        });
        dsp.render_interleaved(&mut chunk);
        pcm.extend_from_slice(&chunk);
    }

    let (peak, max_accel, non_finite) = analyze_comfort(&pcm);
    assert_eq!(non_finite, 0);
    assert!(peak <= 0.90, "overlapping burst exceeded limiter ceiling: {peak}");
    assert!(
        max_accel < 0.015,
        "voice stealing must remain click-free (<0.015), got {max_accel}"
    );
}

#[test]
fn master_gain_and_mute_scale_cleanly() {
    let pack = load_soundpack("chamber-orchestra");
    let mut dsp = DspRenderer::new(pack, DEFAULT_SAMPLE_RATE);
    dsp.execute(RenderCommand::PlayHeartbeat {
        body_hz: 60.0,
        dub_gap_ms: 210.0,
        intensity: 1.0,
    });

    dsp.levels.muted = true;
    let mut muted_pcm = vec![0.0f32; 4800 * 2];
    dsp.render_interleaved(&mut muted_pcm);
    let muted_peak = muted_pcm.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
    assert_eq!(muted_peak, 0.0, "muted output must be completely silent");

    dsp.levels.muted = false;
    dsp.levels.master_gain = 0.5;
    dsp.execute(RenderCommand::PlayHeartbeat {
        body_hz: 60.0,
        dub_gap_ms: 210.0,
        intensity: 1.0,
    });
    let mut half_pcm = vec![0.0f32; 4800 * 2];
    dsp.render_interleaved(&mut half_pcm);
    let (half_peak, max_click, non_finite) = analyze_comfort(&half_pcm);
    assert_eq!(non_finite, 0);
    assert!(half_peak > 0.01 && half_peak <= 0.90);
    assert!(max_click < 0.015);
}



