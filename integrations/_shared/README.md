# `integrations/_shared` — `<2 ms` Emitter & Default Risk Patterns

Shared helpers consumed by all CLI and IDE adapters (`antigravity`, `claude-code`, `gemini-cli`, `vscode-cursor`, `jetbrains`):

1. **`orchestra-hook` (Planned Rust Binary):**
   - Reads raw hook JSON from `stdin`.
   - Applies the harness-specific mapper (`--harness antigravity|claude|gemini`) + `default-risk-policy.json` to emit one canonical `OrchestraSignal` (`protocol/schemas/orchestra-signal.schema.json`).
   - Sends fire-and-forget HTTP/UDP to `127.0.0.1:19420` with a `50 ms` connect timeout (auto-spawns `orchestra-daemon` once if enabled).
   - Prints `{}` (or `{"decision":"force_ask",...}` only when `enforce_gates: true`) on `stdout` and exits `0` in `<2 ms`.
2. **`default-risk-policy.json`:** Default observational risk & routine-mist classification rules validated against `protocol/schemas/risk-policy.schema.json`.
