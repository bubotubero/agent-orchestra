# Spec 04: Single-Sound Customization, Fluid Adaptation & Psychoacoustic Budgets

- **Governing ADRs:** [ADR-001](../decisions/ADR-001-salience-first-three-layer-model.md), [ADR-005](../decisions/ADR-005-fluid-single-sound-customization-and-acoustics.md)
- **Schema:** [protocol/schemas/soundpack-manifest.schema.json](../protocol/schemas/soundpack-manifest.schema.json)

---

## 1. The Six Single-Sound Customization Domains (`kira` / `fundsp` / `SFZ 2.0`)

Every voice slot declared inside a `soundpack.toml` exposes six orthogonal single-sound parameter domains:

| Domain | Parameters | Runtime Driver |
| :--- | :--- | :--- |
| **A. Pitch & Micro-Motion** | `base_pitch_hz`, `unison_voices`, `detune_spread_cents`, `pitcheg`, `vibrato_rate_hz`, `vibrato_delay_ms` | `M(x)` widens unison spread (`0c → ±8c`); Heartbeat uses downward `pitcheg` (`f_body → 0.64 * f_body`). |
| **B. Articulation & Round-Robin** | `model`, `velocity_layers`, `round_robin_count` | Deterministic `seq_id mod N_rr` eliminates robotic repetition. |
| **C. Envelopes & Tweens (`ampeg`)** | `attack_ms`, `hold_ms`, `release_sec`, `attack_curve: "raised_cosine"` | Raised-cosine S-curve (`>= 15 ms`) guarantees zero click discontinuities; tied common tones scale attack `1.45×`. |
| **D. Spectral & Formant (`fileg`)** | `lowpass_hz`, `formant_hz`, `formant_gain_db`, `bridge_notch_hz` (`1400 Hz`, `-3.8 dB`) | Auto-tames bright packs (`base_centroid_hz > 1600 Hz`) and carves `-4 dB` at `580 Hz` on background buses during alerts. |
| **E. 2D Stage & Hall Reverb** | `pan_azimuth`, `stage_depth` (`0.0` podium → `1.0` back riser), `pre_delay_ms`, `wet_send` | Haas podium precedence (`33 ms` pre-delay / `22%` wet for foreground alerts vs. `12 ms` / `86%` wet for Distant Mist). |
| **F. Quantization & Roll** | `strum_stagger_ms`, `sustain_class` (`BowedSustain` \| `PluckedDecay` \| `SynthPad`) | Prevents phase spikes on simultaneous downbeat notes and drives fluid adaptation below. |

---

## 2. Fluid Adaptation Rules (`FluidAdapter`)

When a user swaps Soundpacks, `engine/core` inspects `SoundProfile` capabilities and adapts automatically:
1. **`sustain_class == "BowedSustain"`:** High-`x` events render continuous multi-player swells with tied common tones.
2. **`sustain_class == "PluckedDecay"` (e.g. Harp/Marimba):** High-`x` events automatically roll into a golden-ratio arpeggio cascade (`stagger_ms * 1.18`) and boost hall wet send `+16%` so non-sustaining instruments sound lush and full without unnatural sample looping.
3. **`base_centroid_hz > 1600` (e.g. Raw Synth):** Master warmth low-pass automatically clamps to `min(3100, 1950 * (1600 / base_centroid_hz))` Hz.

---

## 3. Hard Psychoacoustic Comfort & Anti-Fatigue Budgets

Every Soundpack and DSP build MUST pass these 48 kHz FFT assertions:
- **Zero Clicks:** Second-derivative sample acceleration `maxClickAccel < 0.012`.
- **Distant Mist Restraint:** Routine ops bus RMS `<= -28 dB`, spectral centroid `< 650 Hz`, Hall wet send `>= 80%`, LPF `<= 900 Hz`.
- **Anti-Fatigue Upper Air:** Energy above `2.5 kHz` MUST remain `<= -24 dB` relative to the `80–2200 Hz` warm band.
- **No Jump-Scares:** Foreground `x = 9` proportional peak MUST remain `< 0.92` linear (`<= +4.5 dB` RMS above nominal flow) via analog `tanh` soft-knee limiting.
- **Laptop + Headphone Heartbeat Audibility:** Heartbeat blends primary sub-body (`48–72 Hz`) with a `2.05×` wooden overtone (`98–150 Hz`) low-passed at `190 Hz`.
