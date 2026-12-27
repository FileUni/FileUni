import { ACTION_TOKEN_TTL_SECONDS, getActionTokenExpiry } from '../action-token';
import { getLangMeta, type Lang } from '../../i18n/routing';
import { toTraditionalChineseDeep } from '../../i18n/core';

const ACTION_TOKEN_TTL_MINUTES = ACTION_TOKEN_TTL_SECONDS / 60;

export interface EmailCopy {
  brand: string;
  automated: string;
  noReply: string;
  actionTokenValidFor: string;
  actionTokenExpiresAt: string;
  resetPassword: {
    subject: string;
    heading: string;
    intro: string;
    action: string;
    ignore: string;
    securityNoticeTitle: string;
    securityNoticeBody: string;
  };
  bindEmail: {
    subject: string;
    heading: string;
    intro: string;
    action: string;
    ignore: string;
    securityNoticeTitle: string;
    securityNoticeBody: string;
  };
  feedbackNotification: {
    subject: string;
    heading: string;
    submitter: string;
    title: string;
    content: string;
    action: string;
  };
  feedbackReply: {
    subject: string;
    heading: string;
    introPrefix: string;
    introSuffix: string;
    reply: string;
    action: string;
  };
}

const EMAIL_COPY = {
  en: {
    brand: 'FileUni',
    automated: 'This is an automated message from FileUni.',
    noReply: 'Please do not reply.',
    actionTokenValidFor: `This link is valid for ${ACTION_TOKEN_TTL_MINUTES} minutes.`,
    actionTokenExpiresAt: 'Expires at',
    resetPassword: {
      subject: 'Reset Your Password - FileUni',
      heading: 'Reset Your Password',
      intro: 'You have requested to reset your password. Click the button below to set a new password.',
      action: 'Reset Password',
      ignore: 'If you did not request this, please ignore this email.',
      securityNoticeTitle: 'Security Notice:',
      securityNoticeBody: 'If you did not request this password reset, please ignore this email. Your account remains secure.',
    },
    bindEmail: {
      subject: 'Verify Your Email - FileUni',
      heading: 'Verify Your Email',
      intro: 'Please click the button below to verify your email address for your FileUni account.',
      action: 'Verify Email',
      ignore: 'If you did not request this, please ignore this email.',
      securityNoticeTitle: 'Security Notice:',
      securityNoticeBody: 'If you did not request this email verification, please ignore this email.',
    },
    feedbackNotification: {
      subject: '[FileUni] New Feedback',
      heading: 'New Feedback',
      submitter: 'Submitter',
      title: 'Title',
      content: 'Content',
      action: 'View in Admin Panel',
    },
    feedbackReply: {
      subject: '[FileUni] New Reply to Your Feedback',
      heading: 'Feedback Reply',
      introPrefix: 'Your feedback',
      introSuffix: 'has received a new reply from our team.',
      reply: 'Reply',
      action: 'View Full Conversation',
    },
  },
  'zh-CN': {
    brand: 'FileUni',
    automated: '这是 FileUni 的自动发送邮件。',
    noReply: '请勿直接回复。',
    actionTokenValidFor: `此链接有效期为 ${ACTION_TOKEN_TTL_MINUTES} 分钟。`,
    actionTokenExpiresAt: '过期时间',
    resetPassword: {
      subject: '重置您的密码 - FileUni',
      heading: '重置您的密码',
      intro: '您正在申请重置密码。请点击下方按钮设置新密码。',
      action: '重置密码',
      ignore: '如果这不是您的操作，请忽略此邮件。',
      securityNoticeTitle: '安全提醒：',
      securityNoticeBody: '如果您没有请求重置密码，请忽略此邮件，您的账户仍然是安全的。',
    },
    bindEmail: {
      subject: '验证您的邮箱 - FileUni',
      heading: '验证您的邮箱',
      intro: '请点击下方按钮验证您在 FileUni 账户中绑定的邮箱地址。',
      action: '验证邮箱',
      ignore: '如果这不是您的操作，请忽略此邮件。',
      securityNoticeTitle: '安全提醒：',
      securityNoticeBody: '如果您没有请求邮箱验证，请忽略此邮件。',
    },
    feedbackNotification: {
      subject: '[FileUni] 新反馈通知',
      heading: '新反馈通知',
      submitter: '提交者',
      title: '标题',
      content: '内容',
      action: '在管理面板查看',
    },
    feedbackReply: {
      subject: '[FileUni] 您的反馈有新回复',
      heading: '反馈回复通知',
      introPrefix: '您的反馈',
      introSuffix: '已收到团队的新回复。',
      reply: '回复内容',
      action: '查看完整对话',
    },
  },
  es: {
    brand: 'FileUni',
    automated: 'Este es un mensaje automatizado de FileUni.',
    noReply: 'Por favor, no responda.',
    actionTokenValidFor: `Este enlace es válido durante ${ACTION_TOKEN_TTL_MINUTES} minutos.`,
    actionTokenExpiresAt: 'Expira el',
    resetPassword: {
      subject: 'Restablecer Su Contraseña - FileUni',
      heading: 'Restablecer Su Contraseña',
      intro: 'Ha solicitado restablecer su contraseña. Haga clic en el botón a continuación para establecer una nueva contraseña.',
      action: 'Restablecer Contraseña',
      ignore: 'Si no solicitó esto, ignore este correo.',
      securityNoticeTitle: 'Aviso de Seguridad:',
      securityNoticeBody: 'Si no solicitó este restablecimiento de contraseña, ignore este correo. Su cuenta permanece segura.',
    },
    bindEmail: {
      subject: 'Verificar Su Correo Electrónico - FileUni',
      heading: 'Verificar Su Correo Electrónico',
      intro: 'Haga clic en el botón a continuación para verificar su dirección de correo electrónico para su cuenta de FileUni.',
      action: 'Verificar Correo',
      ignore: 'Si no solicitó esto, ignore este correo.',
      securityNoticeTitle: 'Aviso de Seguridad:',
      securityNoticeBody: 'Si no solicitó esta verificación de correo, ignore este correo.',
    },
    feedbackNotification: {
      subject: '[FileUni] Nuevo Comentario',
      heading: 'Nuevo Comentario',
      submitter: 'Remitente',
      title: 'Título',
      content: 'Contenido',
      action: 'Ver en Panel de Administración',
    },
    feedbackReply: {
      subject: '[FileUni] Nueva Respuesta a Su Comentario',
      heading: 'Respuesta a Comentario',
      introPrefix: 'Su comentario',
      introSuffix: 'ha recibido una nueva respuesta de nuestro equipo.',
      reply: 'Respuesta',
      action: 'Ver Conversación Completa',
    },
  },
  de: {
    brand: 'FileUni',
    automated: 'Dies ist eine automatisierte Nachricht von FileUni.',
    noReply: 'Bitte antworten Sie nicht.',
    actionTokenValidFor: `Dieser Link ist ${ACTION_TOKEN_TTL_MINUTES} Minuten gültig.`,
    actionTokenExpiresAt: 'Läuft ab am',
    resetPassword: {
      subject: 'Passwort Zurücksetzen - FileUni',
      heading: 'Passwort Zurücksetzen',
      intro: 'Sie haben beantragt, Ihr Passwort zurückzusetzen. Klicken Sie auf die Schaltfläche unten, um ein neues Passwort festzulegen.',
      action: 'Passwort Zurücksetzen',
      ignore: 'Falls Sie dies nicht angefordert haben, ignorieren Sie diese E-Mail.',
      securityNoticeTitle: 'Sicherheitshinweis:',
      securityNoticeBody: 'Falls Sie diese Passwortzurücksetzung nicht angefordert haben, ignorieren Sie diese E-Mail. Ihr Konto bleibt sicher.',
    },
    bindEmail: {
      subject: 'E-Mail Verifizieren - FileUni',
      heading: 'E-Mail Verifizieren',
      intro: 'Bitte klicken Sie auf die Schaltfläche unten, um Ihre E-Mail-Adresse für Ihr FileUni-Konto zu verifizieren.',
      action: 'E-Mail Verifizieren',
      ignore: 'Falls Sie dies nicht angefordert haben, ignorieren Sie diese E-Mail.',
      securityNoticeTitle: 'Sicherheitshinweis:',
      securityNoticeBody: 'Falls Sie diese E-Mail-Verifizierung nicht angefordert haben, ignorieren Sie diese E-Mail.',
    },
    feedbackNotification: {
      subject: '[FileUni] Neues Feedback',
      heading: 'Neues Feedback',
      submitter: 'Absender',
      title: 'Titel',
      content: 'Inhalt',
      action: 'Im Admin-Panel ansehen',
    },
    feedbackReply: {
      subject: '[FileUni] Neue Antwort auf Ihr Feedback',
      heading: 'Feedback-Antwort',
      introPrefix: 'Ihr Feedback',
      introSuffix: 'hat eine neue Antwort von unserem Team erhalten.',
      reply: 'Antwort',
      action: 'Vollständige Konversation ansehen',
    },
  },
  fr: {
    brand: 'FileUni',
    automated: 'Ceci est un message automatisé de FileUni.',
    noReply: 'Veuillez ne pas répondre.',
    actionTokenValidFor: `Ce lien est valide pendant ${ACTION_TOKEN_TTL_MINUTES} minutes.`,
    actionTokenExpiresAt: 'Expire le',
    resetPassword: {
      subject: 'Réinitialiser Votre Mot de Passe - FileUni',
      heading: 'Réinitialiser Votre Mot de Passe',
      intro: 'Vous avez demandé de réinitialiser votre mot de passe. Cliquez sur le bouton ci-dessous pour définir un nouveau mot de passe.',
      action: 'Réinitialiser le Mot de Passe',
      ignore: 'Si vous n\'avez pas fait cette demande, veuillez ignorer cet e-mail.',
      securityNoticeTitle: 'Avis de Sécurité :',
      securityNoticeBody: 'Si vous n\'avez pas demandé cette réinitialisation de mot de passe, veuillez ignorer cet e-mail. Votre compte reste sécurisé.',
    },
    bindEmail: {
      subject: 'Vérifier Votre E-mail - FileUni',
      heading: 'Vérifier Votre E-mail',
      intro: 'Veuillez cliquer sur le bouton ci-dessous pour vérifier votre adresse e-mail pour votre compte FileUni.',
      action: 'Vérifier l\'E-mail',
      ignore: 'Si vous n\'avez pas fait cette demande, veuillez ignorer cet e-mail.',
      securityNoticeTitle: 'Avis de Sécurité :',
      securityNoticeBody: 'Si vous n\'avez pas demandé cette vérification d\'e-mail, veuillez ignorer cet e-mail.',
    },
    feedbackNotification: {
      subject: '[FileUni] Nouveau Commentaire',
      heading: 'Nouveau Commentaire',
      submitter: 'Expéditeur',
      title: 'Titre',
      content: 'Contenu',
      action: 'Voir dans le Panneau Admin',
    },
    feedbackReply: {
      subject: '[FileUni] Nouvelle Réponse à Votre Commentaire',
      heading: 'Réponse au Commentaire',
      introPrefix: 'Votre commentaire',
      introSuffix: 'a reçu une nouvelle réponse de notre équipe.',
      reply: 'Réponse',
      action: 'Voir la Conversation Complète',
    },
  },
  ru: {
    brand: 'FileUni',
    automated: 'Это автоматическое сообщение от FileUni.',
    noReply: 'Пожалуйста, не отвечайте.',
    actionTokenValidFor: `Эта ссылка действительна в течение ${ACTION_TOKEN_TTL_MINUTES} минут.`,
    actionTokenExpiresAt: 'Истекает',
    resetPassword: {
      subject: 'Сбросить Ваш Пароль - FileUni',
      heading: 'Сбросить Ваш Пароль',
      intro: 'Вы запросили сброс пароля. Нажмите кнопку ниже, чтобы установить новый пароль.',
      action: 'Сбросить Пароль',
      ignore: 'Если вы не запрашивали это, проигнорируйте это письмо.',
      securityNoticeTitle: 'Уведомление о Безопасности:',
      securityNoticeBody: 'Если вы не запрашивали сброс пароля, проигнорируйте это письмо. Ваш аккаунт остается в безопасности.',
    },
    bindEmail: {
      subject: 'Подтвердить Ваш Email - FileUni',
      heading: 'Подтвердить Ваш Email',
      intro: 'Пожалуйста, нажмите кнопку ниже, чтобы подтвердить адрес электронной почты для вашего аккаунта FileUni.',
      action: 'Подтвердить Email',
      ignore: 'Если вы не запрашивали это, проигнорируйте это письмо.',
      securityNoticeTitle: 'Уведомление о Безопасности:',
      securityNoticeBody: 'Если вы не запрашивали подтверждение email, проигнорируйте это письмо.',
    },
    feedbackNotification: {
      subject: '[FileUni] Новый Отзыв',
      heading: 'Новый Отзыв',
      submitter: 'Отправитель',
      title: 'Заголовок',
      content: 'Содержание',
      action: 'Смотреть в Админ-панели',
    },
    feedbackReply: {
      subject: '[FileUni] Новый Ответ на Ваш Отзыв',
      heading: 'Ответ на Отзыв',
      introPrefix: 'Ваш отзыв',
      introSuffix: 'получил новый ответ от нашей команды.',
      reply: 'Ответ',
      action: 'Смотреть Полный Диалог',
    },
  },
  ja: {
    brand: 'FileUni',
    automated: 'これは FileUni からの自動送信メッセージです。',
    noReply: '返信しないでください。',
    actionTokenValidFor: `このリンクは ${ACTION_TOKEN_TTL_MINUTES} 分間有効です。`,
    actionTokenExpiresAt: '有効期限',
    resetPassword: {
      subject: 'パスワードのリセット - FileUni',
      heading: 'パスワードのリセット',
      intro: 'パスワードのリセットがリクエストされました。下のボタンをクリックして新しいパスワードを設定してください。',
      action: 'パスワードをリセット',
      ignore: 'このリクエストを行っていない場合は、このメールを無視してください。',
      securityNoticeTitle: 'セキュリティに関する注意：',
      securityNoticeBody: 'このパスワードリセットをリクエストしていない場合は、このメールを無視してください。アカウントは安全です。',
    },
    bindEmail: {
      subject: 'メールアドレスの確認 - FileUni',
      heading: 'メールアドレスの確認',
      intro: '下のボタンをクリックして、FileUni アカウントのメールアドレスを確認してください。',
      action: 'メールを確認',
      ignore: 'このリクエストを行っていない場合は、このメールを無視してください。',
      securityNoticeTitle: 'セキュリティに関する注意：',
      securityNoticeBody: 'このメール確認をリクエストしていない場合は、このメールを無視してください。',
    },
    feedbackNotification: {
      subject: '[FileUni] 新しいフィードバック',
      heading: '新しいフィードバック',
      submitter: '送信者',
      title: 'タイトル',
      content: '内容',
      action: '管理パネルで表示',
    },
    feedbackReply: {
      subject: '[FileUni] フィードバックへの新しい返信',
      heading: 'フィードバックへの返信',
      introPrefix: 'あなたのフィードバック',
      introSuffix: 'にチームから新しい返信がありました。',
      reply: '返信',
      action: '会話全体を表示',
    },
  },
} as Record<Lang, EmailCopy>;

EMAIL_COPY['zh-Hant'] = toTraditionalChineseDeep(EMAIL_COPY['zh-CN'] as unknown as Record<string, unknown>) as unknown as EmailCopy;

export function getCopy(lang: Lang): EmailCopy {
  return EMAIL_COPY[lang];
}


export function escapeHtml(input: string): string {
  return input
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}


export function preserveLineBreaks(input: string): string {
  return escapeHtml(input).replaceAll('\n', '<br />');
}


export function buildTokenExpiryBlock(token: string, lang: Lang): { text: string; html: string } {
  const copy = getCopy(lang);
  const expiresAt = getActionTokenExpiry(token);
  const dateLocale = getLangMeta(lang).dateLocale;
  const expiresAtText = expiresAt
    ? new Intl.DateTimeFormat(dateLocale, {
        dateStyle: 'medium',
        timeStyle: 'short',
        timeZone: 'Asia/Shanghai',
      }).format(new Date(expiresAt * 1000))
    : null;
  const expiresAtLine = expiresAtText ? `${copy.actionTokenExpiresAt}: ${expiresAtText}` : null;

  return {
    text: [copy.actionTokenValidFor, expiresAtLine].filter(Boolean).join('\n'),
    html: [copy.actionTokenValidFor, expiresAtLine].filter(Boolean).join('<br />'),
  };
}


export function wrapEmailHtml(content: string, footer: string): string {
  return `
    <div style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; max-width: 600px; margin: 0 auto; padding: 20px;">
      ${content}
      <p style="color: #94a3b8; font-size: 12px; text-align: center; border-top: 1px solid #e2e8f0; padding-top: 20px;">
        ${footer}
      </p>
    </div>
  `;
}
