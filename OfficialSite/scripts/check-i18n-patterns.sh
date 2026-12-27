#!/usr/bin/env bash
set -euo pipefail

pattern='^(const localeOverrides|const fill =|const translations(En|ZhCn|Es|De|Fr|Ru|Ja)?|const t(_[A-Za-z0-9_]+)?[[:space:]]*=[[:space:]]*\{)|getLocaleCopy\(fill\(|const t = \(en: string, zhCn\?: string\)'
output_file=/tmp/fileuni_i18n_check.out

if command -v rg >/dev/null 2>&1; then
  search_cmd=(rg -n "$pattern" src/components src/pages)
else
  search_cmd=(grep -R -n -E "$pattern" src/components src/pages)
fi

if "${search_cmd[@]}" >"$output_file"; then
  printf 'i18n check failed. Found component/page-local translation patterns that should live in src/i18n/**/*.ts locale modules:\n' >&2
  cat "$output_file" >&2
  rm -f "$output_file"
  exit 1
fi

rm -f "$output_file"
printf 'i18n check passed.\n'
