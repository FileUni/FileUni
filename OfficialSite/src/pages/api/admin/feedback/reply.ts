export const prerender = false;

import type { APIRoute } from 'astro';
import { getUserIdFromSessionToken, type Env } from '../../../../lib/auth';
import { buildEmailContext, sendFeedbackReplyEmail } from '../../../../lib/email-sender';

type FeedbackReplyBody = {
  feedbackId?: number;
  content?: string;
};


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const emailContext = buildEmailContext(request, cookies.get('lang')?.value);
  const sessionToken = cookies.get('auth_token')?.value;
  const adminId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  const admin: any = adminId ? await env.DB.prepare("SELECT role FROM users WHERE id = ?").bind(adminId).first() : null;
  if (!admin || admin.role !== 'admin') {
    return new Response(JSON.stringify({ error: "Unauthorized" }), { status: 401 });
  }

  const { feedbackId, content } = (await request.json()) as FeedbackReplyBody;

  if (!feedbackId || !content) {
    return new Response(JSON.stringify({ error: "Feedback ID and content are required" }), { status: 400 });
  }

  try {
    await env.DB.prepare(
      "INSERT INTO feedback_replies (feedback_id, user_id, content) VALUES (?, ?, ?)"
    )
      .bind(feedbackId, adminId, content)
      .run();

    await env.DB.prepare("UPDATE feedbacks SET status = 'replied', updated_at = CURRENT_TIMESTAMP WHERE id = ?")
      .bind(feedbackId)
      .run();

    try {
      const result: any = await env.DB.prepare(
        `SELECT u.email, u.email_verified, f.title
         FROM users u
         JOIN feedbacks f ON f.user_id = u.id
         WHERE f.id = ?`
      ).bind(feedbackId).first();

      if (result && result.email && result.email_verified === 1) {
        await sendFeedbackReplyEmail(
          result.email,
          result.title,
          content,
          feedbackId,
          emailContext
        );
      }
    } catch (mailError) {
      console.error("Failed to send feedback reply email:", mailError);
    }

    return new Response(JSON.stringify({ message: "Reply sent successfully" }));
  } catch (e: any) {
    return new Response(JSON.stringify({ error: e.message }), { status: 500 });
  }
};
