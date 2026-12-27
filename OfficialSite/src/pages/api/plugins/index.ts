import type { APIRoute } from 'astro';
import {
  buildEmptyPluginCatalog,
  fetchPluginCatalogFromUpstream,
  resolvePluginMarketUpstreamBaseUrl,
} from '../../../lib/plugin-market';

export const prerender = false;

function getRuntimeEnv(locals: App.Locals | Record<string, unknown>): Record<string, string | undefined> {
  const runtime = (locals as { runtime?: { env?: Record<string, string | undefined> } }).runtime;
  return runtime?.env ?? {};
}

export const GET: APIRoute = async ({ url, locals }) => {
  const upstreamBaseUrl = resolvePluginMarketUpstreamBaseUrl(getRuntimeEnv(locals));

  try {
    const catalog = upstreamBaseUrl
      ? await fetchPluginCatalogFromUpstream(upstreamBaseUrl)
      : buildEmptyPluginCatalog(url.toString());

    return new Response(JSON.stringify(catalog, null, 2), {
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
        'Cache-Control': 'public, s-maxage=300, must-revalidate',
        'Access-Control-Allow-Origin': '*',
        'Access-Control-Allow-Methods': 'GET, OPTIONS',
        'Access-Control-Allow-Headers': 'Content-Type',
      },
    });
  } catch (error) {
    return new Response(
      JSON.stringify(
        {
          error: 'Failed to fetch plugin catalog',
          message: error instanceof Error ? error.message : 'Unknown error',
          generatedAt: new Date().toISOString(),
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
