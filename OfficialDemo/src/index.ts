import { handleAdminRequest } from './mock/routes/admin';
import { handleAuthRequest } from './mock/routes/auth';
import { handleFileRequest } from './mock/routes/files';
import { handleFileManagementRequest } from './mock/routes/fileManagement';
import { handleIntegrationDemoPage } from './mock/routes/integrationDemo';
import { handleNextcloudRequest } from './mock/routes/nextcloud';
import { handleNotificationRequest } from './mock/routes/notifications';
import { handlePluginRequest } from './mock/routes/plugins';
import { handleSystemRequest } from './mock/routes/system';
import { handleZeroTierRequest } from './mock/routes/zerotier';
import { fail } from './mock/response';
import { getAuthorizedUser, getOrCreateSession, isAuthorized, withSessionHeaders } from './mock/session';

interface Env {
  ASSETS: Fetcher;
  DEMO_VERSION?: string;
}

const apiPrefixesRequiringAuth = [
  '/api/v1/users/auth/',
  '/api/v1/users/me/',
  '/api/v1/file/',
  '/api/v1/notifications/',
  '/api/v1/admin/',
  '/api/v1/users/admin/',
  '/api/v1/file/admin/',
  '/api/v1/plugin-host/',
  '/api/v1/plugins/',
];

const requiresAdmin = (pathname: string) => {
  return pathname.startsWith('/api/v1/admin/') || pathname.startsWith('/api/v1/users/admin/') || pathname.startsWith('/api/v1/file/admin/');
};

const requiresAuth = (pathname: string) => {
  return apiPrefixesRequiringAuth.some((prefix) => pathname.startsWith(prefix))
    && pathname !== '/api/v1/file/get-content'
    && pathname !== '/api/v1/file/thumbnail'
    && pathname !== '/api/v1/file/get-file-download-token'
    && !pathname.startsWith('/api/v1/file/public/share/')
    && !pathname.startsWith('/api/v1/file/public/direct/');
};

const buildHtmlAssetRequest = (request: Request): Request => {
  const headers = new Headers(request.headers);
  headers.delete('if-none-match');
  headers.delete('if-modified-since');
  return new Request(request.url, {
    method: request.method,
    headers,
    redirect: request.redirect,
  });
};

const handleApiRequest = async (request: Request, env: Env) => {
  const { session, responseHeaders } = getOrCreateSession(request);
  const url = new URL(request.url);
  const { pathname } = url;

  if (requiresAuth(pathname) && !(await isAuthorized(request, session))) {
    return withSessionHeaders(
      fail(40101, 'Please sign in to continue.', 'UNAUTHORIZED', { status: 401 }),
      responseHeaders,
    );
  }

  const currentUser = await getAuthorizedUser(request, session);
  if (requiresAdmin(pathname) && currentUser?.role_id !== 0) {
    return withSessionHeaders(
      fail(40301, 'Admin access is required in the official demo.', 'ADMIN_REQUIRED', { status: 403 }),
      responseHeaders,
    );
  }

  const bodyText = request.method === 'GET' || request.method === 'HEAD' ? null : await request.text();
  const makeRequest = () => bodyText === null
    ? request
    : new Request(request.url, { method: request.method, headers: request.headers, body: bodyText || undefined });

  const dispatch: Array<() => Promise<Response | null> | Response | null> = [
    () => handleSystemRequest(pathname, session),
    () => handleAuthRequest(pathname, makeRequest(), session),
    () => handleZeroTierRequest(pathname, makeRequest(), session),
    () => handlePluginRequest(pathname, makeRequest(), session),
    () => handleFileManagementRequest(pathname, makeRequest(), session),
    () => (currentUser ? handleAdminRequest(pathname, makeRequest(), session, currentUser) : null),
    () => handleNotificationRequest(pathname, makeRequest()),
    () => handleFileRequest(pathname, makeRequest(), env, session),
  ];

  let response: Response | null = null;
  for (const handler of dispatch) {
    response = await handler();
    if (response !== null) break;
  }
  response ??= fail(40404, 'Demo endpoint not found.', 'NOT_FOUND', { status: 404 });
  return withSessionHeaders(response, responseHeaders);
};

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (url.pathname.startsWith('/api/v1/')) {
      return handleApiRequest(request, env);
    }

    const nextcloudResponse = await handleNextcloudRequest(url.pathname, request, env);
    if (nextcloudResponse) {
      return nextcloudResponse;
    }

    const integrationDemoResponse = handleIntegrationDemoPage(request);
    if (integrationDemoResponse) {
      return integrationDemoResponse;
    }

    const assetResponse = await env.ASSETS.fetch(buildHtmlAssetRequest(request));
    if (assetResponse.status !== 404) {
      return assetResponse;
    }

    const fallback = await env.ASSETS.fetch(buildHtmlAssetRequest(new Request(new URL('/index.html', request.url).toString(), request)));
    if (fallback.status !== 404) {
      return fallback;
    }

    return new Response('OfficialDemo frontend assets are missing. Run `bun run build:frontend` first.', {
      status: 500,
      headers: {
        'content-type': 'text/plain; charset=utf-8',
      },
    });
  },
};
