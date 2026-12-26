# Rust Client SDK (`orchestra-client`)

Zero-async-runtime blocking/UDP client optimized for `<2 ms` synchronous CLI hooks (`orchestra-hook`).

```rust
let client = OrchestraClient::new("antigravity", "antigravity:proj-a");
client.emit(SignalType::AgentKilled, EmitOpts::count(3).pan(-0.3));
client.emit_custom("antigravity.swarm_wave_merged", EmitOpts::count(4));
client.mist("view_file");
```
