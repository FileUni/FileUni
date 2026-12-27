export const prerender = false;

import type { APIRoute } from 'astro';
import {
  verifyPassword,
  hashPassword,
  generateSalt,
  createSessionToken,
  checkLoginRateLimit,
  isAccountLocked,
  type Env
} from '../../../lib/auth';
import { getCookieDomain } from '../../../i18n/preferences';

type LoginBody = {
  username?: string;
  password?: string;
};


export const POST: APIRoute = async ({ request, locals, cookies, clientAddress }) => {
  const env = (locals as any).runtime.env as Env;
  const body = (await request.json()) as LoginBody;
  const { username, password } = body;
  const cookieDomain = getCookieDomain(new URL(request.url).hostname);


  const clientIp = clientAddress || 'unknown';


  if (!username || !password) {
    return new Response(JSON.stringify({ error: "Username and password are required" }), { status: 400 });
  }


  const rateCheck = await checkLoginRateLimit(env.DB, clientIp);
  if (!rateCheck.allowed) {
    return new Response(JSON.stringify({
      error: "Too many login attempts. Please try again later.",
      retryAfter: rateCheck.retryAfter
    }), { status: 429 });
  }

  try {

    const user: any = await env.DB.prepare(`
      SELECT id, username, password_hash, password_salt, role,
             login_attempts, locked_until, deleted_at
      FROM users
      WHERE (username = ? OR (email = ? AND email_verified = 1)) AND deleted_at IS NULL
    `).bind(username, username).first();


    if (!user) {
      return new Response(JSON.stringify({ error: "Invalid username or password" }), { status: 401 });
    }


    if (isAccountLocked(user.locked_until)) {
      const lockTime = new Date(user.locked_until).getTime() - Date.now();
      const minutesLeft = Math.ceil(lockTime / 60000);
      return new Response(JSON.stringify({
        error: `Account is temporarily locked. Please try again in ${minutesLeft} minutes.`,
        locked: true
      }), { status: 423 });
    }


    const result = await verifyPassword(password, user.password_hash, user.password_salt);

    if (!result.valid) {

      const newAttempts = (user.login_attempts || 0) + 1;

      if (newAttempts >= 5) {

        const lockUntil = new Date(Date.now() + 15 * 60 * 1000).toISOString();
        await env.DB.prepare(
          "UPDATE users SET login_attempts = ?, locked_until = ? WHERE id = ?"
        ).bind(newAttempts, lockUntil, user.id).run();

        return new Response(JSON.stringify({
          error: "Too many failed attempts. Account locked for 15 minutes.",
          locked: true
        }), { status: 423 });
      }


      await env.DB.prepare(
        "UPDATE users SET login_attempts = ? WHERE id = ?"
      ).bind(newAttempts, user.id).run();

      const attemptsLeft = 5 - newAttempts;
      return new Response(JSON.stringify({
        error: `Invalid username or password. ${attemptsLeft} attempts remaining.`
      }), { status: 401 });
    }


    await env.DB.prepare(
      "UPDATE users SET login_attempts = 0, locked_until = NULL WHERE id = ?"
    ).bind(user.id).run();


    if (result.needsMigration && !user.password_salt) {
      const newSalt = generateSalt();
      const newHash = await hashPassword(password, newSalt);
      await env.DB.prepare(
        "UPDATE users SET password_hash = ?, password_salt = ? WHERE id = ?"
      ).bind(newHash, newSalt, user.id).run();
      console.log(`Migrated password for user ${user.username}`);
    }


    const sessionId = await createSessionToken(env, user.id, user.role);

    cookies.set('auth_token', sessionId, {
      ...(cookieDomain ? { domain: cookieDomain } : {}),
      path: '/',
      httpOnly: true,
      secure: true,
      sameSite: 'lax',
      maxAge: 86400 * 7
    });

    return new Response(JSON.stringify({
      message: "Login successful",
      role: user.role,
      username: user.username
    }));
  } catch (e: any) {
    console.error("Login error:", e);
    return new Response(JSON.stringify({ error: "An error occurred during login" }), { status: 500 });
  }
};
