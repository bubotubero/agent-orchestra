# Rules for GitHub Pages Portal & Live Sandbox (`docs/AGENTS.md`)

**Governing Docs:** All `decisions/ADR-*.md` and `spec/01..05.md`

## Rules
1. **Zero-Build Static Pages:** `docs/` is deployed directly by `.github/workflows/pages.yml`. Keep `docs/index.html` self-contained with zero build step required.
2. **Spec Parity:** The browser WebAudio reference engine inside `docs/index.html` MUST faithfully reflect `spec/02` (Harmonic-Locked Window `W` ↔ Heartbeat, `Lub` downbeat flush, gradual physiological recovery, priority staggering) and `spec/04` (Distant Mist `-32 dB` / `86%` wet / `820 Hz` LPF, deterministic Mulberry32 PRNG).
3. **Link Integrity:** All ADR, Spec, Protocol, and `AGENTS.md` links in the portal MUST point to the live repository paths under `bubotubero/agent-orchestra`.
