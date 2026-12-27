import { getAuthUrl } from '../../i18n/routing';
import type { EmailContext, EmailOptions } from './types';
import { buildTokenExpiryBlock, getCopy, wrapEmailHtml } from './template-common';


export function buildPasswordResetEmail(
  email: string,
  resetToken: string,
  context: EmailContext,
): EmailOptions {
  const copy = getCopy(context.lang);
  const resetUrl = `${context.baseUrl}${getAuthUrl('resetPassword', context.lang, { token: resetToken })}`;
  const expiry = buildTokenExpiryBlock(resetToken, context.lang);

  return {
    to: email,
    subject: copy.resetPassword.subject,
    text: `
${copy.resetPassword.intro}

${copy.resetPassword.action}:
${resetUrl}

${expiry.text}

${copy.resetPassword.ignore}
`.trim(),
    html: wrapEmailHtml(
      `
        <div style="text-align: center; margin-bottom: 30px;">
          <h1 style="color: #2563eb; margin: 0;">${copy.brand}</h1>
        </div>
        <div style="background: #f8fafc; border-radius: 12px; padding: 30px; margin-bottom: 20px;">
          <h2 style="margin: 0 0 20px; color: #1e293b; font-size: 20px;">${copy.resetPassword.heading}</h2>
          <p style="color: #475569; margin-bottom: 25px;">${copy.resetPassword.intro}</p>
          <a href="${resetUrl}" style="display: inline-block; background: #2563eb; color: white; padding: 14px 32px; border-radius: 8px; text-decoration: none; font-weight: 600; font-size: 16px;">${copy.resetPassword.action}</a>
          <p style="color: #94a3b8; font-size: 13px; margin-top: 25px;">${expiry.html}</p>
        </div>
        <div style="background: #fef3c7; border-radius: 8px; padding: 16px; margin-bottom: 20px;">
          <p style="color: #92400e; font-size: 14px; margin: 0;"><strong>${copy.resetPassword.securityNoticeTitle}</strong> ${copy.resetPassword.securityNoticeBody}</p>
        </div>
      `,
      `${copy.automated} ${copy.noReply}`,
    ),
  };
}


export function buildBindEmailVerificationEmail(
  email: string,
  bindToken: string,
  context: EmailContext,
): EmailOptions {
  const copy = getCopy(context.lang);
  const bindUrl = `${context.baseUrl}${getAuthUrl('bindEmail', context.lang, { token: bindToken })}`;
  const expiry = buildTokenExpiryBlock(bindToken, context.lang);

  return {
    to: email,
    subject: copy.bindEmail.subject,
    text: `
${copy.bindEmail.intro}

${copy.bindEmail.action}:
${bindUrl}

${expiry.text}

${copy.bindEmail.ignore}
`.trim(),
    html: wrapEmailHtml(
      `
        <div style="text-align: center; margin-bottom: 30px;">
          <h1 style="color: #2563eb; margin: 0;">${copy.brand}</h1>
        </div>
        <div style="background: #f8fafc; border-radius: 12px; padding: 30px; margin-bottom: 20px;">
          <h2 style="margin: 0 0 20px; color: #1e293b; font-size: 20px;">${copy.bindEmail.heading}</h2>
          <p style="color: #475569; margin-bottom: 25px;">${copy.bindEmail.intro}</p>
          <a href="${bindUrl}" style="display: inline-block; background: #2563eb; color: white; padding: 14px 32px; border-radius: 8px; text-decoration: none; font-weight: 600; font-size: 16px;">${copy.bindEmail.action}</a>
          <p style="color: #94a3b8; font-size: 13px; margin-top: 25px;">${expiry.html}</p>
        </div>
        <div style="background: #fef3c7; border-radius: 8px; padding: 16px; margin-bottom: 20px;">
          <p style="color: #92400e; font-size: 14px; margin: 0;"><strong>${copy.bindEmail.securityNoticeTitle}</strong> ${copy.bindEmail.securityNoticeBody}</p>
        </div>
      `,
      `${copy.automated} ${copy.noReply}`,
    ),
  };
}
