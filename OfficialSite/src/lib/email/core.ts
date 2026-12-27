import type { EmailOptions, EmailResult } from './types';

const MAILSENDER_API_URL = 'https://mail.example.com/v1/email/send';
const MAILSENDER_API_KEY = 'ms_KkmnC6UoKVc9VZ3IQHM0gSvUcPLLzIvB';
const DEFAULT_FROM = '89374352@qq.com';


export async function sendEmail(options: EmailOptions): Promise<EmailResult> {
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

    const result = (await response.json()) as { code?: number; message?: string; error?: string };

    if (result.code === 0) {
      return { success: true };
    }

    return { success: false, error: result.message || result.error || 'Failed to send email' };
  } catch (error) {
    const message = error instanceof Error ? error.message : 'Internal error while sending email';
    console.error('Email sending error:', message);
    return { success: false, error: message };
  }
}
