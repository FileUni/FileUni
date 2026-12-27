import { getDemoFile, listDemoFiles } from './fixtures';
import type { DemoFileEntry } from './fixtures';

export interface DemoFavoriteItem {
  path: string;
  color: number;
}

export interface DemoTrashItem {
  path: string;
  trashed_at: string;
  original_path: string;
}

export interface DemoShareItem {
  id: string;
  path: string;
  password: string | null;
  expire_at: string | null;
  max_downloads: number | null;
  enable_direct: boolean;
  can_upload: boolean;
  can_update_no_create: boolean;
  can_delete: boolean;
  view_count: number;
  download_count: number;
  is_public: boolean;
  created_at: string;
}

const favorites = new Map<string, DemoFavoriteItem>([
  ['/Documents/Getting-Started.md', { path: '/Documents/Getting-Started.md', color: 1 }],
  ['/Documents/formula-demo.md', { path: '/Documents/formula-demo.md', color: 2 }],
  ['/Images/wallpaper-mountain-lake.jpg', { path: '/Images/wallpaper-mountain-lake.jpg', color: 3 }],
  ['/Media/try.mp3', { path: '/Media/try.mp3', color: 4 }],
  ['/Office/demo.docx', { path: '/Office/demo.docx', color: 5 }],
]);

const trashed = new Map<string, DemoTrashItem>([
  ['/Trash/old-plan.txt', {
    path: '/Trash/old-plan.txt',
    trashed_at: '2026-04-05T12:00:00.000Z',
    original_path: '/Documents/old-plan.txt',
  }],
  ['/Trash/release-notes.txt', {
    path: '/Trash/release-notes.txt',
    trashed_at: '2026-04-04T09:30:00.000Z',
    original_path: '/Documents/release-notes.txt',
  }],
  ['/Trash/obsolete-config.txt', {
    path: '/Trash/obsolete-config.txt',
    trashed_at: '2026-04-03T08:10:00.000Z',
    original_path: '/Configs/obsolete-config.txt',
  }],
]);

const trashFileContents: Record<string, string> = {
  '/Trash/old-plan.txt': 'Old project plan kept only for recycle-bin demonstration.\n\n- Phase A\n- Phase B\n- Archived in OfficialDemo\n',
  '/Trash/release-notes.txt': 'Retired release notes used by the OfficialDemo recycle-bin view.\n\nThis item is intentionally read-only and cannot be restored in demo mode.\n',
  '/Trash/obsolete-config.txt': 'Obsolete config sample\npreview_pdf = legacy\npreview_office = old-editor\n',
};

const shares = new Map<string, DemoShareItem>([
  ['share-docs', {
    id: 'share-docs',
    path: '/Documents',
    password: 'demo-share',
    expire_at: '2026-12-31T00:00:00.000Z',
    max_downloads: 50,
    enable_direct: true,
    can_upload: false,
    can_update_no_create: false,
    can_delete: false,
    view_count: 18,
    download_count: 7,
    is_public: true,
    created_at: '2026-04-01T00:00:00.000Z',
  }],
  ['share-notes', {
    id: 'share-notes',
    path: '/Notes',
    password: null,
    expire_at: null,
    max_downloads: null,
    enable_direct: true,
    can_upload: false,
    can_update_no_create: false,
    can_delete: false,
    view_count: 12,
    download_count: 4,
    is_public: true,
    created_at: '2026-04-01T12:00:00.000Z',
  }],
  ['share-media', {
    id: 'share-media',
    path: '/Media/sample-video-4.mp4',
    password: null,
    expire_at: null,
    max_downloads: null,
    enable_direct: true,
    can_upload: false,
    can_update_no_create: false,
    can_delete: false,
    view_count: 25,
    download_count: 11,
    is_public: true,
    created_at: '2026-04-02T00:00:00.000Z',
  }],
]);

const normalizeShareSubPath = (subPath: string) => {
  const raw = subPath.trim();
  const parts = (raw === '' ? '/' : raw)
    .split('/')
    .filter(Boolean);
  const normalized: string[] = [];
  for (const part of parts) {
    if (part === '.') continue;
    if (part === '..') {
      if (normalized.length === 0) return null;
      normalized.pop();
      continue;
    }
    normalized.push(part);
  }
  return normalized.length === 0 ? '/' : `/${normalized.join('/')}`;
};

const isDirectoryShare = (share: DemoShareItem) => getDemoFile(share.path)?.isDir === true;

export const getFavoriteColor = (path: string): number => favorites.get(path)?.color ?? 0;
export const hasActiveShare = (path: string): boolean => [...shares.values()].some((item) => item.path === path);
export const listFavorites = (color: number | null) => {
  return [...favorites.values()]
    .filter((item) => color === null || color === 0 || item.color === color)
    .map((item) => ({ entry: getDemoFile(item.path), color: item.color }))
    .filter((item): item is { entry: NonNullable<ReturnType<typeof getDemoFile>>; color: number } => Boolean(item.entry));
};

export const listTrashEntries = () => {
  const sizes: Record<string, number> = {
    '/Trash/old-plan.txt': 912,
    '/Trash/release-notes.txt': 1458,
    '/Trash/obsolete-config.txt': 684,
  };

  return [...trashed.values()].map((item) => ({
    ...item,
    name: item.path.split('/').pop() ?? item.path,
    is_dir: false,
    size: sizes[item.path] ?? 0,
    modified: item.trashed_at,
    favorite_color: 0,
    has_active_share: false,
  }));
};

export const getTrashFileEntry = (path: string): DemoFileEntry | null => {
  const item = trashed.get(path);
  if (!item) return null;
  const content = trashFileContents[path] ?? '';
  return {
    path,
    isDir: false,
    size: content.length,
    modified: item.trashed_at,
    favoriteColor: 0,
    mimeType: 'text/plain; charset=utf-8',
    inlineText: content,
    thumbnailAssetPath: '/demo-assets/thumbnails/conf-real-thumb.jpg',
    previewImageAssetPath: '/demo-assets/previews/config-card.svg',
  };
};

export const listMyShares = (hasPassword: boolean | null, enableDirect: boolean | null) => {
  return [...shares.values()].filter((item) => {
    if (hasPassword !== null && Boolean(item.password) !== hasPassword) return false;
    if (enableDirect !== null && item.enable_direct !== enableDirect) return false;
    return true;
  });
};

export const getShareById = (id: string) => shares.get(id) ?? null;

export const verifySharePassword = (share: DemoShareItem, password: string | null | undefined) => {
  if (!share.password) return true;
  return password === share.password;
};

export const listShareContents = (share: DemoShareItem, subPath: string) => {
  if (!isDirectoryShare(share)) return [];
  const normalized = normalizeShareSubPath(subPath);
  if (normalized === null) return [];
  const target = share.path.endsWith('/') ? share.path.slice(0, -1) : share.path;
  const resolved = normalized === '/' ? target : `${target}${normalized}`;
  return listDemoFiles(resolved);
};

export const resolveShareTargetPath = (share: DemoShareItem, subPath: string) => {
  if (isDirectoryShare(share)) {
    const normalized = normalizeShareSubPath(subPath);
    if (normalized === null) return null;
    return normalized === '/' ? share.path : `${share.path}${normalized}`;
  }
  return share.path;
};

export const recordShareView = (id: string) => {
  const share = shares.get(id);
  if (!share) return;
  share.view_count += 1;
};

export const recordShareDownload = (id: string) => {
  const share = shares.get(id);
  if (!share) return;
  share.download_count += 1;
};
