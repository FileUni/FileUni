import {
  buildAdminStorageStats,
  buildMaintenanceStatus,
  buildRemoteMountPolicy,
  buildWalDiagnostics,
  deleteMountRecord,
  filterWalIssues,
  markMountSynced,
  markWalIssueHandled,
  paginateIssueItems,
  replayWalIssue,
  upsertMountRecord,
} from '../fileAdminData';
import { DEMO_ADMIN_USER_ID, getDemoUserById } from '../adminData';
import { fail, ok } from '../response';
import type { DemoAdminMountRecord } from '../fileAdminData';
import type { DemoSession } from '../session';

const DEMO_ADMIN_USER = {
  user_id: DEMO_ADMIN_USER_ID,
  username: 'fileuni',
  role_id: 0,
};

const nowTaskId = (prefix: string) => `${prefix}-${crypto.randomUUID()}`;

const getAdminMountItems = (session: DemoSession) => {
  const items: Array<{ user: DemoAdminMountRecord['user']; mount: DemoAdminMountRecord['mount']; policy: ReturnType<typeof buildRemoteMountPolicy> }> = [];
  items.push(
    ...session.mounts.map((mount) => ({
      user: DEMO_ADMIN_USER,
      mount,
      policy: buildRemoteMountPolicy(session.mounts.length),
    })),
  );

  const counts = new Map<string, number>();
  for (const record of session.adminMounts) {
    counts.set(record.user.user_id, (counts.get(record.user.user_id) ?? 0) + 1);
  }
  for (const record of session.adminMounts) {
    items.push({
      user: record.user,
      mount: record.mount,
      policy: buildRemoteMountPolicy(counts.get(record.user.user_id) ?? 0),
    });
  }
  return items;
};

const findAdminMountRecord = (session: DemoSession, userId: string, mountId: string) => {
  if (userId === DEMO_ADMIN_USER.user_id) {
    const mount = session.mounts.find((item) => item.id === mountId) ?? null;
    if (!mount) return null;
    return {
      user: DEMO_ADMIN_USER,
      mount,
    };
  }
  return session.adminMounts.find((item) => item.user.user_id === userId && item.mount.id === mountId) ?? null;
};

const createAdminMountRecord = (session: DemoSession, userId: string, payload: Record<string, unknown>) => {
  if (userId === DEMO_ADMIN_USER.user_id) {
    return upsertMountRecord(session.mounts, payload);
  }

  const user = getDemoUserById(userId);
  if (!user) {
    return null;
  }
  const temp: DemoAdminMountRecord['mount'][] = [];
  const mount = upsertMountRecord(temp, payload);
  session.adminMounts.push({
    user: {
      user_id: user.id,
      username: user.username,
      role_id: user.role_id,
    },
    mount,
  });
  return mount;
};

const updateAdminMountRecord = (record: DemoAdminMountRecord | { user: typeof DEMO_ADMIN_USER; mount: DemoSession['mounts'][number] }, payload: Record<string, unknown>) => {
  const temp = [record.mount];
  upsertMountRecord(temp, payload, record.mount.id);
  record.mount = temp[0];
  return record.mount;
};

const deleteAdminMountRecord = (session: DemoSession, userId: string, mountId: string) => {
  if (userId === DEMO_ADMIN_USER.user_id) {
    return deleteMountRecord(session.mounts, mountId);
  }
  const index = session.adminMounts.findIndex((item) => item.user.user_id === userId && item.mount.id === mountId);
  if (index === -1) return false;
  session.adminMounts.splice(index, 1);
  return true;
};

const syncAdminMountRecord = (record: DemoAdminMountRecord | { user: typeof DEMO_ADMIN_USER; mount: DemoSession['mounts'][number] }) => {
  return markMountSynced(record.mount);
};

export const handleFileManagementRequest = async (
  pathname: string,
  request: Request,
  session: DemoSession,
): Promise<Response | null> => {
  const url = new URL(request.url);

  if (pathname === '/api/v1/file/protected-storage/status' && request.method === 'GET') {
    return ok(session.protectedStorageStatus);
  }

  if (pathname === '/api/v1/file/protected-storage/enable' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const root = typeof body.root === 'string' && body.root.trim() ? body.root.trim() : '/';
    const now = new Date().toISOString();
    session.protectedStorageStatus = {
      ...session.protectedStorageStatus,
      enabled: true,
      protected_root: root,
      protected_mode: 'folder_root',
      protected_key_slot_id: 'demo-slot-1',
      protected_enabled_at: session.protectedStorageStatus.protected_enabled_at ?? now,
      protected_updated_at: now,
    };
    return ok(session.protectedStorageStatus);
  }

  if (pathname === '/api/v1/file/mounts') {
    if (request.method === 'GET') {
      return ok({
        mounts: session.mounts,
        policy: buildRemoteMountPolicy(session.mounts.length),
      });
    }
    if (request.method === 'POST') {
      const body = await request.json().catch(() => ({})) as Record<string, unknown>;
      return ok(upsertMountRecord(session.mounts, body));
    }
  }

  const selfMountItemMatch = pathname.match(/^\/api\/v1\/file\/mounts\/([^/]+)$/);
  if (selfMountItemMatch) {
    const mountId = selfMountItemMatch[1] ?? '';
    const existing = session.mounts.find((item) => item.id === mountId);
    if (!existing) {
      return fail(40404, 'Mount not found.', 'MOUNT_NOT_FOUND', { status: 404 });
    }
    if (request.method === 'PUT') {
      const body = await request.json().catch(() => ({})) as Record<string, unknown>;
      return ok(upsertMountRecord(session.mounts, body, mountId));
    }
    if (request.method === 'DELETE') {
      deleteMountRecord(session.mounts, mountId);
      return ok({ success: true, mount_id: mountId });
    }
  }

  if (pathname === '/api/v1/file/mounts/sync' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const source = session.mounts.find((item) => item.id === body.source_mount_id);
    const target = session.mounts.find((item) => item.id === body.target_mount_id);
    if (!source || !target || source.id === target.id) {
      return fail(40404, 'Mount not found.', 'MOUNT_NOT_FOUND', { status: 404 });
    }
    markMountSynced(source);
    markMountSynced(target);
    return ok({ success: true });
  }

  if (pathname === '/api/v1/file/admin/mounts' && request.method === 'GET') {
    const items = getAdminMountItems(session);
    const usersById = new Map<string, { user: typeof DEMO_ADMIN_USER; policy: ReturnType<typeof buildRemoteMountPolicy> }>();
    usersById.set(DEMO_ADMIN_USER.user_id, { user: DEMO_ADMIN_USER, policy: buildRemoteMountPolicy(session.mounts.length) });
    for (const item of items) {
      if (!usersById.has(item.user.user_id)) {
        usersById.set(item.user.user_id, { user: item.user, policy: item.policy });
      }
    }
    return ok({
      items,
      users: [...usersById.values()],
    });
  }

  const adminMountCreateMatch = pathname.match(/^\/api\/v1\/file\/admin\/mounts\/([^/]+)$/);
  if (adminMountCreateMatch && request.method === 'POST') {
    const userId = adminMountCreateMatch[1] ?? '';
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const mount = createAdminMountRecord(session, userId, body);
    if (!mount) {
      return fail(40404, 'User not found.', 'USER_NOT_FOUND', { status: 404 });
    }
    return ok(mount);
  }

  const adminMountItemMatch = pathname.endsWith('/sync') ? null : pathname.match(/^\/api\/v1\/file\/admin\/mounts\/([^/]+)\/([^/]+)$/);
  if (adminMountItemMatch) {
    const userId = adminMountItemMatch[1] ?? '';
    const mountId = adminMountItemMatch[2] ?? '';
    const record = findAdminMountRecord(session, userId, mountId);
    if (!record) {
      return fail(40404, 'Mount not found.', 'MOUNT_NOT_FOUND', { status: 404 });
    }
    if (request.method === 'PUT') {
      const body = await request.json().catch(() => ({})) as Record<string, unknown>;
      return ok(updateAdminMountRecord(record, body));
    }
    if (request.method === 'DELETE') {
      deleteAdminMountRecord(session, userId, mountId);
      return ok({ success: true, mount_id: mountId, user_id: userId });
    }
  }

  const adminMountSyncMatch = pathname.match(/^\/api\/v1\/file\/admin\/mounts\/([^/]+)\/sync$/);
  if (adminMountSyncMatch && request.method === 'POST') {
    const userId = adminMountSyncMatch[1] ?? '';
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const source = findAdminMountRecord(session, userId, String(body.source_mount_id ?? ''));
    const target = findAdminMountRecord(session, userId, String(body.target_mount_id ?? ''));
    if (!source || !target || source.mount.id === target.mount.id) {
      return fail(40404, 'Mount not found.', 'MOUNT_NOT_FOUND', { status: 404 });
    }
    syncAdminMountRecord(source);
    syncAdminMountRecord(target);
    return ok({ success: true });
  }

  if (pathname === '/api/v1/file/admin/storage-stats' && request.method === 'GET') {
    return ok(buildAdminStorageStats());
  }

  if (pathname === '/api/v1/file/admin/maintenance/status' && request.method === 'GET') {
    return ok(buildMaintenanceStatus(session.walIssues));
  }

  if (pathname === '/api/v1/file/admin/full-index-sync' && request.method === 'POST') {
    return ok({ task_id: nowTaskId('full-index-sync') });
  }

  const userIndexTaskMatch = pathname.match(/^\/api\/v1\/file\/admin\/(index-sync|index-rebuild)\/([^/]+)$/);
  if (userIndexTaskMatch && request.method === 'POST') {
    const userId = userIndexTaskMatch[2] ?? '';
    return ok({
      task_id: nowTaskId(userIndexTaskMatch[1] ?? 'index-task'),
      user_id: userId,
    });
  }

  if (pathname === '/api/v1/file/admin/thumbnail/clear-all' && request.method === 'POST') {
    return ok({ success: true });
  }

  if (pathname === '/api/v1/file/admin/file-manager/wal/issues' && request.method === 'GET') {
    const filtered = filterWalIssues(session.walIssues, url.searchParams);
    const paginated = paginateIssueItems(filtered, url.searchParams);
    return ok({
      items: paginated.items,
      total: paginated.total,
      page: paginated.page,
      page_size: paginated.page_size,
      scope: url.searchParams.get('scope') ?? 'issues',
      status: url.searchParams.get('status') ?? 'all',
      user_id: url.searchParams.get('user_id'),
      operation_type: url.searchParams.get('operation_type'),
      updated_from: url.searchParams.get('updated_from'),
      updated_to: url.searchParams.get('updated_to'),
    });
  }

  if (pathname === '/api/v1/file/admin/file-manager/wal/replay-batch' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const ids = Array.isArray(body.ids) ? body.ids.filter((item): item is number => typeof item === 'number') : [];
    let succeeded = 0;
    const items = ids.map((id) => {
      const issue = session.walIssues.find((entry) => entry.id === id);
      if (!issue) {
        return { id, success: false, error: 'Issue not found' };
      }
      replayWalIssue(issue);
      succeeded += 1;
      return { id, success: true, status: issue.status, failure_reason: issue.failure_reason ?? null };
    });
    return ok({
      total: ids.length,
      succeeded,
      failed: ids.length - succeeded,
      items,
    });
  }

  if (pathname === '/api/v1/file/admin/file-manager/wal/mark-handled-batch' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const ids = Array.isArray(body.ids) ? body.ids.filter((item): item is number => typeof item === 'number') : [];
    const note = typeof body.note === 'string' ? body.note : '';
    let succeeded = 0;
    const items = ids.map((id) => {
      const issue = session.walIssues.find((entry) => entry.id === id);
      if (!issue) {
        return { id, success: false, error: 'Issue not found' };
      }
      markWalIssueHandled(issue, note);
      succeeded += 1;
      return { id, success: true, status: issue.status, failure_reason: issue.failure_reason ?? null };
    });
    return ok({
      total: ids.length,
      succeeded,
      failed: ids.length - succeeded,
      items,
    });
  }

  if (pathname === '/api/v1/file/admin/file-manager/wal/terminate' && request.method === 'POST') {
    for (const issue of session.walIssues) {
      if (issue.status === 'recovering') {
        markWalIssueHandled(issue, 'Recovered by OfficialDemo maintenance stop.');
      }
    }
    return ok({ success: true });
  }

  if (pathname === '/api/v1/file/admin/file-manager/wal/export' && request.method === 'GET') {
    const filtered = filterWalIssues(session.walIssues, url.searchParams);
    return new Response(JSON.stringify(filtered, null, 2), {
      status: 200,
      headers: {
        'content-type': 'application/json; charset=utf-8',
        'content-disposition': 'attachment; filename="officialdemo-wal-export.json"',
      },
    });
  }

  const walItemMatch = pathname.match(/^\/api\/v1\/file\/admin\/file-manager\/wal\/(\d+)\/(replay|mark-handled|diagnostics)$/);
  if (walItemMatch) {
    const issueId = Number(walItemMatch[1] ?? '-1');
    const action = walItemMatch[2] ?? '';
    const issue = session.walIssues.find((entry) => entry.id === issueId);
    if (!issue) {
      return fail(40404, 'WAL issue not found.', 'WAL_ISSUE_NOT_FOUND', { status: 404 });
    }

    if (action === 'replay' && request.method === 'POST') {
      replayWalIssue(issue);
      return ok({
        id: issue.id,
        status: issue.status,
        failure_reason: issue.failure_reason ?? null,
      });
    }

    if (action === 'mark-handled' && request.method === 'POST') {
      const body = await request.json().catch(() => ({})) as Record<string, unknown>;
      const note = typeof body.note === 'string' ? body.note : '';
      markWalIssueHandled(issue, note);
      return ok({
        id: issue.id,
        status: issue.status,
        failure_reason: issue.failure_reason ?? null,
      });
    }

    if (action === 'diagnostics' && request.method === 'GET') {
      return ok(buildWalDiagnostics(issue));
    }
  }

  return null;
};
