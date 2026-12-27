import type { APIRoute } from 'astro';
import {
  fetchPluginDetailFromUpstream,
  fetchPluginVersionsFromUpstream,
  OFFICIAL_PLUGIN_PACKAGE_SUFFIX,
  resolvePluginMarketUpstreamBaseUrl,
} from '../../../../lib/plugin-market';

export const prerender = false;

function getRuntimeEnv(locals: App.Locals | Record<string, unknown>): Record<string, string | undefined> {
  const runtime = (locals as { runtime?: { env?: Record<string, string | undefined> } }).runtime;
  return runtime?.env ?? {};
}

export const GET: APIRoute = async ({ params, request, locals }) => {
  const pluginId = params['pluginId'];
  if (!pluginId) {
    return new Response(JSON.stringify({ error: 'Plugin ID is required' }, null, 2), {
      status: 400,
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
      },
    });
  }

  const upstreamBaseUrl = resolvePluginMarketUpstreamBaseUrl(getRuntimeEnv(locals));
  if (!upstreamBaseUrl) {
    return new Response(JSON.stringify({ error: 'Plugin download is unavailable' }, null, 2), {
      status: 404,
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
      },
    });
  }

  const requestUrl = new URL(request.url);
  const version = requestUrl.searchParams.get('version');

  try {
    let downloadUrl: string | null = null;
    if (version) {
      const versions = await fetchPluginVersionsFromUpstream(upstreamBaseUrl, pluginId);
      downloadUrl =
        versions.versions.find((item) => item.version === version)?.downloadUrl ?? null;
    } else {
      const detail = await fetchPluginDetailFromUpstream(upstreamBaseUrl, pluginId);
      downloadUrl = detail.plugin.downloadUrl;
    }

    if (!downloadUrl) {
      return new Response(JSON.stringify({ error: 'Download asset not found' }, null, 2), {
        status: 404,
        headers: {
          'Content-Type': 'application/json; charset=utf-8',
        },
      });
    }

    if (!downloadUrl.endsWith(OFFICIAL_PLUGIN_PACKAGE_SUFFIX)) {
      return new Response(JSON.stringify({ error: 'Plugin package must use .zip.fupkg suffix' }, null, 2), {
        status: 400,
        headers: {
          'Content-Type': 'application/json; charset=utf-8',
        },
      });
    }

    return Response.redirect(downloadUrl, 302);
  } catch (error) {
    return new Response(
      JSON.stringify(
        {
          error: 'Failed to resolve plugin download',
          message: error instanceof Error ? error.message : 'Unknown error',
        },
        null,
        2,
      ),
      {
        status: 502,
        headers: {
          'Content-Type': 'application/json; charset=utf-8',
        },
      },
    );
  }
};
