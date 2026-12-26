# Rules for Normative Specifications (`spec/AGENTS.md`)

This directory defines **WHAT** the system MUST do—exact formulas, state transitions, acoustic budgets, and transport contracts.

## Rules
1. **Normative Language:** Use RFC 2119 keywords (`MUST`, `SHOULD`, `MAY`) for testable requirements.
2. **Traceability to ADRs:** Every specification file MUST cite its governing `decisions/ADR-*.md` records in the header.
3. **Engine Purity:** `spec/02`, `spec/03`, and `spec/04` MUST NOT reference AI harness tool names (`view_file`, `PreToolUse`, etc.); harness-specific mappings belong strictly in `spec/01` (salience examples) and `spec/05` (adapter contracts).
4. **Schema Alignment:** Any field name or enum value written in `spec/*.md` MUST match `protocol/schemas/*.schema.json` verbatim.
