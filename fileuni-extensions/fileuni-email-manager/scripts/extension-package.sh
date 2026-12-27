#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(dirname "$(readlink -f "$0")")"
PLUGIN_DIR="$(readlink -f "$SCRIPT_DIR/..")"
DIST_DIR="$PLUGIN_DIR/dist"
PACKAGE_ROOT="$DIST_DIR/package"
BINARY_NAME="fileuni-email-manager"

mkdir -p "$DIST_DIR"
rm -rf "$PACKAGE_ROOT"
mkdir -p "$PACKAGE_ROOT/runtime" "$PACKAGE_ROOT/ui" "$PACKAGE_ROOT/migrations/email"

CARGO_TARGET_DIR="$PLUGIN_DIR/target" cargo build --release --manifest-path "$PLUGIN_DIR/Cargo.toml"
cp "$PLUGIN_DIR/target/release/$BINARY_NAME" "$PACKAGE_ROOT/runtime/$BINARY_NAME"
cp "$PLUGIN_DIR/plugin.json" "$PACKAGE_ROOT/plugin.json"
cp -r "$PLUGIN_DIR/ui/." "$PACKAGE_ROOT/ui/"
cp "$PLUGIN_DIR/migrations/email/001_bootstrap.sql" "$PACKAGE_ROOT/migrations/email/001_bootstrap.sql"

PACKAGE_NAME="fileuni-email-manager-0.1.0.zip.fupkg"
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
