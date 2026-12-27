import type { Lang } from './routing';
import { defineLocaleBundle } from './core';

export const demoPageCopy = defineLocaleBundle({
  en: {
    metaTitle: 'Demo Site',
    metaDescription:
      'Try FileUni online with the demo site. Explore key views with pre-configured credentials.',
    heroBadge: 'Live Demo',
    heroTitle: 'Try FileUni',
    heroAccent: 'Online Demo',
    heroDesc:
      'Explore FileUni right in your browser. The demo site is pre-configured so you can look around immediately.',
    demoUrl: 'https://demo.fileuni.com',
    demoButtonLabel: 'Enter Demo Site',
    credentialsTitle: 'Demo Credentials',
    credentialsDesc: 'Use this account to enter the demo site quickly.',
    usernameLabel: 'Username',
    passwordLabel: 'Password',
    copyButtonLabel: 'Copy',
    copiedLabel: 'Copied',
    notesTitle: 'What To Expect',
    notes: {
      previewNotice: {
        title: 'Preview Environment',
        desc: 'This demo uses a simulated backend, so some live operations are unavailable.',
      },
      selfHostRecommended: {
        title: 'For Full Testing',
        desc:
          'If you want full testing, run your own FileUni instance. The GUI app usually takes about a minute to set up.',
      },
    },
    launchModalTitle: 'Before Entering the Demo Site',
    launchCheckboxLabel: 'I have read and understood the notes above',
    launchConfirmButton: 'Enter Demo Site',
    launchCancelButton: 'Cancel',
  },
  'zh-CN': {
    metaTitle: '演示站点',
    metaDescription: '通过在线演示站点体验 FileUni。使用预设账号即可快速查看核心界面。',
    heroBadge: '在线演示',
    heroTitle: '体验 FileUni',
    heroAccent: '在线演示',
    heroDesc: '在浏览器中直接查看 FileUni。演示站点已预配置，无需注册即可立即进入。',
    demoUrl: 'https://demo.fileuni.com',
    demoButtonLabel: '进入演示站点',
    credentialsTitle: '演示账号',
    credentialsDesc: '使用以下账号可快速进入演示站点。',
    usernameLabel: '用户名',
    passwordLabel: '密码',
    copyButtonLabel: '复制',
    copiedLabel: '已复制',
    notesTitle: '使用说明',
    notes: {
      previewNotice: {
        title: '演示环境',
        desc: '当前演示站使用模拟后端，因此部分真实操作不可用。',
      },
      selfHostRecommended: {
        title: '完整测试',
        desc: '如果你需要完整体验，建议自行部署。下载 GUI 版后双击打开，通常 1 分钟左右即可完成配置。',
      },
    },
    launchModalTitle: '进入演示站点前',
    launchCheckboxLabel: '我已阅读并理解以上说明',
    launchConfirmButton: '进入演示站点',
    launchCancelButton: '取消',
  },
  es: {
    metaTitle: 'Sitio de demostración',
    metaDescription:
      'Prueba FileUni en línea con el sitio de demostración. Explora las vistas clave con credenciales preconfiguradas.',
    heroBadge: 'Demostración en vivo',
    heroTitle: 'Prueba FileUni',
    heroAccent: 'Demostración en línea',
    heroDesc:
      'Explora FileUni directamente en tu navegador. El sitio de demostración está preconfigurado para que puedas entrar de inmediato.',
    demoUrl: 'https://demo.fileuni.com',
    demoButtonLabel: 'Entrar al sitio de demostración',
    credentialsTitle: 'Credenciales de demostración',
    credentialsDesc: 'Usa esta cuenta para entrar rápidamente al sitio de demostración.',
    usernameLabel: 'Usuario',
    passwordLabel: 'Contraseña',
    copyButtonLabel: 'Copiar',
    copiedLabel: 'Copiado',
    notesTitle: 'Qué esperar',
    notes: {
      previewNotice: {
        title: 'Entorno de demostración',
        desc:
          'Esta demostración usa un backend simulado, por lo que algunas operaciones reales no están disponibles.',
      },
      selfHostRecommended: {
        title: 'Pruebas completas',
        desc:
          'Si quieres una prueba completa, ejecuta tu propia instancia de FileUni. La aplicación GUI suele configurarse en alrededor de un minuto.',
      },
    },
    launchModalTitle: 'Antes de entrar al sitio de demostración',
    launchCheckboxLabel: 'He leído y comprendido las notas anteriores',
    launchConfirmButton: 'Entrar al sitio de demostración',
    launchCancelButton: 'Cancelar',
  },
  de: {
    metaTitle: 'Demo-Seite',
    metaDescription:
      'Teste FileUni online mit der Demo-Seite. Entdecke zentrale Ansichten mit vorkonfigurierten Zugangsdaten.',
    heroBadge: 'Live-Demo',
    heroTitle: 'FileUni testen',
    heroAccent: 'Online-Demo',
    heroDesc:
      'Entdecke FileUni direkt in deinem Browser. Die Demo-Seite ist vorkonfiguriert, sodass du sofort hineinschauen kannst.',
    demoUrl: 'https://demo.fileuni.com',
    demoButtonLabel: 'Demo-Seite öffnen',
    credentialsTitle: 'Demo-Zugangsdaten',
    credentialsDesc: 'Mit diesem Konto kommst du schnell in die Demo-Seite.',
    usernameLabel: 'Benutzername',
    passwordLabel: 'Passwort',
    copyButtonLabel: 'Kopieren',
    copiedLabel: 'Kopiert',
    notesTitle: 'Hinweise',
    notes: {
      previewNotice: {
        title: 'Demo-Umgebung',
        desc:
          'Diese Demo verwendet ein simuliertes Backend. Daher sind einige echte Vorgänge nicht verfügbar.',
      },
      selfHostRecommended: {
        title: 'Für vollständige Tests',
        desc:
          'Wenn du vollständig testen möchtest, betreibe deine eigene FileUni-Instanz. Die GUI-App ist meist in etwa einer Minute eingerichtet.',
      },
    },
    launchModalTitle: 'Vor dem Betreten der Demo-Seite',
    launchCheckboxLabel: 'Ich habe die Hinweise oben gelesen und verstanden',
    launchConfirmButton: 'Demo-Seite öffnen',
    launchCancelButton: 'Abbrechen',
  },
  fr: {
    metaTitle: 'Site de démonstration',
    metaDescription:
      'Essayez FileUni en ligne avec le site de démonstration. Explorez les vues clés avec des identifiants préconfigurés.',
    heroBadge: 'Démo en direct',
    heroTitle: 'Essayez FileUni',
    heroAccent: 'Démo en ligne',
    heroDesc:
      'Explorez FileUni directement dans votre navigateur. Le site de démonstration est préconfiguré pour une découverte immédiate.',
    demoUrl: 'https://demo.fileuni.com',
    demoButtonLabel: 'Accéder au site de démonstration',
    credentialsTitle: 'Identifiants de démonstration',
    credentialsDesc: 'Utilisez ce compte pour accéder rapidement au site de démonstration.',
    usernameLabel: "Nom d'utilisateur",
    passwordLabel: 'Mot de passe',
    copyButtonLabel: 'Copier',
    copiedLabel: 'Copié',
    notesTitle: 'À savoir',
    notes: {
      previewNotice: {
        title: 'Environnement de démonstration',
        desc:
          'Cette démo utilise un backend simulé. Certaines opérations réelles ne sont donc pas disponibles.',
      },
      selfHostRecommended: {
        title: 'Tests complets',
        desc:
          'Pour un test complet, lancez votre propre instance FileUni. L\'application GUI se configure généralement en environ une minute.',
      },
    },
    launchModalTitle: 'Avant d\'entrer sur le site de démonstration',
    launchCheckboxLabel: 'J\'ai lu et compris les notes ci-dessus',
    launchConfirmButton: 'Accéder au site de démonstration',
    launchCancelButton: 'Annuler',
  },
  ru: {
    metaTitle: 'Демо-сайт',
    metaDescription:
      'Попробуйте FileUni онлайн на демо-сайте. Изучите ключевые экраны с заранее подготовленными данными для входа.',
    heroBadge: 'Живая демонстрация',
    heroTitle: 'Попробуйте FileUni',
    heroAccent: 'Онлайн-демонстрация',
    heroDesc:
      'Изучайте FileUni прямо в браузере. Демо-сайт уже настроен, поэтому можно войти сразу.',
    demoUrl: 'https://demo.fileuni.com',
    demoButtonLabel: 'Перейти на демо-сайт',
    credentialsTitle: 'Учётные данные демо-сайта',
    credentialsDesc: 'Используйте эту учётную запись, чтобы быстро войти на демо-сайт.',
    usernameLabel: 'Имя пользователя',
    passwordLabel: 'Пароль',
    copyButtonLabel: 'Копировать',
    copiedLabel: 'Скопировано',
    notesTitle: 'Что важно знать',
    notes: {
      previewNotice: {
        title: 'Демо-среда',
        desc:
          'Это демо использует имитированный backend, поэтому часть реальных операций недоступна.',
      },
      selfHostRecommended: {
        title: 'Полное тестирование',
        desc:
          'Если вам нужен полный тест, запустите собственный экземпляр FileUni. GUI-приложение обычно настраивается примерно за минуту.',
      },
    },
    launchModalTitle: 'Перед входом на демо-сайт',
    launchCheckboxLabel: 'Я прочитал и понял примечания выше',
    launchConfirmButton: 'Перейти на демо-сайт',
    launchCancelButton: 'Отмена',
  },
  ja: {
    metaTitle: 'デモサイト',
    metaDescription:
      'デモサイトで FileUni をオンラインでお試しください。事前設定された認証情報で主要画面を確認できます。',
    heroBadge: 'ライブデモ',
    heroTitle: 'FileUni を試す',
    heroAccent: 'オンラインデモ',
    heroDesc:
      'ブラウザで直接 FileUni を確認できます。デモサイトは事前設定済みなので、すぐに入れます。',
    demoUrl: 'https://demo.fileuni.com',
    demoButtonLabel: 'デモサイトに入る',
    credentialsTitle: 'デモ用認証情報',
    credentialsDesc: '以下のアカウントですぐにデモサイトへ入れます。',
    usernameLabel: 'ユーザー名',
    passwordLabel: 'パスワード',
    copyButtonLabel: 'コピー',
    copiedLabel: 'コピー済み',
    notesTitle: 'ご利用前に',
    notes: {
      previewNotice: {
        title: 'デモ環境',
        desc:
          'このデモはシミュレーションされたバックエンドを使用しているため、一部の実操作は利用できません。',
      },
      selfHostRecommended: {
        title: '完全に試すには',
        desc:
          '完全に試したい場合は、ご自身の FileUni インスタンスを起動してください。GUI 版は通常 1 分ほどで設定できます。',
      },
    },
    launchModalTitle: 'デモサイトに入る前に',
    launchCheckboxLabel: '上記の内容を読み、理解しました',
    launchConfirmButton: 'デモサイトに入る',
    launchCancelButton: 'キャンセル',
  },
});

export type DemoPageCopy = (typeof demoPageCopy)['en'];

export function getDemoPageCopy(lang: Lang) {
  return demoPageCopy[lang];
}
