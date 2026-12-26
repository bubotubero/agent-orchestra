# ADR-003: Proportional Sliding-Window Aggregation & Multi-Event Collisions

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/02-windowing-heartbeat-and-sync.md](../spec/02-windowing-heartbeat-and-sync.md), [spec/03-note-construction-and-voice-leading.md](../spec/03-note-construction-and-voice-leading.md)

## Context
In a large swarm, a bad plan or runaway loop can trigger mass events in under a second—for example, **killing 9 worker agents inside one short window `W`**. Playing 9 separate kill sounds creates chaotic mud, while dropping 8 of them (strict deduplication) hides the critical difference between killing 1 stray subagent vs. wiping out an entire 9-agent swarm.

Similarly, inside a single `1100 ms` Swarm window, competing key events can arrive together (e.g., `3 agents completed` AND `2 agents killed`).

## Decision
1. **One Unified Proportional Gesture per Window `W`:**
   - Regardless of whether `x = 1`, `x = 3`, or `x = 9` events of key type `d` occur inside window `W`, the engine emits **strictly ONE unified harmonic gesture** on the next Heartbeat `Lub` downbeat.
   - Proportional impact scales logarithmically via:
     $$M(x) = \text{clamp}\left(\frac{\log_2(1 + x)}{\log_2(10)},\ 0.0,\ 1.0\right)$$
   - `M(x)` drives **orchestration depth + subtle controlled loudness (`+0` to `+3.8 dB` cap) + resonant tail length + Heartbeat distress lift**:
     - `x = 1` (`M = 0.30`): Solo muted cello descending drop (`G3 → Eb3`), subtle `+1.1 dB`, mild pulse lift.
     - `x = 3` (`M = 0.60`): Cello + viola octave gravity (`C3-G3-Eb3`), `+2.3 dB`, moderate pulse lift.
     - `x = 9` (`M = 1.00`): Full contrabass + cello + muted French horn gravity chord (`C2-G2-C3-Eb3-G3`), `+3.8 dB` soft-capped, longer hall tail, full Phase 5 Distress pulse.
2. **Competing Categories in the Same Window (Salience Priority + Soft Staggering):**
   - Strict priority hierarchy: **`agent_killed` / `escalate_human` > `budget_critical` > `blocked` > `agent_completed` > `startup`**.
   - The highest-salience category owns the Heartbeat `Lub` downbeat and sets the active Phase; any secondary key category in that same window gently resolves on the **next beat** so conflicting chords never clash simultaneously.

## Alternatives Considered & Rejected
- **Strict Rate-Limiting / Deduplication (`drop x-1`):** Loses critical swarm-scale magnitude (1 kill sounds identical to 9 kills).
- **Pure Volume Scaling Only:** Pushing volume high enough to distinguish `x=9` from `x=1` causes startling jump-scares; orchestration weight (adding lower instruments + richer harmony) communicates gravity far more pleasantly.
- **Simultaneous Left/Right Clash on Competing Categories:** Playing Major resolution and Minor kill chord at the exact same millisecond creates ugly dissonance.

## Consequences
- Swarms scale cleanly from 1 to 50+ agents with zero audio clutter.
- `x=1` vs `x=3` vs `x=9` produces monotonic, dignified acoustic weight verified by our 48 kHz psychoacoustic testbench.
