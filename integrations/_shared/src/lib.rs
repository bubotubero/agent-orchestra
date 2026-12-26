//! `<2 ms` harness hook mapper & non-blocking loopback emitter (`orchestra-hook`).
//!
//! Translates native AI harness hook payloads (starting with Antigravity P0 strict
//! camelCase protojson) into canonical `orchestra_protocol::OrchestraSignal` JSON
//! and emits them over loopback UDP (`127.0.0.1:19420`) without ever blocking or
//! failing the calling agent.

use orchestra_protocol::{OrchestraSignal, Salience, Scope, SignalType};
use serde::Deserialize;
use serde_json::Value;
use std::net::UdpSocket;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_UDP_ADDR: &str = "127.0.0.1:19420";
pub const EMBEDDED_RISK_POLICY: &str = include_str!("../default-risk-policy.json");

#[derive(Debug, Clone, Deserialize)]
pub struct RiskPolicy {
    #[serde(default)]
    pub enforce_gates: bool,
    #[serde(default = "default_window_ms")]
    pub window_ms: u32,
    #[serde(default)]
    pub escalate_patterns: Vec<String>,
    #[serde(default)]
    pub routine_mist_tools: Vec<String>,
}

fn default_window_ms() -> u32 {
    1100
}

impl RiskPolicy {
    pub fn embedded_default() -> Self {
        serde_json::from_str(EMBEDDED_RISK_POLICY)
            .expect("embedded default-risk-policy.json must parse")
    }
}

/// Strict camelCase protojson payload received on stdin from Antigravity hooks.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AntigravityHookInput {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub scope_id: Option<String>,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub tool_input: Option<Value>,
    #[serde(default)]
    pub stop_reason: Option<String>,
    #[serde(default)]
    pub fully_idle: Option<bool>,
    #[serde(default)]
    pub decision: Option<String>,
    #[serde(default)]
    pub pan_hint: Option<f32>,
    #[serde(default)]
    pub t_ms: Option<u64>,
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn parse_scope(raw: Option<&str>) -> Scope {
    match raw.unwrap_or("swarm").to_ascii_lowercase().as_str() {
        "single" | "agent" => Scope::Single,
        "multi_swarm" | "multiswarm" => Scope::MultiSwarm,
        _ => Scope::Swarm,
    }
}

/// Checks whether a command/payload text matches any configured escalation pattern.
pub fn matches_escalation_pattern(text: &str, patterns: &[String]) -> bool {
    let lower = text.to_ascii_lowercase();
    for pat in patterns {
        let p = pat.to_ascii_lowercase();
        if p.contains("git push") && p.contains("--force") {
            if lower.contains("git push")
                && (lower.contains("--force")
                    || lower.contains(" -f ")
                    || lower.ends_with(" -f"))
            {
                return true;
            }
        } else if lower.contains(&p) {
            return true;
        }
    }
    false
}

/// Maps an Antigravity lifecycle hook event + camelCase payload into a canonical `OrchestraSignal`.
pub fn map_antigravity_event(
    event_name: &str,
    input: &AntigravityHookInput,
    policy: &RiskPolicy,
) -> Option<OrchestraSignal> {
    let scope = parse_scope(input.scope.as_deref());
    let scope_id = input
        .scope_id
        .clone()
        .or_else(|| input.conversation_id.clone())
        .or_else(|| input.session_id.clone())
        .unwrap_or_else(|| "antigravity-default".to_string());
    let t_ms = input.t_ms.unwrap_or_else(now_epoch_ms);
    let pan_hint = input.pan_hint.unwrap_or(0.0).clamp(-1.0, 1.0);
    let tool = input.tool_name.as_deref().unwrap_or("");
    let decision = input.decision.as_deref().unwrap_or("");
    let stop_reason = input.stop_reason.as_deref().unwrap_or("");

    let mut count = 1u32;
    let mut scope_idle = false;
    let mut reason: Option<String> = None;

    let (salience, signal_type) = match event_name {
        "SessionStart" => (Salience::ForegroundKey, SignalType::Startup),
        "PreInvocation" => (Salience::DistantMist, SignalType::RoutineMist),
        "PreToolUse" => {
            // 1. Explicit decision escalation or human gate
            if decision.eq_ignore_ascii_case("force_ask") || decision.eq_ignore_ascii_case("deny") {
                reason = Some(format!("decision:{decision}"));
                (Salience::ForegroundKey, SignalType::EscalateHuman)
            } else if decision.eq_ignore_ascii_case("ask") || tool == "ask_question" {
                reason = Some(format!("tool:{tool}"));
                (Salience::ForegroundKey, SignalType::Blocked)
            } else if tool == "invoke_subagent" {
                if let Some(arr) = input
                    .tool_input
                    .as_ref()
                    .and_then(|v| v.get("Subagents"))
                    .and_then(Value::as_array)
                {
                    count = arr.len().max(1) as u32;
                }
                (Salience::ForegroundKey, SignalType::Startup)
            } else if tool == "swarm" {
                let action = input
                    .tool_input
                    .as_ref()
                    .and_then(|v| v.get("action"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                match action {
                    "add" => {
                        if let Some(n) = input
                            .tool_input
                            .as_ref()
                            .and_then(|v| v.get("n"))
                            .and_then(Value::as_u64)
                        {
                            count = n.max(1) as u32;
                        }
                        (Salience::ForegroundKey, SignalType::Startup)
                    }
                    "kill" => (Salience::ForegroundKey, SignalType::AgentKilled),
                    _ => (Salience::DistantMist, SignalType::RoutineMist),
                }
            } else if tool == "manage_subagents" {
                let action = input
                    .tool_input
                    .as_ref()
                    .and_then(|v| v.get("Action"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if action == "kill" || action == "kill_all" {
                    if let Some(ids) = input
                        .tool_input
                        .as_ref()
                        .and_then(|v| v.get("ConversationIds"))
                        .and_then(Value::as_array)
                    {
                        count = ids.len().max(1) as u32;
                    }
                    reason = Some(format!("manage_subagents:{action}"));
                    (Salience::ForegroundKey, SignalType::AgentKilled)
                } else {
                    (Salience::DistantMist, SignalType::RoutineMist)
                }
            } else if let Some(serialized) = input.tool_input.as_ref().map(Value::to_string)
                && matches_escalation_pattern(&serialized, &policy.escalate_patterns)
            {
                reason = Some(format!("risk_pattern:{tool}"));
                (Salience::ForegroundKey, SignalType::EscalateHuman)
            } else if policy.routine_mist_tools.iter().any(|t| t == tool) {
                (Salience::DistantMist, SignalType::RoutineMist)
            } else {
                // Default low-salience tools softly enter Distant Mist
                (Salience::DistantMist, SignalType::RoutineMist)
            }
        }
        "PostToolUse" => {
            if tool == "ask_question" {
                reason = Some("ask_question_answered".to_string());
                (Salience::ForegroundKey, SignalType::AttentionResolved)
            } else {
                // Routine PostToolUse stays quiet in Distant Mist to prevent double-triggering
                (Salience::DistantMist, SignalType::RoutineMist)
            }
        }
        "Stop" => match stop_reason {
            "NO_TOOL_CALL" | "" => {
                scope_idle = input.fully_idle.unwrap_or(false);
                (Salience::ForegroundKey, SignalType::AgentCompleted)
            }
            "ERROR" | "USER_CANCELED" => {
                reason = Some(stop_reason.to_string());
                (Salience::ForegroundKey, SignalType::AgentKilled)
            }
            "MAX_INVOCATIONS" | "MAX_TOKEN_BUDGET_EXCEEDED" => {
                reason = Some(stop_reason.to_string());
                (Salience::ForegroundKey, SignalType::BudgetCritical)
            }
            other => {
                reason = Some(other.to_string());
                (Salience::ForegroundKey, SignalType::AgentCompleted)
            }
        },
        _ => return None,
    };

    Some(OrchestraSignal {
        schema_version: "1.0.0".to_string(),
        t_ms,
        scope,
        scope_id,
        source_id: "antigravity".to_string(),
        salience,
        signal_type,
        count,
        pan_hint,
        scope_idle,
        reason,
    })
}

/// Fire-and-forget loopback UDP emitter (`<2 ms`, fail-open if daemon is offline).
pub fn emit_udp_fire_and_forget(signal: &OrchestraSignal, udp_addr: &str) {
    if let Ok(payload) = serde_json::to_vec(signal)
        && let Ok(sock) = UdpSocket::bind("127.0.0.1:0")
    {
        let _ = sock.set_nonblocking(true);
        let _ = sock.send_to(&payload, udp_addr);
    }
}
