# Rules for the Pure Sound Engine (`engine/AGENTS.md`)

**Governing Docs:** [ADR-002](../decisions/ADR-002-harmonic-locked-heartbeat-and-window.md), [ADR-003](../decisions/ADR-003-proportional-window-aggregation-and-collisions.md), [ADR-004](../decisions/ADR-004-pure-engine-vs-integrations-split.md), [ADR-005](../decisions/ADR-005-fluid-single-sound-customization-and-acoustics.md), [spec/02..04](../spec/)

## Strict Engine Purity & Real-Time Safety Rules
1. **Zero AI/IDE Knowledge:** Never import, mention, or branch on Antigravity, Claude, Gemini, VS Code, JetBrains, shell commands, or filenames inside `engine/`. Consume ONLY `OrchestraSignal` (`protocol/schemas/orchestra-signal.schema.json`).
2. **WASM-Ready `engine/core/`:** `engine/core/` MUST have zero OS audio, filesystem, or network dependencies so it compiles identically to native Rust and WebAssembly (for the GitHub Pages interactive portal).
3. **Real-Time Audio Thread Discipline (`engine/dsp/`):** Zero heap allocations, zero mutex locks, and zero blocking I/O on the audio callback thread. Communicate with `engine/daemon/` via lock-free ring buffers.
4. **Bit-Exact Determinism:** Use seeded Mulberry32 PRNG and deterministic round-robin indices (`seq_id mod N_rr`). Never call `rand::thread_rng()`.
5. **Psychoacoustic Comfort Gate:** Every change to `engine/dsp/` MUST pass the 48 kHz FFT comfort assertions (`maxClickAccel < 0.012`, Mist `<= -28 dB`, upper air `<= -24 dB` above `2.5 kHz`, no jump-scares).
