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


export const SPA_ROUTES = ['user', 'admin'] as const;
export type SpaRoute = typeof SPA_ROUTES[number];


export function isSpaRoute(pathname: string): boolean {
  const segment = pathname.split('/').filter(Boolean)[0];
  return SPA_ROUTES.includes(segment as SpaRoute);
}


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
  login: 'user/login',
  register: 'user/register',
  dashboard: 'user',
  admin: 'admin',
} as const;

export const AUTH_ROUTES = {
  login: 'user/login',
  register: 'user/register',
  forgotPassword: 'user/forgot-password',
  resetPassword: 'user/reset-password',
  bindEmail: 'user/bind-email',
} as const;

export type AuthRouteKey = keyof typeof AUTH_ROUTES;

const DOCS_BASE_URL = 'https://docs.fileuni.com';
const DOCS_PREFIX_BY_LANG = Object.fromEntries(
  SUPPORTED_LANGS.map((lang) => [lang, LANG_METADATA[lang].pathPrefix]),
) as Record<Lang, string>;


export function getRoute(key: keyof typeof ROUTES, l: Lang): string {
  const path = ROUTES[key];
  if (key === 'docs') {
    const prefix = DOCS_PREFIX_BY_LANG[l] ?? '';
    return `${DOCS_BASE_URL}${prefix}/`;
  }

  if (key === 'login') {
    return getAuthUrl('login', l);
  }

  if (key === 'register') {
    return getAuthUrl('register', l);
  }

  if (key === 'dashboard') {
    return getUserUrl(l, 'dashboard');
  }

  if (key === 'admin') {
    return getAdminUrl(l, 'dashboard');
  }

  return translatePath(`/${path}`, l);
}


export function getDocsUrl(pathname: string, lang: Lang): string {
  const trimmed = pathname.startsWith('/') ? pathname.slice(1) : pathname;
  const prefix = DOCS_PREFIX_BY_LANG[lang] ?? '';
  const normalized = trimmed ? `/${trimmed.replace(/^\/+/, '')}` : '/';
  return `${DOCS_BASE_URL}${prefix}${normalized}`;
}


export function getAuthUrl(
  key: AuthRouteKey,
  lang: Lang,
  searchParams?: URLSearchParams | Record<string, string | undefined>,
): string {
  const basePath = translatePath(`/${AUTH_ROUTES[key]}`, lang);
  if (!searchParams) {
    return basePath;
  }

  const params =
    searchParams instanceof URLSearchParams
      ? searchParams
      : new URLSearchParams(
          Object.entries(searchParams).flatMap(([paramKey, value]) =>
            value === undefined ? [] : [[paramKey, value]],
          ),
        );

  const query = params.toString();
  return query ? `${basePath}?${query}` : basePath;
}


export function getSpaUrl(basePath: SpaRoute, lang: Lang, hashPath?: string): string {
  const hash = hashPath ? `${lang}/${hashPath}` : lang;
  return `/${basePath}/#${hash}`;
}


export function getAdminUrl(lang: Lang, page?: string): string {
  return getSpaUrl('admin', lang, page ? `admin/${page}` : undefined);
}


export function getUserUrl(lang: Lang, page?: string): string {
  return getSpaUrl('user', lang, page);
}


export function navigateInSpa(lang: Lang, page: string, subId?: string): void {
  const hash = subId ? `${lang}/${page}/${subId}` : `${lang}/${page}`;
  window.location.hash = hash;
}
