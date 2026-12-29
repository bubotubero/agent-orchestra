# Agent Orchestra

When you run AI agents in parallel—whether a single long-running worker or dozens of concurrent agents across multiple swarms—visual dashboards stop scaling. Terminal logs scroll too fast to read, notification popups break focus, and naive alerts that beep indiscriminately on every tool call become exhausting within minutes.

I built **Agent Orchestra** to treat agent execution like an acoustic instrument instead of an alarm system. Human hearing is naturally polyphonic: you can ignore a calm, steady pulse for hours while noticing immediately when the tempo shifts, a subtle unresolved harmonic tints every fourth beat because an agent is waiting for approval, or a deep brass cue signals that several workers were just killed.

**Live interactive score (no install):** [bubotubero.github.io/agent-orchestra](https://bubotubero.github.io/agent-orchestra/)

---

## Install & Update

### Antigravity *(macOS, Windows, Linux — no Rust toolchain or git clone required)*

**macOS / Linux:**
```bash
curl -fsSL https://raw.githubusercontent.com/bubotubero/agent-orchestra/main/scripts/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bubotubero/agent-orchestra/main/scripts/install.ps1 | iex
```

This downloads the SHA-256-verified Antigravity plugin bundle and native binaries (`orchestra-hook` and `orchestra-daemon`), registers the plugin with `agy`, and starts the local loopback daemon (`127.0.0.1:19420`). Every hook call runs in under `2 ms` and fails open if the daemon is offline.

**To update later:** run `orchestra-update` (or `~/.agent-orchestra/bin/orchestra-update`), or re-run the same one-line install command above. Running `orchestra-hook.sh` / `.cmd` also auto-syncs binaries whenever the plugin's `VERSION` changes, restarting `orchestra-daemon` cleanly.

### Build & verify from source

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python3 scripts/verify_repo.py
```

---

## How it sounds

Instead of translating every tool call into a discrete foreground note, Agent Orchestra separates continuous swarm telemetry from salient state transitions using a scale-invariant two-tier audio architecture anchored to a living heartbeat ([ADR-009](./decisions/ADR-009-two-tier-swarm-bed-and-decoupled-clock.md)):

1. **Living Heartbeat (decoupled `66–68 BPM` spine).** A low, organic `lub-dub` pulse tracks the health and lifecycle phase (`0–6`) of your monitored scope while breathing gently (`66–68 BPM` EMA) with swarm density—independent of the telemetry window `W` (`200 ms` Solo, `500 ms` Chamber, `1000 ms` Multi-team). While one or more agents wait at a human gate, a gentle **`F4` (`sus4`) double-tick** sounds strictly on **every 4th beat** (adding an upper fifth `C5` when multiple agents are waiting, with zero constant drone) and resolves cleanly downward (**`F4 → E4`**) once cleared.
2. **Foreground Key Cues (milestones, gates, and failures only).** Only high-salience events (`startup`, `agent_completed`, `agent_killed`, `escalate_human`, `blocked`, `attention_resolved`, `budget_critical`) enter the foreground, quantized to the heartbeat downbeat. Bursts inside window `W` collapse into **one** unified gesture scaled logarithmically, `Cadd9` blooms on run completion, and fail/escalation accents briefly duck the ambient bed by `-3 dB` for `300 ms` (holding never lowers other layers).
3. **Ambient Swarm Bed (`Auto` · `Bed` · `Tactile`).** Routine file reads, edits, searches, and builds dissolve logarithmically into a permanent **3-voice ambient Swarm Bed** (`C3, G3, D4`) whose low-pass filter (`450 → 1800 Hz`) opens with activity—keeping 40+ concurrent agents as calm as 4. An `80 Hz` high-pass filter on Bed + Foreground keeps the heartbeat low-end pristine, and a hard **8-voice polyphony ceiling** + `-1 dBFS` soft-knee limiter guarantees zero clipping. In the live score, routine texture adapts automatically by scale (`Solo` plucks → `Chamber` blend → `Multi-team` Bed) with a quiet render-layer `Auto · Bed · Tactile` override.

Three swappable TOML soundpacks ship in `engine/soundpacks/`: `chamber-orchestra`, `concert-harp-marimba`, and `warm-analog-ambient`. All audio synthesis is 100% deterministic (Mulberry32 PRNG), so replaying any JSONL trace produces bit-exact stereo PCM.

---

## Repository layout

The sound engine (`engine/`) has zero knowledge of Antigravity, IDEs, or coding tools—it only consumes the neutral semantic signals defined in `protocol/` ([ADR-004](./decisions/ADR-004-pure-engine-vs-integrations-split.md)).

```text
protocol/       Canonical JSON Schemas, Rust types (orchestra-protocol), and example JSONL traces
engine/core/    Zero-OS-dependency heartbeat, window W, voice-leading, and AudioBackend trait
engine/dsp/     48 kHz physical-modeling synthesizer, 3-voice Swarm Bed, hall reverb, and comfort tests
engine/daemon/  127.0.0.1:19420 loopback HTTP/UDP server and live control API
engine/soundpacks/  Declarative TOML instrumentariums (Chamber, Harp & Marimba, Warm Analog)
integrations/   Antigravity P0 plugin, <2 ms orchestra-hook emitter, and P1/P2 adapter specs
docs/           GitHub Pages live musical score demo
decisions/      Architectural Decision Records (ADR-001 .. ADR-009)
spec/           Normative mathematical, acoustic, transport, and Code API specifications
```

Start with [AGENTS.md](./AGENTS.md) for architectural invariants, or browse [decisions/](./decisions/) and [spec/](./spec/) for the full acoustic and protocol design.
