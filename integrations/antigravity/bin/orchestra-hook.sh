#!/usr/bin/env sh
# Agent Orchestra zero-toolchain auto-bootstrap & version-sync shim (ADR-008).
# Warm path: execs cached native binary directly in <2 ms (zero forks when synced).
# Cold/update path: downloads verified platform binaries from GitHub Releases and spawns daemon.
set -eu

DATA_DIR="${PLUGIN_DATA:-$HOME/.agent-orchestra}"
BIN_DIR="$DATA_DIR/bin"
HOOK_BIN="$BIN_DIR/orchestra-hook"
DAEMON_BIN="$BIN_DIR/orchestra-daemon"
BIN_VER_FILE="$BIN_DIR/.version"
REPO="bubotubero/agent-orchestra"

# Resolve plugin root without spawning subshells on warm path when possible
case "$0" in
  */*) SCRIPT_DIR="${0%/*}" ;;
  *)   SCRIPT_DIR="." ;;
esac
PLUGIN_VER_FILE="$SCRIPT_DIR/../VERSION"

PLUGIN_VER=""
if [ -r "$PLUGIN_VER_FILE" ]; then
  read -r PLUGIN_VER < "$PLUGIN_VER_FILE" || PLUGIN_VER=""
fi

INSTALLED_VER=""
if [ -r "$BIN_VER_FILE" ]; then
  read -r INSTALLED_VER < "$BIN_VER_FILE" || INSTALLED_VER=""
fi

# Fast warm path (<2 ms): binary exists and matches plugin VERSION (or local dev with no VERSION file)
if [ -x "$HOOK_BIN" ]; then
  if [ -z "$PLUGIN_VER" ] || [ "$PLUGIN_VER" = "$INSTALLED_VER" ]; then
    exec "$HOOK_BIN" "$@"
  fi
fi

# Cold first-run or plugin-update bootstrap (always fail-open so the AI agent is never blocked)
fail_open() {
  if [ -x "$HOOK_BIN" ]; then
    exec "$HOOK_BIN" "$@"
  fi
  printf '{}\n'
  exit 0
}

OS="$(uname -s 2>/dev/null || echo unknown)"
ARCH="$(uname -m 2>/dev/null || echo unknown)"
case "$OS" in
  MINGW*|MSYS*|CYGWIN*)
    ABS_SCRIPT_DIR="$(cd "$SCRIPT_DIR" && pwd)"
    if [ -f "${ABS_SCRIPT_DIR}/orchestra-hook.cmd" ]; then
      exec cmd.exe //c "${ABS_SCRIPT_DIR}/orchestra-hook.cmd" "$@"
    fi
    fail_open "$@"
    ;;
esac
case "$OS:$ARCH" in
  Darwin:arm64|Darwin:aarch64) TARGET="aarch64-apple-darwin" ;;
  Darwin:x86_64)               TARGET="x86_64-apple-darwin" ;;
  Linux:x86_64)                TARGET="x86_64-unknown-linux-gnu" ;;
  Linux:aarch64|Linux:arm64)   TARGET="aarch64-unknown-linux-gnu" ;;
  *)                           fail_open "$@" ;;
esac

mkdir -p "$BIN_DIR"
TMP_DIR="$(mktemp -d 2>/dev/null || echo "$DATA_DIR/tmp-$$")"
mkdir -p "$TMP_DIR"
trap 'rm -rf "$TMP_DIR"' EXIT

ARCHIVE="agent-orchestra-${TARGET}.tar.gz"
LATEST_URL="https://github.com/${REPO}/releases/latest/download"
if [ -n "${ORCHESTRA_RELEASE_BASE:-}" ]; then
  BASE_URL="$ORCHESTRA_RELEASE_BASE"
elif [ -n "$PLUGIN_VER" ]; then
  BASE_URL="https://github.com/${REPO}/releases/download/v${PLUGIN_VER#v}"
else
  BASE_URL="$LATEST_URL"
fi

if ! curl -fsSL --max-time 15 "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}" 2>/dev/null; then
  if [ "$BASE_URL" != "$LATEST_URL" ] && [ -z "${ORCHESTRA_RELEASE_BASE:-}" ]; then
    BASE_URL="$LATEST_URL"
    curl -fsSL --max-time 15 "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}" 2>/dev/null || fail_open "$@"
  else
    fail_open "$@"
  fi
fi
curl -fsSL --max-time 10 "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt" 2>/dev/null || fail_open "$@"

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$TMP_DIR" && grep " ${ARCHIVE}\$" SHA256SUMS.txt | sha256sum -c - >/dev/null 2>&1) || fail_open "$@"
elif command -v shasum >/dev/null 2>&1; then
  (cd "$TMP_DIR" && grep " ${ARCHIVE}\$" SHA256SUMS.txt | shasum -a 256 -c - >/dev/null 2>&1) || fail_open "$@"
fi

# Stop existing daemon on upgrade before replacing binaries
DAEMON_WAS_RUNNING=0
if curl -fsS --max-time 1 "http://127.0.0.1:19420/health" >/dev/null 2>&1; then
  DAEMON_WAS_RUNNING=1
  pkill -x orchestra-daemon >/dev/null 2>&1 || true
  sleep 0.2
fi

tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$BIN_DIR" 2>/dev/null || fail_open "$@"
chmod +x "$HOOK_BIN" "$DAEMON_BIN" 2>/dev/null || true

if [ -n "$PLUGIN_VER" ]; then
  printf '%s\n' "$PLUGIN_VER" > "$BIN_VER_FILE"
fi

# Silently start orchestra-daemon in background if it was running or not yet listening
if [ -x "$DAEMON_BIN" ]; then
  if [ "$DAEMON_WAS_RUNNING" -eq 1 ] || ! curl -fsS --max-time 1 "http://127.0.0.1:19420/health" >/dev/null 2>&1; then
    nohup "$DAEMON_BIN" >/dev/null 2>&1 &
  fi
fi

if [ -x "$HOOK_BIN" ]; then
  exec "$HOOK_BIN" "$@"
fi
printf '{}\n'
exit 0
