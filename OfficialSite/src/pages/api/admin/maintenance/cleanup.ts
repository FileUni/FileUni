export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, type Env } from '../../../../lib/auth';

type CleanupBody = {
  type?: string;
  period?: string;
};


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;


  const admin: any = userId ? await env.DB.prepare("SELECT role FROM users WHERE id = ?").bind(userId).first() : null;
  if (!admin || admin.role !== 'admin') {
    return new Response(JSON.stringify({ error: "Unauthorized / 未授权" }), { status: 401 });
  }

  const { type, period } = (await request.json()) as CleanupBody;

  if (type !== 'feedback') {
    return new Response(JSON.stringify({ error: "Invalid cleanup type / 无效的清理类型" }), { status: 400 });
  }

  try {
    let query = "SELECT r2_key FROM feedback_attachments";
    let params: any[] = [];


    if (period !== 'all') {
      if (!period) {
        return new Response(JSON.stringify({ error: "Invalid period format / 无效的时间周期格式" }), { status: 400 });
      }
      const days = parseInt(period);
      if (isNaN(days)) {
        return new Response(JSON.stringify({ error: "Invalid period format / 无效的时间周期格式" }), { status: 400 });
      }
      query += " WHERE created_at < datetime('now', ?)";
      params.push(`-${days} days`);
    }

    const records = await env.DB.prepare(query).bind(...params).all();
    const keys = records.results.map((r: any) => r.r2_key);

    if (keys.length === 0) {
      return new Response(JSON.stringify({ message: "No attachments found to clean up / 没有找到需要清理的附件", count: 0 }));
    }


    let deletedCount = 0;
    const batchSize = 100;
    for (let i = 0; i < keys.length; i += batchSize) {
      const batchKeys = keys.slice(i, i + batchSize);
      await env.R2.delete(batchKeys);
      deletedCount += batchKeys.length;
    }


    let deleteDbQuery = "DELETE FROM feedback_attachments";
    if (period !== 'all') {
      deleteDbQuery += " WHERE created_at < datetime('now', ?)";
      await env.DB.prepare(deleteDbQuery).bind(...params).run();
    } else {
      await env.DB.prepare(deleteDbQuery).run();
    }

    return new Response(JSON.stringify({
      message: `Successfully cleaned up ${deletedCount} attachments / 成功清理了 ${deletedCount} 个附件`,
      count: deletedCount
    }));
  } catch (e: any) {
    console.error("Cleanup error:", e);
    return new Response(JSON.stringify({ error: e.message || "Internal server error during cleanup / 清理时发生内部错误" }), { status: 500 });
  }
};
