import type { Lang } from './routing';
import { toTraditionalChineseDeep } from './core';


export function pickLocalized<T>(map: Record<Lang, T>, lang: Lang): T {
  if (map[lang]) {
    return map[lang];
  }
  if (lang === 'zh-Hant' && map['zh-CN']) {
    return toTraditionalChineseDeep(map['zh-CN'] as Record<string, unknown>) as T;
  }
  return map.en;
}


export function interpolateMessages<T>(value: T, variables: Record<string, string>): T {
  if (typeof value === 'string') {
    return value.replace(/\{\{(.*?)\}\}/g, (_, key) => variables[key.trim()] ?? '') as T;
  }
  if (Array.isArray(value)) {
    return value.map((item) => interpolateMessages(item, variables)) as T;
  }
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.entries(value as Record<string, unknown>).map(([key, entry]) => [key, interpolateMessages(entry, variables)]),
    ) as T;
  }
  return value;
}
