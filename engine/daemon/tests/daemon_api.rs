use orchestra_daemon::{DaemonServer, DaemonStatus, load_default_soundpack};
use orchestra_protocol::{OrchestraSignal, Salience, Scope, SignalType};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    content_type: &str,
    body: &str,
) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).expect("connect to daemon");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).expect("write request");
    stream.flush().expect("flush request");

    let mut resp = String::new();
    stream.read_to_string(&mut resp).expect("read response");

    let (head, resp_body) = resp.split_once("\r\n\r\n").expect("valid HTTP response");
    let status_code = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .expect("HTTP status code");
    (status_code, resp_body.to_string())
}

#[test]
fn daemon_end_to_end_http_udp_register_and_control() {
    let server = DaemonServer::start(
        "127.0.0.1:0",
        "127.0.0.1:0",
        load_default_soundpack(),
        Scope::Swarm,
    )
    .expect("daemon starts cleanly");
    let http_addr = server.http_addr();
    let udp_addr = server.udp_addr();

    // 1. Health & initial dormant status
    let (code, _) = http_request(http_addr, "GET", "/health", "application/json", "");
    assert_eq!(code, 200);

    let (code, body) = http_request(http_addr, "GET", "/v1/status", "application/json", "");
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).expect("valid status JSON");
    assert_eq!(st.phase, 0);
    assert_eq!(st.window_ms, 1100);
    assert_eq!(st.soundpack_id, "chamber-orchestra");

    // 2. Register integrations/antigravity/harness.toml via POST /v1/register
    let harness_toml =
        std::fs::read_to_string(repo_root().join("integrations/antigravity/harness.toml"))
            .expect("antigravity harness.toml exists");
    let (code, _) = http_request(
        http_addr,
        "POST",
        "/v1/register",
        "application/toml",
        &harness_toml,
    );
    assert_eq!(code, 200);

    // 3. Ingest Startup signal via POST /v1/signals -> Phase 1
    let startup = OrchestraSignal {
        schema_version: "1.0.0".to_string(),
        t_ms: 0,
        scope: Scope::Swarm,
        scope_id: "swarm-demo".to_string(),
        source_id: "test-harness".to_string(),
        salience: Salience::ForegroundKey,
        signal_type: SignalType::Startup,
        count: 1,
        pan_hint: 0.0,
        scope_idle: false,
        reason: None,
    };
    let (code, _) = http_request(
        http_addr,
        "POST",
        "/v1/signals",
        "application/json",
        &serde_json::to_string(&startup).unwrap(),
    );
    assert_eq!(code, 200);

    // Wait briefly for the 20 ms ticker to flush and advance
    thread::sleep(Duration::from_millis(80));
    let (_, body) = http_request(http_addr, "GET", "/v1/status", "application/json", "");
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert!(st.phase >= 1, "expected active phase >= 1, got {}", st.phase);

    // 4. Send AgentKilled burst via fire-and-forget UDP -> transitions to Phase 5 (Distress)
    let udp_client = UdpSocket::bind("127.0.0.1:0").expect("bind udp client");
    let kill_sig = OrchestraSignal {
        schema_version: "1.0.0".to_string(),
        t_ms: 100,
        scope: Scope::Swarm,
        scope_id: "swarm-demo".to_string(),
        source_id: "test-harness".to_string(),
        salience: Salience::ForegroundKey,
        signal_type: SignalType::AgentKilled,
        count: 9,
        pan_hint: -0.35,
        scope_idle: false,
        reason: Some("runaway loop".to_string()),
    };
    let payload = serde_json::to_vec(&kill_sig).unwrap();
    udp_client.send_to(&payload, udp_addr).expect("send UDP");

    // Control API: update Window W to 150ms and focus_scope
    let (code, body) = http_request(
        http_addr,
        "POST",
        "/v1/control",
        "application/json",
        r#"{"action":"set_window","window_ms":600}"#,
    );
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert_eq!(st.window_ms, 600);

    let (code, body) = http_request(
        http_addr,
        "POST",
        "/v1/control",
        "application/json",
        r#"{"action":"focus_scope","scope_id":"swarm-demo"}"#,
    );
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert_eq!(st.focused_scope_id.as_deref(), Some("swarm-demo"));

    // Clean shutdown
    server.shutdown();
}

#[test]
fn unix_epoch_udp_signal_triggers_active_voices_immediately() {
    let server = DaemonServer::start(
        "127.0.0.1:0",
        "127.0.0.1:0",
        load_default_soundpack(),
        Scope::Swarm,
    )
    .expect("daemon starts cleanly");
    let http_addr = server.http_addr();
    let udp_addr = server.udp_addr();

    // Real-world Unix epoch ms timestamp (year 2026) sent by orchestra-hook
    let udp_client = UdpSocket::bind("127.0.0.1:0").expect("bind udp client");
    let startup = OrchestraSignal {
        schema_version: "1.0.0".to_string(),
        t_ms: 1_798_536_988_000,
        scope: Scope::Swarm,
        scope_id: "win-epoch-test".to_string(),
        source_id: "antigravity".to_string(),
        salience: Salience::ForegroundKey,
        signal_type: SignalType::Startup,
        count: 1,
        pan_hint: 0.0,
        scope_idle: false,
        reason: None,
    };
    udp_client
        .send_to(&serde_json::to_vec(&startup).unwrap(), udp_addr)
        .expect("send UDP");

    thread::sleep(Duration::from_millis(120));
    let (code, body) = http_request(http_addr, "GET", "/v1/status", "application/json", "");
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert!(st.phase >= 1, "expected active phase >= 1, got {}", st.phase);
    assert!(
        st.effective_bpm > 40.0,
        "expected live BPM > 40, got {}",
        st.effective_bpm
    );
    assert!(
        st.active_voices > 0,
        "expected active audio voices > 0 immediately after Startup, got 0"
    );

    server.shutdown();
}

#[test]
fn daemon_controls_master_mix_soundpack_id_and_websocket_stream() {
    let server = DaemonServer::start(
        "127.0.0.1:0",
        "127.0.0.1:0",
        load_default_soundpack(),
        Scope::Swarm,
    )
    .expect("daemon starts cleanly");
    let http_addr = server.http_addr();

    // 1. List soundpacks
    let (code, body) = http_request(http_addr, "GET", "/v1/soundpacks", "application/json", "");
    assert_eq!(code, 200);
    assert!(body.contains("concert-harp-marimba"));

    // 2. SetMix with master_gain & muted
    let (code, body) = http_request(
        http_addr,
        "POST",
        "/v1/control",
        "application/json",
        r#"{"action":"set_mix","master_gain":0.65,"muted":true,"mist_gain":0.4}"#,
    );
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert!((st.levels.master_gain - 0.65).abs() < 0.01);
    assert!(st.levels.muted);
    assert!((st.levels.mist_gain - 0.4).abs() < 0.01);

    // 3. SetSoundpackId, SetRootMidi, SetMistEnabled
    let (code, body) = http_request(
        http_addr,
        "POST",
        "/v1/control",
        "application/json",
        r#"{"action":"set_soundpack_id","id":"concert-harp-marimba"}"#,
    );
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert_eq!(st.soundpack_id, "concert-harp-marimba");

    let (code, body) = http_request(
        http_addr,
        "POST",
        "/v1/control",
        "application/json",
        r#"{"action":"set_root_midi","root_midi":62}"#,
    );
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert_eq!(st.root_midi, 62);

    let (code, body) = http_request(
        http_addr,
        "POST",
        "/v1/control",
        "application/json",
        r#"{"action":"set_mist_enabled","scope_id":null,"enabled":false}"#,
    );
    assert_eq!(code, 200);
    let st: DaemonStatus = serde_json::from_str(&body).unwrap();
    assert!(!st.mist_enabled);

    // 4. WebSocket /v1/stream handshake and initial StatusUpdate frame
    let mut ws = TcpStream::connect(http_addr).expect("connect ws");
    ws.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let req = "GET /v1/stream HTTP/1.1\r\n\
               Host: 127.0.0.1\r\n\
               Upgrade: websocket\r\n\
               Connection: Upgrade\r\n\
               Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
               Sec-WebSocket-Version: 13\r\n\r\n";
    ws.write_all(req.as_bytes()).unwrap();
    ws.flush().unwrap();

    let mut head_buf = [0u8; 512];
    let n = ws.read(&mut head_buf).unwrap();
    let head_str = String::from_utf8_lossy(&head_buf[..n]);
    assert!(head_str.contains("101 Switching Protocols"), "got: {head_str}");
    assert!(head_str.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));

    // Read initial StatusUpdate frame (may already be in head_buf after \r\n\r\n or next read)
    let after_headers = head_str
        .split_once("\r\n\r\n")
        .map(|(_, rest)| rest.as_bytes().to_vec())
        .unwrap_or_default();
    let mut frame_bytes = after_headers;
    if frame_bytes.len() < 10 {
        let mut more = [0u8; 1024];
        if let Ok(m) = ws.read(&mut more) {
            frame_bytes.extend_from_slice(&more[..m]);
        }
    }
    assert!(!frame_bytes.is_empty(), "expected initial WS text frame");
    assert_eq!(frame_bytes[0] & 0x0F, 0x1, "expected text frame opcode");

    server.shutdown();
}


