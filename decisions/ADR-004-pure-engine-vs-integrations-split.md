# ADR-004: Strict 3-Layer Monorepo Split (Pure Sound Engine vs. Harness Integrations)

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/01-lifecycle-phases-and-salience.md](../spec/01-lifecycle-phases-and-salience.md), [spec/05-transport-and-surface-contracts.md](../spec/05-transport-and-surface-contracts.md)

## Context
Agent Orchestra must support **Antigravity** first (P0), then **Claude Code, Gemini CLI, Cursor, VS Code, and JetBrains** (P1/P2), while preserving the purity of its musical composition and DSP engine. If Antigravity tool names (`view_file`, `manage_subagents`, `PreToolUse`) leak into the Rust audio engine, every new IDE or CLI integration forces edits inside the sound engine and couples musical logic to fast-changing AI harness internals.

## Decision
Organize the repository as a **single monorepo with three strictly decoupled top-level layers**:

1. **`protocol/` (The Shared Contract):** Owns canonical JSON Schemas (`orchestra-signal.schema.json`, `soundpack-manifest.schema.json`, `risk-policy.schema.json`) and deterministic `.jsonl` test traces.
2. **`engine/` (Pure Sound & Composition Library — Zero AI/IDE Knowledge):**
   - `engine/core/` — Pure deterministic math (Heartbeat `PulseEngine`, Window `W` Accumulator, Salience Priority Staggerer, Voice-Leading Solver, `FluidAdapter` trait). Zero OS audio dependencies; compiles natively and to WebAssembly.
   - `engine/dsp/` — Cross-platform `kira` + `fundsp` audio renderer, 3.4s wooden concert-hall convolution, Distant Mist bus.
   - `engine/daemon/` — `127.0.0.1:19420` loopback HTTP/UDP ingest + WebSocket telemetry + OS audio output.
   - `engine/soundpacks/` — Swappable TOML instrumentariums (`chamber-orchestra`, `concert-harp-marimba`, `warm-analog-ambient`).
3. **`integrations/` (Harness-Specific Implementation Logic):**
   - `integrations/_shared/` — Lightweight `<2 ms` loopback emitter CLI and optional shared dangerous-command regex patterns.
   - `integrations/antigravity/` (P0), `claude-code/` (P1), `gemini-cli/` (P1), `vscode-cursor/` (P2), `jetbrains/` (P2) — Each translates its native hooks into neutral `protocol/` semantic signals (`startup`, `agent_completed`, `agent_killed`, `blocked`, `escalate_human`, `budget_critical`, `routine_mist`) before sending to `engine/daemon/`.

## Alternatives Considered & Rejected
- **Two Separate Repositories:** Adds friction to schema versioning, `AGENTS.md` rule governance, and GitHub Pages documentation during rapid planning and early engineering.
- **Engine Owns Raw Tool Classification:** Leaks Antigravity/Claude tool names into `engine/`, violating clean domain separation and preventing `engine/` from being reused as a general-purpose sonification library.

## Consequences
- `engine/` can sonify *any* event stream (AI agents, CI/CD pipelines, distributed systems) without modification.
- Adding a new IDE/CLI requires only a thin adapter in `integrations/<harness>/` emitting valid `protocol/` JSON signals.
