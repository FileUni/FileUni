export const prerender = false;

import type { APIRoute } from 'astro';
import {
  getUserIdFromSessionToken,
  hashPassword,
  generateSalt,
  type Env
} from '../../../../lib/auth';

type AdminUsersUpdateBody = {
  id?: number;
  role?: string;
  action?: string;
  password?: string;
  email?: string;
};


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const adminId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;


  const admin: any = adminId
    ? await env.DB.prepare("SELECT id, role FROM users WHERE id = ? AND deleted_at IS NULL").bind(adminId).first()
    : null;

  if (!admin || admin.role !== 'admin') {
    return new Response(JSON.stringify({ error: "Unauthorized" }), { status: 401 });
  }

  const body = (await request.json()) as AdminUsersUpdateBody;
  const { id, role, action, password, email } = body;

  if (!id) {
    return new Response(JSON.stringify({ error: "User ID is required" }), { status: 400 });
  }


  if (id === adminId && (action === 'delete' || action === 'restore' || role)) {
    return new Response(JSON.stringify({ error: "Cannot modify your own account in this way" }), { status: 400 });
  }

  try {
    switch (action) {
      case 'delete': {

        const targetUser: any = await env.DB.prepare(
          "SELECT id, role FROM users WHERE id = ? AND deleted_at IS NULL"
        ).bind(id).first();

        if (!targetUser) {
          return new Response(JSON.stringify({ error: "User not found or already deleted" }), { status: 404 });
        }

        if (targetUser.role === 'admin') {

          const adminCount: any = await env.DB.prepare(
            "SELECT COUNT(*) as count FROM users WHERE role = 'admin' AND deleted_at IS NULL"
          ).first();

          if (adminCount.count <= 1) {
            return new Response(JSON.stringify({ error: "Cannot delete the last admin account" }), { status: 400 });
          }
        }

        await env.DB.prepare(
          "UPDATE users SET deleted_at = CURRENT_TIMESTAMP WHERE id = ?"
        ).bind(id).run();

        return new Response(JSON.stringify({ message: "User soft deleted successfully" }));
      }

      case 'restore': {

        const result = await env.DB.prepare(
          "UPDATE users SET deleted_at = NULL WHERE id = ? AND deleted_at IS NOT NULL"
        ).bind(id).run();

        if (result.meta.changes === 0) {
          return new Response(JSON.stringify({ error: "User not found or not deleted" }), { status: 404 });
        }

        return new Response(JSON.stringify({ message: "User restored successfully" }));
      }

      case 'reset_password': {
        if (!password || password.length < 8) {
          return new Response(JSON.stringify({ error: "Password must be at least 8 characters" }), { status: 400 });
        }


        const salt = generateSalt();
        const hashedPassword = await hashPassword(password, salt);

        await env.DB.prepare(
          "UPDATE users SET password_hash = ?, password_salt = ?, login_attempts = 0, locked_until = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        ).bind(hashedPassword, salt, id).run();

        return new Response(JSON.stringify({ message: "Password updated successfully" }));
      }

      case 'update_info': {
        if (email && email.length > 0 && !email.includes('@')) {
          return new Response(JSON.stringify({ error: "Invalid email address" }), { status: 400 });
        }

        await env.DB.prepare(
          "UPDATE users SET email = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        ).bind(email || null, id).run();

        return new Response(JSON.stringify({ message: "User info updated" }));
      }

      default: {

        if (!role || !['user', 'admin'].includes(role)) {
          return new Response(JSON.stringify({ error: "Invalid role specified" }), { status: 400 });
        }


        if (role === 'user') {
          const targetUser: any = await env.DB.prepare(
            "SELECT role FROM users WHERE id = ? AND deleted_at IS NULL"
          ).bind(id).first();

          if (targetUser?.role === 'admin') {
            const adminCount: any = await env.DB.prepare(
              "SELECT COUNT(*) as count FROM users WHERE role = 'admin' AND deleted_at IS NULL"
            ).first();

            if (adminCount.count <= 1) {
              return new Response(JSON.stringify({ error: "Cannot downgrade the last admin account" }), { status: 400 });
            }
          }
        }

        await env.DB.prepare(
          "UPDATE users SET role = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        ).bind(role, id).run();

        return new Response(JSON.stringify({ message: "Role updated" }));
      }
    }
  } catch (e: any) {
    console.error("Admin user update error:", e);
    return new Response(JSON.stringify({ error: "An error occurred" }), { status: 500 });
  }
};


export const GET: APIRoute = async ({ locals, cookies, url }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const adminId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  const admin: any = adminId
    ? await env.DB.prepare("SELECT role FROM users WHERE id = ? AND deleted_at IS NULL").bind(adminId).first()
    : null;

  if (!admin || admin.role !== 'admin') {
    return new Response(JSON.stringify({ error: "Unauthorized" }), { status: 401 });
  }

  const includeDeleted = url.searchParams.get('includeDeleted') === 'true';

  let query = "SELECT id, username, email, role, created_at, deleted_at FROM users";
  if (!includeDeleted) {
    query += " WHERE deleted_at IS NULL";
  }
  query += " ORDER BY created_at DESC";

  const users = await env.DB.prepare(query).all();
  return new Response(JSON.stringify(users.results));
};
