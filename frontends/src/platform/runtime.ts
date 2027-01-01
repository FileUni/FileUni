export type UiRuntime = "web" | "tauri";

const CLIENT_SCENE_KEY = "fileuni-client-scene";

const hasTauriGlobals = (): boolean => {
  if (typeof window === "undefined") {
    return false;
  }

  const w = window as unknown as Record<string, unknown>;


  return Boolean(
    w['__TAURI__'] ||
      w['__TAURI_INTERNALS__'] ||
      w['__TAURI_IPC__'] ||
      w['__TAURI_METADATA__']
  );
};

export const detectUiRuntime = (): UiRuntime => {
  return hasTauriGlobals() ? "tauri" : "web";
};

export const isTauriRuntime = (): boolean => detectUiRuntime() === "tauri";

export const isClientScene = (): boolean => {
  if (typeof window === "undefined") {
    return false;
  }
  const w = window as unknown as Record<string, unknown>;
  if (w['__FILEUNI_CLIENT__']) {
    return true;
  }
  const hashParams = new URLSearchParams(window.location.hash.slice(1));
  const searchParams = new URLSearchParams(window.location.search);
  if (hashParams.get("client") === "1" || searchParams.get("client") === "1") {
    window.localStorage.setItem(CLIENT_SCENE_KEY, "1");
    return true;
  }
  return window.localStorage.getItem(CLIENT_SCENE_KEY) === "1";
};
