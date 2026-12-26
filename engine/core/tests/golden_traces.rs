use orchestra_core::{AudioBackend, EngineCore, WorkspaceOverlay};
use orchestra_protocol::{
    HarnessManifest, LifecyclePhase, OrchestraSignal, RenderCommand, Salience, Scope, SignalType,
    SoundpackManifest, VoiceSlotKind,
};
use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn load_soundpack(id: &str) -> SoundpackManifest {
    let path = repo_root()
        .join("engine/soundpacks")
        .join(id)
        .join("soundpack.toml");
    let text = fs::read_to_string(&path).expect("read soundpack.toml");
    let pack: SoundpackManifest = toml::from_str(&text).expect("parse soundpack.toml");
    pack.validate().expect("soundpack comfort invariants");
    pack
}

fn load_trace(filename: &str) -> Vec<OrchestraSignal> {
    let path = repo_root().join("protocol/examples").join(filename);
    let text = fs::read_to_string(&path).expect("read example jsonl");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("parse OrchestraSignal"))
        .collect()
}

#[derive(Default)]
struct RecordingBackend {
    events: Vec<(u64, RenderCommand)>,
}

impl AudioBackend for RecordingBackend {
    fn execute(&mut self, cmd: RenderCommand) {
        self.events.push((self.events.len() as u64, cmd));
    }
}

fn replay_trace(
    pack_id: &str,
    trace_file: &str,
    initial_scope: Scope,
    extra_tail_ms: u64,
) -> (EngineCore, RecordingBackend) {
    let pack = load_soundpack(pack_id);
    let mut engine = EngineCore::new(pack, initial_scope).expect("init EngineCore");
    let signals = load_trace(trace_file);
    let end_ms = signals.last().map(|s| s.t_ms).unwrap_or(0) + extra_tail_ms;

    let mut backend = RecordingBackend::default();
    let mut sig_idx = 0usize;

    for now_ms in (0..=end_ms).step_by(50) {
        while sig_idx < signals.len() && signals[sig_idx].t_ms <= now_ms {
            engine.ingest(signals[sig_idx].clone());
            sig_idx += 1;
        }
        engine.tick_into(now_ms, &mut backend);
    }
    (engine, backend)
}

#[test]
fn all_three_soundpacks_and_antigravity_harness_validate() {
    for id in [
        "chamber-orchestra",
        "concert-harp-marimba",
        "warm-analog-ambient",
    ] {
        let pack = load_soundpack(id);
        assert_eq!(pack.id, id);
    }

    let harness_path = repo_root().join("integrations/antigravity/harness.toml");
    let manifest: HarnessManifest =
        toml::from_str(&fs::read_to_string(harness_path).unwrap()).unwrap();
    manifest.validate().expect("harness manifest valid");
    assert!(manifest
        .custom_signals
        .contains_key("antigravity.swarm_wave_merged"));
}

#[test]
fn trace_01_single_agent_lifecycle_reaches_dormant_via_ritardando() {
    let (engine, backend) = replay_trace(
        "chamber-orchestra",
        "01-single-agent-lifecycle.jsonl",
        Scope::Single,
        6_000,
    );

    assert_eq!(engine.pulse.phase, LifecyclePhase::Dormant);
    let mist_count = backend
        .events
        .iter()
        .filter(|(_, c)| matches!(c, RenderCommand::PlayMist { .. }))
        .count();
    assert_eq!(mist_count, 2, "routine reads/edits must go to Distant Mist");

    let hb_body_hz: Vec<f32> = backend
        .events
        .iter()
        .filter_map(|(_, c)| match c {
            RenderCommand::PlayHeartbeat { body_hz, .. } => Some(*body_hz),
            _ => None,
        })
        .collect();
    assert!(!hb_body_hz.is_empty());
    assert!(hb_body_hz.iter().all(|&hz| (hz - 72.0).abs() < 0.01));
}

#[test]
fn trace_02_proportional_kill_scales_monotonically_and_recovers() {
    let (engine, backend) = replay_trace(
        "chamber-orchestra",
        "02-proportional-kill-window.jsonl",
        Scope::Swarm,
        12_000,
    );

    let kill_gestures: Vec<(usize, f32)> = backend
        .events
        .iter()
        .filter_map(|(_, c)| match c {
            RenderCommand::PlayGesture {
                voice_slot: VoiceSlotKind::Gravity,
                freqs_hz,
                gain_db,
                ..
            } => Some((freqs_hz.len(), *gain_db)),
            _ => None,
        })
        .collect();

    assert_eq!(kill_gestures.len(), 3, "x=1, x=3, x=9 -> 3 unified gestures");
    assert!(kill_gestures[0].0 < kill_gestures[1].0 && kill_gestures[1].0 < kill_gestures[2].0);
    assert!(kill_gestures[0].1 < kill_gestures[1].1 && kill_gestures[1].1 < kill_gestures[2].1);
    assert!(kill_gestures[2].1 <= 3.81, "never exceeds +3.8 dB comfort cap");

    // Gradual physiological recovery returns cleanly to Flow after calm beats
    assert_eq!(engine.pulse.phase, LifecyclePhase::Flow);
}

#[test]
fn trace_03_escalation_and_blocked_backoff_duck_and_restore_mist() {
    let (engine, backend) = replay_trace(
        "chamber-orchestra",
        "03-escalation-and-blocked.jsonl",
        Scope::Swarm,
        6_000,
    );

    let ducked = backend.events.iter().any(|(_, c)| {
        matches!(c, RenderCommand::SetMistDucking { duck_db, .. } if *duck_db <= -7.9)
    });
    let restored = backend.events.iter().any(|(_, c)| {
        matches!(c, RenderCommand::SetMistDucking { duck_db, .. } if *duck_db == 0.0)
    });
    let blocked_cues = backend
        .events
        .iter()
        .filter(|(_, c)| {
            matches!(
                c,
                RenderCommand::PlayGesture {
                    voice_slot: VoiceSlotKind::Blocked,
                    ..
                }
            )
        })
        .count();

    assert!(ducked && restored);
    assert!(blocked_cues >= 2, "initial blocked Gsus4 + 4s backoff reminder");
    assert_eq!(engine.pulse.phase, LifecyclePhase::Dormant);
}

#[test]
fn trace_04_multi_swarm_competing_signals_stagger_without_clash() {
    let (_, backend) = replay_trace(
        "chamber-orchestra",
        "04-multi-swarm-collision.jsonl",
        Scope::MultiSwarm,
        3_000,
    );

    // Multi-Swarm uses deep 48 Hz hall bass body
    let has_48hz = backend.events.iter().any(|(_, c)| {
        matches!(c, RenderCommand::PlayHeartbeat { body_hz, .. } if (*body_hz - 48.0).abs() < 0.01)
    });
    assert!(has_48hz);

    // Extract foreground gestures after startup: Gravity (Killed) MUST precede Milestone (Completed +1 beat)
    let slots: Vec<VoiceSlotKind> = backend
        .events
        .iter()
        .filter_map(|(_, c)| match c {
            RenderCommand::PlayGesture { voice_slot, .. } => Some(*voice_slot),
            _ => None,
        })
        .collect();
    let kill_pos = slots
        .iter()
        .position(|s| *s == VoiceSlotKind::Gravity)
        .expect("kill gesture");
    let done_pos = slots
        .iter()
        .position(|s| *s == VoiceSlotKind::Milestone)
        .expect("staggered milestone gesture");
    assert!(kill_pos < done_pos, "Killed owns Lub; Completed staggers +1 beat");
}

#[test]
fn fluid_adapter_adapts_plucked_harp_differently_from_bowed_strings() {
    let (_, bowed) = replay_trace(
        "chamber-orchestra",
        "02-proportional-kill-window.jsonl",
        Scope::Swarm,
        1_000,
    );
    let (_, plucked) = replay_trace(
        "concert-harp-marimba",
        "02-proportional-kill-window.jsonl",
        Scope::Swarm,
        1_000,
    );

    let bowed_wet = bowed
        .events
        .iter()
        .find_map(|(_, c)| match c {
            RenderCommand::PlayGesture { wet_send, .. } => Some(*wet_send),
            _ => None,
        })
        .unwrap();
    let plucked_wet = plucked
        .events
        .iter()
        .find_map(|(_, c)| match c {
            RenderCommand::PlayGesture { wet_send, .. } => Some(*wet_send),
            _ => None,
        })
        .unwrap();
    assert!(
        plucked_wet > bowed_wet,
        "PluckedDecay fluidly boosts hall wet tail ({plucked_wet} > {bowed_wet})"
    );
}

#[test]
fn custom_harness_signal_and_multi_harness_focus_isolation() {
    let pack = load_soundpack("chamber-orchestra");
    let mut engine = EngineCore::new(pack, Scope::Swarm).unwrap();

    let harness_path = repo_root().join("integrations/antigravity/harness.toml");
    let manifest: HarnessManifest =
        toml::from_str(&fs::read_to_string(harness_path).unwrap()).unwrap();
    engine.register_harness(manifest).unwrap();

    engine.apply_workspace_overlay(
        "antigravity:proj-a",
        WorkspaceOverlay {
            window_ms: Some(1100),
            root_midi: Some(62), // D Major for proj-a only
            mist_enabled: Some(true),
        },
    );
    engine.focus_scope(Some("antigravity:proj-a".to_string()));

    // Unfocused harness signal should dim into Distant Mist, not foreground!
    engine.ingest(OrchestraSignal {
        schema_version: "1.0".into(),
        t_ms: 0,
        scope: Scope::Single,
        scope_id: "vscode:proj-b".into(),
        source_id: "worker-b".into(),
        salience: Salience::ForegroundKey,
        signal_type: SignalType::AgentCompleted,
        count: 1,
        pan_hint: 0.4,
        scope_idle: false,
        reason: None,
    });
    let cmds_b = engine.tick(0);
    assert!(cmds_b.iter().any(|c| matches!(c, RenderCommand::PlayMist { .. })));
    assert!(!cmds_b.iter().any(|c| matches!(c, RenderCommand::PlayGesture { .. })));

    // Focused harness custom Bounded Musical Intent plays cleanly in foreground!
    engine.ingest(OrchestraSignal {
        schema_version: "1.0".into(),
        t_ms: 100,
        scope: Scope::Swarm,
        scope_id: "antigravity:proj-a".into(),
        source_id: "verifier".into(),
        salience: Salience::ForegroundKey,
        signal_type: SignalType::Custom("antigravity.swarm_wave_merged".into()),
        count: 4,
        pan_hint: 0.0,
        scope_idle: false,
        reason: None,
    });
    let cmds_a = engine.tick(100);
    assert!(cmds_a.iter().any(|c| matches!(
        c,
        RenderCommand::PlayGesture {
            voice_slot: VoiceSlotKind::Startup,
            ..
        }
    )));
}

#[test]
fn bit_exact_determinism_across_all_soundpacks() {
    for pack_id in [
        "chamber-orchestra",
        "concert-harp-marimba",
        "warm-analog-ambient",
    ] {
        let (_, run_a) = replay_trace(
            pack_id,
            "02-proportional-kill-window.jsonl",
            Scope::Swarm,
            4_000,
        );
        let (_, run_b) = replay_trace(
            pack_id,
            "02-proportional-kill-window.jsonl",
            Scope::Swarm,
            4_000,
        );
        assert_eq!(run_a.events, run_b.events, "Bit-exact determinism for {pack_id}");
    }
}

#[test]
fn holding_tint_fires_on_fourth_lub_and_resolves_cleanly_on_attention_resolved() {
    let pack = load_soundpack("chamber-orchestra");
    let mut engine = EngineCore::new(pack, Scope::Swarm).unwrap();
    let mut backend = RecordingBackend::default();

    engine.ingest(OrchestraSignal {
        schema_version: "1.0".into(),
        t_ms: 0,
        scope: Scope::Swarm,
        scope_id: "hold-test".into(),
        source_id: "worker-1".into(),
        salience: Salience::ForegroundKey,
        signal_type: SignalType::Blocked,
        count: 1,
        pan_hint: -0.2,
        scope_idle: false,
        reason: Some("awaiting approval".into()),
    });

    // Advance 6.5 seconds (>= 4 patient 0.75x beats) so the 4th-beat tint fires
    for t in (0..=6_500).step_by(50) {
        engine.tick_into(t, &mut backend);
    }
    assert_eq!(engine.pulse.holding, orchestra_protocol::HoldingKind::Blocked);

    let tint_count = backend
        .events
        .iter()
        .filter(|(_, c)| {
            matches!(
                c,
                RenderCommand::PlayHoldingTint {
                    kind: orchestra_protocol::HoldingKind::Blocked,
                    ..
                }
            )
        })
        .count();
    assert!(tint_count >= 1, "expected 4th-beat PlayHoldingTint while blocked");

    // Emit AttentionResolved -> holding clears and phase returns to Flow
    engine.ingest(OrchestraSignal {
        schema_version: "1.0".into(),
        t_ms: 6_600,
        scope: Scope::Swarm,
        scope_id: "hold-test".into(),
        source_id: "worker-1".into(),
        salience: Salience::ForegroundKey,
        signal_type: SignalType::AttentionResolved,
        count: 1,
        pan_hint: 0.0,
        scope_idle: false,
        reason: Some("approved".into()),
    });
    for t in (6_600..=8_500).step_by(50) {
        engine.tick_into(t, &mut backend);
    }

    assert_eq!(engine.pulse.holding, orchestra_protocol::HoldingKind::None);
    assert_eq!(engine.pulse.phase, LifecyclePhase::Flow);
}

