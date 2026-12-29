# Spec 05: Cross-Platform Transport, Hook Budget & Surface Contracts

- **Governing ADRs:** [ADR-004](../decisions/ADR-004-pure-engine-vs-integrations-split.md), [ADR-006](../decisions/ADR-006-cross-platform-transport-and-ui-surfaces.md)

---

## 1. Universal Loopback Transport (`127.0.0.1:19420`)

The Rust Conductor daemon (`engine/daemon/`) binds strictly to `127.0.0.1:19420` (overridable via `ORCHESTRA_ADDR`) across **Windows (WASAPI)**, **macOS (CoreAudio)**, and **Linux (PipeWire / ALSA)**:

| Endpoint / Protocol | Purpose | Latency Budget |
| :--- | :--- | :--- |
| `POST http://127.0.0.1:19420/v1/signals` | Ingest one `OrchestraSignal` JSON payload (primary) | `< 1.5 ms` |
| `UDP 127.0.0.1:19420` | Fire-and-forget datagram fallback for ultra-high-frequency swarms | `< 0.4 ms` |
| `GET http://127.0.0.1:19420/v1/status` | JSON snapshot of active Scope, Phase `0..6`, `window_ms`, Soundpack, and `levels` | `< 2.0 ms` |
| `GET http://127.0.0.1:19420/v1/soundpacks` | List built-in & discovered soundpack IDs | `< 2.0 ms` |
| `POST http://127.0.0.1:19420/v1/control` | Mutate master volume, mute, 3-layer mix, soundpack, scope, window, root key, or ack distress | `< 2.0 ms` |
| `WS ws://127.0.0.1:19420/v1/stream` | Live telemetry + mixer control stream for optional IDE / Antigravity App side panels | Real-time |

**Remote Devboxes, Docker & SSH:** Forward `127.0.0.1:19420` (`ssh -R 19420:127.0.0.1:19420`) so remote agents drive the local Conductor running on the developer's laptop speakers.

---

## 2. Synchronous Hook Execution Contract (`integrations/`)

1. **Sub-5ms Budget (Target `<2 ms`):** Hook emitters MUST be compiled native binaries (`orchestra-hook`) or zero-dependency launchers—never cold-starting heavy runtimes on every tool call.
2. **Fail-Open Default:** If `127.0.0.1:19420` is unreachable or times out (`50 ms` connect timeout), the hook MUST print `{}` on `stdout` and exit `0` so the sound plugin can never break an agent session.
3. **Observational Default vs. Opt-In Safety Gate:**
   - Default (`enforce_gates: false`): Hooks always return `{}` (allow) and only emit audio signals.
   - Opt-In (`enforce_gates: true` in `risk-policy.schema.json`): High-risk commands emit `escalate_human` AND return `{"decision": "force_ask", "reason": "..."}` on `PreToolUse`.

---

## 3. Surface-Specific UX Rules

- **CLI Surfaces (`agy`, Claude Code, Gemini CLI):** **Audio-focus-only.** Emit zero extra terminal chrome; users rely on native CLI panels (`Alt+S` `/swarm` and `Alt+J` `/agents` in `agy`) when a Phase 4/5 cue draws their attention.
- **Desktop App & GUI IDEs (Antigravity App, VS Code, Cursor, JetBrains):** Mount an optional Side-Panel Mixer (Antigravity MCP App `aux_pane` / IDE Webview) exposing Listening Scope, Soundpack, Window `W` slider, Phase `0–6` strip, and the 3-layer mixer sliders (`Heartbeat`, `Key Cues`, `Distant Mist`).
