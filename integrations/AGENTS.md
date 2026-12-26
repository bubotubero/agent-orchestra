# Rules for Harness Integrations (`integrations/AGENTS.md`)

**Governing Docs:** [ADR-004](../decisions/ADR-004-pure-engine-vs-integrations-split.md), [ADR-006](../decisions/ADR-006-cross-platform-transport-and-ui-surfaces.md), [spec/01](../spec/01-lifecycle-phases-and-salience.md), [spec/05](../spec/05-transport-and-surface-contracts.md)

## Rules
1. **Zero Audio or Composition Logic:** Never write synthesis, pitch math, or audio playback code inside `integrations/`. Translate native harness events into canonical `OrchestraSignal` JSON (`protocol/schemas/orchestra-signal.schema.json`) and POST/UDP to `127.0.0.1:19420`.
2. **Sub-5ms Non-Blocking Budget:** Synchronous hooks MUST exit in `<5 ms` (target `<2 ms`), failing open (`{}`) if `engine/daemon` is offline.
3. **Observational Default:** Never block or deny tool calls unless the user explicitly sets `enforce_gates: true` in their `risk-policy.json`.
4. **Reuse `_shared/`:** Share the loopback emitter and default risk patterns in `integrations/_shared/` instead of duplicating them across harnesses.
