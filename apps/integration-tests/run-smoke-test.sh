#!/usr/bin/env bash
set -euo pipefail

if [ $# -lt 1 ]; then
  printf 'Usage: %s <test-name> [<test-name> ...] [-- cargo-test-args...]\n' "$0" >&2
  exit 1
fi

test_names=()
cargo_test_args=()
parse_test_names=true

for arg in "$@"; do
  if [ "$arg" = "--" ]; then
    parse_test_names=false
    continue
  fi

  if [ "$parse_test_names" = "true" ]; then
    test_names+=("$arg")
  else
    cargo_test_args+=("$arg")
  fi
done

if [ ${#test_names[@]} -eq 0 ]; then
  printf 'At least one test name is required.\n' >&2
  exit 1
fi

workspace_root="$(pwd)"
binary_path="${FILEUNI_TEST_BINARY:-}"

if [ -z "$binary_path" ]; then
  cargo build --locked -p fileuni --bin fileuni
  binary_path="$workspace_root/target/debug/fileuni"
fi

if [ ! -f "$binary_path" ]; then
  printf 'fileuni binary not found: %s\n' "$binary_path" >&2
  exit 1
fi

for test_name in "${test_names[@]}"; do
  printf '\n==> Running %s\n' "$test_name"
  FILEUNI_TEST_BINARY="$binary_path" \
    cargo test --locked -p fileuni-integration-tests --test "$test_name" -- --nocapture "${cargo_test_args[@]}"
done
