import { defineMiddleware } from 'astro:middleware';

const CANONICAL_HOST = 'fileuni.com';
const WWW_HOST = `www.${CANONICAL_HOST}`;


export const onRequest = defineMiddleware(async (context, next) => {
  const hostname = context.url.hostname.toLowerCase();
  const pathname = context.url.pathname;
  const isApiRequest = pathname === '/api' || pathname.startsWith('/api/');

  if (hostname === WWW_HOST && !isApiRequest) {


    const redirectUrl = new URL(context.url);
    redirectUrl.hostname = CANONICAL_HOST;
    redirectUrl.protocol = 'https:';
    return context.redirect(redirectUrl.toString(), 301);
  }

  return next();
});
