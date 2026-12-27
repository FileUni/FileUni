export const prerender = false;

import type { APIRoute } from 'astro';
import { checkScopedRateLimit, getUserIdFromSessionToken, buildR2Key, type Env } from '../../../lib/auth';
import { getFirstAdminEmail } from '../../../lib/mail';
import { buildEmailContext, sendFeedbackNotificationEmail } from '../../../lib/email-sender';


export const POST: APIRoute = async ({ request, locals, cookies }) => {
  const env = (locals as any).runtime.env as Env;
  const emailContext = buildEmailContext(request, cookies.get('lang')?.value);
  const sessionToken = cookies.get('auth_token')?.value;
  const userId = sessionToken ? await getUserIdFromSessionToken(env, sessionToken) : null;

  if (!userId) {
    return new Response(JSON.stringify({ error: "Unauthorized / 未授权" }), { status: 401 });
  }


  const requireVerified = (env as any).REQUIRE_VERIFIED_EMAIL_FOR_FEEDBACK === "true";
  if (requireVerified) {
    const user: any = await env.DB.prepare("SELECT email_verified FROM users WHERE id = ?").bind(userId).first();
    if (!user || user.email_verified !== 1) {
      return new Response(JSON.stringify({ error: "Email verification required to submit feedback / 提交反馈前请先验证邮箱" }), { status: 403 });
    }
  }

  const rateCheck = await checkScopedRateLimit(env.DB, 'feedback_submit', String(userId), 1, 60);
  if (!rateCheck.allowed) {
    return new Response(
      JSON.stringify({ error: "Please wait 1 minute before submitting again", retryAfter: rateCheck.retryAfter }),
      { status: 429 }
    );
  }

  const formData = await request.formData();
  const title = formData.get('title') as string;
  const content = formData.get('content') as string;
  const files = formData.getAll('files') as File[];

  if (!title || !content) {
    return new Response(JSON.stringify({ error: "Title and content are required" }), { status: 400 });
  }

  try {

    const result = await env.DB.prepare(
      "INSERT INTO feedbacks (user_id, title, content) VALUES (?, ?, ?) RETURNING id"
    )
      .bind(userId, title, content)
      .first();

    const feedbackId = result?.['id'];


    if (files && files.length > 0) {
      for (const file of files) {
        if (file.size > 1024 * 1024) continue;
        const fileExt = file.name.split('.').pop();
        const r2Key = buildR2Key(env, `feedback/${feedbackId}/${crypto.randomUUID()}.${fileExt}`);

        await env.R2.put(r2Key, await file.arrayBuffer());

        await env.DB.prepare(
          "INSERT INTO feedback_attachments (feedback_id, r2_key, file_name) VALUES (?, ?, ?)"
        )
          .bind(feedbackId, r2Key, file.name)
          .run();
      }
    }


    try {
      const adminEmail = await getFirstAdminEmail(env.DB);
      if (adminEmail) {
        const submitter: any = await env.DB.prepare("SELECT username FROM users WHERE id = ?").bind(userId).first();
        const submitterName = submitter?.username || `User #${userId}`;

        await sendFeedbackNotificationEmail(adminEmail, submitterName, title, content, emailContext);
      }
    } catch (mailError) {
      console.error("Failed to send feedback notification email:", mailError);
    }

    return new Response(JSON.stringify({ message: "Feedback submitted successfully", id: feedbackId }));
  } catch (e: any) {
    return new Response(JSON.stringify({ error: e.message }), { status: 500 });
  }
};
