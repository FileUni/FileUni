export const prerender = false;

import type { APIRoute } from 'astro';
import { checkScopedRateLimit, getUserIdFromSessionToken, type Env } from '../../../lib/auth';
import { createBindEmailToken } from '../../../lib/action-token';
import { buildEmailContext, sendBindEmailLink } from '../../../lib/email-sender';

const AUTH_EMAIL_RATE_LIMIT_SCOPE = 'auth_email_send';
const AUTH_EMAIL_RATE_LIMIT_WINDOW_SECONDS = 60;
const AUTH_EMAIL_RATE_LIMIT_MAX_ATTEMPTS = 1;


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  const body = (await request.json()) as { email?: string; type?: string };
  const { email, type } = body;
  const emailContext = buildEmailContext(request, cookies.get('lang')?.value);

  if (!email || !email.includes('@')) {
    return new Response(JSON.stringify({ error: 'Invalid email address' }), { status: 400 });
  }

  const normalizedEmail = email.toLowerCase();

  if (type === 'bind') {
    if (!userId) {
      return new Response(JSON.stringify({ error: 'Unauthorized' }), { status: 401 });
    }

    const rateCheck = await checkScopedRateLimit(
      env.DB,
      AUTH_EMAIL_RATE_LIMIT_SCOPE,
      normalizedEmail,
      AUTH_EMAIL_RATE_LIMIT_MAX_ATTEMPTS,
      AUTH_EMAIL_RATE_LIMIT_WINDOW_SECONDS,
    );
    if (!rateCheck.allowed) {
      return new Response(JSON.stringify({
        error: 'Please wait before sending another verification',
        retryAfter: rateCheck.retryAfter,
      }), { status: 429 });
    }

    try {
      const existingUser: any = await env.DB.prepare(
        'SELECT id FROM users WHERE email = ? AND email_verified = 1 AND deleted_at IS NULL'
      ).bind(normalizedEmail).first();

      if (existingUser) {
        return new Response(JSON.stringify({ error: 'Email is already verified by another user' }), { status: 400 });
      }

      const token = await createBindEmailToken(env, {
        email: normalizedEmail,
        userId: userId
      });

      const emailResult = await sendBindEmailLink(normalizedEmail, token, emailContext);

      if (!emailResult.success) {
        console.error('Failed to send bind email:', emailResult.error);
        return new Response(JSON.stringify({ error: 'Failed to send verification email' }), { status: 500 });
      }

      return new Response(JSON.stringify({ message: 'Verification email sent' }));
    } catch (e: any) {
      console.error('Send verification error:', e);
      return new Response(JSON.stringify({ error: 'An error occurred' }), { status: 500 });
    }
  }

  return new Response(JSON.stringify({ error: 'Invalid verification type' }), { status: 400 });
};
