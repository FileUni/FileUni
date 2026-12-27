const BASE32_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
const BACKUP_CODE_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';

const base32Encode = (bytes: Uint8Array): string => {
  let bits = 0;
  let value = 0;
  let output = '';
  for (const byte of bytes) {
    value = (value << 8) | byte;
    bits += 8;
    while (bits >= 5) {
      output += BASE32_ALPHABET[(value >>> (bits - 5)) & 31];
      bits -= 5;
    }
  }
  if (bits > 0) {
    output += BASE32_ALPHABET[(value << (5 - bits)) & 31];
  }
  return output;
};

const base32Decode = (input: string): Uint8Array<ArrayBuffer> => {
  const normalized = input.toUpperCase().replace(/[\s=-]/g, '');
  const bytes: number[] = [];
  let bits = 0;
  let value = 0;
  for (const char of normalized) {
    const index = BASE32_ALPHABET.indexOf(char);
    if (index === -1) continue;
    value = (value << 5) | index;
    bits += 5;
    if (bits >= 8) {
      bytes.push((value >>> (bits - 8)) & 255);
      bits -= 8;
    }
  }
  return new Uint8Array(bytes);
};

export const createTotpSecret = (): string => {
  const bytes = new Uint8Array(20);
  crypto.getRandomValues(bytes);
  return base32Encode(bytes);
};

export const buildOtpauthUrl = (username: string, secret: string): string => {
  const label = encodeURIComponent(`FileUni Demo:${username}`);
  const params = new URLSearchParams({
    secret,
    issuer: 'FileUni Demo',
    algorithm: 'SHA1',
    digits: '6',
    period: '30',
  });
  return `otpauth://totp/${label}?${params.toString()}`;
};

const totpCodeForCounter = async (secret: string, counter: number): Promise<string> => {
  const key = await crypto.subtle.importKey(
    'raw',
    base32Decode(secret),
    { name: 'HMAC', hash: 'SHA-1' },
    false,
    ['sign'],
  );
  const message = new Uint8Array(8);
  let remaining = counter;
  for (let index = 7; index >= 0; index -= 1) {
    message[index] = remaining & 255;
    remaining = Math.floor(remaining / 256);
  }
  const signature = new Uint8Array(await crypto.subtle.sign('HMAC', key, message));
  const offset = signature[signature.length - 1] & 15;
  const binary = ((signature[offset] & 127) << 24)
    | ((signature[offset + 1] & 255) << 16)
    | ((signature[offset + 2] & 255) << 8)
    | (signature[offset + 3] & 255);
  return String(binary % 1000000).padStart(6, '0');
};

export const verifyTotpCode = async (secret: string, code: string): Promise<boolean> => {
  const normalized = code.trim().replace(/\s/g, '');
  if (!/^\d{6}$/.test(normalized) || !secret) return false;
  const counter = Math.floor(Date.now() / 30000);
  for (const delta of [-1, 0, 1]) {
    if (await totpCodeForCounter(secret, counter + delta) === normalized) {
      return true;
    }
  }
  return false;
};

export const createBackupCodes = (count = 10): string[] => {
  const codes: string[] = [];
  while (codes.length < count) {
    const bytes = new Uint8Array(8);
    crypto.getRandomValues(bytes);
    const raw = Array.from(bytes, (byte) => BACKUP_CODE_ALPHABET[byte % BACKUP_CODE_ALPHABET.length]).join('');
    const code = `${raw.slice(0, 4)}-${raw.slice(4)}`;
    if (!codes.includes(code)) {
      codes.push(code);
    }
  }
  return codes;
};

export const normalizeBackupCode = (code: string): string => code.trim().toUpperCase().replace(/[\s-]/g, '');
