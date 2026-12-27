import { buildLocaleUrl, type SupportedLocale } from './core';

const SITE_BASE_URL = 'https://fileuni.com';
const DOCS_BASE_URL = 'https://docs.fileuni.com';


export function getSiteUrl(locale: SupportedLocale, pathname = '/'): string {
  return buildLocaleUrl(SITE_BASE_URL, locale, pathname);
}


export function getDocsUrl(locale: SupportedLocale, pathname = '/'): string {
  return buildLocaleUrl(DOCS_BASE_URL, locale, pathname);
}
