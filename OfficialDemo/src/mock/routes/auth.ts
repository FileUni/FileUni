import type { DemoClientPasswordRecord, DemoSession, DemoTotpState } from '../session';
import { fail, ok } from '../response';
import { buildOtpauthUrl, createBackupCodes, createTotpSecret, normalizeBackupCode, verifyTotpCode } from '../totp';
import { buildClientPasswordsCookieHeader, buildTotpCookieHeader, buildTotpSetupToken, clearTotpCookieHeader, getAuthorizedUser, getDefaultDemoCredentials, loginAsDemoUser, parseTotpSetupToken, readClientPasswordsCookieState, readTotpCookieState, refreshAccessToken } from '../session';
import { getAdminEntitlements, getDemoUserById, listDemoUsers, toUserResponse, verifyDemoLogin } from '../adminData';

const svgCaptcha = `<svg xmlns="http://www.w3.org/2000/svg" width="160" height="56" viewBox="0 0 160 56"><rect width="160" height="56" fill="#0f172a" rx="8"/><text x="80" y="35" font-size="24" text-anchor="middle" fill="#f8fafc" font-family="monospace">D3MO</text></svg>`;
const captchaBase64 = `data:image/svg+xml;base64,${btoa(svgCaptcha)}`;
const DEMO_VERIFICATION_CODE = '123456';
const DEMO_SECURITY_QUESTION = 'What is the demo recovery word?';
const DEMO_SECURITY_ANSWER = 'fileuni';

const findUserByIdentifier = (identifier: string) => {
  const normalized = identifier.trim().toLowerCase();
  return listDemoUsers('', true).find((record) => {
    return !record.is_deleted
      && record.status === 'active'
      && [
        record.username,
        record.email ?? '',
        record.phone ?? '',
        record.id,
      ].some((value) => value.toLowerCase() === normalized);
  }) ?? null;
};

const issueChallenge = (
  session: DemoSession,
  payload: {
    scene: string;
    target?: string | null;
    target_type: string;
    user_id?: string | null;
  },
) => {
  const token = `verify-${crypto.randomUUID()}`;
  session.verificationChallenges[token] = {
    code: DEMO_VERIFICATION_CODE,
    expires_at: new Date(Date.now() + 10 * 60 * 1000).toISOString(),
    scene: payload.scene,
    target: payload.target ?? null,
    target_type: payload.target_type,
    user_id: payload.user_id ?? null,
  };
  return token;
};

const verifyChallenge = (session: DemoSession, token: string, code: string) => {
  const challenge = session.verificationChallenges[token];
  if (!challenge) return null;
  if (challenge.expires_at < new Date().toISOString()) return null;
  if (challenge.code !== code.trim()) return null;
  delete session.verificationChallenges[token];
  return challenge;
};

const issueResetToken = (session: DemoSession, userId: string) => {
  const token = `reset-${crypto.randomUUID()}`;
  session.passwordResetTokens[token] = {
    user_id: userId,
    expires_at: new Date(Date.now() + 10 * 60 * 1000).toISOString(),
  };
  return token;
};

const buildSessionList = (session: DemoSession, userId: string) => {
  const userSessions = session.authSessions.filter((item) => item.user_id === userId);
  const maxDevices = 3;
  return {
    can_add_more: userSessions.length < maxDevices,
    max_devices: maxDevices,
    total: userSessions.length,
    sessions: userSessions,
  };
};

const buildUserResponse = (session: DemoSession) => {
  const user = session.currentUser;
  if (!user) return null;
  const record = getDemoUserById(user.id);
  if (!record) return null;
  const override = session.profileOverrides[user.id] ?? {};
  return {
    ...toUserResponse(record),
    ...override,
    full_name: override.full_name ?? user.full_name ?? record.full_name,
    email: override.email ?? user.email ?? record.email,
    email_verified: override.email_verified ?? record.email_verified,
    phone_verified: override.phone_verified ?? record.phone_verified,
    security_question: override.security_question ?? DEMO_SECURITY_QUESTION,
    security_answer: override.security_answer ?? DEMO_SECURITY_ANSWER,
    updated_at: override.updated_at ?? record.updated_at,
  };
};

const getTotpState = (session: DemoSession, userId: string): DemoTotpState => {
  session.totpByUser[userId] ??= {
    enabled: false,
    secret: '',
    backupCodes: [],
    pendingSecret: null,
    setupToken: null,
  };
  return session.totpByUser[userId];
};

const verifyTotpOrBackupCode = async (state: DemoTotpState, code: string): Promise<boolean> => {
  if (await verifyTotpCode(state.secret, code)) {
    return true;
  }
  const normalized = normalizeBackupCode(code);
  const index = state.backupCodes.findIndex((item) => normalizeBackupCode(item) === normalized);
  if (index === -1) {
    return false;
  }
  state.backupCodes.splice(index, 1);
  return true;
};

const verifySessionTotp = async (
  session: DemoSession,
  request: Request,
  userId: string,
  body: Record<string, unknown>,
): Promise<boolean> => {
  const state = await resolveTotpState(session, request, userId);
  if (!state.enabled) {
    return true;
  }
  const code = typeof body.totp_code === 'string' ? body.totp_code.trim() : '';
  if (!code) {
    return false;
  }
  if (await verifyTotpCode(state.secret, code)) {
    return true;
  }
  const normalized = normalizeBackupCode(code);
  return state.backupCodes.some((item) => normalizeBackupCode(item) === normalized);
};

const resolveTotpState = async (session: DemoSession, request: Request, userId: string): Promise<DemoTotpState> => {
  const state = getTotpState(session, userId);
  const cookieState = await readTotpCookieState(request);
  if (cookieState && cookieState.userId === userId) {
    state.enabled = true;
    state.secret = cookieState.secret;
    state.backupCodes = [...cookieState.backupCodes];
  }
  return state;
};

const totpCookieInit = async (userId: string, state: DemoTotpState): Promise<ResponseInit> => {
  const header = await buildTotpCookieHeader({ userId, secret: state.secret, backupCodes: state.backupCodes });
  return { headers: { 'set-cookie': header } };
};


const CLIENT_PASSWORD_LIMIT = 50;
const CLIENT_PASSWORD_ALPHABET = 'abcdefghijklmnopqrstuvwxyz234567';

const createDemoClientPassword = (): string => {
  const bytes = new Uint8Array(25);
  crypto.getRandomValues(bytes);
  const chars = [...bytes].map((byte) => CLIENT_PASSWORD_ALPHABET[byte % CLIENT_PASSWORD_ALPHABET.length]);
  const groups: string[] = [];
  for (let index = 0; index < chars.length; index += 5) {
    groups.push(chars.slice(index, index + 5).join(''));
  }
  return groups.join('-');
};

const resolveClientPasswords = async (
  session: DemoSession,
  request: Request,
  userId: string,
): Promise<DemoClientPasswordRecord[]> => {
  const cookieState = await readClientPasswordsCookieState(request);
  if (cookieState && cookieState.userId === userId) {
    session.clientPasswordsByUser[userId] = cookieState.items.map((item) => ({ ...item }));
    return session.clientPasswordsByUser[userId];
  }
  session.clientPasswordsByUser[userId] ??= [
    {
      id: 'demo-client-password-webdav',
      name: 'Demo WebDAV',
      created_at: '2026-04-01T00:00:00.000Z',
      last_used_at: '2026-04-06T14:20:00.000Z',
    },
  ];
  return session.clientPasswordsByUser[userId];
};

const clientPasswordsCookieInit = async (
  userId: string,
  items: DemoClientPasswordRecord[],
): Promise<ResponseInit> => {
  const header = await buildClientPasswordsCookieHeader({ userId, items });
  return { headers: { 'set-cookie': header } };
};

export const handleAuthRequest = async (
  pathname: string,
  request: Request,
  session: DemoSession,
): Promise<Response | null> => {
  if (pathname === '/api/v1/users/public/captcha/policy') {
    return ok({
      require_captcha: false,
      deny_request: false,
      risk_level: 'Low',
      difficulty: 'Easy',
    });
  }

  if (pathname === '/api/v1/users/public/captcha') {
    return ok({
      token: `captcha-${session.id}`,
      image_base64: captchaBase64,
      captcha_type: 'image:svg',
      turnstile_site_key: null,
    });
  }

  if (pathname === '/api/v1/users/public/login') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const identifier = typeof body.username_or_email_or_phone_or_uid === 'string'
      ? body.username_or_email_or_phone_or_uid
      : getDefaultDemoCredentials().username;
    const password = typeof body.password === 'string' ? body.password : '';
    const verifiedUser = verifyDemoLogin(identifier, password);
    let loginTotpState: DemoTotpState | null = null;
    if (verifiedUser) {
      loginTotpState = await resolveTotpState(session, request, verifiedUser.id);
      if (loginTotpState.enabled) {
        const totpCode = typeof body.totp_code === 'string' ? body.totp_code.trim() : '';
        if (!totpCode) {
          return fail(40102, 'Enter the code from your authenticator app.', 'totp_required', { status: 401 });
        }
        if (!await verifyTotpOrBackupCode(loginTotpState, totpCode)) {
          return fail(40103, 'Invalid verification code.', 'totp_invalid', { status: 401 });
        }
      }
    }
    const loggedIn = await loginAsDemoUser(session, identifier, password);
    if (!loggedIn) {
      return fail(40101, 'Invalid demo credentials. Sign in with fileuni / fileuni888.', 'INVALID_CREDENTIALS', { status: 401 });
    }
    const loginInit = verifiedUser && loginTotpState?.enabled
      ? await totpCookieInit(verifiedUser.id, loginTotpState)
      : {};
    return ok({
      user: buildUserResponse(session),
      tokens: {
        access_token: session.accessToken,
        refresh_token: session.refreshToken,
        token_type: 'Bearer',
        expires_in: 3600,
      },
    }, 'OK', loginInit);
  }

  if (pathname === '/api/v1/users/public/refresh-token') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const refreshToken = typeof body.refresh_token === 'string' ? body.refresh_token : '';
    const tokens = await refreshAccessToken(session, refreshToken);
    if (!tokens) {
      return fail(40101, 'Session expired. Please sign in again.', 'SESSION_EXPIRED', { status: 401 });
    }
    return ok({
      tokens: {
        access_token: tokens.accessToken,
        refresh_token: tokens.refreshToken,
        token_type: 'Bearer',
        expires_in: 3600,
      },
    });
  }

  if (pathname === '/api/v1/users/public/sessions/list' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const identifier = typeof body.username_or_email_or_phone_or_uid === 'string'
      ? body.username_or_email_or_phone_or_uid
      : '';
    const password = typeof body.password === 'string' ? body.password : '';
    const user = verifyDemoLogin(identifier, password);
    if (!user) {
      return fail(40101, 'Invalid demo credentials.', 'INVALID_CREDENTIALS', { status: 401 });
    }
    if (!await verifySessionTotp(session, request, user.id, body)) {
      const code = typeof body.totp_code === 'string' ? body.totp_code.trim() : '';
      return code
        ? fail(40103, 'Invalid verification code.', 'totp_invalid', { status: 401 })
        : fail(40102, 'Enter the code from your authenticator app.', 'totp_required', { status: 401 });
    }
    session.authSessions = session.authSessions.map((item) => ({ ...item, user_id: user.id }));
    return ok(buildSessionList(session, user.id));
  }

  if (pathname === '/api/v1/users/public/sessions/delete' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const identifier = typeof body.username_or_email_or_phone_or_uid === 'string'
      ? body.username_or_email_or_phone_or_uid
      : '';
    const password = typeof body.password === 'string' ? body.password : '';
    const sessionId = typeof body.session_id === 'string' ? body.session_id : '';
    const user = verifyDemoLogin(identifier, password);
    if (!user) {
      return fail(40101, 'Invalid demo credentials.', 'INVALID_CREDENTIALS', { status: 401 });
    }
    if (!await verifySessionTotp(session, request, user.id, body)) {
      const code = typeof body.totp_code === 'string' ? body.totp_code.trim() : '';
      return code
        ? fail(40103, 'Invalid verification code.', 'totp_invalid', { status: 401 })
        : fail(40102, 'Enter the code from your authenticator app.', 'totp_required', { status: 401 });
    }
    session.authSessions = session.authSessions.filter((item) => item.id !== sessionId || item.is_current);
    return ok({ success: true });
  }

  if (pathname === '/api/v1/users/public/sessions/delete-all' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const identifier = typeof body.username_or_email_or_phone_or_uid === 'string'
      ? body.username_or_email_or_phone_or_uid
      : '';
    const password = typeof body.password === 'string' ? body.password : '';
    const user = verifyDemoLogin(identifier, password);
    if (!user) {
      return fail(40101, 'Invalid demo credentials.', 'INVALID_CREDENTIALS', { status: 401 });
    }
    if (!await verifySessionTotp(session, request, user.id, body)) {
      const code = typeof body.totp_code === 'string' ? body.totp_code.trim() : '';
      return code
        ? fail(40103, 'Invalid verification code.', 'totp_invalid', { status: 401 })
        : fail(40102, 'Enter the code from your authenticator app.', 'totp_required', { status: 401 });
    }
    session.authSessions = session.authSessions.filter((item) => item.is_current);
    session.authSessions = session.authSessions.map((item) => ({ ...item, user_id: user.id }));
    return ok({ success: true });
  }

  if (pathname === '/api/v1/users/public/send-code' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const target = typeof body.target === 'string' ? body.target.trim() : '';
    const targetType = typeof body.target_type === 'string' ? body.target_type : 'email';
    const scene = typeof body.scene === 'string' ? body.scene : 'demo';
    const userId = typeof body.user_id === 'string' ? body.user_id : null;
    const token = issueChallenge(session, {
      scene,
      target,
      target_type: targetType,
      user_id: userId,
    });
    return ok({
      token,
      target: target || null,
    });
  }

  const verifyContactMatch = pathname.match(/^\/api\/v1\/users\/public\/([^/]+)\/(verify-email|verify-phone)$/);
  if (verifyContactMatch && request.method === 'POST') {
    const userId = verifyContactMatch[1] ?? '';
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const token = typeof body.token === 'string' ? body.token : '';
    const code = typeof body.code === 'string' ? body.code : '';
    const challenge = verifyChallenge(session, token, code);
    if (!challenge || challenge.user_id !== userId) {
      return fail(40023, 'Verification code is invalid or expired.', 'INVALID_VERIFICATION_CODE', { status: 400 });
    }
    const isEmail = verifyContactMatch[2] === 'verify-email';
    const override = session.profileOverrides[userId] ?? {};
    session.profileOverrides[userId] = {
      ...override,
      ...(isEmail ? { email: challenge.target ?? override.email ?? '' } : { phone: challenge.target ?? override.phone ?? '' }),
      ...(isEmail ? { email_verified: true } : { phone_verified: true }),
      updated_at: new Date().toISOString(),
    };
    if (session.currentUser?.id === userId) {
      session.currentUser = {
        ...session.currentUser,
        ...(isEmail ? { email: challenge.target ?? session.currentUser.email } : {}),
      };
    }
    return ok(isEmail
      ? { email: challenge.target ?? null }
      : { phone: challenge.target ?? null });
  }

  if (pathname === '/api/v1/users/public/forgot-password/options' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const identifier = typeof body.username_or_email_or_phone_or_uid === 'string'
      ? body.username_or_email_or_phone_or_uid
      : '';
    const user = findUserByIdentifier(identifier);
    if (!user) {
      return fail(40404, 'Demo account not found.', 'USER_NOT_FOUND', { status: 404 });
    }
    const override = session.profileOverrides[user.id] ?? {};
    return ok({
      user_id: user.id,
      username: user.username,
      email: override.email ?? user.email ?? undefined,
      phone: override.phone ?? user.phone ?? undefined,
      has_security_question: true,
      security_question: override.security_question ?? DEMO_SECURITY_QUESTION,
    });
  }

  if (pathname === '/api/v1/users/public/forgot-password/verify-security' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const identifier = typeof body.username_or_email_or_phone_or_uid === 'string'
      ? body.username_or_email_or_phone_or_uid
      : '';
    const answer = typeof body.security_answer === 'string' ? body.security_answer.trim().toLowerCase() : '';
    const user = findUserByIdentifier(identifier);
    if (!user || answer !== DEMO_SECURITY_ANSWER) {
      return fail(40024, 'Security answer is invalid.', 'INVALID_SECURITY_ANSWER', { status: 400 });
    }
    const token = issueResetToken(session, user.id);
    return ok({
      success: true,
      user_id: user.id,
      message: 'Security answer accepted in OfficialDemo.',
      token,
    });
  }

  if (pathname === '/api/v1/users/public/forgot-password/verify-code' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const token = typeof body.token === 'string' ? body.token : '';
    const code = typeof body.code === 'string' ? body.code : '';
    const challenge = verifyChallenge(session, token, code);
    if (!challenge || !challenge.user_id) {
      return fail(40023, 'Verification code is invalid or expired.', 'INVALID_VERIFICATION_CODE', { status: 400 });
    }
    return ok({
      token: issueResetToken(session, challenge.user_id),
    });
  }

  if (pathname === '/api/v1/users/public/reset-password-by-security' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const identifier = typeof body.username_or_email_or_phone_or_uid === 'string'
      ? body.username_or_email_or_phone_or_uid
      : '';
    const answer = typeof body.security_answer === 'string' ? body.security_answer.trim().toLowerCase() : '';
    const newPassword = typeof body.new_password === 'string' ? body.new_password : '';
    const user = findUserByIdentifier(identifier);
    if (!user || answer !== DEMO_SECURITY_ANSWER || newPassword.length < 6) {
      return fail(40025, 'Password reset request is invalid.', 'INVALID_PASSWORD_RESET', { status: 400 });
    }
    return ok({ success: true });
  }

  if (pathname === '/api/v1/users/public/forgot-password/reset' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const token = typeof body.token === 'string' ? body.token : '';
    const newPassword = typeof body.new_password === 'string' ? body.new_password : '';
    const reset = session.passwordResetTokens[token];
    if (!reset || reset.expires_at < new Date().toISOString() || newPassword.length < 6) {
      return fail(40025, 'Password reset request is invalid.', 'INVALID_PASSWORD_RESET', { status: 400 });
    }
    delete session.passwordResetTokens[token];
    return ok({ success: true });
  }

  if (pathname === '/api/v1/users/public/register' && request.method === 'POST') {
    return fail(40308, 'Registration is disabled in the official demo.', 'DEMO_REGISTRATION_DISABLED', { status: 403 });
  }

  if (pathname === '/api/v1/users/auth/me') {
    await getAuthorizedUser(request, session);
    const user = buildUserResponse(session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    return ok(user);
  }

  if (pathname === '/api/v1/users/auth/me/entitlements') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    return ok(getAdminEntitlements(user));
  }

  if (pathname === '/api/v1/users/auth/sessions' && request.method === 'GET') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    return ok(buildSessionList(session, user.id));
  }

  const sessionDeleteMatch = pathname.match(/^\/api\/v1\/users\/auth\/sessions\/([^/]+)$/);
  if (sessionDeleteMatch && request.method === 'DELETE') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const sessionId = sessionDeleteMatch[1] ?? '';
    const target = session.authSessions.find((item) => item.id === sessionId && item.user_id === user.id);
    if (!target) {
      return fail(40404, 'Session not found.', 'SESSION_NOT_FOUND', { status: 404 });
    }
    if (target.is_current) {
      return fail(40021, 'The current demo browser session cannot be removed.', 'CURRENT_SESSION_PROTECTED', { status: 400 });
    }
    session.authSessions = session.authSessions.filter((item) => item.id !== sessionId);
    return ok({ success: true, session_id: sessionId });
  }

  if (pathname === '/api/v1/users/auth/sessions/batch-delete' && request.method === 'POST') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const sessionIds = Array.isArray(body.session_ids)
      ? body.session_ids.filter((item): item is string => typeof item === 'string')
      : [];
    session.authSessions = session.authSessions.filter((item) => {
      if (item.user_id !== user.id) return true;
      if (item.is_current) return true;
      return !sessionIds.includes(item.id);
    });
    return ok({ success: true, removed: sessionIds.length });
  }

  const profileMatch = pathname.match(/^\/api\/v1\/users\/auth\/([^/]+)\/profile$/);
  if (profileMatch && request.method === 'PUT') {
    const user = await getAuthorizedUser(request, session);
    if (!user || profileMatch[1] !== user.id) {
      return fail(40301, 'You can only edit the active demo account.', 'FORBIDDEN', { status: 403 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const current = session.profileOverrides[user.id] ?? {};
    const updatedAt = new Date().toISOString();
    session.profileOverrides[user.id] = {
      ...current,
      ...(typeof body.full_name === 'string' ? { full_name: body.full_name } : {}),
      ...(typeof body.nickname === 'string' ? { nickname: body.nickname } : {}),
      ...(typeof body.bio === 'string' ? { bio: body.bio } : {}),
      ...(typeof body.email === 'string' ? { email: body.email } : {}),
      ...(typeof body.phone === 'string' ? { phone: body.phone } : {}),
      ...(Array.isArray(body.other_phones)
        ? { other_phones: body.other_phones.filter((item): item is string => typeof item === 'string') }
        : {}),
      updated_at: updatedAt,
    };
    session.currentUser = {
      ...user,
      full_name: session.profileOverrides[user.id].full_name ?? user.full_name,
      email: session.profileOverrides[user.id].email ?? user.email,
    };
    return ok(buildUserResponse(session));
  }

  const passwordMatch = pathname.match(/^\/api\/v1\/users\/auth\/([^/]+)\/change-password$/);
  if (passwordMatch && request.method === 'POST') {
    const user = await getAuthorizedUser(request, session);
    if (!user || passwordMatch[1] !== user.id) {
      return fail(40301, 'You can only update the active demo account password.', 'FORBIDDEN', { status: 403 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const newPassword = typeof body.new_password === 'string' ? body.new_password : '';
    if (newPassword.length < 6) {
      return fail(40022, 'Password must be at least 6 characters long.', 'PASSWORD_TOO_SHORT', { status: 400 });
    }
    return ok({
      success: true,
      message: 'Password updated in the current OfficialDemo session.',
    });
  }

  if (pathname === '/api/v1/users/me/totp/status' && request.method === 'GET') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const state = await resolveTotpState(session, request, user.id);
    return ok({
      enabled: state.enabled,
      backup_remaining: state.enabled ? state.backupCodes.length : 0,
    });
  }

  if (pathname === '/api/v1/users/me/totp/begin' && request.method === 'POST') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const password = typeof body.password === 'string' ? body.password : '';
    if (!verifyDemoLogin(user.username, password)) {
      return fail(40101, 'Current password is incorrect.', 'INVALID_CREDENTIALS', { status: 401 });
    }
    const state = await resolveTotpState(session, request, user.id);
    if (state.enabled) {
      return fail(40026, 'Two-factor authentication is already enabled.', 'TOTP_ALREADY_ENABLED', { status: 400 });
    }
    state.pendingSecret = createTotpSecret();
    state.setupToken = await buildTotpSetupToken(user.id, state.pendingSecret);
    return ok({
      secret: state.pendingSecret,
      otpauth_url: buildOtpauthUrl(user.username, state.pendingSecret),
      setup_token: state.setupToken,
    });
  }

  if (pathname === '/api/v1/users/me/totp/confirm' && request.method === 'POST') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const setupToken = typeof body.setup_token === 'string' ? body.setup_token : '';
    const code = typeof body.code === 'string' ? body.code : '';
    const state = await resolveTotpState(session, request, user.id);
    const pendingSecret = await parseTotpSetupToken(setupToken, user.id)
      ?? (state.pendingSecret && setupToken === state.setupToken ? state.pendingSecret : null);
    if (!pendingSecret) {
      return fail(40027, 'Setup session expired. Start again.', 'TOTP_SETUP_EXPIRED', { status: 400 });
    }
    if (!await verifyTotpCode(pendingSecret, code)) {
      return fail(40028, 'Invalid verification code.', 'totp_invalid', { status: 400 });
    }
    state.enabled = true;
    state.secret = pendingSecret;
    state.pendingSecret = null;
    state.setupToken = null;
    state.backupCodes = createBackupCodes();
    return ok({ backup_codes: state.backupCodes }, 'OK', await totpCookieInit(user.id, state));
  }

  if (pathname === '/api/v1/users/me/totp/disable' && request.method === 'POST') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const code = typeof body.code === 'string' ? body.code : '';
    const state = await resolveTotpState(session, request, user.id);
    if (!state.enabled || !await verifyTotpOrBackupCode(state, code)) {
      return fail(40028, 'Invalid verification code.', 'totp_invalid', { status: 400 });
    }
    state.enabled = false;
    state.secret = '';
    state.backupCodes = [];
    state.pendingSecret = null;
    state.setupToken = null;
    return ok({ success: true }, 'OK', { headers: { 'set-cookie': clearTotpCookieHeader() } });
  }

  if (pathname === '/api/v1/users/me/totp/regenerate' && request.method === 'POST') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const code = typeof body.code === 'string' ? body.code : '';
    const state = await resolveTotpState(session, request, user.id);
    if (!state.enabled || !await verifyTotpOrBackupCode(state, code)) {
      return fail(40028, 'Invalid verification code.', 'totp_invalid', { status: 400 });
    }
    state.backupCodes = createBackupCodes();
    return ok({ backup_codes: state.backupCodes }, 'OK', await totpCookieInit(user.id, state));
  }

  if (pathname === '/api/v1/users/me/client-passwords' && request.method === 'GET') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const items = await resolveClientPasswords(session, request, user.id);
    return ok({ items: items.map((item) => ({ ...item })) });
  }

  if (pathname === '/api/v1/users/me/client-passwords' && request.method === 'POST') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const name = typeof body.name === 'string' ? body.name.trim() : '';
    const password = typeof body.password === 'string' ? body.password : '';
    if (!name || [...name].length > 64 || [...name].some((char) => char.charCodeAt(0) < 32 || char.charCodeAt(0) === 127)) {
      return fail(11013, 'Invalid client password name', 'invalid_client_password_name', { status: 400 });
    }
    if (!verifyDemoLogin(user.username, password)) {
      return fail(11001, 'Invalid password', 'INVALID_PASSWORD', { status: 400 });
    }
    const items = await resolveClientPasswords(session, request, user.id);
    if (items.length >= CLIENT_PASSWORD_LIMIT) {
      return fail(11012, 'Client password limit reached', 'client_password_limit_reached', { status: 400 });
    }
    const created: DemoClientPasswordRecord = {
      id: crypto.randomUUID(),
      name,
      created_at: new Date().toISOString(),
      last_used_at: null,
    };
    items.push(created);
    const init = await clientPasswordsCookieInit(user.id, items);
    return ok(
      { ...created, password: createDemoClientPassword() },
      'OK',
      { headers: { ...init.headers, 'cache-control': 'private, no-store' } },
    );
  }

  const clientPasswordMatch = pathname.match(/^\/api\/v1\/users\/me\/client-passwords\/([^/]+)$/);
  if (clientPasswordMatch && request.method === 'DELETE') {
    const user = await getAuthorizedUser(request, session);
    if (!user) {
      return fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 });
    }
    const items = await resolveClientPasswords(session, request, user.id);
    const id = decodeURIComponent(clientPasswordMatch[1] ?? '');
    const index = items.findIndex((item) => item.id === id);
    if (index === -1) {
      return fail(11011, 'Client password not found', 'client_password_not_found', { status: 404 });
    }
    items.splice(index, 1);
    return ok({}, 'OK', await clientPasswordsCookieInit(user.id, items));
  }

  return null;
};
