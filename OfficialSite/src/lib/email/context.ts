import { normalizeLocale } from '../../i18n/core';
import type { Lang } from '../../i18n/routing';
import type { EmailContext } from './types';


export function resolveEmailLang(langValue?: string | null): Lang {
  return (normalizeLocale(langValue) as Lang | null) ?? 'en';
}


export function buildEmailContext(request: Request, langValue?: string | null): EmailContext {
  const protocol = request.headers.get('x-forwarded-proto') || 'https';
  const host = request.headers.get('host') || 'fileuni.com';

  return {
    lang: resolveEmailLang(langValue),
    baseUrl: `${protocol}://${host}`,
  };
}
