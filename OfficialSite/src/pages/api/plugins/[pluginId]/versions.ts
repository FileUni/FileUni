import type { APIRoute } from 'astro';
import {
  buildEmptyPluginVersions,
  fetchPluginVersionsFromUpstream,
  resolvePluginMarketUpstreamBaseUrl,
} from '../../../../lib/plugin-market';

export const prerender = false;

function getRuntimeEnv(locals: App.Locals | Record<string, unknown>): Record<string, string | undefined> {
  const runtime = (locals as { runtime?: { env?: Record<string, string | undefined> } }).runtime;
  return runtime?.env ?? {};
}

export const GET: APIRoute = async ({ params, url, locals }) => {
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

  try {
    const versions = upstreamBaseUrl
      ? await fetchPluginVersionsFromUpstream(upstreamBaseUrl, pluginId)
      : buildEmptyPluginVersions(pluginId, url.toString());

    return new Response(JSON.stringify(versions, null, 2), {
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
        'Cache-Control': 'public, s-maxage=300, must-revalidate',
        'Access-Control-Allow-Origin': '*',
      },
    });
  } catch (error) {
    return new Response(
      JSON.stringify(
        {
          error: 'Failed to fetch plugin versions',
          message: error instanceof Error ? error.message : 'Unknown error',
        },
        null,
        2,
      ),
      {
        status: 502,
        headers: {
          'Content-Type': 'application/json; charset=utf-8',
          'Access-Control-Allow-Origin': '*',
        },
      },
    );
  }
};
