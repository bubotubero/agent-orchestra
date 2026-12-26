# `engine/daemon` — Cross-Platform Local Conductor (`127.0.0.1:19420`)

Single lightweight native daemon binary serving **Windows (WASAPI)**, **macOS (CoreAudio)**, and **Linux (PipeWire / ALSA)**.

## Responsibilities
- Listens on `127.0.0.1:19420` (HTTP `POST /v1/signals`, UDP fallback, `GET /v1/status`, and WebSocket `WS /v1/stream`).
- Auto-started once on demand by `integrations/_shared` (`orchestra-hook`) and idles cleanly at 0% DSP CPU when in **Phase 0 Dormant**.
- Streams live Phase `0..6` status, active scope, and 3-layer mixer controls to optional GUI IDE / Antigravity App side panels.
