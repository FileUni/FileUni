export type PluginRuntimeKind = 'wasm-component' | 'wasm-module' | 'process' | 'docker';

export interface PluginCatalogItem {
  id: string;
  name: string;
  summary: string;
  author: string;
  latestVersion: string | null;
  runtimes: PluginRuntimeKind[];
  tags: string[];
  updatedAt: string | null;
  iconUrl: string | null;
  detailUrl: string;
  versionsUrl: string;
  downloadUrl: string | null;
}

export interface PluginCatalog {
  schemaVersion: number;
  generatedAt: string;
  jsonUrl: string;
  source: string;
  plugins: PluginCatalogItem[];
}

export interface PluginVersionSummary {
  version: string;
  releasedAt: string | null;
  downloadUrl: string | null;
  checksumSha256: string | null;
  compatibleFileUni: string | null;
  runtimes: PluginRuntimeKind[];
  notes: string | null;
}

export interface PluginVersionsResponse {
  schemaVersion: number;
  generatedAt: string;
  pluginId: string;
  versionsUrl: string;
  versions: PluginVersionSummary[];
}

export interface PluginDetail extends PluginCatalogItem {
  description: string;
  permissions: string[];
  screenshots: string[];
  websiteUrl: string | null;
  repositoryUrl: string | null;
}

export interface PluginDetailResponse {
  schemaVersion: number;
  generatedAt: string;
  detailUrl: string;
  plugin: PluginDetail;
}

export const OFFICIAL_PLUGIN_PACKAGE_SUFFIX = '.zip.fupkg';

import catalogData from '../../public/plugins.json';

export function getStaticPluginCatalog(): PluginCatalog {
  return catalogData as PluginCatalog;
}

export function getStaticPluginDetail(pluginId: string): PluginDetailResponse | null {
  const catalog = getStaticPluginCatalog();
  const item = catalog.plugins.find((plugin) => plugin.id === pluginId);
  if (!item) {
    return null;
  }
  return {
    schemaVersion: catalog.schemaVersion,
    generatedAt: catalog.generatedAt,
    detailUrl: item.detailUrl,
    plugin: { ...item, description: item.summary, permissions: [], screenshots: [], websiteUrl: null, repositoryUrl: null },
  };
}

export function getStaticPluginVersions(pluginId: string): PluginVersionsResponse {
  const catalog = getStaticPluginCatalog();
  const item = catalog.plugins.find((plugin) => plugin.id === pluginId);
  return {
    schemaVersion: catalog.schemaVersion,
    generatedAt: catalog.generatedAt,
    pluginId,
    versionsUrl: item?.versionsUrl ?? 'https://fileuni.com/plugins.json',
    versions: item?.latestVersion
      ? [
          {
            version: item.latestVersion,
            releasedAt: item.updatedAt,
            downloadUrl: item.downloadUrl,
            checksumSha256: null,
            compatibleFileUni: null,
            runtimes: item.runtimes,
            notes: null,
          },
        ]
      : [],
  };
}
