import React, { useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { GlassModalShell } from "@fileuni/ts-shared/modal-shell";
import { Server, Trash2, Check } from "lucide-react";
import { Button } from "@/components/ui/Button.tsx";
import { Input } from "@/components/ui/Input.tsx";
import { FormField } from "@/components/common/FormField.tsx";
import { useAuthStore, type AuthData } from "@/stores/auth.ts";
import { useToastStore } from "@/stores/toast";
import { isClientScene } from "@/platform/runtime.ts";
import {
  getCurrentBackendUrl,
  getSavedBackendServers,
  normalizeBackendUrl,
  probeBackend,
  removeSavedBackendServer,
  setCurrentBackendUrl,
} from "@/lib/backendConfig.ts";
import { cn } from "@/lib/utils.ts";

interface BackendSwitcherProps {
  variant?: "link" | "nav";
}

export const BackendSwitcher: React.FC<BackendSwitcherProps> = ({ variant = "link" }) => {
  const { t } = useTranslation();
  const { usersMap, currentUserId, switchUser } = useAuthStore();
  const { addToast } = useToastStore();
  const [open, setOpen] = useState(false);
  const [address, setAddress] = useState(() => getCurrentBackendUrl());
  const [servers, setServers] = useState<string[]>(() => getSavedBackendServers());
  const [current, setCurrent] = useState(() => getCurrentBackendUrl());
  const [probing, setProbing] = useState(false);
  const [probeText, setProbeText] = useState("");

  if (!isClientScene()) {
    return null;
  }

  const refresh = () => {
    setServers(getSavedBackendServers());
    setCurrent(getCurrentBackendUrl());
    setAddress(getCurrentBackendUrl());
  };

  const accountsFor = (server: string): Array<[string, AuthData]> =>
    Object.entries(usersMap).filter(([, auth]) => (auth.backend_url ?? "") === server);

  const goLogin = () => {
    window.location.hash = "mod=public&page=login&client=1";
    window.location.reload();
  };

  const switchToServer = (server: string) => {
    setCurrentBackendUrl(server);
    const accounts = accountsFor(server);
    const first = accounts[0];
    if (first) {
      switchUser(first[0]);
      addToast(t("auth.backendSwitched"), "success");
      window.location.reload();
      return;
    }
    goLogin();
  };

  const switchToAccount = (accountKey: string, server: string) => {
    setCurrentBackendUrl(server);
    switchUser(accountKey);
    addToast(t("auth.backendSwitched"), "success");
    window.location.reload();
  };

  const handleProbe = async () => {
    setProbing(true);
    setProbeText("");
    try {
      const result = await probeBackend(address);
      setProbeText(
        result.ok
          ? `${t("auth.backendProbeOk")} ${result.version ?? ""}`.trim()
          : `${t("auth.backendProbeFail")}: ${result.detail ?? ""}`,
      );
    } finally {
      setProbing(false);
    }
  };

  const handleSave = async () => {
    let normalized: string;
    try {
      normalized = normalizeBackendUrl(address);
    } catch {
      setProbeText(t("auth.backendAddressInvalid"));
      return;
    }
    if (!normalized) {
      setProbeText(t("auth.backendAddressInvalid"));
      return;
    }
    setProbing(true);
    try {
      const result = await probeBackend(normalized);
      if (!result.ok) {
        setProbeText(`${t("auth.backendProbeFail")}: ${result.detail ?? ""}`);
        return;
      }
      setOpen(false);
      switchToServer(normalized);
    } finally {
      setProbing(false);
    }
  };

  return (
    <>
      {variant === "nav" ? (
        <button
          type="button"
          data-testid="backend-switch-button"
          onClick={() => {
            refresh();
            setOpen(true);
          }}
          className="p-2 rounded-xl text-primary border transition-all bg-white/5 border-white/10 hover:bg-white/10"
          title={t("auth.backendSettings")}
        >
          <Server size={20} />
        </button>
      ) : (
        <div className="mt-4 text-center">
          <button
            type="button"
            data-testid="backend-switch-button"
            onClick={() => {
              refresh();
              setOpen(true);
            }}
            className="text-sm font-bold opacity-60 hover:opacity-100 hover:underline"
          >
            {t("auth.backendSettings")}
            {current ? `: ${current}` : ""}
          </button>
        </div>
      )}

      {open && createPortal(
        <GlassModalShell
          title={t("auth.backendSettings")}
          onClose={() => setOpen(false)}
          closeLabel={t("common.close") || "Close"}
          maxWidthClassName="max-w-lg"
          panelClassName=""
        >
          <div className="space-y-5 max-h-[70dvh] overflow-y-auto pr-1" data-testid="backend-modal">
            <FormField label={t("auth.backendAddress")}>
              <Input
                value={address}
                onChange={(e) => setAddress(e.target.value)}
                placeholder="http://192.168.1.1:18080"
                data-testid="backend-address-input"
                autoComplete="off"
                spellCheck={false}
              />
            </FormField>

            {probeText && (
              <p className="text-sm font-bold" data-testid="backend-probe-result">
                {probeText}
              </p>
            )}

            <div className="flex gap-3">
              <Button
                type="button"
                variant="outline"
                className="flex-1"
                disabled={probing}
                data-testid="backend-probe"
                onClick={() => void handleProbe()}
              >
                {t("auth.backendProbe")}
              </Button>
              <Button
                type="button"
                className="flex-1"
                disabled={probing}
                data-testid="backend-save"
                onClick={() => void handleSave()}
              >
                {t("auth.backendSaveSwitch")}
              </Button>
            </div>

            {servers.length > 0 && (
              <div className="space-y-2">
                <p className="text-sm font-black opacity-50">{t("auth.backendSavedServers")}</p>
                {servers.map((server) => (
                  <div
                    key={server}
                    className={cn(
                      "rounded-2xl border p-3",
                      server === current ? "border-primary/40 bg-primary/5" : "border-white/10",
                    )}
                  >
                    <div className="flex items-center justify-between gap-3">
                      <button
                        type="button"
                        data-testid="backend-server-item"
                        className="min-w-0 flex-1 text-left"
                        onClick={() => switchToServer(server)}
                      >
                        <span className="flex items-center gap-2 font-black break-all">
                          {server === current && <Check size={16} className="shrink-0 text-primary" />}
                          {server}
                        </span>
                      </button>
                      <button
                        type="button"
                        className="shrink-0 rounded-xl p-2 text-red-500 hover:bg-red-500/10"
                        title={t("auth.backendRemoveServer")}
                        onClick={() => {
                          removeSavedBackendServer(server);
                          refresh();
                        }}
                      >
                        <Trash2 size={16} />
                      </button>
                    </div>
                    {accountsFor(server).map(([accountKey, auth]) => (
                      <button
                        key={accountKey}
                        type="button"
                        data-testid="backend-account-item"
                        className="mt-2 flex w-full items-center justify-between rounded-xl bg-white/5 px-3 py-2 text-left"
                        onClick={() => switchToAccount(accountKey, server)}
                      >
                        <span className="font-bold">{auth.user.username}</span>
                        {accountKey === currentUserId && (
                          <span className="text-xs font-black text-primary">
                            {t("auth.activeAccount")}
                          </span>
                        )}
                      </button>
                    ))}
                  </div>
                ))}
              </div>
            )}
          </div>
        </GlassModalShell>,
        document.body,
      )}
    </>
  );
};
