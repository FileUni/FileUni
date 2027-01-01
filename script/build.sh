#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$PROJECT_ROOT"

TARGET="aarch64-unknown-linux-musl"
PROFILE="release"
SKIP_FRONTEND=0

for arg in "$@"; do
  case "$arg" in
    --release)
      PROFILE="release"
      ;;
    --debug)
      PROFILE="debug"
      ;;
    --skip-frontend)
      SKIP_FRONTEND=1
      ;;
    -h|--help)
      printf 'Usage: %s [target] [--release|--debug] [--skip-frontend]\n' "$0"
      printf 'Default target: aarch64-unknown-linux-musl, default profile: release\n'
      exit 0
      ;;
    -*)
      printf 'Unknown option: %s\n' "$arg" >&2
      exit 1
      ;;
    *)
      TARGET="$arg"
      ;;
  esac
done

TOOLCHAIN="nightly-2027-01-01"
if ! rustup toolchain list | grep -q "^${TOOLCHAIN}"; then
  printf 'Rust toolchain %s is not installed. Install it once with: rustup toolchain install %s\n' "$TOOLCHAIN" "$TOOLCHAIN" >&2
  exit 1
fi
RUSTC_VERSION="$(rustup run "$TOOLCHAIN" rustc --version)"
case "$RUSTC_VERSION" in
  *nightly*)
    printf 'rustc: %s\n' "$RUSTC_VERSION"
    ;;
  *)
    printf 'rustc is not nightly: %s\n' "$RUSTC_VERSION" >&2
    exit 1
    ;;
esac

if ! command -v zig >/dev/null 2>&1; then
  printf 'zig not found in PATH\n' >&2
  exit 1
fi
printf 'zig: %s\n' "$(zig version)"

if [ "$SKIP_FRONTEND" -eq 0 ]; then
  (
    cd frontends
    if [ ! -d node_modules ]; then
      bun install
    fi
    bun run build
    test -f dist/index.html
  )
fi

case "$TARGET" in
  aarch64-unknown-linux-musl)
    ZIG_TARGET="aarch64-linux-musl"
    ;;
  aarch64-unknown-linux-gnu)
    ZIG_TARGET="aarch64-linux-gnu"
    ;;
  x86_64-unknown-linux-musl)
    ZIG_TARGET="x86_64-linux-musl"
    ;;
  x86_64-unknown-linux-gnu)
    ZIG_TARGET="x86_64-linux-gnu"
    ;;
  armv7-unknown-linux-musleabihf)
    ZIG_TARGET="arm-linux-musleabihf"
    ;;
  i686-unknown-linux-musl)
    ZIG_TARGET="x86-linux-musl"
    ;;
  *)
    printf 'Unsupported target: %s\n' "$TARGET" >&2
    exit 1
    ;;
esac

WRAP_DIR="$PROJECT_ROOT/target/zigwrap-$TARGET"
mkdir -p "$WRAP_DIR"
for tool in cc cxx; do
  {
    printf '#!/usr/bin/env bash\n'
    printf 'args=()\n'
    printf 'for a in "$@"; do\n'
    printf '  case "$a" in --target=*) ;; *) args+=("$a") ;; esac\n'
    printf 'done\n'
    printf 'exec zig %s -target %s "${args[@]}"\n' "$tool" "$ZIG_TARGET"
  } > "$WRAP_DIR/$tool"
done
printf '#!/usr/bin/env bash\nexec zig ar "$@"\n' > "$WRAP_DIR/ar"
printf '#!/usr/bin/env bash\nexec zig ranlib "$@"\n' > "$WRAP_DIR/ranlib"
chmod +x "$WRAP_DIR/cc" "$WRAP_DIR/cxx" "$WRAP_DIR/ar" "$WRAP_DIR/ranlib"

TARGET_UNDERSCORE="$(printf '%s' "$TARGET" | tr '-' '_')"
TARGET_UPPER="$(printf '%s' "$TARGET_UNDERSCORE" | tr '[:lower:]' '[:upper:]')"
export "CC_${TARGET_UNDERSCORE}=$WRAP_DIR/cc"
export "CXX_${TARGET_UNDERSCORE}=$WRAP_DIR/cxx"
export "AR_${TARGET_UNDERSCORE}=$WRAP_DIR/ar"
export "RANLIB_${TARGET_UNDERSCORE}=$WRAP_DIR/ranlib"
export "CARGO_TARGET_${TARGET_UPPER}_LINKER=$WRAP_DIR/cc"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export RUSTFLAGS="${RUSTFLAGS:-} -C link-self-contained=no"

if [ "$PROFILE" = "release" ]; then
  rustup run "$TOOLCHAIN" cargo build --release --package fileuni --bin fileuni --target "$TARGET"
  BINARY="$PROJECT_ROOT/target/$TARGET/release/fileuni"
else
  rustup run "$TOOLCHAIN" cargo build --package fileuni --bin fileuni --target "$TARGET"
  BINARY="$PROJECT_ROOT/target/$TARGET/debug/fileuni"
fi

ls -lh "$BINARY"
printf 'Built: %s\n' "$BINARY"
