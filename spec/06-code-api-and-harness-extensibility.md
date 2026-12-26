# Spec 06: Component Code API, Harness Extensibility & Multi-Harness Arbitration

- **Governing ADRs:** [ADR-004](../decisions/ADR-004-pure-engine-vs-integrations-split.md), [ADR-006](../decisions/ADR-006-cross-platform-transport-and-ui-surfaces.md), [ADR-007](../decisions/ADR-007-code-api-and-harness-extensibility.md)
- **Schemas:** [harness-manifest.schema.json](../protocol/schemas/harness-manifest.schema.json), [render-command.schema.json](../protocol/schemas/render-command.schema.json)

---

## 1. Internal Engine Trait Pipeline (`engine/core` → `engine/dsp`)

`engine/core` is a pure deterministic state machine with zero OS audio dependencies. Every audio backend (Rust `kira+fundsp`, Browser WASM/WebAudio, future MIDI/OSC, headless FFT testbench) implements one single trait:

```rust
pub trait AudioBackend {
    fn execute(&mut self, cmd: RenderCommand);
}

pub struct EngineCore { /* PulseEngine, WindowAccumulator, ScopeRegistry, ActiveOverlays */ }

impl EngineCore {
    pub fn register_harness(&mut self, manifest: HarnessManifest) -> Result<(), ProtocolError>;
    pub fn apply_workspace_overlay(&mut self, scope_id: &str, overlay: WorkspaceOverlay);
    pub fn ingest(&mut self, signal: OrchestraSignal);
    pub fn tick(&mut self, now_ms: u64) -> Vec<RenderCommand>;
}
```

### Canonical `RenderCommand` Variants (`protocol/schemas/render-command.schema.json`)
- `PlayHeartbeat { body_hz, dub_gap_ms, intensity, style }`
- `PlayGesture { voice_slot, freqs_hz, gain_db, attack_ms, release_sec, stagger_ms, pan, stage_depth, wet_send, round_robin_idx }`
- `PlayMist { freq_hz, pan, attack_ms, release_sec }`
- `SetMistDucking { duck_db, ramp_ms }`
- `SetPhase { scope_id, phase, effective_bpm }`

---

## 2. Harness Handshake & Bounded Musical Intent Extensibility

Harnesses register via `POST /v1/register` (or declaratively via `harness.toml` loaded by `orchestra-hook`).

### Layered Overlay Precedence (Lowest → Highest)
1. **Engine Defaults** (`Spec 01–04`)
2. **Active Soundpack** (`engine/soundpacks/<id>/soundpack.toml`)
3. **Harness Manifest** (`integrations/<harness>/harness.toml`)
4. **Workspace Overlay** (`<repo>/.orchestra.toml` — scoped strictly to its own `scope_id`)
5. **Live Session Controls** (WebSocket commands from IDE/App side-panel mixer)

### Bounded Musical Intent Descriptor (For Custom Harness Signals)
A harness may define custom signals (e.g. `antigravity.swarm_wave_merged`) using safe musical intents—never raw frequencies or unbounded gains:

| Field | Allowed Values | Engine Guarantee |
| :--- | :--- | :--- |
| `salience` | `foreground_key` \| `distant_mist` | Mist signals never bypass the `-32 dB` / `820 Hz` LPF bus. |
| `base_phase` | `starting` \| `flow` \| `milestone` \| `blocked` \| `distress` \| `completed` | Drives Heartbeat multiplier cleanly. |
| `mood` | `luminous` \| `warm` \| `suspended` \| `gravity` \| `urgent` | Engine maps strictly to consonant scale degrees in active project key. |
| `contour` | `ascending` \| `resolving` \| `floating` \| `descending` | Deterministic arpeggio/voicing direction. |
| `timbre_hint` | `solo_pluck` \| `warm_swell` \| `low_horn` \| `bell` | Resolved fluidly through the active `SoundpackManifest`. |
| `weight_bias` | `0.5 .. 1.5` (hard-clamped) | Scales `M(x)` subtly without ever violating anti-jump-scare ceiling. |
| `priority_rank` | `1 .. 5` | Resolves collisions inside window `W` (`+1 beat` soft stagger for losers). |

---

## 3. Multi-Harness Arbitration (Namespaced `scope_id`)

When multiple harnesses connect simultaneously (e.g. `antigravity:proj-a` and `vscode:proj-b`):
- Each session is namespaced by `scope_id` (`<harness>:<workspace_slug>`).
- **Isolated Overlays:** Workspace `.orchestra.toml` settings apply ONLY to signals matching that `scope_id`.
- **Rollup vs. Focus Mode:**
  - **Default (`rollup`):** All active `scope_id`s feed into the Listening Scope summary (auto-promoting to `multi_swarm` if `>= 2` active swarms run concurrently).
  - **Focus (`focus_scope`):** User can solo one `scope_id` via `WS /v1/stream` command `{"cmd": "focus_scope", "scope_id": "antigravity:proj-a"}`, dimming other scopes into Distant Mist (`-10 dB`).

---

## 4. Ergonomic Typed Client SDK Surface (`integrations/sdk/`)

All three thin SDKs (`Rust`, `TypeScript`, `Python`) mirror the same fluent API:

```ts
// TypeScript (@agent-orchestra/sdk)
import { OrchestraClient } from '@agent-orchestra/sdk';

const orchestra = new OrchestraClient({ harness: 'antigravity', scopeId: 'antigravity:proj-a' });
await orchestra.registerHarness(manifest);            // Optional handshake for custom signals

orchestra.emit('agent_killed', { count: 3, pan: -0.3 }); // Fire-and-forget (<2ms)
orchestra.emitCustom('antigravity.swarm_wave_merged', { count: 4 });
orchestra.mist('view_file');                          // Routed to Distant Mist bus

// Optional bidirectional control stream (GUI IDEs & Antigravity App only)
const stream = orchestra.connectStream();
stream.on('PhaseChanged', (ev) => updateSidePanel(ev));
stream.send({ cmd: 'set_window', window_ms: 1100 });
```
