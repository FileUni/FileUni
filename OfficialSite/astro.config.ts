import { defineConfig } from 'astro/config';
import react from '@astrojs/react';
import tailwindcss from '@tailwindcss/vite';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { SUPPORTED_LOCALES } from '@fileuni/ts-shared/localization';

const localTsSharedRoot = fileURLToPath(new URL('../ts_shared', import.meta.url));
const localTsSharedAlias = existsSync(localTsSharedRoot) ? { '@fileuni/ts-shared': localTsSharedRoot } : {};

export default defineConfig({
  site: 'https://fileuni.com',
  output: 'static',
  integrations: [react()],
  vite: {
    plugins: [tailwindcss()],
    resolve: {
      alias: {
        ...localTsSharedAlias,
      },
    },
    build: {
      chunkSizeWarningLimit: 1200,
    },
  },
  i18n: {
    defaultLocale: 'en',
    locales: [...SUPPORTED_LOCALES],
    routing: {
      prefixDefaultLocale: false,
    },
  },
});
