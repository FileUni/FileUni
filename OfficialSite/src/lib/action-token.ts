import type { Env } from './auth';

type ActionTokenType = 'reset_password' | 'bind_email';

interface ActionTokenPayload {
  typ: ActionTokenType;
  email: string;
  uid?: number;
  iat: number;
  exp: number;
}

export const ACTION_TOKEN_TTL_SECONDS = 15 * 60;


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


function getJwtSecret(env: Env): string {
  const secret = env.JWT_SECRET || env.PRIVATE_KEY;
  if (!secret || !secret.trim()) {
    throw new Error('Missing JWT secret');
  }
  return secret;
}


async function signJwt(payload: ActionTokenPayload, secret: string): Promise<string> {
  const header = { alg: 'HS256', typ: 'JWT' };
  const encodedHeader = encodeBase64Url(JSON.stringify(header));
  const encodedPayload = encodeBase64Url(JSON.stringify(payload));
  const data = `${encodedHeader}.${encodedPayload}`;

  const key = await importSigningKey(secret);
  const signature = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(data));
  const encodedSignature = encodeBase64Url(String.fromCharCode(...new Uint8Array(signature)));
  return `${data}.${encodedSignature}`;
}


async function verifyJwtSignature(token: string, secret: string): Promise<ActionTokenPayload | null> {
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

  const payload = JSON.parse(decodeBase64Url(encodedPayload)) as ActionTokenPayload;
  if (!payload || !payload.typ || !payload.email || typeof payload.exp !== 'number') {
    return null;
  }

  if (payload.exp <= Math.floor(Date.now() / 1000)) {
    return null;
  }

  return payload;
}

export interface CreateResetPasswordTokenOptions {
  email: string;
  userId?: number;
}

export interface CreateBindEmailTokenOptions {
  email: string;
  userId: number;
}

export interface VerifiedResetPasswordToken {
  email: string;
  userId?: number;
}

export interface VerifiedBindEmailToken {
  email: string;
  userId: number;
}


export async function createResetPasswordToken(
  env: Env,
  options: CreateResetPasswordTokenOptions
): Promise<string> {
  const now = Math.floor(Date.now() / 1000);
  const payload: ActionTokenPayload = {
    typ: 'reset_password',
    email: options.email.toLowerCase(),
    ...(options.userId !== undefined ? { uid: options.userId } : {}),
    iat: now,
    exp: now + ACTION_TOKEN_TTL_SECONDS,
  };

  return signJwt(payload, getJwtSecret(env));
}


export async function createBindEmailToken(
  env: Env,
  options: CreateBindEmailTokenOptions
): Promise<string> {
  const now = Math.floor(Date.now() / 1000);
  const payload: ActionTokenPayload = {
    typ: 'bind_email',
    email: options.email.toLowerCase(),
    uid: options.userId,
    iat: now,
    exp: now + ACTION_TOKEN_TTL_SECONDS,
  };

  return signJwt(payload, getJwtSecret(env));
}


export async function verifyResetPasswordToken(
  env: Env,
  token: string
): Promise<{ valid: true; data: VerifiedResetPasswordToken } | { valid: false; error: string }> {
  const payload = await verifyJwtSignature(token, getJwtSecret(env));

  if (!payload) {
    return { valid: false, error: 'Invalid or expired token / 令牌无效或已过期' };
  }

  if (payload.typ !== 'reset_password') {
    return { valid: false, error: 'Invalid token type / 令牌类型错误' };
  }

  return {
    valid: true,
    data: {
      email: payload.email,
      ...(payload.uid !== undefined ? { userId: payload.uid } : {}),
    },
  };
}


export async function verifyBindEmailToken(
  env: Env,
  token: string
): Promise<{ valid: true; data: VerifiedBindEmailToken } | { valid: false; error: string }> {
  const payload = await verifyJwtSignature(token, getJwtSecret(env));

  if (!payload) {
    return { valid: false, error: 'Invalid or expired token / 令牌无效或已过期' };
  }

  if (payload.typ !== 'bind_email') {
    return { valid: false, error: 'Invalid token type / 令牌类型错误' };
  }

  if (!payload.uid) {
    return { valid: false, error: 'Invalid token: missing user ID / 令牌无效：缺少用户ID' };
  }

  return {
    valid: true,
    data: {
      email: payload.email,
      userId: payload.uid,
    },
  };
}


export function getActionTokenExpiry(token: string): number | null {
  const parts = token.split('.');
  if (parts.length !== 3) {
    return null;
  }

  try {
    const rawPayload = parts[1];
    if (!rawPayload) {
      return null;
    }
    const payload = JSON.parse(decodeBase64Url(rawPayload)) as Partial<ActionTokenPayload>;
    return typeof payload.exp === 'number' ? payload.exp : null;
  } catch {
    return null;
  }
}
