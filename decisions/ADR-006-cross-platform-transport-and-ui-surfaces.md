# ADR-006: Cross-Platform Loopback Transport & Surface-Specific UI (CLI vs. IDE)

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/05-transport-and-surface-contracts.md](../spec/05-transport-and-surface-contracts.md)

## Context
Lifecycle hooks in Antigravity, Claude Code, and Gemini CLI execute **synchronously** on the agent's critical path. Playing audio directly inside a hook script stalls the agent, causes overlapping audio-device contention across concurrent swarm workers, and breaks inside remote VMs or Docker containers. Additionally, CLI terminals and desktop IDEs have fundamentally different UI ergonomics.

## Decision
1. **Universal Cross-Platform Loopback (`127.0.0.1:19420` HTTP/UDP):**
   - Works identically across **Windows (WASAPI)**, **macOS (CoreAudio)**, and **Linux (PipeWire / ALSA)** with zero OS-specific IPC code.
   - Sub-millisecond local round-trip latency keeps synchronous hooks under `<2 ms` (hard ceiling `<5 ms`), failing open (`{}`) if the Conductor daemon is offline.
   - Works seamlessly across **Docker, WSL2, SSH, and Remote Devboxes** via standard `127.0.0.1:19420` port forwarding straight to the user's laptop speakers.
2. **Surface-Appropriate Visualization:**
   - **CLI Surfaces (`agy`, Claude Code, Gemini CLI):** **Audio-focus-only (zero UI clutter).** Users code and listen; when they hear a Phase 4 `Gsus4` Blocked cue or Phase 5 Distress cue, they press Antigravity CLI's native `Alt+J` (`/agents`) or `Alt+S` (`/swarm`) to inspect and approve the paused worker.
   - **Desktop App & GUI IDEs (Antigravity App, VS Code, Cursor, JetBrains):** Provide an optional embedded **Side-Panel Mixer** (Antigravity MCP App `aux_pane` / IDE Webview) consuming the daemon's localhost WebSocket telemetry feed (`ws://127.0.0.1:19420/v1/stream`) to adjust Scope, Soundpack, Window `W`, and the 3-layer mixer sliders.
3. **Observational by Default, Opt-In Safety Gate:**
   - Installing the sound plugin never alters or blocks agent execution by default. Users may optionally enable `enforce_gates: true` in `risk-policy.schema.json` to emit Antigravity `PreToolUse` `ask` / `force_ask` / `deny` decisions alongside critical escalation cues.

## Alternatives Considered & Rejected
- **Unix Domain Sockets Only:** Introduced Windows Named Pipe divergence and broke transparent SSH/container port forwarding.
- **Forced TUI Dashboard on CLI:** Cluttered terminal workflows and duplicated Antigravity CLI's built-in `/swarm` (`Alt+S`) and `/agents` (`Alt+J`) panels.

## Consequences
- One single Rust daemon binary serves Windows, macOS, and Linux natively.
- CLI users stay 100% focused in their terminal while IDE/Desktop users gain an optional live mixer panel.
