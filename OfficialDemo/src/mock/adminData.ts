import { defaultUserFileSettings } from './fixtures';
import type { DemoUser } from './session';

export interface DemoAdminUserRecord {
  id: string;
  username: string;
  full_name: string;
  nickname: string;
  email: string | null;
  phone: string | null;
  other_phones: string[];
  bio: string | null;
  role_id: number;
  status: 'active' | 'inactive' | 'banned';
  is_deleted: boolean;
  created_at: string;
  updated_at: string;
  last_login_at: string | null;
  email_verified: boolean;
  phone_verified: boolean;
  password: string;
}

interface RolePermissionView {
  role_id: number;
  role_key: string;
  name: string;
  description: string | null;
  is_system: boolean;
  default_storage_quota: number;
  permission_keys: string[];
}

interface PermissionCatalogItem {
  perm_key: string;
  module_key: string;
  desc_zh: string;
  desc_en: string;
}

interface BlacklistItem {
  id: number;
  guard_type: string;
  blacklist_type: string;
  value: string;
  reason: string | null;
  expires_at: string | null;
  created_by: string;
  created_at: string;
}

interface ProviderProfileItem {
  key: string;
  display_name: string;
  vendor_type: string;
  supports_ddns: boolean;
  supports_acme_dns01: boolean;
  schema: Record<string, unknown>;
}

interface ProviderAccountItem {
  id: string;
  provider_key: string;
  display_name: string;
  enabled: boolean;
  credential_fields: Record<string, string>;
  created_at: string;
  updated_at: string;
}

interface DdnsEntryItem {
  id: string;
  provider_account_id: string;
  provider_key: string;
  title: string;
  zone_name: string;
  fqdn: string;
  source_type: string;
  target_value: string;
  proxied: boolean;
  ttl_seconds: number;
  enabled: boolean;
  last_status: string;
  last_error: string | null;
  last_run_at: string | null;
  updated_at: string;
}

interface CertificateItem {
  id: string;
  title: string;
  provider_account_id: string;
  provider_key: string;
  domains: string[];
  challenge_type: string;
  enabled: boolean;
  auto_renew: boolean;
  cert_status: string;
  expires_at: string | null;
  last_issue_at: string | null;
  last_error: string | null;
  updated_at: string;
}

interface ZeroSslAccountItem {
  id: string;
  email: string;
  kid: string;
  eab_hmac_key_masked: string;
  created_at: string;
}

interface WebsiteSiteItem {
  id: string;
  name: string;
  enabled: boolean;
  tls_enabled: boolean;
  bindings: Array<{ host: string; port: number; is_default: boolean }>;
  route_mode: 'static' | 'proxy' | 'redirect';
  static_dir: string;
  proxy_upstream: string;
  redirect_url: string;
  homepage_path: string;
  notes: string;
}

const now = () => new Date().toISOString();

export const DEMO_ADMIN_USER_ID = '62101952';
export const DEMO_SHOWCASE_USER_ID = '62101953';
let nextDemoUserId = 62_101_954;

export const DEMO_ADMIN_USER: DemoUser = {
  id: DEMO_ADMIN_USER_ID,
  username: 'fileuni',
  full_name: 'FileUni Demo Administrator',
  email: 'fileuni@demo.fileuni.local',
  role_id: 0,
};

const adminRecord: DemoAdminUserRecord = {
  id: DEMO_ADMIN_USER.id,
  username: DEMO_ADMIN_USER.username,
  full_name: DEMO_ADMIN_USER.full_name,
  nickname: 'FileUni Admin',
  email: DEMO_ADMIN_USER.email,
  phone: null,
  other_phones: [],
  bio: 'Built-in administrator account for the official demo.',
  role_id: 0,
  status: 'active',
  is_deleted: false,
  created_at: '2026-04-01T00:00:00.000Z',
  updated_at: '2026-04-01T00:00:00.000Z',
  last_login_at: null,
  email_verified: true,
  phone_verified: false,
  password: '60558d4c9267fc2c6dce880d74f73e077f7eee8d6ef3684c5c1744c44262d977',
};

const userRecords = new Map<string, DemoAdminUserRecord>([
  [adminRecord.id, adminRecord],
  [
    DEMO_SHOWCASE_USER_ID,
    {
      id: DEMO_SHOWCASE_USER_ID,
      username: 'showcase',
      full_name: 'Showcase User',
      nickname: 'Showcase',
      email: 'showcase@demo.fileuni.local',
      phone: null,
      other_phones: [],
      bio: 'Read-only sample user visible in admin tables.',
      role_id: 100,
      status: 'active',
      is_deleted: false,
      created_at: '2026-04-02T00:00:00.000Z',
      updated_at: '2026-04-02T00:00:00.000Z',
      last_login_at: '2026-04-05T10:00:00.000Z',
      email_verified: true,
      phone_verified: false,
      password: '1c31cc7a2d94e41654f8b79b10bce9aeb775ea09d07d7e98aa9d8fd7242cab19',
    },
  ],
]);

const rolePermissions = new Map<number, RolePermissionView>([
  [
    0,
    {
      role_id: 0,
      role_key: 'system_admin',
      name: 'System Administrator',
      description: 'Full access to all demo admin modules.',
      is_system: true,
      default_storage_quota: 20 * 1024 * 1024 * 1024,
      permission_keys: [
        'admin.access',
        'users.admin.manage',
        'config.admin.manage',
      ],
    },
  ],
  [
    100,
    {
      role_id: 100,
      role_key: 'user',
      name: 'Regular User',
      description: 'General user role for the official demo.',
      is_system: true,
      default_storage_quota: 5 * 1024 * 1024 * 1024,
      permission_keys: [],
    },
  ],
]);

const permissionCatalog: PermissionCatalogItem[] = [
  {
    perm_key: 'admin.access',
    module_key: 'admin',
    desc_zh: '允许访问管理员页面',
    desc_en: 'Allow access to admin pages',
  },
  {
    perm_key: 'users.admin.manage',
    module_key: 'users',
    desc_zh: '允许管理用户和密码',
    desc_en: 'Allow managing users and passwords',
  },
  {
    perm_key: 'config.admin.manage',
    module_key: 'config',
    desc_zh: '允许管理系统配置',
    desc_en: 'Allow managing system configuration',
  },
];

const userPermissionOverrides = new Map<string, Array<{ perm_key: string; effect: number }>>();

const fileSettingsStore = new Map<string, ReturnType<typeof defaultUserFileSettings>>([
  [adminRecord.id, defaultUserFileSettings()],
  [DEMO_SHOWCASE_USER_ID, defaultUserFileSettings()],
]);

const blacklistItems = new Map<number, BlacklistItem>([
  [
    1,
    {
      id: 1,
      guard_type: 'blacklist',
      blacklist_type: 'ip',
      value: '203.0.113.0/24',
      reason: 'Demo blocked range',
      expires_at: null,
      created_by: adminRecord.id,
      created_at: '2026-04-03T00:00:00.000Z',
    },
  ],
]);

let nextBlacklistId = 2;

const providerProfiles: ProviderProfileItem[] = [
  {
    key: 'cloudflare',
    display_name: 'Cloudflare DNS',
    vendor_type: 'domain',
    supports_ddns: true,
    supports_acme_dns01: true,
    schema: {
      required_fields: ['api_token', 'zone_name'],
    },
  },
  {
    key: 'route53',
    display_name: 'Route53 DNS',
    vendor_type: 'domain',
    supports_ddns: true,
    supports_acme_dns01: true,
    schema: {
      required_fields: ['access_key_id', 'secret_access_key'],
    },
  },
  {
    key: 'digitalocean',
    display_name: 'DigitalOcean DNS',
    vendor_type: 'domain',
    supports_ddns: true,
    supports_acme_dns01: true,
    schema: { required_fields: ['api_token'] },
  },
  {
    key: 'godaddy',
    display_name: 'GoDaddy DNS',
    vendor_type: 'domain',
    supports_ddns: true,
    supports_acme_dns01: true,
    schema: { required_fields: ['api_key', 'api_secret'] },
  },
  {
    key: 'namecheap',
    display_name: 'Namecheap DNS',
    vendor_type: 'domain',
    supports_ddns: true,
    supports_acme_dns01: false,
    schema: { required_fields: ['api_key', 'username'] },
  },
];

const providerAccounts = new Map<string, ProviderAccountItem>([
  ['provider-account-cf', {
    id: 'provider-account-cf',
    provider_key: 'cloudflare',
    display_name: 'Cloudflare Production Zone',
    enabled: true,
    credential_fields: {
      api_token: 'cf_demo_********',
      zone_name: 'demo.fileuni.com',
    },
    created_at: '2026-04-01T00:00:00.000Z',
    updated_at: '2026-04-06T18:00:00.000Z',
  }],
  ['provider-account-r53', {
    id: 'provider-account-r53',
    provider_key: 'route53',
    display_name: 'Route53 Primary Zone',
    enabled: true,
    credential_fields: {
      access_key_id: 'AKIA****',
      zone_name: 'assets.fileuni.net',
    },
    created_at: '2026-04-02T00:00:00.000Z',
    updated_at: '2026-04-06T18:00:00.000Z',
  }],
  ['provider-account-do', {
    id: 'provider-account-do',
    provider_key: 'digitalocean',
    display_name: 'DigitalOcean App Zone',
    enabled: true,
    credential_fields: { api_token: 'do_demo_********', zone_name: 'demo-app.fileuni.net' },
    created_at: '2026-04-02T00:00:00.000Z',
    updated_at: '2026-04-06T18:00:00.000Z',
  }],
  ['provider-account-gd', {
    id: 'provider-account-gd',
    provider_key: 'godaddy',
    display_name: 'GoDaddy Marketing Zone',
    enabled: true,
    credential_fields: { api_key: 'gd_demo_***', zone_name: 'fileuni-demo.org' },
    created_at: '2026-04-03T00:00:00.000Z',
    updated_at: '2026-04-06T18:00:00.000Z',
  }],
  ['provider-account-nc', {
    id: 'provider-account-nc',
    provider_key: 'namecheap',
    display_name: 'Namecheap Legacy Zone',
    enabled: true,
    credential_fields: { username: 'demo_user', zone_name: 'legacy-fileuni.net' },
    created_at: '2026-04-04T00:00:00.000Z',
    updated_at: '2026-04-06T18:00:00.000Z',
  }],
]);

const ddnsEntries = new Map<string, DdnsEntryItem>([
  ['ddns-1', {
    id: 'ddns-1',
    provider_account_id: 'provider-account-cf',
    provider_key: 'cloudflare',
    title: 'Demo main domain',
    zone_name: 'demo.fileuni.com',
    fqdn: 'demo.fileuni.com',
    source_type: 'public_ip',
    target_value: '198.51.100.22',
    proxied: true,
    ttl_seconds: 120,
    enabled: true,
    last_status: 'success',
    last_error: null,
    last_run_at: '2026-04-06T18:00:00.000Z',
    updated_at: '2026-04-06T18:00:00.000Z',
  }],
  ['ddns-2', {
    id: 'ddns-2',
    provider_account_id: 'provider-account-r53',
    provider_key: 'route53',
    title: 'Static asset edge',
    zone_name: 'assets.fileuni.net',
    fqdn: 'edge.assets.fileuni.net',
    source_type: 'custom',
    target_value: '203.0.113.44',
    proxied: false,
    ttl_seconds: 600,
    enabled: true,
    last_status: 'warning',
    last_error: 'Upstream latency spike detected during last check.',
    last_run_at: '2026-04-06T17:20:00.000Z',
    updated_at: '2026-04-06T17:20:00.000Z',
  }],
  ['ddns-3', {
    id: 'ddns-3', provider_account_id: 'provider-account-do', provider_key: 'digitalocean',
    title: 'App preview host', zone_name: 'demo-app.fileuni.net', fqdn: 'preview.demo-app.fileuni.net',
    source_type: 'public_ip', target_value: '198.51.100.64', proxied: false, ttl_seconds: 300,
    enabled: true, last_status: 'success', last_error: null, last_run_at: '2026-04-06T16:40:00.000Z', updated_at: '2026-04-06T16:40:00.000Z',
  }],
  ['ddns-4', {
    id: 'ddns-4', provider_account_id: 'provider-account-gd', provider_key: 'godaddy',
    title: 'Marketing landing page', zone_name: 'fileuni-demo.org', fqdn: 'www.fileuni-demo.org',
    source_type: 'custom', target_value: '198.51.100.88', proxied: false, ttl_seconds: 600,
    enabled: true, last_status: 'success', last_error: null, last_run_at: '2026-04-06T15:00:00.000Z', updated_at: '2026-04-06T15:00:00.000Z',
  }],
  ['ddns-5', {
    id: 'ddns-5', provider_account_id: 'provider-account-nc', provider_key: 'namecheap',
    title: 'Legacy docs mirror', zone_name: 'legacy-fileuni.net', fqdn: 'docs.legacy-fileuni.net',
    source_type: 'public_ip', target_value: '203.0.113.90', proxied: false, ttl_seconds: 180,
    enabled: true, last_status: 'warning', last_error: 'Provider API rate limit recovered automatically.', last_run_at: '2026-04-06T14:20:00.000Z', updated_at: '2026-04-06T14:20:00.000Z',
  }],
  ['ddns-6', {
    id: 'ddns-6', provider_account_id: 'provider-account-cf', provider_key: 'cloudflare',
    title: 'Status endpoint', zone_name: 'demo.fileuni.com', fqdn: 'status.demo.fileuni.com',
    source_type: 'custom', target_value: '198.51.100.77', proxied: true, ttl_seconds: 120,
    enabled: true, last_status: 'success', last_error: null, last_run_at: '2026-04-06T13:05:00.000Z', updated_at: '2026-04-06T13:05:00.000Z',
  }],
]);

const certificateItems = new Map<string, CertificateItem>([
  ['cert-1', {
    id: 'cert-1',
    title: 'OfficialDemo wildcard',
    provider_account_id: 'provider-account-cf',
    provider_key: 'cloudflare',
    domains: ['demo.fileuni.com', '*.demo.fileuni.com'],
    challenge_type: 'dns-01',
    enabled: true,
    auto_renew: true,
    cert_status: 'issued',
    expires_at: '2026-08-01T00:00:00.000Z',
    last_issue_at: '2026-05-03T00:00:00.000Z',
    last_error: null,
    updated_at: '2026-05-03T00:00:00.000Z',
  }],
  ['cert-2', {
    id: 'cert-2',
    title: 'Assets wildcard',
    provider_account_id: 'provider-account-r53',
    provider_key: 'route53',
    domains: ['assets.fileuni.net', '*.assets.fileuni.net'],
    challenge_type: 'dns-01',
    enabled: true,
    auto_renew: true,
    cert_status: 'renewing',
    expires_at: '2026-07-12T00:00:00.000Z',
    last_issue_at: '2026-04-10T00:00:00.000Z',
    last_error: null,
    updated_at: '2026-06-01T00:00:00.000Z',
  }],
  ['cert-3', {
    id: 'cert-3', title: 'App preview cert', provider_account_id: 'provider-account-do', provider_key: 'digitalocean',
    domains: ['demo-app.fileuni.net', '*.demo-app.fileuni.net'], challenge_type: 'dns-01', enabled: true, auto_renew: true,
    cert_status: 'issued', expires_at: '2026-09-15T00:00:00.000Z', last_issue_at: '2026-06-15T00:00:00.000Z', last_error: null, updated_at: '2026-06-15T00:00:00.000Z',
  }],
  ['cert-4', {
    id: 'cert-4', title: 'Marketing site cert', provider_account_id: 'provider-account-gd', provider_key: 'godaddy',
    domains: ['fileuni-demo.org', '*.fileuni-demo.org'], challenge_type: 'dns-01', enabled: true, auto_renew: true,
    cert_status: 'issued', expires_at: '2026-10-01T00:00:00.000Z', last_issue_at: '2026-07-01T00:00:00.000Z', last_error: null, updated_at: '2026-07-01T00:00:00.000Z',
  }],
  ['cert-5', {
    id: 'cert-5', title: 'Legacy docs cert', provider_account_id: 'provider-account-nc', provider_key: 'namecheap',
    domains: ['legacy-fileuni.net', '*.legacy-fileuni.net'], challenge_type: 'dns-01', enabled: true, auto_renew: true,
    cert_status: 'issued', expires_at: '2026-11-20T00:00:00.000Z', last_issue_at: '2026-08-20T00:00:00.000Z', last_error: null, updated_at: '2026-08-20T00:00:00.000Z',
  }],
  ['cert-6', {
    id: 'cert-6', title: 'Status subdomain cert', provider_account_id: 'provider-account-cf', provider_key: 'cloudflare',
    domains: ['status.demo.fileuni.com'], challenge_type: 'dns-01', enabled: true, auto_renew: true,
    cert_status: 'renewing', expires_at: '2026-07-22T00:00:00.000Z', last_issue_at: '2026-04-22T00:00:00.000Z', last_error: null, updated_at: '2026-06-22T00:00:00.000Z',
  }],
]);

const zerosslAccounts: ZeroSslAccountItem[] = [
  {
    id: 'zerossl-1',
    email: 'admin@demo.fileuni.local',
    kid: 'kid_demo_01',
    eab_hmac_key_masked: 'zs_demo_********',
    created_at: '2026-04-01T00:00:00.000Z',
  },
  {
    id: 'zerossl-2',
    email: 'ops@demo.fileuni.local',
    kid: 'kid_demo_02',
    eab_hmac_key_masked: 'zs_ops_********',
    created_at: '2026-04-02T00:00:00.000Z',
  },
  {
    id: 'zerossl-3',
    email: 'alerts@demo.fileuni.local',
    kid: 'kid_demo_03',
    eab_hmac_key_masked: 'zs_alerts_********',
    created_at: '2026-04-03T00:00:00.000Z',
  },
];

const websiteSites = new Map<string, WebsiteSiteItem>([
  ['site-docs', {
    id: 'site-docs',
    name: 'Official Docs',
    enabled: true,
    tls_enabled: true,
    bindings: [{ host: 'docs.demo.fileuni.com', port: 443, is_default: true }],
    route_mode: 'static',
    static_dir: '/srv/fileuni/docs',
    proxy_upstream: '',
    redirect_url: '',
    homepage_path: '/index.html',
    notes: 'Static docs mirror for the demo environment.',
  }],
  ['site-console', {
    id: 'site-console',
    name: 'Console Gateway',
    enabled: true,
    tls_enabled: true,
    bindings: [{ host: 'console.demo.fileuni.com', port: 443, is_default: true }],
    route_mode: 'proxy',
    static_dir: '',
    proxy_upstream: 'http://127.0.0.1:19000',
    redirect_url: '',
    homepage_path: '/',
    notes: 'Proxy entry for the admin console in the demo setup.',
  }],
  ['site-old-home', {
    id: 'site-old-home',
    name: 'Legacy Redirect',
    enabled: true,
    tls_enabled: true,
    bindings: [{ host: 'old.demo.fileuni.com', port: 443, is_default: true }],
    route_mode: 'redirect',
    static_dir: '',
    proxy_upstream: '',
    redirect_url: 'https://demo.fileuni.com/',
    homepage_path: '/',
    notes: 'Redirect old homepage traffic to the main demo site.',
  }],
]);

export const verifyDemoLogin = (identifier: string, password: string): DemoUser | null => {
  const normalized = identifier.trim().toLowerCase();
  const record = [...userRecords.values()].find((item) => {
    return item.username.toLowerCase() === normalized || (item.email?.toLowerCase() ?? '') === normalized;
  });
  if (!record || record.password !== password || record.is_deleted || record.status !== 'active') {
    return null;
  }
  record.last_login_at = now();
  record.updated_at = now();
  return toDemoUser(record);
};

export const toDemoUser = (record: DemoAdminUserRecord): DemoUser => ({
  id: record.id,
  username: record.username,
  full_name: record.full_name,
  email: record.email ?? '',
  role_id: record.role_id,
});

export const toUserResponse = (record: DemoAdminUserRecord) => ({
  bio: record.bio,
  created_at: record.created_at,
  email: record.email,
  email_verified: record.email_verified,
  full_name: record.full_name,
  id: record.id,
  is_deleted: record.is_deleted,
  last_login_at: record.last_login_at,
  nickname: record.nickname,
  other_phones: record.other_phones,
  phone: record.phone,
  phone_verified: record.phone_verified,
  role_id: record.role_id,
  status: record.status,
  updated_at: record.updated_at,
  username: record.username,
});

export const getDemoUserById = (userId: string) => {
  return userRecords.get(userId) ?? null;
};

export const listDemoUsers = (keyword = '', includeDeleted = false) => {
  const normalized = keyword.trim().toLowerCase();
  return [...userRecords.values()].filter((record) => {
    if (!includeDeleted && record.is_deleted) return false;
    if (!normalized) return true;
    return [record.username, record.full_name, record.email ?? ''].some((field) => field.toLowerCase().includes(normalized));
  });
};

export const createDemoUser = (payload: Record<string, unknown>) => {
  const id = String(nextDemoUserId++);
  const createdAt = now();
  const record: DemoAdminUserRecord = {
    id,
    username: String(payload.username ?? '').trim(),
    full_name: String(payload.full_name ?? '').trim() || String(payload.username ?? '').trim(),
    nickname: String(payload.nickname ?? '').trim(),
    email: typeof payload.email === 'string' && payload.email.trim() ? payload.email.trim() : null,
    phone: typeof payload.phone === 'string' && payload.phone.trim() ? payload.phone.trim() : null,
    other_phones: Array.isArray(payload.other_phones) ? payload.other_phones.filter((item): item is string => typeof item === 'string') : [],
    bio: typeof payload.bio === 'string' && payload.bio.trim() ? payload.bio.trim() : null,
    role_id: typeof payload.role_id === 'number' ? payload.role_id : 100,
    status: 'active',
    is_deleted: false,
    created_at: createdAt,
    updated_at: createdAt,
    last_login_at: null,
    email_verified: false,
    phone_verified: false,
    password: typeof payload.password === 'string' && payload.password.length > 0 ? payload.password : '60558d4c9267fc2c6dce880d74f73e077f7eee8d6ef3684c5c1744c44262d977',
  };
  userRecords.set(id, record);
  fileSettingsStore.set(id, defaultUserFileSettings());
  return record;
};

export const updateDemoUser = (userId: string, payload: Record<string, unknown>) => {
  const record = userRecords.get(userId);
  if (!record) return null;
  if (typeof payload.full_name === 'string') record.full_name = payload.full_name;
  if (typeof payload.nickname === 'string') record.nickname = payload.nickname;
  if (typeof payload.email === 'string' || payload.email === null) record.email = payload.email as string | null;
  if (typeof payload.phone === 'string' || payload.phone === null) record.phone = payload.phone as string | null;
  if (Array.isArray(payload.other_phones)) record.other_phones = payload.other_phones.filter((item): item is string => typeof item === 'string');
  if (typeof payload.role_id === 'number') record.role_id = payload.role_id;
  if (payload.status === 'active' || payload.status === 'inactive' || payload.status === 'banned') record.status = payload.status;
  if (typeof payload.bio === 'string' || payload.bio === null) record.bio = payload.bio as string | null;
  record.updated_at = now();
  return record;
};

export const markDemoUserDeleted = (userId: string) => {
  const record = userRecords.get(userId);
  if (!record) return false;
  record.is_deleted = true;
  record.updated_at = now();
  return true;
};

export const restoreDemoUser = (userId: string) => {
  const record = userRecords.get(userId);
  if (!record) return false;
  record.is_deleted = false;
  record.updated_at = now();
  return true;
};

export const resetDemoUserPassword = (userId: string, password: string) => {
  const record = userRecords.get(userId);
  if (!record) return false;
  record.password = password;
  record.updated_at = now();
  return true;
};

export const listRolesAndPermissions = () => ({
  roles: [...rolePermissions.values()],
  permissions: permissionCatalog,
});

export const updateRolePermissionSet = (roleId: number, permissionKeys: string[], defaultStorageQuota: number | null | undefined) => {
  const role = rolePermissions.get(roleId);
  if (!role) return null;
  role.permission_keys = [...permissionKeys].sort();
  if (typeof defaultStorageQuota === 'number' && Number.isFinite(defaultStorageQuota)) {
    role.default_storage_quota = defaultStorageQuota;
  }
  return role;
};

export const getUserPermissionPayload = (userId: string) => {
  const record = userRecords.get(userId);
  if (!record) return null;
  const role = rolePermissions.get(record.role_id);
  const overrides = userPermissionOverrides.get(userId) ?? [];
  const effective = new Set(role?.permission_keys ?? []);
  for (const override of overrides) {
    if (override.effect === 1) effective.add(override.perm_key);
    if (override.effect === -1) effective.delete(override.perm_key);
  }
  return {
    catalog: permissionCatalog,
    overrides,
    effective_permissions: [...effective].sort(),
  };
};

export const updateUserPermissionOverrides = (userId: string, overrides: Array<{ perm_key: string; effect: number }>) => {
  if (!userRecords.has(userId)) return false;
  userPermissionOverrides.set(userId, overrides.filter((item) => item.effect === 1 || item.effect === -1));
  return true;
};

export const getAdminEntitlements = (user: DemoUser) => {
  const record = userRecords.get(user.id);
  const role = rolePermissions.get(record?.role_id ?? user.role_id);
  const overrides = userPermissionOverrides.get(user.id) ?? [];
  const effective = new Set(role?.permission_keys ?? []);
  for (const item of overrides) {
    if (item.effect === 1) effective.add(item.perm_key);
    if (item.effect === -1) effective.delete(item.perm_key);
  }
  return {
    user_id: user.id,
    role_id: role?.role_id ?? user.role_id,
    effective_permissions: [...effective].sort(),
    allow_overrides: overrides.filter((item) => item.effect === 1).map((item) => item.perm_key),
    deny_overrides: overrides.filter((item) => item.effect === -1).map((item) => item.perm_key),
  };
};

export const getAdminFileSettings = (userId: string) => {
  const settings = fileSettingsStore.get(userId);
  if (!settings) return null;
  return {
    user_id: userId,
    base_dir: '/',
    storage_type: 'localfs',
    s3_access_key: '',
    s3_secret_key: '',
    sftp_enable_password: false,
    ...settings,
  };
};

export const updateAdminFileSettings = (userId: string, payload: Record<string, unknown>) => {
  if (!userRecords.has(userId)) return null;
  const current = fileSettingsStore.get(userId) ?? defaultUserFileSettings();
  const next = {
    ...current,
    ...payload,
  };
  fileSettingsStore.set(userId, next);
  return getAdminFileSettings(userId);
};

export const listBlacklistItems = (guardType: string | null) => {
  return [...blacklistItems.values()].filter((item) => !guardType || item.guard_type === guardType);
};

export const addBlacklistItem = (payload: Record<string, unknown>) => {
  const item: BlacklistItem = {
    id: nextBlacklistId++,
    guard_type: typeof payload.guard_type === 'string' ? payload.guard_type : 'blacklist',
    blacklist_type: typeof payload.blacklist_type === 'string' ? payload.blacklist_type : 'ip',
    value: String(payload.value ?? '').trim(),
    reason: typeof payload.reason === 'string' && payload.reason.trim() ? payload.reason.trim() : null,
    expires_at: typeof payload.expires_at === 'string' && payload.expires_at.trim() ? payload.expires_at.trim() : null,
    created_by: adminRecord.id,
    created_at: now(),
  };
  blacklistItems.set(item.id, item);
  return item;
};

export const removeBlacklistItem = (payload: Record<string, unknown>) => {
  const match = [...blacklistItems.values()].find((item) => item.guard_type === payload.guard_type && item.blacklist_type === payload.blacklist_type && item.value === payload.value);
  if (!match) return false;
  blacklistItems.delete(match.id);
  return true;
};

export const getTaskData = () => ({
  tasks: [
    {
      id: 'task-thumbnail-refresh',
      user_id: adminRecord.id,
      task_type: 'thumbnail.refresh',
      status: 'success',
      progress: 100,
      message: 'Prebuilt demo thumbnails synced.',
      created_at: '2026-04-05T08:00:00.000Z',
      updated_at: '2026-04-05T08:00:20.000Z',
    },
    {
      id: 'task-media-seed',
      user_id: adminRecord.id,
      task_type: 'media.seed',
      status: 'running',
      progress: 72,
      message: 'Refreshing demo media previews.',
      created_at: '2026-04-06T09:00:00.000Z',
      updated_at: now(),
    },
  ],
  total: 2,
});

export const getScheduledJobs = () => ([
  {
    id: 'thumbnail_cleanup',
    cron: '0 */6 * * *',
    last_run: '2026-04-06T12:00:00.000Z',
    next_run: '2026-04-06T18:00:00.000Z',
  },
  {
    id: 'demo_health_check',
    cron: '*/30 * * * *',
    last_run: '2026-04-06T18:00:00.000Z',
    next_run: '2026-04-06T18:30:00.000Z',
  },
]);

export const getJournalLogs = () => ({
  items: [
    {
      id: 'journal-1',
      user_id: adminRecord.id,
      journal_type: 'SYSTEM',
      action: 'demo.login',
      src_info: 'OfficialDemo login page',
      dst_info: 'Admin dashboard',
      status: 'SUCCESS',
      error: null,
      created_at: now(),
    },
  ],
  total: 1,
  page: 1,
  page_size: 20,
});

export const getWebsiteData = () => [] as unknown[];

export const listProviderProfiles = () => providerProfiles.map((item) => ({
  key: item.key,
  name: item.display_name,
  vendor_type: item.vendor_type === 'domain' ? 'domain' : 'ddns_only',
  supports_ddns: item.supports_ddns,
  supports_acme_dns01: item.supports_acme_dns01,
  credential_fields: item.key === 'cloudflare'
    ? [
        {
          key: 'api_token',
          label: 'API Token',
          required: true,
          field_type: 'password',
          placeholder: 'demo token',
          helper: 'One token is enough for the demo account.',
        },
      ]
    : [
        {
          key: 'api_token',
          label: 'API Token',
          required: true,
          field_type: 'password',
          placeholder: 'demo token',
          helper: 'OfficialDemo stores only masked demo credentials.',
        },
      ],
  config_fields: item.key === 'cloudflare'
    ? []
    : [
        {
          key: 'zone_name',
          label: 'Zone Name',
          required: true,
          field_type: 'text',
          placeholder: 'demo.fileuni.com',
          helper: 'Used for DDNS and ACME DNS-01 mock flows.',
        },
      ],
}));

export const listProviderAccounts = () => [...providerAccounts.values()].map((item) => ({
  id: item.id,
  name: item.display_name,
  provider_key: item.provider_key,
  enabled: item.enabled,
  config_json: JSON.stringify(item.credential_fields, null, 2),
  has_credential: true,
  auth_ok: true,
  auth_error: null,
  auth_test_status: 'success',
  auth_test_message: 'OfficialDemo provider auth check passed.',
  auth_test_at: item.updated_at,
}));

export const listDdnsEntries = () => [...ddnsEntries.values()].map((item) => ({
  id: item.id,
  name: item.title,
  provider_account_id: item.provider_account_id,
  zone: item.zone_name,
  host: item.fqdn.replace(`.${item.zone_name}`, ''),
  fqdn: item.fqdn,
  ttl: item.ttl_seconds,
  proxied: item.proxied,
  ipv4_enabled: true,
  ipv6_enabled: false,
  ipv4_source_json: JSON.stringify({ type: item.source_type, value: item.target_value }, null, 2),
  ipv6_source_json: JSON.stringify({}, null, 2),
  webhook_json: JSON.stringify({}, null, 2),
  force_update: false,
  enabled: item.enabled,
  last_status: item.last_status,
  last_error: item.last_error,
  last_run_at: item.last_run_at,
  last_ipv4: item.target_value,
  last_ipv6: null,
}));

export const listCertificateItems = () => [...certificateItems.values()].map((item) => ({
  id: item.id,
  name: item.title,
  enabled: item.enabled,
  auto_renew: item.auto_renew,
  ca_provider: 'zerossl',
  challenge_type: item.challenge_type === 'dns-01' ? 'dns01' : item.challenge_type,
  domains_json: JSON.stringify(item.domains, null, 2),
  provider_account_id: item.provider_account_id,
  dns_config_json: JSON.stringify({}, null, 2),
  account_email: 'fileuni@demo.fileuni.local',  export_path: '/demo-runtime/certs',
  expires_at: item.expires_at,
  last_status: item.cert_status,
  last_error: item.last_error,
}));

export const listZeroSslAccounts = () => zerosslAccounts.map((item) => ({
  id: item.id,
  name: item.email,
  eab_kid: item.kid,
  enabled: true,
}));
export const listWebsiteSites = () => [...websiteSites.values()];

export const getDomainAssetCerts = () => [...certificateItems.values()].map((item) => ({
  id: item.id,
  name: item.title,
  domains: item.domains,
  expires_at: item.expires_at,
}));

export const getDomainAssetDomains = () => [...ddnsEntries.values()].map((item) => ({
  id: item.id,
  fqdn: item.fqdn,
  provider_key: item.provider_key,
  enabled: item.enabled,
}));

export const upsertWebsiteSite = (payload: Record<string, unknown>, siteId?: string) => {
  const id = siteId ?? `site-${crypto.randomUUID()}`;
  const next: WebsiteSiteItem = {
    id,
    name: String(payload.name ?? 'New Demo Site'),
    enabled: payload.enabled !== false,
    tls_enabled: payload.tls_enabled !== false,
    bindings: Array.isArray(payload.bindings) && payload.bindings.length > 0
      ? payload.bindings as WebsiteSiteItem['bindings']
      : [{ host: 'new.demo.fileuni.com', port: 443, is_default: true }],
    route_mode: payload.route_mode === 'proxy' || payload.route_mode === 'redirect' ? payload.route_mode : 'static',
    static_dir: typeof payload.static_dir === 'string' ? payload.static_dir : '/srv/fileuni/site',
    proxy_upstream: typeof payload.proxy_upstream === 'string' ? payload.proxy_upstream : '',
    redirect_url: typeof payload.redirect_url === 'string' ? payload.redirect_url : '',
    homepage_path: typeof payload.homepage_path === 'string' ? payload.homepage_path : '/index.html',
    notes: typeof payload.notes === 'string' ? payload.notes : '',
  };
  websiteSites.set(id, next);
  return next;
};

export const removeWebsiteSite = (siteId: string) => websiteSites.delete(siteId);

export const getDemoAdminConfigSubset = () => ({
  domain_acme_ddns: { enabled: true },
  task_registry: {
    domain_ddns_sync_check: { enabled: true },
    domain_acme_renewal_check: { enabled: true },
  },
  server: { main_port: 19000 },
});

export const getLatestReleaseInfo = () => ({
  current_version: 'OfficialDemo-0.0.0',
  latest_version: 'OfficialDemo-0.0.0',
  has_update: false,
  release_notes: 'Official demo build running on Cloudflare mock backend.',
  published_at: '2026-04-06T00:00:00.000Z',
  url: 'https://github.com/FileUni/OfficialDemo',
  target_os: 'cloudflare-workers',
  target_arch: 'x86_64',
});
