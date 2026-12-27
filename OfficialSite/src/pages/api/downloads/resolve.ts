import {
  getReleaseCatalog,
  parseReleaseChannel,
  resolveCatalogRelease,
  resolveReleaseAsset,
} from '../../../lib/github-releases';

export const prerender = false;


export async function GET({ url }: { url: URL }): Promise<Response> {
  const kind = url.searchParams.get('kind');
  const os = url.searchParams.get('os');
  const arch = url.searchParams.get('arch');
  const libc = url.searchParams.get('libc') || undefined;
  const channel = parseReleaseChannel(url.searchParams.get('channel'));

  if (!kind || !os || !arch) {
    return new Response('Missing kind, os, or arch query parameter.\n', {
      status: 400,
      headers: {
        'Content-Type': 'text/plain; charset=utf-8',
      },
    });
  }

  const catalog = await getReleaseCatalog();
  const release = resolveCatalogRelease(catalog, channel);
  const resolvedKind = kind === 'gui' ? 'gui' : kind === 'luci-app' ? 'luci-app' : 'cli';
  const resolvedOs =
    os === 'macos' ||
    os === 'windows' ||
    os === 'freebsd' ||
    os === 'android' ||
    os === 'ios' ||
    os === 'openwrt'
      ? os
      : 'linux';
  const asset = resolveReleaseAsset(release, {
    kind: resolvedKind,
    os: resolvedOs,
    arch,
    ...(libc ? { libc } : {}),
    preferredExts:
      resolvedKind === 'luci-app' || resolvedOs === 'openwrt'
        ? ['ipk']
        : resolvedOs === 'windows'
        ? ['exe.zip']
        : resolvedOs === 'linux'
          ? ['zip']
          : resolvedOs === 'macos' || resolvedOs === 'freebsd'
            ? ['tar.xz', 'zip']
          : ['zip'],
  });

  if (!asset) {
    return new Response('No matching asset found.\n', {
      status: 404,
      headers: {
        'Content-Type': 'text/plain; charset=utf-8',
        'Cache-Control': 'public, s-maxage=300, stale-while-revalidate=86400',
        'Access-Control-Allow-Origin': '*',
      },
    });
  }

  return new Response(`${asset.browserDownloadUrl}\n`, {
    headers: {
      'Content-Type': 'text/plain; charset=utf-8',
      'Cache-Control': 'public, s-maxage=300, stale-while-revalidate=86400',
      'Access-Control-Allow-Origin': '*',
    },
  });
}
