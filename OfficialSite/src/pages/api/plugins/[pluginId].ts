import type { APIRoute } from 'astro';
import {
  fetchPluginDetailFromUpstream,
  resolvePluginMarketUpstreamBaseUrl,
} from '../../../lib/plugin-market';

export const prerender = false;

function getRuntimeEnv(locals: App.Locals | Record<string, unknown>): Record<string, string | undefined> {
  const runtime = (locals as { runtime?: { env?: Record<string, string | undefined> } }).runtime;
  return runtime?.env ?? {};
}

export const GET: APIRoute = async ({ params, locals }) => {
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
    return new Response(JSON.stringify({ error: 'Plugin not found' }, null, 2), {
      status: 404,
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
      },
    });
  }

  try {
    const detail = await fetchPluginDetailFromUpstream(upstreamBaseUrl, pluginId);
    return new Response(JSON.stringify(detail, null, 2), {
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
          error: 'Failed to fetch plugin detail',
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
