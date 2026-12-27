const html = (body: string) => new Response(body, {
  status: 200,
  headers: {
    'content-type': 'text/html; charset=utf-8',
  },
});

const escapeHtml = (value: string) => value
  .replaceAll('&', '&amp;')
  .replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;')
  .replaceAll('"', '&quot;')
  .replaceAll("'", '&#39;');

export const buildDocumentDemoUrl = (request: Request, provider: 'wopi' | 'microsoft' | 'google', path: string, mode?: string | null) => {
  const url = new URL('/officialdemo/document-demo', request.url);
  url.searchParams.set('provider', provider);
  url.searchParams.set('path', path);
  if (mode) {
    url.searchParams.set('mode', mode);
  }
  return url.toString();
};

export const handleIntegrationDemoPage = (request: Request): Response | null => {
  const url = new URL(request.url);
  if (url.pathname !== '/officialdemo/document-demo') {
    return null;
  }

  const provider = url.searchParams.get('provider') || 'wopi';
  const filePath = url.searchParams.get('path') || '/Office/demo.docx';
  const mode = url.searchParams.get('mode') || 'view';
  const providerLabel = provider === 'google'
    ? 'Google Viewer'
    : provider === 'microsoft'
      ? 'Microsoft Online Viewer'
      : 'WOPI Office';

  return html(`<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>${escapeHtml(providerLabel)} Demo</title>
  <style>
    :root { color-scheme: dark; }
    body { margin: 0; font-family: Inter, system-ui, sans-serif; background: radial-gradient(circle at top, #0f172a, #020617 65%); color: #e2e8f0; min-height: 100vh; display: flex; align-items: center; justify-content: center; padding: 24px; box-sizing: border-box; }
    .card { width: min(720px, 100%); border: 1px solid rgba(148,163,184,.2); background: rgba(15,23,42,.82); border-radius: 28px; padding: 32px; box-shadow: 0 25px 80px rgba(0,0,0,.45); }
    .badge { display: inline-flex; align-items: center; gap: 8px; border-radius: 999px; padding: 8px 14px; font-size: 12px; font-weight: 800; letter-spacing: .14em; text-transform: uppercase; background: rgba(59,130,246,.15); color: #93c5fd; }
    h1 { margin: 18px 0 10px; font-size: 34px; line-height: 1.1; }
    p { line-height: 1.7; color: #cbd5e1; }
    .meta { margin-top: 22px; display: grid; gap: 10px; }
    .meta div { border: 1px solid rgba(148,163,184,.16); background: rgba(255,255,255,.03); border-radius: 18px; padding: 14px 16px; }
    .label { display: block; font-size: 12px; font-weight: 800; letter-spacing: .12em; opacity: .65; text-transform: uppercase; margin-bottom: 6px; }
    .actions { margin-top: 28px; display: flex; gap: 12px; flex-wrap: wrap; }
    a { text-decoration: none; }
    .btn { display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 18px; border-radius: 14px; font-weight: 800; letter-spacing: .04em; }
    .primary { background: #2563eb; color: white; }
    .ghost { border: 1px solid rgba(148,163,184,.24); color: #e2e8f0; }
  </style>
</head>
<body>
  <main class="card">
    <span class="badge">OfficialDemo Integration Preview</span>
    <h1>${escapeHtml(providerLabel)} is shown here as a feature demo only.</h1>
    <p>
      OfficialDemo presents the integration entry and the expected navigation flow,
      but it does not provide a real online Office editing session.
    </p>
    <p>
      This keeps the demo lightweight, Cloudflare-only, and compatible with future upgrades
      to the real WOPI, Microsoft, or Google-backed integrations.
    </p>
    <section class="meta">
      <div>
        <span class="label">Provider</span>
        ${escapeHtml(providerLabel)}
      </div>
      <div>
        <span class="label">Requested File</span>
        ${escapeHtml(filePath)}
      </div>
      <div>
        <span class="label">Requested Mode</span>
        ${escapeHtml(mode)}
      </div>
    </section>
    <div class="actions">
      <a class="btn primary" href="/#mod=file-manager">Back to File Manager</a>
      <a class="btn ghost" href="/#mod=user&page=welcome">Back to Dashboard</a>
    </div>
  </main>
</body>
</html>`);
};
