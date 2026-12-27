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

type RuntimeEnv = Record<string, string | undefined>;

const PLUGIN_MARKET_SCHEMA_VERSION = 1;

function trimTrailingSlash(value: string): string {
  return value.replace(/\/+$/, '');
}

export function resolvePluginMarketUpstreamBaseUrl(env: RuntimeEnv): string | null {
  const raw = env['PLUGIN_MARKET_UPSTREAM_BASE_URL']?.trim();
  if (!raw) {
    return null;
  }
  return trimTrailingSlash(raw);
}

export function buildEmptyPluginCatalog(jsonUrl: string): PluginCatalog {
  return {
    schemaVersion: PLUGIN_MARKET_SCHEMA_VERSION,
    generatedAt: new Date().toISOString(),
    jsonUrl,
    source: 'local-empty',
    plugins: [],
  };
}

export function buildEmptyPluginVersions(pluginId: string, versionsUrl: string): PluginVersionsResponse {
  return {
    schemaVersion: PLUGIN_MARKET_SCHEMA_VERSION,
    generatedAt: new Date().toISOString(),
    pluginId,
    versionsUrl,
    versions: [],
  };
}

async function fetchJson<T>(url: string): Promise<T> {
  const response = await fetch(url, {
    headers: {
      accept: 'application/json',
    },
  });
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }
  return (await response.json()) as T;
}

export async function fetchPluginCatalogFromUpstream(baseUrl: string): Promise<PluginCatalog> {
  return await fetchJson<PluginCatalog>(baseUrl);
}

export async function fetchPluginDetailFromUpstream(
  baseUrl: string,
  pluginId: string,
): Promise<PluginDetailResponse> {
  return await fetchJson<PluginDetailResponse>(
    `${trimTrailingSlash(baseUrl)}/${encodeURIComponent(pluginId)}`,
  );
}

export async function fetchPluginVersionsFromUpstream(
  baseUrl: string,
  pluginId: string,
): Promise<PluginVersionsResponse> {
  return await fetchJson<PluginVersionsResponse>(
    `${trimTrailingSlash(baseUrl)}/${encodeURIComponent(pluginId)}/versions`,
  );
}

export async function getPublicPluginCatalog(catalogUrl: string): Promise<PluginCatalog> {
  return await fetchJson<PluginCatalog>(catalogUrl);
}

export async function getPublicPluginDetail(detailUrl: string): Promise<PluginDetailResponse | null> {
  try {
    return await fetchJson<PluginDetailResponse>(detailUrl);
  } catch {
    return null;
  }
}

export async function getPublicPluginVersions(
  versionsUrl: string,
): Promise<PluginVersionsResponse> {
  try {
    return await fetchJson<PluginVersionsResponse>(versionsUrl);
  } catch {
    return buildEmptyPluginVersions('', versionsUrl);
  }
}
