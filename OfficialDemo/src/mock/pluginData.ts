export interface DemoPluginMarketItem {
  id: string;
  name: string;
  summary: string;
  author: string;
  latestVersion: string | null;
  runtimes: string[];
  downloadUrl: string | null;
}

export interface DemoPluginRegistryItem {
  id: string;
  display_name: string;
  runtime_kind: string;
  source_kind: string;
  current_version: string | null;
  install_status: string;
  enabled: boolean;
}

export interface DemoPluginRuntimeHandle {
  plugin_id: string;
  runtime_kind: string;
  status: string;
  detail: string;
}

export interface DemoPluginConfigRecord {
  plugin_id: string;
  config_dir: string;
  config_file: string;
  content: string;
}

export interface DemoPluginPermissionGrant {
  permission_key: string;
  granted: boolean;
}

export interface DemoPluginTaskRecord {
  plugin_id: string;
  task_key: string;
  mode: string;
  status: string;
  cron?: string | null;
  last_error?: string | null;
}

export interface DemoPluginNavItem {
  plugin_id: string;
  item_key: string;
  label: string;
  route: string;
  icon: string;
  visibility: string;
  group_key?: string | null;
  position?: string | null;
  required_permission?: string | null;
  sort_order: number;
}

export interface DemoPluginState {
  market: DemoPluginMarketItem[];
  registry: DemoPluginRegistryItem[];
  runtimes: DemoPluginRuntimeHandle[];
  configs: Record<string, DemoPluginConfigRecord>;
  permissions: Record<string, DemoPluginPermissionGrant[]>;
  tasks: Record<string, DemoPluginTaskRecord[]>;
  navItems: Record<string, DemoPluginNavItem[]>;
  versionHistory: Record<string, string[]>;
  installCounter: number;
  auditLogCount: number;
}

export interface DemoPluginRuntimeStatusSnapshot {
  enabled: boolean;
  initialized: boolean;
  allow_sideload: boolean;
  enable_process_runtime: boolean;
  enable_wasm_runtime: boolean;
  enable_docker_runtime: boolean;
  docker_engine_command: string;
  host_api_base_url: string;
  temp_dir: string;
  market_request_timeout_sec: number;
  layout: {
    packages_dir: string;
    config_dir: string;
  };
}

const DEFAULT_MARKET_ITEMS: DemoPluginMarketItem[] = [
  {
    id: 'com.fileuni.hello-dashboard',
    name: 'Hello Dashboard',
    summary: 'Tiny plugin shell used to demonstrate plugin UI embedding inside the admin and user console.',
    author: 'FileUni',
    latestVersion: '0.1.0-demo',
    runtimes: ['wasm'],
    downloadUrl: 'https://plugins.fileuni.demo/com.fileuni.hello-dashboard-0.1.0-demo.zip.fupkg',
  },
];

const cloneMarketItems = () => DEFAULT_MARKET_ITEMS.map((item) => ({ ...item, runtimes: [...item.runtimes] }));

const titleize = (value: string) => {
  return value
    .split(/[^a-zA-Z0-9]+/)
    .filter(Boolean)
    .map((segment) => segment.charAt(0).toUpperCase() + segment.slice(1))
    .join(' ');
};

const createRegistryItem = (
  id: string,
  displayName: string,
  runtimeKind: string,
  sourceKind: string,
  version: string,
): DemoPluginRegistryItem => ({
  id,
  display_name: displayName,
  runtime_kind: runtimeKind,
  source_kind: sourceKind,
  current_version: version,
  install_status: 'installed',
  enabled: true,
});

const defaultConfigs = (): Record<string, DemoPluginConfigRecord> => ({
  'com.fileuni.hello-dashboard': {
    plugin_id: 'com.fileuni.hello-dashboard',
    config_dir: '/demo-runtime/plugins/com.fileuni.hello-dashboard',
    config_file: '/demo-runtime/plugins/com.fileuni.hello-dashboard/config.toml',
    content: `[hello_dashboard]\naccent = "lake"\nwelcome_message = "Official demo plugin shell"\n`,
  },
});

const defaultPermissions = (): Record<string, DemoPluginPermissionGrant[]> => ({
  'com.fileuni.hello-dashboard': [
    { permission_key: 'dashboard.widgets.read', granted: true },
  ],
});

const defaultTasks = (): Record<string, DemoPluginTaskRecord[]> => ({
  'com.fileuni.hello-dashboard': [],
});

const defaultNavItems = (): Record<string, DemoPluginNavItem[]> => ({
  'com.fileuni.hello-dashboard': [
    {
      plugin_id: 'com.fileuni.hello-dashboard',
      item_key: 'overview',
      label: 'Hello Dashboard',
      route: '/overview',
      icon: 'sparkles',
      visibility: 'authenticated',
      group_key: 'workspace',
      position: 'sidebar',
      required_permission: null,
      sort_order: 30,
    },
  ],
});

const defaultVersionHistory = (): Record<string, string[]> => ({
  'com.fileuni.hello-dashboard': ['0.1.0-demo'],
});

export const createDefaultPluginState = (): DemoPluginState => ({
  market: cloneMarketItems(),
  registry: [
    createRegistryItem('com.fileuni.hello-dashboard', 'Hello Dashboard', 'wasm', 'market', '0.1.0-demo'),
  ],
  runtimes: [
    {
      plugin_id: 'com.fileuni.hello-dashboard',
      runtime_kind: 'wasm',
      status: 'running',
      detail: 'Embedded demo iframe route',
    },
  ],
  configs: defaultConfigs(),
  permissions: defaultPermissions(),
  tasks: defaultTasks(),
  navItems: defaultNavItems(),
  versionHistory: defaultVersionHistory(),
  installCounter: 1,
  auditLogCount: 14,
});

export const buildPluginSystemStatus = (state: DemoPluginState) => ({
  runtime: {
    enabled: true,
    initialized: true,
    allow_sideload: true,
    enable_process_runtime: true,
    enable_wasm_runtime: true,
    enable_docker_runtime: false,
    docker_engine_command: 'docker',
    host_api_base_url: '/api/v1/plugin-host',
    temp_dir: '/demo-runtime/plugins/tmp',
    market_request_timeout_sec: 20,
    layout: {
      packages_dir: '/demo-runtime/plugins/packages',
      config_dir: '/demo-runtime/plugins/config',
    },
  } satisfies DemoPluginRuntimeStatusSnapshot,
  stats: {
    plugin_count: state.registry.length,
    version_count: Object.values(state.versionHistory).reduce((sum, items) => sum + items.length, 0),
    audit_log_count: state.auditLogCount,
  },
});

export const findPluginRegistryItem = (state: DemoPluginState, pluginId: string) => {
  return state.registry.find((item) => item.id === pluginId) ?? null;
};

export const findPluginRuntime = (state: DemoPluginState, pluginId: string) => {
  return state.runtimes.find((item) => item.plugin_id === pluginId) ?? null;
};

export const ensurePluginConfig = (state: DemoPluginState, pluginId: string) => {
  const existing = state.configs[pluginId];
  if (existing) return existing;
  const displayName = findPluginRegistryItem(state, pluginId)?.display_name ?? titleize(pluginId);
  const created: DemoPluginConfigRecord = {
    plugin_id: pluginId,
    config_dir: `/demo-runtime/plugins/${pluginId}`,
    config_file: `/demo-runtime/plugins/${pluginId}/config.toml`,
    content: `[plugin]\nname = "${displayName}"\nmode = "officialdemo"\n`,
  };
  state.configs[pluginId] = created;
  return created;
};

export const upsertPluginConfig = (
  state: DemoPluginState,
  pluginId: string,
  content: string,
) => {
  const config = ensurePluginConfig(state, pluginId);
  config.content = content;
  state.auditLogCount += 1;
  return config;
};

export const listPluginNavItems = (state: DemoPluginState, pluginId?: string | null) => {
  const installedIds = new Set(state.registry.map((item) => item.id));
  const entries = Object.entries(state.navItems)
    .filter(([id]) => installedIds.has(id))
    .filter(([id]) => !pluginId || id === pluginId)
    .flatMap(([, items]) => items.map((item) => ({ ...item })));
  return entries.sort((left, right) => left.sort_order - right.sort_order || left.label.localeCompare(right.label));
};

const slugifyPluginId = (value: string) => {
  const normalized = value.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
  return normalized || `plugin-${Date.now()}`;
};

const createSideloadedPlugin = (
  state: DemoPluginState,
  pluginId: string,
  displayName: string,
  sourceKind: string,
) => {
  const created = createRegistryItem(pluginId, displayName, 'process', sourceKind, '0.1.0-demo');
  state.registry.unshift(created);
  state.versionHistory[pluginId] = [created.current_version ?? '0.1.0-demo'];
  state.permissions[pluginId] = [
    { permission_key: 'plugin.runtime.read', granted: true },
    { permission_key: 'plugin.runtime.write', granted: false },
  ];
  state.tasks[pluginId] = [];
  ensurePluginConfig(state, pluginId);
  state.auditLogCount += 1;
  return created;
};

export const installMarketPlugin = (state: DemoPluginState, downloadUrl: string) => {
  const parsed = new URL(downloadUrl, 'https://plugins.fileuni.demo');
  const lastSegment = parsed.pathname.split('/').filter(Boolean).pop() ?? `market-${state.installCounter}`;
  const slug = slugifyPluginId(lastSegment.replace(/\.zip(?:\.fupkg)?$/i, ''));
  const pluginId = slug.includes('.') ? slug : `demo.market.${slug}`;
  const existing = findPluginRegistryItem(state, pluginId);
  if (existing) return existing;
  state.installCounter += 1;
  return createSideloadedPlugin(state, pluginId, titleize(slug), 'market_url');
};

export const installUploadedPlugin = (state: DemoPluginState) => {
  const pluginId = `demo.uploaded.plugin-${String(state.installCounter).padStart(2, '0')}`;
  state.installCounter += 1;
  return createSideloadedPlugin(
    state,
    pluginId,
    `Uploaded Plugin ${String(state.installCounter - 1).padStart(2, '0')}`,
    'upload',
  );
};

export const startPluginRuntime = (state: DemoPluginState, pluginId: string) => {
  const plugin = findPluginRegistryItem(state, pluginId);
  if (!plugin) return null;
  const existing = findPluginRuntime(state, pluginId);
  if (existing) return existing;
  const handle: DemoPluginRuntimeHandle = {
    plugin_id: pluginId,
    runtime_kind: plugin.runtime_kind,
    status: 'running',
    detail: 'Started inside the OfficialDemo mock runtime',
  };
  state.runtimes.push(handle);
  state.auditLogCount += 1;
  return handle;
};

export const stopPluginRuntime = (state: DemoPluginState, pluginId: string) => {
  const existing = findPluginRuntime(state, pluginId);
  if (!existing) return null;
  state.runtimes = state.runtimes.filter((item) => item.plugin_id !== pluginId);
  state.auditLogCount += 1;
  return {
    ...existing,
    status: 'stopped',
    detail: 'Stopped inside the OfficialDemo mock runtime',
  };
};

export const uninstallPlugin = (state: DemoPluginState, pluginId: string) => {
  const existing = findPluginRegistryItem(state, pluginId);
  if (!existing) return false;
  state.registry = state.registry.filter((item) => item.id !== pluginId);
  state.runtimes = state.runtimes.filter((item) => item.plugin_id !== pluginId);
  delete state.configs[pluginId];
  delete state.permissions[pluginId];
  delete state.tasks[pluginId];
  delete state.navItems[pluginId];
  delete state.versionHistory[pluginId];
  state.auditLogCount += 1;
  return true;
};
