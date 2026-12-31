import type { TFunction } from "i18next";
import { cn } from "@/lib/utils";
import { settingCommonIcons, type SettingActionItem } from "./SettingOverview";
import {
  AdminPasswordInlinePanel,
  CacheAccelerationInlinePanel,
  CompressionInlinePanel,
  LoggingInlinePanel,
  ProtectedStorageInlinePanel,
  ThumbnailInlinePanel,
} from "./SettingInlineExternalPanels";
import { IdentityVerificationInlinePanel } from "./IdentityVerificationInlinePanel";
import {
  ZeroTierEmbeddedInlinePanel,
  type ZeroTierRuntimeSnapshot,
} from "./ZeroTierEmbeddedInlinePanel";
import { MediaTranscodingInlinePanel, type ProbeMediaBackend } from "./MediaTranscodingConfigPanel";
import {
  CacheInlinePanel,
  DatabaseInlinePanel,
  PerformanceInlinePanel,
} from "./SettingInlineQuickPanels";
import {
  ExtensionManagerV2InlinePanel,
  FrontendInlinePanel,
  MemoryAllocatorInlinePanel,
  SystemBackupInlinePanel,
} from "./SettingInlinePlatformPanels";
import {
  CaptchaInlinePanel,
  SafeAccessGuardInlinePanel,
  UserCenterInlinePanel,
} from "./SettingInlineSecurityPanels";
import {
  ExternalizeNetInlinePanel,
  JournalLogInlinePanel,
  MiddlewareInlinePanel,
  TaskRegistryInlinePanel,
} from "./SettingInlineOperationsPanels";
import { StoragePoolInlinePanel } from "./StoragePoolInlinePanel";
import type {
  ExternalToolDiagnosisResponse,
  ConfigAdapter,
} from "./ExternalDependencyConfigModal";
import type { ProbeExternalTool } from "./SharedFfmpegField";
import type { SystemHardwareInfo } from "./ConfigQuickSettingsModal";

export type DatabaseCheckPayload = {
  databaseType: "sqlite" | "postgres";
  connectionString: string;
};

export type CacheCheckPayload = {
  cacheType: string;
  connectionString: string;
};

export interface SettingCommonCapabilityHandlers {
  onTestDatabase: (payload: DatabaseCheckPayload) => Promise<void>;
  onTestCache: (payload: CacheCheckPayload) => Promise<void>;
  onDiagnoseExternalTools: (
    configuredValues: Record<string, string>,
  ) => Promise<ExternalToolDiagnosisResponse>;
  onProbeExternalTool: ProbeExternalTool;
  onProbeMediaBackend: ProbeMediaBackend;
}

interface BuildSettingCommonActionsParams {
  t: TFunction;
  isDark: boolean;
  configAdapter: ConfigAdapter;
  content: string;
  onContentChange: (value: string) => void;
  runtimeOs?: string | undefined;
  systemHardware?: SystemHardwareInfo | null;
  sharedCapabilities: SettingCommonCapabilityHandlers;
  adminPassword: {
    value: string;
    onValueChange: (password: string) => void;
    hint: string;
  };
  storage: {
    onPrimaryAction: () => void;
    primaryActionLabel: string;
  };
  zerotierEmbedded?: {
    runtimeSnapshot: ZeroTierRuntimeSnapshot | null;
    adminApiAvailable: boolean;
    actionPending: boolean;
    generatingKeypair: boolean;
    onJoinNow: () => void;
    onDisconnect: () => void;
    onReconnect: () => void;
    onGenerateKeypair: () => void;
  };
}

export const buildSettingCommonActions = ({
  t,
  isDark,
  configAdapter,
  content,
  onContentChange,
  runtimeOs,
  systemHardware,
  sharedCapabilities,
  adminPassword,
  storage,
  zerotierEmbedded,
}: BuildSettingCommonActionsParams): SettingActionItem[] => {
  const {
    onTestDatabase,
    onTestCache,
    onDiagnoseExternalTools,
    onProbeExternalTool,
    onProbeMediaBackend,
  } = sharedCapabilities;

  const actions: SettingActionItem[] = [
    {
      id: "performance",
      routeKey: "Performance",
      routeAliases: ["Performance", "performance_tuning", "性能调优"],
      label: t("admin.config.quickSettings.performance.performanceTips.title"),
      description: "",
      icon: settingCommonIcons.performance,
      renderPanel: () => (
        <PerformanceInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
          runtimeOs={runtimeOs}
          systemHardware={systemHardware}
        />
      ),
    },
    {
      id: "db-cache",
      routeKey: "datebase_and_cache",
      routeAliases: [
        "datebase_and_cache",
        "db_cache",
        "configure_database_and_cache",
        "Configure database and cache",
      ],
      label: t("systemConfig.setup.steps.databaseCache"),
      description: "",
      icon: settingCommonIcons.database,
      renderPanel: () => (
        <div className="grid gap-4">
          <section className="space-y-3">
            <h4
              className={cn(
                "text-base font-black",
                isDark ? "text-slate-100" : "text-slate-900",
              )}
            >
              {t("systemConfig.setup.config.dbType")}
            </h4>
            <DatabaseInlinePanel
              configAdapter={configAdapter}
              content={content}
              onContentChange={onContentChange}
              runtimeOs={runtimeOs}
              onTestDatabase={onTestDatabase}
            />
          </section>
          <section className="space-y-3">
            <h4
              className={cn(
                "text-base font-black",
                isDark ? "text-slate-100" : "text-slate-900",
              )}
            >
              {t("systemConfig.setup.config.kvType")}
            </h4>
            <CacheInlinePanel
              configAdapter={configAdapter}
              content={content}
              onContentChange={onContentChange}
              runtimeOs={runtimeOs}
              onTestCache={onTestCache}
            />
          </section>
        </div>
      ),
    },
    {
      id: "storage",
      routeKey: "storage",
      label: t("systemConfig.setup.storagePool.title"),
      description: "",
      icon: settingCommonIcons.storage,
      renderPanel: () => (
        <StoragePoolInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
          runtimeOs={runtimeOs}
        />
      ),
      actions: [
        {
          id: "save",
          label: storage.primaryActionLabel,
          onClick: storage.onPrimaryAction,
          variant: "primary",
        },
        {
          id: "jump",
          label: t("admin.config.storage.title"),
          onClick: () =>
            document
              .getElementById("setup-inline-storage")
              ?.scrollIntoView({ behavior: "smooth", block: "start" }),
        },
      ],
    },
    {
      id: "admin-password",
      routeKey: "admin_password",
      label: t("systemConfig.setup.admin.changePassword"),
      description: "",
      icon: settingCommonIcons.admin,
      renderPanel: () => (
        <AdminPasswordInlinePanel
          value={adminPassword.value}
          onValueChange={adminPassword.onValueChange}
          hint={adminPassword.hint}
        />
      ),
      points: [] as string[],
    },
    {
      id: "identity-verification",
      routeKey: "identity_verification",
      routeAliases: ["identity_verification", "identity-verification", "邮箱手机验证"],
      label: t("admin.config.identityVerification.title"),
      description: "",
      icon: settingCommonIcons.protectedStorage,
      renderPanel: () => (
        <IdentityVerificationInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "zerotier-embedded",
      routeKey: "zerotier_embedded",
      routeAliases: ["zerotier_embedded", "zerotier-embedded", "zerotier"],
      label: t("admin.config.zerotierEmbedded.title"),
      description: "",
      icon: settingCommonIcons.zerotierEmbedded,
      renderPanel: () => (
        <ZeroTierEmbeddedInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
          runtimeSnapshot={zerotierEmbedded?.runtimeSnapshot ?? null}
          adminApiAvailable={zerotierEmbedded?.adminApiAvailable ?? false}
          actionPending={zerotierEmbedded?.actionPending ?? false}
          generatingKeypair={zerotierEmbedded?.generatingKeypair ?? false}
          onJoinNow={zerotierEmbedded?.onJoinNow ?? (() => {})}
          onDisconnect={zerotierEmbedded?.onDisconnect ?? (() => {})}
          onReconnect={zerotierEmbedded?.onReconnect ?? (() => {})}
          onGenerateKeypair={zerotierEmbedded?.onGenerateKeypair ?? (() => {})}
        />
      ),
    },
    {
      id: "cache-acceleration",
      routeKey: "cache_acceleration",
      label: t("systemConfig.setup.storageCache.title"),
      description: "",
      icon: settingCommonIcons.cache,
      renderPanel: () => (
        <CacheAccelerationInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "logging",
      routeKey: "logging",
      routeAliases: ["logging", "logs", "system_logging", "日志配置"],
      label: t("admin.config.logging.title"),
      description: "",
      icon: settingCommonIcons.logging,
      renderPanel: () => (
        <LoggingInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "captcha",
      routeKey: "captcha",
      routeAliases: ["captcha", "captcha_code", "验证码"],
      label: t("admin.config.advancedPanels.captcha.title"),
      description: "",
      icon: settingCommonIcons.captcha,
      renderPanel: () => (
        <CaptchaInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "user-center",
      routeKey: "user_center",
      routeAliases: ["user_center", "user-center", "账户策略"],
      label: t("admin.config.advancedPanels.userCenter.title"),
      description: "",
      icon: settingCommonIcons.userCenter,
      renderPanel: () => (
        <UserCenterInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "frontend",
      routeKey: "frontend",
      routeAliases: ["frontend", "login_route", "前端入口"],
      label: t("admin.config.advancedPanels.frontend.title"),
      description: "",
      icon: settingCommonIcons.frontend,
      renderPanel: () => (
        <FrontendInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "memory-allocator",
      routeKey: "memory_allocator",
      routeAliases: ["memory_allocator", "memory-allocator", "内存分配器"],
      label: t("admin.config.advancedPanels.memoryAllocator.title"),
      description: "",
      icon: settingCommonIcons.memoryAllocator,
      renderPanel: () => (
        <MemoryAllocatorInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "safeaccess-guard",
      routeKey: "safeaccess_guard",
      routeAliases: ["safeaccess_guard", "safeaccess-guard", "风控配置"],
      label: t("admin.config.advancedPanels.safeaccessGuard.title"),
      description: "",
      icon: settingCommonIcons.safeaccessGuard,
      renderPanel: () => (
        <SafeAccessGuardInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "system-backup",
      routeKey: "system_backup",
      routeAliases: ["system_backup", "system-backup", "备份配置"],
      label: t("admin.config.advancedPanels.systemBackup.title"),
      description: "",
      icon: settingCommonIcons.systemBackup,
      renderPanel: () => (
        <SystemBackupInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "extension-manager-v2",
      routeKey: "extension_manager_v2",
      routeAliases: ["extension_manager_v2", "extension-manager-v2", "插件系统v2"],
      label: t("admin.config.advancedPanels.extensionManagerV2.title"),
      description: "",
      icon: settingCommonIcons.extensionManagerV2,
      renderPanel: () => (
        <ExtensionManagerV2InlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "journal-log",
      routeKey: "journal_log",
      routeAliases: ["journal_log", "journal-log", "审计日志配置"],
      label: t("admin.config.advancedPanels.journalLog.title"),
      description: "",
      icon: settingCommonIcons.journalLog,
      renderPanel: () => (
        <JournalLogInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "middleware",
      routeKey: "middleware",
      routeAliases: ["middleware", "网关中间件"],
      label: t("admin.config.advancedPanels.middleware.title"),
      description: "",
      icon: settingCommonIcons.middleware,
      renderPanel: () => (
        <MiddlewareInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "task-registry",
      routeKey: "task_registry",
      routeAliases: ["task_registry", "task-registry", "定时任务"],
      label: t("admin.config.advancedPanels.taskRegistry.title"),
      description: "",
      icon: settingCommonIcons.taskRegistry,
      renderPanel: () => (
        <TaskRegistryInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "externalize-net",
      routeKey: "externalize_net",
      routeAliases: ["externalize_net", "externalize-net", "外部网络"],
      label: t("admin.config.advancedPanels.externalizeNet.title"),
      description: "",
      icon: settingCommonIcons.externalizeNet,
      renderPanel: () => (
        <ExternalizeNetInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "protected-storage",
      routeKey: "protected_storage",
      routeAliases: ["protected_storage", "protected-storage", "加密和混淆储存"],
      label: t("admin.config.protectedStorage.title"),
      description: "",
      icon: settingCommonIcons.protectedStorage,
      renderPanel: () => (
        <ProtectedStorageInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
        />
      ),
    },
    {
      id: "thumbnail",
      routeKey: "thumbnail",
      label: t("admin.config.thumbnail.title"),
      description: "",
      icon: settingCommonIcons.thumbnail,
      renderPanel: () => (
        <ThumbnailInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
          onDiagnoseExternalTools={onDiagnoseExternalTools}
          onProbeExternalTool={onProbeExternalTool}
        />
      ),
    },
    {
      id: "media-transcoding",
      routeKey: "media_transcoding",
      label: t("admin.config.mediaTranscoding.title"),
      description: "",
      icon: settingCommonIcons.mediaTranscoding,
      renderPanel: () => (
        <MediaTranscodingInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
          onDiagnoseExternalTools={onDiagnoseExternalTools}
          onProbeExternalTool={onProbeExternalTool}
          onProbeMediaBackend={onProbeMediaBackend}
        />
      ),
    },
    {
      id: "compression",
      routeKey: "compression",
      label: t("admin.config.compression.title"),
      description: "",
      icon: settingCommonIcons.compression,
      renderPanel: () => (
        <CompressionInlinePanel
          configAdapter={configAdapter}
          content={content}
          onContentChange={onContentChange}
          onProbeExternalTool={onProbeExternalTool}
        />
      ),
    },
  ];

  return actions;
};
