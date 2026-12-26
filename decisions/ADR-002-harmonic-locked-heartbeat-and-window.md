# ADR-002: Harmonic-Locked Living Heartbeat & Accumulation Window (`W`)

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/02-windowing-heartbeat-and-sync.md](../spec/02-windowing-heartbeat-and-sync.md)

## Context
Two core concepts emerged during design: (1) a user-configurable **sliding accumulation window `W`** (`150 ms – 3000 ms`) to group bursts of events, and (2) a **Living Heartbeat** acting as the master timekeeper and health summary. If the Heartbeat runs at an arbitrary fixed BPM unrelated to `W`, accumulated events fire out-of-phase with the pulse, and zooming out to a wider monitoring window feels disconnected from the system's "breathing."

Conversely, setting `Heartbeat Period == W` naively breaks down at extremes: `W = 200 ms` would produce a frantic `300 BPM` panic beat, while `W = 3000 ms` (`20 BPM`) would feel lifeless.

## Decision
1. **Harmonic Lock with Biological Comfort Bounds (`800–1500 ms` sweet spot):**
   - For `800 ms <= W <= 1500 ms`, **`T_hb_base = W`** (`40–75 BPM`, exact `1:1` breathing).
   - For `W < 800 ms`, double `T_hb_base` by clean powers of two (`2×W`, `4×W`) until `T_hb_base >= 800 ms`.
   - For `W > 1500 ms`, halve `T_hb_base` (`W/2`) until `T_hb_base <= 1500 ms`.
2. **Lub Downbeat Flush Synchronization:** Buffered foreground key events inside window `W` flush as **ONE unified gesture right on the next Heartbeat `Lub` downbeat** so the entire orchestra breathes as one organism.
3. **Phase Multiplies Heartbeat Only (Fixed `W`):** Health/Phase scales Heartbeat tempo (`Blocked = 0.75×`, `Flow = 1.0×`, `Distress = 1.45×–1.65×`) while `W` remains fixed and predictable.
4. **Scope-Driven Biological Scale & Body Resonance:**
   - **Single Agent:** Default `W = 600 ms`, nimble **`72 Hz`** cello-body Heartbeat.
   - **Active Swarm:** Default `W = 1100 ms`, warm **`60 Hz`** contrabass-body Heartbeat.
   - **Set of Swarms (Project):** Default `W = 1800 ms`, deep **`48 Hz`** concert-hall contrabass Heartbeat.
   *(Users can override `W` manually at any time.)*
5. **Gradual Physiological Recovery:** After a Distress spike, once `2–3` calm windows pass without new kills/errors (or immediately on a clean resolution), the Heartbeat decelerates smoothly over ~4 beats back to `1.0×` Flow.

## Alternatives Considered & Rejected
- **Independent Floating Debounce Timer:** Caused foreground chords to clash rhythmically off-beat against the Heartbeat pulse.
- **Sticky Distress Until Manual Reset:** Too annoying if a transient failure self-recovers; gradual physiological recovery feels alive and honest.
- **Shrinking `W` During Distress:** Made window aggregation count `x` inconsistent between calm and distressed runs, breaking deterministic proportionality.

## Consequences
- `engine/core/` couples `PulseEngine` and `WindowAccumulator` onto one deterministic master clock.
- Listening Scope is immediately recognizable by ear via both breathing cadence and Heartbeat physical body depth.
