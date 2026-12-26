# ADR-009: Two-Tier Scale-Invariant Swarm Bed & Decoupled Heartbeat Clock

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** Spec 02 (Pulse & Windowing), Spec 03 (Harmony), Spec 04 (Mix & Comfort)

## Context

When scaling Agent Orchestra from a single agent (`n = 1`) to large multi-team swarms (`n = 40+`), translating every routine operation (`read`, `edit`, `grep`, `tool`) into discrete foreground notes or individual mist plucks on a fixed grid creates auditory clutter, voice exhaustion, and listener fatigue. Furthermore, tying telemetry aggregation windows directly to musical playback tempo prevented the heartbeat from feeling calm and organic at high agent counts.

## Decision

We adopt a **Two-Tier Scale-Invariant Acoustic Architecture** anchored to a decoupled living heartbeat:

1. **Two-Tier Acoustic Separation (Swarm Bed vs. Foreground):**
   - Routine telemetry dissolves logarithmically into a permanent **3-voice ambient Swarm Bed** (`C3, G3, D4` — MIDI 48, 55, 62) modulated by `norm_density = ln(1 + routine_count) / ln(1 + n * 4)`. Filter cutoff opens smoothly from `450 Hz → 1800 Hz` and gain scales gently (`0.18 → 0.40`) without ever increasing raw polyphony.
   - Only high-salience transitions (session start, milestones, human gates, fail bursts, escalations) enter the foreground queue.
   - Scale-adaptive routine texture is automatic by default (`Solo`: soft plucks, `Chamber`: blend, `MultiTeam`: continuous Swarm Bed), with an optional render-layer-only override (`Auto · Bed · Tactile`) in the web score UI that never alters protocol or state-machine behavior.

2. **Decoupled Telemetry Window (`w`) & Musical Clock (`66–68 BPM`):**
   - The telemetry window scales adaptively (`Solo`: `200 ms`, `Chamber`: `500 ms`, `MultiTeam`: `1000 ms`) independently of the musical clock.
   - Foreground downbeats and 4-beat measure boundaries snap strictly to a living heartbeat (`66–68 BPM`, EMA-smoothed breathing tied to `norm_density`).

3. **State-Driven Harmonic Arc (`sus4` Tension & Half-Step Resolution):**
   - **Flow:** Open C pentatonic / open-5th bed (`C3, G3, D4`).
   - **Blocked (Holding):** Tracks a `holding_agents` set. Strictly on every 4th beat (`beat_index % 4 == 0`), emits a gentle double-tick `F4` (`349.23 Hz`) `sus4` hint (adding an upper fifth `C5` when `holding_agents.len() > 1`). Never ducks or lowers other layers.
   - **Resolve:** Clearing the last holding agent immediately disarms the 4th-beat hint (zero post-resolve leak) and voice-leads `F4 → E4` (`329.63 Hz`) on the next downbeat.
   - **Completed:** Blooms into a lush `Cadd9` (`C3, G3, D4, E4, G4`) cadence and fades the Swarm Bed smoothly to quiet rest over `1800 ms`.
   - **Fail / Escalate:** Brief beat-aligned `F#4` / `F#5` dissonance with transient `-3 dB` / `300 ms` bed ducking.

4. **Hard Polyphony Ceiling & Bus Cleanliness:**
   - `MAX_TOTAL_VOICES = 8` (`3` permanent bed + `1` heartbeat + `4` foreground/mist with `25 ms` fade-out voice stealing).
   - An `80 Hz` stereo high-pass filter on Bed + Foreground keeps the Heartbeat's low-end thump pristine, followed by a `-1 dBFS` (`0.891`) soft-knee limiter.
   - Parallel `EmitHaptic` cues accompany downbeats and foreground state shifts.

## Alternatives Considered & Rejected

- **Uniform-Coalescing Plucks at 40+ Agents:** Keeping discrete plucks or individual mist voices per routine event saturates polyphony, creates rhythmic chatter, and fatigues listeners within minutes.
- **Shared Master Dynamics Compressor:** Placing a bus compressor across Bed, Heartbeat, and Foreground caused holding cues to audibly pump and lower other active layers. Replaced with independent bus headroom, `80 Hz` HPF, `-3 dB` transient bed ducking on `Fail`/`Escalate` only, and a `-1 dBFS` soft-knee limiter.
- **Continuous Holding Drone:** Sustained drones during long human approval waits became intrusive and fatiguing. Replaced with a zero-drone `F4` (`sus4`) double-tick strictly on `beat_index % 4 == 0` that resolves downward (`F4 → E4`) on approval.

## Consequences

- 40+ concurrent agents sound as calm, spacious, and legible as 4 agents, with zero clipping or voice-count inflation.
- Holding states remain unmistakably audible on every 4th beat without alarm fatigue or volume pumping, and resolve cleanly via `F4 → E4`.
- All new behavior is verified by deterministic golden trace `05-forty-agent-multi-team.jsonl` and 48 kHz stereo comfort tests in `orchestra-dsp`.
