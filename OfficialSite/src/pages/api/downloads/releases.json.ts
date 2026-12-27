import { buildPublicReleaseCatalog, getReleaseCatalog } from '../../../lib/github-releases';

export const prerender = false;


export async function GET(context: any): Promise<Response> {
  const url = context.url;
  const env = context.locals?.runtime?.env || {};
  const token = env.GITHUB_TOKEN;

  try {
    const catalog = await getReleaseCatalog(token);
    const publicCatalog = buildPublicReleaseCatalog(catalog, url.toString());

    return new Response(JSON.stringify(publicCatalog, null, 2), {
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
        'Cache-Control': 'public, s-maxage=300, must-revalidate',
        'Access-Control-Allow-Origin': '*',
        'Access-Control-Allow-Methods': 'GET, OPTIONS',
        'Access-Control-Allow-Headers': 'Content-Type',
      },
    });
  } catch (err: any) {
    return new Response(JSON.stringify({
      error: 'Failed to fetch releases',
      message: err.message,
      hasToken: !!token,
      generatedAt: new Date().toISOString()
    }, null, 2), {
      status: 500,
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
        'Access-Control-Allow-Origin': '*',
      }
    });
  }
}
