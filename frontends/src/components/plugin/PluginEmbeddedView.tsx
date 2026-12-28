import React from 'react';
import { useResolvedTheme } from '@/hooks/useResolvedTheme';
import { resolveLocalePreference } from '@/i18n/core';
import {
  applyPluginHostContextQuery,
  currentPluginHostContext,
  isPluginHostContextRequest,
  postPluginHostContext,
  type PluginHostContext,
} from '@/lib/plugin-host-context';
import { useLanguageStore } from '@/stores/language';
import { useNavigationStore } from '@/stores/navigation';

const CORE_PLUGIN_PARAMS = new Set(['mod', 'page', 'plugin_id', 'plugin_route']);

export const PluginEmbeddedView: React.FC = () => {
  const { params } = useNavigationStore();
  const pluginId = params['plugin_id'] ?? '';
  const pluginRoute = params['plugin_route'] ?? '';
  const resolvedTheme = useResolvedTheme();
  const { language } = useLanguageStore();
  const iframeRef = React.useRef<HTMLIFrameElement | null>(null);

  const hostContext = React.useMemo<PluginHostContext>(
    () => ({
      theme: resolvedTheme,
      locale: resolveLocalePreference(language, navigator.language, navigator.languages),
    }),
    [language, resolvedTheme],
  );
  const hostContextRef = React.useRef(hostContext);
  hostContextRef.current = hostContext;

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
      ? `/api/v1/plugins/${encodeURIComponent(pluginId)}/ui/${suffix}`
      : `/api/v1/plugins/${encodeURIComponent(pluginId)}/ui`;
    const queryString = query.toString();
    return queryString ? `${base}?${queryString}` : base;
  }, [params, pluginId, pluginRoute]);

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
