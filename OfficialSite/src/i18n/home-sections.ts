import type { Lang } from './routing';
import { toTraditionalChineseDeep } from './core';

type FeatureCard = {
  title: string;
  desc: string;
  emphasisTerms?: string[];
  isBeta?: boolean;
  isPlanned?: boolean;
};

export type FeaturesPageCopy = {
  metaTitle: string;
  metaDescription: string;
  hero: {
    badge: string;
    titleLead: string;
    titleAccent: string;
    description: string;
  };
  trust: {
    sloganTitle: string;
    sloganDesc: string;
    title: string;
    description: string;
    githubText: string;
  };
  level1: {
    title: string;
    description: string;
    cards: FeatureCard[];
  };
  level2: {
    badge: string;
    title: string;
    description: string;
    cta: string;
  };
  level3: {
    title: string;
    description: string;
    officePreviewLabels?: string[];
    cards: FeatureCard[];
  };
  level4: {
    title: string;
    description: string;
    cards: FeatureCard[];
  };
  level5: {
    title: string;
    description: string;
    moreComing: string;
    cards: FeatureCard[];
  };
};

const en = {
  metaTitle: 'Features',
  metaDescription:
    'From hardware limits to a high-performance private cloud. Explore FileUni capabilities including Nextcloud compatibility, encryption, and more.',
  hero: {
    badge: 'Core Capabilities & Ecosystem',
    titleLead: 'More Than Just Storage.',
    titleAccent: 'A Digital Hub.',
    description:
      'FileUni is built around extreme lightweight deployment and high scalability. On top of this rock-solid core, it seamlessly integrates with the Nextcloud ecosystem and provides accessible online collaboration, data protection, and a rich set of network tools.',
  },
  trust: {
    sloganTitle:
      'The Free Edition Already Includes the Full Pro-Grade Capability Set for Non-Commercial Use.',
    sloganDesc:
      'The free edition of FileUni is not an artificially restricted base tier. It opens the full Pro-grade capability set, and commercial licensing only becomes relevant when you need paid operations, brand customization, or organization-level value-added services.',
    title: 'Flawless Privacy, Core Source Code Open for Review',
    description:
      'To guarantee absolute data security, core modules like the VFS (Virtual File System) are hosted on GitHub for community security audits. We maintain a sustainable fair-code model without ever compromising on transparency.',
    githubText: 'Review Core Code on GitHub',
  },
  level1: {
    title: '',
    description: '',
    cards: [
      {
        title: 'Squeeze Idle Hardware',
        desc: 'The core can start with about 15MB of available RAM, and 64MB-class devices are usually enough for a smooth baseline experience.',
      },
      {
        title: 'Unleash High-End Power',
        desc: 'When migrating to a multi-core CPU and 10GbE storage, the system naturally expands to consume all available resources for blistering throughput.',
      },
      {
        title: 'Cloud Mount & Two-Way Sync',
        desc: 'Seamlessly mounts external public clouds as personal directories, powered by a built-in scheduled two-way sync engine.',
      },
      {
        title: 'Rust Full-Stack Foundation',
        desc: 'From backend services to protocol layers, the stack stays centered on Rust, giving FileUni a steadier balance of performance, resource control, concurrency, and long-term maintainability.',
      },
    ],
  },
  level2: {
    badge: 'Important Feature',
    title: 'Nextcloud Ecosystem Compatibility',
    description:
      'Nextcloud compatibility is not only about keeping familiar apps. More importantly, it lets you reuse the wider Nextcloud ecosystem, including its extended WebDAV behaviors and the third-party apps that depend on them. Desktop and mobile client support is only one part of that value.',
    cta: 'View Client Compatibility Checklist',
  },
  level3: {
    title: 'Editing and Collaboration',
    description: '',
    cards: [
      {
        title: 'Visual Markdown',
        desc: 'A WYSIWYG online Markdown editor with mind map, flowchart, and LaTeX rendering support. It also works with Nextcloud Notes clients and keeps moving toward the editing and rendering quality expected from dedicated note software.',
        emphasisTerms: ['mind map', 'flowchart'],
      },
      {
        title: 'WOPI Office Integration',
        desc: 'Connect Office Online, Collabora Online, or OnlyOffice when documents, spreadsheets, and slides need familiar browser-based collaboration.',
      },
      {
        title: 'Online LaTeX Editing and Rendering',
        desc: 'Built for academic and technical writing, with online LaTeX formula editing, real-time rendering, and in-browser preview in the same workflow.',
      },
      {
        title: 'Registration-Free External Collaboration',
        desc: 'Easily share upload and write permissions for specific directories with external personnel. External collaborators can drop or modify files without registering an account, making cross-team file exchange incredibly smooth.',
      },
      {
        title: 'Professional Full-Format Preview',
        desc: 'Deeply supports direct previews of professional design files like PSD and AI, as well as 3D model formats like OBJ, STL, GLTF/GLB, alongside standard media and documents. Grasp the big picture without downloading.',
      },
    ],
    officePreviewLabels: ['Docs', 'Sheets', 'Slides'],
  },
  level4: {
    title: 'Data Protection',
    description:
      'Supports both encrypted storage and obfuscated storage. Whether you want to reduce automated scanning or lower the exposure risk after physical storage leakage, you can choose the right protection model directory by directory.',
    cards: [
      {
        title: 'Directory-Level AES-256',
        desc: 'Enable military-grade encryption only for specific directories containing core credentials or highly sensitive documents.',
      },
      {
        title: 'Fast Obfuscation',
        desc: 'Add lightweight obfuscation to standard directories. While not strict encryption, it prevents automated scanners from snooping with minimal overhead.',
      },
      {
        title: 'WAL Data Integrity',
        desc: 'Powered by Write-Ahead Logging mechanisms, ensuring the filesystem structure remains intact even after sudden crashes or power loss.',
      },
    ],
  },
  level5: {
    title: 'Ecosystem and Extensions',
    description:
      'From media playback and network operations to personal collaboration, subscriptions, and offline acquisition, FileUni keeps expanding toward a more complete private digital hub.',
    moreComing: 'More coming soon',
    cards: [
      {
        title: 'Hardware Transcoding',
        desc: 'Weak internet outside? Device too old for 4K? Utilize GPU-accelerated real-time HLS transcoding to stream original media flawlessly to your screen.',
        isBeta: true,
      },
      {
        title: 'Dynamic DDNS',
        desc: 'Integrated dynamic DNS resolution keeps your home network, edge device, or self-hosted node reachable even when the public IP changes.',
        isBeta: true,
      },
      {
        title: 'SSL Certificate Management',
        desc: 'Automated ACME HTTPS certificate issuance and renewal keeps external access encrypted with less manual maintenance.',
        isBeta: true,
      },
      {
        title: 'Reverse Proxy Service',
        desc: 'Built-in Nginx-like reverse proxy management. Elegantly route and forward all your internal web services through a single port.',
        isBeta: true,
      },
      {
        title: 'Multi-Protocol Access',
        desc: 'The same file space can be reached through WebUI, WebDAV, S3, SFTP, and FTP, so different tools and workflows can connect without rebuilding everything around a single client.',
      },
      {
        title: 'Multi-Backend Storage',
        desc: 'Built on OpenDAL and remote mount capabilities, FileUni can bridge local storage, WebDAV, S3-compatible clouds, Google Drive, Dropbox, OneDrive, and more backends.',
      },
      {
        title: 'Android / iPhone / iPad Packages',
        desc: 'Android APK and iPhone/iPad IPA packages make graphical deployment easier on older devices; the current iOS package still requires self-signing before installation.',
        isBeta: true,
      },
      {
        title: 'Email Send/Receive',
        desc: 'A unified email management module to fetch and send across multiple inboxes, keeping your communication data strictly local.',
        isBeta: true,
      },
      {
        title: 'Personal IM Center',
        desc: 'A lightweight instant messaging server supporting private messages and channels, providing a purely private communication space for families or small teams.',
        isBeta: true,
      },
      {
        title: 'Private Site Navigation',
        desc: 'A planned private start page that can aggregate frequently used family or team services into one internal entry point.',
        isPlanned: true,
      },
      {
        title: 'Automated Full System Backup',
        desc: 'Built-in backup engine that non-destructively exports core databases, settings, and metadata into lightweight archives, ensuring reliable system restoration and migration.',
      },
      {
        title: 'Bloom Filter Pre-Warming',
        desc: 'Handles high-concurrency checks using memory-level bloom filters automatically rebuilt in the background, significantly reducing database I/O stress.',
      },
      {
        title: 'Intelligent Background Scheduler',
        desc: 'An independent asynchronous task architecture silently handles quota calibration, interrupted task recovery, trash cleanup, and S3 multipart garbage collection.',
      },
      {
        title: 'Multi-Tenant RBAC & Quotas',
        desc: 'Fine-grained Role-Based Access Control that goes beyond simple module toggles, assigning independent storage quotas and security policies to different user groups.',
      },
      {
        title: 'Private Note System',
        desc: 'A planned private note system for continuous capture, organization, and accumulation of personal or team knowledge.',
        isPlanned: true,
      },
      {
        title: 'Private m3u8 Subscription',
        desc: 'A planned private m3u8 subscription capability for easier management and distribution of personal media subscription content.',
        isPlanned: true,
      },
      {
        title: 'Universal Offline Downloads',
        desc: 'A planned offline download engine with BT, magnet links, and common protocols so your private hub can keep fetching resources around the clock.',
        isPlanned: true,
      },
    ],
  },
} satisfies FeaturesPageCopy;

const zhCn = {
  metaTitle: '特性',
  metaDescription: '跨越硬件限制的高性能私有云。探索 FileUni 在 Nextcloud 兼容、加密存储、在线协同等方面的全栈特性。',
  hero: {
    badge: '功能全景图',
    titleLead: '不仅是存储，',
    titleAccent: '更是数字中枢。',
    description: 'FileUni 围绕着“极度轻量与高伸缩性”构建核心。在此基础之上，它原生兼容 Nextcloud 生态，并为你准备了触手可及的在线协同、数据保护与丰富的周边网络工具。',
  },
  trust: {
    sloganTitle: '更完整，也更纯粹的私有云存储',
    sloganDesc:
      '跨硬件弹性伸缩\n从低配硬件上的轻量部署，到高性能集群中的高并发吞吐，FileUni 用同一套底层覆盖完整部署跨度。\n\n一体化生态协同\nNextcloud 生态兼容、外部存储挂载、定时双向同步、Markdown 与 WOPI Office 协同，被整合进连续一致的私有云体验。\n\n更完整，也更纯粹。',
    title: '源码透明，数据隐私安全可见',
    description:
      '安全模块开源：核心模块源码公开接受审阅，让隐私安全可见、可查。\n\n发布过程透明：坚持源码与构建版本一致性校验，确保公开代码的真实有效。\n\n用透明构建信任。',
    githubText: '前往 GitHub 审阅核心源码',
  },
  level1: {
    title: '',
    description: '',
    cards: [
      {
        title: '资源受限环境良好运行',
        desc: '核心程序约 15MB 可用内存即可完成基础运行；64MB 级设备通常可较流畅使用。',
      },
      {
        title: '顶级硬件潜能全量释放',
        desc: '在面对多核 CPU 与万兆网络环境时，系统架构将全量舒展，智能吃透一切硬件资源，为您呈上超越想象的极速并发吞吐体验。',
      },
      {
        title: '外挂云存储与双向同步',
        desc: '独具特色地将外部公有云无缝挂载为个人私有目录，内建定时双向同步引擎，让公有云的庞大容量与私有云的便捷管理完美融合。',
      },
      {
        title: '坚如磐石的全栈底层',
        desc: '从核心网络到协议适配全部基于 Rust 全栈重构，天然规避内存安全隐患，在长期高负载运行中为您提供免维护的安心保障。',
      },
    ],
  },
  level2: {
    badge: '重磅生态',
    title: '全面拥抱 Nextcloud 繁荣生态',
    description: '原生兼容 Nextcloud 私有 WebDAV 协议与 API，更兼容 Nextcloud 的 PC 客户端与移动 App，无缝接入原本支持 Nextcloud 的繁荣第三方应用生态。',
    cta: '查看客户端生态兼容性',
  },
  level3: {
    title: '在线编辑与协作',
    description: '',
    cards: [
      {
        title: '可视化 Markdown',
        desc: '提供所见即所得的在线 Markdown 编辑体验，支持思维导图、流程图与 LaTeX 渲染，同时兼容 Nextcloud Notes 客户端，并持续朝专业笔记软件的编辑与渲染能力靠拢。',
        emphasisTerms: ['思维导图', '流程图'],
      },
      {
        title: 'WOPI Office 集成',
        desc: '原生支持对接 Office Online、Collabora Online 或 OnlyOffice，在网页端协同编辑文档、表格与幻灯片。',
      },
      {
        title: 'LaTeX 在线编辑与渲染',
        desc: '面向学术与技术写作者，支持在线 LaTeX 公式编辑、实时渲染与网页端预览。',
      },
      {
        title: '免注册外部协作',
        desc: '轻松向外部人员分享特定目录的上传与写入权限。外部协作者无需注册账号，即可向指定文件夹投递或修改文件，让跨团队文件交换与资料收集变得无比顺畅。',
      },
      {
        title: '全格式专业预览',
        desc: '不仅支持常规图片与视频，更深度支持 PSD、AI 等专业设计文件，以及 OBJ、STL、GLTF/GLB 等 3D 模型格式的直接预览，无需下载即可洞悉全局。',
      },
    ],
    officePreviewLabels: ['文档', '表格', '幻灯片'],
  },
  level4: {
    title: '数据保护与存储安全',
    description: '',
    cards: [
      {
        title: '目录级 AES-256 强加密',
        desc: '只对存放核心凭证或私密文档的特定目录开启军工级加密，把性能开销用在刀刃上。',
      },
      {
        title: '低开销快速混淆',
        desc: '为普通目录加上轻量级混淆防扫描。它不是严格的加密，但能以极低的性能损耗防住自动化程序的嗅探。',
      },
      {
        title: 'WAL 数据一致性',
        desc: '底层采用写前日志（Write-ahead logging）机制，在意外崩溃或断电后尽最大努力保持文件系统结构完整。',
      },
    ],
  },
  level5: {
    title: '生态与扩展能力',
    description: 'FileUni 正在朝着更完整的私有数字中枢继续扩展。',
    moreComing: '更多敬请期待',
    cards: [
      {
        title: '硬件加速转码',
        desc: '在外网速差？设备太老解不动 4K 原盘？借助 GPU 加速的实时 HLS 转码，将原片丝滑推送到你的屏幕前。',
        isBeta: true,
      },
      {
        title: 'DDNS 动态域名',
        desc: '集成域名动态解析能力，让家庭网络、边缘设备或自托管节点在公网 IP 变化后依然易于访问。',
        isBeta: true,
      },
      {
        title: 'SSL 证书管理',
        desc: '集成 ACME 自动化 HTTPS 证书签发与续期，让外网访问更容易保持加密与可用。',
        isBeta: true,
      },
      {
        title: '反向代理服务',
        desc: '内置类似 Nginx 的建站与反代管理功能，一个端口就能优雅地分配和转发你内网的所有 Web 服务。',
        isBeta: true,
      },
      {
        title: '多协议访问入口',
        desc: '同一套文件能力可通过 WebUI、WebDAV、S3、SFTP 与 FTP 多种方式访问，无需围绕单一客户端重建工作流。',
      },
      {
        title: '多后端存储接入',
        desc: '基于 OpenDAL 与远程挂载能力，支持本地存储、WebDAV、S3 兼容云存储、Google Drive、Dropbox、OneDrive 等多种后端，并可继续扩展更多云存储。',
      },
      {
        title: 'Android / iPhone / iPad 安装包',
        desc: '提供 Android APK 与 iPhone/iPad IPA 安装包，让旧设备也能直接上手图形化部署；其中 iOS 版本当前仍需自行签名后安装。',
        isBeta: true,
      },
      {
        title: '邮件代收发',
        desc: '统一的邮件管理模块，支持多邮箱代收与代发，帮助你把邮件收发能力集中到自己的系统中。',
        isBeta: true,
      },
      {
        title: '个人即时通讯中心 IM',
        desc: '轻量化个人即时通讯中心 IM，支持纯 P2P 加密通讯、WebSocket、第三方 MQTT、文件传输以及音视频通话，为家庭或小团队提供更完整的私有交流能力。',
        isBeta: true,
      },
      {
        title: '私有网站导航',
        desc: '规划中的私有网站导航页，可统一聚合家庭或团队常用服务入口，作为你的内部起始页。',
        isPlanned: true,
      },
      {
        title: '全量系统灾备与导出',
        desc: '内置原生系统备份引擎，支持将核心数据库、关键配置与元数据无损导出并自动归档为独立压缩包，让整机迁移与灾难恢复更安心。',
      },
      {
        title: '内存级布隆过滤器预热',
        desc: '内置后台重构与预热逻辑，在面对海量用户与高频探测时，通过内存级布隆过滤器直接拦截无效请求，极大减轻底层数据库压力。',
      },
      {
        title: '智能后台异步调度',
        desc: '独立的异步后台运维架构，在无感状态下自动执行全站存储配额校准、中断任务恢复、回收站清理与遗留 S3 分块垃圾回收。',
      },
      {
        title: '多租户级 RBAC 与配额',
        desc: '提供细粒度的基于角色访问控制模型，不仅能控制模块开关，更能为不同层级的用户群组赋予完全独立的默认存储配额与安全策略。',
      },
      {
        title: '私有笔记系统',
        desc: '规划中的私有笔记系统，面向持续记录、整理与沉淀个人或团队知识内容。',
        isPlanned: true,
      },
      {
        title: '私有 m3u8 订阅',
        desc: '规划中的私有 m3u8 订阅能力，用于更方便地管理和分发个人媒体订阅内容。',
        isPlanned: true,
      },
      {
        title: '全能离线下载',
        desc: '规划中的全能离线下载引擎，支持 BT、磁力链及常规协议，让数字中枢全天候为您获取资源。',
        isPlanned: true,
      },
    ],
  },
} satisfies FeaturesPageCopy;

const es = {
  metaTitle: 'Funciones',
  metaDescription: 'Descubre las capacidades de FileUni: compatibilidad Nextcloud, protección de datos, edición online y más.',
  hero: {
    badge: 'Capacidades principales y ecosistema',
    titleLead: 'Más que almacenamiento.',
    titleAccent: 'Un centro digital.',
    description: 'FileUni se basa en un despliegue ultraligero y alta escalabilidad. Sobre este sólido núcleo, se integra con el ecosistema Nextcloud y ofrece colaboración online, protección de datos y herramientas de red.',
  },
  trust: {
    sloganTitle: 'La edición gratuita ya incluye el conjunto completo de capacidades de nivel Pro para uso no comercial.',
    sloganDesc:
      'La edición gratuita de FileUni no es una base recortada artificialmente. Abre el conjunto completo de capacidades de nivel Pro, y la licencia comercial solo entra en juego cuando hacen falta operaciones de pago, personalización de marca o servicios avanzados a nivel organizativo.',
    title: 'Privacidad impecable y código central abierto para revisión',
    description: 'Para ofrecer la protección más sólida a sus datos, publicamos en GitHub el código fuente de módulos centrales como VFS (sistema de archivos virtual) para auditorías de seguridad de la comunidad. Mantenemos un modelo de negocio sostenible sin reservarnos nada en seguridad ni transparencia.',
    githubText: 'Revisar el núcleo en GitHub',
  },
  level1: {
    title: '',
    description: '',
    cards: [
      {
        title: 'Aprovecha hardware inactivo',
        desc: 'El núcleo puede arrancar con unos 15MB de RAM disponible, y los equipos de 64MB suelen ofrecer una experiencia básica fluida.',
      },
      {
        title: 'Desata el alto rendimiento',
        desc: 'Al migrar a CPU multinúcleo, el sistema consume todos los recursos para una velocidad extrema.',
      },
      {
        title: 'Montaje en la Nube y Sincronización Bidireccional',
        desc: 'Monta de forma transparente nubes públicas externas como directorios personales, impulsado por un motor integrado de sincronización bidireccional programada.',
      },
      {
        title: 'Base Full-Stack en Rust',
        desc: 'Desde los servicios internos hasta la adaptación de protocolos, la pila gira alrededor de Rust para equilibrar mejor rendimiento, control de recursos y evolución a largo plazo.',
      },
    ],
  },
  level2: {
    badge: 'Característica Importante',
    title: 'Compatibilidad con el ecosistema Nextcloud',
    description: 'La compatibilidad con Nextcloud no solo conserva hábitos de uso. También permite reutilizar el ecosistema de Nextcloud, incluido su WebDAV extendido y las aplicaciones de terceros que dependen de ese protocolo.',
    cta: 'Ver compatibilidad de clientes',
  },
  level3: {
    title: 'Edición y colaboración',
    description: '',
    cards: [
      {
        title: 'Markdown Visual',
        desc: 'Editor Markdown visual en línea con soporte para renderizar mapas mentales, diagramas de flujo y LaTeX. También es compatible con clientes Nextcloud Notes y sigue acercándose al nivel de edición y renderizado de un software profesional de notas.',
        emphasisTerms: ['mapas mentales', 'diagramas de flujo'],
      },
      {
        title: 'Integración WOPI Office',
        desc: 'Conecta Office Online, Collabora Online u OnlyOffice cuando necesites colaboración documental familiar directamente en el navegador.',
      },
      {
        title: 'Edición y renderizado LaTeX online',
        desc: 'Pensado para redacción académica y técnica, con edición de fórmulas LaTeX, renderizado en tiempo real y vista previa en el navegador dentro del mismo flujo de trabajo.',
      },
      {
        title: 'Colaboración externa sin registro',
        desc: 'Comparte fácilmente permisos de subida y escritura de carpetas específicas con personal externo. Los colaboradores externos pueden enviar o modificar archivos sin registrar una cuenta, facilitando el intercambio.',
      },
      {
        title: 'Previsualización profesional en todos los formatos',
        desc: 'Soporta de forma nativa la previsualización directa de archivos de diseño profesional como PSD y AI, así como formatos de modelos 3D como OBJ, STL, GLTF/GLB, junto a documentos estándar.',
      },
    ],
    officePreviewLabels: ['Docs', 'Hojas', 'Slides'],
  },
  level4: {
    title: 'Protección de datos y almacenamiento',
    description: 'Admite almacenamiento cifrado y almacenamiento ofuscado. Así puedes reducir el riesgo de escaneo automático o de exposición directa si el soporte físico se filtra.',
    cards: [
      {
        title: 'AES-256 por Directorio',
        desc: 'Activa cifrado de grado militar solo para carpetas específicas con documentos sensibles.',
      },
      {
        title: 'Ofuscación Rápida',
        desc: 'Añade ofuscación ligera a carpetas comunes para evitar escaneos automáticos sin pérdida de rendimiento.',
      },
      {
        title: 'Integridad WAL',
        desc: 'Mecanismos Write-Ahead Logging para mantener la estructura intacta tras apagones repentinos.',
      },
    ],
  },
  level5: {
    title: 'Ecosistema y ampliaciones',
    description: 'Desde la reproducción multimedia y la operación de red hasta la colaboración personal, las suscripciones y la descarga offline, FileUni sigue ampliándose como un centro digital privado más completo.',
    moreComing: 'Próximamente más',
    cards: [
      {
        title: 'Transcodificación por Hardware',
        desc: 'Transcodificación HLS en tiempo real con GPU para streaming perfecto de contenido original.',
        isBeta: true,
      },
      {
        title: 'DDNS dinámico',
        desc: 'La resolución DNS dinámica integrada mantiene accesible su red doméstica, dispositivo de borde o nodo self-hosted incluso cuando cambia la IP pública.',
        isBeta: true,
      },
      {
        title: 'Gestión de certificados SSL',
        desc: 'La emisión y renovación automáticas de certificados HTTPS mediante ACME ayudan a mantener cifrado el acceso externo con menos trabajo manual.',
        isBeta: true,
      },
      {
        title: 'Proxy Inverso',
        desc: 'Gestión de proxy inverso tipo Nginx integrada. Enruta todos tus servicios web por un solo puerto.',
        isBeta: true,
      },
      {
        title: 'Acceso multiprotocolo',
        desc: 'El mismo espacio de archivos puede abrirse mediante WebUI, WebDAV, S3, SFTP y FTP, para que distintas herramientas y flujos se conecten sin reconstruir todo alrededor de un único cliente.',
      },
      {
        title: 'Integración de múltiples backends de almacenamiento',
        desc: 'Basado en OpenDAL y en la capacidad de montaje remoto, FileUni puede conectar almacenamiento local, WebDAV, nubes compatibles con S3, Google Drive, Dropbox, OneDrive y más backends.',
      },
      {
        title: 'Paquetes Android / iPhone / iPad',
        desc: 'Los paquetes APK para Android y IPA para iPhone/iPad facilitan el despliegue gráfico en dispositivos antiguos; el paquete actual de iOS todavía requiere firma manual antes de instalarse.',
        isBeta: true,
      },
      {
        title: 'Envío/Recepción de Email',
        desc: 'Módulo de gestión de correo para centralizar múltiples bandejas de entrada localmente.',
        isBeta: true,
      },
      {
        title: 'Centro de Mensajería IM',
        desc: 'Servidor de mensajería instantánea para canales y mensajes en un entorno totalmente controlado.',
        isBeta: true,
      },
      {
        title: 'Navegación privada de sitios',
        desc: 'Página de inicio privada planificada para reunir en un solo punto interno los accesos habituales de la familia o del equipo.',
        isPlanned: true,
      },
      {
        title: 'Copia de Seguridad Completa Automatizada',
        desc: 'Motor de backup integrado que exporta bases de datos, ajustes y metadatos sin pérdidas hacia archivos ligeros, asegurando la restauración y migración del sistema.',
      },
      {
        title: 'Precalentamiento de Bloom Filters',
        desc: 'Maneja comprobaciones de alta concurrencia usando filtros Bloom en memoria reconstruidos automáticamente en segundo plano, reduciendo drásticamente el estrés de I/O en la base de datos.',
      },
      {
        title: 'Programador Inteligente en Segundo Plano',
        desc: 'Una arquitectura de tareas asíncrona independiente que maneja silenciosamente la calibración de cuotas, recuperación de tareas interrumpidas, limpieza de papelera y recolección de basura S3.',
      },
      {
        title: 'RBAC y Cuotas Multitenant',
        desc: 'Control de Acceso Basado en Roles (RBAC) granular que va más allá de activar módulos, asignando cuotas de almacenamiento y políticas de seguridad independientes a diferentes grupos.',
      },
      {
        title: 'Sistema privado de notas',
        desc: 'Sistema privado de notas planificado para registrar, organizar y acumular conocimiento personal o de equipo de forma continua.',
        isPlanned: true,
      },
      {
        title: 'Suscripción privada de m3u8',
        desc: 'Capacidad planificada de suscripción privada a m3u8 para gestionar y distribuir con más facilidad contenidos de suscripción multimedia personales.',
        isPlanned: true,
      },
      {
        title: 'Descarga offline universal',
        desc: 'Motor de descarga offline planificado con soporte para BT, enlaces magnet y protocolos comunes, para que su centro digital siga obteniendo recursos todo el tiempo.',
        isPlanned: true,
      },
    ],
  },
} satisfies FeaturesPageCopy;

const de = {
  metaTitle: 'Funktionen',
  metaDescription: 'Erkunden Sie die Fähigkeiten von FileUni: Nextcloud-Kompatibilität, Verschlüsselung, Online-Bearbeitung und mehr.',
  hero: {
    badge: 'Kernfunktionen & Ökosystem',
    titleLead: 'Mehr als nur Speicher.',
    titleAccent: 'Ein digitaler Hub.',
    description: 'FileUni basiert auf extrem leichtem Deployment und Skalierbarkeit. Es integriert sich nahtlos in das Nextcloud-Ökosystem und bietet Online-Zusammenarbeit, Datenschutz und Netzwerk-Tools.',
  },
  trust: {
    sloganTitle: 'Die kostenlose Edition umfasst bereits den vollständigen Pro-Funktionsumfang für nicht-kommerzielle Nutzung.',
    sloganDesc:
      'Die kostenlose Edition von FileUni ist keine künstlich beschnittene Basisversion. Sie öffnet den vollständigen Pro-Funktionsumfang, und eine kommerzielle Lizenz wird erst dann relevant, wenn bezahlter Betrieb, Markenanpassung oder organisationale Mehrwertdienste benötigt werden.',
    title: 'Makellose Privatsphäre, Kernquellcode offen zur Prüfung',
    description: 'Um Ihren Daten den bestmöglichen Schutz zu geben, veröffentlichen wir den Quellcode zentraler Module wie VFS (virtuelles Dateisystem) auf GitHub für Sicherheitsprüfungen durch die Community. Wir verfolgen ein nachhaltiges Geschäftsmodell, ohne bei Sicherheit und Transparenz etwas zurückzuhalten.',
    githubText: 'Kernquellcode auf GitHub prüfen',
  },
  level1: {
    title: '',
    description: '',
    cards: [
      {
        title: 'Alte Hardware nutzen',
        desc: 'Der Kern kann mit etwa 15MB verfügbarem RAM starten, und Geräte der 64MB-Klasse bieten meist bereits eine flüssige Basiserfahrung.',
      },
      {
        title: 'High-End-Leistung',
        desc: 'Bei Migration auf Multi-Core CPUs nutzt das System alle Ressourcen für maximalen Durchsatz.',
      },
      {
        title: 'Cloud-Mount & Zwei-Wege-Synchronisierung',
        desc: 'Nahtloses Einbinden externer öffentlicher Clouds als persönliche Verzeichnisse, unterstützt von einer integrierten, geplanten Zwei-Wege-Synchronisierung.',
      },
      {
        title: 'Rust als Full-Stack-Basis',
        desc: 'Von internen Diensten bis zur Protokollanpassung basiert der Stack auf Rust und bringt damit eine bessere Balance aus Leistung, Ressourcenkontrolle und langfristiger Wartbarkeit.',
      },
    ],
  },
  level2: {
    badge: 'Wichtige Funktion',
    title: 'Nextcloud-Ökosystem-Kompatibilität',
    description: 'Die Nextcloud-Kompatibilität bedeutet nicht nur vertraute Apps. Sie macht auch das erweiterte WebDAV-Modell von Nextcloud und die darauf aufbauenden Drittanbieter-Anwendungen weiter nutzbar.',
    cta: 'Kompatibilitätsliste anzeigen',
  },
  level3: {
    title: 'Bearbeitung und Zusammenarbeit',
    description: '',
    cards: [
      {
        title: 'Visuelles Markdown',
        desc: 'Visueller Online-Markdown-Editor mit Rendering für Mindmaps, Flowcharts und LaTeX. Gleichzeitig kompatibel mit Nextcloud Notes und mit dem Anspruch, sich an professionelle Notizsoftware anzunähern.',
        emphasisTerms: ['Mindmaps', 'Flowcharts'],
      },
      {
        title: 'WOPI Office-Integration',
        desc: 'Binden Sie Office Online, Collabora Online oder OnlyOffice an, wenn vertraute Dokumentbearbeitung direkt im Browser gefragt ist.',
      },
      {
        title: 'Online-LaTeX-Bearbeitung und Rendering',
        desc: 'Für wissenschaftliches und technisches Schreiben, mit Online-Bearbeitung von LaTeX-Formeln, Echtzeit-Rendering und Vorschau direkt im Browser.',
      },
      {
        title: 'Registrierungsfreie externe Zusammenarbeit',
        desc: 'Teilen Sie Upload- und Schreibrechte für bestimmte Verzeichnisse problemlos mit externen Personen. Externe Mitarbeiter können Dateien ablegen oder ändern, ohne ein Konto zu registrieren.',
      },
      {
        title: 'Professionelle Vorschau in allen Formaten',
        desc: 'Unterstützt die direkte Vorschau von professionellen Designdateien wie PSD und AI sowie 3D-Modellformaten wie OBJ, STL, GLTF/GLB direkt neben Standardmedien.',
      },
    ],
    officePreviewLabels: ['Docs', 'Tabellen', 'Slides'],
  },
  level4: {
    title: 'Datenschutz und Speicher-Schutz',
    description: 'Unterstützt verschlüsselten Speicher und obfuskierten Speicher. So lassen sich automatische Scans erschweren und direkte Risiken bei physischem Speicherverlust senken.',
    cards: [
      {
        title: 'AES-256 auf Verzeichnisebene',
        desc: 'Militärische Verschlüsselung nur für spezifische, sensible Verzeichnisse.',
      },
      {
        title: 'Schnelle Obfuskierung',
        desc: 'Leichte Verschleierung für normale Ordner, um automatisierte Scans zu verhindern.',
      },
      {
        title: 'WAL-Datenintegrität',
        desc: 'Write-Ahead Logging schützt Ihre Dateisystemstruktur bei plötzlichen Abstürzen.',
      },
    ],
  },
  level5: {
    title: 'Ökosystem und Erweiterungen',
    description: 'Von Medienwiedergabe und Netzwerkbetrieb bis zu persönlicher Zusammenarbeit, Abonnements und Offline-Downloads wächst FileUni weiter zu einem vollständigeren privaten Digital-Hub.',
    moreComing: 'Mehr folgt in Kürze',
    cards: [
      {
        title: 'Hardware-Transkodierung',
        desc: 'GPU-beschleunigtes HLS-Transkodieren für flüssiges 4K-Streaming unterwegs.',
        isBeta: true,
      },
      {
        title: 'Dynamisches DDNS',
        desc: 'Integrierte dynamische DNS-Auflösung hält Ihr Heimnetz, Edge-Gerät oder Self-Hosting-Knoten auch bei wechselnder öffentlicher IP erreichbar.',
        isBeta: true,
      },
      {
        title: 'SSL-Zertifikatsverwaltung',
        desc: 'Automatische Ausstellung und Erneuerung von HTTPS-Zertifikaten via ACME hilft, externen Zugriff mit weniger manueller Pflege verschlüsselt zu halten.',
        isBeta: true,
      },
      {
        title: 'Reverse-Proxy-Dienst',
        desc: 'Integriertes Reverse-Proxy-Management, um alle Webdienste elegant weiterzuleiten.',
        isBeta: true,
      },
      {
        title: 'Mehrprotokoll-Zugriff',
        desc: 'Derselbe Dateiraum kann über WebUI, WebDAV, S3, SFTP und FTP erreicht werden, sodass verschiedene Werkzeuge und Arbeitsabläufe ohne Neuaufbau um einen einzigen Client herum weiterarbeiten können.',
      },
      {
        title: 'Anbindung mehrerer Speicher-Backends',
        desc: 'Auf Basis von OpenDAL und Remote-Mounts kann FileUni lokales Storage, WebDAV, S3-kompatible Clouds, Google Drive, Dropbox, OneDrive und weitere Backends anbinden.',
      },
      {
        title: 'Android / iPhone / iPad Pakete',
        desc: 'Android-APKs und iPhone/iPad-IPAs erleichtern grafische Deployments auf älteren Geräten; das aktuelle iOS-Paket muss vor der Installation noch selbst signiert werden.',
        isBeta: true,
      },
      {
        title: 'E-Mail Senden/Empfangen',
        desc: 'Einheitliches E-Mail-Management zur lokalen Bündelung Ihrer Postfächer.',
        isBeta: true,
      },
      {
        title: 'Persönliches IM-Zentrum',
        desc: 'Leichter Instant-Messaging-Server für private Nachrichten im Familienkreis.',
        isBeta: true,
      },
      {
        title: 'Private Seitennavigation',
        desc: 'Geplante private Startseite, die häufig genutzte Familien- oder Team-Dienste an einem internen Einstiegspunkt bündelt.',
        isPlanned: true,
      },
      {
        title: 'Automatisierte Voll-System-Backups',
        desc: 'Integrierte Backup-Engine, die Kerndatenbanken, Einstellungen und Metadaten verlustfrei in Archive exportiert, um Systemwiederherstellung und -migration zu sichern.',
      },
      {
        title: 'Bloom-Filter Pre-Warming',
        desc: 'Bewältigt Hochverfügbarkeitsprüfungen durch speicherbasierte Bloom-Filter, die automatisch im Hintergrund neu aufgebaut werden, um die Datenbank-I/O-Last erheblich zu senken.',
      },
      {
        title: 'Intelligenter Hintergrund-Scheduler',
        desc: 'Eine unabhängige asynchrone Aufgabenarchitektur kümmert sich geräuschlos um Quota-Kalibrierung, Wiederherstellung unterbrochener Aufgaben, Papierkorb-Bereinigung und S3-Multipart-Garbage-Collection.',
      },
      {
        title: 'Mandantenfähiges RBAC & Quotas',
        desc: 'Feingranulare rollenbasierte Zugriffskontrolle (RBAC), die über bloße Modulschalter hinausgeht und unabhängige Speicherquotas sowie Sicherheitsrichtlinien an Benutzergruppen zuweist.',
      },
      {
        title: 'Privates Notizsystem',
        desc: 'Geplantes privates Notizsystem für das kontinuierliche Festhalten, Ordnen und Bewahren von persönlichem oder Team-Wissen.',
        isPlanned: true,
      },
      {
        title: 'Private m3u8-Abonnements',
        desc: 'Geplante private m3u8-Abonnementfunktion zur einfacheren Verwaltung und Verteilung persönlicher Medienabonnements.',
        isPlanned: true,
      },
      {
        title: 'Universelle Offline-Downloads',
        desc: 'Geplanter Offline-Download-Engine mit Unterstützung für BT, Magnet-Links und gängige Protokolle, damit Ihr privater Hub rund um die Uhr Ressourcen beziehen kann.',
        isPlanned: true,
      },
    ],
  },
} satisfies FeaturesPageCopy;

const fr = {
  metaTitle: 'Fonctionnalités',
  metaDescription: 'Découvrez les capacités de FileUni : compatibilité Nextcloud, chiffrement, édition en ligne et plus.',
  hero: {
    badge: 'Capacités de base et Écosystème',
    titleLead: 'Plus qu un simple stockage.',
    titleAccent: 'Un hub numérique.',
    description: 'FileUni s articule autour d un déploiement ultra-léger. Sur cette base solide, il s intègre parfaitement à l écosystème Nextcloud et offre collaboration en ligne, protection des données et outils réseau.',
  },
  trust: {
    sloganTitle: 'L édition gratuite inclut déjà l ensemble complet des capacités de niveau Pro pour les usages non commerciaux.',
    sloganDesc:
      'L édition gratuite de FileUni n est pas une version de base artificiellement limitée. Elle ouvre l ensemble complet des capacités de niveau Pro, et la licence commerciale ne devient pertinente que lorsqu il faut de l exploitation payante, de la personnalisation de marque ou des services avancés à l échelle d une organisation.',
    title: 'Confidentialité irréprochable, code source du cœur ouvert à la révision',
    description: 'Pour offrir à vos données la protection la plus solide, nous publions sur GitHub le code source de modules centraux comme VFS (système de fichiers virtuel) afin de permettre les audits de sécurité par la communauté. Nous maintenons un modèle économique durable sans rien retenir en matière de sécurité ni de transparence.',
    githubText: 'Examiner le code du cœur sur GitHub',
  },
  level1: {
    title: '',
    description: '',
    cards: [
      {
        title: 'Exploiter le matériel inutilisé',
        desc: 'Le cœur peut démarrer avec environ 15MB de RAM disponible, et les appareils de la classe 64MB offrent généralement une expérience de base fluide.',
      },
      {
        title: 'Libérer la haute performance',
        desc: 'En migrant vers des serveurs multicœurs, le système consomme les ressources pour un débit fulgurant.',
      },
      {
        title: 'Montage Cloud & Synchronisation Bidirectionnelle',
        desc: 'Monte de manière transparente des clouds publics externes comme répertoires personnels, alimenté par un moteur de synchronisation bidirectionnelle planifiée intégré.',
      },
      {
        title: 'Socle full-stack en Rust',
        desc: 'Des services internes jusqu à l adaptation des protocoles, la pile repose sur Rust pour mieux équilibrer performance, sobriété de ressources et maintenance dans le temps.',
      },
    ],
  },
  level2: {
    badge: 'Fonctionnalité Importante',
    title: 'Compatibilité avec l écosystème Nextcloud',
    description: 'La compatibilité Nextcloud ne sert pas seulement à conserver des habitudes. Elle permet aussi de réutiliser l écosystème Nextcloud, y compris son WebDAV étendu et les applications tierces qui en dépendent.',
    cta: 'Voir la liste de compatibilité',
  },
  level3: {
    title: 'Édition et collaboration',
    description: '',
    cards: [
      {
        title: 'Markdown Visuel',
        desc: 'Éditeur Markdown visuel en ligne avec rendu des cartes mentales, organigrammes et LaTeX. Compatible aussi avec Nextcloud Notes et orienté vers un niveau de rendu proche des logiciels de notes avancés.',
        emphasisTerms: ['cartes mentales', 'organigrammes'],
      },
      {
        title: 'Intégration WOPI Office',
        desc: 'Connectez Office Online, Collabora Online ou OnlyOffice lorsque vous voulez retrouver une collaboration documentaire familière dans le navigateur.',
      },
      {
        title: 'Édition et rendu LaTeX en ligne',
        desc: 'Pensé pour l’écriture académique et technique, avec édition des formules LaTeX, rendu en temps réel et aperçu directement dans le navigateur.',
      },
      {
        title: 'Collaboration externe sans inscription',
        desc: 'Partagez facilement les autorisations de téléversement et d écriture pour des répertoires spécifiques avec du personnel externe. Les collaborateurs externes peuvent déposer ou modifier des fichiers sans créer de compte.',
      },
      {
        title: 'Aperçu professionnel tous formats',
        desc: 'Prend en charge l aperçu direct des fichiers de conception professionnels tels que PSD et AI, ainsi que les formats de modèles 3D comme OBJ, STL, GLTF/GLB, aux côtés des documents multimédias standards.',
      },
    ],
    officePreviewLabels: ['Docs', 'Tableaux', 'Slides'],
  },
  level4: {
    title: 'Protection des Données',
    description: 'Prend en charge le stockage chiffré et le stockage obfusqué, afin de limiter les scans automatiques et l exposition directe en cas de fuite du support physique.',
    cards: [
      {
        title: 'AES-256 par Dossier',
        desc: 'Activez le chiffrement fort uniquement pour les dossiers très sensibles.',
      },
      {
        title: 'Obfuscation Rapide',
        desc: 'Masquez les fichiers standards des scanners automatiques avec un impact minimal.',
      },
      {
        title: 'Intégrité WAL',
        desc: 'Mécanismes Write-Ahead Logging pour protéger vos fichiers en cas de panne de courant.',
      },
    ],
  },
  level5: {
    title: 'Écosystème et extensions',
    description: 'De la lecture multimédia et des opérations réseau à la collaboration personnelle, aux abonnements et au téléchargement hors ligne, FileUni évolue vers un hub numérique privé plus complet.',
    moreComing: 'D autres arrivent bientôt',
    cards: [
      {
        title: 'Transcodage Matériel',
        desc: 'Transcodage HLS accéléré par GPU pour un streaming 4K fluide.',
        isBeta: true,
      },
      {
        title: 'DDNS dynamique',
        desc: 'La résolution DNS dynamique intégrée permet à votre réseau domestique, appareil edge ou nœud auto-hébergé de rester accessible même lorsque l IP publique change.',
        isBeta: true,
      },
      {
        title: 'Gestion des certificats SSL',
        desc: 'L émission et le renouvellement automatiques des certificats HTTPS via ACME aident à maintenir un accès externe chiffré avec moins d opérations manuelles.',
        isBeta: true,
      },
      {
        title: 'Proxy Inverse',
        desc: 'Gestionnaire de proxy inverse intégré pour router vos services web élégamment.',
        isBeta: true,
      },
      {
        title: 'Accès multi-protocole',
        desc: 'Le même espace de fichiers peut être exposé via WebUI, WebDAV, S3, SFTP et FTP, afin que différents outils et flux de travail s’y connectent sans tout reconstruire autour d’un seul client.',
      },
      {
        title: 'Intégration multi-backend de stockage',
        desc: 'Basé sur OpenDAL et sur les capacités de montage distant, FileUni peut relier stockage local, WebDAV, clouds compatibles S3, Google Drive, Dropbox, OneDrive et d’autres backends.',
      },
      {
        title: 'Paquets Android / iPhone / iPad',
        desc: 'Les APK Android et IPA iPhone/iPad facilitent un déploiement graphique sur des appareils plus anciens ; le paquet iOS actuel doit encore être signé manuellement avant installation.',
        isBeta: true,
      },
      {
        title: 'Envoi/Réception d e-mails',
        desc: 'Module de gestion pour unifier vos boîtes de réception localement.',
        isBeta: true,
      },
      {
        title: 'Centre de Messagerie IM',
        desc: 'Serveur de messagerie instantanée pour des canaux de communication 100% privés.',
        isBeta: true,
      },
      {
        title: 'Navigation privée de sites',
        desc: 'Page d accueil privée planifiée pour regrouper les accès de services fréquemment utilisés par une famille ou une équipe.',
        isPlanned: true,
      },
      {
        title: 'Sauvegarde Complète Automatisée du Système',
        desc: 'Moteur de sauvegarde intégré qui exporte sans perte les bases de données, paramètres et métadonnées dans des archives légères, garantissant restauration et migration fiables.',
      },
      {
        title: 'Préchauffage de Filtres de Bloom',
        desc: 'Gère les vérifications à forte concurrence avec des filtres de Bloom en mémoire reconstruits automatiquement en arrière-plan, réduisant drastiquement la charge I/O de la base de données.',
      },
      {
        title: 'Planificateur Intelligent en Arrière-Plan',
        desc: 'Une architecture de tâches asynchrone indépendante gère silencieusement le calibrage des quotas, la récupération des tâches interrompues, le nettoyage de la corbeille et des morceaux S3 orphelins.',
      },
      {
        title: 'RBAC Multi-Locataires et Quotas',
        desc: 'Contrôle d Accès Basé sur les Rôles (RBAC) fin, assignant des quotas de stockage et des politiques de sécurité indépendants aux différents groupes d utilisateurs.',
      },
      {
        title: 'Système privé de notes',
        desc: 'Système privé de notes planifié pour enregistrer, organiser et faire mûrir en continu les connaissances personnelles ou d équipe.',
        isPlanned: true,
      },
      {
        title: 'Abonnement privé m3u8',
        desc: 'Fonction planifiée d abonnement privé m3u8 pour gérer et diffuser plus facilement des contenus personnels de souscription multimédia.',
        isPlanned: true,
      },
      {
        title: 'Téléchargement hors ligne universel',
        desc: 'Moteur planifié de téléchargement hors ligne prenant en charge BT, liens magnet et protocoles courants afin que votre hub privé récupère des ressources en continu.',
        isPlanned: true,
      },
    ],
  },
} satisfies FeaturesPageCopy;

const ru = {
  metaTitle: 'Возможности',
  metaDescription: 'Изучите возможности FileUni: совместимость с Nextcloud, шифрование, онлайн-коллаборация и другие функции.',
  hero: {
    badge: 'Ядро и Экосистема',
    titleLead: 'Больше, чем просто хранилище.',
    titleAccent: 'Цифровой центр.',
    description: 'FileUni построен вокруг концепции экстремально легкого развертывания. Поверх надежного ядра добавлена совместимость с Nextcloud, онлайн-редактирование, защита данных и богатые сетевые инструменты.',
  },
  trust: {
    sloganTitle: 'Бесплатная редакция уже включает полный набор возможностей уровня Pro для некоммерческого использования.',
    sloganDesc:
      'Бесплатная редакция FileUni — это не искусственно урезанная базовая версия. Она открывает полный набор возможностей уровня Pro, а коммерческая лицензия становится актуальной только тогда, когда нужны платная эксплуатация, брендирование или организационные сервисы с дополнительной ценностью.',
    title: 'Безупречная приватность, исходный код ядра открыт для проверки',
    description: 'Чтобы обеспечить вашим данным максимально надёжную защиту, мы публикуем на GitHub исходный код ключевых модулей, таких как VFS (виртуальная файловая система), для аудита безопасности сообществом. Мы придерживаемся устойчивой бизнес-модели, ничего не скрывая в вопросах безопасности и прозрачности.',
    githubText: 'Проверить код ядра на GitHub',
  },
  level1: {
    title: '',
    description: '',
    cards: [
      {
        title: 'Вторая жизнь старого железа',
        desc: 'Базовое ядро может запуститься при наличии около 15MB свободной памяти, а устройства класса 64MB обычно дают достаточно плавный базовый опыт.',
      },
      {
        title: 'Мощь топовых серверов',
        desc: 'При миграции на многоядерные CPU система поглощает ресурсы для максимальной скорости.',
      },
      {
        title: 'Монтирование Облака и Двусторонняя Синхронизация',
        desc: 'Прозрачное монтирование внешних публичных облаков как личных каталогов с помощью встроенного движка планируемой двусторонней синхронизации.',
      },
      {
        title: 'Rust как full-stack основа',
        desc: 'От внутренних сервисов до протокольной адаптации стек построен вокруг Rust, что дает более уверенный баланс между производительностью, контролем ресурсов и долгой поддержкой.',
      },
    ],
  },
  level2: {
    badge: 'Важная функция',
    title: 'Совместимость с экосистемой Nextcloud',
    description: 'Совместимость с Nextcloud важна не только для привычных приложений. Она также позволяет использовать расширенный WebDAV Nextcloud и сторонние приложения, которые опираются на этот протокол.',
    cta: 'Смотреть чеклист совместимости',
  },
  level3: {
    title: 'Редактирование и совместная работа',
    description: '',
    cards: [
      {
        title: 'Визуальный Markdown',
        desc: 'Визуальный онлайн Markdown-редактор с рендерингом mind map, flowchart и LaTeX. Он также совместим с клиентами Nextcloud Notes и развивается в сторону уровня профессиональных заметочников.',
        emphasisTerms: ['mind map', 'flowchart'],
      },
      {
        title: 'Интеграция WOPI Office',
        desc: 'Подключайте Office Online, Collabora Online или OnlyOffice, когда нужна привычная работа с документами прямо в браузере.',
      },
      {
        title: 'Онлайн-редактирование и рендеринг LaTeX',
        desc: 'Подходит для академического и технического письма: редактирование формул LaTeX, рендеринг в реальном времени и предпросмотр прямо в браузере.',
      },
      {
        title: 'Внешняя совместная работа без регистрации',
        desc: 'Легко делитесь правами на загрузку и запись для определенных каталогов с внешним персоналом. Внешние сотрудники могут размещать или изменять файлы без регистрации аккаунта.',
      },
      {
        title: 'Профессиональный предварительный просмотр всех форматов',
        desc: 'Поддерживает прямой предварительный просмотр профессиональных файлов дизайна, таких как PSD и AI, а также форматов 3D-моделей, таких как OBJ, STL, GLTF/GLB, наряду со стандартными медиа- и документами.',
      },
    ],
    officePreviewLabels: ['Док', 'Табл', 'Слайды'],
  },
  level4: {
    title: 'Защита данных и хранения',
    description: 'Поддерживает как шифрованное хранение, так и обфусцированное хранение, чтобы уменьшать автоматическое сканирование и снижать прямые риски при утечке физического носителя.',
    cards: [
      {
        title: 'AES-256 для каталогов',
        desc: 'Военное шифрование только для конкретных, особо чувствительных папок.',
      },
      {
        title: 'Быстрая обфускация',
        desc: 'Скрытие обычных файлов от сканеров с минимальной нагрузкой на систему.',
      },
      {
        title: 'Целостность WAL',
        desc: 'Механизм Write-Ahead Logging сохраняет ваши данные при внезапных отключениях.',
      },
    ],
  },
  level5: {
    title: 'Экосистема и расширения',
    description: 'От воспроизведения медиа и сетевых задач до личной совместной работы, подписок и офлайн-загрузки FileUni продолжает расти в сторону более полного частного цифрового центра.',
    moreComing: 'Скоро будет больше',
    cards: [
      {
        title: 'Аппаратное транскодирование',
        desc: 'GPU-ускоренное HLS-транскодирование для плавного стриминга 4K.',
        isBeta: true,
      },
      {
        title: 'Динамический DDNS',
        desc: 'Встроенное динамическое DNS-обновление помогает сохранить доступность домашней сети, edge-устройства или self-hosted узла даже при смене внешнего IP.',
        isBeta: true,
      },
      {
        title: 'Управление SSL-сертификатами',
        desc: 'Автоматическая выдача и продление HTTPS-сертификатов через ACME помогают поддерживать внешний доступ зашифрованным с меньшим объёмом ручной работы.',
        isBeta: true,
      },
      {
        title: 'Обратный прокси',
        desc: 'Встроенное управление обратными прокси для удобной маршрутизации сервисов.',
        isBeta: true,
      },
      {
        title: 'Многопротокольный доступ',
        desc: 'К одному и тому же файловому пространству можно подключаться через WebUI, WebDAV, S3, SFTP и FTP, чтобы разные инструменты и сценарии работы не приходилось перестраивать вокруг одного клиента.',
      },
      {
        title: 'Подключение разных хранилищ',
        desc: 'На базе OpenDAL и механизма удалённых монтирований FileUni умеет подключать локальное хранилище, WebDAV, S3-совместимые облака, Google Drive, Dropbox, OneDrive и другие backend-системы.',
      },
      {
        title: 'Пакеты Android / iPhone / iPad',
        desc: 'Пакеты Android APK и iPhone/iPad IPA упрощают графическое развёртывание на старых устройствах; текущий iOS-пакет всё ещё требует самостоятельной подписи перед установкой.',
        isBeta: true,
      },
      {
        title: 'Отправка/получение почты',
        desc: 'Единый модуль для сбора и отправки писем с разных ящиков локально.',
        isBeta: true,
      },
      {
        title: 'Личный центр IM',
        desc: 'Легкий сервер мгновенных сообщений для полностью конфиденциального общения.',
        isBeta: true,
      },
      {
        title: 'Приватная навигация по сайтам',
        desc: 'Планируемая приватная стартовая страница, которая сможет собирать часто используемые семейные или командные сервисы в одной внутренней точке входа.',
        isPlanned: true,
      },
      {
        title: 'Автоматическое полное резервное копирование',
        desc: 'Встроенный механизм резервного копирования без потерь экспортирует БД, настройки и метаданные в лёгкие архивы для надёжного восстановления и миграции системы.',
      },
      {
        title: 'Прогрев фильтров Блума',
        desc: 'Справляется с высококонкурентными проверками благодаря фильтрам Блума в оперативной памяти, автоматически перестраивающимся в фоне, резко снижая нагрузку на БД.',
      },
      {
        title: 'Умный фоновый планировщик',
        desc: 'Независимая архитектура асинхронных задач тихо выполняет калибровку квот, восстановление прерванных задач, очистку корзины и удаление зависших S3-частей.',
      },
      {
        title: 'Мультитенантный RBAC и квоты',
        desc: 'Детализированное управление доступом (RBAC), позволяющее не только включать модули, но и назначать независимые дисковые квоты и политики безопасности разным группам.',
      },
      {
        title: 'Приватная система заметок',
        desc: 'Планируемая приватная система заметок для постоянной фиксации, организации и накопления личных или командных знаний.',
        isPlanned: true,
      },
      {
        title: 'Приватная m3u8-подписка',
        desc: 'Планируемая возможность приватной подписки m3u8 для более удобного управления и распространения личного медиаконтента по подписке.',
        isPlanned: true,
      },
      {
        title: 'Универсальная офлайн-загрузка',
        desc: 'Планируемый движок офлайн-загрузки с поддержкой BT, magnet-ссылок и обычных протоколов, чтобы ваш цифровой центр мог получать ресурсы круглосуточно.',
        isPlanned: true,
      },
    ],
  },
} satisfies FeaturesPageCopy;

const ja = {
  metaTitle: '機能',
  metaDescription: 'ハードウェアの壁を越える。Nextcloud互換性、暗号化、オンライン編集などFileUniの全貌を探る。',
  hero: {
    badge: 'コア機能とエコシステム',
    titleLead: '単なるストレージではない、',
    titleAccent: 'デジタルハブ。',
    description: 'FileUniは超軽量かつ高スケーラブルなコアを中心に構築されています。その上に、Nextcloudエコシステムとの連携、オンライン共同作業、データ保護、豊かなネットワークツールを提供します。',
  },
  trust: {
    sloganTitle: '無料版の時点で、非商用向けの完全な Pro 級機能が含まれています。',
    sloganDesc:
      'FileUni の無料版は、人工的に削られたベース版ではありません。完全な Pro 級機能を開放しており、商用ライセンスが必要になるのは、有料運用、ブランドカスタマイズ、組織向け付加価値サービスが必要な場合だけです。',
    title: '妥協のないプライバシー、コアソースは公開レビュー可能',
    description: 'データをできる限り確実に守るため、VFS（仮想ファイルシステム）などの中核モジュールのソースコードを GitHub 上で公開し、コミュニティによるセキュリティ監査を受けられるようにしています。私たちは安全性と透明性で何も隠さず、持続可能なビジネスモデルを維持します。',
    githubText: 'GitHub でコアソースを確認',
  },
  level1: {
    title: '',
    description: '',
    cards: [
      {
        title: '休眠リソースを搾り取る',
        desc: 'コアは利用可能メモリが約15MBあれば起動でき、64MB級の端末では基本利用が比較的スムーズです。',
      },
      {
        title: 'ハイエンドで真価を発揮',
        desc: 'マルチコア環境に移行すれば、全リソースを消費して爆発的なスループットを出します。',
      },
      {
        title: 'クラウドマウントと双方向同期',
        desc: '外部のパブリッククラウドを個人ディレクトリとしてシームレスにマウントし、組み込みのスケジュールされた双方向同期エンジンによって駆動します。',
      },
      {
        title: 'Rust フルスタック基盤',
        desc: '内部サービスからプロトコル適応まで Rust を軸にしているため、性能、リソース制御、並行処理、長期保守のバランスに優れています。',
      },
    ],
  },
  level2: {
    badge: '重要機能',
    title: 'Nextcloud エコシステム互換',
    description: 'Nextcloud 互換は、使い慣れたアプリを続けられるだけではありません。拡張された WebDAV と、それに依存する周辺アプリまで含めて Nextcloud エコシステムを再利用できることに価値があります。',
    cta: '互換性リストを確認',
  },
  level3: {
    title: '編集とコラボレーション',
    description: '',
    cards: [
      {
        title: 'ビジュアルMarkdown',
        desc: 'マインドマップ、フローチャート、LaTeX のレンダリングに対応したビジュアルなオンライン Markdown 編集環境です。Nextcloud Notes クライアントにも対応し、専用ノートソフトに近い編集体験を目指しています。',
        emphasisTerms: ['マインドマップ', 'フローチャート'],
      },
      {
        title: 'WOPI Office連携',
        desc: 'Office Online、Collabora Online、OnlyOffice と接続し、ブラウザ内でなじみのある文書共同編集を行えます。',
      },
      {
        title: 'LaTeX のオンライン編集とレンダリング',
        desc: '学術・技術文書向けに、LaTeX 数式のオンライン編集、リアルタイムレンダリング、ブラウザ内プレビューを同じ流れで行えます。',
      },
      {
        title: '登録不要の外部コラボレーション',
        desc: '特定のディレクトリのアップロードおよび書き込み権限を外部ユーザーと簡単に共有できます。外部コラボレーターはアカウント登録なしでファイルのドロップや変更を行えるため、チーム間のファイル交換がスムーズになります。',
      },
      {
        title: '全フォーマットプロフェッショナルプレビュー',
        desc: '標準メディアやドキュメントに加えて、PSDやAIなどのプロフェッショナルなデザインファイル、OBJ、STL、GLTF/GLBなどの3Dモデルフォーマットの直接プレビューをネイティブにサポートします。',
      },
    ],
    officePreviewLabels: ['文書', '表', 'スライド'],
  },
  level4: {
    title: 'データ保護と保存の安全性',
    description: '暗号化ストレージと難読化ストレージの両方に対応し、自動スキャンの回避や物理ストレージ流出時の直接露出リスク低減に役立ちます。',
    cards: [
      {
        title: 'ディレクトリ単位のAES-256',
        desc: '機密文書を含む特定のディレクトリにのみ、軍用レベルの暗号化を適用。',
      },
      {
        title: '高速な難読化',
        desc: '通常のフォルダには負荷の低い難読化をかけ、自動スキャンを防ぎます。',
      },
      {
        title: 'WAL整合性保護',
        desc: '突然の電源断でも、Write-Ahead Loggingでファイルシステム構造を守ります。',
      },
    ],
  },
  level5: {
    title: 'エコシステムと拡張機能',
    description: 'メディア再生やネットワーク運用から、個人の共同作業、サブスクリプション、オフライン取得まで、FileUni はより完全な私有デジタルハブへと広がり続けます。',
    moreComing: '今後もさらに追加予定',
    cards: [
      {
        title: 'ハードウェアトランスコード',
        desc: 'GPU支援のHLSトランスコードで、外出先でも4K動画をスムーズに視聴。',
        isBeta: true,
      },
      {
        title: 'DDNS ダイナミックDNS',
        desc: '動的 DNS 更新を統合し、公開 IP が変わっても家庭ネットワーク、エッジ端末、自前ノードへ到達しやすくします。',
        isBeta: true,
      },
      {
        title: 'SSL 証明書管理',
        desc: 'ACME による HTTPS 証明書の自動発行と更新を統合し、外部アクセスを暗号化したまま保ちやすくします。',
        isBeta: true,
      },
      {
        title: 'リバースプロキシ',
        desc: 'Nginxライクなリバースプロキシを内蔵。1つのポートで全Webサービスをルーティング。',
        isBeta: true,
      },
      {
        title: 'マルチプロトコルアクセス',
        desc: '同じファイル空間に対して WebUI、WebDAV、S3、SFTP、FTP の複数方式でアクセスできるため、単一クライアント前提でワークフローを組み直す必要がありません。',
      },
      {
        title: '複数ストレージバックエンド接続',
        desc: 'OpenDAL とリモートマウント機能を基盤に、ローカルストレージ、WebDAV、S3 互換クラウド、Google Drive、Dropbox、OneDrive など複数のバックエンドへ接続できます。',
      },
      {
        title: 'Android / iPhone / iPad パッケージ',
        desc: 'Android APK と iPhone/iPad IPA を提供し、古い端末でも GUI で導入しやすくしています。なお、現在の iOS パッケージはインストール前に自己署名が必要です。',
        isBeta: true,
      },
      {
        title: 'メール送受信',
        desc: '複数のメールボックスをローカルに集約して送受信を管理するモジュール。',
        isBeta: true,
      },
      {
        title: '個人向けIMセンター',
        desc: '家族やチームのための、完全プライベートな軽量インスタントメッセージサーバー。',
        isBeta: true,
      },
      {
        title: '私有サイトナビゲーション',
        desc: '家族やチームでよく使うサービス入口を一つの内部スタートページに集約する、計画中の私有ナビゲーション機能です。',
        isPlanned: true,
      },
      {
        title: '自動システムフルバックアップ',
        desc: 'コアデータベース、設定、メタデータを軽量なアーカイブへ無劣化でエクスポートし、システムの確実な復元や移行を支援する内蔵バックアップエンジンです。',
      },
      {
        title: 'ブルームフィルターの事前ウォームアップ',
        desc: 'バックグラウンドで自動再構築されるインメモリのブルームフィルターを利用し、高並行な照会処理におけるデータベースの I/O 負荷を劇的に低減します。',
      },
      {
        title: 'インテリジェントなバックグラウンドスケジューラー',
        desc: '独立した非同期タスクアーキテクチャが、クォータの再計算、中断タスクの復旧、ゴミ箱のクリーンアップ、S3 マルチパートのガベージコレクションなどを無音で処理します。',
      },
      {
        title: 'マルチテナント RBAC とクォータ',
        desc: '単なるモジュールのオンオフにとどまらず、ユーザーグループごとに独立したストレージクォータとセキュリティポリシーを割り当てる、きめ細かいロールベースアクセス制御（RBAC）です。',
      },
      {
        title: '私有ノートシステム',
        desc: '個人またはチームの知識を継続的に記録・整理・蓄積するための、計画中の私有ノートシステムです。',
        isPlanned: true,
      },
      {
        title: '私有 m3u8 サブスクリプション',
        desc: '個人のメディア購読コンテンツをより扱いやすく管理・配信するための、計画中の私有 m3u8 サブスクリプション機能です。',
        isPlanned: true,
      },
      {
        title: '万能オフラインダウンロード',
        desc: 'BT、マグネットリンク、一般的なプロトコルに対応し、私有ハブが常時リソースを取得できるようにする計画中のオフラインダウンロードエンジンです。',
        isPlanned: true,
      },
    ],
  },
} satisfies FeaturesPageCopy;

export const featuresPageCopy = {
  en,
  'zh-CN': zhCn,
  'zh-Hant': toTraditionalChineseDeep(zhCn),
  es,
  de,
  fr,
  ru,
  ja,
} satisfies Record<Lang, FeaturesPageCopy>;
