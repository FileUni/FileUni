export const prerender = false;

import type { APIRoute } from 'astro';
import { checkScopedRateLimit, type Env } from '../../../lib/auth';
import { createResetPasswordToken } from '../../../lib/action-token';
import { buildEmailContext, sendPasswordResetEmail } from '../../../lib/email-sender';

const AUTH_EMAIL_RATE_LIMIT_SCOPE = 'auth_email_send';
const AUTH_EMAIL_RATE_LIMIT_WINDOW_SECONDS = 60;
const AUTH_EMAIL_RATE_LIMIT_MAX_ATTEMPTS = 1;


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const body = (await request.json()) as { email?: string };
  const { email } = body;

  if (!email || !email.includes('@')) {
    return new Response(JSON.stringify({ error: 'Invalid email address' }), { status: 400 });
  }

  const normalizedEmail = email.toLowerCase();
  const emailContext = buildEmailContext(request, cookies.get('lang')?.value);

  const rateCheck = await checkScopedRateLimit(
    env.DB,
    AUTH_EMAIL_RATE_LIMIT_SCOPE,
    normalizedEmail,
    AUTH_EMAIL_RATE_LIMIT_MAX_ATTEMPTS,
    AUTH_EMAIL_RATE_LIMIT_WINDOW_SECONDS,
  );
  if (!rateCheck.allowed) {
    return new Response(JSON.stringify({
      error: 'Please wait before requesting another reset link',
      retryAfter: rateCheck.retryAfter,
    }), { status: 429 });
  }

  try {
    const user: any = await env.DB.prepare(
      'SELECT id FROM users WHERE email = ? AND email_verified = 1 AND deleted_at IS NULL'
    ).bind(normalizedEmail).first();

    if (!user) {
      return new Response(JSON.stringify({ message: 'If an account exists with this email, a reset link has been sent' }));
    }

    const token = await createResetPasswordToken(env, {
      email: normalizedEmail,
      userId: user.id
    });

    const emailResult = await sendPasswordResetEmail(normalizedEmail, token, emailContext);

    if (!emailResult.success) {
      console.error('Failed to send password reset email:', emailResult.error);
      return new Response(JSON.stringify({ error: 'Failed to send reset email' }), { status: 500 });
    }

    return new Response(JSON.stringify({ message: 'If an account exists with this email, a reset link has been sent' }));
  } catch (e: any) {
    console.error('Forgot password error:', e);
    return new Response(JSON.stringify({ error: 'An error occurred' }), { status: 500 });
  }
};
