# Rules for Antigravity P0 Plugin (`integrations/antigravity/AGENTS.md`)

**Governing Docs:** [spec/01](../../spec/01-lifecycle-phases-and-salience.md), [spec/05](../../spec/05-transport-and-surface-contracts.md), Antigravity `plugins.md` & `hooks.md`

## Antigravity-Specific Contracts
1. **Native Plugin Root Layout:** Native plugins MUST place `plugin.json`, `hooks.json`, and `mcp_config.json` directly at `integrations/antigravity/` (never nest `hooks.json` under `hooks/`).
2. **Strict CamelCase Protojson:** Antigravity hook stdin/stdout uses strict camelCase JSON. Never emit unrecognized top-level keys on `stdout`.
3. **CLI vs. App Surface Degradation:**
   - On **Antigravity CLI (`agy`)**, stay 100% audio-focus-only (zero terminal clutter; users use native `Alt+S` `/swarm` and `Alt+J` `/agents`).
   - On **Antigravity App (Desktop 2.0)**, `mcp_config.json` mounts an optional **MCP App `aux_pane`** side-panel mixer connected to `ws://127.0.0.1:19420/v1/stream`.
4. **Exact Event Mapping:**
   - `SessionStart`, `PreToolUse(invoke_subagent|swarm:add)` → `startup` (`foreground_key`)
   - `Stop(NO_TOOL_CALL)` → `agent_completed` (`scope_idle = fullyIdle`)
   - `PreToolUse(manage_subagents:kill|swarm:kill)`, `Stop(ERROR|USER_CANCELED)` → `agent_killed`
   - `PreToolUse` matching `escalate_patterns` or `decision: force_ask/deny` → `escalate_human`
   - `PreToolUse(ask_question)` or `decision: ask` → `blocked`
   - `Stop(MAX_INVOCATIONS|MAX_TOKEN_BUDGET_EXCEEDED)` → `budget_critical`
   - `view_file`, `replace_file_content`, `write_to_file`, `grep_search`, `list_dir`, `PreInvocation` → `routine_mist` (`distant_mist`)
