# Spec 01: Lifecycle Phases, Listening Scopes & Salience Model

- **Governing ADRs:** [ADR-001](../decisions/ADR-001-salience-first-three-layer-model.md), [ADR-002](../decisions/ADR-002-harmonic-locked-heartbeat-and-window.md), [ADR-004](../decisions/ADR-004-pure-engine-vs-integrations-split.md)
- **Schema:** [protocol/schemas/orchestra-signal.schema.json](../protocol/schemas/orchestra-signal.schema.json)

---

## 1. Listening Scopes

The Conductor summarizes execution health at one of three user-selectable scopes. Switching scope automatically updates default `window_ms` and Heartbeat physical body pitch (unless manually overridden):

| Scope ID | Description | Default `window_ms` | Heartbeat Body Pitch |
| :--- | :--- | :--- | :--- |
| `single` | One individual agent session | `600 ms` | `72 Hz` (nimble cello body) |
| `swarm` | One coordinator + parallel workers (e.g. `/swarm`) | `1100 ms` | `60 Hz` (warm contrabass body) |
| `multi_swarm` | Set of concurrent swarms across a project | `1800 ms` | `48 Hz` (deep hall contrabass) |

---

## 2. Explicit Lifecycle Phases (Phases 0–6)

Every monitored scope is in **exactly one** active Phase at any instant:

| Phase | Enum | Trigger Condition | Heartbeat Multiplier | Acoustic Summary |
| :--- | :--- | :--- | :--- | :--- |
| **0** | `dormant` | Zero active agents / after Phase 6 ritardando completes | `0` (Silence) | True 0 dB silence. |
| **1** | `starting` | First `startup` signal arrives from `dormant` | `0.95×` (2-beat fade-in) | Awakening heartbeat + ascending open fifth (`C3→G3→D4`). |
| **2** | `flow` | Active thinking or routine operations; zero unresolved distress/blocks | `1.00×` | Quiet steady resting pulse + **Distant Mist only** for routine ops. |
| **3** | `milestone` | `agent_completed` arrives while other agents remain active | `1.04×` (brief 2-beat lift) | One gentle luminous completion clue (`Cmaj9`), returns to Phase 2. |
| **4** | `blocked` | One or more `blocked` signals awaiting human input | `0.75×` (patient slow breath) | Floating `Gsus4` with exponential backoff (`4s → 8s → 16s → 32s cap`). |
| **5** | `distress` | `agent_killed`, `escalate_human`, or `budget_critical` | `1.45×–1.65×` (proportional to `M(x)`) | Mist ducks `-8 dB`; ONE proportional foreground alert/gravity chord; gradual physiological recovery. |
| **6** | `completed` | All agents in scope reached idle/completed (`scope_idle: true`) | Ritardando (`1.15×`, `1.45×` spacing → `0`) | Final `Cadd9` cadence (or muted `Fm` on error) + 2–3 softening heartbeats fading to Phase 0. |

---

## 3. Canonical Semantic Signal Taxonomy

Integrations MUST map native harness hooks into one of these 7 canonical signals before emitting to `engine/`:

| `signal_type` | `salience` | Priority Rank | Meaning |
| :--- | :--- | :--- | :--- |
| `agent_killed` | `foreground_key` | 1 (Highest) | One or more agents terminated, killed, or crashed with error. |
| `escalate_human` | `foreground_key` | 1 (Highest) | High-risk command, safety denial, or repeated error loop (`k >= 3`). |
| `budget_critical` | `foreground_key` | 2 | Token budget or max invocation ceiling reached. |
| `blocked` | `foreground_key` | 3 | Waiting on human approval, question, or auth gate. |
| `agent_completed` | `foreground_key` | 4 | Task, test suite, subagent, or swarm wave completed cleanly. |
| `startup` | `foreground_key` | 5 | Session started or worker/swarm wave spawned. |
| `routine_mist` | `distant_mist` | — (Mist only) | File reads, edits, searches, formatting, routine shell checks. |
