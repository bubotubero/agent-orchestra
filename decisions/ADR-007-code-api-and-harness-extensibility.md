# ADR-007: Component Code API, Bounded Harness Extensibility & Multi-Harness Arbitration

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/06-code-api-and-harness-extensibility.md](../spec/06-code-api-and-harness-extensibility.md)

## Context
With the repository strictly split into `protocol/`, `engine/`, and `integrations/` ([ADR-004](./ADR-004-pure-engine-vs-integrations-split.md)), we need a clean, ergonomic **code API** connecting both:
1. **Internal engine components** (`engine/core` ↔ `engine/dsp` ↔ `engine/daemon`), so audio backends (Kira+FunDSP, WebAudio WASM, future MIDI/OSC, headless FFT verifiers) remain cleanly swappable.
2. **External harnesses** (`integrations/antigravity`, `claude-code`, `gemini-cli`, `vscode-cursor`, `jetbrains`, and user scripts) talking to the engine—with **first-class extendability and customization** without leaking harness internals into `engine/` or allowing misconfigured harnesses to break acoustic comfort.

## Decision
1. **Pure Unidirectional Internal Engine Pipeline (`RenderCommand` + `AudioBackend` Trait):**
   - `EngineCore::ingest(signal)` and `EngineCore::tick(now_ms)` are pure deterministic functions emitting `Vec<RenderCommand>` (`PlayHeartbeat`, `PlayGesture`, `PlayMist`, `SetDucking`, `SetPhase`).
   - Any audio renderer implements a single 1-method trait: `trait AudioBackend { fn execute(&mut self, cmd: RenderCommand); }`.
2. **Dual-Layer Harness Developer Experience:**
   - **Thin Typed Client SDKs (`integrations/sdk/{rust,typescript,python}`):** Zero-dependency fluent clients (`orchestra.scope("swarm").emit("agent_killed", { count: 3 })`, `orchestra.mist("view_file")`, `orchestra.registerHarness(manifest)`).
   - **Declarative Harness Manifest (`harness.toml`):** CLI hook integrations declare hook mappings, default scopes, and custom signal aliases declaratively with zero boilerplate transport code.
3. **Handshake Registration + Layered Overlays with Bounded Musical Intents:**
   - Configuration resolves strictly in order: **`Engine Default → Soundpack → Harness Manifest → Workspace (.orchestra.toml) → Live Session`**.
   - Harnesses may register custom domain signals (e.g. `antigravity.swarm_wave_merged`) mapped to **Bounded Musical Intents** (`mood`, `contour`, `timbre_hint`, `weight_bias ∈ [0.5, 1.5]`, `priority_rank`). `engine/core` maps these intents onto the active project key and comfort envelope—giving harnesses expressive power while making harsh, out-of-key, or fatiguing injections impossible.
4. **Asymmetric Two-Way API & Namespaced Multi-Harness Arbitration:**
   - Short-lived CLI hooks stay fire-and-forget one-way (`<2 ms` `POST`/`UDP`).
   - Long-lived IDE/App harnesses open a bidirectional WebSocket (`ws://127.0.0.1:19420/v1/stream`) to receive `PhaseChanged` / `WindowFlushed` events and send control commands (`set_scope`, `set_window`, `set_soundpack`, `focus_scope`, `ack_distress`).
   - Every harness/workspace runs inside its own namespaced `scope_id` (`antigravity:proj-a`, `vscode:proj-b`). Workspace `.orchestra.toml` overlays apply **only** to their own `scope_id`, preventing one harness from hijacking another.

## Alternatives Considered & Rejected
- **Raw MIDI/Hz Overrides from Harnesses:** Allowed harnesses to bypass key-locking and fatigue budgets, ruining multi-agent blend.
- **Last-Writer-Wins Global Config:** Caused opening VS Code to accidentally overwrite an active Antigravity swarm's `window_ms` or soundpack.
- **4th Top-Level `sdk/` Folder:** Blurred the clean 3-layer boundary; placing thin clients under `integrations/sdk/` keeps `protocol/`, `engine/`, and `integrations/` razor-sharp.

## Consequences
- Adding a new audio backend requires implementing only `AudioBackend::execute`.
- Adding a new CLI/IDE harness requires only a `harness.toml` (or ~10 lines of SDK code) and never touches `engine/`.
