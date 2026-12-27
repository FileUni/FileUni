import {
  getAdminFileSettings,
  getDemoAdminConfigSubset,
  getDemoUserById,
  getDomainAssetCerts,
  getDomainAssetDomains,
  getJournalLogs,
  getLatestReleaseInfo,
  getScheduledJobs,
  getTaskData,
  getUserPermissionPayload,
  listCertificateItems,
  listBlacklistItems,
  listDemoUsers,
  listDdnsEntries,
  listProviderAccounts,
  listProviderProfiles,
  listRolesAndPermissions,
  listWebsiteSites,
  listZeroSslAccounts,
  toUserResponse,
} from '../adminData';
import { configNotes, DEFAULT_CONFIG_TOML } from '../fixtures';
import { demoUnsupportedWriteResponse, fail, ok } from '../response';
import type { DemoSession, DemoUser } from '../session';

const paginated = <T>(items: T[], page = 1, pageSize = items.length || 20) => ({
  items,
  total: items.length,
  page,
  page_size: pageSize,
});

export const handleAdminRequest = async (
  pathname: string,
  request: Request,
  session: DemoSession,
  currentUser: DemoUser,
): Promise<Response | null> => {
  const externalizePathname = (() => {
    if (!pathname.startsWith('/api/v1/admin/externalize-net')) {
      return pathname;
    }
    if (
      pathname === '/api/v1/admin/externalize-net/sites'
      || pathname.startsWith('/api/v1/admin/externalize-net/sites/')
      || pathname === '/api/v1/admin/externalize-net/reload'
      || pathname === '/api/v1/admin/externalize-net/test-upstream'
    ) {
      return pathname.replace('/api/v1/admin/externalize-net', '/api/v1/admin/website-manage');
    }
    return pathname.replace('/api/v1/admin/externalize-net', '/api/v1/admin/domain-acme-ddns');
  })();

  if (pathname === '/api/v1/admin/about/latest-release') {
    return ok(getLatestReleaseInfo());
  }

  if (pathname === '/api/v1/admin/system/config') {
    return ok(getDemoAdminConfigSubset());
  }

  if (pathname === '/api/v1/admin/system/config/raw') {
    return ok({
      config_path: '/demo-runtime/config.toml',
      toml_content: session.configToml || DEFAULT_CONFIG_TOML,
    });
  }

  if (pathname === '/api/v1/admin/system/config/notes') {
    return ok({ notes: configNotes });
  }

  if (pathname === '/api/v1/admin/system/config/test') {
    return ok({ message: 'Configuration test passed in official demo mode.' });
  }

  if (pathname === '/api/v1/admin/system/config/save') {
    return demoUnsupportedWriteResponse('OfficialDemo does not save configuration changes.');
  }

  if (pathname === '/api/v1/admin/system/config/check-db' || pathname === '/api/v1/admin/system/config/check-kv') {
    return ok({ message: 'Demo connectivity test passed.' });
  }

  if (pathname === '/api/v1/admin/system/config/external-tools/diagnose') {
    return ok({
      tools: [
        {
          tool_id: 'pdf-preview',
          status: 'mocked',
          message: 'Preview uses bundled demo assets instead of local binaries.',
        },
      ],
    });
  }

  if (pathname === '/api/v1/admin/system/config/external-tools/probe') {
    return ok({ success: false, message: 'External tool probing is not available in the official demo.' });
  }

  if (pathname === '/api/v1/admin/system/config/media-backend/probe') {
    return ok({ success: false, message: 'Media backend probing is disabled in the official demo.' });
  }

  if (pathname === '/api/v1/admin/startup-commands/test-pre-startup' || pathname === '/api/v1/admin/startup-commands/test-post-startup') {
    return ok({
      success: true,
      exit_code: 0,
      stdout: 'Demo mode does not execute startup commands. Returning mock success.',
      stderr: '',
    });
  }

  if (pathname === '/api/v1/users/admin/roles') {
    return ok(listRolesAndPermissions());
  }

  if (pathname.startsWith('/api/v1/users/admin/roles/') && pathname.endsWith('/permissions') && request.method === 'PUT') {
    return demoUnsupportedWriteResponse('OfficialDemo does not modify role permissions.');
  }

  if (pathname === '/api/v1/users/admin/users' && request.method === 'GET') {
    const url = new URL(request.url);
    const includeDeleted = url.searchParams.get('include_deleted') === 'true';
    const keyword = url.searchParams.get('keyword') ?? '';
    const users = listDemoUsers(keyword, includeDeleted).map(toUserResponse);
    return ok({ users, total: users.length });
  }

  if (pathname === '/api/v1/users/admin/users' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not create users.');
  }

  if (pathname.startsWith('/api/v1/users/admin/users/')) {
    const segments = pathname.split('/');
    const userId = segments[segments.length - 1] === 'users' ? '' : segments[5] ?? '';
    const action = segments[6] ?? null;
    const target = getDemoUserById(userId);

    if (!target) {
      return fail(40404, 'User not found.', 'USER_NOT_FOUND', { status: 404 });
    }

    if (!action && request.method === 'GET') {
      return ok(toUserResponse(target));
    }

    if (!action && request.method === 'PUT') {
      return demoUnsupportedWriteResponse('OfficialDemo does not update users.');
    }

    if (!action && request.method === 'DELETE') {
      return demoUnsupportedWriteResponse('OfficialDemo does not delete users.');
    }

    if (action === 'permissions' && request.method === 'GET') {
      const payload = getUserPermissionPayload(userId);
      return ok(payload ?? { catalog: [], overrides: [], effective_permissions: [] });
    }

    if (action === 'permissions' && request.method === 'PUT') {
      return demoUnsupportedWriteResponse('OfficialDemo does not update user permission overrides.');
    }

    if (action === 'reset-password' && request.method === 'POST') {
      return demoUnsupportedWriteResponse('OfficialDemo does not reset user passwords.');
    }

    if (action === 'restore' && request.method === 'POST') {
      return demoUnsupportedWriteResponse('OfficialDemo does not restore users.');
    }

    if (action === 'role' && request.method === 'PUT') {
      return demoUnsupportedWriteResponse('OfficialDemo does not change user roles.');
    }
  }

  if (pathname.startsWith('/api/v1/file/admin/user-settings/')) {
    const userId = pathname.split('/').at(-1) ?? '';
    if (request.method === 'GET') {
      const settings = getAdminFileSettings(userId);
      if (!settings) return fail(40404, 'User settings not found.', 'USER_SETTINGS_NOT_FOUND', { status: 404 });
      return ok(settings);
    }
    if (request.method === 'PUT') {
      return demoUnsupportedWriteResponse('OfficialDemo does not update per-user file settings.');
    }
  }

  if (pathname.startsWith('/api/v1/file/admin/recalibrate/')) {
    return ok({ storage_used: 185 * 1024 * 1024 });
  }

  if (pathname === '/api/v1/users/admin/blacklist' && request.method === 'GET') {
    const url = new URL(request.url);
    const items = listBlacklistItems(url.searchParams.get('guard_type'));
    return ok(paginated(items));
  }

  if (pathname === '/api/v1/users/admin/blacklist' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not modify blacklist entries.');
  }

  if (pathname === '/api/v1/users/admin/blacklist' && request.method === 'DELETE') {
    return demoUnsupportedWriteResponse('OfficialDemo does not modify blacklist entries.');
  }

  if (pathname === '/api/v1/admin/system/tasks/query') {
    return ok(getTaskData());
  }

  if (pathname === '/api/v1/admin/system/tasks/scheduled') {
    return ok(getScheduledJobs());
  }

  if (pathname.startsWith('/api/v1/admin/system/tasks/cancel/')) {
    return demoUnsupportedWriteResponse('OfficialDemo does not cancel background tasks.');
  }

  if (pathname === '/api/v1/admin/journal/logs') {
    return ok(getJournalLogs());
  }

  if (pathname === '/api/v1/admin/system/backup/export') {
    return new Response('OfficialDemo mock backup archive', {
      status: 200,
      headers: {
        'content-type': 'application/gzip',
      },
    });
  }

  if (pathname === '/api/v1/admin/system/backup/run-local') {
    return demoUnsupportedWriteResponse('OfficialDemo does not start backup jobs.');
  }

  if (pathname === '/api/v1/admin/system/backup/import') {
    return demoUnsupportedWriteResponse('OfficialDemo does not import backups.');
  }

  if (externalizePathname === '/api/v1/admin/website-manage/sites' && request.method === 'GET') {
    return ok(listWebsiteSites());
  }

  if (externalizePathname === '/api/v1/admin/website-manage/sites' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not modify website sites.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/website-manage/sites/') && request.method === 'PUT') {
    return demoUnsupportedWriteResponse('OfficialDemo does not modify website sites.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/website-manage/sites/') && request.method === 'DELETE') {
    return demoUnsupportedWriteResponse('OfficialDemo does not modify website sites.');
  }

  if (externalizePathname === '/api/v1/admin/website-manage/reload') {
    return demoUnsupportedWriteResponse('OfficialDemo does not reload website configuration.');
  }

  if (externalizePathname === '/api/v1/admin/website-manage/test-upstream') {
    return ok({ success: true, message: 'Mock upstream probe succeeded in official demo.' });
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/assets/certs') {
    return ok(getDomainAssetCerts());
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/assets/domains') {
    return ok(getDomainAssetDomains());
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/providers/profiles') {
    return ok(listProviderProfiles());
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/providers/accounts' && request.method === 'GET') {
    return ok(listProviderAccounts());
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/providers/accounts' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not create provider accounts.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/providers/accounts/') && request.method === 'PUT') {
    return demoUnsupportedWriteResponse('OfficialDemo does not update provider accounts.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/providers/accounts/') && request.method === 'DELETE') {
    return demoUnsupportedWriteResponse('OfficialDemo does not delete provider accounts.');
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/zerossl/accounts' && request.method === 'GET') {
    return ok(listZeroSslAccounts());
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/zerossl/accounts' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not create ZeroSSL accounts.');
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/ddns/entries' && request.method === 'GET') {
    return ok({ items: listDdnsEntries(), total: listDdnsEntries().length, page: 1, page_size: 20 });
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/ddns/entries' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not create DDNS entries.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/ddns/entries/') && request.method === 'PUT') {
    return demoUnsupportedWriteResponse('OfficialDemo does not update DDNS entries.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/ddns/entries/') && request.method === 'DELETE') {
    return demoUnsupportedWriteResponse('OfficialDemo does not delete DDNS entries.');
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/certs' && request.method === 'GET') {
    return ok({ items: listCertificateItems(), total: listCertificateItems().length, page: 1, page_size: 20 });
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/certs' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not create certificate items.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/certs/') && request.method === 'PUT') {
    return demoUnsupportedWriteResponse('OfficialDemo does not update certificate items.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/certs/') && request.method === 'DELETE') {
    return demoUnsupportedWriteResponse('OfficialDemo does not delete certificate items.');
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/certs/run-all-check') {
    return demoUnsupportedWriteResponse('OfficialDemo does not start certificate batch checks.');
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/ddns/run-all' || externalizePathname === '/api/v1/admin/domain-acme-ddns/certs/run-all') {
    return demoUnsupportedWriteResponse('OfficialDemo does not run DDNS or certificate jobs.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/ddns/entries/') && externalizePathname.endsWith('/run')) {
    return demoUnsupportedWriteResponse('OfficialDemo does not run DDNS updates.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/ddns/entries/') && externalizePathname.endsWith('/check')) {
    return ok({ success: true, resolved_ip: '198.51.100.22', expected_ip: '198.51.100.22', provider_status: 'in_sync' });
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/ddns/entries/') && externalizePathname.endsWith('/inspect')) {
    return ok({
      record: { fqdn: 'demo.fileuni.com', type: 'A', value: '198.51.100.22', ttl: 120 },
      provider_snapshot: { provider: 'cloudflare', proxied: true, updated_at: '2026-04-06T18:00:00.000Z' },
    });
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/ddns/plan') {
    return ok({
      total_entries: listDdnsEntries().length,
      items: listDdnsEntries().map((item) => ({ id: item.id, fqdn: item.fqdn, action: 'refresh_dns' })),
    });
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/certs/') && externalizePathname.endsWith('/check')) {
    const certId = externalizePathname.split('/')[7] ?? '';
    return ok({
      cert_id: certId,
      name: 'OfficialDemo Certificate',
      overall_status: 'ok',
      items: [
        { key: 'provider', status: 'ok', message: 'Provider account is available.' },
        { key: 'dns', status: 'ok', message: 'DNS challenge prerequisites look valid.' },
        { key: 'storage', status: 'ok', message: 'Certificate export path is writable in demo simulation.' },
      ],
    });
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/certs/') && externalizePathname.endsWith('/test-dns01')) {
    return ok({
      fqdn: '_acme-challenge.demo.fileuni.com',
      status: 'success',
      message: 'OfficialDemo DNS-01 test succeeded.',
      observed: true,
    });
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/certs/') && externalizePathname.endsWith('/run')) {
    return demoUnsupportedWriteResponse('OfficialDemo does not issue certificates.');
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/ddns/entries/') && externalizePathname.endsWith('/logs')) {
    const entryId = externalizePathname.split('/')[8] ?? '';
    return ok({
      items: [
        {
          id: `log-${entryId}-1`,
          ddns_entry_id: entryId,
          run_at: '2026-04-06T18:00:00.000Z',
          status: 'success',
          provider_key: 'cloudflare',
          message: 'DNS record already in sync.',
          ipv4: '198.51.100.22',
          ipv6: null,
        },
      ],
      total: 1,
      page: 1,
      page_size: 20,
    });
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/certs/') && externalizePathname.endsWith('/logs')) {
    const certId = externalizePathname.split('/')[7] ?? '';
    return ok({
      items: [
        {
          id: `cert-log-${certId}-1`,
          cert_id: certId,
          run_at: '2026-04-05T10:00:00.000Z',
          status: 'success',
          message: 'Certificate issue check completed successfully.',
          expires_at: '2026-08-01T00:00:00.000Z',
        },
      ],
      total: 1,
      page: 1,
      page_size: 20,
    });
  }

  if (externalizePathname === '/api/v1/admin/domain-acme-ddns/certs/plan') {
    return ok({
      total_items: listCertificateItems().length,
      items: listCertificateItems().map((item) => ({ id: item.id, name: item.name, action: 'renew' as const, reason: 'Certificate is within the demo renewal window.' })),
    });
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/providers/accounts/') && externalizePathname.endsWith('/test-auth')) {
    return ok({ status: 'success', message: 'Provider auth check succeeded in OfficialDemo.' });
  }

  if (externalizePathname.startsWith('/api/v1/admin/domain-acme-ddns/providers/accounts/') && externalizePathname.endsWith('/test-dns')) {
    return ok({
      fqdn: '_acme-challenge.demo.fileuni.com',
      status: 'success',
      message: 'Temporary TXT record observed in OfficialDemo.',
      observed: true,
    });
  }

  void currentUser;
  void session;
  return null;
};
