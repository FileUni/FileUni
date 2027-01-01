import React, { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { GlassModalShell } from '@fileuni/ts-shared/modal-shell';
import { HardDrive, Settings2, X } from "lucide-react";
import { cn } from "@/lib/utils";
import { useResolvedTheme } from "@/hooks/useResolvedTheme";
import { useEscapeToCloseTopLayer } from "@/hooks/useEscapeToCloseTopLayer";
import { Button } from "@/components/ui/Button";
import {
  VfsStorageAdvancedSection,
  VfsStorageMainSection,
} from "./VfsStorageSections";
import { getStorageDriverLabel } from "./VfsStorageDraftCards";
import {
  type ActiveTab,
  type ArchiveSectionDraft,
  type CacheSectionDraft,
  type ConnectorDraft,
  type PolicyDraft,
  type ConfigAdapter,
  type VfsDriver,
  normalizeOptionsForDriver,
} from "./vfsStorageDraftShared";
import {
  applyVfsDraftToContent,
  buildDefaultVfsStorageState,
  createConnectorDraft,
  createPolicyDraft,
  isVfsDriver,
  parseVfsStorageDraftFromContent,
  validateVfsDraft,
} from "./vfsStorageDraftModel";

type ViewMode = "main" | "advanced";

export interface VfsStorageConfigModalProps {
  isOpen: boolean;
  onClose: () => void;
  configAdapter: ConfigAdapter;
  content: string;
  onContentChange: (value: string) => void;
  mode?: "modal" | "panel";
  onPickDirectory?: () => Promise<{
    driver: string;
    root: string;
    display?: string | null;
  } | null>;
}

export const VfsStorageConfigModal: React.FC<VfsStorageConfigModalProps> = ({
  isOpen,
  onClose,
  configAdapter,
  content,
  onContentChange,
  mode = "modal",
  onPickDirectory,
}) => {
  const { t } = useTranslation();
  const resolvedTheme = useResolvedTheme();

  const [pickingConnectorId, setPickingConnectorId] = useState<string | null>(
    null,
  );
  const isDark = resolvedTheme === "dark";
  const hasDirectoryPicker = Boolean(onPickDirectory);

  const [tab, setTab] = useState<ActiveTab>("connectors");
  const [view, setView] = useState<ViewMode>("main");
  const [connectors, setConnectors] = useState<ConnectorDraft[]>(() => buildDefaultVfsStorageState().connectors);
  const [localMountWhitelist, setLocalMountWhitelist] = useState(() => buildDefaultVfsStorageState().localMountWhitelist);
  const [userLocalMountBases, setUserLocalMountBases] = useState(() => buildDefaultVfsStorageState().userLocalMountBases);
  const [mainConnectorName, setMainConnectorName] = useState("");
  const [policies, setPolicies] = useState<PolicyDraft[]>(() => buildDefaultVfsStorageState().policies);
  const [cacheSection, setCacheSection] = useState<CacheSectionDraft>(() => buildDefaultVfsStorageState().cacheSection);
  const [archiveSection, setArchiveSection] = useState<ArchiveSectionDraft>(() => buildDefaultVfsStorageState().archiveSection);
  const [error, setError] = useState<string | null>(null);
  const [validationErrors, setValidationErrors] = useState<string[]>([]);

  useEscapeToCloseTopLayer({
    active: isOpen,
    enabled: true,
    onEscape: onClose,
  });

  useEffect(() => {
    if (!isOpen) return;
    setValidationErrors([]);
    const parsed = parseVfsStorageDraftFromContent(content, configAdapter);
    setConnectors(parsed.connectors);
    setLocalMountWhitelist(parsed.localMountWhitelist);
    setUserLocalMountBases(parsed.userLocalMountBases);
    setMainConnectorName(parsed.connectors[0]?.name ?? "");
    setPolicies(parsed.policies);
    setCacheSection(parsed.cacheSection);
    setArchiveSection(parsed.archiveSection);
    setError(parsed.error);
    setView("main");
    setTab("connectors");
  }, [content, isOpen, configAdapter]);

  const connectorNames = useMemo(() => {
    return connectors.map((c) => c.name.trim()).filter((v) => v.length > 0);
  }, [connectors]);

  const mainConnector = useMemo(() => {
    return connectors.find((c) => c.name.trim() === mainConnectorName.trim()) ?? connectors[0] ?? null;
  }, [connectors, mainConnectorName]);

  const driverLabel = useCallback(
    (driver: VfsDriver): string => {
      return getStorageDriverLabel(t, driver);
    },
    [t],
  );

  const applyToConfig = useCallback(() => {
    setValidationErrors([]);
    if (error) {
      setValidationErrors([
        t("admin.config.storage.validation.errors.parseFailed", {
          message: error,
        }),
      ]);
      return;
    }
    const errs = validateVfsDraft(t, {
      connectors,
      policies,
      localMountWhitelist,
      userLocalMountBases,
    });
    if (errs.length > 0) {
      setValidationErrors(errs);
      return;
    }

    const result = applyVfsDraftToContent({
      content,
      configAdapter,
      connectors,
      policies,
      localMountWhitelist,
      userLocalMountBases,
      cacheSection,
      archiveSection,
    });
    if (!result.ok) {
      const errorResult = result as {
        ok: false;
        reason: "parse_root" | "parse_failed";
        message: string;
      };
      const validationMessage = errorResult.reason === "parse_root"
        ? t("admin.config.storage.validation.errors.parseRoot")
        : t("admin.config.storage.validation.errors.parseFailed", {
            message: errorResult.message,
          });
      setValidationErrors([
        validationMessage,
      ]);
      return;
    }

    onContentChange(result.content);
    onClose();
  }, [
    archiveSection,
    cacheSection,
    connectors,
    content,
    error,
    localMountWhitelist,
    onClose,
    onContentChange,
    policies,
    t,
    userLocalMountBases,
    configAdapter,
  ]);

  const resetToLocalDefaults = useCallback(() => {
    const defaults = buildDefaultVfsStorageState();
    setConnectors(defaults.connectors);
    setLocalMountWhitelist(defaults.localMountWhitelist);
    setUserLocalMountBases(defaults.userLocalMountBases);
    setMainConnectorName(defaults.connectors[0]?.name ?? "");
    setPolicies(defaults.policies);
    setCacheSection(defaults.cacheSection);
    setArchiveSection(defaults.archiveSection);
    setValidationErrors([]);
    setError(null);
    setTab("connectors");
  }, []);

  const updateConnector = useCallback(
    (id: string, updater: (prev: ConnectorDraft) => ConnectorDraft) => {
      setConnectors((prev) => prev.map((c) => (c.id === id ? updater(c) : c)));
    },
    [],
  );

  const renameConnector = useCallback((id: string, nextName: string) => {
    setConnectors((prev) => {
      const current = prev.find((c) => c.id === id);
      const oldName = current?.name ?? "";
      const next = prev.map((c) =>
        c.id === id ? { ...c, name: nextName } : c,
      );
      if (!oldName.trim() || oldName === nextName) {
        return next;
      }
      setMainConnectorName((prevName) => (prevName === oldName ? nextName : prevName));
      setPolicies((prevPolicies) =>
        prevPolicies.map((policy) => ({
          ...policy,
          backend_names: policy.backend_names
            .split(",")
            .map((name) => (name.trim() === oldName ? nextName : name.trim()))
            .filter((name) => name.length > 0)
            .join(", "),
        })),
      );
      return next;
    });
  }, []);

  const removeConnector = useCallback((id: string) => {
    setConnectors((prev) => {
      const removing = prev.find((c) => c.id === id);
      const next = prev.filter((c) => c.id !== id);
      const removedName = removing?.name ?? "";
      if (removedName.trim().length > 0) {
        setPolicies((prevPolicies) =>
          prevPolicies.map((policy) => ({
            ...policy,
            backend_names: policy.backend_names
              .split(",")
              .map((name) => name.trim())
              .filter((name) => name.length > 0 && name !== removedName)
              .join(", "),
          })),
        );
      }
      return next;
    });
  }, []);

  const addConnector = useCallback(() => {
    const baseName = "connector";
    const existing = new Set(connectorNames);
    let index = 1;
    let name = `${baseName}-${index}`;
    while (existing.has(name)) {
      index += 1;
      name = `${baseName}-${index}`;
    }
    setConnectors((prev) => [...prev, createConnectorDraft(name)]);
  }, [connectorNames]);

  const addPolicy = useCallback(() => {
    setPolicies((prev) => [...prev, createPolicyDraft(connectorNames[0] ?? "local-fs")]);
  }, [connectorNames]);

  const removePolicy = useCallback((id: string) => {
    setPolicies((prev) => prev.filter((p) => p.id !== id));
  }, []);

  const updatePolicy = useCallback(
    (id: string, updater: (prev: PolicyDraft) => PolicyDraft) => {
      setPolicies((prev) => prev.map((p) => (p.id === id ? updater(p) : p)));
    },
    [],
  );

  const pickConnectorRoot = useCallback(
    async (connectorId: string) => {
      if (!onPickDirectory) {
        return;
      }
      setPickingConnectorId(connectorId);
      try {
        const picked = await onPickDirectory();
        if (!picked) {
          return;
        }
        const nextDriver = isVfsDriver(picked.driver) ? picked.driver : null;
        updateConnector(connectorId, (prev) => {
          const driver: VfsDriver = nextDriver ?? prev.driver;
          return {
            ...prev,
            driver,
            root: picked.root,
            options: normalizeOptionsForDriver(driver, prev.options),
          };
        });
      } finally {
        setPickingConnectorId(null);
      }
    },
    [onPickDirectory, updateConnector],
  );

  if (mode === "modal" && !isOpen) return null;

  const contentView = (
    <>
      <div
        className={cn(
          "rounded-xl border p-3 sm:p-4",
          isDark
            ? "border-white/10 bg-white/[0.02]"
            : "border-slate-200 bg-white",
        )}
      >
        <div className="flex flex-col sm:flex-row sm:items-center gap-2 sm:gap-3">
          <div
            className={cn(
              "text-xs font-black tracking-widest opacity-60",
              isDark ? "text-slate-200" : "text-slate-600",
            )}
          >
            {t("admin.config.storage.connectors.connector")}
          </div>
          <select
            className={cn(
              "h-10 rounded-lg border px-3 text-sm font-mono font-bold w-full sm:w-auto",
              isDark
                ? "border-white/15 bg-black/30 text-white"
                : "border-slate-300 bg-white text-slate-900",
            )}
            value={mainConnector?.name ?? ""}
            onChange={(e) => setMainConnectorName(e.target.value)}
          >
            {connectors.map((connector) => (
              <option key={connector.id} value={connector.name}>
                {connector.name || "(unnamed)"}
              </option>
            ))}
          </select>
          <div
            className={cn(
              "text-xs font-bold opacity-60 sm:ml-auto",
              isDark ? "text-slate-400" : "text-slate-500",
            )}
          >
            vfs_storage_hub
          </div>
        </div>
      </div>

      {validationErrors.length > 0 && (
        <div
          className={cn(
            "rounded-xl border p-3 sm:p-4",
            isDark
              ? "border-rose-500/30 bg-rose-500/10 text-rose-200"
              : "border-rose-200 bg-rose-50 text-rose-900",
          )}
        >
          <div className="text-xs font-black tracking-widest mb-2">
            {t("admin.config.storage.validation.title")}
          </div>
          <div className="space-y-1 text-sm font-mono font-bold">
            {validationErrors.map((msg) => (
              <div key={`${msg}-${validationErrors.length}`}>- {msg}</div>
            ))}
          </div>
        </div>
      )}

      <div className={cn("grid grid-cols-2 gap-2")}>
        <button
          type="button"
          className={cn(
            "h-10 rounded-lg text-sm font-black border transition-colors shadow-sm inline-flex items-center justify-center gap-2",
            view === "main"
              ? "bg-primary text-white border-primary"
              : isDark
                ? "bg-black/20 text-slate-300 border-white/10 hover:bg-white/10"
                : "bg-white text-slate-900 border-slate-300 hover:bg-slate-50",
          )}
          onClick={() => setView("main")}
        >
          <HardDrive size={16} />
          {t("admin.config.storage.views.main")}
        </button>
        <button
          type="button"
          className={cn(
            "h-10 rounded-lg text-sm font-black border transition-colors shadow-sm inline-flex items-center justify-center gap-2",
            view === "advanced"
              ? "bg-primary text-white border-primary"
              : isDark
                ? "bg-black/20 text-slate-300 border-white/10 hover:bg-white/10"
                : "bg-white text-slate-900 border-slate-300 hover:bg-slate-50",
          )}
          onClick={() => setView("advanced")}
        >
          <Settings2 size={16} />
          {t("admin.config.storage.views.advanced")}
        </button>
      </div>
    </>
  );

  const showAllSections = mode === "panel";

  return mode === "modal" ? (
    <GlassModalShell
      title={(
        <div className="flex items-center gap-3 min-w-0">
          <div className={cn(
            "p-2 rounded-lg",
            isDark ? "bg-cyan-500/10" : "bg-cyan-50",
          )}>
            <HardDrive size={18} className="text-cyan-500 shrink-0" />
          </div>
          <div className="min-w-0">
            <div className="text-sm sm:text-base font-black tracking-widest truncate">
              {t("admin.config.storage.title")}
            </div>
            <div className={cn(
              "text-[10px] font-bold tracking-widest mt-0.5",
              isDark ? "text-slate-500" : "text-slate-400",
            )}>
              {t("admin.config.storage.subtitle")}
            </div>
          </div>
        </div>
      )}
      onClose={onClose}
      maxWidthClassName="max-w-5xl"
      panelClassName={cn(
        "rounded-2xl shadow-lg overflow-hidden"
      )}
      bodyClassName="p-4 sm:p-6 space-y-4"
      overlayClassName="backdrop-blur-sm transition-colors"
      zIndexClassName="z-[150]"
      containerClassName="p-2 sm:p-4"
      closeButton={(
        <button
          type="button"
          onClick={onClose}
          className="h-8 w-8 rounded-lg border border-[hsl(var(--modal-glass-border))] text-[hsl(var(--modal-glass-close-foreground))] inline-flex items-center justify-center transition-colors hover:bg-[hsl(var(--modal-glass-close-hover-bg))]"
        >
          <X size={16} />
        </button>
      )}
      footer={(
        <div className="w-full flex items-center justify-between gap-2">
          <button
            type="button"
            onClick={resetToLocalDefaults}
            className={cn(
              "h-10 px-4 rounded-lg border text-sm font-black transition-colors",
              isDark
                ? "border-amber-500/40 bg-amber-500/10 text-amber-200 hover:bg-amber-500/20"
                : "border-amber-200 bg-amber-50 text-amber-900 hover:bg-amber-100",
            )}
          >
            {t("admin.config.storage.actions.resetLocal")}
          </button>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className={cn(
                "h-10 px-4 rounded-lg border text-sm font-black transition-colors",
                isDark
                  ? "border-white/15 bg-white/5 text-slate-300 hover:bg-white/10"
                  : "border-slate-200 bg-white text-slate-700 hover:bg-slate-50",
              )}
            >
              {t("common.cancel")}
            </button>
            <Button
              onClick={applyToConfig}
              className="h-10 px-6 rounded-lg shadow-sm"
            >
              {t("admin.config.storage.actions.apply")}
            </Button>
          </div>
        </div>
      )}
    >
      {contentView}

      {view === "main" && !showAllSections && (
        <VfsStorageMainSection
          isDark={isDark}
          mainConnector={mainConnector}
          connectors={connectors}
          hasDirectoryPicker={hasDirectoryPicker}
          pickingConnectorId={pickingConnectorId}
          driverLabel={driverLabel}
          onOpenAdvanced={() => {
            setView("advanced");
            setTab("connectors");
          }}
          onSelectPrimaryConnector={setMainConnectorName}
          onRenameConnector={renameConnector}
          onUpdateConnector={updateConnector}
          onPickConnectorRoot={(id) => {
            void pickConnectorRoot(id);
          }}
        />
      )}

      {(view === "advanced" || showAllSections) && (
        <VfsStorageAdvancedSection
          isDark={isDark}
          showAllSections={showAllSections}
          tab={tab}
          connectors={connectors}
          policies={policies}
          connectorNames={connectorNames}
          localMountWhitelist={localMountWhitelist}
          userLocalMountBases={userLocalMountBases}
          hasDirectoryPicker={hasDirectoryPicker}
          pickingConnectorId={pickingConnectorId}
          onTabChange={setTab}
          onAddConnector={addConnector}
          onRenameConnector={renameConnector}
          onUpdateConnector={updateConnector}
          onRemoveConnector={removeConnector}
          onPickConnectorRoot={(id) => {
            void pickConnectorRoot(id);
          }}
          onLocalMountWhitelistChange={setLocalMountWhitelist}
          onUserLocalMountBasesChange={setUserLocalMountBases}
          onAddPolicy={addPolicy}
          onUpdatePolicy={updatePolicy}
          onRemovePolicy={removePolicy}
        />
      )}
    </GlassModalShell>
  ) : (
    <div className="relative w-full">
      <div
        className={cn(
          "relative w-full rounded-2xl border shadow-md overflow-hidden flex flex-col min-h-0",
          isDark
            ? "bg-slate-950 border-white/10 text-slate-100 ring-1 ring-white/5"
            : "bg-white border-gray-200 text-slate-900",
        )}
      >
        <div
          className={cn(
            "flex items-center justify-between gap-2 border-b px-4 py-4 sm:px-6 shrink-0",
            isDark
              ? "border-white/10 bg-slate-900/50"
              : "border-slate-100 bg-slate-50/50",
          )}
        >
          <div className="flex items-center gap-3 min-w-0">
            <div
              className={cn(
                "p-2 rounded-lg",
                isDark ? "bg-cyan-500/10" : "bg-cyan-50",
              )}
            >
              <HardDrive size={18} className="text-cyan-500 shrink-0" />
            </div>
            <div className="min-w-0">
              <h3 className="text-sm sm:text-base font-black tracking-widest truncate">
                {t("admin.config.storage.title")}
              </h3>
              <p
                className={cn(
                  "text-[10px] font-bold tracking-widest mt-0.5",
                  isDark ? "text-slate-500" : "text-slate-400",
                )}
              >
                {t("admin.config.storage.subtitle")}
              </p>
            </div>
          </div>
        </div>

        <div className="flex-1 min-h-0 overflow-y-auto overscroll-contain custom-scrollbar p-4 sm:p-6 space-y-4">
          {contentView}

          {view === "main" && !showAllSections && (
            <VfsStorageMainSection
              isDark={isDark}
              mainConnector={mainConnector}
              connectors={connectors}
              hasDirectoryPicker={hasDirectoryPicker}
              pickingConnectorId={pickingConnectorId}
              driverLabel={driverLabel}
              onOpenAdvanced={() => {
                setView("advanced");
                setTab("connectors");
              }}
              onSelectPrimaryConnector={setMainConnectorName}
              onRenameConnector={renameConnector}
              onUpdateConnector={updateConnector}
              onPickConnectorRoot={(id) => {
                void pickConnectorRoot(id);
              }}
            />
          )}

          {(view === "advanced" || showAllSections) && (
            <VfsStorageAdvancedSection
              isDark={isDark}
              showAllSections={showAllSections}
              tab={tab}
              connectors={connectors}
              policies={policies}
              connectorNames={connectorNames}
              localMountWhitelist={localMountWhitelist}
              userLocalMountBases={userLocalMountBases}
              hasDirectoryPicker={hasDirectoryPicker}
              pickingConnectorId={pickingConnectorId}
              onTabChange={setTab}
              onAddConnector={addConnector}
              onRenameConnector={renameConnector}
              onUpdateConnector={updateConnector}
              onRemoveConnector={removeConnector}
              onPickConnectorRoot={(id) => {
                void pickConnectorRoot(id);
              }}
              onLocalMountWhitelistChange={setLocalMountWhitelist}
              onUserLocalMountBasesChange={setUserLocalMountBases}
              onAddPolicy={addPolicy}
              onUpdatePolicy={updatePolicy}
              onRemovePolicy={removePolicy}
            />
          )}
        </div>
        <div
          className={cn(
            "border-t px-4 py-4 sm:px-6 flex items-center justify-between gap-2",
            isDark
              ? "border-white/10 bg-black/20"
              : "border-slate-100 bg-slate-50/50",
          )}
        >
          <button
            type="button"
            onClick={resetToLocalDefaults}
            className={cn(
              "h-10 px-4 rounded-lg border text-sm font-black transition-colors",
              isDark
                ? "border-amber-500/40 bg-amber-500/10 text-amber-200 hover:bg-amber-500/20"
                : "border-amber-200 bg-amber-50 text-amber-900 hover:bg-amber-100",
            )}
          >
            {t("admin.config.storage.actions.resetLocal")}
          </button>

          <div className="flex items-center gap-2">
            <Button
              onClick={applyToConfig}
              className="h-10 px-6 rounded-lg shadow-sm"
            >
              {t("admin.config.storage.actions.apply")}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
};
