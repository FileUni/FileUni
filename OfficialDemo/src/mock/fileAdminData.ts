import { DEMO_ADMIN_USER_ID, DEMO_SHOWCASE_USER_ID } from './adminData';

export interface DemoProtectedStorageStatus {
  enabled: boolean;
  protected_root?: string | null;
  protected_mode?: string | null;
  protected_key_slot_id?: string | null;
  protected_enabled_at?: string | null;
  protected_updated_at?: string | null;
  global_mode: string;
  subdir_trash_disabled: boolean;
  subdir_thumbnail_disabled: boolean;
}

export interface DemoWalIssueEntry {
  id: number;
  user_id: string;
  operation_type: string;
  operation_data: string;
  status: string;
  failure_reason?: string | null;
  created_at: string;
  updated_at: string;
  completed_at?: string | null;
}

export interface DemoMountDtoShape {
  created_at: string;
  driver: string;
  enable: boolean;
  id: string;
  last_error?: string | null;
  last_sync_at?: string | null;
  last_sync_status?: string | null;
  mount_dir: string;
  name: string;
  next_sync_at?: string | null;
  options: Record<string, string>;
  root: string;
  sync_interval_minutes: number;
  sync_mode: number;
  sync_peer_dir?: string | null;
  sync_timeout_secs: number;
  updated_at: string;
}

export interface DemoAdminMountUser {
  user_id: string;
  username: string;
  role_id: number;
}

export interface DemoAdminMountRecord {
  user: DemoAdminMountUser;
  mount: DemoMountDtoShape;
}

const nowIso = () => new Date().toISOString();

export const createDefaultProtectedStorageStatus = (): DemoProtectedStorageStatus => ({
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

export const createDefaultWalIssues = (): DemoWalIssueEntry[] => [
  {
    id: 2001,
    user_id: DEMO_SHOWCASE_USER_ID,
    operation_type: 'MOVE',
    operation_data: JSON.stringify({
      src: '/Documents/Projects/release-notes.md',
      dst: '/Documents/Archive/release-notes.md',
    }),
    status: 'failed',
    failure_reason: 'Destination metadata is already updated but source cleanup was interrupted.',
    created_at: '2026-04-06T09:18:00.000Z',
    updated_at: '2026-04-06T09:21:00.000Z',
    completed_at: null,
  },
  {
    id: 2002,
    user_id: DEMO_ADMIN_USER_ID,
    operation_type: 'DELETE',
    operation_data: JSON.stringify({
      path: '/Mounted/Archive Bucket/2026/demo-bundle-copy.zip',
    }),
    status: 'recovering',
    failure_reason: 'Delete retry is waiting for the next reconciliation pass.',
    created_at: '2026-04-05T13:11:00.000Z',
    updated_at: '2026-04-06T07:42:00.000Z',
    completed_at: null,
  },
  {
    id: 2003,
    user_id: DEMO_ADMIN_USER_ID,
    operation_type: 'MOVE_TO_TRASH',
    operation_data: JSON.stringify({
      path: '/Media/sample-video-4.mp4',
      trash_path: '/Trash/sample-video-4.mp4',
    }),
    status: 'handled',
    failure_reason: 'Marked handled after confirming physical and index state were already converged.',
    created_at: '2026-04-04T11:05:00.000Z',
    updated_at: '2026-04-04T11:45:00.000Z',
    completed_at: '2026-04-04T11:45:00.000Z',
  },
];

export const createDefaultAdminMountRecords = (): DemoAdminMountRecord[] => {
  const createdAt = '2026-04-07T00:00:00.000Z';
  return [
    {
      user: {
        user_id: DEMO_SHOWCASE_USER_ID,
        username: 'showcase',
        role_id: 100,
      },
      mount: {
        id: 'admin-mount-showcase-webdav',
        name: 'Showcase WebDAV',
        driver: 'webdav',
        root: '/team-share',
        mount_dir: '/Mounted/Showcase WebDAV',
        sync_peer_dir: '/Documents/Personal',
        sync_mode: 1,
        sync_interval_minutes: 20,
        sync_timeout_secs: 300,
        enable: true,
        options: {
          endpoint: 'https://showcase.demo.fileuni.local/webdav',
          username: 'showcase',
        },
        last_sync_status: 'success',
        last_sync_at: createdAt,
        next_sync_at: createdAt,
        last_error: null,
        created_at: createdAt,
        updated_at: createdAt,
      },
    },
    {
      user: {
        user_id: DEMO_SHOWCASE_USER_ID,
        username: 'showcase',
        role_id: 100,
      },
      mount: {
        id: 'admin-mount-showcase-s3',
        name: 'Showcase Archive',
        driver: 's3',
        root: '/archive',
        mount_dir: '/Mounted/Showcase Archive',
        sync_peer_dir: null,
        sync_mode: 5,
        sync_interval_minutes: 60,
        sync_timeout_secs: 600,
        enable: true,
        options: {
          bucket: 'showcase-demo-archive',
          region: 'auto',
        },
        last_sync_status: 'idle',
        last_sync_at: createdAt,
        next_sync_at: createdAt,
        last_error: null,
        created_at: createdAt,
        updated_at: createdAt,
      },
    },
  ];
};

export const buildRemoteMountPolicy = (currentMounts: number) => ({
  current_mounts: currentMounts,
  max_private_mounts: 8,
  min_sync_interval_minutes: 5,
  max_sync_timeout_secs: 3600,
});

export const buildAdminStorageStats = () => ({
  total_users: 2,
  total_used: 185 * 1024 * 1024,
  total_quota: 25 * 1024 * 1024 * 1024,
});

export const buildMaintenanceStatus = (issues: DemoWalIssueEntry[]) => ({
  locked_users: Array.from(new Set(issues.filter((item) => item.status === 'recovering').map((item) => item.user_id))),
  is_global_maintenance: issues.some((item) => item.status === 'recovering'),
});

export const upsertMountRecord = (
  records: DemoMountDtoShape[],
  payload: Record<string, unknown>,
  mountId?: string,
) => {
  const now = nowIso();
  const next: DemoMountDtoShape = {
    id: mountId ?? `mount-${crypto.randomUUID()}`,
    name: typeof payload.name === 'string' && payload.name.trim()
      ? payload.name.trim()
      : 'Demo Mount',
    driver: typeof payload.driver === 'string' ? payload.driver : 'webdav',
    root: typeof payload.root === 'string' && payload.root.trim() ? payload.root : '/',
    mount_dir: typeof payload.mount_dir === 'string' && payload.mount_dir.trim() ? payload.mount_dir : '/Mounted/Demo',
    sync_peer_dir: typeof payload.sync_peer_dir === 'string' && payload.sync_peer_dir.trim()
      ? payload.sync_peer_dir
      : null,
    sync_mode: typeof payload.sync_mode === 'number' ? payload.sync_mode : 5,
    sync_interval_minutes: typeof payload.sync_interval_minutes === 'number' ? payload.sync_interval_minutes : 15,
    sync_timeout_secs: typeof payload.sync_timeout_secs === 'number' ? payload.sync_timeout_secs : 300,
    enable: payload.enable !== false,
    options: typeof payload.options === 'object' && payload.options !== null
      ? Object.fromEntries(
          Object.entries(payload.options as Record<string, unknown>)
            .filter(([key]) => key.trim().length > 0)
            .map(([key, value]) => [key, String(value)]),
        )
      : {},
    last_sync_status: 'idle',
    last_sync_at: null,
    next_sync_at: now,
    last_error: null,
    created_at: now,
    updated_at: now,
  };

  const existingIndex = mountId ? records.findIndex((item) => item.id === mountId) : -1;
  if (existingIndex >= 0) {
    records[existingIndex] = {
      ...records[existingIndex],
      ...next,
      id: records[existingIndex].id,
      created_at: records[existingIndex].created_at,
      updated_at: now,
    };
    return records[existingIndex];
  }

  records.push(next);
  return next;
};

export const deleteMountRecord = (records: DemoMountDtoShape[], mountId: string) => {
  const index = records.findIndex((item) => item.id === mountId);
  if (index === -1) return false;
  records.splice(index, 1);
  return true;
};

export const markMountSynced = (mount: DemoMountDtoShape) => {
  const now = nowIso();
  mount.last_sync_status = 'success';
  mount.last_sync_at = now;
  mount.updated_at = now;
  mount.next_sync_at = new Date(Date.now() + mount.sync_interval_minutes * 60_000).toISOString();
  mount.last_error = null;
  return mount;
};

export const filterWalIssues = (
  issues: DemoWalIssueEntry[],
  query: URLSearchParams,
) => {
  const status = query.get('status') ?? 'all';
  const userId = query.get('user_id') ?? '';
  const operationType = query.get('operation_type') ?? 'all';
  const updatedFrom = query.get('updated_from');
  const updatedTo = query.get('updated_to');

  return issues.filter((item) => {
    if (status !== 'all' && item.status !== status) return false;
    if (userId && item.user_id !== userId) return false;
    if (operationType !== 'all' && item.operation_type !== operationType) return false;
    if (updatedFrom && item.updated_at < updatedFrom) return false;
    if (updatedTo && item.updated_at > updatedTo) return false;
    return true;
  }).sort((left, right) => right.updated_at.localeCompare(left.updated_at));
};

export const paginateIssueItems = <T>(items: T[], query: URLSearchParams) => {
  const page = Math.max(Number(query.get('page') ?? '1') || 1, 1);
  const pageSize = Math.min(Math.max(Number(query.get('page_size') ?? '10') || 10, 1), 100);
  const start = (page - 1) * pageSize;
  return {
    items: items.slice(start, start + pageSize),
    page,
    page_size: pageSize,
    total: items.length,
  };
};

export const replayWalIssue = (issue: DemoWalIssueEntry) => {
  issue.status = 'recovering';
  issue.failure_reason = null;
  issue.updated_at = nowIso();
  issue.completed_at = null;
  return issue;
};

export const markWalIssueHandled = (issue: DemoWalIssueEntry, note?: string | null) => {
  const now = nowIso();
  issue.status = 'handled';
  issue.failure_reason = note?.trim() || 'Marked handled in OfficialDemo.';
  issue.updated_at = now;
  issue.completed_at = now;
  return issue;
};

export const buildWalDiagnostics = (issue: DemoWalIssueEntry) => {
  const logicalPath = (() => {
    try {
      const parsed = JSON.parse(issue.operation_data) as Record<string, unknown>;
      return String(parsed.path ?? parsed.src ?? parsed.old_path ?? '/unknown');
    } catch {
      return '/unknown';
    }
  })();

  return {
    issue,
    diagnostics: [
      {
        role: 'primary',
        logical_path: logicalPath,
        physical_path: `/demo-runtime/storage${logicalPath}`,
        physical: {
          exists: true,
          path: `/demo-runtime/storage${logicalPath}`,
          is_dir: false,
          size: 1024,
          modified_at: issue.updated_at,
          error: null,
        },
        index: {
          exists: true,
          path: logicalPath,
          is_dir: false,
          size: 1024,
          storage_id: 'default-pool',
          backend_type: 'demo',
          backend_key: 'officialdemo',
          trashed_at: null,
          original_path: null,
        },
        mismatch_flags: issue.status === 'failed'
          ? ['metadata_only_mismatch']
          : [],
      },
    ],
    recommended_actions: issue.status === 'failed'
      ? [
          {
            action: 'replay',
            reason_code: 'metadata_only_mismatch',
            signals: ['index-updated', 'physical-present'],
          },
        ]
      : [
          {
            action: 'no_action_required',
            reason_code: 'already_consistent',
            signals: ['state-converged'],
          },
        ],
  };
};
