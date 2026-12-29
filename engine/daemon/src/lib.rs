//! Cross-platform `127.0.0.1:19420` loopback HTTP + UDP daemon (`orchestra-daemon`).
//!
//! Pure sound engine host: zero knowledge of AI harnesses, IDEs, or shells.

use orchestra_core::EngineCore;
use orchestra_dsp::{DEFAULT_SAMPLE_RATE, DspRenderer, LayerMixerLevels};
use orchestra_protocol::{
    HarnessManifest, HoldingKind, LifecyclePhase, OrchestraSignal, Salience, ScaleMode, Scope,
    SignalType, SoundpackManifest,
};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const DEFAULT_HTTP_ADDR: &str = "127.0.0.1:19420";
pub const DEFAULT_UDP_ADDR: &str = "127.0.0.1:19420";

/// Embedded default soundpack so the daemon can always boot with zero external files.
pub const EMBEDDED_CHAMBER_SOUNDPACK: &str =
    include_str!("../../soundpacks/chamber-orchestra/soundpack.toml");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub scope: Scope,
    pub scale_mode: ScaleMode,
    pub agent_count: u32,
    pub holding_count: usize,
    pub norm_density: f32,
    pub phase: u8,
    pub holding: HoldingKind,
    pub effective_bpm: f32,
    pub window_ms: u32,
    pub soundpack_id: String,
    pub focused_scope_id: Option<String>,
    pub active_voices: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ControlCommand {
    SetScope {
        scope: Scope,
        window_ms: Option<u32>,
    },
    SetAgentCount {
        count: u32,
    },
    SetWindow {
        window_ms: u32,
    },
    FocusScope {
        scope_id: Option<String>,
    },
    SetMix {
        heartbeat_gain: Option<f32>,
        foreground_gain: Option<f32>,
        mist_gain: Option<f32>,
    },
    SetSoundpack {
        manifest: Box<SoundpackManifest>,
    },
    AckDistress,
}

enum AudioSink {
    Headless(Box<DspRenderer>),
    #[cfg(feature = "native-audio")]
    Native {
        output: Box<orchestra_dsp::output::NativeAudioOutput>,
        levels: LayerMixerLevels,
    },
}

impl AudioSink {
    fn total_voice_count(&self) -> usize {
        match self {
            AudioSink::Headless(dsp) => dsp.total_voice_count(),
            #[cfg(feature = "native-audio")]
            AudioSink::Native { output, .. } => output.total_voice_count(),
        }
    }

    fn levels(&self) -> LayerMixerLevels {
        match self {
            AudioSink::Headless(dsp) => dsp.levels,
            #[cfg(feature = "native-audio")]
            AudioSink::Native { levels, .. } => *levels,
        }
    }

    fn set_levels(&mut self, next: LayerMixerLevels) {
        match self {
            AudioSink::Headless(dsp) => dsp.levels = next,
            #[cfg(feature = "native-audio")]
            AudioSink::Native { output, levels } => {
                *levels = next;
                output.set_levels(next);
            }
        }
    }

    fn set_soundpack(&mut self, pack: SoundpackManifest) {
        match self {
            AudioSink::Headless(dsp) => dsp.set_soundpack(pack),
            #[cfg(feature = "native-audio")]
            AudioSink::Native { output, .. } => output.set_soundpack(pack),
        }
    }
}

struct SharedState {
    started: Instant,
    core: EngineCore,
    sink: AudioSink,
}

impl SharedState {
    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Stamps incoming live signals onto the daemon's monotonic clock so Unix-epoch
    /// timestamps from external hooks align with `EngineCore::tick(now_ms)`.
    fn ingest_live(&mut self, mut sig: OrchestraSignal) {
        sig.t_ms = self.now_ms();
        self.core.ingest(sig);
    }

    fn status(&self) -> DaemonStatus {
        DaemonStatus {
            scope: self.core.pulse.scope,
            scale_mode: self.core.pulse.scale_mode,
            agent_count: self.core.pulse.agent_count,
            holding_count: self.core.holding_count(),
            norm_density: (self.core.pulse.norm_density * 1000.0).round() / 1000.0,
            phase: self.core.pulse.phase.as_u8(),
            holding: self.core.pulse.holding,
            effective_bpm: (self.core.pulse.effective_bpm() * 10.0).round() / 10.0,
            window_ms: self.core.pulse.window_ms,
            soundpack_id: self.core.soundpack.id.clone(),
            focused_scope_id: self.core.focused_scope_id.clone(),
            active_voices: self.sink.total_voice_count(),
        }
    }
}

/// Running loopback daemon handle exposing HTTP + UDP addresses and clean shutdown.
pub struct DaemonServer {
    http_addr: SocketAddr,
    udp_addr: SocketAddr,
    audio_description: String,
    shutdown: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl DaemonServer {
    /// Starts the daemon in headless mode (used by tests and `--headless`).
    pub fn start(
        http_bind: &str,
        udp_bind: &str,
        soundpack: SoundpackManifest,
        initial_scope: Scope,
    ) -> Result<Self, String> {
        Self::start_with_options(http_bind, udp_bind, soundpack, initial_scope, true)
    }

    /// Starts HTTP, UDP, and deterministic 20 ms tick/DSP loops.
    /// When `headless == false` and built with `--features native-audio`, opens the OS
    /// default speaker device via `cpal` (falling back gracefully to headless on error).
    pub fn start_with_options(
        http_bind: &str,
        udp_bind: &str,
        soundpack: SoundpackManifest,
        initial_scope: Scope,
        headless: bool,
    ) -> Result<Self, String> {
        let core = EngineCore::new(soundpack.clone(), initial_scope)
            .map_err(|e| format!("invalid soundpack: {e}"))?;

        let (sink, audio_description) = init_audio_sink(soundpack, headless);

        let tcp = TcpListener::bind(http_bind)
            .map_err(|e| format!("failed to bind HTTP {http_bind}: {e}"))?;
        tcp.set_nonblocking(true)
            .map_err(|e| format!("failed to set HTTP nonblocking: {e}"))?;
        let http_addr = tcp.local_addr().map_err(|e| e.to_string())?;

        let udp = UdpSocket::bind(udp_bind)
            .map_err(|e| format!("failed to bind UDP {udp_bind}: {e}"))?;
        udp.set_nonblocking(true)
            .map_err(|e| format!("failed to set UDP nonblocking: {e}"))?;
        let udp_addr = udp.local_addr().map_err(|e| e.to_string())?;

        let state = Arc::new(Mutex::new(SharedState {
            started: Instant::now(),
            core,
            sink,
        }));
        let shutdown = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::with_capacity(3);

        // 1. HTTP loopback thread
        {
            let state = Arc::clone(&state);
            let shutdown = Arc::clone(&shutdown);
            threads.push(thread::spawn(move || {
                while !shutdown.load(Ordering::Relaxed) {
                    match tcp.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                            handle_http_connection(stream, &state);
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(10));
                        }
                    }
                }
            }));
        }

        // 2. UDP fire-and-forget signal ingest thread (<2 ms hook emitter target)
        {
            let state = Arc::clone(&state);
            let shutdown = Arc::clone(&shutdown);
            threads.push(thread::spawn(move || {
                let mut buf = [0u8; 8192];
                while !shutdown.load(Ordering::Relaxed) {
                    match udp.recv_from(&mut buf) {
                        Ok((n, _)) => {
                            if let Ok(sig) = serde_json::from_slice::<OrchestraSignal>(&buf[..n])
                                && let Ok(mut guard) = state.lock()
                            {
                                guard.ingest_live(sig);
                            }
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(10));
                        }
                    }
                }
            }));
        }

        // 3. 20 ms deterministic engine tick + DSP dispatch loop
        {
            let state = Arc::clone(&state);
            let shutdown = Arc::clone(&shutdown);
            threads.push(thread::spawn(move || {
                let frames_per_tick = (DEFAULT_SAMPLE_RATE as usize * 20) / 1000;
                let mut pcm = vec![0.0f32; frames_per_tick * 2];
                while !shutdown.load(Ordering::Relaxed) {
                    if let Ok(mut guard) = state.lock() {
                        let now_ms = guard.now_ms();
                        let SharedState { core, sink, .. } = &mut *guard;
                        match sink {
                            AudioSink::Headless(dsp) => {
                                core.tick_into(now_ms, dsp.as_mut());
                                dsp.render_interleaved(&mut pcm);
                            }
                            #[cfg(feature = "native-audio")]
                            AudioSink::Native { output, .. } => {
                                let cmds = core.tick(now_ms);
                                output.push_commands(cmds);
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(20));
                }
            }));
        }

        Ok(Self {
            http_addr,
            udp_addr,
            audio_description,
            shutdown,
            threads,
        })
    }

    pub fn http_addr(&self) -> SocketAddr {
        self.http_addr
    }

    pub fn udp_addr(&self) -> SocketAddr {
        self.udp_addr
    }

    pub fn audio_description(&self) -> &str {
        &self.audio_description
    }

    pub fn shutdown(mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}

fn init_audio_sink(soundpack: SoundpackManifest, headless: bool) -> (AudioSink, String) {
    #[cfg(feature = "native-audio")]
    if !headless {
        let levels = LayerMixerLevels::default();
        match orchestra_dsp::output::NativeAudioOutput::try_start(soundpack.clone(), levels) {
            Ok(output) => {
                let desc = format!(
                    "native ({}, {} Hz, {} ch)",
                    output.info.device_name, output.info.sample_rate, output.info.channels
                );
                return (
                    AudioSink::Native {
                        output: Box::new(output),
                        levels,
                    },
                    desc,
                );
            }
            Err(err) => {
                eprintln!(
                    "orchestra-daemon: native audio unavailable ({err}); falling back to headless"
                );
            }
        }
    }
    let _ = headless;
    (
        AudioSink::Headless(Box::new(DspRenderer::new(soundpack, DEFAULT_SAMPLE_RATE))),
        "headless".to_string(),
    )
}

impl Drop for DaemonServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}

pub fn load_default_soundpack() -> SoundpackManifest {
    toml::from_str(EMBEDDED_CHAMBER_SOUNDPACK)
        .expect("embedded chamber-orchestra soundpack must parse")
}

fn handle_http_connection(mut stream: TcpStream, state: &Arc<Mutex<SharedState>>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        write_json(&mut stream, 400, r#"{"error":"malformed request"}"#);
        return;
    }
    let method = parts[0];
    let path = parts[1].split('?').next().unwrap_or(parts[1]);

    let mut content_length = 0usize;
    let mut content_type = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("content-type") {
                content_type = v.trim().to_ascii_lowercase();
            }
        }
    }

    if content_length > 262_144 {
        write_json(&mut stream, 413, r#"{"error":"payload too large"}"#);
        return;
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        write_json(&mut stream, 400, r#"{"error":"incomplete body"}"#);
        return;
    }

    match (method, path) {
        ("GET", "/health") => {
            write_json(&mut stream, 200, r#"{"status":"ok"}"#);
        }
        ("GET", "/v1/status") => match state.lock() {
            Ok(guard) => {
                let json = serde_json::to_string(&guard.status()).unwrap_or_default();
                write_json(&mut stream, 200, &json);
            }
            Err(_) => write_json(&mut stream, 500, r#"{"error":"lock poisoned"}"#),
        },
        ("POST", "/v1/signals") => match serde_json::from_slice::<OrchestraSignal>(&body) {
            Ok(sig) => match state.lock() {
                Ok(mut guard) => {
                    guard.ingest_live(sig);
                    write_json(&mut stream, 200, r#"{"ok":true}"#);
                }
                Err(_) => write_json(&mut stream, 500, r#"{"error":"lock poisoned"}"#),
            },
            Err(e) => {
                let msg = serde_json::json!({ "error": format!("invalid signal: {e}") });
                write_json(&mut stream, 400, &msg.to_string());
            }
        },
        ("POST", "/v1/register") => {
            let parsed: Result<HarnessManifest, String> = if content_type.contains("toml") {
                let s = String::from_utf8_lossy(&body);
                toml::from_str(&s).map_err(|e| e.to_string())
            } else {
                serde_json::from_slice(&body).map_err(|e| e.to_string())
            };
            match parsed {
                Ok(manifest) => match state.lock() {
                    Ok(mut guard) => match guard.core.register_harness(manifest) {
                        Ok(()) => write_json(&mut stream, 200, r#"{"ok":true}"#),
                        Err(e) => {
                            let msg = serde_json::json!({ "error": e.to_string() });
                            write_json(&mut stream, 400, &msg.to_string());
                        }
                    },
                    Err(_) => write_json(&mut stream, 500, r#"{"error":"lock poisoned"}"#),
                },
                Err(e) => {
                    let msg = serde_json::json!({ "error": format!("invalid manifest: {e}") });
                    write_json(&mut stream, 400, &msg.to_string());
                }
            }
        }
        ("POST", "/v1/control") => match serde_json::from_slice::<ControlCommand>(&body) {
            Ok(cmd) => match state.lock() {
                Ok(mut guard) => {
                    let res = apply_control(&mut guard, cmd);
                    match res {
                        Ok(status) => {
                            let json = serde_json::to_string(&status).unwrap_or_default();
                            write_json(&mut stream, 200, &json);
                        }
                        Err(e) => {
                            let msg = serde_json::json!({ "error": e });
                            write_json(&mut stream, 400, &msg.to_string());
                        }
                    }
                }
                Err(_) => write_json(&mut stream, 500, r#"{"error":"lock poisoned"}"#),
            },
            Err(e) => {
                let msg = serde_json::json!({ "error": format!("invalid control command: {e}") });
                write_json(&mut stream, 400, &msg.to_string());
            }
        },
        _ => {
            write_json(&mut stream, 404, r#"{"error":"not found"}"#);
        }
    }
}

fn apply_control(state: &mut SharedState, cmd: ControlCommand) -> Result<DaemonStatus, String> {
    match cmd {
        ControlCommand::SetScope { scope, window_ms } => {
            state.core.pulse.set_scope(scope, window_ms);
        }
        ControlCommand::SetAgentCount { count } => {
            state.core.set_agent_count(count);
        }
        ControlCommand::SetWindow { window_ms } => {
            state.core.pulse.set_window_ms(window_ms);
        }
        ControlCommand::FocusScope { scope_id } => {
            state.core.focus_scope(scope_id);
        }
        ControlCommand::SetMix {
            heartbeat_gain,
            foreground_gain,
            mist_gain,
        } => {
            let cur = state.sink.levels();
            state.sink.set_levels(LayerMixerLevels {
                heartbeat_gain: heartbeat_gain.unwrap_or(cur.heartbeat_gain).clamp(0.0, 1.5),
                foreground_gain: foreground_gain
                    .unwrap_or(cur.foreground_gain)
                    .clamp(0.0, 1.5),
                mist_gain: mist_gain.unwrap_or(cur.mist_gain).clamp(0.0, 1.0),
            });
        }
        ControlCommand::SetSoundpack { manifest } => {
            let manifest = *manifest;
            state
                .core
                .set_soundpack(manifest.clone())
                .map_err(|e| e.to_string())?;
            state.sink.set_soundpack(manifest);
        }
        ControlCommand::AckDistress => {
            if state.core.pulse.phase == LifecyclePhase::Distress
                || state.core.pulse.phase == LifecyclePhase::Blocked
                || state.core.pulse.holding != HoldingKind::None
                || state.core.holding_count() > 0
            {
                let scope = state.core.pulse.scope;
                state.core.ingest(OrchestraSignal {
                    schema_version: "1.0".to_string(),
                    t_ms: 0,
                    scope,
                    scope_id: "control".to_string(),
                    source_id: "all".to_string(),
                    salience: Salience::ForegroundKey,
                    signal_type: SignalType::AttentionResolved,
                    count: 1,
                    pan_hint: 0.0,
                    scope_idle: false,
                    reason: Some("ack_distress".to_string()),
                });
            }
        }
    }
    Ok(state.status())
}

fn write_json(stream: &mut TcpStream, status_code: u16, body: &str) {
    let reason = match status_code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    };
    let resp = format!(
        "HTTP/1.1 {status_code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}
