#!/usr/bin/env bash


set -e


if [ -z "${IN_NIX_SHELL:-}" ] && [ -z "${devShell:-}" ] && ! command -v cargo >/dev/null 2>&1; then
  echo ""
  echo "  [提示] cargo 未在 PATH 中。请先进入 flake devShell："
  echo "         nix develop    # 或已安装 direnv: direnv allow / eval \"\$(direnv export bash)\""
  echo ""
fi


old_stty_cfg=""
if [ -t 0 ]; then
  old_stty_cfg=$(stty -g)
fi

cleanup() {

  if [ -n "$old_stty_cfg" ] && [ -t 0 ]; then
    stty "$old_stty_cfg"
  fi

  tput cnorm
  echo "终端状态已清理"
}


trap cleanup EXIT INT TERM

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
EXIT_CODE=0

log_info() {
  echo "[INFO] $1"
}

log_success() {
  echo "[OK] $1"
}

log_error() {
  echo "[ERROR] $1"
}

prepare_libzt_runtime() {
  log_info "Preparing libzt runtime dependency..."
  bash "$SCRIPT_DIR/prepare-libzt.sh"

  source "$PROJECT_ROOT/_TmpData/libzt-host/env.sh"
}

ensure_cli_package_exists() {
  if ! cargo metadata --no-deps --format-version 1 | rg -q '"name":"fileuni"'; then
    log_error "Cargo package 'fileuni' not found"
    exit 1
  fi
}

sync_shared_files() {
  if [ -f "$SCRIPT_DIR/fileSync.sh" ]; then
    log_info "Syncing shared files..."
    bash "$SCRIPT_DIR/fileSync.sh"
  fi
}

cleanup() {
  log_info "Stopping all processes..."
  jobs -p | xargs -r kill 2>/dev/null || true
  exit "$EXIT_CODE"
}

trap cleanup SIGINT SIGTERM

start_cli_backend() {
  log_info "Starting CLI backend..."
  cd "$PROJECT_ROOT"
  ensure_cli_package_exists
  cargo run -p fileuni --features libzt-runtime -- --runtime-dir ./_TmpData/ &
  CLI_BACKEND_PID=$!

}

start_cli_frontend() {
  log_info "Starting unified frontend (web dev)..."
  cd "$PROJECT_ROOT/frontends"
  bun run dev --host &
  CLI_FRONTEND_PID=$!
}

build_cli_frontend() {
  log_info "Building unified frontend..."
  cd "$PROJECT_ROOT/frontends"
  bun run build
}

start_plugin_chat_frontend() {
  log_info "Starting fileuni-chat Astro frontend..."
  cd "$PROJECT_ROOT/fileuni-extensions/fileuni-chat/frontend"
  bun run dev &
  FILEUNI_CHAT_FRONTEND_PID=$!
}

start_plugin_chat_server() {
  log_info "Starting fileuni-chat native debug bridge..."
  cd "$PROJECT_ROOT/fileuni-extensions/fileuni-chat"
  cargo run --features native-server --bin fileuni-chat-dev-server &
  FILEUNI_CHAT_SERVER_PID=$!
}

start_tauri_frontend() {
  log_info "Starting unified frontend (tauri dev)..."
  cd "$PROJECT_ROOT/frontends"
  bun run dev:tauri &
  TAURI_FRONTEND_PID=$!
}

start_tauri_dev() {
  log_info "Starting Tauri GUI dev..."
  cd "$PROJECT_ROOT"
  bunx tauri dev --features libzt-runtime --config apps/gui/tauri.conf.json --config '{"build": {"beforeDevCommand": ""}}' &
  TAURI_PID=$!
}

start_official_site_docs_dev() {
  log_info "Starting OfficialSiteDocs local dev..."
  cd "$PROJECT_ROOT/OfficialSiteDocs"
  bun run dev --host &
  OFFICIAL_SITE_DOCS_PID=$!
}

start_official_site_private_dev() {
  log_info "Starting OfficialSite local dev..."
  cd "$PROJECT_ROOT/OfficialSite"
  bun run dev --host &
  OFFICIAL_SITE_PRIVATE_PID=$!
}

wait_for_any_failure() {
  set +e
  while [ "$(jobs -pr | wc -l)" -gt 0 ]; do
    wait -n
    status=$?
    if [ "$status" -ne 0 ]; then
      set -e
      return "$status"
    fi
  done
  set -e
  return 0
}

cli_dev() {
  sync_shared_files
  prepare_libzt_runtime
  log_info "Starting WebUI development environment..."
  start_cli_frontend
  sleep 2
  start_cli_backend
  log_success "CLI dev environment ready!"
  log_info "Check output above for actual addresses"
  set +e
  wait_for_any_failure
  EXIT_CODE=$?
  set -e
  if [ "$EXIT_CODE" -ne 0 ]; then
    log_error "A dev process exited with status $EXIT_CODE"
    cleanup
  fi
  wait
}

gui_dev() {
  sync_shared_files
  prepare_libzt_runtime
  log_info "Starting Tauri development environment..."
  start_tauri_frontend
  sleep 2
  start_tauri_dev
  log_success "GUI dev environment ready!"
  log_info "Check output above for actual addresses"
  set +e
  wait_for_any_failure
  EXIT_CODE=$?
  set -e
  if [ "$EXIT_CODE" -ne 0 ]; then
    log_error "A dev process exited with status $EXIT_CODE"
    cleanup
  fi
  wait
}

frontend_all_build() {
  sync_shared_files
  log_info "Building unified frontend..."
  build_cli_frontend
  log_success "Frontend build completed"
}

official_site_docs_dev() {
  log_info "Starting OfficialSiteDocs local test environment..."
  start_official_site_docs_dev
  log_success "OfficialSiteDocs local test environment ready!"
  log_info "Check output above for actual address"
  set +e
  wait_for_any_failure
  EXIT_CODE=$?
  set -e
  if [ "$EXIT_CODE" -ne 0 ]; then
    log_error "A dev process exited with status $EXIT_CODE"
    cleanup
  fi
  wait
}

official_site_private_dev() {
  log_info "Starting OfficialSite local test environment..."
  start_official_site_private_dev
  log_success "OfficialSite local test environment ready!"
  log_info "Check output above for actual address"
  set +e
  wait_for_any_failure
  EXIT_CODE=$?
  set -e
  if [ "$EXIT_CODE" -ne 0 ]; then
    log_error "A dev process exited with status $EXIT_CODE"
    cleanup
  fi
  wait
}

plugin_chat_dev() {
  log_info "Starting fileuni-chat plugin development environment..."
  start_plugin_chat_frontend
  sleep 2
  start_plugin_chat_server
  log_success "fileuni-chat plugin development environment ready!"
  log_info "Check output above for actual addresses"
  set +e
  wait_for_any_failure
  EXIT_CODE=$?
  set -e
  if [ "$EXIT_CODE" -ne 0 ]; then
    log_error "A dev process exited with status $EXIT_CODE"
    cleanup
  fi
  wait
}

print_usage() {
  echo "FileUni Development Script"
  echo ""
  echo "Usage: bash dev.sh <command>"
  echo ""
  echo "Commands:"
  echo "  ui:dev                 Aliases: cli:dev, 1"
  echo "  tauri:dev              Aliases: gui:dev, 2"
  echo "  frontend:build         Aliases: frontend:all-build, 3"
  echo "  official-site-docs:dev Aliases: docs:dev, 4"
  echo "  official-site:dev      Aliases: official-site-private:dev, site:dev, 5"
  echo "  plugin-chat:dev       Alias: 6"
  echo ""
  echo "Examples:"
  echo "  bash script/dev.sh cli:dev"
  echo "  bash script/dev.sh gui:dev"
  echo "  bash script/dev.sh official-site-docs:dev"
  echo "  bash script/dev.sh official-site:dev"
  echo "  bash script/dev.sh plugin-chat:dev"
  echo "  bash script/dev.sh 4"
  echo "  bash script/dev.sh 5"
  echo "  bash script/dev.sh 6"
}

case "${1:-}" in
ui:dev | cli:dev | 1)
  cli_dev
  ;;
tauri:dev | gui:dev | 2)
  gui_dev
  ;;
frontend:build | frontend:all-build | 3)
  frontend_all_build
  ;;
official-site-docs:dev | docs:dev | 4)
  official_site_docs_dev
  ;;
official-site:dev | official-site-private:dev | site:dev | 5)
  official_site_private_dev
  ;;
plugin-chat:dev | 6)
  plugin_chat_dev
  ;;
-h | --help | help)
  print_usage
  ;;
*)
  print_usage
  exit 1
  ;;
esac
