import React from 'react';
import { detectUiRuntime, type UiRuntime } from '@/platform/runtime';

const WebApp = React.lazy(() =>
  import('@/apps/webui/App').then((m) => ({ default: m.App })),
);
const TauriLauncher = React.lazy(() =>
  import('@/apps/launcher/Launcher').then((m) => ({ default: m.Launcher })),
);

export function RootAppEntry() {
  const [runtime, setRuntime] = React.useState<UiRuntime>(() => detectUiRuntime());

  React.useEffect(() => {
    document.getElementById('fileuni-boot-loading')?.remove();
    const syncRuntime = () => {
      setRuntime(detectUiRuntime());
    };

    syncRuntime();
    const interval = window.setInterval(() => {
      setRuntime((current) => {
        if (current === 'tauri') {
          return current;
        }
        return detectUiRuntime();
      });
    }, 100);

    return () => {
      window.clearInterval(interval);
    };
  }, []);

  return (
    <>
      <div data-testid="root-app-runtime" data-runtime={runtime} data-entry="RootAppEntry" hidden />
      <React.Suspense fallback={null}>
        {runtime === 'tauri' ? <TauriLauncher /> : <WebApp />}
      </React.Suspense>
    </>
  );
}

export default RootAppEntry;
