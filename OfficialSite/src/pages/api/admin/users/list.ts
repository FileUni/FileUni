export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, type Env } from '../../../../lib/auth';


export const GET: APIRoute = async ({ locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;


  const admin: any = userId ? await env.DB.prepare("SELECT role FROM users WHERE id = ?").bind(userId).first() : null;
  if (!admin || admin.role !== 'admin') {
    return new Response(JSON.stringify({ error: "Unauthorized / 未授权" }), { status: 401 });
  }

  try {
    const users: any[] = await env.DB.prepare(
      "SELECT id, username, email, role, created_at, deleted_at FROM users ORDER BY created_at DESC"
    ).all().then(res => res.results);

    return new Response(JSON.stringify(users));
  } catch (e: any) {
    return new Response(JSON.stringify({ error: e.message }), { status: 500 });
  }
};
