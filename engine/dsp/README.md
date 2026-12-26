# `engine/dsp` — Hybrid Sample/Physical-Modeling DSP & Concert Hall Renderer

Cross-platform real-time audio rendering engine powered by `kira` (sample playback, clocks, smooth live `Tween` expression curves, mixer tracks) and `fundsp` (physical-modeling fallbacks, wooden body formants, bridge notch EQ, `3.4 s` concert-hall convolution, and soft-knee `tanh` limiting).

## Bus Architecture
1. **`hbBus` (Layer 1 — Living Heartbeat):** Center-panned `48–72 Hz` sub-body + `2.05×` wooden overtone (`190 Hz` LPF) with `16%` hall coupling.
2. **`fgBus` (Layer 2 — Foreground Key Cues):** Haas podium staging (`33 ms` pre-delay, `32–46%` hall wet) driven by `M(x)`.
3. **`mistBus` (Layer 3 — Distant Background Mist):** `820 Hz` silk LPF → `-8 dB` auto-ducker → `86%` hall wet (`-32 dB` nominal ceiling).
