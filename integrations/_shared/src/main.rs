use orchestra_hook::{
    AntigravityHookInput, DEFAULT_UDP_ADDR, RiskPolicy, emit_udp_fire_and_forget,
    map_antigravity_event,
};
use std::env;
use std::fs;
use std::io::{self, Read};

fn main() {
    let mut harness = "antigravity".to_string();
    let mut event = String::new();
    let mut udp_addr =
        env::var("ORCHESTRA_UDP_ADDR").unwrap_or_else(|_| DEFAULT_UDP_ADDR.to_string());
    let mut policy_path: Option<String> = None;
    let mut dry_run = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--harness" => {
                if let Some(v) = args.next() {
                    harness = v;
                }
            }
            "--event" => {
                if let Some(v) = args.next() {
                    event = v;
                }
            }
            "--addr" => {
                if let Some(v) = args.next() {
                    udp_addr = v;
                }
            }
            "--policy" => {
                policy_path = args.next();
            }
            "--dry-run" => {
                dry_run = true;
            }
            "--version" | "-V" => {
                println!("orchestra-hook {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!(
                    "orchestra-hook --harness antigravity --event <Event> [--addr 127.0.0.1:19420] [--policy path] [--dry-run] [--version]"
                );
                return;
            }
            _ => {}
        }
    }

    // Fail-open: never block or crash the AI agent if stdin is empty or malformed.
    let mut raw_stdin = String::new();
    let _ = io::stdin().read_to_string(&mut raw_stdin);
    let input: AntigravityHookInput = if raw_stdin.trim().is_empty() {
        AntigravityHookInput::default()
    } else {
        serde_json::from_str(&raw_stdin).unwrap_or_default()
    };

    let policy = policy_path
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<RiskPolicy>(&s).ok())
        .unwrap_or_else(RiskPolicy::embedded_default);

    if harness == "antigravity"
        && let Some(sig) = map_antigravity_event(&event, &input, &policy)
    {
        if dry_run {
            if let Ok(json) = serde_json::to_string(&sig) {
                println!("{json}");
                return;
            }
        } else {
            if event == "SessionStart" {
                ensure_daemon_running(&udp_addr);
            }
            emit_udp_fire_and_forget(&sig, &udp_addr);
        }
    }

    // Strict Antigravity camelCase protojson contract: emit empty valid JSON object on stdout.
    println!("{{}}");
}

/// On `SessionStart`, checks whether `orchestra-daemon` is already listening on `addr`.
/// If not, spawns the sibling `orchestra-daemon` binary detached and waits briefly for bind.
fn ensure_daemon_running(addr: &str) {
    use std::net::{SocketAddr, TcpStream};
    use std::process::{Command, Stdio};
    use std::time::Duration;

    let Ok(sock_addr) = addr.parse::<SocketAddr>() else {
        return;
    };
    if TcpStream::connect_timeout(&sock_addr, Duration::from_millis(40)).is_ok() {
        return;
    }
    let Ok(cur_exe) = env::current_exe() else {
        return;
    };
    let Some(dir) = cur_exe.parent() else {
        return;
    };
    let daemon_name = if cfg!(windows) {
        "orchestra-daemon.exe"
    } else {
        "orchestra-daemon"
    };
    let daemon_path = dir.join(daemon_name);
    if !daemon_path.is_file() {
        return;
    }

    let mut cmd = Command::new(&daemon_path);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS (0x00000008) | CREATE_NO_WINDOW (0x08000000)
        cmd.creation_flags(0x0800_0008);
    }
    if cmd.spawn().is_ok() {
        // Wait up to ~1 s on cold start so WASAPI/CoreAudio/ALSA initializes and UDP binds
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(50));
            if TcpStream::connect_timeout(&sock_addr, Duration::from_millis(25)).is_ok() {
                break;
            }
        }
    }
}
