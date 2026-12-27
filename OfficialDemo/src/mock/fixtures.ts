export interface DemoFileEntry {
  path: string;
  isDir: boolean;
  size: number;
  modified: string;
  favoriteColor: number;
  mimeType?: string;
  assetPath?: string;
  inlineText?: string;
  thumbnailAssetPath?: string;
  previewImageAssetPath?: string;
}

const now = '2026-04-07T00:00:00.000Z';

export const DEFAULT_CONFIG_TOML = `[server]
main_port = 19000

[database]
db_type = "sqlite"

[database.sqlite_config]
database_dsn = "sqlite://{RUNTIMEDIR}/fileuni-database.db"

[fast_kv_storage_hub]
kv_type = "dashmap"

[user_center]
enable_registration = false
enable_email_auth = false
enable_mobile_auth = false

[vfs_storage_hub.thumbnail]
enabled = false

[zerotier_embedded]
enabled = true
admin_api_enabled = true
auto_join = false
network_id = "0000000000000000"
identity_public = ""
identity_secret = ""

`;

export const configNotes = {
  server: {
    desc_en: 'Main HTTP service configuration.',
    desc_zh: '主 HTTP 服务配置。',
    example: '[server]\nmain_port = 19000',
  },
  database: {
    desc_en: 'Storage backend used by FileUni runtime.',
    desc_zh: 'FileUni 运行时使用的数据库后端。',
    example: '[database]\ndb_type = "sqlite"',
  },
  user_center: {
    desc_en: 'Authentication related feature switches.',
    desc_zh: '认证相关能力开关。',
    example: '[user_center]\nenable_registration = false',
  },
  zerotier_embedded: {
    desc_en: 'Embedded ZeroTier admin and exposure settings used by the runtime.',
    desc_zh: '运行时使用的 ZeroTier 嵌入管理与暴露配置。',
    example: '[zerotier_embedded]\nenabled = true\nnetwork_id = "0000000000000000"',
  },
};

export const defaultUserFileSettings = () => ({
  pool_name: 'default',
  storage_quota: 5 * 1024 * 1024 * 1024,
  storage_used: 185 * 1024 * 1024,
  thumbnail_disable_text: false,
  thumbnail_disable_markdown: false,
  thumbnail_disable_pdf: false,
  thumbnail_disable_image: false,
  thumbnail_disable_video: false,
  thumbnail_disable_audio: false,
  thumbnail_disable_office: false,
  thumbnail_disable_tex: false,
});

const MARKDOWN_CONTENT = `# FileUni Official Demo

This demo reuses the real FileUni frontend and a Cloudflare mock backend.

## What works

- login
- file listing
- previews for text, markdown, image, audio, video, pdf, and office samples
- settings-center mock APIs

## What is blocked

- upload
- rename
- delete
- modify live files

Those actions are disabled on purpose in the official demo.
`;

const MARKDOWN_FLOWCHART = `# Upload Flow Diagram

This markdown demonstrates a Mermaid flowchart block.


\`\`\`mermaid
flowchart TD
    A[User opens File Manager] --> B{Choose action}
    B -->|Upload| C[Show upload dialog]
    B -->|Preview| D[Resolve preview engine]
    B -->|Share| E[Open share drawer]
    C --> F[OfficialDemo returns read-only warning]
    D --> G[Serve bundled preview assets]
    E --> H[Show mock share state]
\`\`\`
`;

const MARKDOWN_MINDMAP = `# Product Mindmap

This file demonstrates a Mermaid mindmap block.

\`\`\`mermaid
mindmap
  root((OfficialDemo))
    Frontend
      Static build
      Same-origin assets
      Existing FileUni UX
    Mock Backend
      Auth
      Admin
      Email
      Chat
      Nextcloud
    Demo Assets
      Audio
      Video
      Office
      Markdown
      Notes
\`\`\`
`;

const MARKDOWN_FORMULA = `# Formula Showcase

This file demonstrates inline math and block formulas.

Inline example: $e^{i\\pi} + 1 = 0$

Block example:

$$
\\int_0^1 x^3 \\, dx = \\frac{1}{4}
$$

Matrix example:

$$
A = \\begin{bmatrix}
1 & 2 & 3 \\\\
0 & 1 & 4 \\\\
0 & 0 & 1
\\end{bmatrix}
$$
`;

const MARKDOWN_TECHNICAL = `# Advanced Markdown Showcase

## Table

| Capability | Mode | Status |
| --- | --- | --- |
| Login | Mock | Ready |
| Nextcloud Notes | Mock | Ready |
| Office Online | Demo page | Ready |

## Checklist

- [x] Admin route
- [x] Plugin route
- [x] Nextcloud route
- [ ] Realtime collaboration protocol

## Blockquote

> OfficialDemo keeps the frontend real and simulates only the backend behaviors needed for guided product demos.

## Code

\`\`\`ts
export const demoMode = {
  readOnlyWrites: true,
  sameOrigin: true,
  cloudflareOnly: true,
};
\`\`\`
`;

const TEX_CONTENT = String.raw`\documentclass{article}
\usepackage{amsmath}
\begin{document}
\section*{Official Demo}
This is a tiny LaTeX sample bundled with the FileUni demo.

\[
E = mc^2
\]
\end{document}
`;

const DICTIONARY_CONTENT = `term,meaning
WebDAV,Remote file access protocol used by many clients
Mock backend,Fake API service that simulates expected responses
Preview,Read-only rendering of a file inside the browser
`;

const VTT_CONTENT = `WEBVTT

00:00:00.000 --> 00:00:02.000
Welcome to the FileUni official demo.

00:00:02.000 --> 00:00:05.000
This clip is bundled directly inside OfficialDemo.
`;

const LRC_CONTENT = `[00:00.00]FileUni demo track
[00:01.00]Short audio sample for preview testing
[00:02.50]Lyrics are bundled locally with the demo
`;

const LRC_CONTENT_SECOND = `[00:00.00]Official demo song two
[00:01.20]This sample is bundled for local preview
[00:03.50]No upload or editing is performed on the server
`;

const LRC_CONTENT_THIRD = `[00:00.00]Official demo song three
[00:02.00]Longer audio sample with local lyrics
[00:05.20]Use fileuni / fileuni888 to sign in
`;

const TRY_LRC_CONTENT = `[00:00.00]Try - demo lyric companion
[00:06.00]You do not have to change yourself to fit the room
[00:12.00]OfficialDemo includes this sidecar file only for preview experience
[00:18.00]Full copyrighted lyrics are not bundled in the repository
`;

const VTT_CONTENT_SECOND = `WEBVTT

00:00:00.000 --> 00:00:03.000
Official demo video number two.

00:00:03.000 --> 00:00:08.000
Bundled directly inside OfficialDemo for local preview.
`;

const VTT_CONTENT_THIRD = `WEBVTT

00:00:00.000 --> 00:00:04.000
Official demo video number three.

00:00:04.000 --> 00:00:10.000
Static assets plus mock backend, no external storage required.
`;

const VTT_CONTENT_FOURTH = `WEBVTT

00:00:00.000 --> 00:00:04.000
Official demo video number four.

00:00:04.000 --> 00:00:08.000
This subtitle track is bundled locally for preview testing.

00:00:08.000 --> 00:00:14.000
No transcoding service is required in demo mode.
`;

const DEMO_INI_CONFIG = `[general]
app_name = OfficialDemo
mode = mock

[auth]
default_user = fileuni
default_password = fileuni888
allow_registration = false

[preview]
pdf = static
office = static
tex = disabled
`;

const DEMO_JSON_CONFIG = `{
  "demo": {
    "name": "OfficialDemo",
    "runtime": "cloudflare-workers",
    "sameOrigin": true,
    "readOnlyWrites": true
  },
  "features": {
    "nextcloud": true,
    "pluginDemo": true,
    "wopiDemoPage": true
  }
}`;

const DEMO_JSONC_CONFIG = `{
  // OfficialDemo local configuration sample
  "assets": {
    "audio": "/demo-assets/audio",
    "video": "/demo-assets/video",
    "notes": "/demo-assets/notes"
  },
  "preview": {
    // Preview engines in demo mode
    "pdf": "static-preview-image",
    "office": "demo-page",
    "tex": "disabled"
  }
}`;

const DEMO_NGINX_CONF = `server {
    listen 8080;
    server_name officialdemo.local;

    location / {
        root /srv/officialdemo;
        try_files $uri $uri/ /index.html;
    }

    location /api/ {
        proxy_pass http://127.0.0.1:8787;
    }
}
`;

const DEMO_APP_CONF = `# OfficialDemo service configuration
listen_address = 127.0.0.1
listen_port = 8787
runtime = cloudflare-workers
feature_nextcloud = true
feature_plugin_demo = true
`;

const markdownLibrary = Array.from({ length: 20 }, (_, index) => {
  const no = index + 1;
  const variants = [
    `# Demo Markdown ${no}\n\n## Overview\n\nThis document demonstrates headings, lists, and code blocks.\n\n- Item A\n- Item B\n- Item C\n\n\`\`\`bash\nbun run build:frontend\n\`\`\`\n`,
    `# Flow Notes ${no}\n\n\`\`\`mermaid\nflowchart LR\n  Client --> Worker\n  Worker --> Assets\n  Worker --> MockAPI\n\`\`\`\n\nThis file focuses on Mermaid flow content.\n`,
    `# Formula Notes ${no}\n\nInline: $a^2 + b^2 = c^2$\n\n$$\n\\sum_{n=1}^{10} n = 55\n$$\n\nThis file focuses on formulas.\n`,
    `# Table Notes ${no}\n\n| Name | Type | Status |\n| --- | --- | --- |\n| OfficialDemo | Worker | Ready |\n| Assets | Static | Ready |\n| Notes | Mock | Ready |\n\n> Blockquote demo for note ${no}.\n`,
  ];
  return {
    path: `/Markdown/demo-markdown-${String(no).padStart(2, '0')}.md`,
    content: variants[index % variants.length] + `\nDocument id: md-${no}.\n`,
  };
});

const noteLibrary = Array.from({ length: 17 }, (_, index) => {
  const no = index + 4;
  return {
    path: `/Notes/demo-note-${String(no).padStart(2, '0')}.md`,
    content: `# Demo Note ${no}\n\nThis note is part of the expanded OfficialDemo Notes set.\n\n- Topic: note-${no}\n- Mode: read-only\n- Source: mock backend\n`,
  };
});

const configLibrary = [
  ['redis.conf', 'bind 127.0.0.1\nport 6379\nsave 900 1\nappendonly yes\n'],
  ['postgresql.conf', 'shared_buffers = 128MB\nmax_connections = 100\nlog_min_duration_statement = 500\n'],
  ['app-settings.yaml', 'server:\n  port: 8787\nfeatures:\n  plugin_demo: true\n  nextcloud: true\n'],
  ['docker-compose.yml', 'services:\n  officialdemo:\n    image: fileuni/officialdemo\n    ports:\n      - "8787:8787"\n'],
  ['traefik.toml', '[entryPoints.web]\n  address = ":80"\n'],
  ['caddyfile', 'demo.fileuni.com {\n  reverse_proxy 127.0.0.1:8787\n}\n'],
  ['site.env', 'DEMO_MODE=true\nDEMO_USER=fileuni\nDEMO_PASSWORD=fileuni888\n'],
  ['tailwind.config.js', 'export default {\n  content: ["./src/**/*.{ts,tsx}"]\n};\n'],
  ['vite.config.ts', 'import { defineConfig } from "vite";\nexport default defineConfig({});\n'],
  ['worker.json', '{\n  "compatibility_date": "2025-04-07",\n  "name": "fileuni-demo"\n}\n'],
  ['preview.conf', 'preview_pdf=static\npreview_office=demo-page\npreview_tex=disabled\n'],
  ['plugin-demo.json', '{\n  "enabled": true,\n  "scope": "official-showcase"\n}\n'],
  ['backup.rules', 'include=/demo-runtime/config.toml\nexclude=/demo-runtime/tmp\n'],
].map(([name, content]) => ({ path: `/Configs/${name}`, content }));

const officeAliases = [
  'demo-handbook.docx', 'partner-guide.docx', 'user-onboarding.docx', 'meeting-minutes.docx', 'incident-report.docx',
  'pricing-sheet.xlsx', 'storage-matrix.xlsx', 'team-roster.xlsx', 'release-calendar.xlsx', 'quarterly-metrics.xlsx',
  'architecture-overview.pdf', 'support-playbook.pdf', 'brand-guide.pdf', 'migration-checklist.pdf', 'compliance-brief.pdf',
].map((name) => ({
  name,
  assetPath: name.endsWith('.docx') ? '/demo-assets/docs/demo.docx' : name.endsWith('.xlsx') ? '/demo-assets/docs/demo.xlsx' : '/demo-assets/docs/dummy.pdf',
  mimeType: name.endsWith('.docx')
    ? 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'
    : name.endsWith('.xlsx')
      ? 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
      : 'application/pdf',
  size: name.endsWith('.docx') ? 5269 : name.endsWith('.xlsx') ? 5733 : 13264,
  thumb: name.endsWith('.docx') ? '/demo-assets/thumbnails/docx-real-thumb.jpg' : name.endsWith('.xlsx') ? '/demo-assets/thumbnails/xlsx-real-thumb.jpg' : '/demo-assets/thumbnails/pdf-real-thumb.jpg',
  preview: name.endsWith('.docx') ? '/demo-assets/previews/docx-card.svg' : name.endsWith('.xlsx') ? '/demo-assets/previews/xlsx-card.svg' : '/demo-assets/previews/pdf-card.svg',
}));

const documentLibrary = Array.from({ length: 8 }, (_, index) => ({
  path: `/Documents/Personal/reference-note-${String(index + 1).padStart(2, '0')}.txt`,
  content: `Reference note ${index + 1}\n\nOfficialDemo personal document sample for richer file listings.\n`,
}));

const imageAliases = [
  'wallpaper-sunrise-bay.jpg', 'wallpaper-harbor-night.jpg', 'wallpaper-alpine-road.jpg', 'wallpaper-canyon-light.jpg',
  'wallpaper-desert-wind.jpg', 'wallpaper-glacier-view.jpg', 'wallpaper-rainforest.jpg', 'wallpaper-city-glow.jpg',
  'wallpaper-seaside-path.jpg', 'wallpaper-night-sky.jpg', 'wallpaper-stone-arch.jpg', 'wallpaper-waterfall.jpg',
  'wallpaper-forest-canopy.jpg', 'wallpaper-river-bend.jpg',
].map((name, index) => {
  const base = [
    { asset: '/demo-assets/images/wallpaper-mountain-lake.jpg', thumb: '/demo-assets/thumbnails/wallpaper-mountain-lake-thumb.jpg', size: 264172 },
    { asset: '/demo-assets/images/wallpaper-forest-river.jpg', thumb: '/demo-assets/thumbnails/wallpaper-forest-river-thumb.jpg', size: 366127 },
    { asset: '/demo-assets/images/wallpaper-peak-clouds.jpg', thumb: '/demo-assets/thumbnails/wallpaper-peak-clouds-thumb.jpg', size: 153007 },
    { asset: '/demo-assets/images/wallpaper-coastline.jpg', thumb: '/demo-assets/thumbnails/wallpaper-coastline-thumb.jpg', size: 93396 },
    { asset: '/demo-assets/images/wallpaper-rocky-shore.jpg', thumb: '/demo-assets/thumbnails/wallpaper-rocky-shore-thumb.jpg', size: 121957 },
    { asset: '/demo-assets/images/wallpaper-lake-reflection.jpg', thumb: '/demo-assets/thumbnails/wallpaper-lake-reflection-thumb.jpg', size: 292425 },
  ][index % 6];
  return { name, ...base };
});

const mediaAliases = [
  { name: 'sample-song-5.mp3', asset: '/demo-assets/audio/sample-15s.mp3', size: 307453, thumb: '/demo-assets/thumbnails/audio-real-thumb.png' },
  { name: 'sample-song-5.lrc', inline: `[00:00.00]Official demo song five\n[00:05.00]Additional playlist filler for media demos\n`, size: 84 },
  { name: 'sample-video-5.mp4', asset: '/demo-assets/video/sample-20s.mp4', size: 11815175, thumb: '/demo-assets/thumbnails/sample-video-4-real-thumb.png' },
  { name: 'sample-video-5.vtt', inline: `WEBVTT\n\n00:00:00.000 --> 00:00:04.000\nOfficial demo video number five.\n`, size: 78 },
];

const extraOfficeAlias = {
  name: 'demo-summary.pdf',
  assetPath: '/demo-assets/docs/dummy.pdf',
  mimeType: 'application/pdf',
  size: 13264,
  thumb: '/demo-assets/thumbnails/pdf-real-thumb.jpg',
  preview: '/demo-assets/previews/pdf-card.svg',
};

export const demoFiles: DemoFileEntry[] = [
  { path: '/', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  {
    path: '/README.md', isDir: false, size: 1536, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', assetPath: '/demo-assets/README.md',
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  { path: '/Documents', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Documents/Personal', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Documents/Projects', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Compressed', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Markdown', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Media', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Images', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Office', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Configs', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  { path: '/Notes', isDir: true, size: 0, modified: now, favoriteColor: 0 },
  {
    path: '/Documents/Getting-Started.md', isDir: false, size: MARKDOWN_CONTENT.length, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', inlineText: MARKDOWN_CONTENT,
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Documents/flowchart-demo.md', isDir: false, size: MARKDOWN_FLOWCHART.length, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', inlineText: MARKDOWN_FLOWCHART,
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Documents/mindmap-demo.md', isDir: false, size: MARKDOWN_MINDMAP.length, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', inlineText: MARKDOWN_MINDMAP,
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Documents/formula-demo.md', isDir: false, size: MARKDOWN_FORMULA.length, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', inlineText: MARKDOWN_FORMULA,
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Documents/technical-showcase.md', isDir: false, size: MARKDOWN_TECHNICAL.length, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', inlineText: MARKDOWN_TECHNICAL,
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Documents/welcome.txt', isDir: false, size: 312, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8',
    inlineText: 'Welcome to OfficialDemo. This account is preloaded with files, media, notes, shares, favorites, and recycle-bin samples for guided product demonstrations.\n',
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  {
    path: '/Documents/Personal/travel-checklist.txt', isDir: false, size: 214, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8',
    inlineText: 'Travel checklist\n- Passport\n- Camera\n- Charging cable\n- Insurance note\n- Offline map package\n',
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  {
    path: '/Documents/Projects/q3-roadmap.md', isDir: false, size: 422, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8',
    inlineText: '# Q3 Roadmap\n\n## Milestones\n\n- Finish OfficialDemo mock backend\n- Polish media previews\n- Extend Nextcloud compatibility walkthrough\n\n## Risks\n\n- Browser-specific media behavior\n- Worker WebSocket differences in local dev\n',
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Documents/Projects/release-notes.md', isDir: false, size: 356, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8',
    inlineText: '# Release Notes\n\n- Added plugin showcase routes\n- Added Nextcloud Notes demo\n- Added Office, PDF, TeX, image, audio, and video preview samples\n',
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  ...documentLibrary.map((item) => ({
    path: item.path,
    isDir: false,
    size: item.content.length,
    modified: now,
    favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8',
    inlineText: item.content,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  })),
  {
    path: '/Documents/demo.tex', isDir: false, size: TEX_CONTENT.length, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8', inlineText: TEX_CONTENT,
    previewImageAssetPath: '/demo-assets/previews/tex-card.svg',
  },
  {
    path: '/Documents/demo-dictionary.csv', isDir: false, size: DICTIONARY_CONTENT.length, modified: now, favoriteColor: 0,
    mimeType: 'text/csv; charset=utf-8', inlineText: DICTIONARY_CONTENT,
    previewImageAssetPath: '/demo-assets/previews/csv-card.svg',
  },
  {
    path: '/Documents/demo.pdf', isDir: false, size: 13264, modified: now, favoriteColor: 0,
    mimeType: 'application/pdf', assetPath: '/demo-assets/docs/dummy.pdf',
    previewImageAssetPath: '/demo-assets/previews/pdf-card.svg',
  },
  {
    path: '/Compressed/demo-bundle.zip', isDir: false, size: 13264, modified: now, favoriteColor: 0,
    mimeType: 'application/zip', assetPath: '/demo-assets/archives/demo-bundle.zip',
    previewImageAssetPath: '/demo-assets/previews/pdf-card.svg',
  },
  {
    path: '/Compressed/demo-backup.tar.gz', isDir: false, size: 13264, modified: now, favoriteColor: 0,
    mimeType: 'application/gzip', assetPath: '/demo-assets/archives/demo-backup.tar.gz',
    previewImageAssetPath: '/demo-assets/previews/pdf-card.svg',
  },
  {
    path: '/Compressed/demo-media-pack.7z', isDir: false, size: 13264, modified: now, favoriteColor: 0,
    mimeType: 'application/x-7z-compressed', assetPath: '/demo-assets/archives/demo-media-pack.7z',
    previewImageAssetPath: '/demo-assets/previews/pdf-card.svg',
  },
  ...markdownLibrary.map((item) => ({
    path: item.path,
    isDir: false,
    size: item.content.length,
    modified: now,
    favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8',
    inlineText: item.content,
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  })),
  {
    path: '/Images/wallpaper-mountain-lake.jpg', isDir: false, size: 264172, modified: now, favoriteColor: 3,
    mimeType: 'image/jpeg', assetPath: '/demo-assets/images/wallpaper-mountain-lake.jpg',
    thumbnailAssetPath: '/demo-assets/thumbnails/wallpaper-mountain-lake-thumb.jpg', previewImageAssetPath: '/demo-assets/images/wallpaper-mountain-lake.jpg',
  },
  {
    path: '/Images/wallpaper-forest-river.jpg', isDir: false, size: 366127, modified: now, favoriteColor: 3,
    mimeType: 'image/jpeg', assetPath: '/demo-assets/images/wallpaper-forest-river.jpg',
    thumbnailAssetPath: '/demo-assets/thumbnails/wallpaper-forest-river-thumb.jpg', previewImageAssetPath: '/demo-assets/images/wallpaper-forest-river.jpg',
  },
  {
    path: '/Images/wallpaper-peak-clouds.jpg', isDir: false, size: 153007, modified: now, favoriteColor: 3,
    mimeType: 'image/jpeg', assetPath: '/demo-assets/images/wallpaper-peak-clouds.jpg',
    thumbnailAssetPath: '/demo-assets/thumbnails/wallpaper-peak-clouds-thumb.jpg', previewImageAssetPath: '/demo-assets/images/wallpaper-peak-clouds.jpg',
  },
  {
    path: '/Images/wallpaper-coastline.jpg', isDir: false, size: 93396, modified: now, favoriteColor: 3,
    mimeType: 'image/jpeg', assetPath: '/demo-assets/images/wallpaper-coastline.jpg',
    thumbnailAssetPath: '/demo-assets/thumbnails/wallpaper-coastline-thumb.jpg', previewImageAssetPath: '/demo-assets/images/wallpaper-coastline.jpg',
  },
  {
    path: '/Images/wallpaper-rocky-shore.jpg', isDir: false, size: 121957, modified: now, favoriteColor: 3,
    mimeType: 'image/jpeg', assetPath: '/demo-assets/images/wallpaper-rocky-shore.jpg',
    thumbnailAssetPath: '/demo-assets/thumbnails/wallpaper-rocky-shore-thumb.jpg', previewImageAssetPath: '/demo-assets/images/wallpaper-rocky-shore.jpg',
  },
  {
    path: '/Images/wallpaper-lake-reflection.jpg', isDir: false, size: 292425, modified: now, favoriteColor: 3,
    mimeType: 'image/jpeg', assetPath: '/demo-assets/images/wallpaper-lake-reflection.jpg',
    thumbnailAssetPath: '/demo-assets/thumbnails/wallpaper-lake-reflection-thumb.jpg', previewImageAssetPath: '/demo-assets/images/wallpaper-lake-reflection.jpg',
  },
  ...imageAliases.map((item) => ({
    path: `/Images/${item.name}`,
    isDir: false,
    size: item.size,
    modified: now,
    favoriteColor: 3,
    mimeType: 'image/jpeg',
    assetPath: item.asset,
    thumbnailAssetPath: item.thumb,
    previewImageAssetPath: item.asset,
  })),
  {
    path: '/Media/sample-song.mp3', isDir: false, size: 52079, modified: now, favoriteColor: 4,
    mimeType: 'audio/mpeg', assetPath: '/demo-assets/audio/sample-3s.mp3',
    thumbnailAssetPath: '/demo-assets/thumbnails/audio-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/audio-card.svg',
  },
  {
    path: '/Media/sample-song-2.mp3', isDir: false, size: 103070, modified: now, favoriteColor: 4,
    mimeType: 'audio/mpeg', assetPath: '/demo-assets/audio/sample-6s.mp3',
    thumbnailAssetPath: '/demo-assets/thumbnails/audio-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/audio-card.svg',
  },
  {
    path: '/Media/sample-song-3.mp3', isDir: false, size: 205470, modified: now, favoriteColor: 4,
    mimeType: 'audio/mpeg', assetPath: '/demo-assets/audio/sample-12s.mp3',
    thumbnailAssetPath: '/demo-assets/thumbnails/audio-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/audio-card.svg',
  },
  {
    path: '/Media/try.mp3', isDir: false, size: 3593859, modified: now, favoriteColor: 4,
    mimeType: 'audio/mpeg', assetPath: '/demo-assets/audio/try.mp3',
    thumbnailAssetPath: '/demo-assets/thumbnails/audio-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/audio-card.svg',
  },
  {
    path: '/Media/sample-song-4.mp3', isDir: false, size: 307453, modified: now, favoriteColor: 4,
    mimeType: 'audio/mpeg', assetPath: '/demo-assets/audio/sample-15s.mp3',
    thumbnailAssetPath: '/demo-assets/thumbnails/audio-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/audio-card.svg',
  },
  { path: '/Media/sample-song.lrc', isDir: false, size: LRC_CONTENT.length, modified: now, favoriteColor: 0, mimeType: 'text/plain; charset=utf-8', inlineText: LRC_CONTENT },
  { path: '/Media/sample-song-2.lrc', isDir: false, size: LRC_CONTENT_SECOND.length, modified: now, favoriteColor: 0, mimeType: 'text/plain; charset=utf-8', inlineText: LRC_CONTENT_SECOND },
  { path: '/Media/sample-song-3.lrc', isDir: false, size: LRC_CONTENT_THIRD.length, modified: now, favoriteColor: 0, mimeType: 'text/plain; charset=utf-8', inlineText: LRC_CONTENT_THIRD },
  { path: '/Media/try.lrc', isDir: false, size: TRY_LRC_CONTENT.length, modified: now, favoriteColor: 0, mimeType: 'text/plain; charset=utf-8', inlineText: TRY_LRC_CONTENT },
  {
    path: '/Media/sample-video.mp4', isDir: false, size: 2848208, modified: now, favoriteColor: 5,
    mimeType: 'video/mp4', assetPath: '/demo-assets/video/sample-5s.mp4',
    thumbnailAssetPath: '/demo-assets/thumbnails/sample-video-1-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/video-card.svg',
  },
  {
    path: '/Media/sample-video-2.mp4', isDir: false, size: 5485935, modified: now, favoriteColor: 5,
    mimeType: 'video/mp4', assetPath: '/demo-assets/video/sample-10s.mp4',
    thumbnailAssetPath: '/demo-assets/thumbnails/sample-video-2-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/video-card.svg',
  },
  {
    path: '/Media/sample-video-3.mp4', isDir: false, size: 11916526, modified: now, favoriteColor: 5,
    mimeType: 'video/mp4', assetPath: '/demo-assets/video/sample-15s.mp4',
    thumbnailAssetPath: '/demo-assets/thumbnails/sample-video-3-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/video-card.svg',
  },
  {
    path: '/Media/sample-video-4.mp4', isDir: false, size: 11815175, modified: now, favoriteColor: 5,
    mimeType: 'video/mp4', assetPath: '/demo-assets/video/sample-20s.mp4',
    thumbnailAssetPath: '/demo-assets/thumbnails/sample-video-4-real-thumb.png', previewImageAssetPath: '/demo-assets/previews/video-card.svg',
  },
  { path: '/Media/sample-video.vtt', isDir: false, size: VTT_CONTENT.length, modified: now, favoriteColor: 0, mimeType: 'text/vtt; charset=utf-8', inlineText: VTT_CONTENT },
  { path: '/Media/sample-video-2.vtt', isDir: false, size: VTT_CONTENT_SECOND.length, modified: now, favoriteColor: 0, mimeType: 'text/vtt; charset=utf-8', inlineText: VTT_CONTENT_SECOND },
  { path: '/Media/sample-video-3.vtt', isDir: false, size: VTT_CONTENT_THIRD.length, modified: now, favoriteColor: 0, mimeType: 'text/vtt; charset=utf-8', inlineText: VTT_CONTENT_THIRD },
  { path: '/Media/sample-video-4.vtt', isDir: false, size: VTT_CONTENT_FOURTH.length, modified: now, favoriteColor: 0, mimeType: 'text/vtt; charset=utf-8', inlineText: VTT_CONTENT_FOURTH },
  ...mediaAliases.map((item) => ({
    path: `/Media/${item.name}`,
    isDir: false,
    size: item.size,
    modified: now,
    favoriteColor: item.name.endsWith('.mp3') ? 4 : item.name.endsWith('.mp4') ? 5 : 0,
    mimeType: item.name.endsWith('.mp3') ? 'audio/mpeg' : item.name.endsWith('.mp4') ? 'video/mp4' : item.name.endsWith('.vtt') ? 'text/vtt; charset=utf-8' : 'text/plain; charset=utf-8',
    assetPath: 'asset' in item ? item.asset : undefined,
    inlineText: 'inline' in item ? item.inline : undefined,
    thumbnailAssetPath: 'thumb' in item ? item.thumb : undefined,
    previewImageAssetPath: item.name.endsWith('.mp3') ? '/demo-assets/previews/audio-card.svg' : item.name.endsWith('.mp4') ? '/demo-assets/previews/video-card.svg' : undefined,
  })),
  {
    path: '/Office/demo.docx', isDir: false, size: 5269, modified: now, favoriteColor: 0,
    mimeType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', assetPath: '/demo-assets/docs/demo.docx',
    previewImageAssetPath: '/demo-assets/previews/docx-card.svg',
  },
  {
    path: '/Office/demo.xlsx', isDir: false, size: 5733, modified: now, favoriteColor: 0,
    mimeType: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', assetPath: '/demo-assets/docs/demo.xlsx',
    previewImageAssetPath: '/demo-assets/previews/xlsx-card.svg',
  },
  {
    path: '/Office/demo-budget.xlsx', isDir: false, size: 5733, modified: now, favoriteColor: 0,
    mimeType: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', assetPath: '/demo-assets/docs/demo.xlsx',
    previewImageAssetPath: '/demo-assets/previews/xlsx-card.svg',
  },
  {
    path: '/Office/demo-proposal.docx', isDir: false, size: 5269, modified: now, favoriteColor: 0,
    mimeType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', assetPath: '/demo-assets/docs/demo.docx',
    previewImageAssetPath: '/demo-assets/previews/docx-card.svg',
  },
  ...officeAliases.map((item) => ({
    path: `/Office/${item.name}`,
    isDir: false,
    size: item.size,
    modified: now,
    favoriteColor: 0,
    mimeType: item.mimeType,
    assetPath: item.assetPath,
    previewImageAssetPath: item.preview,
  })),
  {
    path: `/Office/${extraOfficeAlias.name}`,
    isDir: false,
    size: extraOfficeAlias.size,
    modified: now,
    favoriteColor: 0,
    mimeType: extraOfficeAlias.mimeType,
    assetPath: extraOfficeAlias.assetPath,
    previewImageAssetPath: extraOfficeAlias.preview,
  },
  {
    path: '/Configs/config.toml', isDir: false, size: DEFAULT_CONFIG_TOML.length, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8', inlineText: DEFAULT_CONFIG_TOML,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  {
    path: '/Configs/demo.ini', isDir: false, size: DEMO_INI_CONFIG.length, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8', inlineText: DEMO_INI_CONFIG,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  {
    path: '/Configs/demo.json', isDir: false, size: DEMO_JSON_CONFIG.length, modified: now, favoriteColor: 0,
    mimeType: 'application/json; charset=utf-8', inlineText: DEMO_JSON_CONFIG,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  {
    path: '/Configs/demo.jsonc', isDir: false, size: DEMO_JSONC_CONFIG.length, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8', inlineText: DEMO_JSONC_CONFIG,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  {
    path: '/Configs/nginx.conf', isDir: false, size: DEMO_NGINX_CONF.length, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8', inlineText: DEMO_NGINX_CONF,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  {
    path: '/Configs/app.conf', isDir: false, size: DEMO_APP_CONF.length, modified: now, favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8', inlineText: DEMO_APP_CONF,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  },
  ...configLibrary.map((item) => ({
    path: item.path,
    isDir: false,
    size: item.content.length,
    modified: now,
    favoriteColor: 0,
    mimeType: item.path.endsWith('.json') ? 'application/json; charset=utf-8' : 'text/plain; charset=utf-8',
    inlineText: item.content,
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  })),
  {
    path: '/Notes/welcome-note.md', isDir: false, size: 196, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', assetPath: '/demo-assets/notes/welcome-note.md',
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Notes/release-plan.md', isDir: false, size: 181, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', assetPath: '/demo-assets/notes/release-plan.md',
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  {
    path: '/Notes/team-checklist.md', isDir: false, size: 130, modified: now, favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8', assetPath: '/demo-assets/notes/team-checklist.md',
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  },
  ...noteLibrary.map((item) => ({
    path: item.path,
    isDir: false,
    size: item.content.length,
    modified: now,
    favoriteColor: 0,
    mimeType: 'text/markdown; charset=utf-8',
    inlineText: item.content,
    previewImageAssetPath: '/demo-assets/previews/markdown-card.svg',
  })),
];

const fileMap = new Map(demoFiles.map((entry) => [entry.path, entry]));

export const getDemoFile = (path: string) => {
  return fileMap.get(path);
};

export const listDemoFiles = (path: string) => {
  const normalized = path === '' ? '/' : path;
  const prefix = normalized === '/' ? '/' : `${normalized}/`;
  return demoFiles.filter((entry) => {
    if (entry.path === normalized) return false;
    if (!entry.path.startsWith(prefix)) return false;
    const rest = entry.path.slice(prefix.length);
    return rest.length > 0 && !rest.includes('/');
  });
};

export const buildFileInfo = (entry: DemoFileEntry) => ({
  id: entry.path,
  name: entry.path === '/' ? '/' : entry.path.split('/').filter(Boolean).pop() ?? entry.path,
  path: entry.path,
  is_dir: entry.isDir,
  size: entry.size,
  modified: entry.modified,
  favorite_color: entry.favoriteColor,
  has_active_share: false,
  has_active_direct: false,
});

export const buildCapabilities = () => ({
  enable_api: true,
  enable_archive_browser: false,
  enable_captcha: true,
  enable_codemirror: true,
  enable_email_auth: false,
  enable_ftp: false,
  enable_google_viewer: true,
  enable_latexjs: false,
  enable_latexmk: false,
  enable_markdown_vditor: true,
  enable_media_transcoding: false,
  enable_microsoft_viewer: true,
  enable_mobile_auth: false,
  enable_quota: true,
  enable_registration: false,
  enable_s3: false,
  enable_sftp: false,
  enable_video_transcoding: false,
  enable_webdav: false,
  enable_wopi: true,
  has_7z: false,
  jsdelivr_mirror_base: 'https://cdn.jsdelivr.net',
  latex_preview_mode: 'codemirror',
  media_transcoding_backend: null,
  preview_size_limits: {
    default_mb: 32,
    image_mb: 64,
    markdown_mb: 8,
    text_mb: 8,
    pdf_mb: 32,
    office_mb: 32,
    video_mb: 128,
    audio_mb: 64,
  },
  protected_storage: {
    global_mode: 'disabled',
    subdir_trash_disabled: true,
    subdir_thumbnail_disabled: true,
  },
  registration_methods: {
    email: false,
    phone: false,
    username: true,
  },
  branding: null,
  runtime_arch: 'x86_64',
  runtime_bits: 64,
  runtime_os: 'cloudflare-workers',
  s3_port: null,
  s3_use_https: null,
  thumbnail: {
    enabled: true,
    image: true,
    model3d: false,
    video: true,
    pdf: true,
    office: true,
    text: true,
    tex: true,
  },
});
