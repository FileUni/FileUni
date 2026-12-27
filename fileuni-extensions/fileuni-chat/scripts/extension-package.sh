#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(dirname "$(readlink -f "$0")")"
PLUGIN_DIR="$(readlink -f "$SCRIPT_DIR/..")"
DIST_DIR="$PLUGIN_DIR/dist"
PACKAGE_ROOT="$DIST_DIR/package"
FRONTEND_DIR="$PLUGIN_DIR/frontend"

mkdir -p "$DIST_DIR"
rm -rf "$PACKAGE_ROOT"
mkdir -p "$PACKAGE_ROOT/runtime" "$PACKAGE_ROOT/ui" "$PACKAGE_ROOT/migrations/chat"

if command -v bun >/dev/null 2>&1; then
  if [ ! -d "$FRONTEND_DIR/node_modules" ]; then
    (cd "$FRONTEND_DIR" && bun install)
  fi
  (cd "$FRONTEND_DIR" && bun run build)
  cp "$FRONTEND_DIR/dist/index.html" "$PLUGIN_DIR/ui/index.html"
else
  printf 'bun is not available, reusing checked-in ui/index.html\n'
fi

if ! rustup target list --installed | grep -q '^wasm32-wasip1$'; then
  rustup target add wasm32-wasip1
fi

env -u RUSTFLAGS CARGO_TARGET_DIR="$PLUGIN_DIR/target" cargo build --release --target wasm32-wasip1 --manifest-path "$PLUGIN_DIR/Cargo.toml"
env -u RUSTFLAGS CARGO_TARGET_DIR="$PLUGIN_DIR/target" cargo build --release --features native-server --bin fileuni-chat-dev-server --manifest-path "$PLUGIN_DIR/Cargo.toml"
WASM_BIN="$(find "$PLUGIN_DIR/target/wasm32-wasip1/release" -maxdepth 2 -type f -name 'fileuni-chat.wasm' | head -1)"
if [ -z "$WASM_BIN" ] || [ ! -f "$WASM_BIN" ]; then
  echo "fileuni-chat wasm artifact not found"
  exit 1
fi
cp "$WASM_BIN" "$PACKAGE_ROOT/runtime/fileuni-chat.wasm"
cp "$PLUGIN_DIR/target/release/fileuni-chat-dev-server" "$PACKAGE_ROOT/runtime/fileuni-chat-dev-server"
cp "$PLUGIN_DIR/plugin.json" "$PACKAGE_ROOT/plugin.json"
cp -r "$PLUGIN_DIR/ui/." "$PACKAGE_ROOT/ui/"
cp "$PLUGIN_DIR/migrations/chat/001_bootstrap.sql" "$PACKAGE_ROOT/migrations/chat/001_bootstrap.sql"

PACKAGE_NAME="FileUni-fileuni-chat-plugin-0.1.0.zip.fupkg"
rm -f "$DIST_DIR/$PACKAGE_NAME"

python3 - <<'PY' "$PACKAGE_ROOT" "$DIST_DIR/$PACKAGE_NAME"
import pathlib
import sys
import zipfile

root = pathlib.Path(sys.argv[1])
dest = pathlib.Path(sys.argv[2])
with zipfile.ZipFile(dest, 'w', zipfile.ZIP_DEFLATED) as zf:
    for path in root.rglob('*'):
        if path.is_file():
            zf.write(path, path.relative_to(root))
PY

printf 'Created %s\n' "$DIST_DIR/$PACKAGE_NAME"
