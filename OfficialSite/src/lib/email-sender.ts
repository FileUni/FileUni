import { sendEmail } from './email/core';
import type { EmailContext, EmailResult } from './email/types';
import {
  buildBindEmailVerificationEmail,
  buildPasswordResetEmail,
} from './email/auth-templates';
import {
  buildFeedbackNotificationEmail,
  buildFeedbackReplyEmail,
} from './email/notification-templates';

export type { EmailContext, EmailOptions, EmailResult } from './email/types';
export { buildEmailContext, resolveEmailLang } from './email/context';
export { sendEmail } from './email/core';


export async function sendPasswordResetEmail(
  email: string,
  resetToken: string,
  context: EmailContext,
): Promise<EmailResult> {
  return sendEmail(buildPasswordResetEmail(email, resetToken, context));
}


export async function sendBindEmailLink(
  email: string,
  bindToken: string,
  context: EmailContext,
): Promise<EmailResult> {
  return sendEmail(buildBindEmailVerificationEmail(email, bindToken, context));
}


export async function sendFeedbackNotificationEmail(
  adminEmail: string,
  submitterName: string,
  title: string,
  content: string,
  context: EmailContext,
): Promise<EmailResult> {
  return sendEmail(buildFeedbackNotificationEmail(adminEmail, submitterName, title, content, context));
}


export async function sendFeedbackReplyEmail(
  userEmail: string,
  feedbackTitle: string,
  replyContent: string,
  feedbackId: number,
  context: EmailContext,
): Promise<EmailResult> {
  return sendEmail(buildFeedbackReplyEmail(userEmail, feedbackTitle, replyContent, feedbackId, context));
}
