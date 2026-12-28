import { defineLocaleBundle, type LocaleShape } from '@/i18n/core';
import type { FrontendResourceLocale } from '@/i18n/locale-adapter';
const errorsBundle = defineLocaleBundle({
    en: {
        "INTERNAL_ERROR": "Internal server error, please try again later",
        "TOO_MANY_ATTEMPTS": "Too many failed attempts, please try again later",
        "PERMISSION_DENIED": "Access denied: insufficient permissions",
        "INVALID_PARAMETER": "Invalid request parameter",
        "client_password_not_found": "Client password not found",
        "client_password_limit_reached": "You have reached the client password limit. Revoke one you no longer use, then try again.",
        "invalid_client_password_name": "Enter a client password name of up to 64 characters.",
        "INVALID_PASSWORD": "The account password is incorrect."
    },
    'zh-CN': {
        "INTERNAL_ERROR": "系统内部错误，请稍后再试",
        "TOO_MANY_ATTEMPTS": "尝试次数过多，请稍后再试",
        "PERMISSION_DENIED": "拒绝访问：权限不足",
        "INVALID_PARAMETER": "请求参数无效",
        "client_password_not_found": "找不到这个客户端密码",
        "client_password_limit_reached": "客户端密码数量已达上限。请先作废一个不再使用的，再重试。",
        "invalid_client_password_name": "客户端密码名称不能为空，最多 64 个字符。",
        "INVALID_PASSWORD": "账号密码不正确。"
    },
    es: {
        "INTERNAL_ERROR": "Error interno del servidor, inténtelo más tarde",
        "TOO_MANY_ATTEMPTS": "Demasiados intentos fallidos, inténtelo más tarde",
        "PERMISSION_DENIED": "Acceso denegado: permisos insuficientes",
        "INVALID_PARAMETER": "Parámetro de solicitud no válido",
        "client_password_not_found": "Contraseña de cliente no encontrada",
        "client_password_limit_reached": "Ha alcanzado el límite de contraseñas de cliente. Revoque una que ya no use y vuelva a intentarlo.",
        "invalid_client_password_name": "Introduzca un nombre de contraseña de cliente de hasta 64 caracteres.",
        "INVALID_PASSWORD": "La contraseña de la cuenta es incorrecta."
    },
    de: {
        "INTERNAL_ERROR": "Interner Serverfehler, bitte versuchen Sie es später erneut",
        "TOO_MANY_ATTEMPTS": "Zu viele fehlgeschlagene Versuche, bitte versuchen Sie es später erneut",
        "PERMISSION_DENIED": "Zugriff verweigert: unzureichende Berechtigungen",
        "INVALID_PARAMETER": "Ungültiger Anfrageparameter",
        "client_password_not_found": "Client-Passwort nicht gefunden",
        "client_password_limit_reached": "Sie haben das Limit für Client-Passwörter erreicht. Widerrufen Sie ein nicht mehr verwendetes Passwort und versuchen Sie es erneut.",
        "invalid_client_password_name": "Geben Sie einen Namen für das Client-Passwort mit höchstens 64 Zeichen ein.",
        "INVALID_PASSWORD": "Das Kontopasswort ist falsch."
    },
    fr: {
        "INTERNAL_ERROR": "Erreur interne du serveur, veuillez réessayer plus tard",
        "TOO_MANY_ATTEMPTS": "Trop de tentatives échouées, veuillez réessayer plus tard",
        "PERMISSION_DENIED": "Accès refusé : permissions insuffisantes",
        "INVALID_PARAMETER": "Paramètre de requête invalide",
        "client_password_not_found": "Mot de passe client introuvable",
        "client_password_limit_reached": "Vous avez atteint la limite de mots de passe client. Révoquez-en un que vous n'utilisez plus, puis réessayez.",
        "invalid_client_password_name": "Saisissez un nom de mot de passe client de 64 caractères maximum.",
        "INVALID_PASSWORD": "Le mot de passe du compte est incorrect."
    },
    ru: {
        "INTERNAL_ERROR": "Внутренняя ошибка сервера, попробуйте позже",
        "TOO_MANY_ATTEMPTS": "Слишком много неудачных попыток, попробуйте позже",
        "PERMISSION_DENIED": "Доступ запрещен: недостаточно прав",
        "INVALID_PARAMETER": "Неверный параметр запроса",
        "client_password_not_found": "Пароль для клиента не найден",
        "client_password_limit_reached": "Достигнут лимит паролей для клиентов. Отзовите один неиспользуемый пароль и повторите попытку.",
        "invalid_client_password_name": "Введите название пароля для клиента длиной до 64 символов.",
        "INVALID_PASSWORD": "Пароль учётной записи неверен."
    },
    ja: {
        "INTERNAL_ERROR": "サーバー内部エラーです。しばらくしてから再度お試しください",
        "TOO_MANY_ATTEMPTS": "失敗回数が多すぎます。しばらくしてから再度お試しください",
        "PERMISSION_DENIED": "アクセス拒否: 権限が不足しています",
        "INVALID_PARAMETER": "リクエストパラメータが無効です",
        "client_password_not_found": "クライアントパスワードが見つかりません",
        "client_password_limit_reached": "クライアントパスワードの上限に達しています。使っていないものを1つ無効化してから、もう一度お試しください。",
        "invalid_client_password_name": "クライアントパスワードの名前を64文字以内で入力してください。",
        "INVALID_PASSWORD": "アカウントパスワードが正しくありません。"
    }
});
type ErrorMessages = LocaleShape<(typeof errorsBundle)['en']>;
export const errorsByResourceLocale = {
    'zh-CN': errorsBundle['zh-CN'],
  'zh-Hant': errorsBundle['zh-Hant'],
  en: errorsBundle.en,
    es: errorsBundle.es,
    de: errorsBundle.de,
    fr: errorsBundle.fr,
    ru: errorsBundle.ru,
    ja: errorsBundle.ja,
} satisfies Record<FrontendResourceLocale, ErrorMessages>;
