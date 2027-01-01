import { isClientScene } from "@/platform/runtime.ts";

const STORAGE_KEY = "fileuni-backend-servers";

interface BackendServersState {
  current: string;
  servers: string[];
}

const readState = (): BackendServersState => {
  if (typeof window === "undefined") {
    return { current: "", servers: [] };
  }
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) {
      return { current: "", servers: [] };
    }
    const parsed = JSON.parse(raw) as Partial<BackendServersState>;
    const servers = Array.isArray(parsed.servers)
      ? parsed.servers.filter((item): item is string => typeof item === "string" && item.length > 0)
      : [];
    const current = typeof parsed.current === "string" ? parsed.current : "";
    return { current, servers };
  } catch {
    return { current: "", servers: [] };
  }
};

const writeState = (state: BackendServersState) => {
  if (typeof window === "undefined") {
    return;
  }
  window.localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
};

export const normalizeBackendUrl = (input: string): string => {
  const trimmed = input.trim().replace(/\/+$/, "");
  if (!trimmed) {
    return "";
  }
  const withScheme = /^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(trimmed) ? trimmed : `http://${trimmed}`;
  const url = new URL(withScheme);
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    throw new Error("Backend address must start with http:// or https://");
  }
  const path = url.pathname.replace(/\/+$/, "");
  return `${url.origin}${path === "/" ? "" : path}`;
};

export const getSavedBackendServers = (): string[] => readState().servers;

export const getCurrentBackendUrl = (): string => readState().current;

export const getBackendBaseUrl = (): string => {
  if (!isClientScene()) {
    return "";
  }
  return readState().current;
};

export const backendUrl = (path: string): string => `${getBackendBaseUrl()}${path}`;

export const setCurrentBackendUrl = (input: string): string => {
  const normalized = normalizeBackendUrl(input);
  const state = readState();
  const servers = normalized && !state.servers.includes(normalized)
    ? [...state.servers, normalized]
    : state.servers;
  writeState({ current: normalized, servers });
  return normalized;
};

export const removeSavedBackendServer = (url: string) => {
  const state = readState();
  writeState({
    current: state.current === url ? "" : state.current,
    servers: state.servers.filter((item) => item !== url),
  });
};

export interface BackendProbeResult {
  ok: boolean;
  version?: string;
  detail?: string;
}

export const probeBackend = async (input: string): Promise<BackendProbeResult> => {
  let normalized: string;
  try {
    normalized = normalizeBackendUrl(input);
  } catch (error) {
    return { ok: false, detail: error instanceof Error ? error.message : String(error) };
  }
  if (!normalized) {
    return { ok: false, detail: "Backend address is empty" };
  }
  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), 8000);
  try {
    const response = await fetch(`${normalized}/api/v1/system/version`, {
      signal: controller.signal,
    });
    const parsed = (await response.json().catch(() => null)) as
      | { success?: boolean; data?: { version?: string } }
      | null;
    if (response.ok && parsed?.success && parsed.data?.version) {
      return { ok: true, version: parsed.data.version };
    }
    return { ok: false, detail: `HTTP ${response.status}` };
  } catch (error) {
    return { ok: false, detail: error instanceof Error ? error.message : String(error) };
  } finally {
    window.clearTimeout(timer);
  }
};
