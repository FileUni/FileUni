const GITHUB_RELEASES_API_URL =
  'https://api.github.com/repos/FileUni/FileUni/releases?per_page=20';

const RELEASES_PAGE_URL = 'https://github.com/FileUni/FileUni/releases';
const RELEASE_CACHE_TTL_MS = 5 * 60 * 1000;
const PRERELEASE_MARKER_PATTERN = /(?:^|[-._])(alpha|beta|rc|pre|preview)(?:[-._]?\d*)?(?:$|[-._])/i;
const DOCKER_HUB_TAGS_API_URL = 'https://hub.docker.com/v2/repositories/fileuni/fileuni/tags/?page_size=20';

type ReleaseChannel = 'stable' | 'prerelease' | 'auto';
type DownloadKind = 'cli' | 'gui' | 'luci-app';
type DownloadOs = 'linux' | 'macos' | 'windows' | 'freebsd' | 'android' | 'ios' | 'openwrt' | 'ikuai';

interface DockerHubTag {
  name: string;
  last_updated: string;
  tag_last_pushed: string;
  images: Array<{
    architecture: string;
    os: string;
    size: number;
  }>;
}

export interface DockerImageSummary {
  tag: string;
  lastUpdated: string;
  architectures: string[];
  size: number;
}

interface GitHubReleaseAsset {
  name: string;
  browser_download_url: string;
  content_type: string;
  size: number;
  download_count: number;
}

interface GitHubRelease {
  tag_name: string;
  name: string | null;
  html_url: string;
  prerelease: boolean;
  draft: boolean;
  published_at: string | null;
  assets: GitHubReleaseAsset[];
}

export interface ReleaseAssetSummary {
  name: string;
  browserDownloadUrl: string;
  contentType: string;
  size: number;
  downloadCount: number;
}

export interface DownloadTargetSpec {
  id: string;
  kind: DownloadKind;
  os: DownloadOs;
  arch: string;
  libc?: string;
  preferredExts: string[];
}

export interface ReleaseSummary {
  version: string;
  tagName: string;
  title: string;
  htmlUrl: string;
  publishedAt: string | null;
  channel: Exclude<ReleaseChannel, 'auto'>;
  assets: ReleaseAssetSummary[];
  targets: Record<string, ReleaseAssetSummary | null>;
  targetAssets: Record<string, ReleaseAssetSummary[]>;
}

export interface ReleaseCatalog {
  generatedAt: string;
  releasesUrl: string;
  recommendedChannel: Exclude<ReleaseChannel, 'auto'> | null;
  stable: ReleaseSummary | null;
  prerelease: ReleaseSummary | null;
  releases: ReleaseSummary[];
  dockerImages: DockerImageSummary[];
  rawGitHubReleases: GitHubRelease[];
}

export interface PublicReleaseCatalog extends ReleaseCatalog {
  schemaVersion: number;
  jsonUrl: string;
  channels: {
    stable: ReleaseSummary | null;
    prerelease: ReleaseSummary | null;
  };
  channelVersions: Record<'stable' | 'prerelease' | 'recommended', string>;
  targetAssetUrls: Record<string, string>;
  targetAssetUrlsById: Record<string, string>;
  dockerImages: DockerImageSummary[];
  releases: ReleaseSummary[];
  rawGitHubReleases: GitHubRelease[];
}

interface ResolveSpec {
  kind: DownloadKind;
  os: DownloadOs;
  arch: string;
  libc?: string;
  preferredExts?: string[];
}

const DOWNLOAD_TARGET_SPECS: DownloadTargetSpec[] = [
  {
    id: 'desktop-windows-x64',
    kind: 'gui',
    os: 'windows',
    arch: 'x86_64',
    libc: 'msvc',
    preferredExts: ['exe.zip'],
  },
  {
    id: 'desktop-macos-arm64',
    kind: 'gui',
    os: 'macos',
    arch: 'aarch64',
    libc: 'darwin',
    preferredExts: ['dmg'],
  },
  {
    id: 'desktop-macos-x64',
    kind: 'gui',
    os: 'macos',
    arch: 'x86_64',
    libc: 'darwin',
    preferredExts: ['dmg'],
  },
  {
    id: 'desktop-linux-x64',
    kind: 'gui',
    os: 'linux',
    arch: 'x86_64',
    libc: 'gnu',
    preferredExts: ['AppImage'],
  },
  {
    id: 'desktop-linux-arm64',
    kind: 'gui',
    os: 'linux',
    arch: 'aarch64',
    libc: 'gnu',
    preferredExts: ['AppImage'],
  },
  {
    id: 'cli-linux-x64',
    kind: 'cli',
    os: 'linux',
    arch: 'x86_64',
    libc: 'gnu',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-x64-musl',
    kind: 'cli',
    os: 'linux',
    arch: 'x86_64',
    libc: 'musl',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-arm64',
    kind: 'cli',
    os: 'linux',
    arch: 'aarch64',
    libc: 'gnu',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-arm64-musl',
    kind: 'cli',
    os: 'linux',
    arch: 'aarch64',
    libc: 'musl',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-x86-gnu',
    kind: 'cli',
    os: 'linux',
    arch: 'i686',
    libc: 'gnu',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-x86-musl',
    kind: 'cli',
    os: 'linux',
    arch: 'i686',
    libc: 'musl',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-arm-gnu',
    kind: 'cli',
    os: 'linux',
    arch: 'arm',
    libc: 'gnu',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-armv7-musl',
    kind: 'cli',
    os: 'linux',
    arch: 'armv7',
    libc: 'musl',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-riscv64gc-gnu',
    kind: 'cli',
    os: 'linux',
    arch: 'riscv64gc',
    libc: 'gnu',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-powerpc64le-gnu',
    kind: 'cli',
    os: 'linux',
    arch: 'powerpc64le',
    libc: 'gnu',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-linux-pve-ct-debian',
    kind: 'cli',
    os: 'linux',
    arch: 'x86_64',
    libc: 'pve-ct-by-debian',
    preferredExts: ['tar.zst'],
  },
  {
    id: 'cli-macos-arm64',
    kind: 'cli',
    os: 'macos',
    arch: 'aarch64',
    libc: 'darwin',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-macos-x64',
    kind: 'cli',
    os: 'macos',
    arch: 'x86_64',
    libc: 'darwin',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-freebsd-x64',
    kind: 'cli',
    os: 'freebsd',
    arch: 'x86_64',
    libc: 'freebsd',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-openwrt-x64',
    kind: 'cli',
    os: 'openwrt',
    arch: 'x86_64',
    libc: 'musl',
    preferredExts: ['ipk'],
  },
  {
    id: 'cli-openwrt-arm64',
    kind: 'cli',
    os: 'openwrt',
    arch: 'aarch64',
    libc: 'musl',
    preferredExts: ['ipk'],
  },
  {
    id: 'cli-openwrt-x86',
    kind: 'cli',
    os: 'openwrt',
    arch: 'i686',
    libc: 'musl',
    preferredExts: ['ipk'],
  },
  {
    id: 'cli-openwrt-armv7',
    kind: 'cli',
    os: 'openwrt',
    arch: 'armv7',
    libc: 'musl',
    preferredExts: ['ipk'],
  },
  {
    id: 'luci-openwrt-all',
    kind: 'luci-app',
    os: 'openwrt',
    arch: 'all',
    libc: 'luci',
    preferredExts: ['ipk'],
  },
  {
    id: 'cli-ikuai-x64',
    kind: 'cli',
    os: 'ikuai',
    arch: 'x86_64',
    libc: 'ipkg',
    preferredExts: ['ipkg'],
  },
  {
    id: 'cli-ikuai-arm64',
    kind: 'cli',
    os: 'ikuai',
    arch: 'aarch64',
    libc: 'ipkg',
    preferredExts: ['ipkg'],
  },
  {
    id: 'cli-ikuai-x86',
    kind: 'cli',
    os: 'ikuai',
    arch: 'i686',
    libc: 'ipkg',
    preferredExts: ['ipkg'],
  },
  {
    id: 'cli-ikuai-armv7',
    kind: 'cli',
    os: 'ikuai',
    arch: 'armv7',
    libc: 'ipkg',
    preferredExts: ['ipkg'],
  },
  {
    id: 'cli-windows-x64',
    kind: 'cli',
    os: 'windows',
    arch: 'x86_64',
    libc: 'msvc',
    preferredExts: ['exe.zip'],
  },
  {
    id: 'cli-windows-x86',
    kind: 'cli',
    os: 'windows',
    arch: 'i686',
    libc: 'msvc',
    preferredExts: ['exe.zip'],
  },
  {
    id: 'cli-android-arm64',
    kind: 'cli',
    os: 'android',
    arch: 'aarch64',
    libc: 'cli',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-android-armv7',
    kind: 'cli',
    os: 'android',
    arch: 'armv7',
    libc: 'cli',
    preferredExts: ['zip'],
  },
  {
    id: 'cli-android-x64',
    kind: 'cli',
    os: 'android',
    arch: 'x86_64',
    libc: 'cli',
    preferredExts: ['zip'],
  },
  {
    id: 'app-android-arm64',
    kind: 'gui',
    os: 'android',
    arch: 'aarch64',
    libc: 'app',
    preferredExts: ['apk'],
  },
  {
    id: 'app-android-x64',
    kind: 'gui',
    os: 'android',
    arch: 'x86_64',
    libc: 'app',
    preferredExts: ['apk'],
  },
  {
    id: 'app-android-armv7',
    kind: 'gui',
    os: 'android',
    arch: 'armv7',
    libc: 'app',
    preferredExts: ['apk'],
  },
  {
    id: 'app-ios-arm64',
    kind: 'gui',
    os: 'ios',
    arch: 'aarch64',
    libc: 'app',
    preferredExts: ['ipa'],
  },
];

let cachedCatalog: ReleaseCatalog | null = null;
let cachedAt = 0;


function looksLikePrerelease(value: string | null | undefined): boolean {
  if (!value) {
    return false;
  }

  return PRERELEASE_MARKER_PATTERN.test(value);
}


function classifyReleaseChannel(release: GitHubRelease): Exclude<ReleaseChannel, 'auto'> {
  if (release.prerelease || looksLikePrerelease(release.tag_name) || looksLikePrerelease(release.name)) {
    return 'prerelease';
  }

  return 'stable';
}


function summarizeAsset(asset: GitHubReleaseAsset): ReleaseAssetSummary {
  return {
    name: asset.name,
    browserDownloadUrl: asset.browser_download_url,
    contentType: asset.content_type,
    size: asset.size,
    downloadCount: asset.download_count,
  };
}


function releaseVersionFromTag(tagName: string): string {
  return tagName.replace(/^FileUni-v/i, '').replace(/^v/i, '');
}


function buildAssetPrefixes(spec: ResolveSpec): string[] {
  const assetArch = spec.arch === 'i686' ? 'x86_32' : spec.arch;
  let platformPart: string;
  let fallbackPlatformPart: string | null = null;

  if (spec.os === 'linux') {
    platformPart = `linux-${spec.libc || 'gnu'}`;
  } else if (spec.os === 'macos') {
    platformPart = 'macos-darwin';
  } else if (spec.os === 'windows') {
    platformPart = 'windows-msvc';
  } else if (spec.os === 'android') {
    platformPart = `android-${spec.libc || 'app'}`;
  } else if (spec.os === 'ios') {
    platformPart = `ios-${spec.libc || 'app'}`;
  } else if (spec.os === 'freebsd') {
    platformPart = 'freebsd-freebsd';
  } else if (spec.os === 'openwrt') {
    if (spec.kind === 'luci-app') {
      platformPart = 'openwrt-luci';
    } else {
      platformPart = 'openwrt-musl';
      fallbackPlatformPart = 'linux-musl';
    }
  } else if (spec.os === 'ikuai') {
    platformPart = 'ikuai-ipkg';
  } else {
    platformPart = spec.os;
  }

  const prefixes = [`FileUni-${spec.kind}-${assetArch}-${platformPart}`];
  if (fallbackPlatformPart) {
    prefixes.push(`FileUni-${spec.kind}-${assetArch}-${fallbackPlatformPart}`);
  }

  return prefixes;
}


function isPreferredAssetName(name: string, preferredExts: string[]): boolean {

  return preferredExts.some((ext) => name.endsWith(`.${ext}`));
}


function selectBestAsset(
  assets: ReleaseAssetSummary[],
  spec: ResolveSpec,
): ReleaseAssetSummary | null {
  const preferredExts = spec.preferredExts || [];
  const prefixes = buildAssetPrefixes(spec);
  const matchingAssets = assets.filter((asset) => prefixes.some((prefix) => asset.name.startsWith(prefix)));

  if (matchingAssets.length === 0) {
    return null;
  }

  const nonUpxAssets = matchingAssets.filter((asset) => !asset.name.includes('.upx.'));
  const preferredPool = nonUpxAssets.length > 0 ? nonUpxAssets : matchingAssets;

  const preferredByExt = preferredPool.find((asset) => isPreferredAssetName(asset.name, preferredExts));
  if (preferredByExt) {
    return preferredByExt;
  }

  const fallbackByExt = matchingAssets.find((asset) => isPreferredAssetName(asset.name, preferredExts));
  if (fallbackByExt) {
    return fallbackByExt;
  }

  return preferredPool[0] || matchingAssets[0] || null;
}


function normalizeRelease(
  release: GitHubRelease,
  channel: Exclude<ReleaseChannel, 'auto'>,
): ReleaseSummary {
  const assets = release.assets.map(summarizeAsset);

  const targets: Record<string, ReleaseAssetSummary | null> = {};
  const targetAssets: Record<string, ReleaseAssetSummary[]> = {};

  for (const spec of DOWNLOAD_TARGET_SPECS) {
    targets[spec.id] = selectBestAsset(assets, spec);

    const prefixes = buildAssetPrefixes(spec);
    targetAssets[spec.id] = assets.filter((asset) => prefixes.some((prefix) => asset.name.startsWith(prefix)));
  }

  return {
    version: releaseVersionFromTag(release.tag_name),
    tagName: release.tag_name,
    title: release.name || release.tag_name,
    htmlUrl: release.html_url,
    publishedAt: release.published_at,
    channel,
    assets,
    targets,
    targetAssets,
  };
}


async function fetchGitHubReleases(token?: string): Promise<GitHubRelease[]> {
  const headers: Record<string, string> = {
    Accept: 'application/vnd.github+json',
    'User-Agent': 'fileuni-website',
  };

  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }

  const response = await fetch(GITHUB_RELEASES_API_URL, { headers });

  if (!response.ok) {
    const errorBody = await response.text().catch(() => 'No error body');
    throw new Error(`GitHub API error (${response.status}): ${errorBody}`);
  }

  const releases = (await response.json()) as GitHubRelease[];
  return releases;
}


async function fetchDockerHubTags(): Promise<DockerImageSummary[]> {
  try {
    const response = await fetch(DOCKER_HUB_TAGS_API_URL);
    if (!response.ok) return [];

    const data = await response.json() as { results: DockerHubTag[] };
    return data.results.map(tag => ({
      tag: tag.name,
      lastUpdated: tag.tag_last_pushed || tag.last_updated,
      architectures: tag.images.map(img => img.architecture),
      size: tag.images.reduce((acc, img) => acc + img.size, 0),
    }));
  } catch (e) {
    console.error('fetchDockerHubTags failed:', e);
    return [];
  }
}


function buildCatalog(releases: GitHubRelease[], dockerImages: DockerImageSummary[]): ReleaseCatalog {
  const allSummaries = releases.map((release) => {
    const channel = classifyReleaseChannel(release);
    return normalizeRelease(release, channel);
  });


  const stable = allSummaries.find(r => r.channel === 'stable') || null;


  let prerelease = allSummaries.find(r => {
    if (r.channel !== 'prerelease') return false;
    const fulfilledCount = Object.values(r.targets).filter(t => t !== null).length;
    return fulfilledCount >= 15;
  }) || null;


  if (!prerelease) {
    prerelease = allSummaries.find(r => r.channel === 'prerelease') || null;
  }

  return {
    generatedAt: new Date().toISOString(),
    releasesUrl: RELEASES_PAGE_URL,
    recommendedChannel: stable ? 'stable' : prerelease ? 'prerelease' : null,
    stable,
    prerelease,
    releases: allSummaries,
    dockerImages,
    rawGitHubReleases: releases,
  };
}


export async function getReleaseCatalog(token?: string): Promise<ReleaseCatalog> {
  if (cachedCatalog && Date.now() - cachedAt < RELEASE_CACHE_TTL_MS) {
    return cachedCatalog;
  }

  try {
    const [releases, dockerImages] = await Promise.all([
      fetchGitHubReleases(token),
      fetchDockerHubTags()
    ]);
    const catalog = buildCatalog(releases, dockerImages);
    cachedCatalog = catalog;
    cachedAt = Date.now();
    return catalog;
  } catch (err) {
    console.error('getReleaseCatalog failed:', err);
    if (cachedCatalog) {
      return cachedCatalog;
    }
    throw err;
  }
}


export function resolveCatalogRelease(
  catalog: ReleaseCatalog,
  channel: ReleaseChannel,
): ReleaseSummary | null {
  if (channel === 'stable') {
    return catalog.stable;
  }

  if (channel === 'prerelease') {
    return catalog.prerelease;
  }

  return catalog.stable || catalog.prerelease;
}


export function resolveReleaseAsset(
  release: ReleaseSummary | null,
  spec: ResolveSpec,
): ReleaseAssetSummary | null {
  if (!release) {
    return null;
  }

  return selectBestAsset(release.assets, spec);
}


export function parseReleaseChannel(value: string | null): ReleaseChannel {
  if (value === 'stable') {
    return 'stable';
  }

  if (value === 'pre' || value === 'prerelease') {
    return 'prerelease';
  }

  return 'auto';
}


export function getDownloadTargetSpecs(): DownloadTargetSpec[] {
  return DOWNLOAD_TARGET_SPECS;
}


function buildTargetAssetKey(spec: DownloadTargetSpec, channel: 'stable' | 'prerelease' | 'recommended'): string {
  const parts = [spec.kind, spec.os, spec.arch];
  if (spec.libc) {
    parts.push(spec.libc);
  }

  return `${parts.join('-')}.${channel}`;
}


function buildTargetAssetIdKey(spec: DownloadTargetSpec, channel: 'stable' | 'prerelease' | 'recommended'): string {
  return `${spec.id}.${channel}`;
}


export function buildPublicReleaseCatalog(catalog: ReleaseCatalog, jsonUrl: string): PublicReleaseCatalog {
  const targetAssetUrls = Object.fromEntries(
    DOWNLOAD_TARGET_SPECS.flatMap((spec) => {
      const stableAsset = catalog.stable?.targets[spec.id] || null;
      const prereleaseAsset = catalog.prerelease?.targets[spec.id] || null;
      const recommendedAsset =
        catalog.recommendedChannel === 'stable'
          ? stableAsset
          : catalog.recommendedChannel === 'prerelease'
            ? prereleaseAsset
            : null;

      return [
        [buildTargetAssetKey(spec, 'stable'), stableAsset?.browserDownloadUrl || ''],
        [buildTargetAssetKey(spec, 'prerelease'), prereleaseAsset?.browserDownloadUrl || ''],
        [buildTargetAssetKey(spec, 'recommended'), recommendedAsset?.browserDownloadUrl || ''],
      ];
    }),
  ) as Record<string, string>;

  const targetAssetUrlsById = Object.fromEntries(
    DOWNLOAD_TARGET_SPECS.flatMap((spec) => {
      const stableAsset = catalog.stable?.targets[spec.id] || null;
      const prereleaseAsset = catalog.prerelease?.targets[spec.id] || null;
      const recommendedAsset =
        catalog.recommendedChannel === 'stable'
          ? stableAsset
          : catalog.recommendedChannel === 'prerelease'
            ? prereleaseAsset
            : null;

      return [
        [buildTargetAssetIdKey(spec, 'stable'), stableAsset?.browserDownloadUrl || ''],
        [buildTargetAssetIdKey(spec, 'prerelease'), prereleaseAsset?.browserDownloadUrl || ''],
        [buildTargetAssetIdKey(spec, 'recommended'), recommendedAsset?.browserDownloadUrl || ''],
      ];
    }),
  ) as Record<string, string>;

  return {
    ...catalog,
    schemaVersion: 2,
    jsonUrl,
    channels: {
      stable: catalog.stable,
      prerelease: catalog.prerelease,
    },
    channelVersions: {
      stable: catalog.stable?.version || '',
      prerelease: catalog.prerelease?.version || '',
      recommended:
        catalog.recommendedChannel === 'stable'
          ? catalog.stable?.version || ''
          : catalog.recommendedChannel === 'prerelease'
            ? catalog.prerelease?.version || ''
            : '',
    },
    targetAssetUrls,
    targetAssetUrlsById,
    dockerImages: catalog.dockerImages,
    releases: catalog.releases,
    rawGitHubReleases: catalog.rawGitHubReleases,
  };
}


export async function getPublicReleaseCatalog(jsonUrl: string, token?: string): Promise<PublicReleaseCatalog> {
  const catalog = await getReleaseCatalog(token);
  return buildPublicReleaseCatalog(catalog, jsonUrl);
}
