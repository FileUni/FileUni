import React, { useEffect, useState } from 'react';
import { Languages } from 'lucide-react';
import {
  createReactLanguageMenuComponent,
  type ReactLanguageMenuProps,
} from '@fileuni/ts-shared/language-menu';

import {
  getPreferenceControlLabels,
  parseLangPreference,
  parseThemePreference,
  readPreferenceCookie,
  resolveThemePreference,
  writePreferenceCookie,
  type LangPreference,
} from '../i18n/preferences';
import { translatePath } from '../i18n/routing';

interface LanguageMenuButtonProps {
  onLangChange?: (newLang: LangPreference) => void;
}

const SharedReactLanguageMenu = createReactLanguageMenuComponent({
  createElement: React.createElement as (...args: unknown[]) => unknown,
  useEffect: React.useEffect,
  useReducer: React.useReducer,
  useRef: React.useRef,
  iconComponent: Languages,
}) as (props: ReactLanguageMenuProps) => React.JSX.Element;

function observeDocumentAttribute(documentRef: Document, attributeName: string, onChange: () => void): () => void {
  const observer = new MutationObserver(() => {
    onChange();
  });

  observer.observe(documentRef.documentElement, {
    attributes: true,
    attributeFilter: [attributeName],
  });

  return () => observer.disconnect();
}

function observeColorSchemePreference(onChange: () => void): () => void {
  const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
  mediaQuery.addEventListener('change', onChange);
  return () => mediaQuery.removeEventListener('change', onChange);
}

function useDocumentDarkMode(): boolean {
  const [isDark, setIsDark] = useState(false);

  useEffect(() => {
    if (typeof document === 'undefined') {
      return undefined;
    }

    const syncResolvedTheme = () => {
      const theme = parseThemePreference(readPreferenceCookie('theme')) || 'auto';
      setIsDark(resolveThemePreference(theme) === 'dark');
    };

    const root = document.documentElement;
    syncResolvedTheme();

    const handleMediaChange = () => {
      const theme = parseThemePreference(readPreferenceCookie('theme')) || 'auto';
      if (theme === 'auto') {
        syncResolvedTheme();
      }
    };

    const stopClassObserver = observeDocumentAttribute(document, 'class', () => {
      setIsDark(root.classList.contains('dark'));
    });
    const stopColorSchemeObserver = observeColorSchemePreference(handleMediaChange);
    return () => {
      stopClassObserver();
      stopColorSchemeObserver();
    };
  }, []);

  return isDark;
}

export default function LanguageMenuButton({ onLangChange }: LanguageMenuButtonProps) {
  const isDark = useDocumentDarkMode();
  const [lang, setLang] = useState<LangPreference>('en');

  useEffect(() => {
    const htmlLang = parseLangPreference(document.documentElement.lang) || 'en';
    const hash = window.location.hash;
    let initialLang: LangPreference = htmlLang;

    if (hash) {
      const hashLang = parseLangPreference(hash.replace('#', '').split('/')[0]);
      if (hashLang) {
        initialLang = hashLang;
      }
    } else {
      const cookieLang = parseLangPreference(readPreferenceCookie('lang'));
      if (cookieLang) {
        initialLang = cookieLang;
      }
    }

    setLang(initialLang);
  }, []);

  const labels = getPreferenceControlLabels(lang);
  const triggerToneClass = isDark
    ? 'bg-zinc-900/95 border-white/10 hover:bg-zinc-800/95'
    : 'bg-gray-100 border-gray-200 hover:bg-gray-200';
  const menuToneClass = isDark
    ? 'bg-zinc-950 text-zinc-100 border-white/10 shadow-2xl shadow-black/35'
    : 'bg-white border-gray-200 shadow-2xl shadow-gray-900/8';

  const handleLangChange = (nextLang: LangPreference) => {
    setLang(nextLang);
    writePreferenceCookie('lang', nextLang);
    if (onLangChange) {
      onLangChange(nextLang);
      return;
    }
    window.location.href = translatePath(window.location.pathname, nextLang);
  };

  return (
    <SharedReactLanguageMenu
      currentLocale={lang}
      onSelectLocale={handleLangChange}
      isDark={isDark}
      buttonLabel={labels.selectLanguage}
      triggerClassName={triggerToneClass}
      menuClassName={menuToneClass}
    />
  );
}
