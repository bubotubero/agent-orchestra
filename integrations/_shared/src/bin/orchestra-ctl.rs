//! CLI + MCP stdio control bridge (`orchestra-ctl`) for Agent Orchestra (`127.0.0.1:19420`).
//!
//! Usage:
//! - CLI: `orchestra-ctl status | volume <0..1.5> | mute | unmute | pack <id> | scope <single|swarm|multi_swarm> | window <ms> | focus <id|all> | key <midi> | mist <on|off> | ack`
//! - MCP stdio server: `orchestra-ctl --mcp`

use serde_json::{Value, json};
use std::env;
use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const DEFAULT_ADDR: &str = "127.0.0.1:19420";
const MIXER_HTML: &str = include_str!("../../../antigravity/ui/mixer.html");

fn main() {
    let mut addr = env::var("ORCHESTRA_ADDR").unwrap_or_else(|_| DEFAULT_ADDR.to_string());
    let mut args: Vec<String> = env::args().skip(1).collect();

    if let Some(pos) = args.iter().position(|a| a == "--addr")
        && pos + 1 < args.len()
    {
        addr = args[pos + 1].clone();
        args.drain(pos..=pos + 1);
    }

    if args.first().map(String::as_str) == Some("--mcp") {
        run_mcp_stdio(&addr);
        return;
    }

    if args.is_empty() || matches!(args[0].as_str(), "--help" | "-h") {
        print_help();
        return;
    }

    if matches!(args[0].as_str(), "--version" | "-V") {
        println!("orchestra-ctl {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let res = match args[0].as_str() {
        "status" => http_request(&addr, "GET", "/v1/status", None),
        "soundpacks" => http_request(&addr, "GET", "/v1/soundpacks", None),
        "volume" => {
            let v: f32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| fatal("usage: orchestra-ctl volume <0.0..1.5>"));
            post_control(&addr, json!({ "action": "set_mix", "master_gain": v }))
        }
        "mute" => post_control(&addr, json!({ "action": "set_mix", "muted": true })),
        "unmute" => post_control(&addr, json!({ "action": "set_mix", "muted": false })),
        "mix" => {
            let mut payload = serde_json::Map::new();
            payload.insert("action".into(), json!("set_mix"));
            let mut i = 1;
            while i + 1 < args.len() {
                let val: f32 = args[i + 1]
                    .parse()
                    .unwrap_or_else(|_| fatal("invalid float for mix flag"));
                match args[i].as_str() {
                    "--master" => {
                        payload.insert("master_gain".into(), json!(val));
                    }
                    "--heartbeat" => {
                        payload.insert("heartbeat_gain".into(), json!(val));
                    }
                    "--foreground" => {
                        payload.insert("foreground_gain".into(), json!(val));
                    }
                    "--mist" => {
                        payload.insert("mist_gain".into(), json!(val));
                    }
                    other => fatal(&format!("unknown mix flag: {other}")),
                }
                i += 2;
            }
            post_control(&addr, Value::Object(payload))
        }
        "pack" => {
            let id = args
                .get(1)
                .unwrap_or_else(|| fatal("usage: orchestra-ctl pack <id>"));
            post_control(&addr, json!({ "action": "set_soundpack_id", "id": id }))
        }
        "scope" => {
            let scope = args
                .get(1)
                .unwrap_or_else(|| fatal("usage: orchestra-ctl scope <single|swarm|multi_swarm>"));
            post_control(&addr, json!({ "action": "set_scope", "scope": scope, "window_ms": null }))
        }
        "window" => {
            let ms: u32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| fatal("usage: orchestra-ctl window <150..3000>"));
            post_control(&addr, json!({ "action": "set_window", "window_ms": ms }))
        }
        "focus" => {
            let scope = args.get(1).map(String::as_str).unwrap_or("all");
            let scope_id = if scope == "all" || scope == "none" {
                Value::Null
            } else {
                Value::String(scope.to_string())
            };
            post_control(&addr, json!({ "action": "focus_scope", "scope_id": scope_id }))
        }
        "key" => {
            let midi: i32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| fatal("usage: orchestra-ctl key <36..84>"));
            post_control(&addr, json!({ "action": "set_root_midi", "root_midi": midi }))
        }
        "mist" => {
            let on = match args.get(1).map(String::as_str) {
                Some("on") | Some("true") | Some("1") => true,
                Some("off") | Some("false") | Some("0") => false,
                _ => fatal("usage: orchestra-ctl mist <on|off>"),
            };
            post_control(
                &addr,
                json!({ "action": "set_mist_enabled", "scope_id": null, "enabled": on }),
            )
        }
        "ack" => post_control(&addr, json!({ "action": "ack_distress" })),
        other => fatal(&format!("unknown command: {other}")),
    };

    match res {
        Ok(body) => println!("{body}"),
        Err(e) => fatal(&e),
    }
}

fn print_help() {
    println!(
        "orchestra-ctl [--addr 127.0.0.1:19420] <command>\n\
         Commands:\n  \
           status | soundpacks\n  \
           volume <0.0..1.5> | mute | unmute\n  \
           mix [--master X] [--heartbeat X] [--foreground X] [--mist X]\n  \
           pack <chamber-orchestra|concert-harp-marimba|warm-analog-ambient>\n  \
           scope <single|swarm|multi_swarm> | window <150..3000>\n  \
           focus <scope_id|all> | key <midi> | mist <on|off> | ack\n  \
           --mcp (run stdio MCP server)"
    );
}

fn fatal(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1);
}

fn post_control(addr: &str, payload: Value) -> Result<String, String> {
    http_request(addr, "POST", "/v1/control", Some(&payload.to_string()))
}

fn http_request(addr: &str, method: &str, path: &str, body: Option<&str>) -> Result<String, String> {
    let mut stream = TcpStream::connect(addr)
        .map_err(|e| format!("orchestra-daemon unreachable at {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let body_str = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\n\
         Host: {addr}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n{body_str}",
        body_str.len()
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("write error: {e}"))?;
    stream.flush().map_err(|e| format!("flush error: {e}"))?;

    let mut resp = String::new();
    stream
        .read_to_string(&mut resp)
        .map_err(|e| format!("read error: {e}"))?;
    let (_, resp_body) = resp
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response".to_string())?;
    Ok(resp_body.to_string())
}

fn run_mcp_stdio(addr: &str) {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let Some(id) = req.get("id").cloned() else {
            // JSON-RPC notification (no id -> no response)
            continue;
        };
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);
        let resp = handle_mcp_request(addr, id, method, params);
        let _ = writeln!(stdout, "{resp}");
        let _ = stdout.flush();
    }
}

fn handle_mcp_request(addr: &str, id: Value, method: &str, params: Value) -> Value {
    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {},
                    "resources": {}
                },
                "serverInfo": {
                    "name": "agent-orchestra",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "tools": [
                    {
                        "name": "orchestra_get_status",
                        "description": "Read current Agent Orchestra status, phase, BPM, active voices, soundpack, and mixer levels.",
                        "inputSchema": { "type": "object", "properties": {} }
                    },
                    {
                        "name": "orchestra_set_volume",
                        "description": "Set master output volume (0.0 to 1.5, where 1.0 is 100%).",
                        "inputSchema": {
                            "type": "object",
                            "required": ["master_gain"],
                            "properties": {
                                "master_gain": { "type": "number", "minimum": 0.0, "maximum": 1.5 }
                            }
                        }
                    },
                    {
                        "name": "orchestra_mute",
                        "description": "Mute or unmute Agent Orchestra audio output.",
                        "inputSchema": {
                            "type": "object",
                            "required": ["muted"],
                            "properties": { "muted": { "type": "boolean" } }
                        }
                    },
                    {
                        "name": "orchestra_set_mix",
                        "description": "Adjust individual 3-layer mixer gains (heartbeat, foreground key cues, distant mist).",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "master_gain": { "type": "number", "minimum": 0.0, "maximum": 1.5 },
                                "muted": { "type": "boolean" },
                                "heartbeat_gain": { "type": "number", "minimum": 0.0, "maximum": 1.5 },
                                "foreground_gain": { "type": "number", "minimum": 0.0, "maximum": 1.5 },
                                "mist_gain": { "type": "number", "minimum": 0.0, "maximum": 1.0 }
                            }
                        }
                    },
                    {
                        "name": "orchestra_set_soundpack",
                        "description": "Switch active soundpack (chamber-orchestra, concert-harp-marimba, warm-analog-ambient).",
                        "inputSchema": {
                            "type": "object",
                            "required": ["id"],
                            "properties": { "id": { "type": "string" } }
                        }
                    },
                    {
                        "name": "orchestra_set_scope",
                        "description": "Set listening scope (single, swarm, multi_swarm) and optional window_ms.",
                        "inputSchema": {
                            "type": "object",
                            "required": ["scope"],
                            "properties": {
                                "scope": { "type": "string", "enum": ["single", "swarm", "multi_swarm"] },
                                "window_ms": { "type": "integer", "minimum": 150, "maximum": 3000 }
                            }
                        }
                    },
                    {
                        "name": "orchestra_focus_scope",
                        "description": "Solo one workspace scope_id (or pass null to restore rollup across all scopes).",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "scope_id": { "type": ["string", "null"] } }
                        }
                    },
                    {
                        "name": "orchestra_ack_distress",
                        "description": "Acknowledge/resolve active Phase 4/5 holding or distress cues.",
                        "inputSchema": { "type": "object", "properties": {} }
                    }
                ]
            }
        }),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let res = match name {
                "orchestra_get_status" => http_request(addr, "GET", "/v1/status", None),
                "orchestra_set_volume" => post_control(
                    addr,
                    json!({ "action": "set_mix", "master_gain": args.get("master_gain") }),
                ),
                "orchestra_mute" => post_control(
                    addr,
                    json!({ "action": "set_mix", "muted": args.get("muted") }),
                ),
                "orchestra_set_mix" => {
                    let mut map = args.as_object().cloned().unwrap_or_default();
                    map.insert("action".into(), json!("set_mix"));
                    post_control(addr, Value::Object(map))
                }
                "orchestra_set_soundpack" => post_control(
                    addr,
                    json!({ "action": "set_soundpack_id", "id": args.get("id") }),
                ),
                "orchestra_set_scope" => post_control(
                    addr,
                    json!({
                        "action": "set_scope",
                        "scope": args.get("scope"),
                        "window_ms": args.get("window_ms")
                    }),
                ),
                "orchestra_focus_scope" => post_control(
                    addr,
                    json!({ "action": "focus_scope", "scope_id": args.get("scope_id") }),
                ),
                "orchestra_ack_distress" => {
                    post_control(addr, json!({ "action": "ack_distress" }))
                }
                other => Err(format!("unknown tool: {other}")),
            };
            match res {
                Ok(txt) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "content": [{ "type": "text", "text": txt }] }
                }),
                Err(err) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "isError": true, "content": [{ "type": "text", "text": err }] }
                }),
            }
        }
        "resources/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "resources": [
                    {
                        "uri": "ui://agent-orchestra/mixer",
                        "name": "Agent Orchestra Side-Panel Mixer",
                        "description": "Live 3-layer mixer, master volume, mute, soundpack, and scope controls.",
                        "mimeType": "text/html"
                    }
                ]
            }
        }),
        "resources/read" => {
            let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
            if uri == "ui://agent-orchestra/mixer" {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "contents": [{
                            "uri": uri,
                            "mimeType": "text/html",
                            "text": MIXER_HTML
                        }]
                    }
                })
            } else {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32602, "message": format!("unknown resource: {uri}") }
                })
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("method not found: {method}") }
        }),
    }
}
