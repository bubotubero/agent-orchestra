# Agent Orchestra

**A salience-first orchestral sonification engine & plugin ecosystem for AI agent and multi-agent swarm execution management.**

[![Live Interactive Portal & Sandbox](https://img.shields.io/badge/GitHub%20Pages-Live%20Portal%20%26%20Sandbox-3b82f6)](https://bubotubero.github.io/agent-orchestra/)

---

## Core Idea

Visual dashboards break down when monitoring 4–15+ concurrent AI agents. Human hearing is naturally polyphonic—we can ignore steady consonant harmony while instantly noticing a pulse shift, an unresolved chord, or a deep timbral warning.

**Agent Orchestra** separates the soundscape into **three calm, non-fatiguing acoustic layers** designed for multi-hour coding sessions:

1. **Layer 1 — The Living Heartbeat (Summary of Life):** An organic `lub-dub` acoustic body pulse that summarizes the real-time status (Phases 0–6) of your monitored scope (**Single Agent**, **Active Swarm**, or **Set of Swarms**). Its tempo harmonically locks to the user-configurable accumulation window `W`, and its physical body pitch deepens with scope (`72 Hz → 60 Hz → 48 Hz`).
2. **Layer 2 — Foreground Key-Event Cues (Attention & Milestones Only):** Only high-salience events (`startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, `budget_critical`) play clean harmonic clues on the Heartbeat `Lub` downbeat. When `x` key events arrive in window `W`, they collapse into **ONE unified proportional gesture** scaled by $M(x) = \log_2(1+x)/\log_2(10)$.
3. **Layer 3 — Distant Background Mist:** Routine low-salience operations (`view_file`, `replace_file_content`, `grep_search`, routine builds) dissolve into a heavily reverberated (`86%` wet, `3.4 s` concert hall), low-passed (`820 Hz`), `-32 dB` distant room wash—conveying gentle motion without ever distracting you.

---

## 3-Layer Decoupled Monorepo Architecture

The **Sound Engine** has **zero knowledge** of Antigravity, IDEs, shells, or coding tools. It consumes only neutral semantic signals defined in `protocol/`:

```text
agent-orchestra/
├── AGENTS.md                   # Master architectural invariants & folder-routing map
├── decisions/                  # WHY — Architectural Decision Records (ADR-001 .. ADR-006)
├── spec/                       # WHAT — Normative mathematical, acoustic & transport specs
├── protocol/                   # CONTRACT — Canonical JSON Schemas & example JSONL traces
├── engine/                     # PURE SOUND ENGINE (zero AI/IDE knowledge)
│   ├── core/                   # Deterministic Heartbeat, Window W, Voice-Leading, FluidAdapter
│   ├── dsp/                    # Cross-platform kira + fundsp renderer & 3.4s Hall Reverb
│   ├── daemon/                 # 127.0.0.1:19420 loopback ingest (Win/macOS/Linux)
│   └── soundpacks/             # Swappable TOML instrumentariums (Chamber, Harp, Analog)
├── integrations/               # HARNESS LOGIC (maps native hooks -> protocol/ signals)
│   ├── _shared/                # <2ms loopback emitter CLI & shared risk-pattern helpers
│   ├── antigravity/            # P0 reference plugin (plugin.json, hooks.json, mcp_config.json)
│   ├── claude-code/            # P1 hook adapter spec
│   ├── gemini-cli/             # P1 extension hook adapter spec
│   ├── vscode-cursor/          # P2 editor webview & status-bar adapter spec
│   └── jetbrains/              # P2 IntelliJ tool-window adapter spec
└── docs/                       # GitHub Pages interactive portal & live Sandbox v4.1
```

---

## Quick Navigation

- **Interactive Portal & Audio Sandbox:** [bubotubero.github.io/agent-orchestra](https://bubotubero.github.io/agent-orchestra/)
- **Master Agent Rules:** [AGENTS.md](./AGENTS.md)
- **Architectural Decisions (WHY):** [decisions/](./decisions/)
- **Normative Specifications (WHAT):** [spec/](./spec/)
- **Protocol Schemas & Traces:** [protocol/](./protocol/)
