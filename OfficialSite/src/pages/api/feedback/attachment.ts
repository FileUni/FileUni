export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, type Env } from '../../../lib/auth';
import { isEtagMatched } from '../../../lib/http-cache';


export const GET: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const url = new URL(request.url);
  const key = url.searchParams.get('key');

  if (!key) return new Response("Missing key", { status: 400 });

  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  if (!userId) return new Response("Unauthorized", { status: 401 });

  try {
    const user: any = await env.DB.prepare(
      "SELECT role FROM users WHERE id = ? AND deleted_at IS NULL"
    ).bind(userId).first();
    const isAdmin = user?.role === 'admin';

    if (!isAdmin) {
      const attachmentOwner: any = await env.DB.prepare(
        `SELECT fa.id
         FROM feedback_attachments fa
         JOIN feedbacks f ON f.id = fa.feedback_id
         WHERE fa.r2_key = ? AND f.user_id = ?`
      ).bind(key, userId).first();

      if (!attachmentOwner) {
        return new Response("Forbidden", { status: 403 });
      }
    }

    const object = await env.R2.get(key);

    if (object === null) {
      return new Response("Object Not Found", { status: 404 });
    }

    const headers = new Headers();
    object.writeHttpMetadata(headers);
    headers.set("etag", object.httpEtag);
    headers.set("Cache-Control", "private, max-age=300");

    const ifNoneMatch = request.headers.get('if-none-match');
    if (isEtagMatched(ifNoneMatch, object.httpEtag)) {
      return new Response(null, {
        status: 304,
        headers,
      });
    }

    return new Response(object.body, {
      headers,
    });
  } catch (e: any) {
    return new Response(e.message, { status: 500 });
  }
};
