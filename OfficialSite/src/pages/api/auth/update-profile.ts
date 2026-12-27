export const prerender = false;

import type { APIRoute } from 'astro';
import {
  getUserIdFromSessionToken,
  hashPassword,
  generateSalt,
  verifyPassword,
  type Env
} from '../../../lib/auth';

type UpdateProfileBody = {
  email?: string;
  password?: string;
  currentPassword?: string;
  security_question?: string;
  security_answer?: string;
};


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  if (!userId) {
    return new Response(JSON.stringify({ error: "Unauthorized" }), { status: 401 });
  }

  const body = (await request.json()) as UpdateProfileBody;
  const { email, password, currentPassword, security_question, security_answer } = body;

  try {

    if (security_question !== undefined || security_answer !== undefined) {
      if (security_question && security_question.length > 255) {
        return new Response(JSON.stringify({ error: "Security question is too long" }), { status: 400 });
      }
      if (security_answer && security_answer.length > 255) {
        return new Response(JSON.stringify({ error: "Security answer is too long" }), { status: 400 });
      }

      const updates: string[] = [];
      const values: any[] = [];

      if (security_question !== undefined) {
        updates.push("security_question = ?");
        values.push(security_question || null);
      }
      if (security_answer !== undefined) {
        updates.push("security_answer = ?");
        values.push(security_answer || null);
      }

      if (updates.length > 0) {
        values.push(userId);
        await env.DB.prepare(
          `UPDATE users SET ${updates.join(", ")}, updated_at = CURRENT_TIMESTAMP WHERE id = ?`
        ).bind(...values).run();
      }
    }


    if (email !== undefined) {

      const currentUser: any = await env.DB.prepare(
        "SELECT email, email_verified FROM users WHERE id = ?"
      ).bind(userId).first();

      if (currentUser?.email_verified === 1 && email !== currentUser.email) {
        return new Response(JSON.stringify({
          error: "Verified email cannot be modified directly. Please use the verification flow. / 已验证的邮箱禁止直接修改，请使用验证流程。"
        }), { status: 403 });
      }

      if (email && email.length > 0) {

        if (!email.includes('@')) {
          return new Response(JSON.stringify({ error: "Invalid email format" }), { status: 400 });
        }


        if (email.length > 255) {
          return new Response(JSON.stringify({ error: "Email is too long" }), { status: 400 });
        }


        const existingEmail: any = await env.DB.prepare(
          "SELECT id FROM users WHERE email = ? AND id != ? AND deleted_at IS NULL"
        ).bind(email, userId).first();

        if (existingEmail) {
          return new Response(JSON.stringify({ error: "Email is already in use" }), { status: 400 });
        }
      }

      await env.DB.prepare(
        "UPDATE users SET email = ?, email_verified = 0, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
      ).bind(email || null, userId).run();
    }


    if (password) {

      if (password.length < 8) {
        return new Response(JSON.stringify({ error: "Password must be at least 8 characters" }), { status: 400 });
      }

      if (password.length > 128) {
        return new Response(JSON.stringify({ error: "Password is too long" }), { status: 400 });
      }


      if (!currentPassword) {
        return new Response(JSON.stringify({ error: "Current password is required to change password" }), { status: 400 });
      }

      const user: any = await env.DB.prepare(
        "SELECT password_hash, password_salt FROM users WHERE id = ?"
      ).bind(userId).first();

      const verifyResult = await verifyPassword(currentPassword, user.password_hash, user.password_salt);

      if (!verifyResult.valid) {
        return new Response(JSON.stringify({ error: "Current password is incorrect" }), { status: 400 });
      }


      const salt = generateSalt();
      const hashedPassword = await hashPassword(password, salt);

      await env.DB.prepare(
        "UPDATE users SET password_hash = ?, password_salt = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
      ).bind(hashedPassword, salt, userId).run();
    }

    return new Response(JSON.stringify({ message: "Profile updated successfully" }));
  } catch (e: any) {
    console.error("Profile update error:", e);
    return new Response(JSON.stringify({ error: "An error occurred while updating profile" }), { status: 500 });
  }
};


export const GET: APIRoute = async ({ locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  if (!userId) {
    return new Response(JSON.stringify({ error: "Unauthorized" }), { status: 401 });
  }

  try {
    const user: any = await env.DB.prepare(
      "SELECT id, username, email, email_verified, role, security_question, created_at FROM users WHERE id = ? AND deleted_at IS NULL"
    ).bind(userId).first();

    if (!user) {
      return new Response(JSON.stringify({ error: "User not found" }), { status: 404 });
    }

    return new Response(JSON.stringify(user));
  } catch (e: any) {
    return new Response(JSON.stringify({ error: "An error occurred" }), { status: 500 });
  }
};
