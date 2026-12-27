export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, type Env } from '../../../lib/auth';


export const GET: APIRoute = async ({ locals, cookies }) => {
  const env = (locals as { runtime: { env: Env } }).runtime.env;
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  if (!userId) {
    return new Response(JSON.stringify({ error: 'Unauthorized / 未授权' }), { status: 401 });
  }

  try {
    const result = await env.DB.prepare(
      `SELECT
         f.id,
         f.title,
         f.content,
         f.status,
         f.created_at,
         f.updated_at,
         (SELECT COUNT(*) FROM feedback_replies r WHERE r.feedback_id = f.id) AS reply_count,
         (
           SELECT r.content
           FROM feedback_replies r
           WHERE r.feedback_id = f.id
           ORDER BY r.created_at DESC
           LIMIT 1
         ) AS latest_reply_content,
         (
           SELECT r.created_at
           FROM feedback_replies r
           WHERE r.feedback_id = f.id
           ORDER BY r.created_at DESC
           LIMIT 1
         ) AS latest_reply_at
       FROM feedbacks f
       WHERE f.user_id = ?
       ORDER BY f.created_at DESC`,
    )
      .bind(userId)
      .all();

    return new Response(JSON.stringify(result.results));
  } catch (error) {
    console.error('List feedbacks error:', error);
    return new Response(JSON.stringify({ error: 'Failed to fetch feedbacks / 获取反馈列表失败' }), {
      status: 500,
    });
  }
};
