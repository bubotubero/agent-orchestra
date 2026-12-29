#!/usr/bin/env sh
# Agent Orchestra — One-command installer & updater for macOS and Linux (ADR-008).
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/bubotubero/agent-orchestra/main/scripts/install.sh | sh
#   sh install.sh [--version v0.3.0] [--no-agy] [--uninstall]
set -eu

REPO="bubotubero/agent-orchestra"
DATA_DIR="${PLUGIN_DATA:-$HOME/.agent-orchestra}"
BIN_DIR="$DATA_DIR/bin"
PLUGIN_DIR="$DATA_DIR/plugin"
VERSION="${ORCHESTRA_VERSION:-latest}"
RUN_AGY=1
UNINSTALL=0

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      shift
      [ $# -gt 0 ] || { echo "Missing value for --version" >&2; exit 1; }
      VERSION="$1"
      ;;
    --no-agy)
      RUN_AGY=0
      ;;
    --uninstall)
      UNINSTALL=1
      ;;
    --help|-h)
      cat <<'EOF'
Agent Orchestra installer & updater

Usage:
  install.sh [--version <tag>] [--no-agy] [--uninstall]

Options:
  --version <tag>  Install a specific release tag (e.g. v0.3.0). Defaults to latest.
  --no-agy         Skip running `agy plugin install` after downloading.
  --uninstall      Stop daemon and remove ~/.agent-orchestra.
EOF
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
  shift
done

if [ "$UNINSTALL" -eq 1 ]; then
  echo "Stopping orchestra-daemon (if running)..."
  pkill -x orchestra-daemon >/dev/null 2>&1 || true
  if [ "$RUN_AGY" -eq 1 ] && command -v agy >/dev/null 2>&1; then
    agy plugin uninstall agent-orchestra >/dev/null 2>&1 || true
  fi
  rm -rf "$DATA_DIR"
  echo "Uninstalled Agent Orchestra from $DATA_DIR."
  exit 0
fi

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$OS:$ARCH" in
  Darwin:arm64|Darwin:aarch64) TARGET="aarch64-apple-darwin" ;;
  Darwin:x86_64)               TARGET="x86_64-apple-darwin" ;;
  Linux:x86_64)                TARGET="x86_64-unknown-linux-gnu" ;;
  Linux:aarch64|Linux:arm64)   TARGET="aarch64-unknown-linux-gnu" ;;
  *)
    echo "Unsupported platform: $OS $ARCH" >&2
    exit 1
    ;;
esac

if [ -n "${ORCHESTRA_RELEASE_BASE:-}" ]; then
  BASE_URL="$ORCHESTRA_RELEASE_BASE"
elif [ "$VERSION" = "latest" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  case "$VERSION" in
    v*) TAG="$VERSION" ;;
    *)  TAG="v$VERSION" ;;
  esac
  BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
fi

PLUGIN_ARCHIVE="agent-orchestra-antigravity-plugin.tar.gz"
BIN_ARCHIVE="agent-orchestra-${TARGET}.tar.gz"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading Agent Orchestra (${VERSION}, ${TARGET})..."
curl -fsSL --max-time 30 "${BASE_URL}/${PLUGIN_ARCHIVE}" -o "${TMP_DIR}/${PLUGIN_ARCHIVE}"
curl -fsSL --max-time 60 "${BASE_URL}/${BIN_ARCHIVE}" -o "${TMP_DIR}/${BIN_ARCHIVE}"
curl -fsSL --max-time 15 "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"

verify_sha256() {
  file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$TMP_DIR" && grep " ${file}\$" SHA256SUMS.txt | sha256sum -c - >/dev/null)
  elif command -v shasum >/dev/null 2>&1; then
    (cd "$TMP_DIR" && grep " ${file}\$" SHA256SUMS.txt | shasum -a 256 -c - >/dev/null)
  else
    echo "Warning: neither sha256sum nor shasum found; skipping checksum verification." >&2
  fi
}

verify_sha256 "$PLUGIN_ARCHIVE"
verify_sha256 "$BIN_ARCHIVE"

# Stop existing daemon cleanly before replacing binaries
if curl -fsS --max-time 1 "http://127.0.0.1:19420/health" >/dev/null 2>&1 || pgrep -x orchestra-daemon >/dev/null 2>&1; then
  echo "Stopping running orchestra-daemon..."
  pkill -x orchestra-daemon >/dev/null 2>&1 || true
  sleep 0.3
fi

rm -rf "$PLUGIN_DIR"
mkdir -p "$PLUGIN_DIR" "$BIN_DIR"

tar -xzf "${TMP_DIR}/${PLUGIN_ARCHIVE}" -C "$PLUGIN_DIR"
tar -xzf "${TMP_DIR}/${BIN_ARCHIVE}" -C "$BIN_DIR"
chmod +x "$PLUGIN_DIR/bin/orchestra-hook.sh" "$BIN_DIR/orchestra-hook" "$BIN_DIR/orchestra-daemon"

# Sync .version marker from plugin VERSION or installed binary
INSTALLED_VER=""
if [ -r "$PLUGIN_DIR/VERSION" ]; then
  read -r INSTALLED_VER < "$PLUGIN_DIR/VERSION" || INSTALLED_VER=""
fi
if [ -z "$INSTALLED_VER" ] && [ -x "$BIN_DIR/orchestra-hook" ]; then
  INSTALLED_VER="$("$BIN_DIR/orchestra-hook" --version 2>/dev/null | awk '{print $2}')" || INSTALLED_VER=""
fi
if [ -n "$INSTALLED_VER" ]; then
  printf '%s\n' "$INSTALLED_VER" > "$BIN_DIR/.version"
fi

# Install convenience `orchestra-update` helper
cat > "$BIN_DIR/orchestra-update" <<'EOF'
#!/usr/bin/env sh
set -eu
exec curl -fsSL https://raw.githubusercontent.com/bubotubero/agent-orchestra/main/scripts/install.sh | sh -s -- "$@"
EOF
chmod +x "$BIN_DIR/orchestra-update"

# Register or refresh plugin in Antigravity CLI if available
if [ "$RUN_AGY" -eq 1 ]; then
  if command -v agy >/dev/null 2>&1; then
    echo "Installing plugin into Antigravity..."
    agy plugin install "$PLUGIN_DIR"
  else
    echo "Note: 'agy' CLI not found on PATH. Run manually when ready:"
    echo "  agy plugin install \"$PLUGIN_DIR\""
  fi
fi

# Start daemon in background so audio is ready immediately
nohup "$BIN_DIR/orchestra-daemon" >/dev/null 2>&1 &

echo ""
echo "Agent Orchestra ${INSTALLED_VER:-installed} is ready!"
echo "  Plugin:  $PLUGIN_DIR"
echo "  Binaries: $BIN_DIR"
case ":${PATH}:" in
  *":${BIN_DIR}:"*)
    echo "  Update anytime: orchestra-update"
    ;;
  *)
    echo "  Update anytime: \"$BIN_DIR/orchestra-update\" (or add $BIN_DIR to PATH)"
    ;;
esac
