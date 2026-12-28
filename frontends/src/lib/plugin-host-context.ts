import { resolveLocalePreference, type SupportedLocale } from '@/i18n/core';
import { useLanguageStore } from '@/stores/language';
import { resolveTheme, useThemeStore, type ResolvedTheme } from '@/stores/theme';

export const PLUGIN_HOST_CONTEXT_MESSAGE_TYPE = 'fileuni:host-context';
export const PLUGIN_HOST_CONTEXT_REQUEST_TYPE = 'fileuni:host-context-request';
export const PLUGIN_HOST_THEME_QUERY_PARAM = 'fileuni_theme';
export const PLUGIN_HOST_LOCALE_QUERY_PARAM = 'fileuni_locale';

export interface PluginHostContext {
  theme: ResolvedTheme;
  locale: SupportedLocale;
}

export interface PluginHostContextMessage extends PluginHostContext {
  type: typeof PLUGIN_HOST_CONTEXT_MESSAGE_TYPE;
}

export function resolvePluginHostLocale(): SupportedLocale {
  const { language } = useLanguageStore.getState();
  return resolveLocalePreference(language, navigator.language, navigator.languages);
}

export function currentPluginHostContext(): PluginHostContext {
  return {
    theme: resolveTheme(useThemeStore.getState().theme),
    locale: resolvePluginHostLocale(),
  };
}

export function applyPluginHostContextQuery(query: URLSearchParams, context: PluginHostContext): void {
  query.set(PLUGIN_HOST_THEME_QUERY_PARAM, context.theme);
  query.set(PLUGIN_HOST_LOCALE_QUERY_PARAM, context.locale);
}

export function isPluginHostContextRequest(data: unknown): boolean {
  if (typeof data !== 'object' || data === null) {
    return false;
  }
  return (data as { type?: unknown }).type === PLUGIN_HOST_CONTEXT_REQUEST_TYPE;
}

export function postPluginHostContext(target: Window, context: PluginHostContext): void {
  const message: PluginHostContextMessage = {
    type: PLUGIN_HOST_CONTEXT_MESSAGE_TYPE,
    theme: context.theme,
    locale: context.locale,
  };
  target.postMessage(message, window.location.origin);
}
