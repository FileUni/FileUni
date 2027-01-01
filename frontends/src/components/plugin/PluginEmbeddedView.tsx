import React from 'react';
import { useTranslation } from 'react-i18next';
import { useResolvedTheme } from '@/hooks/useResolvedTheme';
import { resolveLocalePreference } from '@/i18n/core';
import {
  applyPluginHostContextQuery,
  currentPluginHostContext,
  isPluginHostContextRequest,
  postPluginHostContext,
  type PluginHostContext,
} from '@/lib/plugin-host-context';
import {
  buildPluginMountContext,
  loadPluginMountModule,
  normalizePluginMountHandle,
  shouldMountOfficialPlugin,
  type PluginMountContext,
  type PluginMountHandle,
  type PluginUiManifestInfo,
} from '@/lib/plugin-mount';
import { useAuthStore } from '@/stores/auth';
import { useLanguageStore } from '@/stores/language';
import { useNavigationStore } from '@/stores/navigation';
import { backendUrl } from "@/lib/backendConfig.ts";

const CORE_PLUGIN_PARAMS = new Set(['mod', 'page', 'plugin_id', 'plugin_route']);

type MountPhase = 'checking' | 'iframe' | 'mounting' | 'mounted' | 'mount-error';

export const PluginEmbeddedView: React.FC = () => {
  const { t } = useTranslation();
  const { params } = useNavigationStore();
  const pluginId = params['plugin_id'] ?? '';
  const pluginRoute = params['plugin_route'] ?? '';
  const resolvedTheme = useResolvedTheme();
  const { language } = useLanguageStore();
  const token = useAuthStore((s) => s.currentUserData?.access_token);
  const iframeRef = React.useRef<HTMLIFrameElement | null>(null);
  const mountContainerRef = React.useRef<HTMLDivElement | null>(null);
  const mountHandleRef = React.useRef<PluginMountHandle | null>(null);
  const mountedPluginIdRef = React.useRef<string>('');
  const lastMountContextRef = React.useRef<string>('');
  const tokenRef = React.useRef(token);
  tokenRef.current = token;
  const [phase, setPhase] = React.useState<MountPhase>('checking');
  const [mountError, setMountError] = React.useState<string>('');
  const [manifestInfo, setManifestInfo] = React.useState<PluginUiManifestInfo | null>(null);
  const [fallbackToIframe, setFallbackToIframe] = React.useState(false);

  const hostContext = React.useMemo<PluginHostContext>(
    () => ({
      theme: resolvedTheme,
      locale: resolveLocalePreference(language, navigator.language, navigator.languages),
    }),
    [language, resolvedTheme],
  );
  const hostContextRef = React.useRef(hostContext);
  hostContextRef.current = hostContext;

  const mountContext = React.useMemo<PluginMountContext>(
    () =>
      buildPluginMountContext({
        theme: hostContext.theme,
        locale: hostContext.locale,
        pluginId,
        authToken: token ?? '',
      }),
    [hostContext, pluginId, token],
  );
  const mountContextRef = React.useRef(mountContext);
  mountContextRef.current = mountContext;

  const src = React.useMemo(() => {
    if (!pluginId) return '';
    const [rawRoutePath, rawRouteQuery = ''] = pluginRoute.split('?', 2);
    const suffix = rawRoutePath ? rawRoutePath.replace(/^\//, '') : '';
    const query = new URLSearchParams(rawRouteQuery);

    for (const [key, value] of Object.entries(params)) {
      if (!value || CORE_PLUGIN_PARAMS.has(key)) {
        continue;
      }
      query.set(key, value);
    }
    applyPluginHostContextQuery(query, currentPluginHostContext());

    const base = suffix
      ? backendUrl(`/api/v1/plugins/${encodeURIComponent(pluginId)}/ui/${suffix}`)
      : backendUrl(`/api/v1/plugins/${encodeURIComponent(pluginId)}/ui`);
    const queryString = query.toString();
    return queryString ? `${base}?${queryString}` : base;
  }, [params, pluginId, pluginRoute]);

  React.useEffect(() => {
    setFallbackToIframe(false);
    setMountError('');
    setManifestInfo(null);
    setPhase(pluginId ? 'checking' : 'iframe');
    if (!pluginId) {
      return;
    }
    let cancelled = false;
    const headers = new Headers();
    if (tokenRef.current) {
      headers.set('Authorization', `Bearer ${tokenRef.current}`);
    }
    fetch(backendUrl(`/api/v1/plugins/${encodeURIComponent(pluginId)}/ui-manifest`), { headers })
      .then(async (response) => {
        if (!response.ok) {
          throw new Error(`HTTP ${response.status}`);
        }
        const json = (await response.json()) as { data?: PluginUiManifestInfo };
        return json.data ?? null;
      })
      .then((info) => {
        if (cancelled) {
          return;
        }
        setManifestInfo(info);
        setPhase(shouldMountOfficialPlugin(info) ? 'mounting' : 'iframe');
      })
      .catch(() => {
        if (!cancelled) {
          setPhase('iframe');
        }
      });
    return () => {
      cancelled = true;
    };
  }, [pluginId]);

  React.useEffect(() => {
    if (phase !== 'mounting' || fallbackToIframe || !manifestInfo?.mount_entry) {
      return;
    }
    const container = mountContainerRef.current;
    if (!container) {
      return;
    }
    let cancelled = false;
    const mountEntry = manifestInfo.mount_entry;
    loadPluginMountModule(pluginId, mountEntry)
      .then(async (mountModule) => {
        if (cancelled) {
          return;
        }
        container.replaceChildren();
        const result = await mountModule.mount(container, mountContextRef.current);
        const handle = normalizePluginMountHandle(result);
        if (cancelled) {
          await handle.unmount?.();
          container.replaceChildren();
          return;
        }
        mountHandleRef.current = handle;
        mountedPluginIdRef.current = pluginId;
        lastMountContextRef.current = JSON.stringify(mountContextRef.current);
        setPhase('mounted');
      })
      .catch((error: unknown) => {
        if (cancelled) {
          return;
        }
        mountHandleRef.current = null;
        mountedPluginIdRef.current = '';
        container.replaceChildren();
        setMountError(error instanceof Error ? error.message : String(error));
        setPhase('mount-error');
      });
    return () => {
      cancelled = true;
    };
  }, [fallbackToIframe, manifestInfo, phase, pluginId]);

  React.useEffect(() => {
    if (phase !== 'mounted' || mountedPluginIdRef.current !== pluginId) {
      return;
    }
    const handle = mountHandleRef.current;
    const serializedContext = JSON.stringify(mountContext);
    if (serializedContext === lastMountContextRef.current) {
      return;
    }
    lastMountContextRef.current = serializedContext;
    if (!handle?.update) {
      mountHandleRef.current = null;
      mountedPluginIdRef.current = '';
      void Promise.resolve(handle?.unmount?.())
        .catch(() => undefined)
        .finally(() => {
          mountContainerRef.current?.replaceChildren();
          setPhase('mounting');
        });
      return;
    }
    void Promise.resolve(handle.update(mountContext)).catch((error: unknown) => {
      setMountError(error instanceof Error ? error.message : String(error));
      setPhase('mount-error');
    });
  }, [mountContext, phase, pluginId]);

  React.useEffect(() => {
    return () => {
      const handle = mountHandleRef.current;
      mountHandleRef.current = null;
      mountedPluginIdRef.current = '';
      lastMountContextRef.current = '';
      if (handle?.unmount) {
        void Promise.resolve(handle.unmount()).catch(() => undefined);
      }
    };
  }, [pluginId, fallbackToIframe]);

  React.useEffect(() => {
    const target = iframeRef.current?.contentWindow;
    if (target) {
      postPluginHostContext(target, hostContext);
    }
  }, [hostContext]);

  React.useEffect(() => {
    const handleMessage = (event: MessageEvent) => {
      if (event.origin !== window.location.origin) {
        return;
      }
      const target = iframeRef.current?.contentWindow;
      if (!target || event.source !== target) {
        return;
      }
      if (isPluginHostContextRequest(event.data)) {
        postPluginHostContext(target, hostContextRef.current);
      }
    };
    window.addEventListener('message', handleMessage);
    return () => window.removeEventListener('message', handleMessage);
  }, []);

  if (!pluginId) {
    return <div className="p-8 text-sm text-muted-foreground">Plugin ID is missing.</div>;
  }

  if (phase === 'checking') {
    return (
      <div className="p-8 text-sm text-muted-foreground">
        {t('common.pluginMountLoading', { defaultValue: 'Loading plugin page…' })}
      </div>
    );
  }

  if (phase === 'mount-error' && !fallbackToIframe) {
    return (
      <div className="space-y-4 p-8">
        <div className="text-sm font-bold">
          {t('common.pluginMountLoadFailed', {
            defaultValue: 'Failed to load the plugin page',
          })}
        </div>
        {mountError ? (
          <div className="break-words text-sm text-muted-foreground">{mountError}</div>
        ) : null}
        <button
          type="button"
          className="min-h-11 rounded-xl border border-border bg-background px-4 text-sm font-bold"
          onClick={() => setFallbackToIframe(true)}
        >
          {t('common.pluginMountFallback', {
            defaultValue: 'Use the embedded page instead',
          })}
        </button>
        <div ref={mountContainerRef} className="hidden" />
      </div>
    );
  }

  if (phase === 'mounting' || phase === 'mounted') {
    return (
      <div className="w-full min-h-[calc(100vh-8rem)] rounded-2xl bg-background">
        {phase === 'mounting' ? (
          <div className="p-8 text-sm text-muted-foreground">
            {t('common.pluginMountLoading', { defaultValue: 'Loading plugin page…' })}
          </div>
        ) : null}
        <div ref={mountContainerRef} className="w-full" />
      </div>
    );
  }

  return (
    <iframe
      ref={iframeRef}
      title={`plugin-${pluginId}`}
      src={src}
      onLoad={() => {
        const target = iframeRef.current?.contentWindow;
        if (target) {
          postPluginHostContext(target, hostContextRef.current);
        }
      }}
      className="w-full min-h-[calc(100vh-8rem)] border-0 rounded-2xl bg-background"
      sandbox="allow-same-origin allow-scripts allow-forms allow-downloads allow-popups"
    />
  );
};
