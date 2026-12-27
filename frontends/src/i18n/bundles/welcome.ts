import { defineLocaleBundle } from '@/i18n/core';
import type { FrontendResourceLocale } from '@/i18n/locale-adapter';
const welcomeBundle = defineLocaleBundle({
    en: {
        title: 'Welcome to FileUni',
        subtitle: 'Start your beautiful day',
        getStarted: 'Login',
        userCenter: 'User Center',
        fileManager: 'File Manager',
        cacheManager: 'Cache management and cleanup',
        badgeFast: 'Blazing Fast',
        badgeSecure: 'Secure Core',
        badgeModular: 'Modular'
    },
    'zh-CN': {
        title: '欢迎使用 FileUni',
        subtitle: '开启美好的一天',
        getStarted: '登录',
        userCenter: '个人中心',
        fileManager: '文件管理',
        cacheManager: '缓存管理与清理',
        badgeFast: '极速',
        badgeSecure: '安全核心',
        badgeModular: '模块化'
    },
    es: {
        title: 'Bienvenido a FileUni',
        subtitle: 'Comience su hermoso día',
        getStarted: 'Iniciar sesión',
        userCenter: 'Centro de usuario',
        fileManager: 'Gestor de archivos',
        cacheManager: 'Gestión y limpieza de caché',
        badgeFast: 'Muy rápido',
        badgeSecure: 'Núcleo seguro',
        badgeModular: 'Modular'
    },
    de: {
        title: 'Willkommen bei FileUni',
        subtitle: 'Starten Sie Ihren schönen Tag',
        getStarted: 'Anmelden',
        userCenter: 'Benutzerzentrum',
        fileManager: 'Dateimanager',
        cacheManager: 'Cache-Verwaltung und Bereinigung',
        badgeFast: 'Blitzschnell',
        badgeSecure: 'Sicherer Kern',
        badgeModular: 'Modular'
    },
    fr: {
        title: 'Bienvenue sur FileUni',
        subtitle: 'Commencez votre belle journée',
        getStarted: 'Se connecter',
        userCenter: 'Centre utilisateur',
        fileManager: 'Gestionnaire de fichiers',
        cacheManager: 'Gestion et nettoyage du cache',
        badgeFast: 'Ultra rapide',
        badgeSecure: 'Noyau sécurisé',
        badgeModular: 'Modulaire'
    },
    ru: {
        title: 'Добро пожаловать в FileUni',
        subtitle: 'Начните свой прекрасный день',
        getStarted: 'Войти',
        userCenter: 'Центр пользователя',
        fileManager: 'Файловый менеджер',
        cacheManager: 'Управление и очистка кэша',
        badgeFast: 'Очень быстро',
        badgeSecure: 'Безопасное ядро',
        badgeModular: 'Модульность'
    },
    ja: {
        title: 'FileUniへようこそ',
        subtitle: '素晴らしい一日を始めましょう',
        getStarted: 'ログイン',
        userCenter: 'ユーザーセンター',
        fileManager: 'ファイルマネージャー',
        cacheManager: 'キャッシュの管理とクリーンアップ',
        badgeFast: '高速',
        badgeSecure: '安全なコア',
        badgeModular: 'モジュール式'
    }
});
type WelcomeMessages = {
    [Key in keyof (typeof welcomeBundle)['en']]: string;
};
export const welcomeByResourceLocale = {
    'zh-CN': welcomeBundle['zh-CN'],
  'zh-Hant': welcomeBundle['zh-Hant'],
  en: welcomeBundle.en,
    es: welcomeBundle.es,
    de: welcomeBundle.de,
    fr: welcomeBundle.fr,
    ru: welcomeBundle.ru,
    ja: welcomeBundle.ja,
} satisfies Record<FrontendResourceLocale, WelcomeMessages>;
