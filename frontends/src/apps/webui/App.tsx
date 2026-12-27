import React from "react";
import { useTranslation } from "react-i18next";
import { AppRouter } from "./Router";
import { Navbar } from "@/components/public/components/Navbar.tsx";
import { ToastContainer, ToastI18nContext } from "@/components/ui/Toast";
import { useAuthStore } from "@/stores/auth";
import { useAuthzStore } from "@/stores/authz";
import { useConfigStore } from "@/stores/config";

const GlobalAudioPlayer = React.lazy(() =>
  import("@/components/file-manager/components/GlobalAudioPlayer").then((m) => ({
    default: m.GlobalAudioPlayer,
  })),
);
const MustChangePasswordModal = React.lazy(() =>
  import("@/components/public/components/MustChangePasswordModal.tsx").then((m) => ({
    default: m.MustChangePasswordModal,
  })),
);

const ToastProvider: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => {
  const { t } = useTranslation();

  const toastI18n = React.useMemo(
    () => ({
      doNotShowAgain: t("common.doNotShowAgain"),
      viewDetails: t("common.viewDetails"),
      hideDetails: t("common.hideDetails"),
      copy: t("common.copy"),
    }),
    [t],
  );

  return (
    <ToastI18nContext.Provider value={toastI18n}>
      {children}
    </ToastI18nContext.Provider>
  );
};


export const App: React.FC = () => {
  const { isLoggedIn } = useAuthStore();
  const { capabilities, fetchCapabilities } = useConfigStore();
  const {
    fetchEntitlements,
    clear: clearEntitlements,
  } = useAuthzStore();
  const canInitFeatures = Boolean(capabilities);

  React.useEffect(() => {
    void fetchCapabilities();
  }, [fetchCapabilities]);

  const content = (
    <>
      {canInitFeatures && <Navbar />}
      <main className="flex-1 flex flex-col">
        <AppRouter />
      </main>
      {canInitFeatures && (
        <React.Suspense fallback={null}>
          <GlobalAudioPlayer />
        </React.Suspense>
      )}
      {canInitFeatures && (
        <React.Suspense fallback={null}>
          <MustChangePasswordModal />
        </React.Suspense>
      )}
    </>
  );

  React.useEffect(() => {
    if (!isLoggedIn || !canInitFeatures) {
      clearEntitlements();
      return;
    }
    void fetchEntitlements();
  }, [
    isLoggedIn,
    fetchEntitlements,
    clearEntitlements,
    canInitFeatures,
  ]);

  return (
    <ToastProvider>
      {content}
      <ToastContainer />
    </ToastProvider>
  );
};
