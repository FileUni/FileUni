import type { Lang } from './routing';
import { defineLocaleBundle } from './core';
import { toTraditionalChineseDeep } from './core';


export function getLocaleCopy<T>(copy: Record<Lang, T>, lang: Lang): T {
  if (copy[lang]) {
    return copy[lang];
  }
  if (lang === 'zh-Hant' && copy['zh-CN']) {
    return toTraditionalChineseDeep(copy['zh-CN'] as Record<string, unknown>) as T;
  }
  return copy.en;
}

const marketingMetaDownload = defineLocaleBundle({
  en: {
    title: 'Download',
    description: 'Download FileUni from GitHub releases, with stable and prerelease channels plus Docker and one-line install guides.',
  },
  'zh-CN': {
    title: '下载',
    description: '实时读取 GitHub Releases 的 FileUni 下载页，区分正式版与预发布版，并提供 Docker 与在线安装说明。',
  },
  es: {
    title: 'Descargar',
    description: 'Descarga FileUni desde GitHub Releases, con canales estable y prerelease, además de Docker y guías de instalación de una sola línea.',
  },
  de: {
    title: 'Download',
    description: 'Laden Sie FileUni aus GitHub Releases herunter, mit Stable- und Prerelease-Kanälen sowie Docker- und One-Line-Installationsanleitungen.',
  },
  fr: {
    title: 'Télécharger',
    description: 'Téléchargez FileUni depuis GitHub Releases, avec les canaux stable et prerelease, ainsi que Docker et des guides d\'installation en une ligne.',
  },
  ru: {
    title: 'Скачать',
    description: 'Скачайте FileUni из GitHub Releases: стабильный и prerelease каналы, а также Docker и инструкции установки одной командой.',
  },
  ja: {
    title: 'ダウンロード',
    description: 'GitHub Releases から FileUni をダウンロードできます。Stable / Prerelease の各チャンネルに加え、Docker とワンライナーのインストール手順も用意しています。',
  },
});

const marketingMetaUpdate = defineLocaleBundle({
  en: {
    title: 'Update',
    description: 'Upgrade guidance for FileUni based on your current target platform and installation channel.',
  },
  'zh-CN': {
    title: '升级',
    description: '根据当前平台与安装渠道，为 FileUni 提供对应的升级说明与操作建议。',
  },
  es: {
    title: 'Actualizar',
    description: 'Guía de actualización de FileUni según tu plataforma objetivo y el canal de instalación.',
  },
  de: {
    title: 'Update',
    description: 'Upgrade-Anleitung für FileUni basierend auf Ihrer Zielplattform und dem Installationskanal.',
  },
  fr: {
    title: 'Mise à jour',
    description: 'Guide de mise à jour de FileUni selon votre plateforme cible et votre canal d\'installation.',
  },
  ru: {
    title: 'Обновление',
    description: 'Руководство по обновлению FileUni в зависимости от вашей платформы и канала установки.',
  },
  ja: {
    title: 'アップデート',
    description: '現在のターゲット環境とインストール経路に基づく FileUni のアップグレード手順です。',
  },
});

type MarketingPageMetaItem = (typeof marketingMetaDownload)['en'];
const layoutByLang = defineLocaleBundle({
  en: {
    nav: {
      home: 'Home',
      features: 'Features',
      download: 'Download',
      docs: 'Docs',
      pro: 'Pro',
      demo: 'Demo',
      adminPortal: 'Admin Portal',
    },
    auth: {
      account: 'Account',
      dashboard: 'Dashboard',
      feedback: 'Feedback',
      settings: 'Settings',
      logout: 'Logout',
      login: 'Login',
      register: 'Register',
    },
    footer: {
      privacy: 'Privacy Policy',
      terms: 'Terms of Service',
      productTitle: 'Product',
      supportTitle: 'Support & Community',
      downloadCenter: 'Download Center',
      docsCenter: 'Documentation',
      changelog: 'Changelog',
      githubCommunity: 'GitHub Discussions',
      contact: 'Contact Us',
    },
    footerTagline:
      'FileUni is a next-generation file platform built for performance, security, and extensibility, with Nextcloud client compatibility across WebDAV, file management, favorites, shares, and media flows.',
  },
  'zh-CN': {
    nav: {
      home: '首页',
      features: '特性',
      download: '下载',
      docs: '文档',
      pro: 'Pro',
      demo: '演示',
      adminPortal: '管理后台',
    },
    auth: {
      account: '我的账户',
      dashboard: '个人中心',
      feedback: '问题反馈',
      settings: '账户设置',
      logout: '退出登录',
      login: '登录',
      register: '注册',
    },
    footer: {
      privacy: '隐私政策',
      terms: '服务条款',
      productTitle: '产品',
      supportTitle: '支持与社区',
      downloadCenter: '下载中心',
      docsCenter: '文档中心',
      changelog: '更新日志',
      githubCommunity: 'GitHub 社区',
      contact: '联系我们',
    },
    footerTagline:
      'FileUni 是一个面向性能、安全与可扩展性的下一代文件平台，并强调对 Nextcloud 客户端在 WebDAV、文件管理、收藏、分享与媒体流程上的兼容。',
  },
  es: {
    nav: {
      home: 'Inicio',
      features: 'Características',
      download: 'Descargar',
      docs: 'Documentación',
      pro: 'Pro',
      demo: 'Demo',
      adminPortal: 'Portal de administración',
    },
    auth: {
      account: 'Cuenta',
      dashboard: 'Panel',
      feedback: 'Comentarios',
      settings: 'Ajustes',
      logout: 'Cerrar sesión',
      login: 'Iniciar sesión',
      register: 'Registrarse',
    },
    footer: {
      privacy: 'Política de privacidad',
      terms: 'Términos del servicio',
      productTitle: 'Producto',
      supportTitle: 'Soporte y comunidad',
      downloadCenter: 'Centro de descargas',
      docsCenter: 'Documentación',
      changelog: 'Registro de cambios',
      githubCommunity: 'Debates de GitHub',
      contact: 'Contáctanos',
    },
    footerTagline:
      'FileUni es una plataforma de archivos de nueva generación centrada en rendimiento, seguridad y extensibilidad, con compatibilidad con clientes Nextcloud en WebDAV, gestión de archivos, favoritos, comparticiones y flujos de medios.',
  },
  de: {
    nav: {
      home: 'Startseite',
      features: 'Funktionen',
      download: 'Herunterladen',
      docs: 'Dokumentation',
      pro: 'Pro',
      demo: 'Demo',
      adminPortal: 'Admin-Portal',
    },
    auth: {
      account: 'Konto',
      dashboard: 'Übersicht',
      feedback: 'Rückmeldung',
      settings: 'Einstellungen',
      logout: 'Abmelden',
      login: 'Anmelden',
      register: 'Registrieren',
    },
    footer: {
      privacy: 'Datenschutzrichtlinie',
      terms: 'Nutzungsbedingungen',
      productTitle: 'Produkt',
      supportTitle: 'Support und Community',
      downloadCenter: 'Download-Center',
      docsCenter: 'Dokumentation',
      changelog: 'Änderungsprotokoll',
      githubCommunity: 'GitHub-Diskussionen',
      contact: 'Kontakt',
    },
    footerTagline:
      'FileUni ist eine Dateiplattform der nächsten Generation für Leistung, Sicherheit und Erweiterbarkeit, mit Kompatibilität zu Nextcloud-Clients bei WebDAV, Dateiverwaltung, Favoriten, Freigaben und Medienabläufen.',
  },
  fr: {
    nav: {
      home: 'Accueil',
      features: 'Fonctionnalités',
      download: 'Télécharger',
      docs: 'Documentation',
      pro: 'Pro',
      demo: 'Démo',
      adminPortal: 'Portail admin',
    },
    auth: {
      account: 'Compte',
      dashboard: 'Tableau de bord',
      feedback: 'Retours',
      settings: 'Paramètres',
      logout: 'Déconnexion',
      login: 'Connexion',
      register: 'Inscription',
    },
    footer: {
      privacy: 'Politique de confidentialité',
      terms: "Conditions d'utilisation",
      productTitle: 'Produit',
      supportTitle: 'Support et communauté',
      downloadCenter: 'Centre de téléchargement',
      docsCenter: 'Centre de documentation',
      changelog: 'Journal des modifications',
      githubCommunity: 'Discussions GitHub',
      contact: 'Nous contacter',
    },
    footerTagline:
      'FileUni est une plateforme de fichiers nouvelle génération, pensée pour la performance, la sécurité et l\'extensibilité, avec une compatibilité avec les clients Nextcloud pour WebDAV, la gestion de fichiers, les favoris, les partages et les flux médias.',
  },
  ru: {
    nav: {
      home: 'Главная',
      features: 'Возможности',
      download: 'Скачать',
      docs: 'Документация',
      pro: 'Pro',
      demo: 'Демо',
      adminPortal: 'Админ-панель',
    },
    auth: {
      account: 'Аккаунт',
      dashboard: 'Панель',
      feedback: 'Обратная связь',
      settings: 'Настройки',
      logout: 'Выйти',
      login: 'Вход',
      register: 'Регистрация',
    },
    footer: {
      privacy: 'Политика конфиденциальности',
      terms: 'Условия обслуживания',
      productTitle: 'Продукт',
      supportTitle: 'Поддержка и сообщество',
      downloadCenter: 'Центр загрузок',
      docsCenter: 'Документация',
      changelog: 'Журнал изменений',
      githubCommunity: 'Обсуждения GitHub',
      contact: 'Связаться с нами',
    },
    footerTagline:
      'FileUni — это файловая платформа нового поколения для производительности, безопасности и расширяемости, с совместимостью с клиентами Nextcloud для WebDAV, управления файлами, избранного, общего доступа и медиа-сценариев.',
  },
  ja: {
    nav: {
      home: 'ホーム',
      features: '機能',
      download: 'ダウンロード',
      docs: 'ドキュメント',
      pro: 'Pro',
      demo: 'デモ',
      adminPortal: '管理ポータル',
    },
    auth: {
      account: 'アカウント',
      dashboard: 'ダッシュボード',
      feedback: 'フィードバック',
      settings: '設定',
      logout: 'ログアウト',
      login: 'ログイン',
      register: '登録',
    },
    footer: {
      privacy: 'プライバシーポリシー',
      terms: '利用規約',
      productTitle: '製品',
      supportTitle: 'サポートとコミュニティ',
      downloadCenter: 'ダウンロードセンター',
      docsCenter: 'ドキュメント',
      changelog: '変更履歴',
      githubCommunity: 'GitHub ディスカッション',
      contact: 'お問い合わせ',
    },
    footerTagline:
      'FileUni は、性能・セキュリティ・拡張性のために設計された次世代のファイルプラットフォームであり、WebDAV、ファイル管理、お気に入り、共有、メディアフローにおける Nextcloud クライアント互換性も重視しています。',
  },
});

type LayoutCopy = (typeof layoutByLang)['en'];
export const downloadPageCopy = defineLocaleBundle({
  en: {
    title: 'Download FileUni',
    notice:
      '⚠️ Notice: This project is in its early stages. It may be unstable and is currently intended for testing and educational use only.',
    repoLabel: 'GitHub Releases',
    jsonLabel: 'Latest Release Public JSON',
    dockerLabel: 'Docker Hub',
    npmLabel: 'npm',
    brewLabel: 'Homebrew',
    scoopLabel: 'Scoop',
    nixLabel: 'Nix',
    recommendedTitle: 'Recommended',
    recommendedStable: 'Stable preferred',
    recommendedPre: 'Prerelease preferred',
    recommendedNone: 'No release available',
    noReleaseNotice: 'No downloadable packages have been published yet. The source code is available on GitHub, and packages will appear here once the first release is published.',
    stableLabel: 'Stable',
    preLabel: 'Prerelease',
    releasedAt: 'Released',
    requirementsTitle: 'Requirements',
    requirementsSentencePrefix:
      'Recommended OS versions: Windows 10 (1806)+, macOS 11.0+, Linux (current LTS), FreeBSD 14+; for minimum supported versions, see',
    requirementsSentenceLink: 'System Requirements',
    requirementsSentenceSuffix: '.',
    badgeDownload: 'Download',
  },
  'zh-CN': {
    title: '下载 FileUni',
    notice: '⚠️ 提示：本项目仍处于早期阶段，可能不稳定，目前仅面向测试和学习用途。',
    repoLabel: 'GitHub Releases',
    jsonLabel: '最新版本公开 JSON',
    dockerLabel: 'Docker Hub',
    npmLabel: 'npm',
    brewLabel: 'Homebrew',
    scoopLabel: 'Scoop',
    nixLabel: 'Nix',
    recommendedTitle: '推荐渠道',
    recommendedStable: '优先正式版',
    recommendedPre: '优先预发布版',
    recommendedNone: '暂无可用版本',
    noReleaseNotice: '目前还没有发布可下载的安装包。源码已在 GitHub 公开，首个版本发布后安装包会出现在这里。',
    stableLabel: '正式版',
    preLabel: '预发布版',
    releasedAt: '发布于',
    requirementsTitle: '系统要求',
    requirementsSentencePrefix:
      '建议系统版本：Windows 10 (1806)+、macOS 11.0+、Linux（当前 LTS）、FreeBSD 14+；最低可运行版本请参考',
    requirementsSentenceLink: '系统最低要求',
    requirementsSentenceSuffix: '。',
    badgeDownload: '下载',
  },
  es: {
    title: 'Descargar FileUni',
    notice:
      '⚠️ Aviso: Este proyecto está en una fase temprana. Puede ser inestable y actualmente está destinado solo para pruebas y aprendizaje.',
    repoLabel: 'GitHub Releases',
    jsonLabel: 'JSON público de la última versión',
    dockerLabel: 'Docker Hub',
    npmLabel: 'npm',
    brewLabel: 'Homebrew',
    scoopLabel: 'Scoop',
    nixLabel: 'Nix',
    recommendedTitle: 'Recomendado',
    recommendedStable: 'Preferir estable',
    recommendedPre: 'Preferir prerelease',
    recommendedNone: 'No hay versiones disponibles',
    noReleaseNotice: 'Todavía no se han publicado paquetes descargables. El código fuente está en GitHub y los paquetes aparecerán aquí cuando se publique la primera versión.',
    stableLabel: 'Estable',
    preLabel: 'Prerelease',
    releasedAt: 'Publicado',
    requirementsTitle: 'Requisitos',
    requirementsSentencePrefix:
      'Versiones de SO recomendadas: Windows 10 (1806)+, macOS 11.0+, Linux (LTS actual), FreeBSD 14+; para las versiones mínimas compatibles, consulta',
    requirementsSentenceLink: 'Requisitos del sistema',
    requirementsSentenceSuffix: '.',
    badgeDownload: 'Descarga',
  },
  de: {
    title: 'FileUni herunterladen',
    notice:
      '⚠️ Hinweis: Dieses Projekt befindet sich in einer frühen Phase. Es kann instabil sein und ist derzeit nur für Tests und Lernzwecke gedacht.',
    repoLabel: 'GitHub Releases',
    jsonLabel: 'Öffentliches JSON der neuesten Version',
    dockerLabel: 'Docker Hub',
    npmLabel: 'npm',
    brewLabel: 'Homebrew',
    scoopLabel: 'Scoop',
    nixLabel: 'Nix',
    recommendedTitle: 'Empfohlen',
    recommendedStable: 'Stable bevorzugt',
    recommendedPre: 'Prerelease bevorzugt',
    recommendedNone: 'Keine Version verfügbar',
    noReleaseNotice: 'Es wurden noch keine herunterladbaren Pakete veröffentlicht. Der Quellcode ist auf GitHub verfügbar; Pakete erscheinen hier mit der ersten Veröffentlichung.',
    stableLabel: 'Stable',
    preLabel: 'Prerelease',
    releasedAt: 'Veröffentlicht',
    requirementsTitle: 'Systemanforderungen',
    requirementsSentencePrefix:
      'Empfohlene Betriebssystemversionen: Windows 10 (1806)+, macOS 11.0+, Linux (aktuelles LTS), FreeBSD 14+; für die minimal unterstützten Versionen siehe',
    requirementsSentenceLink: 'Systemanforderungen',
    requirementsSentenceSuffix: '.',
    badgeDownload: 'Herunterladen',
  },
  fr: {
    title: 'Télécharger FileUni',
    notice:
      '⚠️ Avis : Ce projet est à un stade précoce. Il peut être instable et est actuellement destiné uniquement aux tests et à l\'apprentissage.',
    repoLabel: 'GitHub Releases',
    jsonLabel: 'JSON public de la dernière version',
    dockerLabel: 'Docker Hub',
    npmLabel: 'npm',
    brewLabel: 'Homebrew',
    scoopLabel: 'Scoop',
    nixLabel: 'Nix',
    recommendedTitle: 'Recommandé',
    recommendedStable: 'Stable recommandé',
    recommendedPre: 'Prerelease recommandé',
    recommendedNone: 'Aucune version disponible',
    noReleaseNotice: 'Aucun paquet téléchargeable n\'a encore été publié. Le code source est sur GitHub et les paquets apparaîtront ici dès la première version.',
    stableLabel: 'Stable',
    preLabel: 'Prerelease',
    releasedAt: 'Publié',
    requirementsTitle: 'Configuration requise',
    requirementsSentencePrefix:
      'Versions d\'OS recommandées : Windows 10 (1806)+, macOS 11.0+, Linux (LTS actuel), FreeBSD 14+ ; pour les versions minimales prises en charge, voir',
    requirementsSentenceLink: 'Configuration requise',
    requirementsSentenceSuffix: '.',
    badgeDownload: 'Téléchargement',
  },
  ru: {
    title: 'Скачать FileUni',
    notice:
      '⚠️ Внимание: проект находится на ранней стадии. Он может быть нестабильным и сейчас предназначен только для тестирования и обучения.',
    repoLabel: 'GitHub Releases',
    jsonLabel: 'Публичный JSON последнего релиза',
    dockerLabel: 'Docker Hub',
    npmLabel: 'npm',
    brewLabel: 'Homebrew',
    scoopLabel: 'Scoop',
    nixLabel: 'Nix',
    recommendedTitle: 'Рекомендуемое',
    recommendedStable: 'Предпочтительно Stable',
    recommendedPre: 'Предпочтительно Prerelease',
    recommendedNone: 'Нет доступных релизов',
    noReleaseNotice: 'Скачиваемые пакеты пока не опубликованы. Исходный код доступен на GitHub, пакеты появятся здесь после первого релиза.',
    stableLabel: 'Stable',
    preLabel: 'Prerelease',
    releasedAt: 'Опубликовано',
    requirementsTitle: 'Системные требования',
    requirementsSentencePrefix:
      'Рекомендуемые версии ОС: Windows 10 (1806)+, macOS 11.0+, Linux (текущий LTS), FreeBSD 14+; минимальные поддерживаемые версии см. в разделе',
    requirementsSentenceLink: 'Системные требования',
    requirementsSentenceSuffix: '.',
    badgeDownload: 'Загрузка',
  },
  ja: {
    title: 'FileUni をダウンロード',
    notice:
      '⚠️ 注意: このプロジェクトは初期段階です。不安定な場合があり、現在はテストおよび学習用途を目的としています。',
    repoLabel: 'GitHub Releases',
    jsonLabel: '最新リリースの公開 JSON',
    dockerLabel: 'Docker Hub',
    npmLabel: 'npm',
    brewLabel: 'Homebrew',
    scoopLabel: 'Scoop',
    nixLabel: 'Nix',
    recommendedTitle: '推奨',
    recommendedStable: 'Stable を推奨',
    recommendedPre: 'Prerelease を推奨',
    recommendedNone: '利用可能なリリースがありません',
    noReleaseNotice: 'ダウンロード可能なパッケージはまだ公開されていません。ソースコードは GitHub で公開されており、最初のリリース後にここに表示されます。',
    stableLabel: 'Stable',
    preLabel: 'Prerelease',
    releasedAt: '公開日',
    requirementsTitle: 'システム要件',
    requirementsSentencePrefix:
      '推奨 OS バージョン: Windows 10 (1806)+、macOS 11.0+、Linux (現行 LTS)、FreeBSD 14+。最小対応バージョンは',
    requirementsSentenceLink: 'システム要件',
    requirementsSentenceSuffix: '.',
    badgeDownload: 'ダウンロード',
  },
});

export const updatePageCopy = defineLocaleBundle({
  en: {
    badge: ['Upgrade', 'Guide'],
    title: 'Update FileUni',
    subtitle:
      'Tell us roughly what you are running and we will point you to the update path that usually fits best. If you know the original install method, follow that method first.',
    summaryTitle: 'Detected Target',
    currentVersionLabel: 'Current Version',
    latestVersionLabel: 'Latest Version',
    channelLabel: 'Channel',
    sourceLabel: 'Install Source',
    bestMatchTitle: 'Recommended Update Path',
    allMethodsTitle: 'Update Methods By Install Channel',
    releasePage: 'Release Page',
    downloadPage: 'Download Page',
    unknown: 'Unknown',
    autoNote:
      'Not sure how this copy of FileUni was installed? Start with the method list below instead of replacing files right away.',
    recommendedBadge: 'Recommended',
    openRelatedPage: 'Open related page',
    recommendation: {
      dockerTitle: 'Use the container update flow',
      dockerDescription:
        'If you run FileUni in Docker, pull the new image and recreate the container. Do not replace files inside the container.',
      packageTitle: 'Prefer your system package manager',
      packageDescription:
        'If FileUni was installed by your system package manager, use that same tool to upgrade it.',
      packagePrimaryLabel: 'Browse release packages',
      guiLinuxTitle: 'AppImage replacement is likely the best fit',
      guiLinuxDescription:
        'If you launch the Linux desktop app from an AppImage, replace the old AppImage with the new one. If you installed from DEB or RPM, use that package method instead.',
      cliTitle: 'Prefer the same channel you used to install',
      cliDescription:
        'If you installed with install.sh or a downloaded archive, rerunning the script or replacing the file is usually the easiest path. If you used Docker or a package manager, keep using that same method instead.',
      openMatchingDownload: 'Open matching download',
      openwrtTitle: 'OpenWrt Package Flow',
      openwrtDescription:
        'On OpenWrt, the easiest path is usually to open the OpenWrt download tab or rerun the OpenWrt install command. Pick the `fileuni` package that matches your router, and add `luci-app-fileuni` only if you want the LuCI page.',
      openwrtPrimaryLabel: 'Open OpenWrt Downloads',
      ikuaiTitle: '使用爱快应用市场安装',
      ikuaiDescription:
        '爱快 v4 可以直接本地安装 FileUni。先下载与你设备架构匹配的 `.ipkg` 包，再到应用市场上传并启动。',
      ikuaiPrimaryLabel: '打开爱快下载页',
      fallbackTitle: 'Pick the method that matches your install channel',
      fallbackDescription:
        'We can tell the platform, but not the exact install method. Check whether you installed with AppImage, a package manager, Docker, or a script, then choose the matching method below.',
    },
    methods: {
      directTitle: 'Standalone archive / manual replacement',
      directBody:
        'Good for downloaded CLI archives, manual binary installs, and Linux AppImage. Download the matching file and replace the old one.',
      installScriptTitle: 'Install script',
      installScriptBody:
        'If you first installed with install.sh, running the same script again is usually the easiest way to update.',
      dockerBody:
        'Pull the new image and recreate the container. Do not replace files inside the container.',
      dockerComposeTitle: 'Docker Compose',
      dockerComposeBody:
        'If you manage FileUni with Docker Compose, run the update commands from your project folder and recreate the service.',
      packageManagerTitle: 'System package manager',
      packageManagerBody:
        'For DEB, RPM, or IPK installs, update with the system package manager instead of replacing files by hand.',
      ikuaiAppMarketTitle: '爱快应用市场本地安装',
      ikuaiAppMarketBody:
        '下载对应的 `.ipkg` 文件后，在爱快应用市场本地安装页面上传，然后安装并启动即可。',
      nodeGlobalTitle: 'npm / bun / pnpm global install',
      nodeGlobalBody:
        'If you installed FileUni globally with npm, bun, or pnpm, use that same tool to upgrade it.',
    },
    sourceLabels: {
      unknown: 'Unspecified',
      appimage: 'AppImage',
      standalone: 'Standalone archive/direct install',
      install_script: 'Install script',
      docker: 'Docker',
      docker_compose: 'Docker Compose',
      deb: 'DEB package',
      rpm: 'RPM package',
      ipk: 'IPK package',
      ikuai_ipkg: 'iKuai App Store package',
      homebrew: 'Homebrew',
      npm: 'npm global install',
      bun: 'bun global install',
      pnpm: 'pnpm global install',
      winget: 'winget',
      choco: 'Chocolatey',
    },
  },
  'zh-CN': {
    badge: ['升级', '指南'],
    title: '升级 FileUni',
    subtitle:
      '告诉我们你现在大致在什么平台上运行，我们会先给你一个通常更合适的升级方向。如果你知道最初的安装方式，请优先按原来的方式升级。',
    summaryTitle: '检测到的目标信息',
    currentVersionLabel: '当前版本',
    latestVersionLabel: '最新版本',
    channelLabel: '更新通道',
    sourceLabel: '安装来源',
    bestMatchTitle: '推荐升级方式',
    allMethodsTitle: '不同安装渠道的升级方式',
    releasePage: '发布页',
    downloadPage: '下载页',
    unknown: '未知',
    autoNote:
      '如果你不确定这份 FileUni 当初是怎么安装的，先看下面的方法列表，不要急着直接覆盖文件。',
    recommendedBadge: '推荐',
    openRelatedPage: '打开相关页面',
    recommendation: {
      dockerTitle: '优先使用容器更新流程',
      dockerDescription:
        '如果你是用 Docker 运行 FileUni，直接拉取新镜像并重建容器即可，不要进容器手动替换文件。',
      packageTitle: '优先使用系统包管理器升级',
      packageDescription: '如果 FileUni 是通过系统包管理器安装的，继续用同一个包管理器升级就好。',
      packagePrimaryLabel: '查看发布包',
      guiLinuxTitle: '大概率适合使用 AppImage 覆盖升级',
      guiLinuxDescription:
        '如果你现在是通过 AppImage 运行 Linux 桌面版，下载新的 AppImage 替换旧文件即可；如果你当初是通过 DEB 或 RPM 安装的，请改用对应包管理方式升级。',
      cliTitle: '优先使用与你原安装方式一致的升级方法',
      cliDescription:
        '如果你最初是用 install.sh 或手动下载压缩包安装的，重新运行脚本或替换对应文件通常最省事；如果你是用 Docker 或包管理器安装的，请继续用原来的方式升级。',
      openMatchingDownload: '打开匹配下载',
      openwrtTitle: 'OpenWrt 包升级流程',
      openwrtDescription:
        '在 OpenWrt 上，最省事的方式通常是打开 OpenWrt 下载页，或者重新运行对应的一键安装命令。先选与你路由器架构匹配的 `fileuni` 包；只有需要 LuCI 页面时，再额外安装 `luci-app-fileuni`。',
      openwrtPrimaryLabel: '打开 OpenWrt 下载页',
      ikuaiTitle: '优先使用爱快应用市场安装',
      ikuaiDescription:
        '在爱快 v4 上，直接下载与你设备架构匹配的 `.ipkg` 包，上传到应用市场后就能完成安装。',
      ikuaiPrimaryLabel: '打开爱快下载页',
      fallbackTitle: '查看与你安装方式匹配的升级方法',
      fallbackDescription:
        '我们现在只能大致判断平台，还不能准确知道你的安装来源。先确认你当初是通过 AppImage、包管理器、Docker 还是安装脚本安装的，再选下面对应的方法。',
    },
    methods: {
      directTitle: '独立压缩包 / 手动覆盖',
      directBody:
        '适合手动下载的 CLI 压缩包、手动放置二进制文件，以及 Linux 桌面版 AppImage。下载与你的平台对应的新文件后，替换旧文件即可。',
      installScriptTitle: '在线安装脚本',
      installScriptBody:
        '如果你最初就是用 install.sh 安装的，重新运行同一条脚本通常就是最简单的升级方式。',
      dockerBody: '直接拉取新镜像并重建容器即可，不要进入容器手动替换文件。',
      dockerComposeTitle: 'Docker Compose',
      dockerComposeBody:
        '如果你平时用 Docker Compose 管理 FileUni，就在项目目录里拉取新镜像并重建服务。',
      packageManagerTitle: '系统包管理器',
      packageManagerBody:
        '如果你是通过 DEB、RPM 或 IPK 安装的，直接用系统包管理器升级就好，不建议手动覆盖文件。',
      ikuaiAppMarketTitle: '爱快应用市场本地安装',
      ikuaiAppMarketBody:
        '下载匹配的 `.ipkg` 文件后，到爱快应用市场的本地安装页面上传，再执行安装并启动即可。',
      nodeGlobalTitle: 'npm / bun / pnpm 全局安装',
      nodeGlobalBody:
        '如果你是通过 npm、bun 或 pnpm 全局安装的，继续用同一个工具升级即可。',
    },
    sourceLabels: {
      unknown: '未指定',
      appimage: 'AppImage',
      standalone: '独立压缩包/直装',
      install_script: '在线安装脚本',
      docker: 'Docker',
      docker_compose: 'Docker Compose',
      deb: 'DEB 包',
      rpm: 'RPM 包',
      ipk: 'IPK 包',
      ikuai_ipkg: 'iKuai 应用市场包',
      homebrew: 'Homebrew',
      npm: 'npm 全局安装',
      bun: 'bun 全局安装',
      pnpm: 'pnpm 全局安装',
      winget: 'winget',
      choco: 'Chocolatey',
    },
  },
  es: {
    badge: ['Actualizar', 'Guía'],
    title: 'Actualizar FileUni',
    subtitle:
      'Obtén una ruta de actualización probable para tu objetivo actual. Si tu canal de instalación es diferente, sigue la lista de métodos específicos a continuación.',
    summaryTitle: 'Objetivo Detectado',
    currentVersionLabel: 'Versión Actual',
    latestVersionLabel: 'Última Versión',
    channelLabel: 'Canal',
    sourceLabel: 'Fuente de Instalación',
    bestMatchTitle: 'Ruta de Actualización Recomendada',
    allMethodsTitle: 'Métodos de Actualización por Canal de Instalación',
    releasePage: 'Página de Lanzamiento',
    downloadPage: 'Página de Descarga',
    unknown: 'Desconocido',
    autoNote:
      'Si no estás seguro de cómo se instaló esta instancia, prefiere las instrucciones del canal de instalación a continuación en lugar de reemplazar archivos directamente.',
    recommendedBadge: 'Recomendado',
    openRelatedPage: 'Abrir página relacionada',
    recommendation: {
      dockerTitle: 'Usar el flujo de actualización del contenedor',
      dockerDescription:
        'No reemplaces binarios dentro del contenedor. Descarga la nueva imagen y recrea el contenedor.',
      packageTitle: 'Preferir el gestor de paquetes del sistema',
      packageDescription:
        'No sobrescribas archivos gestionados por el gestor de paquetes del sistema. Usa el comando de actualización o instala el paquete más reciente.',
      packagePrimaryLabel: 'Ver paquetes de lanzamiento',
      guiLinuxTitle: 'El reemplazo de AppImage es probablemente la mejor opción',
      guiLinuxDescription:
        'Si tu GUI se ejecuta desde AppImage, reemplaza el AppImage antiguo con el nuevo. Si se instaló desde DEB/RPM, sigue el método correspondiente a continuación.',
      cliTitle: 'Preferir el mismo canal que usaste para instalar',
      cliDescription:
        'Si instalaste con install.sh o un archivo directo, reemplazar el binario correspondiente suele ser la forma más sencilla. Si usaste Docker o un gestor de paquetes, usa el flujo correspondiente a continuación.',
      openMatchingDownload: 'Abrir descarga correspondiente',
      openwrtTitle: 'Flujo de paquetes OpenWrt',
      openwrtDescription:
        'Para actualizar, usa la pestaña OpenWrt o el comando install.sh compatible con OpenWrt para actualizar el IPK `fileuni` correspondiente a tu CPU, y añade `luci-app-fileuni` cuando necesites la página LuCI.',
      openwrtPrimaryLabel: 'Abrir descargas OpenWrt',
      ikuaiTitle: '使用爱快应用市场安装',
      ikuaiDescription:
        '爱快 v4 可以直接本地安装 FileUni。先下载与你设备架构匹配的 `.ipkg` 包，再到应用市场上传并启动。',
      ikuaiPrimaryLabel: '打开爱快下载页',
      fallbackTitle: 'Elige el método que coincida con tu canal de instalación',
      fallbackDescription:
        'Los parámetros actuales identifican la plataforma, pero no la fuente exacta de instalación. Confirma si esta instancia proviene de AppImage, un gestor de paquetes, Docker o una instalación por script.',
    },
    methods: {
      directTitle: 'Archivo independiente / reemplazo manual',
      directBody:
        'Usa esto para archivos CLI directos, instalaciones binarias manuales o implementaciones GUI Linux AppImage. Descarga el archivo correspondiente y reemplaza el antiguo.',
      installScriptTitle: 'Script de instalación',
      installScriptBody:
        'Si originalmente instalaste con install.sh, volver a ejecutar el script suele ser la ruta de actualización más sencilla.',
      dockerBody:
        'No reemplaces binarios dentro del contenedor. Descarga la nueva imagen y recrea el contenedor.',
      dockerComposeTitle: 'Docker Compose',
      dockerComposeBody:
        'Si gestionas FileUni con compose, descarga y recrea desde el directorio del proyecto.',
      packageManagerTitle: 'Gestor de paquetes del sistema',
      packageManagerBody:
        'Para instalaciones DEB / RPM / IPK, prefiere el gestor de paquetes del sistema en lugar de sobrescribir los archivos de instalación.',
      ikuaiAppMarketTitle: '爱快应用市场本地安装',
      ikuaiAppMarketBody:
        '下载对应的 `.ipkg` 文件后，在爱快应用市场本地安装页面上传，然后安装并启动即可。',
      nodeGlobalTitle: 'Instalación global npm / bun / pnpm',
      nodeGlobalBody:
        'Si instalaste globalmente con un gestor de paquetes JavaScript, sigue usando la misma herramienta para las actualizaciones.',
    },
    sourceLabels: {
      unknown: 'No especificado',
      appimage: 'AppImage',
      standalone: 'Archivo independiente/instalación directa',
      install_script: 'Script de instalación',
      docker: 'Docker',
      docker_compose: 'Docker Compose',
      deb: 'Paquete DEB',
      rpm: 'Paquete RPM',
      ipk: 'Paquete IPK',
      ikuai_ipkg: 'Paquete de iKuai App Store',
      homebrew: 'Homebrew',
      npm: 'Instalación global npm',
      bun: 'Instalación global bun',
      pnpm: 'Instalación global pnpm',
      winget: 'winget',
      choco: 'Chocolatey',
    },
  },
  de: {
    badge: ['Update', 'Anleitung'],
    title: 'FileUni aktualisieren',
    subtitle:
      'Erhalte einen wahrscheinlichen Aktualisierungspfad für dein aktuelles Ziel. Wenn dein Installationskanal abweicht, folge der untenstehenden Methodenliste.',
    summaryTitle: 'Erkanntes Ziel',
    currentVersionLabel: 'Aktuelle Version',
    latestVersionLabel: 'Neueste Version',
    channelLabel: 'Kanal',
    sourceLabel: 'Installationsquelle',
    bestMatchTitle: 'Empfohlener Aktualisierungspfad',
    allMethodsTitle: 'Aktualisierungsmethoden nach Installationskanal',
    releasePage: 'Release-Seite',
    downloadPage: 'Download-Seite',
    unknown: 'Unbekannt',
    autoNote:
      'Wenn du nicht sicher bist, wie diese Instanz installiert wurde, bevorzuge die Installationskanal-Anweisungen unten, anstatt Dateien direkt zu ersetzen.',
    recommendedBadge: 'Empfohlen',
    openRelatedPage: 'Verwandte Seite öffnen',
    recommendation: {
      dockerTitle: 'Den Container-Update-Flow verwenden',
      dockerDescription:
        'Ersetze keine Binärdateien im Container. Ziehe das neue Image und erstelle den Container neu.',
      packageTitle: 'Bevorzuge den System-Paketmanager',
      packageDescription:
        'Überschreibe keine Dateien, die vom System-Paketmanager verwaltet werden. Verwende den Upgrade-Befehl oder installiere das neuere Paket.',
      packagePrimaryLabel: 'Release-Pakete durchsuchen',
      guiLinuxTitle: 'AppImage-Ersetzung ist wahrscheinlich die beste Option',
      guiLinuxDescription:
        'Wenn deine GUI von AppImage läuft, ersetze das alte AppImage durch das neue. Wenn es über DEB/RPM installiert wurde, folge der entsprechenden Methode unten.',
      cliTitle: 'Bevorzuge denselben Kanal, den du zur Installation verwendet hast',
      cliDescription:
        'Wenn du mit install.sh oder einem direkten Archiv installiert hast, ist das Ersetzen der entsprechenden Binärdatei meist der einfachste Weg. Wenn du Docker oder einen Paketmanager verwendet hast, nutze den entsprechenden Flow unten.',
      openMatchingDownload: 'Passenden Download öffnen',
      openwrtTitle: 'OpenWrt-Paketablauf',
      openwrtDescription:
        'Verwende zum Upgrade den OpenWrt-Download-Tab oder den OpenWrt-fähigen install.sh-Befehl, um das CPU-spezifische `fileuni`-IPK zu aktualisieren, und ergänze `luci-app-fileuni`, wenn du die LuCI-Seite brauchst.',
      openwrtPrimaryLabel: 'OpenWrt-Downloads öffnen',
      ikuaiTitle: '使用爱快应用市场安装',
      ikuaiDescription:
        '爱快 v4 可以直接本地安装 FileUni。先下载与你设备架构匹配的 `.ipkg` 包，再到应用市场上传并启动。',
      ikuaiPrimaryLabel: '打开爱快下载页',
      fallbackTitle: 'Wähle die Methode, die deinem Installationskanal entspricht',
      fallbackDescription:
        'Die aktuellen Parameter identifizieren die Plattform, aber nicht die exakte Installationsquelle. Bestätige, ob diese Instanz von AppImage, einem Paketmanager, Docker oder einer Script-Installation stammt.',
    },
    methods: {
      directTitle: 'Standalone-Archiv / manueller Ersatz',
      directBody:
        'Verwende dies für direkte CLI-Archive, manuelle Binärinstallationen oder Linux GUI AppImage-Bereitstellungen. Lade die entsprechende Datei herunter und ersetze die alte.',
      installScriptTitle: 'Installationsskript',
      installScriptBody:
        'Wenn du ursprünglich mit install.sh installiert hast, ist das erneute Ausführen des Skripts meist der einfachste Aktualisierungspfad.',
      dockerBody:
        'Ersetze keine Binärdateien im Container. Ziehe das neue Image und erstelle den Container neu.',
      dockerComposeTitle: 'Docker Compose',
      dockerComposeBody:
        'Wenn du FileUni mit compose verwaltest, ziehe und erstelle es aus dem Projektverzeichnis neu.',
      packageManagerTitle: 'System-Paketmanager',
      packageManagerBody:
        'Für DEB / RPM / IPK-Installationen bevorzuge den System-Paketmanager anstatt Installationsdateien zu überschreiben.',
      ikuaiAppMarketTitle: '爱快应用市场本地安装',
      ikuaiAppMarketBody:
        '下载匹配的 `.ipkg` 文件后，到爱快应用市场的本地安装页面上传，再执行安装并启动即可。',
      nodeGlobalTitle: 'npm / bun / pnpm globale Installation',
      nodeGlobalBody:
        'Wenn du global mit einem JavaScript-Paketmanager installiert hast, verwende weiterhin dasselbe Tool für Updates.',
    },
    sourceLabels: {
      unknown: 'Nicht angegeben',
      appimage: 'AppImage',
      standalone: 'Standalone-Archiv/Direktinstallation',
      install_script: 'Installationsskript',
      docker: 'Docker',
      docker_compose: 'Docker Compose',
      deb: 'DEB-Paket',
      rpm: 'RPM-Paket',
      ipk: 'IPK-Paket',
      ikuai_ipkg: 'iKuai-App-Store-Paket',
      homebrew: 'Homebrew',
      npm: 'npm globale Installation',
      bun: 'bun globale Installation',
      pnpm: 'pnpm globale Installation',
      winget: 'winget',
      choco: 'Chocolatey',
    },
  },
  fr: {
    badge: ['Mise à jour', 'Guide'],
    title: 'Mettre à jour FileUni',
    subtitle:
      'Obtenez un chemin de mise à jour probable pour votre cible actuelle. Si votre canal d\'installation diffère, suivez la liste des méthodes spécifiques ci-dessous.',
    summaryTitle: 'Cible Détectée',
    currentVersionLabel: 'Version Actuelle',
    latestVersionLabel: 'Dernière Version',
    channelLabel: 'Canal',
    sourceLabel: "Source d'Installation",
    bestMatchTitle: 'Chemin de Mise à Jour Recommandé',
    allMethodsTitle: 'Méthodes de Mise à Jour par Canal d\'Installation',
    releasePage: 'Page de Version',
    downloadPage: 'Page de Téléchargement',
    unknown: 'Inconnu',
    autoNote:
      'Si vous n\'êtes pas sûr de la façon dont cette instance a été installée, préférez les instructions du canal d\'installation ci-dessous plutôt que de remplacer directement les fichiers.',
    recommendedBadge: 'Recommandé',
    openRelatedPage: 'Ouvrir la page associée',
    recommendation: {
      dockerTitle: 'Utiliser le flux de mise à jour du conteneur',
      dockerDescription:
        'Ne remplacez pas les binaires dans le conteneur. Tirez la nouvelle image et recréez le conteneur.',
      packageTitle: 'Préférez le gestionnaire de paquets système',
      packageDescription:
        'N\'écrasez pas les fichiers gérés par le gestionnaire de paquets système. Utilisez la commande de mise à niveau ou installez le paquet le plus récent.',
      packagePrimaryLabel: 'Parcourir les paquets de version',
      guiLinuxTitle: 'Le remplacement AppImage est probablement la meilleure option',
      guiLinuxDescription:
        'Si votre GUI s\'exécute depuis AppImage, remplacez l\'ancien AppImage par le nouveau. Si elle a été installée depuis DEB/RPM, suivez la méthode correspondante ci-dessous.',
      cliTitle: 'Préférez le même canal que vous avez utilisé pour l\'installation',
      cliDescription:
        'Si vous avez installé avec install.sh ou une archive directe, remplacer le binaire correspondant est généralement le moyen le plus simple. Si vous avez utilisé Docker ou un gestionnaire de paquets, utilisez le flux correspondant ci-dessous.',
      openMatchingDownload: 'Ouvrir le téléchargement correspondant',
      openwrtTitle: 'Flux de paquets OpenWrt',
      openwrtDescription:
        'Pour mettre à jour, utilise l’onglet OpenWrt ou la commande install.sh compatible OpenWrt afin de mettre à niveau le paquet IPK `fileuni` correspondant au CPU, puis ajoute `luci-app-fileuni` si tu veux la page LuCI.',
      openwrtPrimaryLabel: 'Ouvrir les téléchargements OpenWrt',
      ikuaiTitle: '使用爱快应用市场安装',
      ikuaiDescription:
        '爱快 v4 可以直接本地安装 FileUni。先下载与你设备架构匹配的 `.ipkg` 包，再到应用市场上传并启动。',
      ikuaiPrimaryLabel: '打开爱快下载页',
      fallbackTitle: 'Choisissez la méthode correspondant à votre canal d\'installation',
      fallbackDescription:
        'Les paramètres actuels identifient la plateforme, mais pas la source d\'installation exacte. Confirmez si cette instance provient d\'AppImage, d\'un gestionnaire de paquets, de Docker ou d\'une installation par script.',
    },
    methods: {
      directTitle: 'Archive autonome / remplacement manuel',
      directBody:
        'Utilisez ceci pour les archives CLI directes, les installations binaires manuelles ou les déploiements GUI Linux AppImage. Téléchargez le fichier correspondant et remplacez l\'ancien.',
      installScriptTitle: 'Script d\'installation',
      installScriptBody:
        'Si vous avez initialement installé avec install.sh, réexécuter le script est généralement le chemin de mise à jour le plus simple.',
      dockerBody:
        'Ne remplacez pas les binaires dans le conteneur. Tirez la nouvelle image et recréez le conteneur.',
      dockerComposeTitle: 'Docker Compose',
      dockerComposeBody:
        'Si vous gérez FileUni avec compose, tirez et recréez depuis le répertoire du projet.',
      packageManagerTitle: 'Gestionnaire de paquets système',
      packageManagerBody:
        'Pour les installations DEB / RPM / IPK, préférez le gestionnaire de paquets système plutôt que d\'écraser les fichiers d\'installation.',
      ikuaiAppMarketTitle: '爱快应用市场本地安装',
      ikuaiAppMarketBody:
        '下载匹配的 `.ipkg` 文件后，到爱快应用市场的本地安装页面上传，再执行安装并启动即可。',
      nodeGlobalTitle: 'Installation globale npm / bun / pnpm',
      nodeGlobalBody:
        'Si vous avez installé globalement avec un gestionnaire de paquets JavaScript, continuez à utiliser le même outil pour les mises à jour.',
    },
    sourceLabels: {
      unknown: 'Non spécifié',
      appimage: 'AppImage',
      standalone: 'Archive autonome/installation directe',
      install_script: 'Script d\'installation',
      docker: 'Docker',
      docker_compose: 'Docker Compose',
      deb: 'Paquet DEB',
      rpm: 'Paquet RPM',
      ipk: 'Paquet IPK',
      ikuai_ipkg: 'Paquet iKuai App Store',
      homebrew: 'Homebrew',
      npm: 'Installation globale npm',
      bun: 'Installation globale bun',
      pnpm: 'Installation globale pnpm',
      winget: 'winget',
      choco: 'Chocolatey',
    },
  },
  ru: {
    badge: ['Обновление', 'Руководство'],
    title: 'Обновить FileUni',
    subtitle:
      'Получите вероятный путь обновления для вашей текущей платформы. Если ваш канал установки отличается, следуйте конкретному списку методов ниже.',
    summaryTitle: 'Обнаруженная Платформа',
    currentVersionLabel: 'Текущая Версия',
    latestVersionLabel: 'Последняя Версия',
    channelLabel: 'Канал',
    sourceLabel: 'Источник Установки',
    bestMatchTitle: 'Рекомендуемый Путь Обновления',
    allMethodsTitle: 'Методы Обновления по Каналу Установки',
    releasePage: 'Страница Релиза',
    downloadPage: 'Страница Загрузки',
    unknown: 'Неизвестно',
    autoNote:
      'Если вы не уверены, как была установлена эта версия, предпочтите инструкции по каналу установки ниже, вместо прямой замены файлов.',
    recommendedBadge: 'Рекомендуется',
    openRelatedPage: 'Открыть связанную страницу',
    recommendation: {
      dockerTitle: 'Использовать поток обновления контейнера',
      dockerDescription:
        'Не заменяйте бинарные файлы внутри контейнера. Загрузите новый образ и пересоздайте контейнер.',
      packageTitle: 'Предпочтите системный менеджер пакетов',
      packageDescription:
        'Не перезаписывайте файлы, управляемые системным менеджером пакетов. Используйте команду обновления или установите новый пакет.',
      packagePrimaryLabel: 'Просмотреть пакеты релиза',
      guiLinuxTitle: 'Замена AppImage, скорее всего, лучший вариант',
      guiLinuxDescription:
        'Если ваш GUI работает из AppImage, замените старый AppImage новым. Если он был установлен из DEB/RPM, следуйте соответствующему методу ниже.',
      cliTitle: 'Предпочтите тот же канал, который использовали для установки',
      cliDescription:
        'Если вы установили с помощью install.sh или прямого архива, замена соответствующего бинарного файла обычно самый простой путь. Если вы использовали Docker или менеджер пакетов, используйте соответствующий поток ниже.',
      openMatchingDownload: 'Открыть соответствующую загрузку',
      openwrtTitle: 'Сценарий пакетов OpenWrt',
      openwrtDescription:
        'Для обновления используй вкладку OpenWrt или совместимую с OpenWrt команду install.sh, чтобы обновить IPK `fileuni` под нужную архитектуру CPU; пакет `luci-app-fileuni` добавляй, если нужна страница LuCI.',
      openwrtPrimaryLabel: 'Открыть загрузки OpenWrt',
      ikuaiTitle: '使用爱快应用市场安装',
      ikuaiDescription:
        '爱快 v4 可以直接本地安装 FileUni。先下载与你设备架构匹配的 `.ipkg` 包，再到应用市场上传并启动。',
      ikuaiPrimaryLabel: '打开爱快下载页',
      fallbackTitle: 'Выберите метод, соответствующий вашему каналу установки',
      fallbackDescription:
        'Текущие параметры идентифицируют платформу, но не точный источник установки. Подтвердите, была ли эта версия установлена из AppImage, менеджера пакетов, Docker или скрипта установки.',
    },
    methods: {
      directTitle: 'Автономный архив / ручная замена',
      directBody:
        'Используйте это для прямых CLI-архивов, ручной установки бинарных файлов или развертывания Linux GUI AppImage. Загрузите соответствующий файл и замените старый.',
      installScriptTitle: 'Скрипт установки',
      installScriptBody:
        'Если вы изначально установили с помощью install.sh, повторный запуск скрипта обычно самый простой путь обновления.',
      dockerBody:
        'Не заменяйте бинарные файлы внутри контейнера. Загрузите новый образ и пересоздайте контейнер.',
      dockerComposeTitle: 'Docker Compose',
      dockerComposeBody:
        'Если вы управляете FileUni с помощью compose, загрузите и пересоздайте из директории проекта.',
      packageManagerTitle: 'Системный менеджер пакетов',
      packageManagerBody:
        'Для установок DEB / RPM / IPK предпочитайте системный менеджер пакетов вместо перезаписи установочных файлов.',
      ikuaiAppMarketTitle: '爱快应用市场本地安装',
      ikuaiAppMarketBody:
        '下载匹配的 `.ipkg` 文件后，到爱快应用市场的本地安装页面上传，再执行安装并启动即可。',
      nodeGlobalTitle: 'Глобальная установка npm / bun / pnpm',
      nodeGlobalBody:
        'Если вы установили глобально с помощью JavaScript-менеджера пакетов, продолжайте использовать тот же инструмент для обновлений.',
    },
    sourceLabels: {
      unknown: 'Не указан',
      appimage: 'AppImage',
      standalone: 'Автономный архив/прямая установка',
      install_script: 'Скрипт установки',
      docker: 'Docker',
      docker_compose: 'Docker Compose',
      deb: 'Пакет DEB',
      rpm: 'Пакет RPM',
      ipk: 'Пакет IPK',
      ikuai_ipkg: 'Пакет iKuai App Store',
      homebrew: 'Homebrew',
      npm: 'Глобальная установка npm',
      bun: 'Глобальная установка bun',
      pnpm: 'Глобальная установка pnpm',
      winget: 'winget',
      choco: 'Chocolatey',
    },
  },
  ja: {
    badge: ['アップデート', 'ガイド'],
    title: 'FileUni をアップデート',
    subtitle:
      '現在のターゲットに適したアップグレードパスを提案します。インストール経路が異なる場合は、以下の具体的な方法リストに従ってください。',
    summaryTitle: '検出されたターゲット',
    currentVersionLabel: '現在のバージョン',
    latestVersionLabel: '最新バージョン',
    channelLabel: 'チャンネル',
    sourceLabel: 'インストール元',
    bestMatchTitle: '推奨アップデート方法',
    allMethodsTitle: 'インストール経路別のアップデート方法',
    releasePage: 'リリースページ',
    downloadPage: 'ダウンロードページ',
    unknown: '不明',
    autoNote:
      'このインスタンスがどのようにインストールされたか不明な場合は、ファイルを直接置き換えるのではなく、以下のインストール経路の説明を優先してください。',
    recommendedBadge: '推奨',
    openRelatedPage: '関連ページを開く',
    recommendation: {
      dockerTitle: 'コンテナの更新フローを使用',
      dockerDescription:
        'コンテナ内でバイナリを置き換えないでください。新しいイメージをプルし、コンテナを再作成してください。',
      packageTitle: 'システムパッケージマネージャーを優先',
      packageDescription:
        'システムパッケージマネージャーが管理するファイルを上書きしないでください。アップグレードコマンドを使用するか、新しいパッケージをインストールしてください。',
      packagePrimaryLabel: 'リリースパッケージを参照',
      guiLinuxTitle: 'AppImageの置き換えが最適な可能性が高い',
      guiLinuxDescription:
        'GUIがAppImageから実行されている場合、古いAppImageを新しいものに置き換えてください。DEB/RPMからインストールされた場合は、以下の対応する方法に従ってください。',
      cliTitle: 'インストールに使用したものと同じ経路を優先',
      cliDescription:
        'install.shまたは直接アーカイブでインストールした場合、対応するバイナリを置き換えるのが通常最も簡単です。Dockerまたはパッケージマネージャーを使用した場合は、以下の対応するフローを使用してください。',
      openMatchingDownload: '一致するダウンロードを開く',
      openwrtTitle: 'OpenWrt パッケージ更新フロー',
      openwrtDescription:
        'アップグレード時は OpenWrt ダウンロードタブまたは OpenWrt 対応の install.sh コマンドを使って、CPU に合う `fileuni` IPK を更新し、LuCI ページが必要な場合のみ `luci-app-fileuni` も追加してください。',
      openwrtPrimaryLabel: 'OpenWrt ダウンロードを開く',
      ikuaiTitle: '使用爱快应用市场安装',
      ikuaiDescription:
        '爱快 v4 可以直接本地安装 FileUni。先下载与你设备架构匹配的 `.ipkg` 包，再到应用市场上传并启动。',
      ikuaiPrimaryLabel: '打开爱快下载页',
      fallbackTitle: 'インストール経路に合った方法を選択',
      fallbackDescription:
        '現在のパラメータはプラットフォームを特定できますが、正確なインストール元は特定できません。このインスタンスがAppImage、パッケージマネージャー、Docker、またはスクリプトインストールのいずれかを確認してください。',
    },
    methods: {
      directTitle: 'スタンドアロンアーカイブ / 手動置換',
      directBody:
        '直接CLIアーカイブ、手動バイナリインストール、またはLinux GUI AppImageデプロイメントに使用します。対応するファイルをダウンロードし、古いものを置き換えてください。',
      installScriptTitle: 'インストールスクリプト',
      installScriptBody:
        '元々install.shでインストールした場合、スクリプトを再実行するのが通常最も簡単なアップデートパスです。',
      dockerBody:
        'コンテナ内でバイナリを置き換えないでください。新しいイメージをプルし、コンテナを再作成してください。',
      dockerComposeTitle: 'Docker Compose',
      dockerComposeBody:
        'composeでFileUniを管理している場合、プロジェクトディレクトリからプルして再作成してください。',
      packageManagerTitle: 'システムパッケージマネージャー',
      packageManagerBody:
        'DEB / RPM / IPKインストールの場合、インストールファイルを上書きするのではなく、システムパッケージマネージャーを優先してください。',
      ikuaiAppMarketTitle: '爱快应用市场本地安装',
      ikuaiAppMarketBody:
        '下载匹配的 `.ipkg` 文件后，到爱快应用市场的本地安装页面上传，再执行安装并启动即可。',
      nodeGlobalTitle: 'npm / bun / pnpm グローバルインストール',
      nodeGlobalBody:
        'JavaScriptパッケージマネージャーでグローバルにインストールした場合、引き続き同じツールをアップデートに使用してください。',
    },
    sourceLabels: {
      unknown: '未指定',
      appimage: 'AppImage',
      standalone: 'スタンドアロンアーカイブ/直接インストール',
      install_script: 'インストールスクリプト',
      docker: 'Docker',
      docker_compose: 'Docker Compose',
      deb: 'DEBパッケージ',
      rpm: 'RPMパッケージ',
      ipk: 'IPKパッケージ',
      ikuai_ipkg: 'iKuai App Store パッケージ',
      homebrew: 'Homebrew',
      npm: 'npmグローバルインストール',
      bun: 'bunグローバルインストール',
      pnpm: 'pnpmグローバルインストール',
      winget: 'winget',
      choco: 'Chocolatey',
    },
  },
});

type LayoutGroupKey = 'nav' | 'auth' | 'footer';

type LayoutGroupMap<Group extends LayoutGroupKey> = {
  [Key in keyof LayoutCopy[Group]]: Record<Lang, LayoutCopy[Group][Key]>;
};


const invertLayoutGroup = <Group extends LayoutGroupKey>(group: Group): LayoutGroupMap<Group> => {
  const keys = Object.keys(layoutByLang.en[group]) as Array<keyof LayoutCopy[Group] & string>;
  return Object.fromEntries(
    keys.map((key) => [
      key,
      Object.fromEntries(
        (Object.keys(layoutByLang) as Lang[]).map((lang) => [
          lang,
          layoutByLang[lang][group][key],
        ]),
      ),
    ]),
  ) as LayoutGroupMap<Group>;
};

export const layoutCopy = {
  nav: invertLayoutGroup('nav'),
  auth: invertLayoutGroup('auth'),
  footer: invertLayoutGroup('footer'),
  footerTagline: Object.fromEntries(
    (Object.keys(layoutByLang) as Lang[]).map((lang) => [lang, layoutByLang[lang].footerTagline]),
  ) as Record<Lang, LayoutCopy['footerTagline']>,
};

export const marketingPageMeta = {
  download: marketingMetaDownload,
  update: marketingMetaUpdate,
} satisfies Record<'download' | 'update', Record<Lang, MarketingPageMetaItem>>;
