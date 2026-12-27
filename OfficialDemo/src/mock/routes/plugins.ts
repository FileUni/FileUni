import {
  buildPluginSystemStatus,
  ensurePluginConfig,
  findPluginRegistryItem,
  findPluginRuntime,
  installMarketPlugin,
  installUploadedPlugin,
  listPluginNavItems,
  startPluginRuntime,
  stopPluginRuntime,
  uninstallPlugin,
  upsertPluginConfig,
} from '../pluginData';
import { fail, ok } from '../response';
import type { DemoSession } from '../session';

const escapeHtml = (value: string) => value
  .replaceAll('&', '&amp;')
  .replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;')
  .replaceAll('"', '&quot;')
  .replaceAll("'", '&#39;');

const html = (body: string) => new Response(body, {
  status: 200,
  headers: {
    'content-type': 'text/html; charset=utf-8',
    'cache-control': 'no-store',
  },
});

const buildPluginUi = (
  request: Request,
  session: DemoSession,
  pluginId: string,
  routePath: string,
) => {
  const plugin = findPluginRegistryItem(session.plugins, pluginId);
  if (!plugin) {
    return null;
  }

  const url = new URL(request.url);
  const requestedState = url.searchParams.get('state') ?? '';
  const config = ensurePluginConfig(session.plugins, pluginId);

  return html(`<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>${escapeHtml(plugin.display_name)} Demo</title>
  <style>
    :root { color-scheme: dark; }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      min-height: 100vh;
      font-family: "IBM Plex Sans", "Segoe UI", sans-serif;
      background:
        radial-gradient(circle at top left, rgba(14,165,233,.22), transparent 32%),
        radial-gradient(circle at bottom right, rgba(56,189,248,.18), transparent 30%),
        #06131b;
      color: #dbeafe;
    }
    main {
      width: min(1040px, 100%);
      margin: 0 auto;
      padding: 28px;
      display: grid;
      gap: 18px;
    }
    .hero, .panel, .room {
      border: 1px solid rgba(148,163,184,.18);
      background: rgba(9,23,33,.82);
      border-radius: 24px;
      box-shadow: 0 24px 80px rgba(0,0,0,.25);
    }
    .hero { padding: 28px; }
    .panel { padding: 22px; }
    .badge, .pill {
      display: inline-flex;
      align-items: center;
      border-radius: 999px;
      padding: 7px 12px;
      font-size: 12px;
      font-weight: 800;
      letter-spacing: .08em;
      text-transform: uppercase;
      background: rgba(56,189,248,.15);
      color: #7dd3fc;
    }
    h1 {
      margin: 16px 0 10px;
      font-size: clamp(30px, 5vw, 44px);
      line-height: 1.05;
    }
    p {
      margin: 0;
      line-height: 1.7;
      color: #bfdbfe;
    }
    .grid {
      display: grid;
      gap: 18px;
      grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    }
    .label {
      font-size: 12px;
      font-weight: 800;
      letter-spacing: .08em;
      text-transform: uppercase;
      color: #7dd3fc;
      margin-bottom: 8px;
    }
    code, pre {
      font-family: "IBM Plex Mono", "SFMono-Regular", monospace;
    }
    pre {
      margin: 0;
      white-space: pre-wrap;
      word-break: break-word;
      color: #dbeafe;
      font-size: 13px;
      line-height: 1.7;
    }
    .muted {
      font-size: 13px;
      color: #94a3b8;
    }
    .empty {
      padding: 18px;
      border-radius: 18px;
      border: 1px dashed rgba(148,163,184,.28);
      color: #94a3b8;
    }
  </style>
</head>
<body>
  <main>
    <section class="hero">
      <span class="badge">OfficialDemo Plugin Runtime</span>
      <h1>${escapeHtml(plugin.display_name)}</h1>
      <p>
        This iframe is served by the OfficialDemo mock backend. It keeps the navigation,
        plugin registry, runtime actions, and embedded view flow aligned with the real plugin system,
        without loading a real external package runtime.
      </p>
    </section>

    <section class="grid">
      <article class="panel">
        <div class="label">Plugin</div>
        <pre>${escapeHtml(plugin.id)}</pre>
      </article>
      <article class="panel">
        <div class="label">Runtime Kind</div>
        <pre>${escapeHtml(plugin.runtime_kind)}</pre>
      </article>
      <article class="panel">
        <div class="label">Requested Route</div>
        <pre>${escapeHtml(routePath || '/')}</pre>
      </article>
      <article class="panel">
        <div class="label">Requested State</div>
        <pre>${escapeHtml(requestedState || '-')}</pre>
      </article>
    </section>

    <section class="panel">
      <div class="label">Config Preview</div>
      <pre>${escapeHtml(config.content)}</pre>
    </section>
  </main>
</body>
</html>`);
};

export const handlePluginRequest = async (
  pathname: string,
  request: Request,
  session: DemoSession,
): Promise<Response | null> => {
  const url = new URL(request.url);

  if (pathname === '/api/v1/plugin-host/nav/list' && request.method === 'GET') {
    const pluginId = url.searchParams.get('plugin_id');
    return ok({ items: listPluginNavItems(session.plugins, pluginId) });
  }

  const pluginUiMatch = pathname.match(/^\/api\/v1\/plugins\/([^/]+)\/ui(?:\/(.*))?$/);
  if (pluginUiMatch && request.method === 'GET') {
    const pluginId = decodeURIComponent(pluginUiMatch[1] ?? '');
    const routePath = pluginUiMatch[2] ? `/${decodeURIComponent(pluginUiMatch[2])}` : '/';
    const response = buildPluginUi(request, session, pluginId, routePath);
    return response ?? fail(40404, 'Plugin not found.', 'PLUGIN_NOT_FOUND', { status: 404 });
  }

  if (pathname === '/api/v1/admin/plugins/market/catalog' && request.method === 'GET') {
    return ok({ plugins: session.plugins.market });
  }

  if (pathname === '/api/v1/admin/plugins/market/install' && request.method === 'POST') {
    const body = await request.json().catch(() => ({})) as Record<string, unknown>;
    const downloadUrl = typeof body.download_url === 'string' ? body.download_url : '';
    if (!downloadUrl.trim()) {
      return fail(40041, 'download_url is required.', 'PLUGIN_MARKET_URL_REQUIRED', { status: 400 });
    }
    return ok(installMarketPlugin(session.plugins, downloadUrl));
  }

  if (pathname === '/api/v1/admin/plugins/install' && request.method === 'POST') {
    await request.arrayBuffer();
    return ok(installUploadedPlugin(session.plugins));
  }

  if (pathname === '/api/v1/admin/plugins/registry' && request.method === 'GET') {
    return ok(session.plugins.registry);
  }

  const registryVersionsMatch = pathname.match(/^\/api\/v1\/admin\/plugins\/registry\/([^/]+)\/versions$/);
  if (registryVersionsMatch && request.method === 'GET') {
    const pluginId = decodeURIComponent(registryVersionsMatch[1] ?? '');
    if (!findPluginRegistryItem(session.plugins, pluginId)) {
      return fail(40404, 'Plugin not found.', 'PLUGIN_NOT_FOUND', { status: 404 });
    }
    return ok(session.plugins.versionHistory[pluginId] ?? []);
  }

  if (pathname === '/api/v1/admin/plugins/runtimes' && request.method === 'GET') {
    return ok({ runtimes: session.plugins.runtimes });
  }

  if (pathname === '/api/v1/admin/plugins/status' && request.method === 'GET') {
    return ok(buildPluginSystemStatus(session.plugins));
  }

  const pluginActionMatch = pathname.match(/^\/api\/v1\/admin\/plugins\/([^/]+)\/(config|permissions|tasks|nav-items|runtime|start|stop|uninstall)$/);
  if (pluginActionMatch) {
    const pluginId = decodeURIComponent(pluginActionMatch[1] ?? '');
    const action = pluginActionMatch[2] ?? '';
    const plugin = findPluginRegistryItem(session.plugins, pluginId);
    if (!plugin) {
      return fail(40404, 'Plugin not found.', 'PLUGIN_NOT_FOUND', { status: 404 });
    }

    if (action === 'config' && request.method === 'GET') {
      return ok(ensurePluginConfig(session.plugins, pluginId));
    }

    if (action === 'config' && request.method === 'POST') {
      const body = await request.json().catch(() => ({})) as Record<string, unknown>;
      const content = typeof body.content === 'string' ? body.content : ensurePluginConfig(session.plugins, pluginId).content;
      return ok(upsertPluginConfig(session.plugins, pluginId, content));
    }

    if (action === 'permissions' && request.method === 'GET') {
      return ok(session.plugins.permissions[pluginId] ?? []);
    }

    if (action === 'tasks' && request.method === 'GET') {
      return ok({ tasks: session.plugins.tasks[pluginId] ?? [] });
    }

    if (action === 'nav-items' && request.method === 'GET') {
      return ok({ items: listPluginNavItems(session.plugins, pluginId) });
    }

    if (action === 'runtime' && request.method === 'GET') {
      const handle = findPluginRuntime(session.plugins, pluginId);
      if (!handle) {
        return fail(40404, 'Runtime is not active.', 'PLUGIN_RUNTIME_NOT_FOUND', { status: 404 });
      }
      return ok({ handle });
    }

    if (action === 'start' && request.method === 'POST') {
      return ok({ handle: startPluginRuntime(session.plugins, pluginId) ?? findPluginRuntime(session.plugins, pluginId) });
    }

    if (action === 'stop' && request.method === 'POST') {
      const handle = stopPluginRuntime(session.plugins, pluginId);
      if (!handle) {
        return fail(40404, 'Runtime is not active.', 'PLUGIN_RUNTIME_NOT_FOUND', { status: 404 });
      }
      return ok({ handle });
    }

    if (action === 'uninstall' && request.method === 'POST') {
      uninstallPlugin(session.plugins, pluginId);
      return ok({ plugin_id: pluginId, uninstalled: true });
    }
  }

  return null;
};
