import { buildFileInfo, demoFiles, getDemoFile, listDemoFiles } from '../fixtures';
import { getShareById, listMyShares, recordShareDownload, recordShareView, resolveShareTargetPath, verifySharePassword } from '../shareData';

const NEXTCLOUD_USERNAME = 'fileuni';
const NEXTCLOUD_PASSWORD = 'fileuni888';
const NEXTCLOUD_APP_PASSWORD = 'officialdemo-app-password';
const DIRECT_EDITING_ETAG = 'officialdemo-direct-editing-v1';
const NOTES_ROOT = '/Notes';

type OcsFormat = 'json' | 'xml';

type DirectEditingSession = {
  id: number;
  note_id: number;
  title: string;
  content: string;
  path: string;
  note_path: string;
  notes_path: string;
  can_share: boolean;
  upload_enabled: boolean;
};

type NoteEntry = ReturnType<typeof noteEntries>[number];

const loginV2Store = new Map<string, { login_name?: string }>();
const directDownloadTokenStore = new Map<string, string>();
const directEditingSessions = new Map<string, DirectEditingSession>();

const escapeXml = (value: string) => value
  .replaceAll('&', '&amp;')
  .replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;')
  .replaceAll('"', '&quot;')
  .replaceAll("'", '&apos;');

const xml = (body: string, status = 200, extraHeaders: Record<string, string> = {}) => {
  return new Response(body, {
    status,
    headers: {
      'content-type': 'application/xml; charset=utf-8',
      ...extraHeaders,
    },
  });
};

const json = (body: unknown, status = 200, extraHeaders: Record<string, string> = {}) => {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      'content-type': 'application/json; charset=utf-8',
      ...extraHeaders,
    },
  });
};

const nextcloudUnauthorized = () => new Response('Unauthorized', {
  status: 401,
  headers: { 'www-authenticate': 'Basic realm="OfficialDemo Nextcloud"' },
});

const parseBasicAuth = (request: Request) => {
  const auth = request.headers.get('authorization');
  if (!auth?.startsWith('Basic ')) return null;
  try {
    const decoded = atob(auth.slice('Basic '.length));
    const idx = decoded.indexOf(':');
    if (idx === -1) return null;
    return { username: decoded.slice(0, idx), password: decoded.slice(idx + 1) };
  } catch {
    return null;
  }
};

const isNextcloudAuthorized = (request: Request) => {
  const auth = parseBasicAuth(request);
  return auth?.username === NEXTCLOUD_USERNAME
    && (auth.password === NEXTCLOUD_PASSWORD || auth.password === NEXTCLOUD_APP_PASSWORD);
};

const selectOcsFormat = (request: Request) => {
  const url = new URL(request.url);
  if (url.searchParams.get('format')?.toLowerCase() === 'json') {
    return 'json' satisfies OcsFormat;
  }
  const accept = request.headers.get('accept') ?? '';
  return accept.includes('application/json') ? 'json' : 'xml';
};

const fileIdForPath = (path: string) => {
  const bytes = new TextEncoder().encode(path);
  let value = 1000;
  for (const byte of bytes) value = (value * 33 + byte) % 1000000;
  return String(value);
};

const unixSecondsFromIso = (value: string) => {
  const parsed = Date.parse(value);
  return Number.isNaN(parsed) ? 0 : Math.floor(parsed / 1000);
};

const stableHashHex = (value: string) => {
  let hash = 0xcbf29ce484222325n;
  for (const byte of new TextEncoder().encode(value)) {
    hash ^= BigInt(byte);
    hash = (hash * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return hash.toString(16).padStart(16, '0');
};

const etagHeaderContains = (headerValue: string, expected: string) => {
  return headerValue.split(',').map((value) => value.trim()).some((candidate) => {
const normalized = candidate.replace(/^W\//, '').replace(/^"|"$/g, '');
    return normalized === expected || normalized === '*';
  });
};

const ifNoneMatchMatches = (request: Request, etag: string) => {
  const value = request.headers.get('if-none-match');
  return value ? etagHeaderContains(value, etag) : false;
};

const notesHeaders = (extra: Record<string, string> = {}) => ({
  'content-type': 'application/json; charset=utf-8',
  'X-Notes-API-Versions': '1.4',
  ...extra,
});

const notesJsonResponse = (body: unknown, status = 200, extraHeaders: Record<string, string> = {}) => {
  return new Response(JSON.stringify(body), {
    status,
    headers: notesHeaders(extraHeaders),
  });
};

const notesNotModifiedResponse = (etag?: string) => {
  const headers: Record<string, string> = {};
  if (etag) {
    headers.etag = `"${etag}"`;
  }
  return new Response(null, {
    status: 304,
    headers: notesHeaders(headers),
  });
};

const titleFromPath = (path: string) => {
  const fileName = path.split('/').filter(Boolean).pop() ?? path;
  const stem = fileName.replace(/\.[^.]+$/, '');
  return stem
    .split(/[-_]+/)
    .filter(Boolean)
    .map((segment) => segment.charAt(0).toUpperCase() + segment.slice(1))
    .join(' ');
};

const noteOverrides: Record<string, { title?: string; category?: string; favorite?: boolean }> = {
  '/Notes/welcome-note.md': {
    title: 'Welcome to OfficialDemo Notes',
  },
  '/Notes/release-plan.md': {
    title: 'Release Plan',
    category: 'Planning',
    favorite: true,
  },
  '/Notes/team-checklist.md': {
    title: 'Team Checklist',
    category: 'Planning',
  },
};

const noteEntries = () => {
  return demoFiles
    .filter((entry) => !entry.isDir && entry.path.startsWith(`${NOTES_ROOT}/`) && entry.path.endsWith('.md'))
    .map((entry) => {
      const override = noteOverrides[entry.path] ?? {};
      return {
        id: Number(fileIdForPath(entry.path)),
        path: entry.path,
        title: override.title ?? titleFromPath(entry.path),
        category: override.category ?? '',
        etag: `note-etag-${fileIdForPath(entry.path)}`,
        modified: unixSecondsFromIso(entry.modified),
        favorite: override.favorite ?? false,
        readonly: true,
      };
    })
    .sort((left, right) => right.modified - left.modified || left.title.localeCompare(right.title));
};

const parseExcludedFields = (value: string | null) => {
  return new Set(
    (value ?? '')
      .split(',')
      .map((part) => part.trim())
      .filter(Boolean),
  );
};

const buildNoteJson = (note: NoteEntry, excluded: Set<string>) => {
  const body: Record<string, unknown> = { id: note.id };
  if (!excluded.has('etag')) body.etag = note.etag;
  if (!excluded.has('readonly')) body.readonly = note.readonly;
  if (!excluded.has('modified')) body.modified = note.modified;
  if (!excluded.has('title')) body.title = note.title;
  if (!excluded.has('category')) body.category = note.category;
  if (!excluded.has('favorite')) body.favorite = note.favorite;
  if (!excluded.has('content')) body.content = noteContent(note.path);
  return body;
};

const parseChunkCursor = (value: string | null) => {
  if (!value) return null;
  const parts = value.split('-');
  if (parts.length !== 3) return null;
  const [timeStart, noteLastUpdate, noteId] = parts.map((part) => Number(part));
  if (![timeStart, noteLastUpdate, noteId].every(Number.isFinite)) return null;
  if (timeStart <= 0) return null;
  return {
    timeStart: Math.trunc(timeStart),
    noteLastUpdate: Math.trunc(noteLastUpdate),
    noteId: Math.trunc(noteId),
  };
};

const formatChunkCursor = (timeStart: number, noteLastUpdate: number, noteId: number) => {
  return `${timeStart}-${noteLastUpdate}-${noteId}`;
};

const parseIntegerQuery = (value: string | null) => {
  if (value === null) return null;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? Math.trunc(parsed) : null;
};

const renderOcsShareXml = (share: ReturnType<typeof buildOcsSharePayload>) => {
  if (!share) return '';
  return `<element><id>${share.id}</id><item_type>${share.item_type}</item_type><item_source>${share.item_source}</item_source><parent>${share.parent}</parent><share_type>${share.share_type}</share_type><share_with>${escapeXml(share.share_with)}</share_with><file_source>${share.file_source}</file_source><file_target>${escapeXml(share.file_target)}</file_target><path>${escapeXml(share.path)}</path><permissions>${share.permissions}</permissions><stime>${share.stime}</stime><token>${escapeXml(share.token)}</token><url>${escapeXml(share.url)}</url><password>${share.password ? '1' : ''}</password><share_with_displayname>${escapeXml(share.share_with_displayname)}</share_with_displayname><share_with_displayname_unique>${escapeXml(share.share_with_displayname_unique)}</share_with_displayname_unique><note>${escapeXml(share.note)}</note><label>${escapeXml(share.label)}</label><expiration>${escapeXml(share.expiration ?? '')}</expiration><hide_download>${share.hide_download ? 1 : 0}</hide_download><uid_owner>${escapeXml(share.uid_owner)}</uid_owner><uid_file_owner>${escapeXml(share.uid_file_owner)}</uid_file_owner><displayname_file_owner>${escapeXml(share.displayname_file_owner)}</displayname_file_owner><has_preview>${share.has_preview}</has_preview><mimetype>${escapeXml(share.mimetype)}</mimetype><attributes>${escapeXml(share.attributes)}</attributes></element>`;
};

const shareToJson = (share: NonNullable<ReturnType<typeof buildOcsSharePayload>>) => ({
  id: share.id,
  item_type: share.item_type,
  item_source: share.item_source,
  parent: share.parent,
  share_type: share.share_type,
  share_with: share.share_with,
  file_source: share.file_source,
  file_target: share.file_target,
  path: share.path,
  permissions: share.permissions,
  stime: share.stime,
  token: share.token,
  url: share.url,
  password: share.password,
  share_with_displayname: share.share_with_displayname,
  share_with_displayname_unique: share.share_with_displayname_unique,
  note: share.note,
  label: share.label,
  expiration: share.expiration,
  hide_download: share.hide_download,
  mail_send: false,
  uid_owner: share.uid_owner,
  uid_file_owner: share.uid_file_owner,
  displayname_file_owner: share.displayname_file_owner,
  has_preview: share.has_preview,
  mimetype: share.mimetype,
  attributes: share.attributes,
});

const noteContent = (path: string) => {
  const entry = getDemoFile(path);
  if (!entry) return '';
  if (entry.inlineText !== undefined) return entry.inlineText;
  return '';
};

const findDemoEntryByFileId = (fileId: string) => {
  return demoFiles.find((entry) => fileIdForPath(entry.path) === fileId) ?? null;
};

const getPreviewAssetPath = (path: string) => {
  const entry = getDemoFile(path);
  if (!entry || entry.isDir) return null;
  if (entry.previewImageAssetPath) return entry.previewImageAssetPath;
  if (entry.thumbnailAssetPath) return entry.thumbnailAssetPath;
  if (entry.mimeType?.startsWith('image/') && entry.assetPath) return entry.assetPath;
  return null;
};

const buildAssetResponse = async (
  request: Request,
  env: { ASSETS: Fetcher },
  assetPath: string,
  contentType?: string,
  inline = true,
  fileName?: string,
) => {
  const assetRequest = new Request(new URL(assetPath, request.url).toString(), request);
  const assetResponse = await env.ASSETS.fetch(assetRequest);
  const headers = new Headers(assetResponse.headers);
  if (contentType) {
    headers.set('content-type', contentType);
  }
  if (!inline && fileName) {
    headers.set('content-disposition', `attachment; filename="${fileName}"`);
  }
  if (request.method === 'HEAD') {
    return new Response(null, {
      status: assetResponse.status,
      statusText: assetResponse.statusText,
      headers,
    });
  }
  return new Response(assetResponse.body, {
    status: assetResponse.status,
    statusText: assetResponse.statusText,
    headers,
  });
};

const serveDemoEntry = async (
  entryPath: string,
  request: Request,
  env: { ASSETS: Fetcher },
  inline = true,
  overrideAssetPath?: string | null,
) => {
  const entry = getDemoFile(entryPath);
  if (!entry || entry.isDir) return new Response('Not Found', { status: 404 });
  const assetPath = overrideAssetPath ?? entry.assetPath ?? null;
  const fileName = entry.path.split('/').pop() ?? 'demo-file';
  if (entry.inlineText !== undefined && overrideAssetPath === undefined) {
    const headers = new Headers({
      'content-type': entry.mimeType ?? 'text/plain; charset=utf-8',
      'cache-control': 'private, max-age=60',
    });
    return new Response(request.method === 'HEAD' ? null : entry.inlineText, {
      status: 200,
      headers,
    });
  }
  if (assetPath) {
    return buildAssetResponse(request, env, assetPath, entry.mimeType, inline, fileName);
  }
  return new Response('Not Found', { status: 404 });
};

const normalizeDavPath = (path: string) => {
  if (!path || path === '/') return '/';
  return path.length > 1 && path.endsWith('/') ? path.slice(0, -1) : path;
};

const davResponseEntry = (href: string, path: string) => {
  const entry = getDemoFile(path);
  if (!entry) return null;
  const size = entry.isDir ? 0 : entry.size;
  const contentType = entry.isDir ? 'httpd/unix-directory' : (entry.mimeType ?? 'application/octet-stream');
  return `
  <d:response>
    <d:href>${escapeXml(href)}</d:href>
    <d:propstat>
      <d:prop>
        <d:displayname>${escapeXml(buildFileInfo(entry).name)}</d:displayname>
        <d:getcontentlength>${size}</d:getcontentlength>
        <d:getcontenttype>${escapeXml(contentType)}</d:getcontenttype>
        <d:getlastmodified>Tue, 07 Apr 2026 00:00:00 GMT</d:getlastmodified>
        <d:resourcetype>${entry.isDir ? '<d:collection/>' : ''}</d:resourcetype>
        <oc:fileid>${fileIdForPath(path)}</oc:fileid>
      </d:prop>
      <d:status>HTTP/1.1 200 OK</d:status>
    </d:propstat>
  </d:response>`;
};

const buildMultistatus = (responses: Array<string | null>) => {
  return `<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns">
${responses.filter(Boolean).join('\n')}
</d:multistatus>`;
};

const userDavHref = (path: string) => `/remote.php/dav/files/${NEXTCLOUD_USERNAME}${path === '/' ? '/' : path}`;

const handleUserDav = async (
  targetPath: string,
  request: Request,
  env: { ASSETS: Fetcher },
) => {
  const entry = getDemoFile(targetPath);
  if (!entry) return new Response('Not Found', { status: 404 });

  if (request.method === 'OPTIONS') {
    return new Response(null, {
      status: 200,
      headers: {
        allow: 'OPTIONS, PROPFIND, GET, HEAD',
        dav: '1, 3, extended-mkcol',
      },
    });
  }

  if (request.method === 'PROPFIND') {
    const responses = [davResponseEntry(userDavHref(targetPath), targetPath)];
    if (request.headers.get('depth') !== '0') {
      for (const child of listDemoFiles(targetPath)) {
        responses.push(davResponseEntry(userDavHref(child.path), child.path));
      }
    }
    return xml(buildMultistatus(responses), 207);
  }

  if (request.method === 'GET' || request.method === 'HEAD') {
    return serveDemoEntry(targetPath, request, env, true);
  }

  return new Response('Method Not Allowed', { status: 405 });
};

const buildPublicDavHref = (shareId: string, shareRoot: string, entryPath: string) => {
  const relative = entryPath === shareRoot ? '/' : entryPath.slice(shareRoot.length) || '/';
  return `/public.php/dav/files/${shareId}${relative === '/' ? '/' : relative}`;
};

const handlePublicDav = async (
  shareId: string,
  suffix: string,
  request: Request,
  env: { ASSETS: Fetcher },
) => {
  const share = getShareById(shareId);
  if (!share) return new Response('Not Found', { status: 404 });
  const password = new URL(request.url).searchParams.get('password');
  if (!verifySharePassword(share, password)) {
    return new Response('Forbidden', { status: 403 });
  }
  const targetPath = resolveShareTargetPath(share, suffix || '/');
  if (!targetPath) return new Response('Forbidden', { status: 403 });
  const entry = getDemoFile(targetPath);
  if (!entry) return new Response('Not Found', { status: 404 });
  const shareRoot = share.path.endsWith('/') ? share.path.slice(0, -1) : share.path;

  if (request.method === 'OPTIONS') {
    return new Response(null, {
      status: 200,
      headers: {
        allow: 'OPTIONS, PROPFIND, GET, HEAD',
        dav: '1, 3, extended-mkcol',
      },
    });
  }

  if (request.method === 'PROPFIND') {
    recordShareView(share.id);
    const responses = [davResponseEntry(buildPublicDavHref(shareId, shareRoot, targetPath), targetPath)];
    if (request.headers.get('depth') !== '0' && entry.isDir) {
      const relativeRoot = targetPath === shareRoot ? '/' : targetPath.slice(shareRoot.length) || '/';
      for (const child of listDemoFiles(targetPath === shareRoot ? shareRoot : resolveShareTargetPath(share, relativeRoot) ?? targetPath)) {
        responses.push(davResponseEntry(buildPublicDavHref(shareId, shareRoot, child.path), child.path));
      }
    }
    return xml(buildMultistatus(responses), 207);
  }

  if (request.method === 'GET' || request.method === 'HEAD') {
    if (request.method === 'GET') {
      recordShareDownload(share.id);
    }
    return serveDemoEntry(targetPath, request, env, true);
  }

  return new Response('Method Not Allowed', { status: 405 });
};

const extractSearchQuery = (body: string) => {
  const literal = body.match(/<[^>]*literal[^>]*>([^<]+)<\/[^>]*literal>/i)?.[1];
  if (literal) return literal.trim().replaceAll('%', '');
  const like = body.match(/like\s+['"]%?([^%'"]+)%?['"]/i)?.[1];
  if (like) return like.trim();
  const bestEffort = body.match(/>([^<>]{2,80})</)?.[1];
  return bestEffort?.trim() ?? '';
};

const searchDavEntries = (query: string) => {
  const normalized = query.trim().toLowerCase();
  if (!normalized) return [];
  return demoFiles.filter((entry) => {
    if (entry.path === '/') return false;
    const name = buildFileInfo(entry).name.toLowerCase();
    return entry.path.toLowerCase().includes(normalized) || name.includes(normalized);
  });
};

const ocsJsonResponse = (data: unknown, statusCode = 100, message = 'OK') => {
  return json({
    ocs: {
      meta: {
        status: 'ok',
        statuscode: statusCode,
        message,
      },
      data,
    },
  });
};

const ocsSuccessXml = (dataXml: string, statusCode = 100, message = 'OK') => {
  return xml(`<?xml version="1.0" encoding="UTF-8"?><ocs><meta><status>ok</status><statuscode>${statusCode}</statuscode><message>${escapeXml(message)}</message></meta><data>${dataXml}</data></ocs>`);
};

const currentUserOcsData = () => ({
  id: NEXTCLOUD_USERNAME,
  enabled: true,
  'display-name': 'FileUni Demo User',
  email: 'demo@fileuni.local',
  backend: 'fileuni',
  storageLocation: `/remote.php/dav/files/${NEXTCLOUD_USERNAME}/`,
});

const capabilitiesData = (origin: string) => ({
  version: {
    major: 31,
    minor: 0,
    micro: 0,
    string: 'OfficialDemo-0.0.0',
    edition: '',
  },
  capabilities: {
    core: {
      pollinterval: 60,
      'webdav-root': 'remote.php/dav',
      status: {
        installed: true,
        maintenance: false,
        needsDbUpgrade: false,
        version: '0.0.0',
        versionstring: 'OfficialDemo-0.0.0',
        edition: 'demo',
        productname: 'FileUni',
        extendedSupport: false,
      },
    },
    notes: {
      api_version: ['1.4'],
      version: '4.9.0',
      notes_path: 'Notes',
    },
    files_sharing: {
      api_enabled: true,
      default_permissions: 31,
      search_min_length: 1,
      group_sharing: false,
      sharee: {
        query_lookup_default: false,
        always_show_unique: true,
      },
      user: {
        send_mail: false,
      },
      public: {
        enabled: true,
        multiple: true,
        upload: true,
        supports_upload_only: true,
        password: {
          enforced: false,
          askForOptionalPassword: false,
        },
        expire_date: {
          enabled: false,
          enforced: false,
        },
      },
      resharing: true,
      federation: {
        outgoing: false,
        incoming: false,
      },
    },
    files: {
      bigfilechunking: true,
      direct: true,
      undelete: false,
      versioning: false,
      directEditing: {
        url: `${origin}/ocs/v2.php/apps/files/api/v1/directEditing`,
        etag: DIRECT_EDITING_ETAG,
        supportsFileId: false,
      },
    },
  },
});

const directEditingInfoData = () => ({
  editors: {
    text: {
      id: 'text',
      name: 'FileUni Rich Notes',
      mimetypes: ['text/plain', 'text/markdown'],
      optionalMimetypes: ['text/x-markdown'],
      secure: true,
    },
  },
  creators: {
    note: {
      id: 'note',
      editor: 'text',
      name: 'Rich note',
      extension: 'txt',
      mimetype: 'text/plain',
      templates: false,
    },
  },
});

const normalizeDirectEditingPath = (path: string) => {
  const trimmed = path.trim();
  if (!trimmed) return null;
  const normalized = trimmed.replaceAll('\\', '/');
  return normalized.startsWith('/') ? normalized : `/${normalized}`;
};

const resolveDirectEditingEntry = (path: string, fileId?: number | null) => {
  if (fileId !== undefined && fileId !== null) {
    const byId = findDemoEntryByFileId(String(fileId));
    if (byId && !byId.isDir && byId.inlineText !== undefined) {
      return byId;
    }
  }
  const normalizedPath = normalizeDirectEditingPath(path);
  if (!normalizedPath) return null;
  const byPath = getDemoFile(normalizedPath);
  if (!byPath || byPath.isDir || byPath.inlineText === undefined) return null;
  return byPath;
};

const createDirectEditingSession = (path: string, content: string, title?: string) => {
  const normalizedPath = normalizeDirectEditingPath(path) ?? `${NOTES_ROOT}/untitled.md`;
  const token = crypto.randomUUID();
  const nextTitle = title?.trim() || titleFromPath(normalizedPath);
  const state: DirectEditingSession = {
    id: Number(fileIdForPath(normalizedPath)),
    note_id: Number(fileIdForPath(normalizedPath)),
    title: nextTitle,
    content,
    path: normalizedPath,
    note_path: normalizedPath,
    notes_path: 'Notes',
    can_share: true,
    upload_enabled: false,
  };
  directEditingSessions.set(token, state);
  return token;
};

const directEditingSessionUrl = (origin: string, token: string) => `${origin}/index.php/apps/files/directEditing/${token}`;

const createDirectEditingSessionForRequest = (requestBody: Record<string, unknown>, origin: string) => {
  const path = typeof requestBody.path === 'string' ? requestBody.path : '';
  const fileId = typeof requestBody.fileId === 'number' ? requestBody.fileId : null;
  const entry = resolveDirectEditingEntry(path, fileId);
  if (entry) {
    const token = createDirectEditingSession(entry.path, entry.inlineText ?? '', buildFileInfo(entry).name);
    return {
      token,
      url: directEditingSessionUrl(origin, token),
    };
  }
  const normalizedPath = normalizeDirectEditingPath(path);
  if (!normalizedPath) return null;
  const token = createDirectEditingSession(normalizedPath, '', titleFromPath(normalizedPath));
  return {
    token,
    url: directEditingSessionUrl(origin, token),
  };
};

const buildOcsFailure = (request: Request, httpStatus: number, statusCode: number, message: string) => {
  return selectOcsFormat(request) === 'json'
    ? json({ ocs: { meta: { status: 'failure', statuscode: statusCode, message }, data: [] } }, httpStatus)
    : xml(`<?xml version="1.0" encoding="UTF-8"?><ocs><meta><status>failure</status><statuscode>${statusCode}</statuscode><message>${escapeXml(message)}</message></meta><data/></ocs>`, httpStatus);
};

const buildShareOcsFailure = (request: Request, statusCode: number, message: string) => {
  return buildOcsFailure(request, 200, statusCode, message);
};

const buildOcsSharePayload = (shareId: string, origin: string) => {
  const share = getShareById(shareId);
  if (!share) return null;
  const targetPath = resolveShareTargetPath(share, '/');
  const entry = targetPath ? getDemoFile(targetPath) : null;
  const filePath = share.path;
  const fileName = entry ? buildFileInfo(entry).name : filePath.split('/').pop() ?? filePath;
  const fileSource = Number(fileIdForPath(filePath));
  return {
    id: Number(fileIdForPath(`share:${share.id}`)),
    token: share.id,
    item_type: entry?.isDir ? 'folder' : 'file',
    item_source: fileSource,
    parent: fileSource,
    file_source: fileSource,
    file_target: filePath,
    share_type: 3,
    permissions: share.can_upload || share.can_update_no_create || share.can_delete ? 31 : 1,
    stime: unixSecondsFromIso(share.created_at),
    share_with: '',
    share_with_displayname: '',
    share_with_displayname_unique: '',
    uid_owner: NEXTCLOUD_USERNAME,
    uid_file_owner: NEXTCLOUD_USERNAME,
    displayname_file_owner: NEXTCLOUD_USERNAME,
    path: filePath,
    mimetype: entry?.mimeType ?? (entry?.isDir ? 'httpd/unix-directory' : 'application/octet-stream'),
    url: `${origin}/index.php/s/${share.id}`,
    password: share.password ? 'set' : '',
    expiration: share.expire_at,
    attributes: '',
    note: '',
    label: fileName,
    hide_download: false,
    has_preview: entry && !entry.isDir && getPreviewAssetPath(entry.path) ? 1 : 0,
    mail_send: false,
  };
};

const buildLegacyNcRedirect = (origin: string) => `nc://login/server:${encodeURIComponent(origin)}&user=${encodeURIComponent(NEXTCLOUD_USERNAME)}&password=${encodeURIComponent(NEXTCLOUD_APP_PASSWORD)}`;

const nextcloudReadOnlyFailure = (request: Request, message: string) => {
  return selectOcsFormat(request) === 'json'
    ? json({ ocs: { meta: { status: 'failure', statuscode: 403, message }, data: [] } }, 403)
    : xml(`<?xml version="1.0" encoding="UTF-8"?><ocs><meta><status>failure</status><statuscode>403</statuscode><message>${escapeXml(message)}</message></meta><data/></ocs>`, 403);
};

export const handleNextcloudRequest = async (pathname: string, request: Request, env: { ASSETS: Fetcher }): Promise<Response | null> => {
  const url = new URL(request.url);
  const origin = url.origin;

  if (pathname === '/status.php') {
    return json({
      installed: true,
      maintenance: false,
      needsDbUpgrade: false,
      version: '0.0.0',
      versionstring: 'OfficialDemo-0.0.0',
      edition: 'demo',
      productname: 'FileUni',
    });
  }

  if (pathname === '/index.php/204') {
    return new Response(null, { status: 204 });
  }

  if (pathname === '/ocs/v1.php/cloud/capabilities' || pathname === '/ocs/v2.php/cloud/capabilities') {
    const format = selectOcsFormat(request);
    const data = capabilitiesData(origin);
    if (format === 'json') {
      return ocsJsonResponse(data);
    }
    return ocsSuccessXml(`
      <version>
        <major>${data.version.major}</major>
        <minor>${data.version.minor}</minor>
        <micro>${data.version.micro}</micro>
        <string>${escapeXml(data.version.string)}</string>
        <edition></edition>
      </version>
      <capabilities>
        <core>
          <pollinterval>60</pollinterval>
          <webdav-root>remote.php/dav</webdav-root>
          <status>
            <installed>true</installed>
            <maintenance>false</maintenance>
            <needsDbUpgrade>false</needsDbUpgrade>
            <version>0.0.0</version>
            <versionstring>OfficialDemo-0.0.0</versionstring>
            <edition>demo</edition>
            <productname>FileUni</productname>
            <extendedSupport>false</extendedSupport>
          </status>
        </core>
        <notes>
          <api_version><element>1.4</element></api_version>
          <version>4.9.0</version>
          <notes_path>Notes</notes_path>
        </notes>
        <files_sharing>
          <api_enabled>true</api_enabled>
          <default_permissions>31</default_permissions>
          <search_min_length>1</search_min_length>
          <group_sharing>false</group_sharing>
          <public>
            <enabled>true</enabled>
            <multiple>true</multiple>
            <upload>true</upload>
            <supports_upload_only>true</supports_upload_only>
          </public>
          <resharing>true</resharing>
        </files_sharing>
        <files>
          <bigfilechunking>true</bigfilechunking>
          <direct>true</direct>
          <undelete>false</undelete>
          <versioning>false</versioning>
          <directEditing>
            <url>${escapeXml(`${origin}/ocs/v2.php/apps/files/api/v1/directEditing`)}</url>
            <etag>${DIRECT_EDITING_ETAG}</etag>
            <supportsFileId>false</supportsFileId>
          </directEditing>
        </files>
      </capabilities>
    `, 100, 'OK');
  }

  if (
    pathname === '/ocs/v1.php/apps/files_sharing/api/v1/shares'
    || pathname === '/ocs/v2.php/apps/files_sharing/api/v1/shares'
  ) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    if (request.method === 'GET') {
      const pathFilter = url.searchParams.get('path');
      const shares = listMyShares(null, null)
        .filter((share) => !pathFilter || share.path === pathFilter)
        .map((share) => buildOcsSharePayload(share.id, origin))
        .filter((share): share is NonNullable<ReturnType<typeof buildOcsSharePayload>> => Boolean(share));
      return selectOcsFormat(request) === 'json'
        ? ocsJsonResponse(shares.map(shareToJson))
        : ocsSuccessXml(shares.map((share) => renderOcsShareXml(share)).join(''));
    }
    return buildShareOcsFailure(request, 403, 'OfficialDemo share management is read-only');
  }

  if (
    pathname.startsWith('/ocs/v1.php/apps/files_sharing/api/v1/shares/')
    || pathname.startsWith('/ocs/v2.php/apps/files_sharing/api/v1/shares/')
  ) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const shareId = pathname.split('/').at(-1) ?? '';
    const share = buildOcsSharePayload(shareId, origin);
    if (!share) {
      return buildShareOcsFailure(request, 404, 'Share not found');
    }
    if (request.method === 'GET') {
      return selectOcsFormat(request) === 'json'
        ? ocsJsonResponse([shareToJson(share)])
        : ocsSuccessXml(renderOcsShareXml(share));
    }
    return buildShareOcsFailure(request, 403, 'OfficialDemo share updates are read-only');
  }

  if (pathname === '/ocs/v1.php/cloud/user' || pathname === '/ocs/v2.php/cloud/user') {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const data = currentUserOcsData();
    if (selectOcsFormat(request) === 'json') {
      return ocsJsonResponse(data);
    }
    return ocsSuccessXml(`<id>${escapeXml(data.id)}</id><enabled>true</enabled><display-name>${escapeXml(data['display-name'])}</display-name><email>${escapeXml(data.email)}</email><backend>${escapeXml(data.backend)}</backend><storageLocation>${escapeXml(data.storageLocation)}</storageLocation>`);
  }

  if (
    pathname === '/ocs/v1.php/core/getapppassword'
    || pathname === '/ocs/v2.php/core/getapppassword'
  ) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const data = {
      apppassword: NEXTCLOUD_APP_PASSWORD,
      loginName: NEXTCLOUD_USERNAME,
    };
    if (selectOcsFormat(request) === 'json') {
      return ocsJsonResponse(data, 200, 'OK');
    }
    return ocsSuccessXml(`<apppassword>${escapeXml(data.apppassword)}</apppassword><loginName>${escapeXml(data.loginName)}</loginName>`, 200, 'OK');
  }

  if (
    (pathname === '/ocs/v1.php/core/apppassword' || pathname === '/ocs/v2.php/core/apppassword')
    && request.method === 'DELETE'
  ) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    return nextcloudReadOnlyFailure(request, 'OfficialDemo does not revoke Nextcloud app-password compatibility tokens.');
  }

  if (pathname === '/index.php/login/flow' && request.method === 'GET') {
    return Response.redirect(`${origin}/#mod=public&page=nextcloud-login&mode=legacy`, 302);
  }

  if (pathname === '/index.php/login/flow' && request.method === 'POST') {
    const form = await request.formData();
    const user = String(form.get('user') ?? '');
    const password = String(form.get('password') ?? '');
    if (user !== NEXTCLOUD_USERNAME || password !== NEXTCLOUD_PASSWORD) {
      return json({ message: 'Invalid username or password.' }, 401);
    }
    return json({ redirect_url: buildLegacyNcRedirect(origin) });
  }

  if (pathname === '/index.php/login/v2' && request.method === 'POST') {
    const token = crypto.randomUUID();
    loginV2Store.set(token, {});
    return json({
      poll: {
        token,
        endpoint: `${origin}/login/v2/poll`,
      },
      login: `${origin}/index.php/login/v2/flow/${token}`,
    });
  }

  if ((pathname === '/login/v2/poll' || pathname === '/index.php/login/v2/poll') && request.method === 'POST') {
    const form = await request.formData();
    const token = String(form.get('token') ?? '');
    const session = loginV2Store.get(token);
    if (!session?.login_name) {
      return new Response('Not Found', { status: 404 });
    }
    return json({
      server: origin,
      login_name: session.login_name,
      app_password: NEXTCLOUD_APP_PASSWORD,
    });
  }

  if ((pathname.startsWith('/index.php/login/v2/flow/') || pathname.startsWith('/login/v2/flow/')) && request.method === 'GET') {
    const token = pathname.split('/').at(-1) ?? '';
    if (!loginV2Store.has(token)) return new Response('Not Found', { status: 404 });
    return Response.redirect(`${origin}/#mod=public&page=nextcloud-login&mode=v2&token=${encodeURIComponent(token)}`, 302);
  }

  if ((pathname.startsWith('/index.php/login/v2/flow/') || pathname.startsWith('/login/v2/flow/')) && request.method === 'POST') {
    const token = pathname.split('/').at(-1) ?? '';
    if (!loginV2Store.has(token)) return new Response('Not Found', { status: 404 });
    const form = await request.formData();
    const user = String(form.get('user') ?? '');
    const password = String(form.get('password') ?? '');
    if (user !== NEXTCLOUD_USERNAME || password !== NEXTCLOUD_PASSWORD) {
      return json({ message: 'Invalid username or password.' }, 401);
    }
    loginV2Store.set(token, { login_name: user });
    return json({ completed: true });
  }

  if (pathname === '/ocs/v1.php/apps/files/api/v1/directEditing' || pathname === '/ocs/v2.php/apps/files/api/v1/directEditing') {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const data = directEditingInfoData();
    const response = selectOcsFormat(request) === 'json'
      ? ocsJsonResponse(data)
      : ocsSuccessXml(`
        <editors>
          <text>
            <id>text</id>
            <name>FileUni Rich Notes</name>
            <mimetypes><element>text/plain</element><element>text/markdown</element></mimetypes>
            <optionalMimetypes><element>text/x-markdown</element></optionalMimetypes>
            <secure>true</secure>
          </text>
        </editors>
        <creators>
          <note>
            <id>note</id>
            <editor>text</editor>
            <name>Rich note</name>
            <extension>txt</extension>
            <mimetype>text/plain</mimetype>
            <templates>false</templates>
          </note>
        </creators>
      `);
    response.headers.set('etag', DIRECT_EDITING_ETAG);
    return response;
  }

  if ((pathname === '/ocs/v1.php/apps/files/api/v1/directEditing/open' || pathname === '/ocs/v2.php/apps/files/api/v1/directEditing/open') && request.method === 'POST') {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    if ((body.editorId ?? 'text') !== 'text') {
      return selectOcsFormat(request) === 'json'
        ? json({ ocs: { meta: { status: 'failure', statuscode: 400, message: 'Unsupported editorId' }, data: [] } }, 400)
        : ocsSuccessXml('', 400, 'Unsupported editorId');
    }
    const session = createDirectEditingSessionForRequest(body, origin);
    if (!session) {
      return selectOcsFormat(request) === 'json'
        ? json({ ocs: { meta: { status: 'failure', statuscode: 404, message: 'Text file not found' }, data: [] } }, 404)
        : ocsSuccessXml('', 404, 'Text file not found');
    }
    return selectOcsFormat(request) === 'json'
      ? ocsJsonResponse({ url: session.url })
      : ocsSuccessXml(`<url>${escapeXml(session.url)}</url>`);
  }

  if ((pathname === '/ocs/v1.php/apps/files/api/v1/directEditing/create' || pathname === '/ocs/v2.php/apps/files/api/v1/directEditing/create') && request.method === 'POST') {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    return nextcloudReadOnlyFailure(request, 'OfficialDemo does not create files through Nextcloud Direct Editing.');
  }

  if ((pathname.startsWith('/index.php/apps/files/directEditing/') || pathname.startsWith('/apps/files/directEditing/')) && request.method === 'GET') {
    const parts = pathname.split('/');
    const token = parts[parts.indexOf('directEditing') + 1] ?? '';
    const tail = parts.slice(parts.indexOf('directEditing') + 2);
    const session = directEditingSessions.get(token);
    if (!session) return new Response('Not Found', { status: 404 });

    if (tail.length === 0) {
      return Response.redirect(`${origin}/#mod=public&page=nextcloud-direct-editing&token=${encodeURIComponent(token)}`, 302);
    }

    if (tail[0] === 'state') {
      return json(session);
    }

    if (tail[0] === 'asset') {
      const assetPath = url.searchParams.get('path') ?? '';
      const normalized = normalizeDirectEditingPath(assetPath);
      if (!normalized) return new Response(JSON.stringify({ error: 'Asset not found' }), { status: 404, headers: { 'content-type': 'application/json; charset=utf-8' } });
      return serveDemoEntry(normalized, request, env, true);
    }
  }

  if ((pathname.startsWith('/index.php/apps/files/directEditing/') || pathname.startsWith('/apps/files/directEditing/')) && request.method === 'PUT') {
    return new Response(JSON.stringify({ ok: false, error: 'OfficialDemo does not save Direct Editing changes.' }), {
      status: 403,
      headers: { 'content-type': 'application/json; charset=utf-8' },
    });
  }

  if ((pathname.startsWith('/index.php/apps/files/directEditing/') || pathname.startsWith('/apps/files/directEditing/')) && request.method === 'POST') {
    return new Response(JSON.stringify({ ok: false, error: 'OfficialDemo does not upload Direct Editing attachments.' }), {
      status: 403,
      headers: { 'content-type': 'application/json; charset=utf-8' },
    });
  }

  if (
    pathname === '/index.php/apps/notes/api/v1/notes'
    || pathname === '/apps/notes/api/v1/notes'
  ) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    if (request.method !== 'GET') {
      return new Response('OfficialDemo notes are read-only.', { status: 403 });
    }
    const excluded = parseExcludedFields(url.searchParams.get('exclude'));
    const category = url.searchParams.get('category');
    const pruneBefore = parseIntegerQuery(url.searchParams.get('pruneBefore')) ?? 0;
    const chunkSize = Math.max(0, parseIntegerQuery(url.searchParams.get('chunkSize')) ?? 0);
    const cursor = parseChunkCursor(url.searchParams.get('chunkCursor'));
    const requestStartedAt = Math.floor(Date.now() / 1000);
    const timeStart = cursor?.timeStart ?? requestStartedAt;
    const notes = noteEntries()
      .filter((note) => !category || note.category === category)
      .sort((left, right) => left.modified - right.modified || left.id - right.id);

    let pendingNotes = notes.filter((note) => {
      if (pruneBefore > 0 && note.modified < pruneBefore) {
        return false;
      }
      if (!cursor) {
        return true;
      }
      return note.modified > cursor.noteLastUpdate
        || (note.modified === cursor.noteLastUpdate && note.id > cursor.noteId);
    });
    const prunedIds = notes
      .filter((note) => pruneBefore > 0 && note.modified < pruneBefore)
      .map((note) => note.id);

    const emitChunk = chunkSize > 0 && pendingNotes.length > chunkSize;
    const pendingCount = pendingNotes.length - Math.max(chunkSize, 1);
    if (emitChunk) {
      pendingNotes = pendingNotes.slice(0, chunkSize);
    }

    const body = pendingNotes.map((note) => buildNoteJson(note, excluded));
    if (!emitChunk) {
      for (const id of prunedIds) {
        body.push({ id });
      }
    }

    const listEtag = stableHashHex(JSON.stringify(body));
    if (ifNoneMatchMatches(request, listEtag)) {
      return notesNotModifiedResponse(listEtag);
    }

    const headers: Record<string, string> = {
      etag: `"${listEtag}"`,
      'last-modified': new Date(timeStart * 1000).toUTCString(),
    };
    if (emitChunk) {
      const last = pendingNotes.at(-1);
      if (last) {
        headers['X-Notes-Chunk-Cursor'] = formatChunkCursor(timeStart, last.modified, last.id);
        headers['X-Notes-Chunk-Pending'] = String(Math.max(pendingCount, 0));
      }
    }
    return notesJsonResponse(body, 200, headers);
  }

  if (
    (pathname.startsWith('/index.php/apps/notes/api/v1/notes/') || pathname.startsWith('/apps/notes/api/v1/notes/'))
  ) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const id = Number(pathname.split('/').at(-1));
    const note = noteEntries().find((item) => item.id === id);
    if (!note) {
      return notesJsonResponse({ errorType: 'NoteDoesNotExist' }, 404);
    }
    if (request.method === 'GET') {
      if (ifNoneMatchMatches(request, note.etag)) {
        return notesNotModifiedResponse(note.etag);
      }
      const excluded = parseExcludedFields(url.searchParams.get('exclude'));
      return notesJsonResponse(buildNoteJson(note, excluded), 200, {
        etag: `"${note.etag}"`,
      });
    }
    return new Response('OfficialDemo notes are read-only.', { status: 403 });
  }

  if (
    pathname === '/index.php/apps/notes/api/v1/settings'
    || pathname === '/apps/notes/api/v1/settings'
    || pathname === '/index.php/apps/notes/api/v1.4/settings'
    || pathname === '/apps/notes/api/v1.4/settings'
  ) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    if (request.method !== 'GET') {
      return new Response('OfficialDemo notes settings are read-only.', { status: 403 });
    }
    return notesJsonResponse({ notesPath: 'Notes', fileSuffix: '.md' });
  }

  if (pathname === '/index.php/core/preview' || pathname === '/core/preview') {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const fileId = url.searchParams.get('fileId');
    if (!fileId) return new Response(null, { status: 400 });
    const entry = findDemoEntryByFileId(fileId);
    if (!entry || entry.isDir) return new Response(null, { status: 404 });
    const previewAssetPath = getPreviewAssetPath(entry.path);
    if (!previewAssetPath) return new Response(null, { status: 404 });
    const response = await buildAssetResponse(request, env, previewAssetPath, undefined, true);
    response.headers.set('cache-control', 'private, max-age=600');
    return response;
  }

  if (pathname.startsWith('/index.php/s/') || pathname.startsWith('/s/')) {
    const token = pathname.split('/').at(-1) ?? '';
    const share = getShareById(token);
    if (!share) return new Response('Not Found', { status: 404 });
    recordShareView(share.id);
    return Response.redirect(`${origin}/#mod=file-manager&page=share&token=${encodeURIComponent(token)}`, 302);
  }

  if ((pathname === '/ocs/v1.php/apps/dav/api/v1/direct' || pathname === '/ocs/v2.php/apps/dav/api/v1/direct') && request.method === 'POST') {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const form = await request.formData();
    const fileId = String(form.get('fileId') ?? '');
    const entry = findDemoEntryByFileId(fileId);
    if (!entry || entry.isDir) {
      return selectOcsFormat(request) === 'json'
        ? json({ ocs: { meta: { status: 'failure', statuscode: 404, message: 'File not found' }, data: [] } }, 404)
        : ocsSuccessXml('', 404, 'File not found');
    }
    const token = crypto.randomUUID();
    directDownloadTokenStore.set(token, entry.path);
    const directUrl = `${origin}/remote.php/direct/${token}`;
    return selectOcsFormat(request) === 'json'
      ? ocsJsonResponse({ url: directUrl })
      : ocsSuccessXml(`<url>${escapeXml(directUrl)}</url>`);
  }

  if (pathname.startsWith('/remote.php/direct/')) {
    const token = pathname.split('/').at(-1) ?? '';
    const entryPath = directDownloadTokenStore.get(token)
      ?? (() => {
        const share = getShareById(token);
        if (!share) return null;
        const targetPath = resolveShareTargetPath(share, '/');
        if (!targetPath) return null;
        return getDemoFile(targetPath)?.isDir ? null : targetPath;
      })();
    if (!entryPath) return new Response('Not Found', { status: 404 });
    return serveDemoEntry(entryPath, request, env, false);
  }

  if (pathname === '/remote.php/dav' || pathname === '/remote.php/dav/') {
    if (request.method === 'OPTIONS') {
      return new Response(null, {
        status: 200,
        headers: {
          allow: 'OPTIONS, PROPFIND, GET, HEAD, SEARCH',
          dav: '1, 3, extended-mkcol',
        },
      });
    }
    if (request.method === 'SEARCH') {
      if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
      const body = await request.text();
      const query = extractSearchQuery(body);
      const responses = searchDavEntries(query).map((entry) => davResponseEntry(userDavHref(entry.path), entry.path));
      return xml(buildMultistatus(responses), 207);
    }
    return nextcloudUnauthorized();
  }

  if (pathname === `/remote.php/dav/files/${NEXTCLOUD_USERNAME}` || pathname.startsWith(`/remote.php/dav/files/${NEXTCLOUD_USERNAME}/`)) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const suffix = pathname === `/remote.php/dav/files/${NEXTCLOUD_USERNAME}` ? '/' : pathname.slice(`/remote.php/dav/files/${NEXTCLOUD_USERNAME}`.length) || '/';
    return handleUserDav(normalizeDavPath(suffix.startsWith('/') ? suffix : `/${suffix}`), request, env);
  }

  if (pathname === '/remote.php/webdav' || pathname.startsWith('/remote.php/webdav/')) {
    if (!isNextcloudAuthorized(request)) return nextcloudUnauthorized();
    const suffix = pathname === '/remote.php/webdav' ? '/' : pathname.slice('/remote.php/webdav'.length) || '/';
    return handleUserDav(normalizeDavPath(suffix.startsWith('/') ? suffix : `/${suffix}`), request, env);
  }

  if (pathname === '/public.php/dav/files' || pathname === '/public.php/dav/files/') {
    return new Response('Not Found', { status: 404 });
  }

  if (pathname.startsWith('/public.php/dav/files/')) {
    const suffix = pathname.slice('/public.php/dav/files/'.length);
    const slashIndex = suffix.indexOf('/');
    const token = slashIndex === -1 ? suffix : suffix.slice(0, slashIndex);
    const sharePath = slashIndex === -1 ? '/' : `/${suffix.slice(slashIndex + 1)}`;
    return handlePublicDav(token, normalizeDavPath(sharePath), request, env);
  }

  return null;
};
