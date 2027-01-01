export const ACCOUNT_PASSWORD_PBKDF2_SALT = "fileuni-account-password-v1";
export const ACCOUNT_PASSWORD_PBKDF2_ITERATIONS = 210_000;

const SHA256_K = new Uint32Array([
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);

const SHA256_INITIAL = new Uint32Array([
  0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
  0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
]);

const wordAt = (words: Uint32Array, index: number): number => words[index] ?? 0;

const compress = (state: Uint32Array, blockWords: Uint32Array, schedule: Uint32Array): Uint32Array => {
  schedule.set(blockWords);
  for (let i = 16; i < 64; i++) {
    const x = wordAt(schedule, i - 15);
    const y = wordAt(schedule, i - 2);
    const s0 = ((x >>> 7) | (x << 25)) ^ ((x >>> 18) | (x << 14)) ^ (x >>> 3);
    const s1 = ((y >>> 17) | (y << 15)) ^ ((y >>> 19) | (y << 13)) ^ (y >>> 10);
    schedule[i] = (wordAt(schedule, i - 16) + s0 + wordAt(schedule, i - 7) + s1) | 0;
  }
  let a = wordAt(state, 0) | 0;
  let b = wordAt(state, 1) | 0;
  let c = wordAt(state, 2) | 0;
  let d = wordAt(state, 3) | 0;
  let e = wordAt(state, 4) | 0;
  let f = wordAt(state, 5) | 0;
  let g = wordAt(state, 6) | 0;
  let h = wordAt(state, 7) | 0;
  for (let i = 0; i < 64; i++) {
    const s1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
    const ch = (e & f) ^ (~e & g);
    const t1 = (h + s1 + ch + wordAt(SHA256_K, i) + wordAt(schedule, i)) | 0;
    const s0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
    const maj = (a & b) ^ (a & c) ^ (b & c);
    const t2 = (s0 + maj) | 0;
    h = g;
    g = f;
    f = e;
    e = (d + t1) | 0;
    d = c;
    c = b;
    b = a;
    a = (t1 + t2) | 0;
  }
  const out = new Uint32Array(8);
  out[0] = (wordAt(state, 0) + a) | 0;
  out[1] = (wordAt(state, 1) + b) | 0;
  out[2] = (wordAt(state, 2) + c) | 0;
  out[3] = (wordAt(state, 3) + d) | 0;
  out[4] = (wordAt(state, 4) + e) | 0;
  out[5] = (wordAt(state, 5) + f) | 0;
  out[6] = (wordAt(state, 6) + g) | 0;
  out[7] = (wordAt(state, 7) + h) | 0;
  return out;
};

const bytesToWords = (bytes: Uint8Array): Uint32Array => {
  const words = new Uint32Array(16);
  for (let i = 0; i < 16; i++) {
    const p = i * 4;
    words[i] = (((bytes[p] ?? 0) << 24) | ((bytes[p + 1] ?? 0) << 16) | ((bytes[p + 2] ?? 0) << 8) | (bytes[p + 3] ?? 0)) >>> 0;
  }
  return words;
};

const sha256Words = (data: Uint8Array, schedule: Uint32Array): Uint32Array => {
  let state: Uint32Array = new Uint32Array(SHA256_INITIAL);
  const bitLength = data.length * 8;
  const paddedLength = Math.ceil((data.length + 9) / 64) * 64;
  const padded = new Uint8Array(paddedLength);
  padded.set(data);
  padded[data.length] = 0x80;
  const view = new DataView(padded.buffer);
  view.setUint32(paddedLength - 4, bitLength >>> 0);
  view.setUint32(paddedLength - 8, Math.floor(bitLength / 4294967296));
  for (let offset = 0; offset < paddedLength; offset += 64) {
    state = compress(state, bytesToWords(padded.subarray(offset, offset + 64)), schedule);
  }
  return state;
};

const wordsToBytes = (words: Uint32Array): Uint8Array => {
  const out = new Uint8Array(32);
  const view = new DataView(out.buffer);
  for (let i = 0; i < 8; i++) {
    view.setUint32(i * 4, wordAt(words, i));
  }
  return out;
};

const tailWords = (digestWords: Uint32Array): Uint32Array => {
  const words = new Uint32Array(16);
  words.set(digestWords);
  words[8] = 0x80000000;
  words[15] = 768;
  return words;
};

const yieldToMainThread = (): Promise<void> =>
  new Promise((resolve) => {
    setTimeout(resolve, 0);
  });

const hashAccountPasswordPureJs = async (password: string): Promise<string> => {
  const encoder = new TextEncoder();
  const schedule = new Uint32Array(64);
  let key: Uint8Array = encoder.encode(password);
  if (key.length > 64) {
    key = wordsToBytes(sha256Words(key, schedule));
  }
  const ipad = new Uint8Array(64);
  const opad = new Uint8Array(64);
  for (let i = 0; i < 64; i++) {
    const byte = i < key.length ? (key[i] ?? 0) : 0;
    ipad[i] = byte ^ 0x36;
    opad[i] = byte ^ 0x5c;
  }
  const innerState = compress(new Uint32Array(SHA256_INITIAL), bytesToWords(ipad), schedule);
  const outerState = compress(new Uint32Array(SHA256_INITIAL), bytesToWords(opad), schedule);
  const salt = encoder.encode(ACCOUNT_PASSWORD_PBKDF2_SALT);
  const firstBlock = new Uint8Array(64);
  firstBlock.set(salt);
  firstBlock[salt.length + 3] = 1;
  firstBlock[salt.length + 4] = 0x80;
  const firstView = new DataView(firstBlock.buffer);
  firstView.setUint32(60, (64 + salt.length + 4) * 8);
  let u = compress(outerState, tailWords(compress(innerState, bytesToWords(firstBlock), schedule)), schedule);
  const result = new Uint32Array(u);
  for (let i = 1; i < ACCOUNT_PASSWORD_PBKDF2_ITERATIONS; i++) {
    u = compress(outerState, tailWords(compress(innerState, tailWords(u), schedule)), schedule);
    for (let j = 0; j < 8; j++) {
      result[j] = (wordAt(result, j) ^ wordAt(u, j)) >>> 0;
    }
    if (i % 16384 === 0) {
      await yieldToMainThread();
    }
  }
  return Array.from(result, (word) => word.toString(16).padStart(8, "0")).join("");
};

export const hashAccountPassword = async (password: string): Promise<string> => {
  const subtle = globalThis.crypto?.subtle;
  if (subtle) {
    try {
      const encoder = new TextEncoder();
      const key = await subtle.importKey("raw", encoder.encode(password), "PBKDF2", false, ["deriveBits"]);
      const bits = await subtle.deriveBits(
        {
          name: "PBKDF2",
          hash: "SHA-256",
          salt: encoder.encode(ACCOUNT_PASSWORD_PBKDF2_SALT),
          iterations: ACCOUNT_PASSWORD_PBKDF2_ITERATIONS,
        },
        key,
        256,
      );
      return Array.from(new Uint8Array(bits), (byte) => byte.toString(16).padStart(2, "0")).join("");
    } catch {
      return hashAccountPasswordPureJs(password);
    }
  }
  return hashAccountPasswordPureJs(password);
};
