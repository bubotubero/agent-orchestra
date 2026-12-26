# Agent Orchestra

When you run AI agents in parallel—whether a single long-running worker or dozens of concurrent agents across multiple swarms—visual dashboards stop scaling. Terminal logs scroll too fast to read, notification popups break focus, and naive alerts that beep indiscriminately on every tool call become exhausting within minutes.

I built **Agent Orchestra** to treat agent execution like an acoustic instrument instead of an alarm system. Human hearing is naturally polyphonic: you can ignore a calm, steady pulse for hours while noticing immediately when the tempo shifts, a subtle unresolved harmonic tints every fourth beat because an agent is waiting for approval, or a deep brass cue signals that several workers were just killed.

**Live interactive score (no install):** [bubotubero.github.io/agent-orchestra](https://bubotubero.github.io/agent-orchestra/)

---

## Install

### Antigravity *(macOS, Windows, Linux — no Rust toolchain required)*

```bash
git clone https://github.com/bubotubero/agent-orchestra.git
agy plugin install ./agent-orchestra/integrations/antigravity
```

On first run, the plugin downloads the SHA-256-verified native binaries (`orchestra-hook` and `orchestra-daemon`) from GitHub Releases and starts the local loopback daemon (`127.0.0.1:19420`) in the background. Every subsequent hook call runs in under `2 ms` and fails open if the daemon is offline.

### Build & verify from source

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python3 scripts/verify_repo.py
```

---

## How it sounds

Instead of giving every tool call the same weight, Agent Orchestra separates execution telemetry into three acoustic layers that scale cleanly to any number of concurrent agents ([ADR-001](./decisions/ADR-001-salience-first-three-layer-model.md)):

1. **Living Heartbeat (summary of life).** A low, organic `lub-dub` body pulse tracks the health and lifecycle phase (`0–6`) of your monitored scope—deepening from `72 Hz` (single agent) to `60 Hz` (swarm) to `48 Hz` (multi-swarm). Its tempo locks harmonically to the accumulation window `W`, elevates during distress, and cools down gradually over four calm beats. While an agent is blocked or waiting on human escalation, a soft unresolved harmonic tints **every 4th `Lub` beat** (with zero constant drone) until resolved.
2. **Foreground Key Cues (attention and milestones only).** Only high-salience events (`startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, `attention_resolved`, `budget_critical`) play in the foreground, quantized to the heartbeat `Lub` downbeat. If `x` events arrive inside window `W`, they collapse into **one** unified gesture scaled logarithmically by `M(x) = log2(1 + x) / log2(10)`. Competing event categories stagger by `+1 beat` so chords never clash.
3. **Routine Activity Layer (`Mist` · `Tactile` · `Hybrid`).** Routine file reads, edits, searches, and builds never trigger alarms. Choose between a heavily reverberated `-32 dB` distant concert-hall **Mist**, crisp density-capped soundpack-matched **Tactile** footprints (felt pizzicato, rosewood marimba, or warm Rhodes tines), or a **Hybrid** blend—all automatically ducking `-8 dB` during foreground warnings.

Three swappable TOML soundpacks ship in `engine/soundpacks/`: `chamber-orchestra`, `concert-harp-marimba`, and `warm-analog-ambient`. All audio synthesis is 100% deterministic (Mulberry32 PRNG), so replaying any JSONL trace produces bit-exact stereo PCM.

---

## Repository layout

The sound engine (`engine/`) has zero knowledge of Antigravity, IDEs, or coding tools—it only consumes the neutral semantic signals defined in `protocol/` ([ADR-004](./decisions/ADR-004-pure-engine-vs-integrations-split.md)).

```text
protocol/       Canonical JSON Schemas, Rust types (orchestra-protocol), and example JSONL traces
engine/core/    Zero-OS-dependency heartbeat, window W, voice-leading, and AudioBackend trait
engine/dsp/     48 kHz physical-modeling synthesizer, concert-hall reverb, and comfort tests
engine/daemon/  127.0.0.1:19420 loopback HTTP/UDP server and live control API
engine/soundpacks/  Declarative TOML instrumentariums (Chamber, Harp & Marimba, Warm Analog)
integrations/   Antigravity P0 plugin, <2 ms orchestra-hook emitter, and P1/P2 adapter specs
docs/           GitHub Pages live musical score demo
decisions/      Architectural Decision Records (ADR-001 .. ADR-008)
spec/           Normative mathematical, acoustic, transport, and Code API specifications
```

Start with [AGENTS.md](./AGENTS.md) for architectural invariants, or browse [decisions/](./decisions/) and [spec/](./spec/) for the full acoustic and protocol design.
