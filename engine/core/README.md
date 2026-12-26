# `engine/core` — Pure Deterministic Composition, Heartbeat & Windowing

Zero-OS-dependency Rust library (compiles to native and `wasm32-unknown-unknown`).

## Planned Modules
- `pulse.rs`: Harmonic-locked `PulseEngine` computing $T_{\text{hb,base}}(W) \in [800, 1500]\text{ ms}$, Phase `0..6` multipliers, scope body pitch (`72 / 60 / 48 Hz`), and 4-beat gradual physiological recovery cooldown.
- `window.rs`: `WindowAccumulator` grouping `x` foreground key events of type `d` inside `window_ms`, computing $M(x) = \log_2(1+x)/\log_2(10)$, resolving competing categories via Salience Priority + `+1 beat` soft staggering, and flushing strictly on the Heartbeat `Lub` downbeat.
- `harmony.rs`: Functional harmonic voicings (`Cmaj9`, `Fmaj9`, `Gsus4`, `Cm(add9)`), Common-Tone Tie Solver, and deterministic score fingerprinting.
- `adapter.rs`: `FluidAdapter` trait translating abstract `SymbolicGesture` + `M(x)` into concrete per-voice single-sound parameters based on `SoundProfile` capabilities (`BowedSustain` vs `PluckedDecay` vs `SynthPad`).
