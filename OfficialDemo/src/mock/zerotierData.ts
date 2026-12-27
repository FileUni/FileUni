export type DemoZeroTierProtocolKind =
  | 'web'
  | 'api'
  | 'web_dav'
  | 's3'
  | 'sftp'
  | 'ftp';

export type DemoZeroTierRuntimeState =
  | 'disabled'
  | 'action_required'
  | 'waiting_config'
  | 'reconnect_pending'
  | 'joining'
  | 'waiting_assigned_ip'
  | 'ready'
  | 'error';

export interface DemoZeroTierExposurePlanItem {
  protocol: DemoZeroTierProtocolKind;
  enabled: boolean;
  supported: boolean;
  target_host: string;
  target_port: number;
  path_hint?: string | null;
  reason?: string | null;
}

export interface DemoZeroTierSupportMatrixItem {
  protocol: DemoZeroTierProtocolKind;
  supported: boolean;
  reason?: string | null;
}

export interface DemoZeroTierRuntimeSnapshot {
  enabled: boolean;
  configured: boolean;
  started: boolean;
  online: boolean;
  joined: boolean;
  runtime_state: DemoZeroTierRuntimeState;
  node_id?: string | null;
  network_id?: string | null;
  assigned_ip?: string | null;
  last_error?: string | null;
  plan: DemoZeroTierExposurePlanItem[];
}

export interface DemoZeroTierGeneratedKeypair {
  identity_public: string;
  identity_secret: string;
  node_id: string;
}

export interface DemoZeroTierState {
  enabled: boolean;
  admin_api_enabled: boolean;
  auto_join: boolean;
  network_id: string;
  identity_public: string;
  identity_secret: string;
  node_id: string | null;
  started: boolean;
  online: boolean;
  joined: boolean;
  assigned_ip: string | null;
  last_error: string | null;
  runtime_state: DemoZeroTierRuntimeState;
  connect_requested_at: number | null;
}

const DISABLED_REASON = 'Target service is disabled in current backend configuration';
const FTP_UNSUPPORTED_REASON = 'FTP requires separate control and data channels; embedded single-port exposure is not supported in the first version';
const DEFAULT_NETWORK_ID = '0000000000000000';
const DEFAULT_TARGET_HOST = 'officialdemo.fileuni.local';

const randomHex = (length: number) => {
  const alphabet = '0123456789abcdef';
  let output = '';
  const bytes = crypto.getRandomValues(new Uint8Array(length));
  for (let index = 0; index < length; index += 1) {
    output += alphabet[bytes[index] % alphabet.length];
  }
  return output;
};

const deriveAssignedIp = (nodeId: string) => {
  const source = nodeId.padEnd(6, '0');
  const octet3 = Number.parseInt(source.slice(0, 2), 16) % 200;
  const octet4 = (Number.parseInt(source.slice(2, 4), 16) % 200) + 20;
  return `10.147.${octet3}.${octet4}`;
};

const hasIdentity = (state: DemoZeroTierState) => {
  return state.identity_public.trim().length > 0 && state.identity_secret.trim().length > 0;
};

const hasNetwork = (state: DemoZeroTierState) => state.network_id.trim().length > 0;

export const buildZeroTierSupportMatrix = (): DemoZeroTierSupportMatrixItem[] => [
  { protocol: 'web', supported: true, reason: null },
  { protocol: 'api', supported: true, reason: null },
  { protocol: 'web_dav', supported: true, reason: null },
  { protocol: 's3', supported: true, reason: null },
  { protocol: 'sftp', supported: true, reason: null },
  { protocol: 'ftp', supported: false, reason: FTP_UNSUPPORTED_REASON },
];

const buildZeroTierPlan = (state: DemoZeroTierState): DemoZeroTierExposurePlanItem[] => {
  const supportByProtocol = new Map(
    buildZeroTierSupportMatrix().map((item) => [item.protocol, item]),
  );
  const inventory: Array<{
    protocol: DemoZeroTierProtocolKind;
    enabled: boolean;
    target_port: number;
    path_hint?: string | null;
  }> = [
    { protocol: 'web', enabled: true, target_port: 443, path_hint: '/' },
    { protocol: 'api', enabled: true, target_port: 443, path_hint: '/api/v1' },
    { protocol: 'web_dav', enabled: false, target_port: 443, path_hint: '/remote.php/dav' },
    { protocol: 's3', enabled: false, target_port: 9000, path_hint: null },
    { protocol: 'sftp', enabled: false, target_port: 2022, path_hint: null },
    { protocol: 'ftp', enabled: false, target_port: 2121, path_hint: null },
  ];

  return inventory.map((item) => {
    const support = supportByProtocol.get(item.protocol);
    const supported = support?.supported ?? false;
    const enabled = state.enabled && supported && item.enabled;
    return {
      protocol: item.protocol,
      enabled,
      supported,
      target_host: DEFAULT_TARGET_HOST,
      target_port: item.target_port,
      path_hint: item.path_hint ?? null,
      reason: !supported ? support?.reason ?? null : enabled ? null : DISABLED_REASON,
    };
  });
};

export const createDefaultZeroTierState = (): DemoZeroTierState => ({
  enabled: true,
  admin_api_enabled: true,
  auto_join: false,
  network_id: DEFAULT_NETWORK_ID,
  identity_public: '',
  identity_secret: '',
  node_id: null,
  started: false,
  online: false,
  joined: false,
  assigned_ip: null,
  last_error: null,
  runtime_state: 'action_required',
  connect_requested_at: null,
});

export const generateDemoZeroTierKeypair = (): DemoZeroTierGeneratedKeypair => {
  const nodeId = randomHex(10);
  return {
    identity_public: `${nodeId}:0:${randomHex(64)}`,
    identity_secret: `${nodeId}:0:${randomHex(64)}:${randomHex(64)}`,
    node_id: nodeId,
  };
};

export const applyGeneratedZeroTierKeypair = (
  state: DemoZeroTierState,
  generated: DemoZeroTierGeneratedKeypair,
) => {
  state.identity_public = generated.identity_public;
  state.identity_secret = generated.identity_secret;
  state.node_id = generated.node_id;
  state.started = false;
  state.online = false;
  state.joined = false;
  state.assigned_ip = null;
  state.connect_requested_at = null;
  state.last_error = null;
  state.runtime_state = state.enabled
    ? hasNetwork(state)
      ? 'reconnect_pending'
      : 'waiting_config'
    : 'disabled';
};

export const syncZeroTierState = (state: DemoZeroTierState) => {
  const identityReady = hasIdentity(state);
  const networkReady = hasNetwork(state);

  if (!state.enabled) {
    state.started = false;
    state.online = false;
    state.joined = false;
    state.assigned_ip = null;
    state.connect_requested_at = null;
    state.runtime_state = 'disabled';
    return;
  }

  if (state.connect_requested_at !== null) {
    const elapsedMs = Date.now() - state.connect_requested_at;
    state.started = true;
    if (elapsedMs < 1200) {
      state.online = false;
      state.joined = false;
      state.assigned_ip = null;
      state.runtime_state = 'joining';
      return;
    }
    if (elapsedMs < 2400) {
      state.online = true;
      state.joined = true;
      state.assigned_ip = null;
      state.runtime_state = 'waiting_assigned_ip';
      return;
    }
    state.online = true;
    state.joined = true;
    state.assigned_ip = deriveAssignedIp(state.node_id ?? randomHex(10));
    state.runtime_state = 'ready';
    state.connect_requested_at = null;
    return;
  }

  if (!identityReady) {
    state.started = false;
    state.online = false;
    state.joined = false;
    state.assigned_ip = null;
    state.runtime_state = 'action_required';
    return;
  }

  if (!networkReady) {
    state.started = false;
    state.online = false;
    state.joined = false;
    state.assigned_ip = null;
    state.runtime_state = 'waiting_config';
    return;
  }

  if (state.runtime_state === 'ready' && state.assigned_ip) {
    state.started = true;
    state.online = true;
    state.joined = true;
    return;
  }

  state.started = false;
  state.online = false;
  state.joined = false;
  state.assigned_ip = null;
  state.runtime_state = 'reconnect_pending';
};

export const startZeroTierConnect = (
  state: DemoZeroTierState,
): { ok: true } | { ok: false; message: string } => {
  syncZeroTierState(state);
  if (!state.enabled) {
    state.last_error = 'ZeroTier embedded module is disabled in the current demo runtime.';
    state.runtime_state = 'disabled';
    return { ok: false, message: state.last_error };
  }
  if (!hasIdentity(state)) {
    state.last_error = 'Generate a demo ZeroTier keypair first, then retry the connection.';
    state.runtime_state = 'action_required';
    return { ok: false, message: state.last_error };
  }
  if (!hasNetwork(state)) {
    state.last_error = 'Configure a ZeroTier network ID before attempting a demo join.';
    state.runtime_state = 'waiting_config';
    return { ok: false, message: state.last_error };
  }

  state.last_error = null;
  state.assigned_ip = null;
  state.started = true;
  state.online = false;
  state.joined = false;
  state.connect_requested_at = Date.now();
  state.runtime_state = 'joining';
  return { ok: true };
};

export const buildZeroTierSnapshot = (
  state: DemoZeroTierState,
): DemoZeroTierRuntimeSnapshot => {
  syncZeroTierState(state);
  return {
    enabled: state.enabled,
    configured: hasIdentity(state) && hasNetwork(state),
    started: state.started,
    online: state.online,
    joined: state.joined,
    runtime_state: state.runtime_state,
    node_id: state.node_id,
    network_id: state.network_id.trim() || null,
    assigned_ip: state.assigned_ip,
    last_error: state.last_error,
    plan: buildZeroTierPlan(state),
  };
};
