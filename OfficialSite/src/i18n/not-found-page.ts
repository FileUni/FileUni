import type { Lang } from './routing';
import { defineLocaleBundle } from './core';

const notFoundPageCopy = defineLocaleBundle({
  en: {
    title: 'Page Not Found',
    code: '404',
    heading: 'Oops, this page got lost',
    description: "The page you're looking for doesn't exist or has been moved. Please check the URL or use the links below to navigate.",
    backHome: 'Back to Home',
    goBack: 'Go Back',
    docs: 'Documentation',
    feedback: 'Feedback',
  },
  'zh-CN': {
    title: '页面未找到',
    code: '404',
    heading: '哎呀，这个页面走丢了',
    description: '您访问的页面不存在或已被移动。请检查 URL 是否正确，或使用下方链接导航。',
    backHome: '返回首页',
    goBack: '返回上一页',
    docs: '查看文档',
    feedback: '问题反馈',
  },
  es: {
    title: 'Página No Encontrada',
    code: '404',
    heading: 'Vaya, esta página se perdió',
    description: 'La página que buscas no existe o ha sido movida. Por favor, verifica la URL o usa los enlaces a continuación para navegar.',
    backHome: 'Volver al Inicio',
    goBack: 'Volver Atrás',
    docs: 'Documentación',
    feedback: 'Comentarios',
  },
  de: {
    title: 'Seite Nicht Gefunden',
    code: '404',
    heading: 'Hoppla, diese Seite wurde verloren',
    description: 'Die gesuchte Seite existiert nicht oder wurde verschoben. Bitte überprüfen Sie die URL oder verwenden Sie die Links unten zur Navigation.',
    backHome: 'Zurück zur Startseite',
    goBack: 'Zurück',
    docs: 'Dokumentation',
    feedback: 'Feedback',
  },
  fr: {
    title: 'Page Non Trouvée',
    code: '404',
    heading: 'Oups, cette page a disparu',
    description: 'La page que vous recherchez n\'existe pas ou a été déplacée. Veuillez vérifier l\'URL ou utiliser les liens ci-dessous pour naviguer.',
    backHome: 'Retour à l\'Accueil',
    goBack: 'Retour',
    docs: 'Documentation',
    feedback: 'Commentaires',
  },
  ru: {
    title: 'Страница Не Найдена',
    code: '404',
    heading: 'Упс, эта страница потерялась',
    description: 'Страница, которую вы ищете, не существует или была перемещена. Пожалуйста, проверьте URL или используйте ссылки ниже для навигации.',
    backHome: 'Вернуться на Главную',
    goBack: 'Назад',
    docs: 'Документация',
    feedback: 'Обратная связь',
  },
  ja: {
    title: 'ページが見つかりません',
    code: '404',
    heading: 'おっと、このページは見つかりません',
    description: 'お探しのページは存在しないか、移動されました。URLを確認するか、以下のリンクを使用して移動してください。',
    backHome: 'ホームに戻る',
    goBack: '戻る',
    docs: 'ドキュメント',
    feedback: 'フィードバック',
  },
});

export function getNotFoundPageCopy(lang: Lang) {
  return notFoundPageCopy[lang];
}
