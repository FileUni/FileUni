import { defineLocaleBundle } from './core';

export type HomePageFeatureId =
  | 'lightweight'
  | 'performance'
  | 'nextcloud'
  | 'protection'
  | 'editing'
  | 'ecosystem';

export const homePageCopy = defineLocaleBundle({
  en: {
    metaTitle: 'Home',
    metaDescription:
      'A highly elastic self-hosted file platform. Adapts to your hardware, from low-spec devices to powerful servers, delivering a fast and stable private cloud.',
    badge:
      'Full Non-Commercial Pro Capabilities • Nextcloud Ecosystem Compatibility • External Mounts & Two-Way Sync • Online Collaboration',
    titleLead: 'Lighter, Faster, Simpler,',
    titleAccent: 'A Purer Private Cloud Storage.',
    heroDescription:
      'Stays light on modest hardware, unleashes full performance on stronger machines, and works smoothly with the ecosystem you already use. Enjoy a polished private cloud experience on any device.',
    primaryCta: 'Download Now',
    overviewTitle: 'Product Overview',
    overviewDescription:
      'A lightweight core extended by a rich ecosystem of modern NAS capabilities.',
    overviewCards: [
      {
        id: 'lightweight',
        title: 'Ultra-Lightweight Core',
        desc:
          'The core can start with about 15MB of available RAM, and 64MB-class devices are usually enough for a smooth baseline experience.',
      },
      {
        id: 'performance',
        title: 'Elastic Scalability',
        desc:
          'Unleashes massive throughput when deployed on modern multi-core servers with fast storage.',
      },
      {
        id: 'nextcloud',
        title: 'Nextcloud Compatibility',
        desc:
          'Native support for Nextcloud clients to seamlessly manage files, favorites, and shares.',
      },
      {
        id: 'protection',
        title: 'Data Protection',
        desc:
          'Offers directory-level AES-256 encryption and lightweight obfuscation for precise security.',
      },
      {
        id: 'editing',
        title: 'Online Collaboration',
        desc:
          'Integrates WOPI office engines, visual Markdown, and LaTeX for browser-based workflows.',
      },
      {
        id: 'ecosystem',
        title: 'Rich Ecosystem',
        desc:
          'Includes hardware transcoding, DDNS, and reverse proxy tools to centralize your home lab.',
      },
    ],
    ctaTitle: 'Build your cloud on your own terms',
    ctaDescription:
      'Start with the hardware you already own, and scale up your capabilities whenever you are ready.',
    ctaPrimary: 'Download and Install',
    docsCta: 'Documentation',
  },
  'zh-CN': {
    metaTitle: '首页',
    metaDescription:
      '一款极具弹性的自托管文件平台。无论是低配置的闲置旧设备，还是多核高性能服务器，都能为你提供稳定、极速的私有云体验。',
    badge: '功能全量开放 • Nextcloud 生态兼容 • 外部存储挂载/双向同步 • 在线协作',
    titleLead: '更轻、更快、更简单，',
    titleAccent: '更纯粹的私有云储存。',
    heroDescription:
      '低配轻盈如初，高配尽释性能；无需重装系统，兼容既有生态。让专业级私有云体验，在任何设备上都能如丝般顺滑。',
    primaryCta: '立即下载',
    overviewTitle: '功能概览',
    overviewDescription: '在极致轻量的内核之上，延伸出丰富的现代文件平台生态。',
    overviewCards: [
      {
        id: 'lightweight',
        title: '全场景适配的性能引擎',
        desc:
          '核心程序约 15MB 可用内存即可完成基础运行；64MB 级设备通常可较流畅使用。',
      },
      {
        id: 'performance',
        title: '100% Rust 极致确定性',
        desc:
          '利用强类型系统与所有权模型，确保高并发负载下的内存安全与零崩溃。践行零成本抽象，确保每一行代码都为性能服务。',
      },
      {
        id: 'nextcloud',
        title: '生态零门槛接入',
        desc:
          '原生实现 Nextcloud 核心协议标准。继续使用已有的客户端生态，底层换装更现代、更高效的 Rust 引擎，享受秒级响应速度。',
      },
      {
        id: 'protection',
        title: '精准数据保护',
        desc: '支持目录级 AES-256 强加密与低开销混淆，把性能损耗与绝对安全完美平衡。',
      },
      {
        id: 'editing',
        title: '在线协同办公',
        desc: '无缝集成在线 Office 引擎与可视化 Markdown 编辑器，随手记录与处理文档。',
      },
      {
        id: 'ecosystem',
        title: '丰富的全栈生态',
        desc: '内建硬件加速转码、DDNS 证书管理与反向代理等实用模块，打造全能网络中枢。',
      },
    ],
    ctaTitle: '从你现有的硬件开始',
    ctaDescription:
      '不需要专门采购昂贵的设备。先把你已有的闲置资源利用起来，随时可以向更强的硬件平滑迁移。',
    ctaPrimary: '下载并安装',
    docsCta: '查看文档',
  },
  es: {
    metaTitle: 'Inicio',
    metaDescription:
      'Una plataforma de archivos autoalojada con elasticidad real. Desde dispositivos modestos hasta servidores potentes, FileUni combina compatibilidad con Nextcloud, montajes de almacenamiento externo y colaboración online.',
    badge:
      'Capacidades Pro completas para uso no comercial • Compatibilidad con el ecosistema Nextcloud • Montajes externos y sincronización bidireccional • Colaboración online',
    titleLead: 'Más ligero, más rápido, más simple,',
    titleAccent: 'un almacenamiento privado en la nube más puro.',
    heroDescription:
      'Sigue siendo ligero en hardware modesto, libera todo su rendimiento en máquinas más potentes y se integra sin fricción con el ecosistema que ya usa. Disfrute de una experiencia de nube privada fluida en cualquier dispositivo.',
    primaryCta: 'Descargar ahora',
    overviewTitle: 'Resumen de funciones',
    overviewDescription:
      'Sobre un núcleo extremadamente ligero, FileUni extiende un ecosistema moderno de plataforma de archivos.',
    overviewCards: [
      {
        id: 'lightweight',
        title: 'Motor de rendimiento para todos los escenarios',
        desc:
          'El núcleo puede arrancar con unos 15MB de RAM disponible, y los equipos de 64MB suelen ofrecer una experiencia básica fluida.',
      },
      {
        id: 'performance',
        title: 'Determinismo extremo con Rust al 100%',
        desc:
          'La pila basada en Rust aprovecha tipos fuertes, ownership y abstracciones de coste cero para ofrecer más seguridad de memoria y estabilidad bajo cargas de alta concurrencia.',
      },
      {
        id: 'nextcloud',
        title: 'Acceso al ecosistema sin fricción',
        desc:
          'Implementa de forma nativa los protocolos principales de Nextcloud. Puede seguir usando sus clientes habituales mientras la capa inferior cambia a un motor Rust más moderno y eficiente.',
      },
      {
        id: 'protection',
        title: 'Protección de datos precisa',
        desc:
          'Admite cifrado AES-256 por directorio y ofuscación de bajo coste para equilibrar mejor el impacto en rendimiento y la protección real.',
      },
      {
        id: 'editing',
        title: 'Colaboración y edición online',
        desc:
          'Integra motores Office online y edición visual de Markdown para que documentos, notas y trabajo colaborativo permanezcan en el mismo espacio.',
      },
      {
        id: 'ecosystem',
        title: 'Ecosistema full-stack abundante',
        desc:
          'Incluye transcodificación acelerada por hardware, gestión de certificados DDNS y proxy inverso para convertir FileUni en un núcleo de red más completo.',
      },
    ],
    ctaTitle: 'Empiece con el hardware que ya tiene',
    ctaDescription:
      'No necesita comprar hardware costoso desde el principio. Aproveche primero sus recursos inactivos y migre sin fricción a máquinas más potentes cuando lo necesite.',
    ctaPrimary: 'Descargar e instalar',
    docsCta: 'Documentación',
  },
  de: {
    metaTitle: 'Startseite',
    metaDescription:
      'Eine selbstgehostete Dateiplattform mit echter Hardware-Elastizität. Von sparsamen Geräten bis zu leistungsstarken Servern verbindet FileUni Nextcloud-Kompatibilität, externe Speicher-Mounts und Online-Zusammenarbeit.',
    badge:
      'Volle Pro-Funktionen für nicht-kommerzielle Nutzung • Nextcloud-Ökosystem-Kompatibilität • Externe Mounts und Zwei-Wege-Synchronisierung • Online-Zusammenarbeit',
    titleLead: 'Leichter, schneller, einfacher,',
    titleAccent: 'ein reinerer privater Cloud-Speicher.',
    heroDescription:
      'Bleibt leicht auf schwächerer Hardware, nutzt starke Maschinen vollständig aus und passt sich ohne Reibung an das vorhandene Ökosystem an. So erhalten Sie auf jedem Gerät ein flüssiges Private-Cloud-Erlebnis.',
    primaryCta: 'Jetzt herunterladen',
    overviewTitle: 'Produktübersicht',
    overviewDescription:
      'Auf einem extrem schlanken Kern wächst FileUni zu einer umfangreichen modernen Dateiplattform heran.',
    overviewCards: [
      {
        id: 'lightweight',
        title: 'Leistungs-Engine für alle Szenarien',
        desc:
          'Der Kern kann mit etwa 15MB verfügbarem RAM starten, und Geräte der 64MB-Klasse liefern meist bereits eine flüssige Basiserfahrung.',
      },
      {
        id: 'performance',
        title: '100% Rust, maximale Deterministik',
        desc:
          'Der Rust-Stack nutzt starke Typisierung, Ownership und Zero-Cost-Abstraktionen, um bei hoher Parallelität mehr Speicher-Sicherheit und Stabilität zu liefern.',
      },
      {
        id: 'nextcloud',
        title: 'Ökosystem-Zugang ohne Reibung',
        desc:
          'Die Kernprotokolle von Nextcloud werden nativ umgesetzt. Sie können vorhandene Clients weiterverwenden und gleichzeitig im Unterbau auf eine modernere, effizientere Rust-Engine wechseln.',
      },
      {
        id: 'protection',
        title: 'Präziser Datenschutz',
        desc:
          'Unterstützt AES-256-Verschlüsselung pro Verzeichnis und eine leichtgewichtige Obfuskierung, um Leistungskosten und Schutz gezielt auszubalancieren.',
      },
      {
        id: 'editing',
        title: 'Online-Bearbeitung und Zusammenarbeit',
        desc:
          'Verbindet Online-Office-Engines mit visuellem Markdown, damit Dokumente, Notizen und Zusammenarbeit in einem gemeinsamen Arbeitsraum bleiben.',
      },
      {
        id: 'ecosystem',
        title: 'Reiches Full-Stack-Ökosystem',
        desc:
          'Mit Hardware-Transkodierung, DDNS-Zertifikatsverwaltung und Reverse Proxy wächst FileUni zu einem umfassenderen Netzwerk-Hub.',
      },
    ],
    ctaTitle: 'Starten Sie mit der Hardware, die Sie bereits besitzen',
    ctaDescription:
      'Sie müssen nicht sofort teure Hardware kaufen. Nutzen Sie zuerst vorhandene Altgeräte und migrieren Sie später reibungslos auf stärkere Systeme.',
    ctaPrimary: 'Herunterladen und installieren',
    docsCta: 'Dokumentation',
  },
  fr: {
    metaTitle: 'Accueil',
    metaDescription:
      'Une plateforme de fichiers auto-hébergée réellement élastique. Des machines modestes aux serveurs puissants, FileUni réunit compatibilité Nextcloud, montages de stockage externes et collaboration en ligne.',
    badge:
      'Capacités Pro complètes pour les usages non commerciaux • Compatibilité avec l’écosystème Nextcloud • Montages externes et synchronisation bidirectionnelle • Collaboration en ligne',
    titleLead: 'Plus léger, plus rapide, plus simple,',
    titleAccent: 'un stockage cloud privé plus pur.',
    heroDescription:
      'Reste léger sur du matériel modeste, libère toute sa puissance sur des machines plus solides et s’intègre naturellement à l’écosystème que vous utilisez déjà. Profitez d’une expérience de cloud privé fluide sur n’importe quel appareil.',
    primaryCta: 'Télécharger',
    overviewTitle: 'Aperçu du produit',
    overviewDescription:
      'À partir d’un cœur extrêmement léger, FileUni étend un écosystème moderne de plateforme de fichiers.',
    overviewCards: [
      {
        id: 'lightweight',
        title: 'Moteur de performance pour tous les scénarios',
        desc:
          'Le cœur peut démarrer avec environ 15MB de RAM disponible, et les appareils de la classe 64MB offrent souvent une expérience de base fluide.',
      },
      {
        id: 'performance',
        title: '100% Rust, déterminisme maximal',
        desc:
          'La pile Rust s’appuie sur le typage fort, l’ownership et les abstractions à coût nul pour fournir plus de sûreté mémoire et de stabilité sous forte concurrence.',
      },
      {
        id: 'nextcloud',
        title: 'Accès sans friction à l’écosystème',
        desc:
          'Les protocoles principaux de Nextcloud sont implémentés nativement. Vous pouvez conserver vos clients habituels tout en remplaçant la couche basse par un moteur Rust plus moderne et plus efficace.',
      },
      {
        id: 'protection',
        title: 'Protection des données ciblée',
        desc:
          'Prend en charge le chiffrement AES-256 par répertoire et une obfuscation légère pour mieux équilibrer le coût en performance et le niveau de protection réel.',
      },
      {
        id: 'editing',
        title: 'Édition et collaboration en ligne',
        desc:
          'Réunit moteurs Office en ligne et édition Markdown visuelle pour garder documents, notes et collaboration dans le même espace de travail.',
      },
      {
        id: 'ecosystem',
        title: 'Écosystème full-stack riche',
        desc:
          'Le transcodage matériel, la gestion DDNS des certificats et le reverse proxy font de FileUni un hub réseau plus complet.',
      },
    ],
    ctaTitle: 'Commencez avec le matériel que vous possédez déjà',
    ctaDescription:
      'Il n’est pas nécessaire d’acheter du matériel coûteux tout de suite. Réutilisez d’abord vos machines disponibles, puis migrez plus tard sans rupture vers un matériel plus puissant.',
    ctaPrimary: 'Télécharger et installer',
    docsCta: 'Documentation',
  },
  ru: {
    metaTitle: 'Главная',
    metaDescription:
      'Самостоятельно размещаемая файловая платформа с реальной аппаратной эластичностью. От слабых устройств до мощных серверов FileUni объединяет совместимость с Nextcloud, подключение внешних хранилищ и онлайн-совместную работу.',
    badge:
      'Полные Pro-возможности для некоммерческого использования • Совместимость с экосистемой Nextcloud • Подключение внешних хранилищ и двусторонняя синхронизация • Онлайн-сотрудничество',
    titleLead: 'Легче, быстрее, проще,',
    titleAccent: 'более чистое частное облачное хранилище.',
    heroDescription:
      'Остаётся лёгким на скромном железе, полностью раскрывает производительность на более мощных машинах и без лишних усилий встраивается в уже знакомую вам экосистему. Получайте плавный опыт работы с частным облаком на любом устройстве.',
    primaryCta: 'Скачать сейчас',
    overviewTitle: 'Обзор продукта',
    overviewDescription:
      'На базе чрезвычайно легкого ядра FileUni вырастает в богатую современную файловую платформу.',
    overviewCards: [
      {
        id: 'lightweight',
        title: 'Движок производительности для всех сценариев',
        desc:
          'Ядро может запускаться при наличии около 15MB свободной памяти, а устройства класса 64MB обычно дают достаточно плавный базовый опыт.',
      },
      {
        id: 'performance',
        title: '100% Rust и максимальная предсказуемость',
        desc:
          'Стек на Rust использует строгую типизацию, ownership и zero-cost abstractions, чтобы обеспечивать большую безопасность памяти и стабильность при высокой конкуренции.',
      },
      {
        id: 'nextcloud',
        title: 'Доступ к экосистеме без трения',
        desc:
          'Ключевые протоколы Nextcloud реализованы нативно. Вы можете сохранить привычные клиенты, заменив нижний слой на более современный и эффективный движок на Rust.',
      },
      {
        id: 'protection',
        title: 'Точная защита данных',
        desc:
          'Поддерживаются AES-256 на уровне каталогов и низкозатратная обфускация, чтобы точнее балансировать между ценой по производительности и уровнем защиты.',
      },
      {
        id: 'editing',
        title: 'Онлайн-редактирование и сотрудничество',
        desc:
          'Онлайн-офисные движки и визуальный Markdown объединены так, чтобы документы, заметки и совместная работа оставались в одном рабочем пространстве.',
      },
      {
        id: 'ecosystem',
        title: 'Богатая full-stack экосистема',
        desc:
          'Аппаратное транскодирование, управление сертификатами DDNS и reverse proxy превращают FileUni в более полный сетевой хаб.',
      },
    ],
    ctaTitle: 'Начните с того железа, которое у вас уже есть',
    ctaDescription:
      'Необязательно сразу покупать дорогое новое оборудование. Сначала задействуйте имеющиеся простаивающие устройства, а затем безболезненно переходите на более мощные машины.',
    ctaPrimary: 'Скачать и установить',
    docsCta: 'Документация',
  },
  ja: {
    metaTitle: 'ホーム',
    metaDescription:
      'ハードウェアに合わせて伸縮するセルフホスト型ファイルプラットフォーム。低スペック端末から高性能サーバーまで、FileUni は Nextcloud 互換、外部ストレージのマウント、オンライン共同作業を一つにまとめます。',
    badge:
      '非商用で使える完全な Pro 機能 • Nextcloud エコシステム互換 • 外部マウントと双方向同期 • オンライン共同作業',
    titleLead: 'より軽く、より速く、よりシンプルに、',
    titleAccent: 'より純粋なプライベートクラウドストレージ。',
    heroDescription:
      '控えめなハードウェアでも軽快に動き、より強力なマシンでは性能をしっかり引き出し、既存のエコシステムにも自然に溶け込みます。どの端末でもなめらかなプライベートクラウド体験を届けます。',
    primaryCta: '今すぐダウンロード',
    overviewTitle: '製品の概要',
    overviewDescription:
      '極めて軽量なコアの上に、現代的なファイルプラットフォームのエコシステムを拡張しています。',
    overviewCards: [
      {
        id: 'lightweight',
        title: 'あらゆる場面に対応する性能エンジン',
        desc:
          'コアは利用可能メモリが約15MBあれば起動でき、64MB級の端末では基本利用が比較的スムーズです。',
      },
      {
        id: 'performance',
        title: '100% Rust による高い決定性',
        desc:
          'Rust スタックは強い型付け、所有権、ゼロコスト抽象化を活かし、高並行負荷でもより高いメモリ安全性と安定性を実現します。',
      },
      {
        id: 'nextcloud',
        title: '摩擦のないエコシステム接続',
        desc:
          'Nextcloud の主要プロトコルをネイティブに実装しています。既存クライアントをそのまま使いながら、下層だけをよりモダンで効率的な Rust エンジンへ置き換えられます。',
      },
      {
        id: 'protection',
        title: '精密なデータ保護',
        desc:
          'ディレクトリ単位の AES-256 暗号化と低負荷の難読化に対応し、性能コストと保護強度のバランスをより細かく調整できます。',
      },
      {
        id: 'editing',
        title: 'オンライン編集と共同作業',
        desc:
          'オンライン Office エンジンとビジュアル Markdown 編集を統合し、文書、ノート、共同作業を同じワークスペースに保ちます。',
      },
      {
        id: 'ecosystem',
        title: '豊かなフルスタックエコシステム',
        desc:
          'ハードウェアトランスコード、DDNS 証明書管理、リバースプロキシを備え、FileUni をより総合的なネットワークハブへ押し上げます。',
      },
    ],
    ctaTitle: 'まずは手元のハードウェアから始める',
    ctaDescription:
      '最初から高価な新ハードウェアを買う必要はありません。まずは眠っている機器を活用し、必要になった時点でより強力なハードウェアへ滑らかに移行できます。',
    ctaPrimary: 'ダウンロードしてインストール',
    docsCta: 'ドキュメント',
  },
});
