# Rules for Harness Integrations (`integrations/AGENTS.md`)

**Governing Docs:** [ADR-004](../decisions/ADR-004-pure-engine-vs-integrations-split.md), [ADR-006](../decisions/ADR-006-cross-platform-transport-and-ui-surfaces.md), [ADR-007](../decisions/ADR-007-code-api-and-harness-extensibility.md), [spec/01](../spec/01-lifecycle-phases-and-salience.md), [spec/05](../spec/05-transport-and-surface-contracts.md), [spec/06](../spec/06-code-api-and-harness-extensibility.md)

## Rules
1. **Zero Audio or Composition Logic:** Never write synthesis, pitch math, or audio playback code inside `integrations/`. Translate native harness events into canonical `OrchestraSignal` JSON (`protocol/schemas/orchestra-signal.schema.json`) and POST/UDP to `127.0.0.1:19420`.
2. **Bounded Extensibility Only:** Custom harness signals MUST be declared in `harness.toml` (validated against `protocol/schemas/harness-manifest.schema.json`) using Bounded Musical Intents (`mood`, `contour`, `timbre_hint`, `weight_bias ∈ [0.5, 1.5]`). Never pass raw Hz or unbounded dB gains.
3. **Namespaced `scope_id` Isolation:** Always namespace sessions as `<harness>:<workspace_slug>` so workspace `.orchestra.toml` overlays never hijack another concurrent harness.
4. **Sub-5ms Non-Blocking Budget & Observational Default:** Synchronous hooks MUST exit in `<5 ms` (target `<2 ms`), failing open (`{}`), and never block tool calls unless `enforce_gates: true`.
5. **Reuse `_shared/` & `sdk/`:** Use the thin typed clients in `integrations/sdk/` and shared risk patterns in `integrations/_shared/`.
