export function normalizeEtag(value: string | null): string | null {
  if (!value) {
    return null;
  }

  const trimmed = value.trim();
  if (!trimmed) {
    return null;
  }

  if (trimmed.startsWith('W/')) {
    return trimmed.slice(2).trim();
  }

  return trimmed;
}


export function isEtagMatched(ifNoneMatch: string | null, currentEtag: string): boolean {
  const normalizedCurrent = normalizeEtag(currentEtag);
  if (!normalizedCurrent) {
    return false;
  }

  const normalizedIfNoneMatch = normalizeEtag(ifNoneMatch);
  if (!normalizedIfNoneMatch) {
    return false;
  }

  if (normalizedIfNoneMatch === '*') {
    return true;
  }

  return normalizedIfNoneMatch
    .split(',')
    .map((item) => normalizeEtag(item))
    .some((item) => item === normalizedCurrent);
}
