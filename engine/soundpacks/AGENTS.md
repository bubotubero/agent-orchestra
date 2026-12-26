# Rules for Swappable Soundpacks (`engine/soundpacks/AGENTS.md`)

**Governing Docs:** [ADR-005](../../decisions/ADR-005-fluid-single-sound-customization-and-acoustics.md), [spec/04](../../spec/04-sound-customization-and-fluid-mixing.md), [soundpack-manifest.schema.json](../../protocol/schemas/soundpack-manifest.schema.json)

## Rules
1. Every `soundpacks/<id>/soundpack.toml` MUST validate strictly against `protocol/schemas/soundpack-manifest.schema.json`.
2. Every voice slot MUST specify `attack_ms >= 15` (click-free raised-cosine onset) and declare honest `sustain_class` + `base_centroid_hz` so `FluidAdapter` can auto-tame brightness and roll arpeggios for non-sustaining packs.
3. Distant Mist settings MUST enforce `hall.mist_wet_send >= 0.80` and `hall.mist_lpf_hz <= 900` so routine background activity never pierces into the foreground.
