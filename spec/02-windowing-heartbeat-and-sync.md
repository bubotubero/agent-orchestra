# Spec 02: Harmonic-Locked Heartbeat, Sliding Window (`W`) & Synchronization

- **Governing ADRs:** [ADR-002](../decisions/ADR-002-harmonic-locked-heartbeat-and-window.md), [ADR-003](../decisions/ADR-003-proportional-window-aggregation-and-collisions.md)

---

## 1. Window-to-Heartbeat Harmonic Lock Formula

Given user-configured `window_ms` $\in [150, 3000]$ (default set by Listening Scope):

1. Compute baseline resting Heartbeat period $T_{\text{hb,base}}(W)$ inside the biological comfort band $[800\text{ ms},\ 1500\text{ ms}]$ (`40–75 BPM`):
   ```text
   T = window_ms
   while T < 800:  T = T * 2    // clean power-of-2 multiple (2xW, 4xW)
   while T > 1500: T = T / 2    // clean half-window subdivision (W/2)
   T_hb_base = T
   ```
   - Examples:
     - `W = 600 ms` (Single Agent) → `T_hb_base = 1200 ms` (`50 BPM`, 1 Heartbeat per `2×W`).
     - `W = 1100 ms` (Swarm) → `T_hb_base = 1100 ms` (`54.5 BPM`, exact `1:1` lock).
     - `W = 1800 ms` (Multi-Swarm) → `T_hb_base = 900 ms` (`66.7 BPM`, `W/2` lock).
2. Apply active Phase multiplier $m_{\text{phase}}$ to get live Heartbeat interval $T_{\text{hb}} = T_{\text{hb,base}} / m_{\text{phase}}$, clamped strictly to $[560\text{ ms},\ 1600\text{ ms}]$ (`37.5–107 BPM`) so the pulse never becomes frantic or comatose.
3. The `Lub` and `Dub` sub-beats inside one Heartbeat cycle are separated by $\Delta_{\text{lub-dub}} = \text{clamp}(0.24 \cdot T_{\text{hb}},\ 185\text{ ms},\ 310\text{ ms})$, with `Dub` attenuated `-3.5 dB` relative to `Lub`.

---

## 2. Sliding-Window Accumulation & `Lub` Downbeat Flush

1. All incoming `foreground_key` signals are accumulated in a map keyed by `signal_type`, incrementing `count[d] += signal.count` (default `1`).
2. **Downbeat Flush:** On each Heartbeat `Lub` downbeat (or window boundary locked to `Lub`), the accumulator flushes **at most ONE primary foreground gesture**:
   - **Single Category Present:** Emit ONE unified gesture for category `d` with count `x = count[d]`.
   - **Multiple Competing Categories Present (Collision Rule):**
     1. Sort present categories by **Salience Priority Rank** (`agent_killed` / `escalate_human` > `budget_critical` > `blocked` > `agent_completed` > `startup`).
     2. The **#1 highest-salience category** fires immediately on the current `Lub` downbeat and sets the active Phase.
     3. Any **secondary category** (e.g. `agent_completed` arriving in the same window as `agent_killed`) is deferred to the **next Heartbeat `Lub` downbeat** (`+1 beat` soft stagger) so conflicting harmonies never clash simultaneously.

---

## 3. Proportional Scaling Magnitude `M(x)`

For any foreground key event category `d` with accumulated count `x >= 1` inside window `W`:

$$M(x) = \text{clamp}\left(\frac{\log_2(1 + x)}{\log_2(1 + x_{\text{ref}})},\ 0.0,\ 1.0\right), \quad x_{\text{ref}} = 9$$

| Accumulated Count (`x`) | `M(x)` | Controlled Gain Offset | Orchestration Tier | Distress Heartbeat Multiplier |
| :--- | :--- | :--- | :--- | :--- |
| `x = 1` | `0.30` | `+1.1 dB` | Solo voice (intimate) | `1.30×` |
| `x = 3` | `0.60` | `+2.3 dB` | Chamber duo / octave | `1.45×` |
| `x = 5` | `0.78` | `+3.0 dB` | Small ensemble | `1.55×` |
| `x >= 9` | `1.00` | `+3.8 dB` (hard cap) | Full section + low bass/horn | `1.65×` |

---

## 4. Gradual Physiological Recovery & Blocked Backoff

- **Distress Recovery (Phase 5 → Phase 2):**
  - Track `calm_windows_since_distress`.
  - Once `calm_windows_since_distress >= 2` (or immediately on a clean `agent_completed` resolution), step the Heartbeat multiplier smoothly downward toward `1.00×` by `25%` of the remaining delta per beat (`4 beats` to full calm), releasing Mist ducking smoothly over `650 ms`.
- **Blocked Exponential Backoff (Phase 4):**
  - While an unresolved `blocked` signal persists, repeat the floating `Gsus4` cue at intervals `4s → 8s → 16s → 32s` (capped at `32s`), resetting immediately when resolved or denied.
