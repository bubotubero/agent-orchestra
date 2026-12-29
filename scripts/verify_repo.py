#!/usr/bin/env python3
"""Validates agent-orchestra repository contracts:
1. All AGENTS.md files exist and stay well under Antigravity's 24,000-byte per-file limit.
2. All protocol/schemas/*.json, protocol/examples/*.jsonl, and integrations/ JSON files parse cleanly
   and satisfy required fields & enum constraints.
3. All engine/soundpacks/*/soundpack.toml manifests satisfy acoustic comfort invariants.
4. Engine purity: engine/ contains zero references to AI harness names.
"""
import json
import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
errors = []

# 1. AGENTS.md Byte Budget Check
agents_files = sorted(ROOT.rglob("AGENTS.md"))
if len(agents_files) < 8:
    errors.append(f"Expected >= 8 hierarchical AGENTS.md files, found {len(agents_files)}")
for af in agents_files:
    size = af.stat().st_size
    if size >= 24000:
        errors.append(f"{af.relative_to(ROOT)} exceeds 24,000 bytes ({size})")
print(f"[OK] Checked {len(agents_files)} AGENTS.md files (all < 24,000 bytes)")

# 2. JSON Schema & Example Trace Validation
signal_schema = json.loads((ROOT / "protocol/schemas/orchestra-signal.schema.json").read_text())
valid_scopes = set(signal_schema["properties"]["scope"]["enum"])
valid_salience = set(signal_schema["properties"]["salience"]["enum"])
valid_types = set(signal_schema["properties"]["signal_type"]["enum"])
required_keys = set(signal_schema["required"])

trace_count = 0
for trace in sorted((ROOT / "protocol/examples").glob("*.jsonl")):
    for lineno, line in enumerate(trace.read_text().splitlines(), 1):
        if not line.strip():
            continue
        obj = json.loads(line)
        missing = required_keys - set(obj.keys())
        if missing:
            errors.append(f"{trace.name}:{lineno} missing keys {missing}")
        if obj.get("scope") not in valid_scopes:
            errors.append(f"{trace.name}:{lineno} invalid scope {obj.get('scope')}")
        if obj.get("salience") not in valid_salience:
            errors.append(f"{trace.name}:{lineno} invalid salience {obj.get('salience')}")
        if obj.get("signal_type") not in valid_types:
            errors.append(f"{trace.name}:{lineno} invalid signal_type {obj.get('signal_type')}")
        trace_count += 1
print(f"[OK] Validated {trace_count} OrchestraSignal JSONL events against schema")

# 3. Soundpack TOML & Comfort Invariant Validation
pack_files = sorted((ROOT / "engine/soundpacks").glob("*/soundpack.toml"))
for pf in pack_files:
    data = tomllib.loads(pf.read_text())
    if data["hall"]["mist_wet_send"] < 0.80:
        errors.append(f"{pf.name}: mist_wet_send < 0.80")
    if data["hall"]["mist_lpf_hz"] > 900:
        errors.append(f"{pf.name}: mist_lpf_hz > 900")
    for vname, v in data["voices"].items():
        if v["attack_ms"] < 15:
            errors.append(f"{pf.name}: voice.{vname}.attack_ms < 15ms")
print(f"[OK] Validated {len(pack_files)} soundpack.toml manifests & comfort envelopes")

# 4. Antigravity Plugin Root JSON, Harness Manifest & All Schemas Validation
for rel in [
    "protocol/schemas/harness-manifest.schema.json",
    "protocol/schemas/render-command.schema.json",
    "integrations/antigravity/plugin.json",
    "integrations/antigravity/hooks.json",
    "integrations/antigravity/mcp_config.json",
    "integrations/_shared/default-risk-policy.json",
]:
    json.loads((ROOT / rel).read_text())

cargo_meta = tomllib.loads((ROOT / "Cargo.toml").read_text())
workspace_ver = cargo_meta["workspace"]["package"]["version"]
plugin_meta = json.loads((ROOT / "integrations/antigravity/plugin.json").read_text())
if plugin_meta.get("version") != workspace_ver:
    errors.append(
        f"integrations/antigravity/plugin.json version ({plugin_meta.get('version')}) != Cargo.toml ({workspace_ver})"
    )

harness_files = sorted((ROOT / "integrations").glob("*/harness.toml"))
for hf in harness_files:
    hd = tomllib.loads(hf.read_text())
    for sig_name, sig in hd.get("custom_signals", {}).items():
        wb = sig.get("weight_bias", 1.0)
        if not (0.5 <= wb <= 1.5):
            errors.append(f"{hf.name}: {sig_name}.weight_bias out of [0.5, 1.5] bounds ({wb})")
print(f"[OK] Validated Antigravity JSONs (v{workspace_ver}), {len(harness_files)} harness.toml Bounded Intent manifests & all schemas")

# 5. Engine Purity Check (engine/ source & soundpacks must never import AI harness names)
forbidden = ["PreToolUse", "view_file", "replace_file_content", "manage_subagents"]
for f in (ROOT / "engine").rglob("*"):
    if f.is_file() and f.name != "AGENTS.md" and "tests" not in f.parts:
        txt = f.read_text(errors="ignore")
        for word in forbidden:
            if word in txt:
                errors.append(f"Engine purity violation: '{word}' found in {f.relative_to(ROOT)}")
print("[OK] Verified engine/ purity (zero AI harness tool names in engine/src & soundpacks)")

if errors:
    print("\nVALIDATION FAILED:")
    for e in errors:
        print(" -", e)
    sys.exit(1)

print("\nALL REPOSITORY CONTRACT CHECKS PASSED!")
