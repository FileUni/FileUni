import { buildZeroTierSnapshot, buildZeroTierSupportMatrix, generateDemoZeroTierKeypair, applyGeneratedZeroTierKeypair, startZeroTierConnect } from '../zerotierData';
import { fail, ok } from '../response';
import type { DemoSession } from '../session';

export const handleZeroTierRequest = async (
  pathname: string,
  request: Request,
  session: DemoSession,
): Promise<Response | null> => {
  if (pathname === '/api/v1/admin/zerotier-embedded/status' && request.method === 'GET') {
    return ok(buildZeroTierSnapshot(session.zerotier));
  }

  if (pathname === '/api/v1/admin/zerotier-embedded/support-matrix' && request.method === 'GET') {
    return ok(buildZeroTierSupportMatrix());
  }

  if (pathname === '/api/v1/admin/zerotier-embedded/plan-preview' && request.method === 'GET') {
    return ok(buildZeroTierSnapshot(session.zerotier).plan);
  }

  if (pathname === '/api/v1/admin/zerotier-embedded/keypair/generate' && request.method === 'POST') {
    const generated = generateDemoZeroTierKeypair();
    applyGeneratedZeroTierKeypair(session.zerotier, generated);
    return ok(generated);
  }

  if (
    (pathname === '/api/v1/admin/zerotier-embedded/join'
      || pathname === '/api/v1/admin/zerotier-embedded/reconnect')
    && request.method === 'POST'
  ) {
    const started = startZeroTierConnect(session.zerotier);
    if (!started.ok) {
      return fail(40031, started.message, 'ZEROTIER_CONNECT_FAILED', { status: 400 });
    }
    return ok(buildZeroTierSnapshot(session.zerotier));
  }

  return null;
};
