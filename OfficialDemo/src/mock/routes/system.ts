import type { DemoSession } from '../session';
import { buildCapabilities } from '../fixtures';
import { ok } from '../response';

export const handleSystemRequest = (pathname: string, _session: DemoSession): Response | null => {
  if (pathname === '/api/v1/system/backend-capabilities-handshake') {
    return ok(buildCapabilities());
  }

  if (pathname === '/api/v1/system/version') {
    return ok({ version: 'OfficialDemo-0.0.0' });
  }

  if (pathname === '/api/v1/system/os-info') {
    return ok({
      arch: 'x86_64',
      is_mobile: false,
      kernel_version: 'workers',
      logical_cpu_count: 4,
      nixos_hint: false,
      os_type: 'cloudflare-workers',
      os_version: '2026',
      physical_cpu_count: 2,
      suggested_performance_template: 'balanced',
      support_service: false,
      total_memory_bytes: 4 * 1024 * 1024 * 1024,
    });
  }

  return null;
};
