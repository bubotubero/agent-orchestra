---
name: agent-orchestra-control
description: Control Agent Orchestra sound levels, mute state, 3-layer mix, soundpack, listening scope, and alert acknowledgement.
---

# Agent Orchestra Sound Control

Use the `agent-orchestra` MCP tools (or `orchestra-ctl` CLI) when the user asks to adjust plugin sounds:

- **Master Volume / Mute:** `orchestra_set_volume` (`0.0..1.5`) or `orchestra_mute` (`true` / `false`).
- **3-Layer Mixer:** `orchestra_set_mix` (`heartbeat_gain`, `foreground_gain`, `mist_gain`).
- **Soundpack:** `orchestra_set_soundpack` (`chamber-orchestra`, `concert-harp-marimba`, `warm-analog-ambient`).
- **Scope & Focus:** `orchestra_set_scope` (`single` | `swarm` | `multi_swarm`), `orchestra_focus_scope`.
- **Resolve Alerts:** `orchestra_ack_distress` to clear Phase 4/5 holding or distress cues.
- **Status:** `orchestra_get_status` to inspect current levels, phase, BPM, and active voices.
