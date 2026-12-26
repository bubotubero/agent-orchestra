# ADR-005: Fluid Single-Sound Customization & Psychoacoustic Foundations

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/04-sound-customization-and-fluid-mixing.md](../spec/04-sound-customization-and-fluid-mixing.md)

## Context
Naive oscillator synthesis (dry sawtooth/triangle waves with fast attacks and literal triad intervals) sounded harsh and "arcade-like" during early auditioning. Real orchestras sound warm, cohesive, and effortless to listen to for hours because of physical acoustics, shared hall reflections, and perceptual grouping. Furthermore, users should be able to swap sound libraries (*Chamber Strings & Felt Piano* → *Kyoto Concert Harp & Marimba* → *Warm Tape Analog*) without rewriting any composition or windowing logic.

## Decision
1. **Ground All DSP Rules in Peer-Reviewed Orchestration & Sonification Research:**
   - **McAdams, Goodchild & Soden (McGill ACTOR Project, 2022–2025) & Bregman (*Auditory Scene Analysis*, 1990):** Achieve warm background blend via synchronized onsets, common-tone voice leading (`Cmaj9 → Fmaj9 → G9sus4 → Cadd9`), and shared hall reflections; achieve effortless foreground segregation on Distress/Blocked via formant contrast (`450–900 Hz` muted French horn), rhythmic shift, stage advancement (Haas pre-delay `33 ms` podium vs. `12 ms` back riser), and `-8 dB` mist ducking—never harsh volume spikes.
   - **Hermann (*The Sonification Handbook*, Ch. 7 & 18):** Guarantee objective, systematic, bit-exact reproducible audio via deterministic Mulberry32 PRNG and seeded round-robin indexing (`seq_id mod N_rr`).
   - **Vickers & Barrass (2011) / Gaver (*Ecological Listening*):** Prevent ear fatigue via raised-cosine S-curve attacks (`>= 15 ms`, `maxClickAccel < 0.012`), `-3.8 dB` bridge notch at `1.4 kHz` (eliminating nasal buzz), and upper-band silk roll-off (`< -24 dB` above `2.5 kHz`).
2. **Six Single-Sound Customization Domains (`kira` / `fundsp` / `SFZ 2.0`):**
   Every soundpack declares physical capabilities (`sustain_class`, `base_centroid_hz`, `natural_decay_ms`) across 6 domains: (A) Pitch/Unison/Vibrato, (B) Articulation/Velocity/Round-Robin, (C) Multi-Stage AHDSR & Live Tweens, (D) Spectral/Formant Filters, (E) 2D Stage Depth & Hall Convolution, (F) Clock Quantization & Chord Roll Stagger.
3. **Fluid Adaptation (`FluidAdapter`):**
   - `BowedSustain` packs bow continuous swells on large `x` and tie common tones via legato expression.
   - `PluckedDecay` packs (Harp/Marimba) automatically adapt large `x` into golden-ratio arpeggio cascades (`+18%` stagger) + longer hall-reverb tails.
   - Bright packs (`base_centroid_hz > 1600 Hz`) automatically receive proportional low-pass warmth taming.

## Alternatives Considered & Rejected
- **Hardcoded Oscillator Presets:** Broke whenever switching between sustaining (strings) and non-sustaining (harp/marimba) sound libraries.
- **Unfiltered Raw Samples/Waves Without Shared Room IR:** Individual voices floated disconnectedly rather than merging into one cohesive ensemble.

## Consequences
- Sound designers can author new TOML soundpacks in `engine/soundpacks/` and the core compositional engine adapts fluidly without a single Rust code change.
