import { getCollection, type CollectionEntry } from 'astro:content';
import type { Lang } from '../i18n/routing';
import { SUPPORTED_LANGS } from '../i18n/routing';

export type DocEntry = CollectionEntry<'docs'>;

export const DOC_SLUGS = [
  'index',
  'quickstart',
  'system-requirements',
  'install-native',
  'install-docker',
  'install-service',
  'file-management',
  'storage-config',
  'nextcloud-compatibility',
  'get-admin-passwd',
  'external-dependencies',
] as const;

export function docLang(entry: DocEntry): Lang {
  const first = entry.id.split('/')[0];
  return (SUPPORTED_LANGS as readonly string[]).includes(first) ? (first as Lang) : 'en';
}

export function docSlug(entry: DocEntry): string {
  const parts = entry.id.split('/');
  return parts.length > 1 ? parts.slice(1).join('/') : parts[0];
}

export function docsHomePath(lang: Lang): string {
  return lang === 'en' ? '/docs/' : `/${lang}/docs/`;
}

export function docPath(lang: Lang, slug: string): string {
  if (slug === 'index') return docsHomePath(lang);
  return lang === 'en' ? `/docs/${slug}/` : `/${lang}/docs/${slug}/`;
}

export async function getDocsForLang(lang: Lang): Promise<DocEntry[]> {
  const all = await getCollection('docs');
  const bySlug = new Map<string, DocEntry>();
  for (const entry of all) {
    if (docLang(entry) === lang) bySlug.set(docSlug(entry), entry);
  }
  return DOC_SLUGS.map((slug) => bySlug.get(slug)).filter((entry): entry is DocEntry => Boolean(entry));
}

export async function getDoc(lang: Lang, slug: string): Promise<DocEntry | undefined> {
  const docs = await getDocsForLang(lang);
  return docs.find((entry) => docSlug(entry) === slug);
}
