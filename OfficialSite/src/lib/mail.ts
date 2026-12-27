const MAILSENDER_API_URL = 'https://mail.example.com/v1/email/send';
const MAILSENDER_API_KEY = 'ms_KkmnC6UoKVc9VZ3IQHM0gSvUcPLLzIvB';
const DEFAULT_FROM = '89374352@qq.com';

export interface MailOptions {
  to: string | string[];
  subject: string;
  text?: string;
  html?: string;
  from?: string;
}


export async function sendMail(options: MailOptions): Promise<{ success: boolean; error?: string }> {
  try {
    const response = await fetch(MAILSENDER_API_URL, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        api_key: MAILSENDER_API_KEY,
        to: options.to,
        from: options.from || DEFAULT_FROM,
        subject: options.subject,
        text: options.text,
        html: options.html,
      }),
    });

    const result = (await response.json()) as { code?: number; message?: string };

    if (result.code === 0) {
      return { success: true };
    }

    return { success: false, error: result.message || 'Failed to send email' };
  } catch (error) {
    const message = error instanceof Error ? error.message : 'Internal server error while sending email';
    console.error('Error sending email:', message);
    return { success: false, error: message };
  }
}


export async function getFirstAdminEmail(db: D1Database): Promise<string | null> {
  try {
    const admin: any = await db
      .prepare(
        "SELECT email FROM users WHERE role = 'admin' AND email IS NOT NULL AND email_verified = 1 AND deleted_at IS NULL LIMIT 1"
      )
      .first();

    return admin?.email || null;
  } catch (error) {
    console.error('Failed to get admin email:', error);
    return null;
  }
}
