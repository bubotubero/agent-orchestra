# Thin Client SDKs (`integrations/sdk/`)

Zero-dependency typed clients connecting any harness or custom script to `engine/daemon` (`127.0.0.1:19420`).

| SDK | Folder | Primary Consumers |
| :--- | :--- | :--- |
| **Rust (`orchestra-client`)** | [rust/](./rust/README.md) | `orchestra-hook` (`<2 ms` CLI emitter), native Rust tools |
| **TypeScript (`@agent-orchestra/sdk`)** | [typescript/](./typescript/README.md) | Antigravity MCP App side panel, VS Code & Cursor extensions |
| **Python (`agent-orchestra`)** | [python/](./python/README.md) | Antigravity Python SDK (`antigravity-sdk-python`), LangGraph/CrewAI scripts |

All three SDKs mirror the exact same fluent contract defined in [spec/06-code-api-and-harness-extensibility.md](../../spec/06-code-api-and-harness-extensibility.md):
- `register_harness(manifest)` — Handshake registering custom Bounded Musical Intent signals.
- `emit(signal_type, opts)` / `emit_custom(alias, opts)` — Fire-and-forget `<2 ms` HTTP/UDP emit.
- `mist(label)` — Routes routine activity to Layer 3 Distant Background Mist.
- `connect_stream()` — Optional bidirectional WebSocket (`PhaseChanged`, `WindowFlushed`, `set_window`, `set_soundpack`, `focus_scope`, `ack_distress`).
