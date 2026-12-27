import { defineConfig } from 'astro/config';
import react from '@astrojs/react';
import cloudflare from '@astrojs/cloudflare';
import tailwindcss from '@tailwindcss/vite';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { SUPPORTED_LOCALES } from '@fileuni/ts-shared/localization';


const reactIncludes = [
  'react',
  'react/jsx-runtime',
  'react/jsx-dev-runtime',
  'react-dom',
  'react-dom/client',
  'react-dom/server.edge',
  'lucide-react',
];


const ssrIncludes = [
  ...reactIncludes,
  'cookie',
  'cssesc',
  '@noble/curves',
  'clsx',
  'tailwind-merge',
  'zod',
];

const localTsSharedRoot = fileURLToPath(new URL('../ts_shared', import.meta.url));
const localTsSharedAlias = existsSync(localTsSharedRoot) ? { '@fileuni/ts-shared': localTsSharedRoot } : {};


export default defineConfig({
  site: 'https://fileuni.com',
  output: 'static',
  session: {
    driver: 'null',
  },
  adapter: cloudflare({
    imageService: 'passthrough',
    platformProxy: {
      enabled: true,
    },
  }),
  integrations: [react()],
  vite: {
    plugins: [tailwindcss()],
    ssr: {


      noExternal: true,


      optimizeDeps: {
        include: ssrIncludes,
      },
    },
    resolve: {
      alias: {


        'react-dom/server': 'react-dom/server.edge',
        ...localTsSharedAlias,
      },


      conditions: ['worker', 'workerd', 'browser', 'import', 'module', 'default'],
    },
    optimizeDeps: {


      include: reactIncludes,


      esbuildOptions: {
        define: {
          global: 'globalThis',
        },
      },
    },
    define: {


      'process.env.NODE_ENV': JSON.stringify('development'),


      global: 'globalThis',
    },
    build: {
      chunkSizeWarningLimit: 1200,
      rollupOptions: {
        output: {


          banner: `if (typeof MessageChannel === 'undefined') { globalThis.MessageChannel = class MessageChannel { constructor() { this.port1 = { onmessage: null, postMessage() {}, close() {}, start() {} }; this.port2 = { onmessage: null, postMessage() {}, close() {}, start() {} }; } }; }`,
        },
      },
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
