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
            "--help" | "-h" => {
                println!(
                    "orchestra-hook --harness antigravity --event <Event> [--addr 127.0.0.1:19420] [--policy path] [--dry-run]"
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
            emit_udp_fire_and_forget(&sig, &udp_addr);
        }
    }

    // Strict Antigravity camelCase protojson contract: emit empty valid JSON object on stdout.
    println!("{{}}");
}
