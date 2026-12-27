import {
  DEFAULT_LOCALE,
  LOCALE_METADATA,
  SUPPORTED_LOCALES,
  getAlternateLocaleEntries as getSharedAlternateLocaleEntries,
  getLocaleFromPathname,
  translatePathWithLocale,
  type SupportedLocale,
} from './core';

export const DEFAULT_LANG = DEFAULT_LOCALE;
export const SUPPORTED_LANGS = SUPPORTED_LOCALES;
export type Lang = SupportedLocale;
export const LANG_METADATA = LOCALE_METADATA;




export function getLangFromUrl(url: URL): Lang {
  return getLocaleFromPathname(url.pathname);
}


export function getLangMeta(lang: Lang) {
  return LANG_METADATA[lang];
}


export function translatePath(path: string, l: Lang): string {
  return translatePathWithLocale(path, l);
}


export function getAlternateLangEntries(path: string) {
  return getSharedAlternateLocaleEntries(path).map(({ locale, pathname }) => ({
    lang: locale,
    href: pathname,
  }));
}


export const ROUTES = {
  home: '',
  download: 'download',
  docs: 'docs',
  demo: 'demo',
} as const;





export function getRoute(key: keyof typeof ROUTES, l: Lang): string {
  const path = ROUTES[key];
  if (key === 'docs') {
    return translatePath('/docs/', l);
  }





  return translatePath(`/${path}`, l);
}


export function getDocsUrl(pathname: string, lang: Lang): string {
  const trimmed = pathname.replace(/^\/+|\/+$/g, '');
  const base = translatePath('/docs/', lang);
  return trimmed ? `${base}${trimmed}/` : base;
}




