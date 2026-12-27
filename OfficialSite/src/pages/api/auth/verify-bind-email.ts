export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, type Env } from '../../../lib/auth';
import { verifyBindEmailToken } from '../../../lib/action-token';


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const currentUserId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  const body = (await request.json()) as { token?: string };
  const { token } = body;

  if (!token) {
    return new Response(JSON.stringify({ error: 'Token is required' }), { status: 400 });
  }

  try {
    const verification = await verifyBindEmailToken(env, token);

    if (!verification.valid) {
      return new Response(JSON.stringify({ error: verification.error }), { status: 400 });
    }

    const { email, userId } = verification.data;

    if (currentUserId && currentUserId !== userId) {
      return new Response(JSON.stringify({ error: 'Token does not belong to current session' }), { status: 403 });
    }

    const existingUser: any = await env.DB.prepare(
      'SELECT id FROM users WHERE email = ? AND email_verified = 1 AND id != ? AND deleted_at IS NULL'
    ).bind(email, userId).first();

    if (existingUser) {
      return new Response(JSON.stringify({ error: 'Email is already verified by another user' }), { status: 400 });
    }

    await env.DB.prepare(
      'UPDATE users SET email = ?, email_verified = 1, updated_at = CURRENT_TIMESTAMP WHERE id = ?'
    ).bind(email, userId).run();

    await env.DB.prepare(
      "UPDATE users SET email = NULL, updated_at = CURRENT_TIMESTAMP WHERE email = ? AND email_verified = 0 AND id != ? AND deleted_at IS NULL"
    ).bind(email, userId).run();

    return new Response(JSON.stringify({ message: 'Email verified and bound successfully' }));
  } catch (e: any) {
    console.error('Verify bind email error:', e);
    return new Response(JSON.stringify({ error: 'An error occurred while verifying email' }), { status: 500 });
  }
};
