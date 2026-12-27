import type { Lang } from './routing';
import { defineLocaleBundle } from './core';
import { adminDashboard, adminDashboardTranslationsEn } from './admin-dashboard';
import { pickLocalized } from './helpers';
const adminUserEdit = defineLocaleBundle({
  en: {
    updateEmail: 'Update Email',
    resetPassword: 'Reset Password',
    user: 'User',
    newEmail: 'New Email Address',
    newSecurePassword: 'New Secure Password',
    emailPlaceholder: 'user@example.com',
    passwordPlaceholder: 'Min 8 characters',
    cancel: 'Cancel',
    update: 'Update',
    reset: 'Reset',
    operationFailed: 'Operation failed',
    unexpectedError: 'An unexpected error occurred',
  },
  'zh-CN': {
    updateEmail: '更新邮箱',
    resetPassword: '重置密码',
    user: '用户',
    newEmail: '新邮箱地址',
    newSecurePassword: '新安全密码',
    emailPlaceholder: 'user@example.com',
    passwordPlaceholder: '至少 8 个字符',
    cancel: '取消',
    update: '更新',
    reset: '重置',
    operationFailed: '操作失败',
    unexpectedError: '发生意外错误',
  },
  es: {
    updateEmail: 'Actualizar correo',
    resetPassword: 'Restablecer contraseña',
    user: 'Usuario',
    newEmail: 'Nueva dirección de correo',
    newSecurePassword: 'Nueva contraseña segura',
    emailPlaceholder: 'user@example.com',
    passwordPlaceholder: 'Mínimo 8 caracteres',
    cancel: 'Cancelar',
    update: 'Actualizar',
    reset: 'Restablecer',
    operationFailed: 'La operación falló',
    unexpectedError: 'Ocurrió un error inesperado',
  },
  de: {
    updateEmail: 'E-Mail aktualisieren',
    resetPassword: 'Passwort zurücksetzen',
    user: 'Benutzer',
    newEmail: 'Neue E-Mail-Adresse',
    newSecurePassword: 'Neues sicheres Passwort',
    emailPlaceholder: 'user@example.com',
    passwordPlaceholder: 'Mindestens 8 Zeichen',
    cancel: 'Abbrechen',
    update: 'Aktualisieren',
    reset: 'Zurücksetzen',
    operationFailed: 'Vorgang fehlgeschlagen',
    unexpectedError: 'Ein unerwarteter Fehler ist aufgetreten',
  },
  fr: {
    updateEmail: 'Mettre à jour l’e-mail',
    resetPassword: 'Réinitialiser le mot de passe',
    user: 'Utilisateur',
    newEmail: 'Nouvelle adresse e-mail',
    newSecurePassword: 'Nouveau mot de passe sécurisé',
    emailPlaceholder: 'user@example.com',
    passwordPlaceholder: '8 caractères minimum',
    cancel: 'Annuler',
    update: 'Mettre à jour',
    reset: 'Réinitialiser',
    operationFailed: 'Échec de l’opération',
    unexpectedError: 'Une erreur inattendue est survenue',
  },
  ru: {
    updateEmail: 'Обновить e-mail',
    resetPassword: 'Сбросить пароль',
    user: 'Пользователь',
    newEmail: 'Новый адрес e-mail',
    newSecurePassword: 'Новый надежный пароль',
    emailPlaceholder: 'user@example.com',
    passwordPlaceholder: 'Минимум 8 символов',
    cancel: 'Отмена',
    update: 'Обновить',
    reset: 'Сбросить',
    operationFailed: 'Операция не удалась',
    unexpectedError: 'Произошла непредвиденная ошибка',
  },
  ja: {
    updateEmail: 'メールを更新',
    resetPassword: 'パスワードをリセット',
    user: 'ユーザー',
    newEmail: '新しいメールアドレス',
    newSecurePassword: '新しい安全なパスワード',
    emailPlaceholder: 'user@example.com',
    passwordPlaceholder: '8文字以上',
    cancel: 'キャンセル',
    update: '更新',
    reset: 'リセット',
    operationFailed: '操作に失敗しました',
    unexpectedError: '予期しないエラーが発生しました',
  },
});


export function getAdminDashboardMessages(lang: Lang) {
  return pickLocalized(adminDashboard, lang) as Record<string, string>;
}


export function getAdminUserEditMessages(lang: Lang) {
  return pickLocalized(adminUserEdit, lang);
}

export { adminDashboardTranslationsEn };
