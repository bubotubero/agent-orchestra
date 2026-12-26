# Claude Code Integration (`integrations/claude-code`) — P1

Maps Claude Code `.claude-plugin` lifecycle hooks (`SessionStart`, `PreToolUse`, `PostToolUse`, `Notification`, `Stop`, `SubagentStop`) to canonical `protocol/` `OrchestraSignal` payloads via `orchestra-hook --harness claude`.

- **CLI UX:** Audio-focus-only (zero terminal chrome).
- **Salience Mapping:** `Bash` matching `escalate_patterns` → `escalate_human`; `Notification(permission_prompt)` → `blocked`; `SubagentStop` → `agent_completed` or `agent_killed`; `Read`/`Edit`/`Grep`/`Glob` → `routine_mist`.
