# ADR-001: Salience-First Three-Layer Acoustic Model

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related Specs:** [spec/01-lifecycle-phases-and-salience.md](../spec/01-lifecycle-phases-and-salience.md)

## Context
Early prototypes (v1–v3) mapped every low-level tool call (`view_file`, `replace_file_content`, `grep_search`, `run_command`) to distinct foreground harmonic progressions (`I → IV → V → I`). While musically clever in short 10-second demos, real listening evaluation revealed a fatal flaw for daily developer use: **a coding agent fires dozens of routine reads and edits per minute, causing rapid cognitive overload and listener fatigue.**

Developers managing single agents or multi-agent swarms do not need a foreground chord every time a file is read—they need **continuous peripheral confidence that the system is alive**, plus **clear, unmistakable harmonic clues only when something truly matters** (startup, milestones/completions, agents killed, human escalations, blockages, or resource limits).

## Decision
Separate the entire Agent Orchestra soundscape into **three strictly isolated acoustic layers**:

1. **Layer 1 — Living Heartbeat (Core Status Summary):** The primary voice of the system. A soft, organic `lub-dub` acoustic body pulse summarizes real-time vitality and lifecycle Phase (`0..6`) for the selected scope (`Single Agent`, `Swarm`, or `Set of Swarms`).
2. **Layer 2 — Foreground Key-Event Cues (Attention & Milestones Only):** Clear, warm harmonic gestures fire exclusively for high-salience events: `startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, and `budget_critical`.
3. **Layer 3 — Distant Background Mist (Routine Activity Wash):** All routine low-salience operations (`view_file`, `replace_file_content`, `grep_search`, routine checks) dissolve into a heavily reverberated (`86%` wet, `3.4 s` hall tail), low-passed (`820 Hz`), `-32 dB` distant room wash (with a user mixer slider down to `0%` OFF).

## Alternatives Considered & Rejected
- **Per-Operation Foreground Melodies (v1–v3):** Sounded busy and tiring during realistic multi-agent workloads; obscured genuinely urgent events.
- **Pure Notification Beeps / Earcons (Silence Otherwise):** Failed to convey "life" during long thinking turns (leaving users wondering if an agent hung) and lacked the polyphonic swarm-summary affordances of a continuous musical organism.

## Consequences
- `protocol/` explicitly separates `salience: "foreground_key"` from `salience: "distant_mist"`.
- `engine/dsp/` maintains three independent gain buses (`hbBus`, `fgBus`, `mistBus`) with automatic `-8 dB` mist ducking when foreground Distress/Blocked cues play.
- Average developers can leave Agent Orchestra running for multi-hour sessions without ear fatigue.
