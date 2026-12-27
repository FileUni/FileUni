export interface Env {
  DB: D1Database;
  R2: R2Bucket;
  PRIVATE_KEY?: string;
  JWT_SECRET?: string;
  REQUIRE_VERIFIED_EMAIL_FOR_FEEDBACK?: string;
  R2_PATH_PREFIX?: string;
}

interface SessionPayload {
  uid: number;
  role: string;
  iat: number;
  exp: number;
}

const MAX_LOGIN_ATTEMPTS = 5;
const LOCKOUT_DURATION = 15 * 60;
const LOGIN_RATE_LIMIT_WINDOW = 60;
const LOGIN_RATE_LIMIT_MAX = 5;
const REGISTER_RATE_LIMIT_WINDOW = 3600;
const REGISTER_RATE_LIMIT_MAX = 3;
const SESSION_TOKEN_TTL = 86400 * 7;


function getJwtSecret(env: Env): string {
  const secret = env.JWT_SECRET || env.PRIVATE_KEY;
  if (!secret || !secret.trim()) {
    throw new Error('Missing JWT secret');
  }
  return secret;
}


function encodeBase64Url(input: string): string {
return btoa(input).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
}


function decodeBase64Url(input: string): string {
  const normalized = input.replace(/-/g, '+').replace(/_/g, '/');
  const padding = normalized.length % 4 === 0 ? '' : '='.repeat(4 - (normalized.length % 4));
  return atob(normalized + padding);
}


async function importSigningKey(secret: string): Promise<CryptoKey> {
  return crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(secret),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign', 'verify']
  );
}


async function signJwt(payload: SessionPayload, secret: string): Promise<string> {
  const header = { alg: 'HS256', typ: 'JWT' };
  const encodedHeader = encodeBase64Url(JSON.stringify(header));
  const encodedPayload = encodeBase64Url(JSON.stringify(payload));
  const data = `${encodedHeader}.${encodedPayload}`;

  const key = await importSigningKey(secret);
  const signature = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(data));
  const encodedSignature = encodeBase64Url(String.fromCharCode(...new Uint8Array(signature)));
  return `${data}.${encodedSignature}`;
}


async function verifyJwt(token: string, secret: string): Promise<SessionPayload | null> {
  const parts = token.split('.');
  if (parts.length !== 3) {
    return null;
  }

  const [encodedHeader, encodedPayload, encodedSignature] = parts as [string, string, string];
  const data = `${encodedHeader}.${encodedPayload}`;

  const key = await importSigningKey(secret);
  const signatureBytes = Uint8Array.from(decodeBase64Url(encodedSignature), (char) => char.charCodeAt(0));
  const isValid = await crypto.subtle.verify('HMAC', key, signatureBytes, new TextEncoder().encode(data));

  if (!isValid) {
    return null;
  }

  const payload = JSON.parse(decodeBase64Url(encodedPayload)) as SessionPayload;
  if (!payload || typeof payload.uid !== 'number' || typeof payload.exp !== 'number') {
    return null;
  }

  if (payload.exp <= Math.floor(Date.now() / 1000)) {
    return null;
  }

  return payload;
}


export function generateSalt(): string {
  const array = new Uint8Array(16);
  crypto.getRandomValues(array);
  return Array.from(array).map((b) => b.toString(16).padStart(2, '0')).join('');
}


export async function hashPassword(password: string, salt: string): Promise<string> {
  const encoder = new TextEncoder();
  const keyMaterial = await crypto.subtle.importKey(
    'raw',
    encoder.encode(password),
    'PBKDF2',
    false,
    ['deriveBits']
  );

  const derivedBits = await crypto.subtle.deriveBits(
    {
      name: 'PBKDF2',
      salt: encoder.encode(salt),
      iterations: 100000,
      hash: 'SHA-256'
    },
    keyMaterial,
    256
  );

  return Array.from(new Uint8Array(derivedBits)).map((b) => b.toString(16).padStart(2, '0')).join('');
}


export async function hashPasswordLegacy(password: string): Promise<string> {
  const encoder = new TextEncoder();
  const data = encoder.encode(password + 'salt-for-FileUni-legacy');
  const hashBuffer = await crypto.subtle.digest('SHA-256', data);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map((b) => b.toString(16).padStart(2, '0')).join('');
}


async function hashPasswordLegacyOld(password: string): Promise<string> {
  const encoder = new TextEncoder();
  const data = encoder.encode(password + 'salt-for-RS-Core');
  const hashBuffer = await crypto.subtle.digest('SHA-256', data);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map((b) => b.toString(16).padStart(2, '0')).join('');
}


export async function verifyPassword(
  password: string,
  hash: string,
  salt: string | null
): Promise<{ valid: boolean; needsMigration: boolean }> {

  if (salt) {
    const newHash = await hashPassword(password, salt);
    return { valid: newHash === hash, needsMigration: false };
  }


  const legacyHash = await hashPasswordLegacy(password);
  if (legacyHash === hash) {
    return { valid: true, needsMigration: true };
  }


  const oldLegacyHash = await hashPasswordLegacyOld(password);
  if (oldLegacyHash === hash) {
    return { valid: true, needsMigration: true };
  }

  return { valid: false, needsMigration: false };
}


async function consumeRateLimit(
  db: D1Database,
  scope: string,
  keyValue: string,
  maxAttempts: number,
  windowSeconds: number
): Promise<{ allowed: boolean; retryAfter?: number }> {
  const now = Math.floor(Date.now() / 1000);

  await db.prepare(
    'DELETE FROM auth_rate_limits WHERE scope = ? AND key_value = ? AND window_start + window_seconds <= ?'
  ).bind(scope, keyValue, now).run();

  const existing: any = await db.prepare(
    'SELECT attempts, window_start, window_seconds FROM auth_rate_limits WHERE scope = ? AND key_value = ?'
  ).bind(scope, keyValue).first();

  if (!existing) {
    await db.prepare(
      'INSERT INTO auth_rate_limits (scope, key_value, attempts, window_start, window_seconds, updated_at) VALUES (?, ?, 1, ?, ?, CURRENT_TIMESTAMP)'
    ).bind(scope, keyValue, now, windowSeconds).run();
    return { allowed: true };
  }

  const elapsed = now - Number(existing.window_start);
  if (elapsed >= Number(existing.window_seconds)) {
    await db.prepare(
      'UPDATE auth_rate_limits SET attempts = 1, window_start = ?, window_seconds = ?, updated_at = CURRENT_TIMESTAMP WHERE scope = ? AND key_value = ?'
    ).bind(now, windowSeconds, scope, keyValue).run();
    return { allowed: true };
  }

  const attempts = Number(existing.attempts);
  if (attempts >= maxAttempts) {
    return { allowed: false, retryAfter: Math.max(Number(existing.window_seconds) - elapsed, 1) };
  }

  await db.prepare(
    'UPDATE auth_rate_limits SET attempts = attempts + 1, updated_at = CURRENT_TIMESTAMP WHERE scope = ? AND key_value = ?'
  ).bind(scope, keyValue).run();

  return { allowed: true };
}


export async function checkLoginRateLimit(
  db: D1Database,
  ip: string
): Promise<{ allowed: boolean; retryAfter?: number }> {
  return consumeRateLimit(db, 'login', ip || 'unknown', LOGIN_RATE_LIMIT_MAX, LOGIN_RATE_LIMIT_WINDOW);
}


export async function checkRegisterRateLimit(
  db: D1Database,
  ip: string
): Promise<{ allowed: boolean; retryAfter?: number }> {
  return consumeRateLimit(db, 'register', ip || 'unknown', REGISTER_RATE_LIMIT_MAX, REGISTER_RATE_LIMIT_WINDOW);
}


export async function checkScopedRateLimit(
  db: D1Database,
  scope: string,
  keyValue: string,
  maxAttempts: number,
  windowSeconds: number
): Promise<{ allowed: boolean; retryAfter?: number }> {
  return consumeRateLimit(db, scope, keyValue, maxAttempts, windowSeconds);
}


export async function createSessionToken(env: Env, userId: number, role: string): Promise<string> {
  const now = Math.floor(Date.now() / 1000);
  const payload: SessionPayload = {
    uid: userId,
    role,
    iat: now,
    exp: now + SESSION_TOKEN_TTL,
  };

  return signJwt(payload, getJwtSecret(env));
}


export async function getUserIdFromSessionToken(env: Env, sessionToken: string): Promise<number | null> {
  const payload = await verifyJwt(sessionToken, getJwtSecret(env));
  return payload ? payload.uid : null;
}


export function isAccountLocked(lockedUntil: string | null): boolean {
  if (!lockedUntil) {
    return false;
  }
  return new Date(lockedUntil) > new Date();
}

export { LOCKOUT_DURATION, MAX_LOGIN_ATTEMPTS, SESSION_TOKEN_TTL };


export function buildR2Key(env: Env, path: string): string {
  const prefix = env.R2_PATH_PREFIX?.trim();
  if (!prefix) {
    return path;
  }

  const normalizedPrefix = prefix.replace(/\/+$/, '');
  const normalizedPath = path.replace(/^\/+/, '');
  return `${normalizedPrefix}/${normalizedPath}`;
}


export function isUserOwnedR2Path(env: Env, key: string, userId: number, category: 'feedback'): boolean {
  const prefix = env.R2_PATH_PREFIX?.trim()?.replace(/\/+$/, '') || '';
  const basePath = prefix ? `${prefix}/${category}/${userId}` : `${category}/${userId}`;
  return key.startsWith(basePath + '/');
}
