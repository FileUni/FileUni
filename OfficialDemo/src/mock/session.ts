import { DEFAULT_CONFIG_YAML, defaultUserFileSettings } from './fixtures';
import { DEMO_ADMIN_USER, getDemoUserById, verifyDemoLogin } from './adminData';
import type { DemoAdminMountRecord, DemoProtectedStorageStatus, DemoWalIssueEntry } from './fileAdminData';
import { createDefaultAdminMountRecords, createDefaultProtectedStorageStatus, createDefaultWalIssues } from './fileAdminData';
import type { DemoPluginState } from './pluginData';
import { createDefaultPluginState } from './pluginData';
import type { DemoZeroTierState } from './zerotierData';
import { createDefaultZeroTierState } from './zerotierData';

const SESSION_COOKIE = 'officialdemo_sid';
const TOTP_COOKIE = 'officialdemo_totp';
const CLIENT_PASSWORDS_COOKIE = 'officialdemo_client_passwords';
const SESSION_TTL_SECONDS = 60 * 60 * 12;
const ACCESS_TOKEN_TTL_SECONDS = 60 * 60 * 12;
const REFRESH_TOKEN_TTL_SECONDS = 60 * 60 * 24 * 30;
const TOKEN_SECRET = 'officialdemo-static-signing-key-v1';

const buildDemoS3Keys = (seed: string) => {
  const compact = seed.replaceAll('-', '');
  return {
    access_key: `demo_${compact.slice(0, 16)}`,
    secret_key: `demo-secret-${compact.slice(0, 24)}`,
  };
};

const buildDefaultMounts = (): DemoMountRecord[] => {
  const now = new Date().toISOString();
  return [
    {
      id: 'mount-demo-webdav',
      name: 'Team WebDAV',
      driver: 'webdav',
      root: '/shared',
      mount_dir: '/Mounted/Team WebDAV',
      sync_peer_dir: '/Documents/Projects',
      sync_mode: 0,
      sync_interval_minutes: 15,
      sync_timeout_secs: 300,
      enable: true,
      options: { endpoint: 'https://demo.example.com/webdav' },
      last_sync_status: 'success',
      last_sync_at: now,
      next_sync_at: now,
      last_error: null,
      created_at: now,
      updated_at: now,
    },
    {
      id: 'mount-demo-s3',
      name: 'Archive Bucket',
      driver: 's3',
      root: '/archives',
      mount_dir: '/Mounted/Archive Bucket',
      sync_peer_dir: null,
      sync_mode: 0,
      sync_interval_minutes: 30,
      sync_timeout_secs: 600,
      enable: true,
      options: { bucket: 'officialdemo-archive' },
      last_sync_status: 'idle',
      last_sync_at: now,
      next_sync_at: now,
      last_error: null,
      created_at: now,
      updated_at: now,
    },
  ];
};

export interface DemoUser {
  id: string;
  username: string;
  full_name: string;
  email: string;
  role_id: number;
}

export interface DemoSession {
  id: string;
  createdAt: number;
  updatedAt: number;
  currentUser: DemoUser | null;
  accessToken: string | null;
  refreshToken: string | null;
  configYaml: string;
  appliedConfigToml: string;
  userFileSettings: ReturnType<typeof defaultUserFileSettings>;
  draftFiles: Record<string, string>;
  s3Keys: ReturnType<typeof buildDemoS3Keys>;
  tasks: Record<string, DemoTaskRecord>;
  fileOverrides: Record<string, { name: string; path: string }>;
  hiddenPaths: string[];
  sessionFiles: Array<{
    path: string;
    isDir: boolean;
    size: number;
    modified: string;
    favoriteColor: number;
    mimeType?: string;
    inlineText?: string;
    assetPath?: string;
    thumbnailAssetPath?: string;
    previewImageAssetPath?: string;
  }>;
  mounts: DemoMountRecord[];
  adminMounts: DemoAdminMountRecord[];
  sshKey: string | null;
  plugins: DemoPluginState;
  zerotier: DemoZeroTierState;
  authSessions: DemoUserSessionRecord[];
  profileOverrides: Record<string, DemoUserProfileOverride>;
  protectedStorageStatus: DemoProtectedStorageStatus;
  walIssues: DemoWalIssueEntry[];
  verificationChallenges: Record<string, DemoVerificationChallenge>;
  passwordResetTokens: Record<string, DemoPasswordResetToken>;
  totpByUser: Record<string, DemoTotpState>;
  clientPasswordsByUser: Record<string, DemoClientPasswordRecord[]>;
}

export interface DemoTotpState {
  enabled: boolean;
  secret: string;
  backupCodes: string[];
  pendingSecret: string | null;
  setupToken: string | null;
}

export interface DemoClientPasswordRecord {
  id: string;
  name: string;
  created_at: string;
  last_used_at: string | null;
}

export interface DemoTaskRecord {
  id: string;
  type: string;
  status: 'pending' | 'running' | 'success' | 'failed' | 'interrupted';
  progress: number;
  message: string;
  created_at: string;
  updated_at: string;
  statistics: {
    total: number;
    processed: number;
    succeeded: number;
    failed: number;
    skipped: number;
  };
}

export interface DemoMountRecord {
  id: string;
  name: string;
  driver: string;
  root: string;
  mount_dir: string;
  sync_peer_dir: string | null;
  sync_mode: number;
  sync_interval_minutes: number;
  sync_timeout_secs: number;
  enable: boolean;
  options: Record<string, string>;
  last_sync_status: string | null;
  last_sync_at: string | null;
  next_sync_at: string | null;
  last_error: string | null;
  created_at: string;
  updated_at: string;
}

export interface DemoUserSessionRecord {
  client_id: string;
  created_at: string;
  device_name: string;
  expires_at: string;
  id: string;
  ip_address: string;
  is_current: boolean;
  last_accessed_at: string;
  user_agent: string;
  user_id: string;
}

export interface DemoUserProfileOverride {
  bio?: string | null;
  email?: string | null;
  email_verified?: boolean;
  full_name?: string | null;
  nickname?: string | null;
  other_phones?: string[] | null;
  phone?: string | null;
  phone_verified?: boolean;
  security_answer?: string | null;
  security_question?: string | null;
  updated_at?: string;
}

export interface DemoVerificationChallenge {
  code: string;
  expires_at: string;
  scene: string;
  target?: string | null;
  target_type: string;
  user_id?: string | null;
}

export interface DemoPasswordResetToken {
  expires_at: string;
  user_id: string;
}

interface DemoTokenPayload {
  typ: 'access' | 'refresh';
  sub: string;
  username: string;
  full_name: string;
  email: string;
  role_id: number;
  exp: number;
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();
const sessionStore = new Map<string, DemoSession>();

const buildDefaultAuthSessions = (id: string): DemoUserSessionRecord[] => {
  const now = new Date();
  const expires = new Date(now.getTime() + 30 * 24 * 60 * 60 * 1000).toISOString();
  return [
    {
      id: `session-${id}`,
      client_id: `client-${id}`,
      created_at: '2026-04-01T00:00:00.000Z',
      device_name: 'OfficialDemo Browser',
      expires_at: expires,
      ip_address: '127.0.0.1',
      is_current: true,
      last_accessed_at: now.toISOString(),
      user_agent: 'OfficialDemo Browser Session',
      user_id: DEMO_ADMIN_USER.id,
    },
    {
      id: `session-${id}-ipad`,
      client_id: `client-${id}-ipad`,
      created_at: '2026-04-05T08:30:00.000Z',
      device_name: 'OfficialDemo iPad',
      expires_at: expires,
      ip_address: '198.51.100.18',
      is_current: false,
      last_accessed_at: '2026-04-06T14:20:00.000Z',
      user_agent: 'Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X)',
      user_id: DEMO_ADMIN_USER.id,
    },
  ];
};

const bindAuthSessionsToUser = (session: DemoSession, userId: string) => {
  session.authSessions = session.authSessions.map((item, index) => ({
    ...item,
    user_id: userId,
    is_current: index === 0 ? true : item.is_current,
    last_accessed_at: index === 0 ? new Date().toISOString() : item.last_accessed_at,
  }));
};

const cloneSessionState = (id: string): DemoSession => ({
  id,
  createdAt: Date.now(),
  updatedAt: Date.now(),
  currentUser: null,
  accessToken: null,
  refreshToken: null,
  configYaml: DEFAULT_CONFIG_YAML,
  appliedConfigToml: DEFAULT_CONFIG_YAML,
  userFileSettings: defaultUserFileSettings(),
  draftFiles: {},
  s3Keys: buildDemoS3Keys(id),
  tasks: {},
  fileOverrides: {},
  hiddenPaths: [],
  sessionFiles: [],
  mounts: buildDefaultMounts(),
  adminMounts: createDefaultAdminMountRecords(),
  sshKey: null,
  plugins: createDefaultPluginState(),
  zerotier: createDefaultZeroTierState(),
  authSessions: buildDefaultAuthSessions(id),
  profileOverrides: {},
  protectedStorageStatus: createDefaultProtectedStorageStatus(),
  walIssues: createDefaultWalIssues(),
  verificationChallenges: {},
  passwordResetTokens: {},
  totpByUser: {},
  clientPasswordsByUser: {},
});

const parseCookies = (value: string | null): Record<string, string> => {
  if (!value) return {};
  return Object.fromEntries(
    value
      .split(';')
      .map((part) => part.trim())
      .filter(Boolean)
      .map((part) => {
        const eqIndex = part.indexOf('=');
        if (eqIndex === -1) return [part, ''];
        return [part.slice(0, eqIndex), decodeURIComponent(part.slice(eqIndex + 1))];
      }),
  );
};

const buildSessionCookie = (sessionId: string) => {
  return `${SESSION_COOKIE}=${encodeURIComponent(sessionId)}; Path=/; HttpOnly; SameSite=Lax; Max-Age=${SESSION_TTL_SECONDS}`;
};

const pruneExpiredSessions = () => {
  const now = Date.now();
  for (const [id, session] of sessionStore.entries()) {
    if (now - session.updatedAt > SESSION_TTL_SECONDS * 1000) {
      sessionStore.delete(id);
    }
  }
};

const toBase64Url = (input: Uint8Array | string) => {
  const bytes = typeof input === 'string' ? encoder.encode(input) : input;
  let binary = '';
  for (const byte of bytes) binary += String.fromCharCode(byte);
return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
};

const fromBase64Url = (value: string) => {
  const padded = value.replace(/-/g, '+').replace(/_/g, '/').padEnd(Math.ceil(value.length / 4) * 4, '=');
  const binary = atob(padded);
  return Uint8Array.from(binary, (char) => char.charCodeAt(0));
};

let signingKeyPromise: Promise<CryptoKey> | null = null;
const getSigningKey = () => {
  signingKeyPromise ??= crypto.subtle.importKey(
    'raw',
    encoder.encode(TOKEN_SECRET),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign', 'verify'],
  );
  return signingKeyPromise;
};

const signPayload = async (payloadEncoded: string) => {
  const key = await getSigningKey();
  const signature = await crypto.subtle.sign('HMAC', key, encoder.encode(payloadEncoded));
  return toBase64Url(new Uint8Array(signature));
};

const buildToken = async (payload: DemoTokenPayload) => {
  const payloadEncoded = toBase64Url(JSON.stringify(payload));
  const signature = await signPayload(payloadEncoded);
  return `officialdemo.${payloadEncoded}.${signature}`;
};

const parseAndVerifyToken = async (token: string, expectedType: DemoTokenPayload['typ']): Promise<DemoTokenPayload | null> => {
  const parts = token.split('.');
  if (parts.length !== 3 || parts[0] !== 'officialdemo') return null;
  const payloadEncoded = parts[1];
  const signature = parts[2];
  const expectedSignature = await signPayload(payloadEncoded);
  if (signature !== expectedSignature) return null;
  const parsed = JSON.parse(decoder.decode(fromBase64Url(payloadEncoded))) as DemoTokenPayload;
  if (parsed.typ !== expectedType) return null;
  if (parsed.exp <= Math.floor(Date.now() / 1000)) return null;
  return parsed;
};

export interface DemoTotpCookieState {
  userId: string;
  secret: string;
  backupCodes: string[];
}

const signJsonPayload = async (payload: unknown): Promise<string> => {
  const payloadEncoded = toBase64Url(JSON.stringify(payload));
  const signature = await signPayload(payloadEncoded);
  return `${payloadEncoded}.${signature}`;
};

const parseSignedJsonPayload = async (value: string): Promise<Record<string, unknown> | null> => {
  const parts = value.split('.');
  if (parts.length !== 2) return null;
  const expectedSignature = await signPayload(parts[0]);
  if (parts[1] !== expectedSignature) return null;
  try {
    const parsed = JSON.parse(decoder.decode(fromBase64Url(parts[0]))) as unknown;
    if (!parsed || typeof parsed !== 'object') return null;
    return parsed as Record<string, unknown>;
  } catch {
    return null;
  }
};

export const readTotpCookieState = async (request: Request): Promise<DemoTotpCookieState | null> => {
  const cookies = parseCookies(request.headers.get('cookie'));
  const raw = cookies[TOTP_COOKIE];
  if (!raw) return null;
  const parsed = await parseSignedJsonPayload(raw);
  if (!parsed) return null;
  if (typeof parsed.userId !== 'string' || typeof parsed.secret !== 'string' || !parsed.secret) return null;
  const backupCodes = Array.isArray(parsed.backupCodes)
    ? parsed.backupCodes.filter((item): item is string => typeof item === 'string')
    : [];
  return { userId: parsed.userId, secret: parsed.secret, backupCodes };
};

export const buildTotpCookieHeader = async (state: DemoTotpCookieState): Promise<string> => {
  const value = await signJsonPayload(state);
  return `${TOTP_COOKIE}=${encodeURIComponent(value)}; Path=/; HttpOnly; SameSite=Lax; Max-Age=${SESSION_TTL_SECONDS}`;
};

export const clearTotpCookieHeader = (): string => {
  return `${TOTP_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0`;
};

export interface DemoClientPasswordsCookieState {
  userId: string;
  items: DemoClientPasswordRecord[];
}

export const readClientPasswordsCookieState = async (
  request: Request,
): Promise<DemoClientPasswordsCookieState | null> => {
  const cookies = parseCookies(request.headers.get('cookie'));
  const raw = cookies[CLIENT_PASSWORDS_COOKIE];
  if (!raw) return null;
  const parsed = await parseSignedJsonPayload(raw);
  if (!parsed || typeof parsed.userId !== 'string' || !Array.isArray(parsed.items)) return null;
  const items: DemoClientPasswordRecord[] = [];
  for (const item of parsed.items) {
    if (!Array.isArray(item) || item.length !== 4) return null;
    const [id, name, createdAt, lastUsedAt] = item as unknown[];
    if (typeof id !== 'string' || typeof name !== 'string' || typeof createdAt !== 'string') return null;
    if (lastUsedAt !== null && typeof lastUsedAt !== 'string') return null;
    items.push({ id, name, created_at: createdAt, last_used_at: lastUsedAt });
  }
  return { userId: parsed.userId, items };
};

export const buildClientPasswordsCookieHeader = async (
  state: DemoClientPasswordsCookieState,
): Promise<string> => {
  const value = await signJsonPayload({
    userId: state.userId,
    items: state.items.map((item) => [item.id, item.name, item.created_at, item.last_used_at]),
  });
  return `${CLIENT_PASSWORDS_COOKIE}=${encodeURIComponent(value)}; Path=/; HttpOnly; SameSite=Lax; Max-Age=${SESSION_TTL_SECONDS}`;
};

export const buildTotpSetupToken = async (userId: string, secret: string): Promise<string> => {
  return signJsonPayload({ userId, secret, exp: Math.floor(Date.now() / 1000) + 600 });
};

export const parseTotpSetupToken = async (token: string, userId: string): Promise<string | null> => {
  const parsed = await parseSignedJsonPayload(token.trim());
  if (!parsed) return null;
  if (parsed.userId !== userId || typeof parsed.secret !== 'string' || !parsed.secret) return null;
  if (typeof parsed.exp !== 'number' || parsed.exp <= Math.floor(Date.now() / 1000)) return null;
  return parsed.secret;
};

const issueTokenPair = async (user: DemoUser) => {
  const nowSeconds = Math.floor(Date.now() / 1000);
  const base = {
    sub: user.id,
    username: user.username,
    full_name: user.full_name,
    email: user.email,
    role_id: user.role_id,
  };
  const accessToken = await buildToken({ ...base, typ: 'access', exp: nowSeconds + ACCESS_TOKEN_TTL_SECONDS });
  const refreshToken = await buildToken({ ...base, typ: 'refresh', exp: nowSeconds + REFRESH_TOKEN_TTL_SECONDS });
  return { accessToken, refreshToken };
};

const payloadToUser = (payload: DemoTokenPayload): DemoUser => ({
  id: payload.sub,
  username: payload.username,
  full_name: payload.full_name,
  email: payload.email,
  role_id: payload.role_id,
});

export const getOrCreateSession = (request: Request) => {
  pruneExpiredSessions();
  const cookies = parseCookies(request.headers.get('cookie'));
  const existingId = cookies[SESSION_COOKIE];
  const existingSession = existingId ? sessionStore.get(existingId) : null;

  if (existingSession) {
    existingSession.updatedAt = Date.now();
    return {
      session: existingSession,
      responseHeaders: new Headers(),
    };
  }

  const id = crypto.randomUUID();
  const session = cloneSessionState(id);
  sessionStore.set(id, session);

  const responseHeaders = new Headers();
  responseHeaders.append('set-cookie', buildSessionCookie(id));

  return { session, responseHeaders };
};

export const withSessionHeaders = (response: Response, sessionHeaders: Headers): Response => {
  let hasHeaders = false;
  sessionHeaders.forEach(() => {
    hasHeaders = true;
  });
  if (!hasHeaders) {
    return response;
  }

  const headers = new Headers(response.headers);
  sessionHeaders.forEach((value, key) => {
    headers.append(key, value);
  });

  const websocket = (response as Response & { webSocket?: WebSocket }).webSocket;
  if (websocket) {
    return new Response(null, {
      status: response.status,
      statusText: response.statusText,
      headers,
      webSocket: websocket,
    });
  }

  return new Response(response.body, {
    status: response.status,
    statusText: response.statusText,
    headers,
  });
};

export const loginAsDemoUser = async (session: DemoSession, identifier: string, password: string) => {
  const user = verifyDemoLogin(identifier, password);
  if (!user) return false;
  const tokens = await issueTokenPair(user);
  session.currentUser = user;
  session.accessToken = tokens.accessToken;
  session.refreshToken = tokens.refreshToken;
  bindAuthSessionsToUser(session, user.id);
  session.updatedAt = Date.now();
  return true;
};

export const getAuthorizedUser = async (request: Request, session: DemoSession): Promise<DemoUser | null> => {
  const header = request.headers.get('authorization');
  if (!header?.startsWith('Bearer ')) {
    return session.currentUser;
  }
  const payload = await parseAndVerifyToken(header.slice('Bearer '.length), 'access');
  if (!payload) return null;
  const persisted = getDemoUserById(payload.sub);
  const user = persisted ? payloadToUser({ ...payload, role_id: persisted.role_id, full_name: persisted.full_name, email: persisted.email ?? '' }) : payloadToUser(payload);
  session.currentUser = user;
  session.accessToken = header.slice('Bearer '.length);
  bindAuthSessionsToUser(session, user.id);
  session.updatedAt = Date.now();
  return user;
};

export const isAuthorized = async (request: Request, session: DemoSession): Promise<boolean> => {
  return (await getAuthorizedUser(request, session)) !== null;
};

export const refreshAccessToken = async (session: DemoSession, refreshToken: string) => {
  const payload = await parseAndVerifyToken(refreshToken, 'refresh');
  if (!payload) return null;
  const persisted = getDemoUserById(payload.sub);
  if (!persisted || persisted.is_deleted || persisted.status !== 'active') return null;
  const user = payloadToUser({ ...payload, role_id: persisted.role_id, full_name: persisted.full_name, email: persisted.email ?? '' });
  const tokens = await issueTokenPair(user);
  session.currentUser = user;
  session.accessToken = tokens.accessToken;
  session.refreshToken = tokens.refreshToken;
  bindAuthSessionsToUser(session, user.id);
  session.updatedAt = Date.now();
  return tokens;
};

export const getDefaultDemoCredentials = () => ({
  username: DEMO_ADMIN_USER.username,
  password: 'fileuni888',
});
