# TypeScript Client SDK (`@agent-orchestra/sdk`)

Zero-dependency ESM client for Antigravity MCP App (`aux_pane`), VS Code, and Cursor extensions.

```ts
const orchestra = new OrchestraClient({ harness: 'antigravity', scopeId: 'antigravity:proj-a' });
await orchestra.registerHarness(harnessManifest);
orchestra.emit('agent_killed', { count: 3, pan: -0.3 });
orchestra.mist('view_file');

const stream = orchestra.connectStream();
stream.on('PhaseChanged', (ev) => renderPhaseStrip(ev));
stream.send({ cmd: 'focus_scope', scope_id: 'antigravity:proj-a' });
```
