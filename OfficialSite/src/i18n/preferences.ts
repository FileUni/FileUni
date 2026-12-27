import {
  applyClassDarkTheme,
  detectLocale,
  getFileUniCookieDomain,
  normalizeLocale,
  parseThemePreference,
  readCookieValue,
  resolveThemePreference,
  writeCookieValue,
  type SupportedLocale,
  type ThemePreference,
} from './core';

export { parseThemePreference, resolveThemePreference, type ThemePreference };

export type LangPreference = SupportedLocale;
export type PreferenceControlLabels = {
  selectLanguage: string;
  toggleTheme: string;
};

const COOKIE_MAX_AGE_SECONDS = 60 * 60 * 24 * 365;

const PREFERENCE_CONTROL_LABELS: Record<LangPreference, PreferenceControlLabels> = {
  en: { selectLanguage: 'Select language', toggleTheme: 'Toggle theme' },
  'zh-CN': { selectLanguage: '选择语言', toggleTheme: '切换主题' },
  'zh-Hant': { selectLanguage: '選擇語言', toggleTheme: '切換主題' },
  es: { selectLanguage: 'Seleccionar idioma', toggleTheme: 'Cambiar tema' },
  de: { selectLanguage: 'Sprache wählen', toggleTheme: 'Design wechseln' },
  fr: { selectLanguage: 'Choisir la langue', toggleTheme: 'Changer le thème' },
  ru: { selectLanguage: 'Выбрать язык', toggleTheme: 'Переключить тему' },
  ja: { selectLanguage: '言語を選択', toggleTheme: 'テーマを切り替え' },
};

export function getCookieDomain(hostname: string): string | undefined {
  return getFileUniCookieDomain(hostname);
}

export function getPreferenceControlLabels(lang: LangPreference): PreferenceControlLabels {
  return PREFERENCE_CONTROL_LABELS[lang];
}


export function readPreferenceCookie(name: string): string | null {
  if (typeof document === 'undefined') {
    return null;
  }
  return readCookieValue(document.cookie, name);
}


export function writePreferenceCookie(name: string, value: string): void {
  if (typeof document === 'undefined') {
    return;
  }
  writeCookieValue(document, window.location, name, value, COOKIE_MAX_AGE_SECONDS);
}


export function parseLangPreference(value: string | null | undefined): LangPreference | null {
  return normalizeLocale(value);
}


export function detectNavigatorLangPreference(navigatorLanguage: string | null | undefined): LangPreference {
  return detectLocale(navigatorLanguage);
}


export function applyThemePreference(theme: ThemePreference): void {
  if (typeof document === 'undefined') {
    return;
  }

  applyClassDarkTheme(document, theme);
}
