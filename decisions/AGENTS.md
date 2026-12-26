# Rules for Architectural Decision Records (`decisions/AGENTS.md`)

This directory stores **WHY** every major architectural, mathematical, and acoustic decision in Agent Orchestra was made.

## Rules
1. **Append-Only Clarity:** Never silently erase historical reasoning. If a future decision reverses an earlier ADR, mark the old ADR `Status: Superseded by ADR-XXX` and link to the new ADR.
2. **Required Sections:** Every ADR file (`ADR-NNN-kebab-title.md`) MUST contain:
   - `Status` (`Accepted` | `Superseded` | `Proposed`) & `Date`
   - `Context` (the problem or user-feedback insight that triggered the decision)
   - `Decision` (the exact settled rule)
   - `Alternatives Considered & Rejected` (and why they failed)
   - `Consequences` (impacts on `protocol/`, `engine/`, `integrations/`, and `docs/`)
3. **Sync with Specs:** Whenever a new ADR is accepted, link it from the relevant `spec/*.md` file and `AGENTS.md` routing table.
