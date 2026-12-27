#!/usr/bin/env bash

set -euo pipefail

SCRIPT_DIR="$(dirname "$(readlink -f "$0")")"

if ! command -v tauri-driver >/dev/null 2>&1; then
  printf 'missing tauri-driver in PATH; run: cargo install tauri-driver --locked\n' >&2
  exit 127
fi

if command -v xvfb-run >/dev/null 2>&1; then
  exec xvfb-run -a bun run test
fi

if ! command -v Xvfb >/dev/null 2>&1; then
  printf 'missing Xvfb/xvfb-run in PATH; use nix develop after updating the dev shell or install Xvfb manually\n' >&2
  exit 127
fi

export DISPLAY=:99
Xvfb :99 -screen 0 1440x900x24 >/tmp/fileuni-tauri-e2e-xvfb.log 2>&1 &
XVFB_PID=$!
cleanup() {
  kill "$XVFB_PID" >/dev/null 2>&1 || true
  wait "$XVFB_PID" >/dev/null 2>&1 || true
}
trap cleanup EXIT

cd "$SCRIPT_DIR"
exec bun run test
