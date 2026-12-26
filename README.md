<div align="center">

# Agent Orchestra

### Hear your AI swarms — without staring at dashboards.

**A salience-first orchestral sonification engine & plugin ecosystem for AI agents and multi-agent swarms.**

[![Live Audio Sandbox](https://img.shields.io/badge/Try%20Live-Interactive%20Audio%20Sandbox-2563eb?style=for-the-badge)](https://bubotubero.github.io/agent-orchestra/)
[![Architecture](https://img.shields.io/badge/Architecture-3--Layer%20Decoupled-0f172a?style=for-the-badge)](./AGENTS.md)
[![Rust Engine](https://img.shields.io/badge/Engine-Rust%20%7C%2048kHz%20DSP-ea580c?style=for-the-badge)](./engine/)
[![Antigravity P0](https://img.shields.io/badge/Plugin-Antigravity%20P0-10b981?style=for-the-badge)](./integrations/antigravity/)

[Live Sandbox](https://bubotubero.github.io/agent-orchestra/) · [Why Audio?](#why-agent-orchestra) · [How It Sounds](#the-three-layer-soundscape) · [Quick Start](#quick-start) · [Architecture](#architecture) · [Roadmap](#roadmap)

</div>

---

## Why Agent Orchestra?

Monitoring **4 to 15+ concurrent AI agents** breaks traditional visual workflows. Logs scroll too fast, terminal tabs multiply, and notification badges either get ignored or shatter deep focus.

Human hearing evolved for **polyphonic situational awareness**. You can comfortably tune out a steady, consonant acoustic pulse while *instantly* noticing a tempo shift, an unresolved harmonic tension, or a warm brass warning.

**Agent Orchestra** turns live agent and swarm telemetry into a calm, musical acoustic field engineered for **8-hour coding sessions**:

- **Zero Alert Fatigue** — Routine file reads, edits, and grep calls never trigger popups or foreground beeps.
- **Instant Swarm Intuition** — Feel whether a swarm is booting, cruising, blocked, recovering, or finishing—even when your editor is minimized.
- **Proportional Escalation** — When 9 agents are killed inside a short window, you hear **one** unified, proportionally weighted orchestral gesture—never 9 chaotic overlapping alarms.
- **100% Deterministic** — The same execution trace produces the exact same stereo audio every time, making acoustic debugging reproducible.

> **Experience it in 10 seconds:** Open the [**Live Interactive Audio Sandbox**](https://bubotubero.github.io/agent-orchestra/) in your browser to audition all 3 soundpacks, lifecycle phases, and proportional swarm scenarios with zero installation.

---

## The Three-Layer Soundscape

Instead of sonifying every tool call equally, Agent Orchestra enforces a strict **Salience-First 3-Layer Model** ([ADR-001](./decisions/ADR-001-salience-first-three-layer-model.md)):

| Layer | Role | Acoustic Behavior | What Triggers It |
| :--- | :--- | :--- | :--- |
| **1. Living Heartbeat** | Real-time summary of life & health | Organic `lub-dub` body pulse (`72 Hz` Single Agent → `60 Hz` Swarm → `48 Hz` Multi-Swarm), harmonically locked to your accumulation window `W` | Continuous across Phases `0–6` (Idle → Boot → Active → Warning → Distress → Recovery → Completion) |
| **2. Foreground Key Cues** | High-salience milestones & attention | Clean harmonic phrases quantized to the `Lub` downbeat; `x` events in window `W` collapse into **1 unified gesture** scaled by `M(x) = log2(1+x) / log2(10)` | `startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, `budget_critical` |
| **3. Distant Background Mist** | Peripheral motion without distraction | `3.4 s` concert hall wash (`≥ 80%` wet), `820 Hz` low-pass, `-32 dB` nominal; automatically ducks `-8 dB` during distress | Routine file reads, edits, searches, and background builds |

---

## Built for Real Engineering Workflows

### Swappable Soundpacks
Swap the entire acoustic aesthetic without changing a single rule or hook. Every soundpack is a declarative TOML instrumentarium validated against strict comfort invariants (`≥ 15 ms` soft attacks, `≤ 900 Hz` mist filter, smooth soft-knee limiting):

- **Chamber Orchestra** (`chamber-orchestra`) — Felt piano, bowed cello/strings, muted French horn, and concert hall resonance.
- **Concert Harp & Marimba** (`concert-harp-marimba`) — Karplus-Strong harp plucks and warm rosewood marimba for crisp, airy clarity.
- **Warm Analog Ambient** (`warm-analog-ambient`) — Rhodes electric piano, tape polysynth, and gentle analog brass pads.

### Pure Engine, Any Harness
The **Sound Engine** (`engine/`) has **zero knowledge** of Antigravity, IDEs, shells, or coding tools ([ADR-004](./decisions/ADR-004-pure-engine-vs-integrations-split.md)). Any agent framework, CLI, or editor can connect via a tiny `<2 ms` loopback JSON payload (`127.0.0.1:19420`) and extend behavior safely using a declarative `harness.toml` manifest ([ADR-007](./decisions/ADR-007-code-api-and-harness-extensibility.md)).

### Ecosystem & Platform Matrix

| Integration | Priority | Mechanism | Status |
| :--- | :---: | :--- | :--- |
| **Antigravity** | **P0** | Native plugin (`plugin.json`, `hooks.json`, `mcp_config.json`, `harness.toml`) | Scaffold & Contract Ready |
| **Claude Code** | **P1** | `PreToolUse` / `PostToolUse` / `SubagentStop` hook adapter | Spec & Adapter Layout |
| **Gemini CLI** | **P1** | Extension lifecycle hook adapter | Spec & Adapter Layout |
| **VS Code / Cursor** | **P2** | Status-bar mixer & webview telemetry bridge | Spec & Adapter Layout |
| **JetBrains IDEs** | **P2** | IntelliJ tool-window & run-listener bridge | Spec & Adapter Layout |
| **Custom Agents & CI** | **Open** | Direct HTTP/UDP JSON signals (`orchestra-protocol`) | Ready (Rust + JSON Schema) |

---

## Quick Start

### 1. Audition Live in Your Browser (Zero Setup)
Launch the interactive Web Audio sandbox and portal directly on GitHub Pages:

**[https://bubotubero.github.io/agent-orchestra/](https://bubotubero.github.io/agent-orchestra/)**

### 2. Build & Verify the Engine Locally
Requires [Rust](https://rustup.rs/) (Edition 2024) and Python 3.11+ for contract verification:

```bash
git clone https://github.com/bubotubero/agent-orchestra.git
cd agent-orchestra

# Run deterministic protocol & engine core tests
cargo test --workspace

# Validate all schemas, soundpack comfort bounds, AGENTS.md budgets, and engine purity
python3 scripts/verify_repo.py
```

### 3. One-Command Plugin Install *(Shipping in Phase 3)*
End users will never need a Rust toolchain or manual daemon setup ([ADR-008](./decisions/ADR-008-one-command-install-and-distribution.md)). Prebuilt cross-platform binaries (`macOS`, `Windows`, `Linux`) auto-bootstrap on first run:

```bash
# Planned 1-command installation via Antigravity plugin registry
agy plugin install agent-orchestra
```

---

## Architecture

Agent Orchestra is organized as a **3-layer decoupled monorepo** so the audio engine stays clean, testable, and reusable across every AI harness:

```mermaid
flowchart LR
    H["Integrations<br/>(Antigravity · CLI · IDE · Custom)"]
    P["Protocol<br/>(JSON Schemas & Neutral Signals)"]
    C["Engine Core<br/>(Heartbeat · Window W · Harmony)"]
    D["DSP & Daemon<br/>(48 kHz Synth · Hall Reverb · 127.0.0.1:19420)"]
    A["Native Audio<br/>(CoreAudio · WASAPI · PipeWire)"]

    H -- "<2 ms HTTP / UDP" --> P --> C --> D --> A
```

```text
agent-orchestra/
├── AGENTS.md                   # Master architectural invariants & folder-routing map
├── decisions/                  # WHY  — Architectural Decision Records (ADR-001 .. ADR-008)
├── spec/                       # WHAT — Normative mathematical, acoustic & API specifications
├── protocol/                   # CONTRACT — JSON Schemas, Rust types & golden JSONL traces
├── engine/                     # PURE SOUND ENGINE (zero AI / IDE dependencies)
│   ├── core/                   # Deterministic Heartbeat, Window W, Voice-Leading & FluidAdapter
│   ├── dsp/                    # 48 kHz physical-modeling voices, 3.4s Hall Reverb & Limiter
│   ├── daemon/                 # Cross-platform 127.0.0.1:19420 HTTP/UDP/WS server
│   └── soundpacks/             # Declarative TOML instrumentariums (Chamber, Harp, Analog)
├── integrations/               # HARNESS LOGIC (maps native tool hooks -> protocol signals)
│   ├── _shared/                # <2 ms loopback emitter & shared risk-pattern helpers
│   ├── antigravity/            # P0 reference plugin (plugin.json, hooks.json, harness.toml)
│   ├── sdk/                    # Lightweight client SDKs (Rust / TypeScript / Python)
│   └── {claude-code,gemini-cli,vscode-cursor,jetbrains}/
└── docs/                       # GitHub Pages interactive portal & live Audio Sandbox
```

---

## Roadmap

- [x] **Phase 0 — Architecture, Psychoacoustic Research & Live Portal**
  - 8 ADRs, 6 normative specs, 5 JSON Schemas, 3 reference soundpacks, and live GitHub Pages Sandbox v4.1.
- [x] **Phase 1 — `orchestra-protocol` & Pure `engine/core`** ([PR #1](https://github.com/bubotubero/agent-orchestra/pull/1))
  - Zero-dependency deterministic `EngineCore`, harmonic-locked Heartbeat, proportional `M(x)` windowing, voice-leading, and golden trace verification.
- [ ] **Phase 2 — `engine/dsp` & `engine/daemon`** *(In Progress)*
  - 48 kHz stereo physical-modeling synthesizer, 3.4 s Concert Hall reverb, comfort/determinism test suite, and `127.0.0.1:19420` loopback daemon.
- [ ] **Phase 3 — Antigravity P0 Plugin & One-Command Release**
  - Prebuilt cross-platform binaries, auto-bootstrap shim, `orchestra-hook`, live MCP mixer controls, and GitHub Releases distribution.
- [ ] **Phase 4 — Multi-Harness Ecosystem**
  - Adapters for Claude Code, Gemini CLI, VS Code / Cursor, and JetBrains IDEs.

---

## Documentation & Deep Dives

| Resource | Description |
| :--- | :--- |
| [**AGENTS.md**](./AGENTS.md) | Master architectural invariants, purity rules, and contributor guide |
| [**Architectural Decisions (`decisions/`)**](./decisions/) | Complete rationale across `ADR-001` through `ADR-008` |
| [**Normative Specs (`spec/`)**](./spec/) | Lifecycle phases, windowing math, voice-leading, DSP comfort, and Code API |
| [**Protocol Contract (`protocol/`)**](./protocol/) | Canonical JSON Schemas, Rust crate (`orchestra-protocol`), and example JSONL traces |
| [**Soundpacks (`engine/soundpacks/`)**](./engine/soundpacks/) | Reference TOML manifests for Chamber Orchestra, Harp & Marimba, and Warm Analog |

---

<div align="center">
<sub>Designed for calm, polyphonic situational awareness across autonomous AI swarms.</sub>
</div>
