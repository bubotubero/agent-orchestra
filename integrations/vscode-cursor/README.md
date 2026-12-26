# VS Code & Cursor Integration (`integrations/vscode-cursor`) — P2

Lightweight editor extension providing:
1. A compact status-bar indicator showing active Phase (`0–6`) and Heartbeat BPM from `ws://127.0.0.1:19420/v1/stream`.
2. An optional Webview Sidebar Mixer to switch Listening Scope, Soundpack, Window `W`, and the 3-layer mixer sliders (`Heartbeat`, `Key Cues`, `Distant Mist`).
3. Hook/terminal listener emitting `OrchestraSignal` JSON on build/test milestones and permission blocks.
