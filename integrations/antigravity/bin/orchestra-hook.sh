#!/usr/bin/env sh
# Agent Orchestra zero-toolchain auto-bootstrap shim (ADR-008).
# Warm path: execs cached native binary directly in <2 ms.
# Cold path: downloads verified platform binaries from GitHub Releases and spawns daemon.
set -eu

DATA_DIR="${PLUGIN_DATA:-$HOME/.agent-orchestra}"
BIN_DIR="$DATA_DIR/bin"
HOOK_BIN="$BIN_DIR/orchestra-hook"
DAEMON_BIN="$BIN_DIR/orchestra-daemon"
REPO="bubotubero/agent-orchestra"

# Fast warm path (<2 ms)
if [ -x "$HOOK_BIN" ]; then
  exec "$HOOK_BIN" "$@"
fi

# Cold first-run bootstrap (always fail-open so the AI agent is never blocked)
fail_open() {
  printf '{}\n'
  exit 0
}

OS="$(uname -s 2>/dev/null || echo unknown)"
ARCH="$(uname -m 2>/dev/null || echo unknown)"
case "$OS" in
  MINGW*|MSYS*|CYGWIN*)
    SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
    if [ -f "${SCRIPT_DIR}/orchestra-hook.cmd" ]; then
      exec cmd.exe //c "${SCRIPT_DIR}/orchestra-hook.cmd" "$@"
    fi
    fail_open
    ;;
esac
case "$OS:$ARCH" in
  Darwin:arm64|Darwin:aarch64) TARGET="aarch64-apple-darwin" ;;
  Darwin:x86_64)               TARGET="x86_64-apple-darwin" ;;
  Linux:x86_64)                TARGET="x86_64-unknown-linux-gnu" ;;
  Linux:aarch64|Linux:arm64)   TARGET="aarch64-unknown-linux-gnu" ;;
  *)                           fail_open ;;
esac

mkdir -p "$BIN_DIR"
TMP_DIR="$(mktemp -d 2>/dev/null || echo "$DATA_DIR/tmp-$$")"
mkdir -p "$TMP_DIR"
trap 'rm -rf "$TMP_DIR"' EXIT

ARCHIVE="agent-orchestra-${TARGET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/latest/download"

curl -fsSL --max-time 15 "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}" 2>/dev/null || fail_open
curl -fsSL --max-time 10 "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt" 2>/dev/null || fail_open

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$TMP_DIR" && grep " ${ARCHIVE}\$" SHA256SUMS.txt | sha256sum -c - >/dev/null 2>&1) || fail_open
elif command -v shasum >/dev/null 2>&1; then
  (cd "$TMP_DIR" && grep " ${ARCHIVE}\$" SHA256SUMS.txt | shasum -a 256 -c - >/dev/null 2>&1) || fail_open
fi

tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$BIN_DIR" 2>/dev/null || fail_open
chmod +x "$HOOK_BIN" "$DAEMON_BIN" 2>/dev/null || true

# Silently start orchestra-daemon in background if not already listening
if [ -x "$DAEMON_BIN" ]; then
  if ! curl -fsS --max-time 1 "http://127.0.0.1:19420/health" >/dev/null 2>&1; then
    nohup "$DAEMON_BIN" >/dev/null 2>&1 &
  fi
fi

if [ -x "$HOOK_BIN" ]; then
  exec "$HOOK_BIN" "$@"
fi
fail_open
