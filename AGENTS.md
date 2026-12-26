# Agent Orchestra — Master Architectural Rules (`AGENTS.md`)

This file is the **root rule contract** for AI agents and human contributors working anywhere in `agent-orchestra`. Scoped `AGENTS.md` files inside subdirectories add local rules that inherit these global laws.

---

## 1. The Five Non-Negotiable Global Invariants

1. **Strict 3-Layer Decoupling (`protocol/` ↔ `engine/` ↔ `integrations/`):**
   - `engine/` MUST have **zero knowledge** of Antigravity, Claude Code, Gemini CLI, VS Code, JetBrains, shells, or coding tools. It accepts ONLY canonical semantic signals defined in `protocol/schemas/orchestra-signal.schema.json`.
   - `integrations/` MUST contain **zero audio DSP, synthesis, or harmonic voice-leading logic**. Integrations only normalize native harness events into `protocol/` signals and forward them over `127.0.0.1:19420`.
2. **Salience-First Calmness (Anti-Fatigue Law):**
   - Routine low-salience operations (file reads, edits, searches, linting) MUST NEVER trigger foreground chords. They route exclusively to **Layer 3 (Distant Background Mist: `-32 dB`, `86%` wet, `820 Hz` LPF)**.
   - Foreground musical gestures are reserved strictly for high-salience key events (`startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, `budget_critical`).
   - All acoustic outputs MUST obey the comfort envelope: no dry square/sawtooth waves, no `<15 ms` click attacks (`maxClickAccel < 0.012`), upper-band air `< -24 dB` above `2.5 kHz`, and controlled proportional loudness (never startling jump-scares).
3. **Harmonic-Locked Living Heartbeat & Proportional Window `W`:**
   - The Living Heartbeat is the master timekeeper and status summary across **Phases 0–6**.
   - Heartbeat period locks harmonically to user-configured `window_ms` (`150–3000 ms`) within biological comfort bounds (`800–1500 ms` = `1:1`; clean integer multiples `2×W` or `W/2` outside).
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
| `decisions/` | [decisions/AGENTS.md](./decisions/AGENTS.md) | `ADR-001` .. `ADR-007` | **WHY:** Immutable reasoning records for every architectural choice. |
| `spec/` | [spec/AGENTS.md](./spec/AGENTS.md) | `spec/01` .. `spec/06` | **WHAT:** Normative math, phase transitions, acoustic budgets & Code API contracts. |
| `protocol/` | [protocol/AGENTS.md](./protocol/AGENTS.md) | `schemas/*.json`, `examples/*.jsonl` | **CONTRACT:** Single source of truth connecting `integrations/` to `engine/`. |
| `engine/` | [engine/AGENTS.md](./engine/AGENTS.md) | `ADR-002`, `ADR-003`, `ADR-005`, `ADR-007`, `spec/02..04`, `spec/06` | **PURE SOUND:** Rust `core/`, `dsp/`, `daemon/` (`AudioBackend` trait), zero AI/IDE imports. |
| `engine/soundpacks/` | [engine/soundpacks/AGENTS.md](./engine/soundpacks/AGENTS.md) | `ADR-005`, `spec/04`, `soundpack-manifest.schema.json` | **INSTRUMENTARIUMS:** Swappable TOML profiles & single-sound capabilities. |
| `integrations/` | [integrations/AGENTS.md](./integrations/AGENTS.md) | `ADR-004`, `ADR-006`, `ADR-007`, `spec/01`, `spec/05..06` | **HARNESS LOGIC & SDKs:** Thin `<2ms` adapters, `sdk/` clients & `harness.toml` extensions. |
| `integrations/antigravity/` | [integrations/antigravity/AGENTS.md](./integrations/antigravity/AGENTS.md) | `spec/01`, `spec/05..06`, `harness.toml`, Antigravity `hooks.md` | **P0 PLUGIN:** Native root `hooks.json`, `plugin.json`, `mcp_config.json`, `harness.toml`. |
| `docs/` | [docs/AGENTS.md](./docs/AGENTS.md) | All `decisions/` & `spec/` | **PAGES PORTAL:** Live GitHub Pages documentation + embedded Sandbox v4.1. |

---

## 3. Change Discipline & Verification

- **No Silent Architecture Drift:** Any change to windowing math, phase multipliers, salience rules, or protocol fields MUST update (1) the relevant `decisions/ADR-*.md`, (2) the normative `spec/*.md`, (3) `protocol/schemas/*.json`, and (4) the reference browser engine in `docs/index.html`.
- **Rule Size Budget:** Keep every `AGENTS.md` concise and strictly under `24,000 bytes` (target `<4 KB` per folder file) so Antigravity's hierarchical rule loader stays well inside its context budget.
- **Validation Before Commit:** Always run `python3 scripts/verify_repo.py` to validate all JSON schemas, `.jsonl` traces, `.toml` soundpacks, Antigravity manifests, and `AGENTS.md` byte budgets.
