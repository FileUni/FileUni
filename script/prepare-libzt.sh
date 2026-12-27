#!/usr/bin/env bash

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

LIBZT_REPO_URL="${LIBZT_REPO_URL:-https://github.com/zerotier/libzt.git}"
LIBZT_REV="${LIBZT_REV:-4c75b0d90977a55c373c5842a2fd68f883310d31}"
LIBZT_ROOT="${FILEUNI_LIBZT_ROOT:-$PROJECT_ROOT/_TmpData/libzt-host}"
LIBZT_SRC_DIR="${FILEUNI_LIBZT_SRC_DIR:-$LIBZT_ROOT/src}"
LIBZT_BUILD_DIR="${FILEUNI_LIBZT_BUILD_DIR:-$LIBZT_ROOT/build}"
LIBZT_ENV_FILE="${FILEUNI_LIBZT_ENV_FILE:-$LIBZT_ROOT/env.sh}"

log() {
  printf '[libzt] %s\n' "$1"
}

resolve_tool() {
  local preferred fallback
  preferred="$1"
  fallback="$2"
  if command -v "$preferred" >/dev/null 2>&1; then
    command -v "$preferred"
    return
  fi
  command -v "$fallback"
}

ensure_source() {
  mkdir -p "$LIBZT_ROOT"
  if [ ! -d "$LIBZT_SRC_DIR/.git" ]; then
    log "Cloning libzt source repository"
    git clone "$LIBZT_REPO_URL" "$LIBZT_SRC_DIR"
  fi

  log "Updating libzt source to ${LIBZT_REV}"
  git -C "$LIBZT_SRC_DIR" fetch --tags origin
  git -C "$LIBZT_SRC_DIR" checkout --force --detach "$LIBZT_REV"
  git -C "$LIBZT_SRC_DIR" submodule update --init --recursive
}

build_static_lib() {
  local jobs
  local resolved_cc resolved_cxx
  jobs="$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)"
  resolved_cc="${CC:-gcc}"
  resolved_cxx="${CXX:-g++}"

  log "Configuring host static library build"
  cmake \
    -S "$LIBZT_SRC_DIR" \
    -B "$LIBZT_BUILD_DIR" \
    -G Ninja \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    -DCMAKE_C_COMPILER="${resolved_cc}" \
    -DCMAKE_CXX_COMPILER="${resolved_cxx}" \
    -DZTS_ENABLE_RUST=1 \
    -DBUILD_STATIC_LIB=ON \
    -DBUILD_SHARED_LIB=OFF \
    -DBUILD_HOST_SELFTEST=OFF \
    -DZTS_DISABLE_CENTRAL_API=ON \
    -DALLOW_INSTALL_TARGET=OFF

  log "Building libzt static library"
  cmake --build "$LIBZT_BUILD_DIR" --target zt-static -j "$jobs"
}

write_env_file() {
  local lib_dir include_dir resolved_ar resolved_ranlib resolved_cc resolved_cxx
  lib_dir="$LIBZT_BUILD_DIR/lib"
  include_dir="$LIBZT_SRC_DIR/include"
  resolved_cc="${CC:-gcc}"
  resolved_cxx="${CXX:-g++}"
  resolved_ar="$(resolve_tool "${AR:-llvm-ar}" ar)"
  resolved_ranlib="$(resolve_tool "${RANLIB:-llvm-ranlib}" ranlib)"

  if [ ! -f "$lib_dir/libzt.a" ]; then
    printf '[libzt] expected static library not found: %s\n' "$lib_dir/libzt.a" >&2
    exit 1
  fi
  if [ ! -f "$include_dir/ZeroTierSockets.h" ]; then
    printf '[libzt] expected header not found: %s\n' "$include_dir/ZeroTierSockets.h" >&2
    exit 1
  fi

  cat > "$LIBZT_ENV_FILE" <<EOF
export CC="${resolved_cc}"
export CXX="${resolved_cxx}"
export AR="${resolved_ar}"
export RANLIB="${resolved_ranlib}"
export CMAKE_C_COMPILER="${CMAKE_C_COMPILER:-${resolved_cc}}"
export CMAKE_CXX_COMPILER="${CMAKE_CXX_COMPILER:-${resolved_cxx}}"
export LIBZT_LIB_DIR="$lib_dir"
export LIBZT_INCLUDE_DIR="$include_dir"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="${resolved_cxx}"
EOF

  if [ -n "${GITHUB_ENV:-}" ]; then
    cat >> "$GITHUB_ENV" <<EOF
CC=${resolved_cc}
CXX=${resolved_cxx}
AR=${resolved_ar}
RANLIB=${resolved_ranlib}
CMAKE_C_COMPILER=${CMAKE_C_COMPILER:-${resolved_cc}}
CMAKE_CXX_COMPILER=${CMAKE_CXX_COMPILER:-${resolved_cxx}}
LIBZT_LIB_DIR=$lib_dir
LIBZT_INCLUDE_DIR=$include_dir
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=${resolved_cxx}
EOF
  fi

  log "Environment file written to $LIBZT_ENV_FILE"
}

ensure_source
build_static_lib
write_env_file
