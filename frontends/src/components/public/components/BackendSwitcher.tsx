import React, { useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { GlassModalShell } from "@fileuni/ts-shared/modal-shell";
import { Server, Trash2, Check } from "lucide-react";
import { Button } from "@/components/ui/Button.tsx";
import { Input } from "@/components/ui/Input.tsx";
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
          className="p-1.5 md:p-2 rounded-xl text-primary border transition-all bg-white/5 border-white/10 hover:bg-white/10"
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
          <div className="max-h-[70dvh] overflow-y-auto" data-testid="backend-modal">
            <div className="flex items-center gap-2">
              <Input
                value={address}
                onChange={(e) => setAddress(e.target.value)}
                placeholder="http://192.168.1.1:18080"
                data-testid="backend-address-input"
                autoComplete="off"
                spellCheck={false}
                className="h-9 min-w-0 flex-1 rounded-lg px-3 text-sm"
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="shrink-0 rounded-lg px-2.5"
                disabled={probing}
                data-testid="backend-probe"
                onClick={() => void handleProbe()}
              >
                {t("auth.backendProbe")}
              </Button>
              <Button
                type="button"
                size="sm"
                className="shrink-0 rounded-lg px-2.5"
                disabled={probing}
                data-testid="backend-save"
                onClick={() => void handleSave()}
              >
                {t("auth.backendSaveSwitch")}
              </Button>
            </div>

            {probeText && (
              <p className="mt-1.5 text-xs font-bold" data-testid="backend-probe-result">
                {probeText}
              </p>
            )}

            {servers.length > 0 && (
              <div className="mt-3">
                <p className="pb-1 text-xs font-black opacity-50">{t("auth.backendSavedServers")}</p>
                <ul className="divide-y divide-white/10 border-y border-white/10">
                  {servers.flatMap((server) => {
                    const accounts = accountsFor(server);
                    const rows: Array<{ key: string; accountKey?: string; username?: string }> =
                      accounts.length > 0
                        ? accounts.map(([accountKey, auth]) => ({
                            key: accountKey,
                            accountKey,
                            username: auth.user.username,
                          }))
                        : [{ key: server }];
                    return rows.map((row) => {
                      const isCurrent = row.accountKey
                        ? row.accountKey === currentUserId && server === current
                        : server === current;
                      return (
                        <li key={row.key} className="flex items-center">
                          <button
                            type="button"
                            data-testid="backend-server-item"
                            className={cn(
                              "flex min-w-0 flex-1 items-center gap-2 px-1 py-2 text-left text-sm hover:bg-white/5",
                              isCurrent && "text-primary",
                            )}
                            onClick={() =>
                              row.accountKey
                                ? switchToAccount(row.accountKey, server)
                                : switchToServer(server)
                            }
                          >
                            <span className="w-4 shrink-0">
                              {isCurrent && <Check size={14} className="text-primary" />}
                            </span>
                            <span className="min-w-0 flex-1 truncate font-bold">{server}</span>
                            {row.username && (
                              <span className="shrink-0 text-xs opacity-60">{row.username}</span>
                            )}
                            {isCurrent && (
                              <span className="shrink-0 text-xs font-black text-primary">
                                {t("auth.activeAccount")}
                              </span>
                            )}
                          </button>
                          <button
                            type="button"
                            className="shrink-0 p-1.5 text-red-500 opacity-60 hover:opacity-100"
                            title={t("auth.backendRemoveServer")}
                            onClick={() => {
                              removeSavedBackendServer(server);
                              refresh();
                            }}
                          >
                            <Trash2 size={14} />
                          </button>
                        </li>
                      );
                    });
                  })}
                </ul>
              </div>
            )}
          </div>
        </GlassModalShell>,
        document.body,
      )}
    </>
  );
};
