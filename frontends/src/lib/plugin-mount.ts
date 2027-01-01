import type { SupportedLocale } from '@/i18n/core';
import type { ResolvedTheme } from '@/stores/theme';
import { backendUrl } from '@/lib/backendConfig.ts';

export interface PluginUiManifestInfo {
  plugin_id: string;
  mount_entry: string | null;
  official: boolean;
  mount_allowed: boolean;
  sandboxed: boolean | null;
  mount_path: string | null;
}

export interface PluginMountContext {
  theme: ResolvedTheme;
  locale: SupportedLocale;
  apiBase: string;
  pluginId: string;
  authToken: string;
}

export interface PluginMountHandle {
  update?: (ctx: PluginMountContext) => void | Promise<void>;
  unmount?: () => void | Promise<void>;
}

export type PluginMountCleanup = () => void | Promise<void>;

export interface PluginMountModule {
  mount: (
    el: HTMLElement,
    ctx: PluginMountContext,
  ) => Promise<PluginMountHandle | PluginMountCleanup | void> | PluginMountHandle | PluginMountCleanup | void;
}

export function shouldMountOfficialPlugin(info: PluginUiManifestInfo | null): boolean {
  return Boolean(
    info?.mount_allowed && info.mount_entry && info.mount_entry.trim().length > 0,
  );
}

export function pluginApiBase(pluginId: string): string {
  return backendUrl(`/api/v1/plugins/${encodeURIComponent(pluginId)}/api`);
}

export function pluginMountEntryUrl(pluginId: string, mountEntry: string): string {
  const entryPath = mountEntry
    .trim()
    .replace(/^\/+/, '')
    .split('/')
    .map((segment) => encodeURIComponent(segment))
    .join('/');
  return backendUrl(`/api/v1/plugins/${encodeURIComponent(pluginId)}/ui/${entryPath}`);
}

export function buildPluginMountContext(input: {
  theme: ResolvedTheme;
  locale: SupportedLocale;
  pluginId: string;
  authToken: string;
}): PluginMountContext {
  return {
    theme: input.theme,
    locale: input.locale,
    apiBase: pluginApiBase(input.pluginId),
    pluginId: input.pluginId,
    authToken: input.authToken,
  };
}

function isPluginMountModule(value: unknown): value is PluginMountModule {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  return typeof (value as { mount?: unknown }).mount === 'function';
}

export async function loadPluginMountModule(
  pluginId: string,
  mountEntry: string,
): Promise<PluginMountModule> {
  const url = pluginMountEntryUrl(pluginId, mountEntry);
  const loaded: unknown = await import(/* @vite-ignore */ url);
  if (!isPluginMountModule(loaded)) {
    throw new Error(`Plugin ${pluginId} mount entry does not export a mount function`);
  }
  return loaded;
}

export function normalizePluginMountHandle(
  result: PluginMountHandle | PluginMountCleanup | void,
): PluginMountHandle {
  if (typeof result === 'function') {
    return { unmount: result };
  }
  return result ?? {};
}
