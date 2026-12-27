import { getAdminUrl } from '../../i18n/routing';
import type { EmailContext, EmailOptions } from './types';
import {
  escapeHtml,
  getCopy,
  preserveLineBreaks,
  wrapEmailHtml,
} from './template-common';


export function buildFeedbackNotificationEmail(
  adminEmail: string,
  submitterName: string,
  title: string,
  content: string,
  context: EmailContext,
): EmailOptions {
  const copy = getCopy(context.lang);
  const feedbackUrl = `${context.baseUrl}${getAdminUrl(context.lang, 'feedback')}`;

  return {
    to: adminEmail,
    subject: `${copy.feedbackNotification.subject} - ${title}`,
    text: `
${copy.feedbackNotification.heading}

${copy.feedbackNotification.submitter}: ${submitterName}
${copy.feedbackNotification.title}: ${title}

${copy.feedbackNotification.content}:
${content}

${copy.feedbackNotification.action}:
${feedbackUrl}
`.trim(),
    html: wrapEmailHtml(
      `
        <h2 style="color: #1e293b;">${copy.feedbackNotification.heading}</h2>
        <table style="border-collapse: collapse; width: 100%; margin-bottom: 20px;">
          <tr><td style="padding: 12px; border: 1px solid #e2e8f0; background: #f8fafc; font-weight: 600; width: 120px;">${copy.feedbackNotification.submitter}</td><td style="padding: 12px; border: 1px solid #e2e8f0;">${escapeHtml(submitterName)}</td></tr>
          <tr><td style="padding: 12px; border: 1px solid #e2e8f0; background: #f8fafc; font-weight: 600;">${copy.feedbackNotification.title}</td><td style="padding: 12px; border: 1px solid #e2e8f0;">${escapeHtml(title)}</td></tr>
        </table>
        <h3 style="color: #475569;">${copy.feedbackNotification.content}</h3>
        <div style="background: #f1f5f9; padding: 16px; border-radius: 8px; white-space: pre-wrap; font-family: monospace;">${preserveLineBreaks(content)}</div>
        <p style="margin-top: 24px;"><a href="${feedbackUrl}" style="background: #2563eb; color: white; padding: 12px 24px; border-radius: 8px; text-decoration: none; display: inline-block;">${copy.feedbackNotification.action}</a></p>
      `,
      `${copy.automated} ${copy.noReply}`,
    ),
  };
}


export function buildFeedbackReplyEmail(
  userEmail: string,
  feedbackTitle: string,
  replyContent: string,
  feedbackId: number,
  context: EmailContext,
): EmailOptions {
  const copy = getCopy(context.lang);
  const feedbackUrl = `${context.baseUrl}/user/feedback/${feedbackId}`;

  return {
    to: userEmail,
    subject: copy.feedbackReply.subject,
    text: `
${copy.feedbackReply.introPrefix} "${feedbackTitle}" ${copy.feedbackReply.introSuffix}

${copy.feedbackReply.reply}:
${replyContent}

${copy.feedbackReply.action}:
${feedbackUrl}
`.trim(),
    html: wrapEmailHtml(
      `
        <div style="text-align: center; margin-bottom: 30px;">
          <h1 style="color: #2563eb; margin: 0;">${copy.brand}</h1>
        </div>
        <div style="background: #f8fafc; border-radius: 12px; padding: 30px; margin-bottom: 20px;">
          <h2 style="margin: 0 0 20px; color: #1e293b; font-size: 20px;">${copy.feedbackReply.heading}</h2>
          <p style="color: #475569; margin-bottom: 15px;">${copy.feedbackReply.introPrefix} <strong>"${escapeHtml(feedbackTitle)}"</strong> ${copy.feedbackReply.introSuffix}</p>
          <div style="background: #e2e8f0; border-radius: 8px; padding: 16px; margin-bottom: 20px;">
            <p style="margin: 0 0 8px; font-size: 12px; color: #64748b; font-weight: 600;">${copy.feedbackReply.reply}:</p>
            <p style="margin: 0; color: #1e293b; white-space: pre-wrap;">${preserveLineBreaks(replyContent)}</p>
          </div>
          <a href="${feedbackUrl}" style="display: inline-block; background: #2563eb; color: white; padding: 12px 24px; border-radius: 8px; text-decoration: none; font-weight: 600; font-size: 14px;">${copy.feedbackReply.action}</a>
        </div>
      `,
      `${copy.automated} ${copy.noReply}`,
    ),
  };
}
