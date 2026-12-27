import type { Lang } from '../../i18n/routing';

export interface EmailOptions {
  to: string | string[];
  subject: string;
  text?: string;
  html?: string;
  from?: string;
}

export interface EmailResult {
  success: boolean;
  error?: string;
}

export interface EmailContext {
  lang: Lang;
  baseUrl: string;
}
