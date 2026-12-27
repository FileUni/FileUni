#!/usr/bin/env bash
set -euo pipefail


show_usage() {
  printf 'Usage:\n' >&2
  printf '  %s alpha          # bump to next alpha prerelease\n' "$0" >&2
  printf '  %s <version>      # e.g. 1.0.0, 1.0.0-beta.1\n' "$0" >&2
  printf '\nOptions:\n' >&2
  printf '  -h, --help        # show this help\n' >&2
}

if [ "$#" -ne 1 ]; then
  show_usage
  exit 1
fi

case "$1" in
  -h|--help)
    show_usage
    exit 0
    ;;
esac

requested_release="$1"


workspace_root="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "${workspace_root}"


dirty="$(git status --porcelain=v1)"
if [ -n "${dirty}" ]; then
  printf 'ERROR: working tree has uncommitted changes. Commit or stash them first.\n' >&2
  printf '%s\n' "${dirty}" >&2
  exit 1
fi


current_branch="$(git rev-parse --abbrev-ref HEAD)"
remote_name="$(git remote | head -1 || true)"

if [ -n "${remote_name}" ]; then
  git fetch --quiet "${remote_name}" 2>/dev/null || true

  upstream="@{u}"
  if git rev-parse --verify "${upstream}" >/dev/null 2>&1; then
    local_sha="$(git rev-parse HEAD)"
    remote_sha="$(git rev-parse "${upstream}")"
    merge_base="$(git merge-base HEAD "${upstream}" 2>/dev/null || true)"

    if [ "${local_sha}" = "${remote_sha}" ]; then
      :
    elif [ "${merge_base}" = "${remote_sha}" ]; then
      printf 'ERROR: local branch is AHEAD of remote. Push your changes first.\n' >&2
      exit 1
    elif [ "${merge_base}" = "${local_sha}" ]; then
      printf 'ERROR: local branch is BEHIND remote. Pull/rebase first.\n' >&2
      exit 1
    else
      printf 'ERROR: local branch has diverged from remote. Resolve manually.\n' >&2
      exit 1
    fi
  fi
fi


last_tag="$(git tag -l 'fileuni-v*' --sort=-version:refname | grep -Ev '(alpha|beta|rc|test|demo|temp|tmp)' | head -1 || true)"

if [ -z "${last_tag}" ]; then

  last_tag="$(git tag -l 'fileuni-v*' --sort=-version:refname | head -1 || true)"
fi

if [ -z "${last_tag}" ]; then
  range="HEAD"
  range_display="all history"
else
  range="${last_tag}..HEAD"
  range_display="since ${last_tag}"
fi


commits="$(git log "${range}" --pretty=format:'%h %s' --reverse 2>/dev/null || true)"

if [ -z "${commits}" ]; then
  printf 'WARNING: no commits %s. Skipping update log.\n' "${range_display}" >&2
else

  timestamp="$(date -u '+%y%m%d-%H%M%S')"
  update_dir="packaging/update"
  update_file="${update_dir}/${timestamp}.md"

  mkdir -p "${update_dir}"

  {
    printf '# Release Update %s\n\n' "${timestamp}"
    printf -- '- Generated at: %s (UTC)\n' "$(date -u '+%Y-%m-%d %H:%M:%S')"
    printf -- '- Last release tag: %s\n' "${last_tag:-none}"
    printf -- '- Commits %s\n\n' "${range_display}"
    printf '## Commits\n\n'
    printf '%s\n' "${commits}" | while IFS= read -r line; do
      printf -- '- %s\n' "${line}"
    done
  } > "${update_file}"

  printf 'Generated update log: %s (%d commits)\n' "${update_file}" "$(printf '%s\n' "${commits}" | wc -l | tr -d ' ')"


  git add "${update_file}"
  git commit -m "add update/${timestamp}.md"
fi


printf 'Running: cargo release %s --execute\n' "${requested_release}"
cargo release "${requested_release}" --execute --no-confirm


version="$(python3 - <<'PY'
import pathlib, sys, tomllib
data = tomllib.loads(pathlib.Path("apps/cli/Cargo.toml").read_text("utf-8"))
version = (data.get("package") or {}).get("version")
if not version:
    sys.exit("missing package.version in apps/cli/Cargo.toml")
print(version)
PY
)"

tag="fileuni-v${version}"

if ! git rev-parse -q --verify "refs/tags/${tag}^{commit}" >/dev/null 2>&1; then
  printf 'ERROR: release tag %s was not created locally.\n' "${tag}" >&2
  exit 1
fi

printf 'Release tag %s created successfully.\n' "${tag}"


if [ -n "${remote_name}" ]; then
  for attempt in 1 2 3 4 5; do
    if git ls-remote --exit-code --tags "${remote_name}" "refs/tags/${tag}" >/dev/null 2>&1; then
      printf 'Verified remote release tag %s on %s\n' "${tag}" "${remote_name}"
      exit 0
    fi
    sleep 1
  done

  printf 'Remote tag %s not found, pushing explicitly...\n' "${tag}"
  git push "${remote_name}" "refs/tags/${tag}"

  for attempt in 1 2 3 4 5; do
    if git ls-remote --exit-code --tags "${remote_name}" "refs/tags/${tag}" >/dev/null 2>&1; then
      printf 'Verified remote release tag %s on %s\n' "${tag}" "${remote_name}"
      exit 0
    fi
    sleep 1
  done

  printf 'ERROR: failed to verify remote release tag %s\n' "${tag}" >&2
  exit 1
fi

printf 'Release %s completed (no remote configured, local only).\n' "${tag}"
