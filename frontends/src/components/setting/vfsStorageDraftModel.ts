import type { TFunction } from 'i18next';
import { deepClone, ensureRecord, isRecord } from '@/lib/configObject';
import {
  type ArchiveSectionDraft,
  type CacheSectionDraft,
  type ConnectorDraft,
  type PolicyDraft,
  type ConfigAdapter,
  type VfsDriver,
  driverUsesSlashRoot,
  normalizeOptionsForDriver,
  storageDriverOptions,
} from './vfsStorageDraftShared';

type Translate = TFunction;

export interface VfsDraftCollections {
  connectors: ConnectorDraft[];
  policies: PolicyDraft[];
  localMountWhitelist: string;
  userLocalMountBases: string;
}

export interface ParsedVfsStorageDraft extends VfsDraftCollections {
  cacheSection: CacheSectionDraft;
  archiveSection: ArchiveSectionDraft;
  error: string | null;
}

type ApplyVfsDraftParams = VfsDraftCollections & {
  content: string;
  configAdapter: ConfigAdapter;
  cacheSection: CacheSectionDraft;
  archiveSection: ArchiveSectionDraft;
};

export type ApplyVfsDraftResult =
  | { ok: true; content: string }
  | { ok: false; reason: 'parse_root' | 'parse_failed'; message: string };

const makeId = (() => {
  let seed = 0;
  return (prefix: string): string => {
    seed += 1;
    return `${prefix}-${Date.now()}-${seed}`;
  };
})();

const kvFromOptions = (raw: unknown): Array<{ key: string; value: string }> => {
  if (!isRecord(raw)) {
    return [];
  }
  return Object.entries(raw)
    .filter((entry): entry is [string, string] => typeof entry[1] === 'string')
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, value]) => ({ key, value }));
};

const kvToOptions = (pairs: Array<{ key: string; value: string }>): Record<string, string> => {
  const out: Record<string, string> = {};
  for (const pair of pairs) {
    const key = pair.key.trim();
    if (!key) continue;
    out[key] = pair.value;
  }
  return out;
};

export const defaultCacheSection: CacheSectionDraft = {
  readEnable: false,
  readBackend: 'memory',
  readLocalDir: '{RUNTIMEDIR}/cache/vfs-read',
  readCapacityBytes: '134217728',
  readMaxFileSizeBytes: '2097152',
  readTtlSecs: '1800',
  writeEnable: false,
  writeBackend: 'local_dir',
  writeLocalDir: '{RUNTIMEDIR}/cache/vfs-write',
  writeCapacityBytes: '100663296',
  writeMaxFileSizeBytes: '262144',
  writeFlushConcurrency: '2',
  writeFlushIntervalMs: '30',
  writeFlushDeadlineSecs: '360',
};

export const defaultArchiveSection: ArchiveSectionDraft = {
  enable: false,
  exe7zipPath: '7z',
  defaultCompressionFormat: 'zip',
  maxConcurrency: '2',
  maxCpuThreads: '2',
  timeoutSecs: '300',
};

const stringArrayOrEmpty = (value: unknown): string[] => {
  if (!Array.isArray(value)) {
    return [];
  }
  return value.filter((item): item is string => typeof item === 'string');
};

const readCacheSection = (hub: Record<string, unknown>): CacheSectionDraft => {
  const readCache = isRecord(hub["read_cache"]) ? hub["read_cache"] : {};
  const writeCache = isRecord(hub["write_cache"]) ? hub["write_cache"] : {};
  return {
    readEnable: typeof readCache["enable"] === 'boolean' ? readCache["enable"] : defaultCacheSection.readEnable,
    readBackend: readCache["backend"] === 'local_dir' ? 'local_dir' : defaultCacheSection.readBackend,
    readLocalDir: typeof readCache["local_dir"] === 'string' ? readCache["local_dir"] : defaultCacheSection.readLocalDir,
    readCapacityBytes: String(readCache["capacity_bytes"] ?? defaultCacheSection.readCapacityBytes),
    readMaxFileSizeBytes: String(readCache["max_file_size_bytes"] ?? defaultCacheSection.readMaxFileSizeBytes),
    readTtlSecs: String(readCache["ttl_secs"] ?? defaultCacheSection.readTtlSecs),
    writeEnable: typeof writeCache["enable"] === 'boolean' ? writeCache["enable"] : defaultCacheSection.writeEnable,
    writeBackend: writeCache["backend"] === 'memory' ? 'memory' : defaultCacheSection.writeBackend,
    writeLocalDir: typeof writeCache["local_dir"] === 'string' ? writeCache["local_dir"] : defaultCacheSection.writeLocalDir,
    writeCapacityBytes: String(writeCache["capacity_bytes"] ?? defaultCacheSection.writeCapacityBytes),
    writeMaxFileSizeBytes: String(writeCache["max_file_size_bytes"] ?? defaultCacheSection.writeMaxFileSizeBytes),
    writeFlushConcurrency: String(writeCache["flush_concurrency"] ?? defaultCacheSection.writeFlushConcurrency),
    writeFlushIntervalMs: String(writeCache["flush_interval_ms"] ?? defaultCacheSection.writeFlushIntervalMs),
    writeFlushDeadlineSecs: String(writeCache["flush_deadline_secs"] ?? defaultCacheSection.writeFlushDeadlineSecs),
  };
};

const readArchiveSection = (hub: Record<string, unknown>): ArchiveSectionDraft => {
  const fileCompress = isRecord(hub["file_compress"]) ? hub["file_compress"] : {};
  return {
    enable: typeof fileCompress["enable"] === 'boolean' ? fileCompress["enable"] : defaultArchiveSection.enable,
    exe7zipPath: typeof fileCompress["exe_7zip_path"] === 'string' ? fileCompress["exe_7zip_path"] : defaultArchiveSection.exe7zipPath,
    defaultCompressionFormat: typeof fileCompress["default_compression_format"] === 'string' ? fileCompress["default_compression_format"] : defaultArchiveSection.defaultCompressionFormat,
    maxConcurrency: String(fileCompress["process_manager_max_concurrency"] ?? defaultArchiveSection.maxConcurrency),
    maxCpuThreads: String(fileCompress["max_cpu_threads"] ?? defaultArchiveSection.maxCpuThreads),
    timeoutSecs: String(fileCompress["timeout_secs"] ?? defaultArchiveSection.timeoutSecs),
  };
};

export const isVfsDriver = (value: string): value is VfsDriver => {
  return storageDriverOptions.includes(value as VfsDriver);
};

export const canPickRootForDriver = (driver: VfsDriver, hasPicker: boolean): boolean => {
  if (!hasPicker) {
    return false;
  }
  return driver === 'fs' || driver === 'android_saf' || driver === 'ios_scoped_fs';
};

export const buildLocalDefaults = (): VfsDraftCollections => {
  return {
    connectors: [
      {
        id: makeId('connector'),
        name: 'local-fs',
        driver: 'fs',
        root: '{RUNTIMEDIR}/vfs',
        enable: true,
        enable_recycle_bin: true,
        options: [],
      },
    ],
    policies: [
      {
        id: makeId('policy'),
        role_id: '100',
        backend_names: 'local-fs',
        max_mounts: '8',
        default_quota_bytes: '0',
      },
      {
        id: makeId('policy'),
        role_id: '0',
        backend_names: 'local-fs',
        max_mounts: '8',
        default_quota_bytes: '0',
      },
    ],
    localMountWhitelist: '{RUNTIMEDIR}',
    userLocalMountBases: '{RUNTIMEDIR}/user-mounts',
  };
};

export const buildDefaultVfsStorageState = (): ParsedVfsStorageDraft => ({
  ...buildLocalDefaults(),
  cacheSection: { ...defaultCacheSection },
  archiveSection: { ...defaultArchiveSection },
  error: null,
});

export const createConnectorDraft = (name: string): ConnectorDraft => ({
  id: makeId('connector'),
  name,
  driver: 'fs',
  root: '{RUNTIMEDIR}/vfs',
  enable: true,
  enable_recycle_bin: true,
  options: [],
});

export const createPolicyDraft = (backendName: string): PolicyDraft => ({
  id: makeId('policy'),
  role_id: '0',
  backend_names: backendName,
  max_mounts: '8',
  default_quota_bytes: '0',
});

export const splitBackendNames = (value: string): string[] => {
  return value.split(/[\n,]/).map((item) => item.trim()).filter((item) => item.length > 0);
};

export const splitPathList = (value: string): string[] => {
  return value.split(/\n/).map((item) => item.trim()).filter((item) => item.length > 0);
};

export const parseVfsStorageDraftFromContent = (
  content: string,
  configAdapter: ConfigAdapter,
): ParsedVfsStorageDraft => {
  try {
    const parsed = configAdapter.parse(content);
    if (!isRecord(parsed)) {
      return { ...buildDefaultVfsStorageState(), error: 'Config root must be an object' };
    }

    const vfsHub = isRecord(parsed["vfs_storage_hub"]) ? parsed["vfs_storage_hub"] : {};
    const connectorsRaw = vfsHub["storage_backends"];
    const policiesRaw = vfsHub["group_storage_backends"];
    const defaults = buildLocalDefaults();

    const connectors: ConnectorDraft[] = Array.isArray(connectorsRaw)
      ? connectorsRaw
        .filter(isRecord)
        .map((connector) => {
          const driver = typeof connector["driver"] === 'string' && isVfsDriver(connector["driver"])
            ? connector["driver"]
            : 'fs';
          const rawRoot = typeof connector["root"] === 'string' ? connector["root"] : '';
          return {
            id: makeId('connector'),
            name: typeof connector["name"] === 'string' ? connector["name"] : '',
            driver,
            root: driverUsesSlashRoot(driver) && rawRoot.trim().length === 0 ? '/' : rawRoot,
            enable: typeof connector["enable"] === 'boolean' ? connector["enable"] : true,
            enable_recycle_bin: typeof connector["enable_recycle_bin"] === 'boolean' ? connector["enable_recycle_bin"] : true,
            options: normalizeOptionsForDriver(driver, kvFromOptions(connector["options"])),
          };
        })
      : [];

    const policies: PolicyDraft[] = Array.isArray(policiesRaw)
      ? policiesRaw
        .filter(isRecord)
        .map((policy) => ({
          id: makeId('policy'),
          role_id: typeof policy["role_id"] === 'string' ? policy["role_id"] : String(policy["role_id"] ?? ''),
          backend_names: Array.isArray(policy["backend_names"])
            ? policy["backend_names"].filter((item): item is string => typeof item === 'string').join(', ')
            : '',
          max_mounts: typeof policy["max_mounts"] === 'number' ? String(policy["max_mounts"]) : '',
          default_quota_bytes: typeof policy["default_quota_bytes"] === 'number' ? String(policy["default_quota_bytes"]) : '',
        }))
      : [];

    const effectiveConnectors = connectors.length > 0 ? connectors : defaults.connectors;
    const localMountWhitelist = stringArrayOrEmpty(vfsHub["local_mount_whitelist"]).join('\n');
    const userLocalMountBases = stringArrayOrEmpty(vfsHub["user_local_mount_bases"]).join('\n');

    return {
      connectors: effectiveConnectors,
      policies,
      localMountWhitelist,
      userLocalMountBases,
      cacheSection: readCacheSection(vfsHub),
      archiveSection: readArchiveSection(vfsHub),
      error: null,
    };
  } catch (error) {
    return {
      ...buildDefaultVfsStorageState(),
      error: error instanceof Error ? error.message : String(error),
    };
  }
};

export const validateVfsDraft = (
  t: Translate,
  draft: VfsDraftCollections,
): string[] => {
  const { connectors, policies, localMountWhitelist, userLocalMountBases } = draft;
  const errors: string[] = [];

  if (connectors.length === 0) {
    errors.push(t('admin.config.storage.validation.errors.atLeastOneConnector'));
  }

  const connectorNames = connectors.map((connector) => connector.name.trim()).filter((value) => value.length > 0);
  const connectorNameSet = new Set(connectorNames);
  if (connectorNames.length !== connectorNameSet.size) {
    errors.push(t('admin.config.storage.validation.errors.connectorNamesUnique'));
  }

  connectors.forEach((connector, index) => {
    if (!connector.name.trim()) errors.push(t('admin.config.storage.validation.errors.connectorNameRequired', { index }));
    if (!connector.driver.trim()) errors.push(t('admin.config.storage.validation.errors.connectorDriverRequired', { index }));
    if (!connector.root.trim()) errors.push(t('admin.config.storage.validation.errors.connectorRootRequired', { index }));
  });

  if (splitPathList(localMountWhitelist).length === 0) {
    errors.push(t('admin.config.storage.validation.errors.localWhitelistRequired'));
  }
  if (splitPathList(userLocalMountBases).length === 0) {
    errors.push(t('admin.config.storage.validation.errors.userLocalBasesRequired'));
  }

  policies.forEach((policy, index) => {
    if (!policy.role_id.trim()) errors.push(t('admin.config.storage.validation.errors.policyRoleRequired', { index }));
    for (const backendName of splitBackendNames(policy.backend_names)) {
      if (!connectorNameSet.has(backendName)) {
        errors.push(t('admin.config.storage.validation.errors.policyBackendUnknown', { index, name: backendName }));
      }
    }
    const maxMounts = Number.parseInt(policy.max_mounts.trim(), 10);
    if (!Number.isFinite(maxMounts) || maxMounts < 0) {
      errors.push(t('admin.config.storage.validation.errors.policyMaxMountsInvalid', { index }));
    }
    const quota = Number.parseInt(policy.default_quota_bytes.trim(), 10);
    if (!Number.isFinite(quota) || quota < 0) {
      errors.push(t('admin.config.storage.validation.errors.policyQuotaInvalid', { index }));
    }
  });

  return errors;
};

export const applyVfsDraftToContent = ({
  content,
  configAdapter,
  connectors,
  policies,
  localMountWhitelist,
  userLocalMountBases,
  cacheSection,
  archiveSection,
}: ApplyVfsDraftParams): ApplyVfsDraftResult => {
  try {
    const parsed = configAdapter.parse(content);
    if (!isRecord(parsed)) {
      return { ok: false, reason: 'parse_root', message: 'Config root must be an object' };
    }

    const nextConfig = deepClone(parsed);
    const vfsHub = ensureRecord(nextConfig, 'vfs_storage_hub');
    const originalVfsHub = isRecord(parsed["vfs_storage_hub"]) ? parsed["vfs_storage_hub"] : {};
    const originalConnectors = Array.isArray(originalVfsHub["storage_backends"])
      ? originalVfsHub["storage_backends"].filter(isRecord)
      : [];
    const originalPolicies = Array.isArray(originalVfsHub["group_storage_backends"])
      ? originalVfsHub["group_storage_backends"].filter(isRecord)
      : [];

    delete vfsHub["connectors"];
    delete vfsHub["pools"];
    delete vfsHub["default_pool"];
    delete vfsHub["policies"];
    vfsHub["storage_backends"] = connectors.map((connector) => {
      const connectorName = connector.name.trim();
      const originalConnector = originalConnectors.find(
        (item) => typeof item["name"] === 'string' && item["name"] === connectorName,
      );
      return {
        ...originalConnector,
        name: connectorName,
        driver: connector.driver,
        root: connector.root.trim(),
        enable: connector.enable,
        enable_recycle_bin: connector.enable_recycle_bin,
        options: kvToOptions(connector.options),
      };
    });
    vfsHub["local_mount_whitelist"] = splitPathList(localMountWhitelist);
    vfsHub["user_local_mount_bases"] = splitPathList(userLocalMountBases);
    vfsHub["group_storage_backends"] = policies.map((policy) => {
      const roleId = policy.role_id.trim();
      const originalPolicy = originalPolicies.find(
        (item) => String(item["role_id"] ?? '') === roleId,
      );
      return {
        ...(originalPolicy ?? {}),
        role_id: roleId,
        backend_names: splitBackendNames(policy.backend_names),
        max_mounts: Number.parseInt(policy.max_mounts.trim(), 10),
        default_quota_bytes: Number.parseInt(policy.default_quota_bytes.trim(), 10),
      };
    });

    const readCache = ensureRecord(vfsHub, 'read_cache');
    readCache["enable"] = cacheSection.readEnable;
    readCache["backend"] = cacheSection.readBackend;
    readCache["local_dir"] = cacheSection.readLocalDir;
    readCache["capacity_bytes"] = Number.parseInt(cacheSection.readCapacityBytes, 10) || 134217728;
    readCache["max_file_size_bytes"] = Number.parseInt(cacheSection.readMaxFileSizeBytes, 10) || 2097152;
    readCache["cache_thumbnail_paths"] =
      typeof readCache["cache_thumbnail_paths"] === 'boolean'
        ? readCache["cache_thumbnail_paths"]
        : false;
    readCache["skip_extensions"] = stringArrayOrEmpty(readCache["skip_extensions"]);
    readCache["ttl_secs"] = Number.parseInt(cacheSection.readTtlSecs, 10) || 1800;

    const writeCache = ensureRecord(vfsHub, 'write_cache');
    writeCache["enable"] = cacheSection.writeEnable;
    writeCache["backend"] = cacheSection.writeBackend;
    writeCache["local_dir"] = cacheSection.writeLocalDir;
    writeCache["capacity_bytes"] = Number.parseInt(cacheSection.writeCapacityBytes, 10) || 100663296;
    writeCache["max_file_size_bytes"] = Number.parseInt(cacheSection.writeMaxFileSizeBytes, 10) || 262144;
    writeCache["cache_thumbnail_paths"] =
      typeof writeCache["cache_thumbnail_paths"] === 'boolean'
        ? writeCache["cache_thumbnail_paths"]
        : false;
    writeCache["skip_extensions"] = stringArrayOrEmpty(writeCache["skip_extensions"]);
    writeCache["flush_concurrency"] = Number.parseInt(cacheSection.writeFlushConcurrency, 10) || 2;
    writeCache["flush_interval_ms"] = Number.parseInt(cacheSection.writeFlushIntervalMs, 10) || 30;
    writeCache["flush_deadline_secs"] = Number.parseInt(cacheSection.writeFlushDeadlineSecs, 10) || 360;
    writeCache["abnormal_spill_dir"] =
      typeof writeCache["abnormal_spill_dir"] === 'string'
        ? writeCache["abnormal_spill_dir"]
        : '{RUNTIMEDIR}/cache/vfs-write-abnormal';

    const fileCompress = ensureRecord(vfsHub, 'file_compress');
    fileCompress["enable"] = archiveSection.enable;
    fileCompress["exe_7zip_path"] = archiveSection.exe7zipPath;
    fileCompress["default_compression_format"] = archiveSection.defaultCompressionFormat;
    fileCompress["process_manager_max_concurrency"] = Number.parseInt(archiveSection.maxConcurrency, 10) || 2;
    fileCompress["max_cpu_threads"] = Number.parseInt(archiveSection.maxCpuThreads, 10) || 2;
    fileCompress["timeout_secs"] = Number.parseInt(archiveSection.timeoutSecs, 10) || 300;

    return { ok: true, content: configAdapter.stringify(nextConfig) };
  } catch (error) {
    return {
      ok: false,
      reason: 'parse_failed',
      message: error instanceof Error ? error.message : String(error),
    };
  }
};
