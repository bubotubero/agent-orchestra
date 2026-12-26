# Spec 03: Deterministic Note Construction & Common-Tone Voice Leading

- **Governing ADRs:** [ADR-003](../decisions/ADR-003-proportional-window-aggregation-and-collisions.md), [ADR-005](../decisions/ADR-005-fluid-single-sound-customization-and-acoustics.md)

---

## 1. Functional Harmonic Vocabulary (Relative to Project Root Key)

Default project key is **C Major / Warm Lydian** (`root_midi = 60`, user-transposable). Extended 9th and suspended voicings avoid harsh tritones and maximize shared pivot tones between transitions:

| Signal Category (`d`) | Tier `x = 1` (`M <= 0.35`) | Tier `2 <= x <= 4` (`0.35 < M <= 0.70`) | Tier `x >= 5` (`M > 0.70`) | Musical Meaning |
| :--- | :--- | :--- | :--- | :--- |
| `startup` | `[C3, G3, D4]` | `[C3, G3, D4, E4]` | `[C2, G2, C3, G3, D4]` | Warm awakening open fifth |
| `agent_completed` | `[C4, E4, G4]` | `[C4, E4, G4, B4]` | `[C2, C3, G3, D4, E4]` | Luminous `Cmaj9`/`Cadd9` resolution |
| `agent_killed` | `[G3 → Eb3]` (solo drop) | `[C3, G3, Eb3]` (octave gravity) | `[C2, G2, C3, Eb3, G3]` (full `Cm` gravity) | Descending minor weight |
| `escalate_human` | `[C3, D3, Eb3, G3]` | `[C2, G2, C3, D3, Eb3, G3]` | `[C2, G2, C3, D3, Eb3, G3]` + horn swell | Noble `Cm(add9)` attention |
| `blocked` | `[G3, C4, D4, G4]` | `[G2, G3, C4, D4, G4]` | `[G2, D3, G3, C4, D4]` | Floating `Gsus4` ("waiting on you") |
| `budget_critical` | `[A2, E3, B3, C4]` | `[C2, A2, E3, B3, C4]` | `[F2, C3, A3, E4]` → `[C2, G2, E3]` sigh | Warm density & exhale |
| `routine_mist` | Single soft note from `[C3, G3, C4, D4, E4]` | Blurred 2-note fifth in Mist bus | Blurred `Cmaj9` mist wash | Ambient peripheral motion |

---

## 2. Common-Tone Voice-Leading Tie Solver

Before triggering a new foreground chord $V_k$ after previous chord $V_{k-1}$:
1. For each pitch $f \in V_k$, check if any pitch $f_{\text{prev}} \in V_{k-1}$ satisfies $|f - f_{\text{prev}}| / f < 0.008$ (within ~14 cents).
2. If matched **and** `soundpack.sustain_class != PluckedDecay`:
   - Mark the note `is_tied = true`.
   - Attenuate attack amplitude by `-2.2 dB` and lengthen attack time by `1.45×` (or apply a live `kira::Tween` expression curve to the still-ringing voice), eliminating percussive re-strikes on shared tones.

---

## 3. Bit-Exact Determinism Contract (Hermann Reproducibility)

1. **Seeded PRNG Only:** Every micro-detune, player entry offset, and hall impulse response MUST derive from deterministic **Mulberry32** seeded by `(soundpack_id_hash, note_freq_cent, round_robin_idx)`.
2. **Deterministic Round-Robin:** `round_robin_idx = (global_seq_id + voice_idx) % patch.round_robin_count`.
3. **Verification Requirement:** Replaying any `protocol/examples/*.jsonl` trace twice with identical `(window_ms, scope, soundpack)` MUST yield an identical SHA-256 hash of rendered stereo PCM frames.
