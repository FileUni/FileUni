export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, isUserOwnedR2Path, type Env } from '../../../lib/auth';
import { isEtagMatched } from '../../../lib/http-cache';


export const GET: APIRoute = async ({ request, params, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  if (!userId) {
    return new Response("Unauthorized", { status: 401 });
  }


  const user: any = await env.DB.prepare("SELECT role FROM users WHERE id = ?").bind(userId).first();
  const isAdmin = user?.role === 'admin';

  const path = params['path'];
  if (!path) return new Response("Not Found", { status: 404 });


  if (!isAdmin && !isUserOwnedR2Path(env, path, userId, 'feedback')) {
      return new Response("Forbidden", { status: 403 });
  }

  const object = await env.R2.get(path);

  if (!object) {
    return new Response("Not Found", { status: 404 });
  }

  const headers = new Headers();
  object.writeHttpMetadata(headers);
  headers.set('etag', object.httpEtag);
  headers.set('Cache-Control', 'private, max-age=300');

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
};
