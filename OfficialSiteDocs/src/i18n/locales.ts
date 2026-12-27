import {
  DEFAULT_LOCALE,
  LOCALE_MENU_OPTIONS,
  getLocaleFromPathname,
  translatePathWithLocale,
  type SupportedLocale,
} from './core';

export type DocsLocale = SupportedLocale;

export type DocsLocaleOption = {
  code: DocsLocale;
  label: string;
  flag: string;
  pathPrefix: string;
};

export const DOCS_DEFAULT_LOCALE = DEFAULT_LOCALE;

export const DOCS_LOCALE_OPTIONS: DocsLocaleOption[] = LOCALE_MENU_OPTIONS.map((locale) => ({
  code: locale.code,
  label: locale.nativeLabel,
  flag: locale.flag,
  pathPrefix: locale.pathPrefix,
}));


export function getDocsLocaleFromPath(pathname: string): DocsLocale {
  return getLocaleFromPathname(pathname);
}


export function toDocsLocalePath(pathname: string, locale: DocsLocale): string {
  return translatePathWithLocale(pathname, locale);
}
