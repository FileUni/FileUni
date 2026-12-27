export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, type Env } from '../../../../lib/auth';

type FeedbackStatusBody = {
  feedbackId?: number;
  status?: string;
};


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const sessionToken = cookies.get('auth_token')?.value;
  const adminId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;


  const admin: any = adminId
    ? await env.DB.prepare("SELECT role FROM users WHERE id = ? AND deleted_at IS NULL").bind(adminId).first()
    : null;

  if (!admin || admin.role !== 'admin') {
    return new Response(JSON.stringify({ error: "Unauthorized" }), { status: 401 });
  }

  const body = (await request.json()) as FeedbackStatusBody;
  const { feedbackId, status } = body;

  if (!feedbackId || !status) {
    return new Response(JSON.stringify({ error: "Feedback ID and status are required" }), { status: 400 });
  }


  const validStatuses = ['open', 'replied', 'closed'];
  if (!validStatuses.includes(status)) {
    return new Response(JSON.stringify({ error: "Invalid status" }), { status: 400 });
  }

  try {

    const feedback: any = await env.DB.prepare(
      "SELECT id FROM feedbacks WHERE id = ?"
    ).bind(feedbackId).first();

    if (!feedback) {
      return new Response(JSON.stringify({ error: "Feedback not found" }), { status: 404 });
    }


    await env.DB.prepare(
      "UPDATE feedbacks SET status = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
    ).bind(status, feedbackId).run();

    return new Response(JSON.stringify({ message: "Status updated successfully" }));
  } catch (e: any) {
    console.error("Feedback status update error:", e);
    return new Response(JSON.stringify({ error: "An error occurred" }), { status: 500 });
  }
};
