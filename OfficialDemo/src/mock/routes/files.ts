import type { DemoSession, DemoTaskRecord } from '../session';
import { DEMO_ADMIN_USER_ID } from '../adminData';
import { buildDocumentDemoUrl } from './integrationDemo';
import { buildFileInfo, demoFiles } from '../fixtures';
import { demoUnsupportedWriteResponse, fail, noModificationResponse, ok } from '../response';
import { getFavoriteColor, getShareById, getTrashFileEntry, hasActiveShare, listFavorites, listMyShares, listTrashEntries, recordShareDownload, recordShareView, resolveShareTargetPath, verifySharePassword } from '../shareData';

const tokenStore = new Map<string, string>();

type FileListItem = {
  name: string;
  path: string;
  is_dir: boolean;
  size: number;
  modified: string;
};

type ListControls = {
  page: number;
  pageSize: number;
  sortBy: string;
  order: 'asc' | 'desc';
};

type DecoratedFileInfo = NonNullable<ReturnType<typeof decorateFileInfo>>;
type SessionFileEntry = DemoSession['sessionFiles'][number];

const demoArchiveEntries = [
  { path: 'docs/', is_dir: true, size: 0, modified: '2026-04-01T00:00:00.000Z' },
  { path: 'docs/readme.txt', is_dir: false, size: 182, modified: '2026-04-01T00:00:00.000Z' },
  { path: 'docs/release-notes.md', is_dir: false, size: 248, modified: '2026-04-02T00:00:00.000Z' },
  { path: 'media/', is_dir: true, size: 0, modified: '2026-04-03T00:00:00.000Z' },
  { path: 'media/sample-song.txt', is_dir: false, size: 96, modified: '2026-04-03T00:00:00.000Z' },
];

const demoMountPolicy = {
  current_mounts: 0,
  max_mounts: 8,
  default_quota_bytes: 0,
  available_backends: [
    { name: 'local-fs', driver: 'fs', enable_recycle_bin: true },
    { name: 'showcase-webdav', driver: 'webdav', enable_recycle_bin: true },
  ],
  user_local_mount_bases: ['{RUNTIMEDIR}/user-mounts'],
};

const inferInlineMode = (url: URL) => {
  return url.searchParams.get('inline') === 'true';
};

const getQueryValue = (url: URL, key: string) => {
  return url.searchParams.get(key)
    ?? url.searchParams.get(`base.${key}`)
    ?? url.searchParams.get(`base[${key}]`);
};

const parsePositiveInt = (value: string | null, fallback: number, min: number, max: number) => {
  const parsed = Number(value ?? '');
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(max, Math.max(min, Math.trunc(parsed)));
};

const parseListControls = (url: URL): ListControls => ({
  page: parsePositiveInt(getQueryValue(url, 'page'), 1, 1, 10_000),
  pageSize: parsePositiveInt(getQueryValue(url, 'page_size'), 20, 1, 1000),
  sortBy: getQueryValue(url, 'sort_by') ?? 'name',
  order: (getQueryValue(url, 'order') ?? 'asc').toLowerCase() === 'desc' ? 'desc' : 'asc',
});

const normalizePath = (value: string) => {
  if (!value || value === '/') return '/';
  return value.endsWith('/') ? value.slice(0, -1) : value;
};

const isWithinRoot = (path: string, rootPath: string) => {
  const normalizedRoot = normalizePath(rootPath);
  return normalizedRoot === '/'
    || path === normalizedRoot
    || path.startsWith(`${normalizedRoot}/`);
};

const compareName = (left: string, right: string) => {
  return left.localeCompare(right, undefined, { numeric: true, sensitivity: 'base' });
};

const sortItems = <T extends FileListItem>(items: T[], controls: ListControls) => {
  const direction = controls.order === 'desc' ? -1 : 1;
  return [...items].sort((left, right) => {
    if (controls.sortBy !== 'size' && left.is_dir !== right.is_dir) {
      return left.is_dir ? -1 : 1;
    }

    let value = 0;
    if (controls.sortBy === 'modified') {
      value = left.modified.localeCompare(right.modified);
    } else if (controls.sortBy === 'size') {
      value = left.size - right.size;
    } else {
      value = compareName(left.name, right.name);
    }

    if (value !== 0) {
      return value * direction;
    }
    return compareName(left.path, right.path) * direction;
  });
};

const paginateItems = <T>(items: T[], controls: ListControls) => {
  const total = items.length;
  const totalPages = Math.max(1, Math.ceil(total / controls.pageSize));
  const page = Math.min(controls.page, totalPages);
  const start = (page - 1) * controls.pageSize;
  return {
    items: items.slice(start, start + controls.pageSize),
    pagination: {
      page,
      page_size: controls.pageSize,
      total,
      total_pages: totalPages,
      has_next: page < totalPages,
      has_prev: page > 1,
    },
  };
};

const isDecoratedFileInfo = (value: ReturnType<typeof decorateFileInfo>): value is DecoratedFileInfo => {
  return value !== null;
};

const getFilePathFromToken = (token: string | null) => {
  if (!token) return null;
  return tokenStore.get(token) ?? null;
};

const getEntryInlineText = (session: DemoSession, path: string, inlineText: string | undefined) => {
  return session.draftFiles[path] ?? inlineText;
};

const demoWriteUnsupported = (detail = 'OfficialDemo is read-only. This action is intentionally disabled so the demo does not imply real data changes.') => {
  return demoUnsupportedWriteResponse(detail);
};

const buildMountedVirtualFiles = (session: DemoSession): SessionFileEntry[] => {
  return session.mounts.flatMap((mount) => {
    const base = mount.mount_dir;
    const stamp = mount.last_sync_at ?? new Date().toISOString();
    if (mount.driver === 's3') {
      return [
        { path: base, isDir: true, size: 0, modified: stamp, favoriteColor: 0 },
        { path: `${base}/2026`, isDir: true, size: 0, modified: stamp, favoriteColor: 0 },
        { path: `${base}/2026/demo-archive-manifest.json`, isDir: false, size: 184, modified: stamp, favoriteColor: 0, mimeType: 'application/json; charset=utf-8', inlineText: '{\n  "bucket": "officialdemo-archive",\n  "objects": 128,\n  "mode": "read-only demo"\n}\n', previewImageAssetPath: '/demo-assets/previews/config-card.svg' },
        { path: `${base}/2026/demo-bundle-copy.zip`, isDir: false, size: 13264, modified: stamp, favoriteColor: 0, mimeType: 'application/zip', assetPath: '/demo-assets/archives/demo-bundle.zip', previewImageAssetPath: '/demo-assets/previews/pdf-card.svg' },
      ];
    }
    return [
      { path: base, isDir: true, size: 0, modified: stamp, favoriteColor: 0 },
      { path: `${base}/Design`, isDir: true, size: 0, modified: stamp, favoriteColor: 0 },
      { path: `${base}/Design/brand-guide.pdf`, isDir: false, size: 13264, modified: stamp, favoriteColor: 0, mimeType: 'application/pdf', assetPath: '/demo-assets/docs/dummy.pdf', previewImageAssetPath: '/demo-assets/previews/pdf-card.svg' },
      { path: `${base}/Design/launch-checklist.md`, isDir: false, size: 196, modified: stamp, favoriteColor: 0, mimeType: 'text/markdown; charset=utf-8', inlineText: '# Launch Checklist\n\n- Review assets\n- Verify shares\n- Confirm demo banner\n', previewImageAssetPath: '/demo-assets/previews/markdown-card.svg' },
      { path: `${base}/meeting-notes.txt`, isDir: false, size: 118, modified: stamp, favoriteColor: 0, mimeType: 'text/plain; charset=utf-8', inlineText: 'Mounted remote note\n\nThis entry is generated by OfficialDemo to demonstrate mounted directory browsing.\n', previewImageAssetPath: '/demo-assets/previews/config-card.svg' },
    ];
  });
};

const readDemoFiles = (session: DemoSession) => {
  const hidden = new Set(session.hiddenPaths);
  return [...demoFiles, ...session.sessionFiles, ...buildMountedVirtualFiles(session)].filter((entry) => !hidden.has(entry.path));
};

const getSessionFile = (session: DemoSession, path: string) => {
  return readDemoFiles(session).find((entry) => entry.path === path) ?? null;
};

const listSessionFiles = (session: DemoSession, path: string) => {
  const normalized = path === '' ? '/' : path;
  const prefix = normalized === '/' ? '/' : `${normalized}/`;
  return readDemoFiles(session).filter((entry) => {
    if (entry.path === normalized) return false;
    if (!entry.path.startsWith(prefix)) return false;
    const rest = entry.path.slice(prefix.length);
    return rest.length > 0 && !rest.includes('/');
  });
};

const getFilePresentation = (session: DemoSession, path: string) => {
  const entry = getSessionFile(session, path) ?? getTrashFileEntry(path);
  if (!entry) return null;
  const override = session.fileOverrides[path];
  const fileInfo = buildFileInfo(entry);
  const nextPath = override?.path ?? fileInfo.path;
  const nextName = override?.name ?? fileInfo.name;
  const mount = session.mounts.find((item) => item.mount_dir === path);
  return {
    ...fileInfo,
    name: nextName,
    path: nextPath,
    favorite_color: getFavoriteColor(path),
    has_active_share: hasActiveShare(path),
    ...(mount ? {
      mount_id: mount.id,
      mount_name: mount.name,
      mount_driver: mount.backend_name ?? mount.kind,
      mount_dir: mount.mount_dir,
      is_mount_root: true,
      delete_behavior: 'remote_direct' as const,
      mount_sync_status: mount.last_sync_status,
      mount_last_sync_at: mount.last_sync_at,
      mount_next_sync_at: null,
      mount_last_error: mount.last_error,
    } : {}),
  };
};

const getMountListResponse = (session: DemoSession) => ({
  mounts: session.mounts,
  policy: { ...demoMountPolicy, current_mounts: session.mounts.length },
});

const getTaskSnapshot = (session: DemoSession, taskId: string) => {
  const task = session.tasks[taskId];
  if (!task) return null;

  const createdAt = Date.parse(task.created_at);
  const elapsed = Number.isFinite(createdAt) ? Date.now() - createdAt : 0;
  if (task.status === 'pending' && elapsed >= 1200) {
    task.status = 'running';
    task.progress = 35;
    task.message = 'Running in OfficialDemo';
    task.updated_at = new Date().toISOString();
  }
  if ((task.status === 'pending' || task.status === 'running') && elapsed >= 3200) {
    const total = Math.max(task.statistics.total, 1);
    task.status = 'success';
    task.progress = 100;
    task.message = 'Completed in OfficialDemo';
    task.statistics = {
      ...task.statistics,
      processed: total,
      succeeded: total - task.statistics.failed - task.statistics.skipped,
    };
    task.updated_at = new Date().toISOString();
  }
  return task;
};

const buildTaskStatusResponse = (task: DemoTaskRecord) => ({
  task_id: task.id,
  status: task.status,
  progress: task.progress,
  message: task.message,
  updated_at: task.updated_at,
});

const buildTextResponse = (content: string, contentType: string) => {
  return new Response(content, {
    status: 200,
    headers: {
      'content-type': contentType,
      'cache-control': 'public, max-age=60',
    },
  });
};

const decorateFileInfo = (session: DemoSession, path: string) => getFilePresentation(session, path);

const resolveFileEntry = (session: DemoSession, path: string) => getSessionFile(session, path) ?? getTrashFileEntry(path);

export const handleFileRequest = async (
  pathname: string,
  request: Request,
  env: { ASSETS: Fetcher },
  session: DemoSession,
): Promise<Response | null> => {
  const url = new URL(request.url);
  const controls = parseListControls(url);

  if (pathname === '/api/v1/file/list') {
    const currentPath = url.searchParams.get('path') ?? '/';
    const items = listSessionFiles(session, currentPath).map((item) => decorateFileInfo(session, item.path)).filter(isDecoratedFileInfo);
    return ok(paginateItems(sortItems(items, controls), controls));
  }

  if (pathname === '/api/v1/file/search') {
    const keyword = url.searchParams.get('keyword') ?? '';
    const currentPath = url.searchParams.get('path') ?? '/';
    const keywordLower = keyword.trim().toLowerCase();
    const allMatches = readDemoFiles(session).filter((entry) => {
      if (entry.path === '/') return false;
      if (!isWithinRoot(entry.path, currentPath)) return false;
      const name = entry.path.split('/').filter(Boolean).pop() ?? entry.path;
      return `${entry.path}\n${name}`.toLowerCase().includes(keywordLower);
    });
    const items = allMatches.map((item) => decorateFileInfo(session, item.path)).filter(isDecoratedFileInfo);
    return ok(paginateItems(sortItems(items, controls), controls));
  }

  if (pathname === '/api/v1/file/favorites/list') {
    const color = url.searchParams.get('color');
    const items = listFavorites(color ? Number(color) : null).map(({ entry, color: favoriteColor }) => ({
      ...buildFileInfo(entry),
      favorite_color: favoriteColor,
      has_active_share: hasActiveShare(entry.path),
    }));
    return ok(paginateItems(sortItems(items, controls), controls));
  }

  if (pathname === '/api/v1/file/recycle-bin/list') {
    return ok(paginateItems(sortItems(listTrashEntries(), controls), controls));
  }

  if (pathname === '/api/v1/file/shares/my') {
    const hasPassword = url.searchParams.get('has_password');
    const enableDirect = url.searchParams.get('enable_direct');
    const items = listMyShares(
      hasPassword === null ? null : hasPassword === 'true',
      enableDirect === null ? null : enableDirect === 'true',
    ).map((share) => {
      const entry = resolveFileEntry(session, share.path);
      const base = entry ? buildFileInfo(entry) : {
        id: share.id,
        name: share.path.split('/').pop() ?? share.path,
        path: share.path,
        is_dir: false,
        size: 0,
        modified: share.created_at,
        favorite_color: getFavoriteColor(share.path),
        has_active_share: true,
        has_active_direct: share.enable_direct,
      };
      return {
        ...base,
        id: share.id,
        has_password: Boolean(share.password),
        expire_at: share.expire_at,
        max_downloads: share.max_downloads,
        enable_direct: share.enable_direct,
        can_upload: share.can_upload,
        can_update_no_create: share.can_update_no_create,
        can_delete: share.can_delete,
        view_count: share.view_count,
        download_count: share.download_count,
        has_active_share: true,
        has_active_direct: share.enable_direct,
      };
    });
    return ok(paginateItems(sortItems(items, controls), controls));
  }

  if (pathname === '/api/v1/file/stat') {
    const currentPath = url.searchParams.get('path') ?? '/';
    const entry = resolveFileEntry(session, currentPath);
    if (!entry) return fail(40404, 'Demo file not found.', 'FILE_NOT_FOUND', { status: 404 });
    return ok({
      path: entry.path,
      size: entry.size,
      is_dir: entry.isDir,
      modified: entry.modified,
    });
  }

  if (pathname === '/api/v1/file/storage-stats') {
    return ok({ used: 185 * 1024 * 1024, quota: 5 * 1024 * 1024 * 1024 });
  }

  if (pathname === '/api/v1/file/mounts') {
    if (request.method === 'GET') {
      return ok(getMountListResponse(session));
    }
    if (request.method === 'POST') {
      return demoWriteUnsupported('OfficialDemo does not allow creating mounts. The predefined mounts are provided only for read-only browsing and UI walkthroughs.');
    }
  }

  const mountItemMatch = pathname.match(/^\/api\/v1\/file\/mounts\/([^/]+)$/);
  if (mountItemMatch) {
    const mountId = mountItemMatch[1] ?? '';
    const existing = session.mounts.find((mount) => mount.id === mountId);
    if (!existing) {
      return fail(40404, 'Mount not found.', 'MOUNT_NOT_FOUND', { status: 404 });
    }
    if (request.method === 'PUT') {
      return demoWriteUnsupported('OfficialDemo does not allow editing mounts. Mount settings are fixed so the demo stays deterministic.');
    }
    if (request.method === 'DELETE') {
      return demoWriteUnsupported('OfficialDemo does not allow deleting mounts. Mounted directories are read-only demo fixtures.');
    }
  }

  if (pathname.match(/^\/api\/v1\/file\/mounts\/[^/]+\/sync$/) && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not start real mount synchronization. The mounted directories only demonstrate browsing, metadata, and delete rules.');
  }

  const taskStatusMatch = pathname.match(/^\/api\/v1\/file\/task\/([^/]+)$/);
  if (taskStatusMatch && request.method === 'GET') {
    const task = getTaskSnapshot(session, taskStatusMatch[1] ?? '');
    if (!task) {
      return fail(40404, 'Task not found.', 'TASK_NOT_FOUND', { status: 404 });
    }
    return ok(buildTaskStatusResponse(task));
  }

  const taskStatisticsMatch = pathname.match(/^\/api\/v1\/file\/task\/([^/]+)\/statistics$/);
  if (taskStatisticsMatch && request.method === 'GET') {
    const task = getTaskSnapshot(session, taskStatisticsMatch[1] ?? '');
    if (!task) {
      return fail(40404, 'Task not found.', 'TASK_NOT_FOUND', { status: 404 });
    }
    return ok(task.statistics);
  }

  const taskExportMatch = pathname.match(/^\/api\/v1\/file\/task\/([^/]+)\/export$/);
  if (taskExportMatch && request.method === 'GET') {
    const task = getTaskSnapshot(session, taskExportMatch[1] ?? '');
    if (!task) {
      return fail(40404, 'Task not found.', 'TASK_NOT_FOUND', { status: 404 });
    }
    return new Response(JSON.stringify({
      task_id: task.id,
      type: task.type,
      status: task.status,
      progress: task.progress,
      message: task.message,
      statistics: task.statistics,
      exported_from: 'OfficialDemo',
    }, null, 2), {
      status: 200,
      headers: {
        'content-type': 'application/json; charset=utf-8',
      },
    });
  }

  const taskEventsMatch = pathname.match(/^\/api\/v1\/file\/task\/([^/]+)\/events$/);
  if (taskEventsMatch && request.method === 'GET') {
    const task = getTaskSnapshot(session, taskEventsMatch[1] ?? '');
    if (!task) {
      return fail(40404, 'Task not found.', 'TASK_NOT_FOUND', { status: 404 });
    }
    const snapshot = buildTaskStatusResponse(task);
    const body = `event: snapshot\ndata: ${JSON.stringify(snapshot)}\n\n`;
    return new Response(body, {
      status: 200,
      headers: {
        'content-type': 'text/event-stream; charset=utf-8',
        'cache-control': 'no-cache',
      },
    });
  }

  if (pathname === '/api/v1/file/protected-storage/status') {
    return ok({
      enabled: false,
      protected_root: null,
      protected_mode: null,
      protected_key_slot_id: null,
      protected_enabled_at: null,
      protected_updated_at: null,
      global_mode: 'disabled',
      subdir_trash_disabled: true,
      subdir_thumbnail_disabled: true,
    });
  }

  if (pathname === '/api/v1/file/user-settings' && request.method === 'GET') {
    return ok({
      user_id: session.currentUser?.id ?? DEMO_ADMIN_USER_ID,
      s3_access_key: null,
      s3_secret_key: null,
      sftp_enable_password: false,
      storage_quota: session.userFileSettings.storage_quota,
      storage_type: 'localfs',
      storage_used: session.userFileSettings.storage_used,
      thumbnail_disable_audio: session.userFileSettings.thumbnail_disable_audio,
      thumbnail_disable_image: session.userFileSettings.thumbnail_disable_image,
      thumbnail_disable_markdown: session.userFileSettings.thumbnail_disable_markdown,
      thumbnail_disable_office: session.userFileSettings.thumbnail_disable_office,
      thumbnail_disable_pdf: session.userFileSettings.thumbnail_disable_pdf,
      thumbnail_disable_tex: session.userFileSettings.thumbnail_disable_tex,
      thumbnail_disable_text: session.userFileSettings.thumbnail_disable_text,
      thumbnail_disable_video: session.userFileSettings.thumbnail_disable_video,
    });
  }

  if (pathname === '/api/v1/file/user-settings' && request.method === 'PUT') {
    return demoWriteUnsupported('OfficialDemo does not persist file preference changes.');
  }

  if (pathname === '/api/v1/file/sync-index' && request.method === 'POST') {
    const currentPath = (await request.json().catch(() => ({ path: '/' })) as { path?: string }).path ?? '/';
    const items = listSessionFiles(session, currentPath).map((item) => decorateFileInfo(session, item.path)).filter(isDecoratedFileInfo);
    return ok(items);
  }

  if (pathname === '/api/v1/file/create' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not allow creating files. Use the predefined sample files to explore the interface.');
  }

  if (pathname === '/api/v1/file/create-dir' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not allow creating folders.');
  }

  if (pathname === '/api/v1/file/rename' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not allow renaming files or folders.');
  }

  if (pathname === '/api/v1/file/batch-copy' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not perform real copy operations.');
  }

  if (pathname === '/api/v1/file/copy' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not perform real copy operations.');
  }

  if (pathname === '/api/v1/file/batch-move' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not perform real move operations.');
  }

  if (pathname === '/api/v1/file/move' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not perform real move operations.');
  }

  if (pathname === '/api/v1/file/batch-delete' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not delete files or folders.');
  }

  if (pathname === '/api/v1/file/batch-delete-permanent' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not permanently delete files or folders.');
  }

  if (pathname === '/api/v1/file/delete' && request.method === 'DELETE') {
    return demoWriteUnsupported('OfficialDemo does not delete files or folders.');
  }

  if (pathname === '/api/v1/file/delete-permanent' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not permanently delete files or folders.');
  }

  if (pathname === '/api/v1/file/compress-download' && request.method === 'GET') {
    return new Response('OfficialDemo mock compressed download archive', {
      status: 200,
      headers: {
        'content-type': 'application/zip',
        'content-disposition': 'attachment; filename="officialdemo-bundle.zip"',
      },
    });
  }

  if (pathname === '/api/v1/file/upload-raw' && request.method === 'POST') {
    return fail(
      40307,
      'Uploads are disabled in OfficialDemo. This route is available only to show the upload workflow in the interface.',
      'DEMO_UPLOAD_UNAVAILABLE',
      { status: 403 },
    );
  }

  if (pathname === '/api/v1/file/ssh-key') {
    if (request.method === 'GET') {
      return ok({ public_key: session.sshKey });
    }
    if (request.method === 'POST') {
      return demoWriteUnsupported('OfficialDemo does not store SSH public keys.');
    }
    if (request.method === 'DELETE') {
      return demoWriteUnsupported('OfficialDemo does not modify SSH public keys.');
    }
  }

  if (pathname === '/api/v1/file/content' && request.method === 'PUT') {
    return demoWriteUnsupported('OfficialDemo does not save file edits. Text editing is shown only as a UI preview.');
  }

  if (pathname === '/api/v1/file/archive/list') {
    return ok(demoArchiveEntries);
  }

  if (pathname === '/api/v1/file/archive/extract-file') {
    const filePath = url.searchParams.get('file_path') ?? '';
    const entry = demoArchiveEntries.find((item) => item.path === filePath && !item.is_dir);
    if (!entry) {
      return fail(40404, 'Archive entry not found.', 'ARCHIVE_ENTRY_NOT_FOUND', { status: 404 });
    }
    const fileName = filePath.split('/').pop() ?? 'archive-file';
    return new Response(`OfficialDemo archive preview for ${filePath}\n\nThis file is served from the mock archive route.`, {
      status: 200,
      headers: {
        'content-type': 'text/plain; charset=utf-8',
        'content-disposition': `attachment; filename="${fileName}"`,
      },
    });
  }

  if (pathname === '/api/v1/file/s3-keys' && request.method === 'GET') {
    return ok(session.s3Keys);
  }

  if (pathname === '/api/v1/file/s3-keys/regenerate' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not regenerate S3 credentials.');
  }

  if (pathname === '/api/v1/file/get-file-download-token') {
    const currentPath = url.searchParams.get('path') ?? '';
    const entry = resolveFileEntry(session, currentPath);
    if (!entry || entry.isDir) {
      return fail(40404, 'Demo file not found.', 'FILE_NOT_FOUND', { status: 404 });
    }
    const token = crypto.randomUUID();
    tokenStore.set(token, currentPath);
    return ok({ token });
  }

  if (pathname === '/api/v1/file/web-playback/video') {
    const currentPath = url.searchParams.get('path') ?? '';
    const entry = resolveFileEntry(session, currentPath);
    if (!entry || entry.isDir) {
      return fail(40404, 'Demo file not found.', 'FILE_NOT_FOUND', { status: 404 });
    }
    const token = crypto.randomUUID();
    tokenStore.set(token, currentPath);
    return ok({
      mode: 'direct',
      url: `${url.origin}/api/v1/file/get-content?file_download_token=${encodeURIComponent(token)}&inline=true`,
      content_type: entry.mimeType ?? 'video/mp4',
      retry_after_ms: null,
    });
  }

  if (pathname === '/api/v1/file/get-content') {
    const filePath = getFilePathFromToken(url.searchParams.get('file_download_token'));
    if (!filePath) {
      return fail(40404, 'Download token is invalid.', 'INVALID_DOWNLOAD_TOKEN', { status: 404 });
    }

    const entry = resolveFileEntry(session, filePath);
    if (!entry || entry.isDir) {
      return fail(40404, 'Demo file not found.', 'FILE_NOT_FOUND', { status: 404 });
    }

    if (url.searchParams.get('mode') === 'preview-image') {
      const previewAssetPath = entry.previewImageAssetPath ?? entry.thumbnailAssetPath;
      if (!previewAssetPath) {
        return fail(40404, 'Preview image is unavailable.', 'PREVIEW_IMAGE_NOT_FOUND', { status: 404 });
      }
      const assetRequest = new Request(new URL(previewAssetPath, url.origin).toString(), request);
      return env.ASSETS.fetch(assetRequest);
    }

    const inlineText = getEntryInlineText(session, filePath, entry.inlineText);
    if (inlineText !== undefined) {
      return buildTextResponse(inlineText, entry.mimeType ?? 'text/plain; charset=utf-8');
    }

    if (entry.assetPath) {
      const assetRequest = new Request(new URL(entry.assetPath, url.origin).toString(), request);
      const assetResponse = await env.ASSETS.fetch(assetRequest);
      const headers = new Headers(assetResponse.headers);
      if (entry.mimeType) {
        headers.set('content-type', entry.mimeType);
      }
      if (!inferInlineMode(url)) {
        headers.set('content-disposition', `attachment; filename="${entry.path.split('/').pop() ?? 'demo-file'}"`);
      }
      return new Response(assetResponse.body, {
        status: assetResponse.status,
        statusText: assetResponse.statusText,
        headers,
      });
    }

    return fail(40404, 'Demo file content is unavailable.', 'FILE_NOT_FOUND', { status: 404 });
  }

  if (pathname === '/api/v1/file/thumbnail') {
    const filePath = getFilePathFromToken(url.searchParams.get('file_download_token'));
    if (!filePath) {
      return fail(40404, 'Download token is invalid.', 'INVALID_DOWNLOAD_TOKEN', { status: 404 });
    }
    const entry = resolveFileEntry(session, filePath);
    if (!entry || entry.isDir) {
      return fail(40404, 'Demo file not found.', 'FILE_NOT_FOUND', { status: 404 });
    }
    const thumbnailAssetPath = entry.thumbnailAssetPath ?? entry.previewImageAssetPath;
    if (!thumbnailAssetPath) {
      return fail(40404, 'Thumbnail is unavailable.', 'THUMBNAIL_NOT_FOUND', { status: 404 });
    }
    const assetRequest = new Request(new URL(thumbnailAssetPath, url.origin).toString(), request);
    return env.ASSETS.fetch(assetRequest);
  }

  if (pathname === '/api/v1/file/thumbnail/status' && request.method === 'GET') {
    return ok({
      queue_size: 0,
      processing: false,
      disabled_paths: [],
    });
  }

  if (pathname === '/api/v1/file/thumbnail/clear' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not clear thumbnail caches.');
  }

  if (pathname === '/api/v1/file/thumbnail/disable' && request.method === 'POST') {
    return demoWriteUnsupported('OfficialDemo does not change thumbnail settings.');
  }

  if (pathname === '/api/v1/file/preview/latex') {
    return fail(
      40302,
      'LaTeX rendering is unavailable in the official demo because Cloudflare runtime does not provide local TeX tools.',
      'DEMO_LATEX_UNAVAILABLE',
      { status: 403 },
    );
  }

  if (pathname === '/api/v1/file/integration/apps') {
    return ok([
      {
        id: 'wopi-office',
        name: 'WOPI Office',
        app_type: 'web',
      },
    ]);
  }

  if (pathname === '/api/v1/file/integration/wopi/host') {
    return ok({
      host: new URL('/officialdemo/document-demo?provider=wopi', request.url).toString(),
    });
  }

  if (pathname === '/api/v1/file/integration/wopi/open') {
    const filePath = url.searchParams.get('path') ?? '/Office/demo.docx';
    const mode = url.searchParams.get('mode') ?? 'view';
    return ok({ url: buildDocumentDemoUrl(request, 'wopi', filePath, mode) });
  }

  if (pathname.startsWith('/api/v1/file/')) {
    if (pathname === '/api/v1/file/favorites/set-color') {
      return noModificationResponse('Favorites are fixed demo examples and cannot be changed in the official demo.');
    }
    if (pathname === '/api/v1/file/favorites/clear-all' || pathname === '/api/v1/file/favorites/clear-invalid') {
      return noModificationResponse('Favorite management is read-only in the official demo.');
    }
    if (pathname === '/api/v1/file/recycle-bin/restore' || pathname === '/api/v1/file/recycle-bin/clear') {
      return noModificationResponse('Recycle bin actions are disabled in the official demo.');
    }
    if (pathname === '/api/v1/file/recycle-bin/clear-all' || pathname === '/api/v1/file/recycle-bin/delete-permanent') {
      return noModificationResponse('Recycle bin changes are disabled in the official demo.');
    }
    if (pathname === '/api/v1/file/shares/create' || pathname === '/api/v1/file/shares/clear-all') {
      return noModificationResponse('Share management is read-only in the official demo.');
    }
    if (
      request.method === 'POST'
      && [
        '/api/v1/file/compress',
        '/api/v1/file/batch-compress',
        '/api/v1/file/decompress',
        '/api/v1/file/batch-decompress',
      ].includes(pathname)
    ) {
      const taskKind = pathname.split('/').pop() ?? 'file-op';
      if (pathname === '/api/v1/file/decompress' || pathname === '/api/v1/file/batch-decompress') {
        return demoWriteUnsupported('Archive extraction is not available in OfficialDemo. These sample archives are provided for browsing and interface demonstration only.');
      }
      return demoWriteUnsupported(`OfficialDemo does not execute ${taskKind} operations.`);
    }
    if (pathname.startsWith('/api/v1/file/shares/')) {
      return noModificationResponse('Share updates are disabled in the official demo.');
    }
    if (pathname.startsWith('/api/v1/file/public/share/')) {
      const parts = pathname.split('/');
      const shareId = parts[6] ?? '';
      const share = getShareById(shareId);
      if (!share) {
        return fail(40404, 'Share not found.', 'SHARE_NOT_FOUND', { status: 404 });
      }
      const password = url.searchParams.get('password');
      if (!verifySharePassword(share, password)) {
        return fail(40304, 'PASSWORD_REQUIRED', 'PASSWORD_REQUIRED', { status: 403 });
      }

      if (pathname === `/api/v1/file/public/share/${shareId}`) {
        recordShareView(share.id);
        const entry = resolveFileEntry(session, share.path);
        const name = entry ? buildFileInfo(entry).name : share.path.split('/').pop() ?? share.path;
        return ok({
          id: share.id,
          file_name: name,
          is_dir: entry?.isDir ?? false,
          is_public: share.is_public,
          created_at: share.created_at,
          expire_at: share.expire_at,
          view_count: share.view_count,
          download_count: share.download_count,
        });
      }

      if (pathname === `/api/v1/file/public/share/${shareId}/list`) {
        const subPath = url.searchParams.get('path') ?? '/';
        const shareRoot = share.path.endsWith('/') ? share.path.slice(0, -1) : share.path;
        const targetPath = resolveShareTargetPath(share, subPath);
        if (!targetPath) {
          return fail(40305, 'Shared path is outside the demo share root.', 'SHARE_PATH_NOT_ALLOWED', { status: 403 });
        }
        const items = listSessionFiles(session, targetPath).map((item) => ({
          name: buildFileInfo(item).name,
          path: item.path === shareRoot ? '/' : item.path.slice(shareRoot.length) || '/',
          is_dir: item.isDir,
          size: item.size,
          modified: item.modified,
        }));
        return ok(items);
      }

      if (pathname === `/api/v1/file/public/share/${shareId}/upload-raw`) {
        return noModificationResponse('Uploads are disabled in the official demo.');
      }

      if (pathname === `/api/v1/file/public/share/${shareId}/entry` && request.method === 'DELETE') {
        return noModificationResponse('Public share entries are read-only in the official demo.');
      }

      if (pathname === `/api/v1/file/public/share/${shareId}/content` && request.method === 'PUT') {
        return noModificationResponse('Shared content updates are disabled in the official demo.');
      }

      if (pathname === `/api/v1/file/public/share/${shareId}/content`) {
        const subPath = url.searchParams.get('path') ?? '/';
        const targetPath = resolveShareTargetPath(share, subPath);
        if (!targetPath) {
          return fail(40305, 'Shared path is outside the demo share root.', 'SHARE_PATH_NOT_ALLOWED', { status: 403 });
        }
        const entry = resolveFileEntry(session, targetPath);
        if (!entry || entry.isDir) {
          return fail(40404, 'Shared file not found.', 'FILE_NOT_FOUND', { status: 404 });
        }
        recordShareDownload(share.id);
        const inlineText = getEntryInlineText(session, targetPath, entry.inlineText);
        if (inlineText !== undefined) {
          return buildTextResponse(inlineText, entry.mimeType ?? 'text/plain; charset=utf-8');
        }
        if (entry.assetPath) {
          return env.ASSETS.fetch(new Request(new URL(entry.assetPath, url.origin).toString(), request));
        }
      }
    }
    if (pathname.startsWith('/api/v1/file/public/direct/')) {
      const match = pathname.match(/^\/api\/v1\/file\/public\/direct\/([^/]+)(?:\/(.*))?$/);
      const shareId = match?.[1] ?? '';
      const pathSuffix = match?.[2] ? `/${decodeURIComponent(match[2])}` : '/';
      const share = getShareById(shareId);
      if (!share) {
        return fail(40404, 'Share not found.', 'SHARE_NOT_FOUND', { status: 404 });
      }
      const password = url.searchParams.get('password');
      if (!verifySharePassword(share, password)) {
        return fail(40304, 'PASSWORD_REQUIRED', 'PASSWORD_REQUIRED', { status: 403 });
      }
      const targetPath = resolveShareTargetPath(share, pathSuffix);
      if (!targetPath) {
        return fail(40305, 'Shared path is outside the demo share root.', 'SHARE_PATH_NOT_ALLOWED', { status: 403 });
      }
      const entry = resolveFileEntry(session, targetPath);
      if (!entry || entry.isDir) {
        return fail(40404, 'Shared file not found.', 'FILE_NOT_FOUND', { status: 404 });
      }
      recordShareDownload(share.id);
      const inlineText = getEntryInlineText(session, targetPath, entry.inlineText);
      if (inlineText !== undefined) {
        return buildTextResponse(inlineText, entry.mimeType ?? 'text/plain; charset=utf-8');
      }
      if (entry.assetPath) {
        return env.ASSETS.fetch(new Request(new URL(entry.assetPath, url.origin).toString(), request));
      }
    }
    return noModificationResponse();
  }
  return null;
};
