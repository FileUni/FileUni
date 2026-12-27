export const prerender = false;

import type { APIRoute } from 'astro';
import { getCookieDomain } from '../../../i18n/preferences';


export const POST: APIRoute = async ({ request, cookies }) => {
  const domain = getCookieDomain(new URL(request.url).hostname);
  cookies.delete('auth_token', {
    ...(domain ? { domain } : {}),
    path: '/',
  });
  return new Response(JSON.stringify({ message: "Logged out successfully" }), { status: 200 });
};
