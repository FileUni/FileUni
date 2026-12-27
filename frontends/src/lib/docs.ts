import i18next from '@/lib/i18n';
import { LOCALE_MENU_OPTIONS } from '@/i18n/core';

const DOCS_ORIGIN = 'https://fileuni.com';

const resolveDocsLocalePrefix = (lang: string | undefined): string => {
  const raw = (lang || '').toLowerCase();
  const base = raw.split('-')[0] || '';

  const exact = LOCALE_MENU_OPTIONS.find((option) => option.code.toLowerCase() === raw);
  if (exact) return exact.pathPrefix;
  const map = Object.fromEntries(
    LOCALE_MENU_OPTIONS.map((option) => [option.code.split('-')[0] || option.code, option.pathPrefix]),
  ) as Record<string, string>;
  return map[base] ?? '';
};

const normalizePath = (path: string): string => {
  if (!path) return '/';
  return path.startsWith('/') ? path : `/${path}`;
};


export function docsUrl(path: string = '/', lang?: string): string {
  const resolvedLang = lang ?? i18next.language;
  const prefix = resolveDocsLocalePrefix(resolvedLang);
  const p = normalizePath(path);


  const knownPrefixes = LOCALE_MENU_OPTIONS.map((option) => option.pathPrefix).filter(Boolean);
  if (p === '/docs' || p.startsWith('/docs/')) {
    return `${DOCS_ORIGIN}${prefix}${p}`;
  }
  if (
    knownPrefixes.some((candidate) => p === candidate || p.startsWith(`${candidate}/docs`))
  ) {
    return `${DOCS_ORIGIN}${p}`;
  }

  return `${DOCS_ORIGIN}${prefix}/docs${p === '/' ? '/' : p}`;
}

export function docsHomeUrl(lang?: string): string {
  return docsUrl('/', lang);
}
