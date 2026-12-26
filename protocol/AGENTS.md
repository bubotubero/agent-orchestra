# Rules for Shared Protocol & Schemas (`protocol/AGENTS.md`)

`protocol/` is the **only legal boundary** connecting `integrations/` (AI harnesses) and `engine/` (pure sound engine).

## Rules
1. **Zero Harness Leakage:** `schemas/orchestra-signal.schema.json` MUST remain 100% tool- and IDE-agnostic (`startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, `budget_critical`, `routine_mist`). Never add Antigravity- or Claude-specific field names to `OrchestraSignal`.
2. **Strict Schema Validation:** Every example trace in `protocol/examples/*.jsonl` MUST validate cleanly against `schemas/orchestra-signal.schema.json`.
3. **Backward Compatibility:** Additive optional fields are allowed in `v1`; breaking changes require a version bump (`schema_version: "2.0"`) and an ADR in `decisions/`.
