export const prerender = false;

import type { APIRoute } from 'astro';
import { type Env } from '../../../lib/auth';
import { verifyResetPasswordToken } from '../../../lib/action-token';
import { hashPassword, generateSalt } from '../../../lib/auth';


export const POST: APIRoute = async ({ request, locals }) => {
  const env = (locals as any).runtime.env as Env;
  const body = (await request.json()) as { token?: string; newPassword?: string };
  const { token, newPassword } = body;

  if (!token || !newPassword) {
    return new Response(JSON.stringify({ error: 'Token and new password are required' }), { status: 400 });
  }

  if (newPassword.length < 8) {
    return new Response(JSON.stringify({ error: 'Password must be at least 8 characters' }), { status: 400 });
  }

  try {
    const verification = await verifyResetPasswordToken(env, token);

    if (!verification.valid) {
      return new Response(JSON.stringify({ error: verification.error }), { status: 400 });
    }

    const { email } = verification.data;

    const user: any = await env.DB.prepare(
      'SELECT id FROM users WHERE email = ? AND deleted_at IS NULL'
    ).bind(email).first();

    if (!user) {
      return new Response(JSON.stringify({ error: 'User not found' }), { status: 404 });
    }

    const salt = generateSalt();
    const hashedPassword = await hashPassword(newPassword, salt);

    await env.DB.prepare(
      'UPDATE users SET password_hash = ?, password_salt = ?, login_attempts = 0, locked_until = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?'
    ).bind(hashedPassword, salt, user.id).run();

    return new Response(JSON.stringify({ message: 'Password reset successfully' }));
  } catch (e: any) {
    console.error('Reset password error:', e);
    return new Response(JSON.stringify({ error: 'An error occurred while resetting password' }), { status: 500 });
  }
};
