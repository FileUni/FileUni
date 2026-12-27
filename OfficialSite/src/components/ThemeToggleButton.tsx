import React, { useEffect, useMemo, useState } from 'react';
import { Moon, Sun } from 'lucide-react';

import {
  createReactBinaryThemeToggleComponent,
  type ReactBinaryThemeToggleProps,
} from '@fileuni/ts-shared/theme-toggle';
import { getNextBinaryTheme } from '../i18n/core';
import {
  applyThemePreference,
  getPreferenceControlLabels,
  type LangPreference,
  parseLangPreference,
  parseThemePreference,
  readPreferenceCookie,
  resolveThemePreference,
  writePreferenceCookie,
  type ThemePreference,
} from '../i18n/preferences';

export default function ThemeToggleButton() {
  const [hydrated, setHydrated] = useState(false);
  const [theme, setTheme] = useState<ThemePreference>('auto');
  const [lang, setLang] = useState<LangPreference>('en');

  useEffect(() => {
    setHydrated(true);
    setLang(parseLangPreference(document.documentElement.lang) || 'en');
    const initialTheme = parseThemePreference(readPreferenceCookie('theme')) || 'auto';
    setTheme(initialTheme);
    applyThemePreference(initialTheme);

    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    const handleChange = () => {
      const cookieTheme = parseThemePreference(readPreferenceCookie('theme')) || 'auto';
      if (cookieTheme === 'auto') {
        applyThemePreference('auto');
      }
    };

    mediaQuery.addEventListener('change', handleChange);
    return () => mediaQuery.removeEventListener('change', handleChange);
  }, []);

  useEffect(() => {
    const root = document.documentElement;
    const observer = new MutationObserver(() => {
      setLang(parseLangPreference(root.lang) || 'en');
    });

    observer.observe(root, { attributes: true, attributeFilter: ['lang'] });
    return () => observer.disconnect();
  }, []);

  const resolvedTheme = useMemo(() => {
    if (!hydrated) return 'light' as const;
    return resolveThemePreference(theme);
  }, [hydrated, theme]);

  const isDark = resolvedTheme === 'dark';
  const labels = getPreferenceControlLabels(lang);

  const SharedThemeToggleButton = useMemo(
    () => createReactBinaryThemeToggleComponent({
      createElement: React.createElement as (...args: unknown[]) => unknown,
      darkIconComponent: Sun,
      lightIconComponent: Moon,
    }) as (props: ReactBinaryThemeToggleProps) => React.JSX.Element,
    [],
  );

  return (
    <SharedThemeToggleButton
      isDark={isDark}
      onToggle={() => {
        const nextTheme = getNextBinaryTheme(isDark ? 'dark' : 'light');
        setTheme(nextTheme);
        writePreferenceCookie('theme', nextTheme);
        applyThemePreference(nextTheme);
      }}
      buttonLabel={labels.toggleTheme}
    />
  );
}
