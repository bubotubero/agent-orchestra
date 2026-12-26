# Agent Orchestra — Master Architectural Rules (`AGENTS.md`)

This file is the **root rule contract** for AI agents and human contributors working anywhere in `agent-orchestra`. Scoped `AGENTS.md` files inside subdirectories add local rules that inherit these global laws.

---

## 1. The Five Non-Negotiable Global Invariants

1. **Strict 3-Layer Decoupling (`protocol/` ↔ `engine/` ↔ `integrations/`):**
   - `engine/` MUST have **zero knowledge** of Antigravity, Claude Code, Gemini CLI, VS Code, JetBrains, shells, or coding tools. It accepts ONLY canonical semantic signals defined in `protocol/schemas/orchestra-signal.schema.json`.
   - `integrations/` MUST contain **zero audio DSP, synthesis, or harmonic voice-leading logic**. Integrations only normalize native harness events into `protocol/` signals and forward them over `127.0.0.1:19420`.
2. **Salience-First Calmness & Two-Tier Separation (Anti-Fatigue Law, ADR-009):**
   - Routine low-salience operations (file reads, edits, searches, linting) MUST NEVER trigger foreground chords. They dissolve logarithmically into the permanent **3-voice ambient Swarm Bed** (`C3, G3, D4`, `450 → 1800 Hz` LPF) at scale (with soft Solo/Chamber plucks or render-only `Auto · Bed · Tactile` override).
   - Foreground musical gestures are reserved strictly for high-salience key events (`startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, `attention_resolved`, `budget_critical`).
   - All acoustic outputs MUST obey the comfort envelope: hard `MAX_TOTAL_VOICES = 8` ceiling (3 bed + 1 heartbeat + 4 foreground/mist with `25 ms` fade-out voice stealing), `80 Hz` HPF on Bed + Foreground, `-1 dBFS` soft-knee limiter, no `<15 ms` click attacks (`maxClickAccel < 0.015`), and `-3 dB` / `300 ms` bed ducking on `Fail`/`Escalate` only (never on Holding).
3. **Decoupled Telemetry Window `W` & Living Heartbeat (`66–68 BPM`, ADR-009):**
   - The Living Heartbeat is the master timekeeper and status summary across **Phases 0–6**, breathing gently (`66–68 BPM` EMA) with swarm density independently of the adaptive telemetry window `W` (`Solo: 200 ms`, `Chamber: 500 ms`, `MultiTeam: 1000 ms`).
   - Pending human gates emit a gentle **`F4` (`sus4`) double-tick** strictly on **`beat_index % 4 == 0`** (`+ C5` when `holding_agents.len() > 1`), stop with zero leak on Resolve, and voice-lead `F4 → E4`.
   - `x` foreground key events of type `d` inside window `W` MUST collapse into **ONE unified gesture** on the next Heartbeat `Lub` downbeat, scaled logarithmically by `M(x) = clamp(log2(1 + x) / log2(10), 0, 1)`.
4. **100% Bit-Exact Determinism (Hermann Reproducibility):**
   - Given identical `(SignalTrace, window_ms, Scope, Soundpack)`, window bucketing, priority resolution, pitch voicings, round-robin indices, and DSP buffers MUST be bit-exact reproducible. Never use non-deterministic RNG (`rand::thread_rng()`, `Math.random()`) in composition or synthesis.
5. **Sub-5ms Non-Blocking Hooks & Observational Default:**
   - Every synchronous lifecycle hook in `integrations/` MUST exit in `<5 ms` (target `<2 ms`), failing open (`{}`) if the local Conductor daemon is unreachable.
   - Plugins are **strictly observational by default** (sound-only); active `PreToolUse` approval/deny gating is opt-in via `risk-policy.schema.json` (`enforce_gates: true`).

---

## 2. Folder-to-Rule Routing Map

Before modifying files in any directory, read its local `AGENTS.md` and the linked ADRs/specs:

| Directory | Local Rules | Mandatory Reference Docs | Ownership |
| :--- | :--- | :--- | :--- |
| `decisions/` | [decisions/AGENTS.md](./decisions/AGENTS.md) | `ADR-001` .. `ADR-009` | **WHY:** Immutable reasoning records for every architectural choice. |
| `spec/` | [spec/AGENTS.md](./spec/AGENTS.md) | `spec/01` .. `spec/06` | **WHAT:** Normative math, phase transitions, acoustic budgets & Code API contracts. |
| `protocol/` | [protocol/AGENTS.md](./protocol/AGENTS.md) | `schemas/*.json`, `examples/*.jsonl` | **CONTRACT:** Single source of truth connecting `integrations/` to `engine/`. |
| `engine/` | [engine/AGENTS.md](./engine/AGENTS.md) | `ADR-002`, `ADR-003`, `ADR-005`, `ADR-007`, `ADR-009`, `spec/02..04`, `spec/06` | **PURE SOUND:** Rust `core/`, `dsp/`, `daemon/` (`AudioBackend` trait), zero AI/IDE imports. |
| `engine/soundpacks/` | [engine/soundpacks/AGENTS.md](./engine/soundpacks/AGENTS.md) | `ADR-005`, `spec/04`, `soundpack-manifest.schema.json` | **INSTRUMENTARIUMS:** Swappable TOML profiles & single-sound capabilities. |
| `integrations/` | [integrations/AGENTS.md](./integrations/AGENTS.md) | `ADR-004`, `ADR-006`, `ADR-007`, `spec/01`, `spec/05..06` | **HARNESS LOGIC & SDKs:** Thin `<2ms` adapters, `sdk/` clients & `harness.toml` extensions. |
| `integrations/antigravity/` | [integrations/antigravity/AGENTS.md](./integrations/antigravity/AGENTS.md) | `spec/01`, `spec/05..06`, `harness.toml`, Antigravity `hooks.md` | **P0 PLUGIN:** Native root `hooks.json`, `plugin.json`, `mcp_config.json`, `harness.toml`. |
| `docs/` | [docs/AGENTS.md](./docs/AGENTS.md) | All `decisions/` & `spec/` | **PAGES PORTAL:** Live GitHub Pages documentation + Two-Tier Swarm Bed Live Score. |

---

## 3. Change Discipline & Verification

- **No Silent Architecture Drift:** Any change to windowing math, phase multipliers, salience rules, or protocol fields MUST update (1) the relevant `decisions/ADR-*.md`, (2) the normative `spec/*.md`, (3) `protocol/schemas/*.json`, and (4) the reference browser engine in `docs/index.html`.
- **Rule Size Budget:** Keep every `AGENTS.md` concise and strictly under `24,000 bytes` (target `<4 KB` per folder file) so Antigravity's hierarchical rule loader stays well inside its context budget.
- **Validation Before Commit:** Always run `python3 scripts/verify_repo.py` to validate all JSON schemas, `.jsonl` traces, `.toml` soundpacks, Antigravity manifests, and `AGENTS.md` byte budgets.
