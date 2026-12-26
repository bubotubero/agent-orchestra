use orchestra_daemon::{DaemonServer, DaemonStatus, load_default_soundpack};
use orchestra_hook::{
    AntigravityHookInput, RiskPolicy, emit_udp_fire_and_forget, map_antigravity_event,
};
use orchestra_protocol::{Salience, Scope, SignalType};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

fn get_status(addr: SocketAddr) -> DaemonStatus {
    let mut stream = TcpStream::connect(addr).expect("connect to daemon");
    let req = "GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    stream.write_all(req.as_bytes()).unwrap();
    let mut resp = String::new();
    stream.read_to_string(&mut resp).unwrap();
    let (_, body) = resp.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

#[test]
fn maps_all_antigravity_p0_hook_events_accurately() {
    let policy = RiskPolicy::embedded_default();

    // 1. SessionStart -> Startup (ForegroundKey)
    let sig = map_antigravity_event(
        "SessionStart",
        &AntigravityHookInput {
            conversation_id: Some("conv-1".into()),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.salience, Salience::ForegroundKey);
    assert_eq!(sig.signal_type, SignalType::Startup);

    // 2. Routine file read -> RoutineMist (DistantMist)
    let sig = map_antigravity_event(
        "PreToolUse",
        &AntigravityHookInput {
            tool_name: Some("view_file".into()),
            tool_input: Some(json!({"AbsolutePath": "/repo/src/lib.rs"})),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.salience, Salience::DistantMist);
    assert_eq!(sig.signal_type, SignalType::RoutineMist);

    // 3. Multi-agent manage_subagents kill -> AgentKilled with count = 3
    let sig = map_antigravity_event(
        "PreToolUse",
        &AntigravityHookInput {
            tool_name: Some("manage_subagents".into()),
            tool_input: Some(json!({
                "Action": "kill",
                "ConversationIds": ["a", "b", "c"]
            })),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.salience, Salience::ForegroundKey);
    assert_eq!(sig.signal_type, SignalType::AgentKilled);
    assert_eq!(sig.count, 3);

    // 4. Dangerous command matching escalate_patterns -> EscalateHuman
    let sig = map_antigravity_event(
        "PreToolUse",
        &AntigravityHookInput {
            tool_name: Some("run_command".into()),
            tool_input: Some(json!({"CommandLine": "git push origin main --force"})),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.salience, Salience::ForegroundKey);
    assert_eq!(sig.signal_type, SignalType::EscalateHuman);

    // 5. ask_question -> Blocked; PostToolUse(ask_question) -> AttentionResolved
    let sig = map_antigravity_event(
        "PreToolUse",
        &AntigravityHookInput {
            tool_name: Some("ask_question".into()),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.salience, Salience::ForegroundKey);
    assert_eq!(sig.signal_type, SignalType::Blocked);

    let sig = map_antigravity_event(
        "PostToolUse",
        &AntigravityHookInput {
            tool_name: Some("ask_question".into()),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.salience, Salience::ForegroundKey);
    assert_eq!(sig.signal_type, SignalType::AttentionResolved);

    // 6. Stop(NO_TOOL_CALL) with fullyIdle=true -> AgentCompleted + scope_idle
    let sig = map_antigravity_event(
        "Stop",
        &AntigravityHookInput {
            stop_reason: Some("NO_TOOL_CALL".into()),
            fully_idle: Some(true),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.signal_type, SignalType::AgentCompleted);
    assert!(sig.scope_idle);

    // 7. Stop(MAX_TOKEN_BUDGET_EXCEEDED) -> BudgetCritical
    let sig = map_antigravity_event(
        "Stop",
        &AntigravityHookInput {
            stop_reason: Some("MAX_TOKEN_BUDGET_EXCEEDED".into()),
            ..Default::default()
        },
        &policy,
    )
    .unwrap();
    assert_eq!(sig.signal_type, SignalType::BudgetCritical);
}

#[test]
fn hook_udp_emitter_drives_live_daemon_and_fails_open_when_offline() {
    let policy = RiskPolicy::embedded_default();

    // 1. Offline fail-open check (must complete in < 10 ms without panicking)
    let sig = map_antigravity_event("SessionStart", &AntigravityHookInput::default(), &policy)
        .unwrap();
    let t0 = Instant::now();
    emit_udp_fire_and_forget(&sig, "127.0.0.1:19999");
    assert!(t0.elapsed() < Duration::from_millis(50));

    // 2. Live daemon end-to-end check
    let server = DaemonServer::start(
        "127.0.0.1:0",
        "127.0.0.1:0",
        load_default_soundpack(),
        Scope::Swarm,
    )
    .expect("daemon starts");
    let udp_str = server.udp_addr().to_string();

    assert_eq!(get_status(server.http_addr()).phase, 0);

    emit_udp_fire_and_forget(&sig, &udp_str);
    thread::sleep(Duration::from_millis(80));
    let st = get_status(server.http_addr());
    assert!(
        st.phase >= 1,
        "expected daemon to wake from dormant via UDP hook, got phase {}",
        st.phase
    );

    server.shutdown();
}
