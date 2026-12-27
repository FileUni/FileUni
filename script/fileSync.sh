#!/usr/bin/env bash


set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

FAVICON_SOURCE="$PROJECT_ROOT/OfficialSite/public/favicon.svg"
FAVICON_TARGETS=(
    "$PROJECT_ROOT/frontends/public"
)

if [ ! -f "$FAVICON_SOURCE" ]; then
    echo "Error: Favicon source not found: $FAVICON_SOURCE"
    exit 1
fi

echo "Syncing favicon.svg..."
for target_dir in "${FAVICON_TARGETS[@]}"; do
    if [ -d "$target_dir" ]; then
        cp "$FAVICON_SOURCE" "$target_dir/favicon.svg"
        echo "  -> $target_dir/favicon.svg"
    else
        echo "Warning: Target directory not found: $target_dir"
    fi
done
echo "Done."
