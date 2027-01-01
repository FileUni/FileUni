import React, { useEffect } from "react";
import { useTranslation } from "react-i18next";
import "@/lib/i18n";
import { useFileStore, type FMMode } from "../store/useFileStore.ts";
import { useConfigStore } from "@/stores/config.ts";
import { useNavigationStore } from "@/stores/navigation.ts";
import { useFileActions } from "../hooks/useFileActions.ts";
import { cn } from "@/lib/utils.ts";
import {
  Files,
  Star,
  Clock,
  Trash2,
  Share2,
  Database,
} from "lucide-react";

const formatSize = (bytes: number) => {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + " " + sizes[i];
};

export const FileSidebar = () => {
  const { t } = useTranslation();
  const { params } = useNavigationStore();
  const store = useFileStore();
  const { storageStats } = store;
  const { capabilities } = useConfigStore();
  const { loadStorageStats } = useFileActions();
  useEffect(() => {
    loadStorageStats();
  }, [loadStorageStats]);

  const mod = params.mod || 'public';
  const page = params.page || 'index';

  const navItems: {
    id: FMMode;
    name: string;
    icon: React.ComponentType<{ size?: number; className?: string }>;
    color: string;
    hash: string;
  }[] = [
    {
      id: "files",
      name: t("filemanager.allFiles"),
      icon: Files,
      color: "text-blue-600 dark:text-blue-400",
      hash: "#mod=file-manager&page=files"
    },
    {
      id: "favorites",
      name: t("filemanager.favorites"),
      icon: Star,
      color: "text-orange-600 dark:text-orange-400",
      hash: "#mod=file-manager&page=favorites"
    },
    {
      id: "recent",
      name: t("filemanager.recent"),
      icon: Clock,
      color: "text-green-600 dark:text-green-400",
      hash: "#mod=file-manager&page=recent"
    },
    {
      id: "trash",
      name: t("filemanager.trash"),
      icon: Trash2,
      color: "text-red-600 dark:text-red-400",
      hash: "#mod=file-manager&page=trash"
    },
    { id: "shares", name: t("filemanager.shares.title"), icon: Share2, color: "text-primary", hash: "#mod=file-manager&page=shares" },
  ];

  const used = storageStats?.used || 0;
  const quota = storageStats?.quota || 0;
  const percentage =
    quota > 0 ? Math.min(Math.round((used / quota) * 100), 100) : 0;
  const isUnlimited = quota === 0;

  return (
    <div className="flex flex-col space-y-8">
      {}
      <nav className="flex-1 space-y-1">
        <p className="px-4 text-sm font-black tracking-[0.2em] text-gray-500 dark:text-gray-400 mb-4">
          {t('filemanager.library')}
        </p>
        {navItems.map((item) => {
          const isActive = mod === 'file-manager' && page === item.id;
          return (
            <a
              key={item.id}
              href={item.hash}
              className={cn(
                "w-full flex items-center gap-4 px-4 py-3 rounded-xl font-bold transition-all",
                isActive
                  ? "bg-primary/10 text-primary shadow-inner"
                  : "text-gray-700 dark:text-gray-200 hover:text-gray-900 dark:hover:text-white hover:bg-gray-100 dark:hover:bg-white/5",
              )}
            >
              <item.icon
                size={18}
                className={cn(isActive ? "text-primary" : item.color)}
              />
              {item.name}
            </a>
          );
        })}
      </nav>

      {}
      {capabilities?.enable_quota !== false && (
        <div className="bg-gray-50 dark:bg-white/[0.03] border border-gray-200 dark:border-white/10 rounded-3xl p-5 shadow-inner">
          <div className="flex justify-between items-center mb-3">
            <span className="text-sm font-black tracking-widest text-gray-600 dark:text-gray-300 flex items-center gap-2">
              <Database size={18} /> {t("filemanager.storage")}
            </span>
            <span className="text-sm font-black text-primary">
              {percentage}%
            </span>
          </div>
          <div className="h-1.5 bg-gray-200 dark:bg-white/10 rounded-full overflow-hidden mb-3">
            <div
              className="h-full bg-primary rounded-full shadow-[0_0_10px_rgba(59,130,246,0.5)] transition-all duration-500"
              style={{ width: `${percentage}%` }}
            />
          </div>
          <p className="text-[14px] font-bold text-gray-600 dark:text-gray-300 text-center tracking-tighter">
            {t('filemanager.storageUsed', { used: formatSize(used), quota: isUnlimited ? t("admin.edit.unlimited") : formatSize(quota) })}
          </p>
        </div>
      )}
    </div>
  );
};
