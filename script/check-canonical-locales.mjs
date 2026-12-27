import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDir, '..');

const SCAN_ROOTS = [
  'frontends/src',
  'frontends/scripts',
  'OfficialSite/src',
  'OfficialSite/scripts',
  'OfficialSiteDocs/src',
  'OfficialSiteDocs/scripts',
  'ts_shared',
].map((relativePath) => path.join(workspaceRoot, relativePath));

const INCLUDED_EXTENSIONS = new Set(['.ts', '.tsx', '.astro', '.md', '.js', '.mjs', '.cjs', '.json']);
const SKIPPED_DIRS = new Set(['node_modules', 'dist', '.astro', '.wrangler', '.wrangler-home']);
const ALLOWLIST_SUFFIXES = [
  'ts_shared/i18n-core/detect.ts',
  'ts_shared/i18n-core/locales.ts',
  'frontends/scripts/check-i18n-modules.mjs',
  'frontends/src/layouts/Layout.astro',
  'frontends/src/components/file-manager/components/MarkdownVditorEditor.tsx',
];

const FORBIDDEN_PATTERNS = [
  { label: 'zh-cn', regex: /\bzh-cn\b/g },
  { label: 'zh_CN', regex: /\bzh_CN\b/g },
  { label: 'zh-hant', regex: /\bzh-hant\b/g },
  { label: 'zh_Hant', regex: /\bzh_Hant\b/g },
  { label: 'zh-hans', regex: /\bzh-hans\b/g },
  { label: 'zh_Hans', regex: /\bzh_Hans\b/g },
  { label: 'zh-tw', regex: /\bzh-tw\b/g },
  { label: 'zh_TW', regex: /\bzh_TW\b/g },
  { label: 'zh-hk', regex: /\bzh-hk\b/g },
  { label: 'zh_HK', regex: /\bzh_HK\b/g },
  { label: 'zh-mo', regex: /\bzh-mo\b/g },
  { label: 'zh_MO', regex: /\bzh_MO\b/g },
  { label: 'zh-sg', regex: /\bzh-sg\b/g },
  { label: 'zh_SG', regex: /\bzh_SG\b/g },
];

function collectFiles(dir, acc = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (!SKIPPED_DIRS.has(entry.name)) {
        collectFiles(path.join(dir, entry.name), acc);
      }
      continue;
    }

    if (entry.isFile() && INCLUDED_EXTENSIONS.has(path.extname(entry.name))) {
      acc.push(path.join(dir, entry.name));
    }
  }
  return acc;
}

function isAllowlisted(filePath) {
  const relativePath = path.relative(workspaceRoot, filePath).replaceAll('\\', '/');
  return ALLOWLIST_SUFFIXES.some((suffix) => relativePath.endsWith(suffix));
}

function collectMatches(filePath) {
  if (isAllowlisted(filePath)) {
    return [];
  }

  const source = readFileSync(filePath, 'utf8');
  const lines = source.split(/\r?\n/);
  const matches = [];

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    for (const pattern of FORBIDDEN_PATTERNS) {
      if (pattern.regex.test(line)) {
        matches.push({
          filePath,
          lineNumber: index + 1,
          pattern: pattern.label,
          line: line.trim(),
        });
      }
      pattern.regex.lastIndex = 0;
    }
  }

  return matches;
}

const violations = SCAN_ROOTS.flatMap((root) => collectFiles(root).flatMap((filePath) => collectMatches(filePath)));

if (violations.length > 0) {
  const detail = violations
    .map((item) => {
      const relativePath = path.relative(workspaceRoot, item.filePath).replaceAll('\\', '/');
      return `${relativePath}:${item.lineNumber} [${item.pattern}] ${item.line}`;
    })
    .join('\n');
  throw new Error(
    `Non-canonical locale literals are not allowed. Use canonical BCP 47 forms such as zh-CN and zh-Hant.\n${detail}`,
  );
}

console.log('Canonical locale check passed.');
