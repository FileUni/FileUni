import {
  LANGUAGE_COOKIE_KEY,
  LOCALE_MENU_OPTIONS,
  initPathLocaleThemeBootstrap,
  type SupportedLocale,
} from '../i18n/core';

const BOOTSTRAP_ID = 'layout-bootstrap';
const COOKIE_MAX_AGE_SECONDS = 60 * 60 * 24 * 365;

type LayoutBootstrapPayload = {
  currentLang?: SupportedLocale;
};

function readBootstrapPayload(): LayoutBootstrapPayload {
  const element = document.getElementById(BOOTSTRAP_ID);
  if (!element?.textContent) {
    return { currentLang: 'en' };
  }

  try {
    return JSON.parse(element.textContent) as LayoutBootstrapPayload;
  } catch {
    return { currentLang: 'en' };
  }
}

export function initPrivateLayoutBootstrap(): void {
  const bootstrap = readBootstrapPayload();
  initPathLocaleThemeBootstrap({
    currentLocale: bootstrap.currentLang ?? 'en',
    localeOptions: LOCALE_MENU_OPTIONS,
    langCookieKey: LANGUAGE_COOKIE_KEY,
    themeCookieKey: 'theme',
    cookieMaxAgeSeconds: COOKIE_MAX_AGE_SECONDS,
    themeStrategy: 'class-dark',
    respectHash: true,
  });
}
