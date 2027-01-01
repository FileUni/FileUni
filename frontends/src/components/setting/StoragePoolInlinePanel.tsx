import React, { useCallback, useMemo } from "react";
import { Plus, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { cn } from "@/lib/utils";
import { useResolvedTheme } from "@/hooks/useResolvedTheme";
import { PasswordInput } from "@/components/common/PasswordInput";
import { ensureRecord, isRecord, type ConfigObject } from "@/lib/configObject";
import type { ConfigAdapter } from "./ExternalDependencyConfigModal";
import { SettingSegmentedControl } from "./SettingSegmentedControl";
import { useConfigDraftBinding } from "./useConfigDraftBinding";
import { TelegramLoginPanel } from "./TelegramLoginPanel";

type Driver =
  | "fs"
  | "memory"
  | "s3"
  | "webdav"
  | "android_saf"
  | "ios_scoped_fs"
  | "telegram";

type RemoteDriver = "s3" | "webdav" | "telegram";

type DriverOptionField = {
  key: string;
  secret?: boolean;
  fullWidth?: boolean;
};

type PoolItem = {
  id: string;
  name: string;
  driver: Driver;
  root: string;
  enabled: boolean;
  enableRecycleBin: boolean;
  options: Record<string, string>;
};

type GroupPolicy = {
  id: string;
  roleId: string;
  backendNames: string;
  maxMounts: string;
  defaultQuotaBytes: string;
};

type StorageDraft = {
  items: PoolItem[];
  policies: GroupPolicy[];
  whitelist: string;
  userBases: string;
};

interface Props {
  configAdapter: ConfigAdapter;
  content: string;
  onContentChange: (value: string) => void;
  runtimeOs?: string | undefined;
}

const makeId = () => Math.random().toString(36).slice(2, 10);

const driverDefaults: Record<Driver, { root: string; tipsKey: string }> = {
  fs: {
    root: "{RUNTIMEDIR}/vfs",
    tipsKey: "admin.config.storage.hints.root.fs",
  },
  memory: { root: "/", tipsKey: "admin.config.storage.hints.root.memory" },
  s3: { root: "/", tipsKey: "admin.config.storage.hints.root.s3" },
  webdav: { root: "/", tipsKey: "admin.config.storage.hints.root.webdav" },
  android_saf: {
    root: "content://...",
    tipsKey: "admin.config.storage.hints.root.android_saf",
  },
  ios_scoped_fs: {
    root: "bookmark_b64:<BASE64>",
    tipsKey: "admin.config.storage.hints.root.ios_scoped_fs",
  },
  telegram: {
    root: "{RUNTIMEDIR}/telegram",
    tipsKey: "telegramStorage.rootHint",
  },
};

const remoteDriverFields: Record<RemoteDriver, DriverOptionField[]> = {
  s3: [
    { key: "endpoint" },
    { key: "region" },
    { key: "bucket" },
    { key: "access_key_id" },
    { key: "secret_access_key", secret: true },
  ],
  webdav: [
    { key: "endpoint", fullWidth: true },
    { key: "username" },
    { key: "password", secret: true },
  ],
  telegram: [
    { key: "api_id" },
    { key: "api_hash", secret: true },
    { key: "proxy_mode" },
    { key: "web_proxy_url", fullWidth: true },
    { key: "web_proxy_secret", secret: true },
    { key: "socks5_url", fullWidth: true },
    { key: "session_file", fullWidth: true },
    { key: "temp_dir", fullWidth: true },
    { key: "part_size_bytes" },
  ],
};

const isRemoteDriver = (driver: Driver): driver is RemoteDriver => {
  return driver in remoteDriverFields;
};

const translateDriverLabel = (t: TFunction, driver: Driver): string => {
  switch (driver) {
    case "fs": return t("admin.config.storage.drivers.fs");
    case "memory": return t("admin.config.storage.drivers.memory");
    case "s3": return t("admin.config.storage.drivers.s3");
    case "webdav": return t("admin.config.storage.drivers.webdav");
    case "android_saf": return t("admin.config.storage.drivers.android_saf");
    case "ios_scoped_fs": return t("admin.config.storage.drivers.ios_scoped_fs");
    case "telegram": return t("telegramStorage.driver");
  }
};

const translateFieldLabel = (t: TFunction, driver: RemoteDriver, key: string): string => {
  switch (driver) {
    case "s3":
      switch (key) {
        case "endpoint": return t("systemConfig.setup.storagePool.s3.endpoint");
        case "region": return t("systemConfig.setup.storagePool.s3.region");
        case "bucket": return t("systemConfig.setup.storagePool.s3.bucket");
        case "access_key_id": return t("systemConfig.setup.storagePool.s3.access_key_id");
        case "secret_access_key": return t("systemConfig.setup.storagePool.s3.secret_access_key");
      }
      break;
    case "webdav":
      switch (key) {
        case "endpoint": return t("systemConfig.setup.storagePool.webdav.endpoint");
        case "username": return t("systemConfig.setup.storagePool.webdav.username");
        case "password": return t("systemConfig.setup.storagePool.webdav.password");
      }
      break;
    case "telegram":
      switch (key) {
        case "api_id": return t("telegramStorage.fields.api_id");
        case "api_hash": return t("telegramStorage.fields.api_hash");
        case "proxy_mode": return t("telegramStorage.fields.proxy_mode");
        case "web_proxy_url": return t("telegramStorage.fields.web_proxy_url");
        case "web_proxy_secret": return t("telegramStorage.fields.web_proxy_secret");
        case "socks5_url": return t("telegramStorage.fields.socks5_url");
        case "session_file": return t("telegramStorage.fields.session_file");
        case "temp_dir": return t("telegramStorage.fields.temp_dir");
        case "part_size_bytes": return t("telegramStorage.fields.part_size_bytes");
      }
      break;
  }
  throw new Error(`Missing storage pool label key for ${driver}.${key}`);
};

const translateFieldHint = (t: TFunction, driver: RemoteDriver, key: string): string => {
  switch (driver) {
    case "s3":
      switch (key) {
        case "endpoint": return t("systemConfig.setup.storagePool.s3Hints.endpoint");
        case "region": return t("systemConfig.setup.storagePool.s3Hints.region");
        case "bucket": return t("systemConfig.setup.storagePool.s3Hints.bucket");
        case "access_key_id": return t("systemConfig.setup.storagePool.s3Hints.access_key_id");
        case "secret_access_key": return t("systemConfig.setup.storagePool.s3Hints.secret_access_key");
      }
      break;
    case "webdav":
      switch (key) {
        case "endpoint": return t("systemConfig.setup.storagePool.webdavHints.endpoint");
        case "username": return t("systemConfig.setup.storagePool.webdavHints.username");
        case "password": return t("systemConfig.setup.storagePool.webdavHints.password");
      }
      break;
    case "telegram":
      switch (key) {
        case "api_id": return t("telegramStorage.hints.api_id");
        case "api_hash": return t("telegramStorage.hints.api_hash");
        case "proxy_mode": return t("telegramStorage.hints.proxy_mode");
        case "web_proxy_url": return t("telegramStorage.hints.web_proxy_url");
        case "web_proxy_secret": return t("telegramStorage.hints.web_proxy_secret");
        case "socks5_url": return t("telegramStorage.hints.socks5_url");
        case "session_file": return t("telegramStorage.hints.session_file");
        case "temp_dir": return t("telegramStorage.hints.temp_dir");
        case "part_size_bytes": return t("telegramStorage.hints.part_size_bytes");
      }
      break;
  }
  throw new Error(`Missing storage pool hint key for ${driver}.${key}`);
};

const asRecord = (value: unknown): ConfigObject => {
  return isRecord(value) ? value : {};
};

export const StoragePoolInlinePanel: React.FC<Props> = ({
  configAdapter,
  content,
  onContentChange,
  runtimeOs,
}) => {
  const { t } = useTranslation();
  const isDark = useResolvedTheme() === "dark";
  const normalizedOs = runtimeOs?.toLowerCase() ?? "";
  const driverOptions = useMemo(() => {
    const next: Driver[] = [
      "fs",
      "s3",
      "webdav",
      "telegram",
    ];
    if (normalizedOs === "android") {
      next.push("android_saf");
    }
    if (normalizedOs === "ios") {
      next.push("ios_scoped_fs");
    }
    return next;
  }, [normalizedOs]);
  const defaultDriver = driverOptions[0] ?? "fs";
  const isSupportedDriver = useCallback(
    (value: unknown): value is Driver => {
      return (
        typeof value === "string" &&
        driverOptions.some((driver) => driver === value)
      );
    },
    [driverOptions],
  );

  const createDraft = useCallback(
    (source: string): StorageDraft => {
      const parsed = configAdapter.parse(source);
      const root = asRecord(parsed);
      const hub = asRecord(root["vfs_storage_hub"]);
      const backends = Array.isArray(hub["storage_backends"])
        ? hub["storage_backends"].filter(isRecord)
        : [];
      const nextItems: PoolItem[] = backends.map((backend, index) => {
        const optionsRaw = asRecord(backend["options"]);
        return {
          id:
            typeof backend["name"] === "string" && backend["name"].length > 0
              ? backend["name"]
              : `${index}`,
          name:
            typeof backend["name"] === "string" && backend["name"].length > 0
              ? backend["name"]
              : `local-fs-${index + 1}`,
          driver: isSupportedDriver(backend["driver"])
            ? backend["driver"]
            : defaultDriver,
          root:
            typeof backend["root"] === "string"
              ? backend["root"]
              : "{RUNTIMEDIR}/vfs",
          enabled: typeof backend["enable"] === "boolean" ? backend["enable"] : true,
          enableRecycleBin: typeof backend["enable_recycle_bin"] === "boolean" ? backend["enable_recycle_bin"] : true,
          options: Object.fromEntries(
            Object.entries(optionsRaw).map(([key, value]) => [
              key,
              String(value),
            ]),
          ),
        };
      });
      const items = nextItems.length > 0
        ? nextItems
        : [
            {
              id: makeId(),
              name: "local-fs",
              driver: defaultDriver,
              root: driverDefaults[defaultDriver].root,
              enabled: true,
              enableRecycleBin: true,
              options: {},
            },
          ];
      const policiesRaw = Array.isArray(hub["group_storage_backends"])
        ? hub["group_storage_backends"].filter(isRecord)
        : [];
      const policies: GroupPolicy[] = policiesRaw.map((policy, index) => ({
        id: `${index}-${String(policy["role_id"] ?? "")}`,
        roleId: String(policy["role_id"] ?? ""),
        backendNames: Array.isArray(policy["backend_names"])
          ? policy["backend_names"].map((name) => String(name)).join(", ")
          : "",
        maxMounts: String(policy["max_mounts"] ?? 8),
        defaultQuotaBytes: String(policy["default_quota_bytes"] ?? 0),
      }));
      const lines = (value: unknown): string =>
        Array.isArray(value) ? value.map((entry) => String(entry)).join("\n") : "";
      return {
        items,
        policies,
        whitelist: lines(hub["local_mount_whitelist"]),
        userBases: lines(hub["user_local_mount_bases"]),
      };
    },
    [defaultDriver, isSupportedDriver, configAdapter],
  );

  const buildContent = useCallback(
    (source: string, draft: StorageDraft) => {
      const nextItems = draft.items;
      const parsed = configAdapter.parse(source);
      const root: ConfigObject = isRecord(parsed) ? parsed : {};
      const hub = ensureRecord(root, "vfs_storage_hub");
      delete hub["connectors"];
      delete hub["pools"];
      delete hub["default_pool"];
      delete hub["policies"];
      hub["storage_backends"] = nextItems.map((item) => ({
        name: item.name,
        driver: item.driver,
        root: item.root,
        enable: item.enabled,
        enable_recycle_bin: item.enableRecycleBin,
        options: item.options,
      }));
      const splitLines = (value: string): string[] =>
        value.split("\n").map((entry) => entry.trim()).filter((entry) => entry.length > 0);
      const whitelist = splitLines(draft.whitelist);
      hub["local_mount_whitelist"] = whitelist.length > 0 ? whitelist : ["{RUNTIMEDIR}"];
      const userBases = splitLines(draft.userBases);
      hub["user_local_mount_bases"] = userBases.length > 0 ? userBases : ["{RUNTIMEDIR}/user-mounts"];
      if (draft.policies.length > 0) {
        hub["group_storage_backends"] = draft.policies.map((policy) => ({
          role_id: policy.roleId.trim(),
          backend_names: policy.backendNames.split(",").map((name) => name.trim()).filter((name) => name.length > 0),
          max_mounts: Number.parseInt(policy.maxMounts, 10) || 0,
          default_quota_bytes: Number.parseInt(policy.defaultQuotaBytes, 10) || 0,
        }));
      } else if (!Array.isArray(hub["group_storage_backends"]) || hub["group_storage_backends"].length === 0) {
        const backendNames = nextItems.map((item) => item.name).filter((name) => name.trim().length > 0);
        hub["group_storage_backends"] = [
          { role_id: "100", backend_names: backendNames, max_mounts: 8, default_quota_bytes: 0 },
          { role_id: "0", backend_names: backendNames, max_mounts: 8, default_quota_bytes: 0 },
        ];
      }
      return configAdapter.stringify(root);
    },
    [configAdapter],
  );

  const { draft, setDraft } = useConfigDraftBinding<StorageDraft>({
    content,
    onContentChange,
    createDraft,
    buildContent,
  });

  const items = draft.items;
  const patch = (updater: (prev: PoolItem[]) => PoolItem[]) => {
    setDraft((prev) => ({ ...prev, items: updater(prev.items) }));
  };
  const patchPolicy = (id: string, updater: (prev: GroupPolicy) => GroupPolicy) => {
    setDraft((prev) => ({
      ...prev,
      policies: prev.policies.map((policy) => (policy.id === id ? updater(policy) : policy)),
    }));
  };

  const inputClass = cn(
    "mt-1 h-11 w-full rounded-xl border px-3 text-sm",
    isDark
      ? "border-white/10 bg-black/30 text-white"
      : "border-slate-300 bg-white text-slate-900",
  );
  const passwordInputClass = cn(
    "h-11 w-full rounded-xl border px-3 text-sm",
    isDark
      ? "border-white/10 bg-black/30 text-white"
      : "border-slate-300 bg-white text-slate-900",
  );

  const renderRemoteDriverFields = (item: PoolItem) => {
    if (!isRemoteDriver(item.driver)) {
      return null;
    }

    const driver = item.driver;

    return (
      <div className="mt-4 grid gap-3 md:grid-cols-2">
        {remoteDriverFields[driver].map((field) => {
          const label = translateFieldLabel(t, driver, field.key);
          const hint = translateFieldHint(t, driver, field.key);
          const inputId = `${item.id}-${field.key}`;

          return (
            <div
              key={`${item.id}-${field.key}`}
              className={cn(
                "text-sm text-slate-700 dark:text-slate-200",
                field.fullWidth && "md:col-span-2",
              )}
            >
              <label htmlFor={inputId} className="font-black">
                {label}
              </label>
              {field.secret ? (
                <PasswordInput
                  id={inputId}
                  value={item.options[field.key] ?? ""}
                  wrapperClassName="mt-1"
                  inputClassName={passwordInputClass}
                  onChange={(e) =>
                    patch((prev) =>
                      prev.map((entry) =>
                        entry.id === item.id
                          ? {
                              ...entry,
                              options: {
                                ...entry.options,
                                [field.key]: e.target.value,
                              },
                            }
                          : entry,
                      ),
                    )
                  }
                />
              ) : (
                <input
                  id={inputId}
                  className={inputClass}
                  value={item.options[field.key] ?? ""}
                  onChange={(e) =>
                    patch((prev) =>
                      prev.map((entry) =>
                        entry.id === item.id
                          ? {
                              ...entry,
                              options: {
                                ...entry.options,
                                [field.key]: e.target.value,
                              },
                            }
                          : entry,
                      ),
                    )
                  }
                />
              )}
              <div className="mt-2 text-sm leading-6 text-slate-600 dark:text-slate-400">
                {hint}
              </div>
            </div>
          );
        })}
      </div>
    );
  };

  return (
    <div className="space-y-4">
      <div
        className={cn(
          "rounded-2xl border p-4",
          isDark
            ? "border-white/10 bg-white/[0.03]"
            : "border-slate-200 bg-white",
        )}
      >
        <div className="flex items-center justify-between gap-3">
          <div>
            <div
              className={cn(
                "text-sm font-black",
                isDark ? "text-slate-100" : "text-slate-900",
              )}
            >
              {t("systemConfig.setup.storagePool.title")}
            </div>
            <div className="mt-1 text-sm leading-6 text-slate-700 dark:text-slate-300">
              {t("systemConfig.setup.storagePool.desc")}
            </div>
          </div>
          <button
            type="button"
            onClick={() =>
              patch((prev) => [
                ...prev,
                {
                  id: makeId(),
                  name: `backend-${prev.length + 1}`,
                  driver: defaultDriver,
                  root: driverDefaults[defaultDriver].root,
                  enabled: true,
                  enableRecycleBin: true,
                  options: {},
                },
              ])
            }
            className="inline-flex h-10 items-center gap-2 rounded-xl border px-3 text-sm font-black"
          >
            <Plus size={16} />
            {t("admin.config.storage.actions.addConnector")}
          </button>
        </div>
      </div>

      <div className="space-y-3">
        {items.map((item, index) => (
          <div
            key={item.id}
            className={cn(
              "rounded-2xl border p-4",
              isDark
                ? "border-white/10 bg-white/[0.03]"
                : "border-slate-200 bg-white shadow-sm",
            )}
          >
            <div className="flex items-center justify-between gap-3">
              <div
                className={cn(
                  "text-sm font-black",
                  isDark ? "text-slate-100" : "text-slate-900",
                )}
              >
                {item.name ||
                  `${t("admin.config.storage.connectors.connector")} #${index + 1}`}
              </div>
              <button
                type="button"
                onClick={() =>
                  patch((prev) =>
                    prev.length > 1
                      ? prev.filter((entry) => entry.id !== item.id)
                      : prev,
                  )
                }
                className="inline-flex h-9 w-9 items-center justify-center rounded-lg border text-rose-600"
              >
                <Trash2 size={16} />
              </button>
            </div>

            <div className="mt-4 grid gap-3 md:grid-cols-2">
              <label className="text-sm font-black text-slate-700 dark:text-slate-200 md:col-span-2">
                {t("admin.config.storage.fields.name")}
                <input
                  className={inputClass}
                  value={item.name}
                  onChange={(e) =>
                    patch((prev) =>
                      prev.map((entry) =>
                        entry.id === item.id
                          ? { ...entry, name: e.target.value }
                          : entry,
                      ),
                    )
                  }
                />
              </label>
              <label className="text-sm font-black text-slate-700 dark:text-slate-200 md:col-span-2">
                {t("admin.config.storage.fields.driver")}
                <select
                  className={inputClass}
                  value={item.driver}
                  onChange={(e) => {
                    const nextDriver = e.target.value as Driver;
                    patch((prev) =>
                      prev.map((entry) =>
                        entry.id === item.id
                          ? {
                              ...entry,
                              driver: nextDriver,
                              root: driverDefaults[nextDriver].root,
                            }
                          : entry,
                      ),
                    );
                  }}
                >
                  {driverOptions.map((driver) => (
                    <option key={driver} value={driver}>
                       {translateDriverLabel(t, driver)}
                    </option>
                  ))}
                </select>
              </label>
              <label className="text-sm font-black text-slate-700 dark:text-slate-200 md:col-span-2">
                {t("admin.config.storage.fields.root")}
                <input
                  className={inputClass}
                  value={item.root}
                  onChange={(e) =>
                    patch((prev) =>
                      prev.map((entry) =>
                        entry.id === item.id
                          ? { ...entry, root: e.target.value }
                          : entry,
                      ),
                    )
                  }
                />
                <div className="mt-2 text-sm leading-6 text-slate-600 dark:text-slate-400">
                  {t("systemConfig.setup.storagePool.rootHint", {
                    value: driverDefaults[item.driver].root,
                  })}
                </div>
              </label>
              <div
                className={cn(
                  "flex flex-col gap-3 rounded-xl border px-3 py-3 md:col-span-2",
                  isDark
                    ? "border-white/10 bg-black/20"
                    : "border-slate-200 bg-slate-50",
                )}
              >
                <div>
                  <div
                    className={cn(
                      "text-sm font-black",
                      isDark ? "text-slate-100" : "text-slate-900",
                    )}
                  >
                    {t("admin.config.storage.fields.enabled")}
                  </div>
                  <div
                    className={cn(
                      "mt-1 text-xs leading-5",
                      isDark ? "text-slate-400" : "text-slate-500",
                    )}
                  >
                    {item.enabled ? t("common.enabled") : t("common.disabled")}
                  </div>
                </div>
                <SettingSegmentedControl
                  value={item.enabled ? "enabled" : "disabled"}
                  options={[
                    { value: "enabled", label: t("common.enabled") },
                    { value: "disabled", label: t("common.disabled") },
                  ]}
                  onChange={(value) =>
                    patch((prev) =>
                      prev.map((entry) =>
                        entry.id === item.id
                          ? { ...entry, enabled: value === "enabled" }
                          : entry,
                      ),
                    )
                  }
                />
              </div>
              <div
                className={cn(
                  "flex flex-col gap-3 rounded-xl border px-3 py-3 md:col-span-2",
                  isDark
                    ? "border-white/10 bg-black/20"
                    : "border-slate-200 bg-slate-50",
                )}
              >
                <div className={cn("text-sm font-black", isDark ? "text-slate-100" : "text-slate-900")}>
                  {t("admin.config.storage.fields.enableRecycleBin")}
                </div>
                <SettingSegmentedControl
                  value={item.enableRecycleBin ? "enabled" : "disabled"}
                  options={[
                    { value: "enabled", label: t("common.enabled") },
                    { value: "disabled", label: t("common.disabled") },
                  ]}
                  onChange={(value) =>
                    patch((prev) =>
                      prev.map((entry) =>
                        entry.id === item.id
                          ? { ...entry, enableRecycleBin: value === "enabled" }
                          : entry,
                      ),
                    )
                  }
                />
              </div>
            </div>

            {renderRemoteDriverFields(item)}
            {item.driver === "telegram" ? (
              <TelegramLoginPanel backendName={item.name} />
            ) : null}
          </div>
        ))}
      </div>

      <div className="space-y-3">
        <div className="flex items-center justify-between gap-3">
          <div className={cn("text-sm font-black", isDark ? "text-slate-100" : "text-slate-900")}>
            {t("admin.config.storage.policies.title")}
          </div>
          <button
            type="button"
            onClick={() =>
              setDraft((prev) => ({
                ...prev,
                policies: [
                  ...prev.policies,
                  {
                    id: makeId(),
                    roleId: "",
                    backendNames: items.map((item) => item.name).filter(Boolean).join(", "),
                    maxMounts: "8",
                    defaultQuotaBytes: "0",
                  },
                ],
              }))
            }
            className="inline-flex h-10 items-center gap-2 rounded-xl border px-3 text-sm font-black"
          >
            <Plus size={16} />
            {t("admin.config.storage.actions.addPolicy")}
          </button>
        </div>
        <div className="text-sm leading-6 text-slate-600 dark:text-slate-400">
          {t("admin.config.storage.policies.hint")}
        </div>
        {draft.policies.length === 0 && (
          <div className="text-sm text-slate-600 dark:text-slate-400">
            {t("admin.config.storage.policies.empty")}
          </div>
        )}
        {draft.policies.map((policy) => (
          <div
            key={policy.id}
            className={cn(
              "rounded-2xl border p-4",
              isDark ? "border-white/10 bg-white/[0.03]" : "border-slate-200 bg-white shadow-sm",
            )}
          >
            <div className="flex items-center justify-between gap-3">
              <div className={cn("text-sm font-black", isDark ? "text-slate-100" : "text-slate-900")}>
                {t("admin.config.storage.policies.policy")} {policy.roleId}
              </div>
              <button
                type="button"
                onClick={() =>
                  setDraft((prev) => ({
                    ...prev,
                    policies: prev.policies.filter((entry) => entry.id !== policy.id),
                  }))
                }
                className="inline-flex h-9 w-9 items-center justify-center rounded-lg border text-rose-600"
              >
                <Trash2 size={16} />
              </button>
            </div>
            <div className="mt-4 grid gap-3 md:grid-cols-2">
              <label className="text-sm font-black text-slate-700 dark:text-slate-200">
                {t("admin.config.storage.policies.roleId")}
                <input
                  className={inputClass}
                  value={policy.roleId}
                  onChange={(e) => patchPolicy(policy.id, (prev) => ({ ...prev, roleId: e.target.value }))}
                />
              </label>
              <label className="text-sm font-black text-slate-700 dark:text-slate-200">
                {t("admin.config.storage.policies.backendNames")}
                <input
                  className={inputClass}
                  value={policy.backendNames}
                  onChange={(e) => patchPolicy(policy.id, (prev) => ({ ...prev, backendNames: e.target.value }))}
                />
              </label>
              <label className="text-sm font-black text-slate-700 dark:text-slate-200">
                {t("admin.config.storage.policies.maxMounts")}
                <input
                  className={inputClass}
                  type="number"
                  value={policy.maxMounts}
                  onChange={(e) => patchPolicy(policy.id, (prev) => ({ ...prev, maxMounts: e.target.value }))}
                />
              </label>
              <label className="text-sm font-black text-slate-700 dark:text-slate-200">
                {t("admin.config.storage.policies.defaultQuotaBytes")}
                <input
                  className={inputClass}
                  type="number"
                  value={policy.defaultQuotaBytes}
                  onChange={(e) => patchPolicy(policy.id, (prev) => ({ ...prev, defaultQuotaBytes: e.target.value }))}
                />
              </label>
            </div>
          </div>
        ))}
      </div>

      <div className="space-y-3">
        <div className={cn("text-sm font-black", isDark ? "text-slate-100" : "text-slate-900")}>
          {t("admin.config.storage.sections.localPaths")}
        </div>
        <div className="text-sm leading-6 text-slate-600 dark:text-slate-400">
          {t("admin.config.storage.localPaths.hint")}
        </div>
        <label className="block text-sm font-black text-slate-700 dark:text-slate-200">
          {t("admin.config.storage.localPaths.whitelist")}
          <textarea
            className={cn(inputClass, "h-auto py-2 font-mono")}
            rows={3}
            value={draft.whitelist}
            onChange={(e) => setDraft((prev) => ({ ...prev, whitelist: e.target.value }))}
          />
        </label>
        <label className="block text-sm font-black text-slate-700 dark:text-slate-200">
          {t("admin.config.storage.localPaths.userBases")}
          <textarea
            className={cn(inputClass, "h-auto py-2 font-mono")}
            rows={3}
            value={draft.userBases}
            onChange={(e) => setDraft((prev) => ({ ...prev, userBases: e.target.value }))}
          />
        </label>
      </div>
    </div>
  );
};
