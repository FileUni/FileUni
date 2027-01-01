import React, { useMemo, useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import "@/lib/i18n";
import {
  Activity,
  AppWindow,
  Archive,
  BarChart3,
  Bell,
  Blocks,
  BookOpen,
  Bookmark,
  Bot,
  Box,
  Briefcase,
  Building2,
  Calendar,
  Camera,
  Check,
  CircleHelp,
  ClipboardCheck,
  ClipboardList,
  Clock,
  Cloud,
  Code,
  Compass,
  Contact,
  Copy,
  Cpu,
  CreditCard,
  Database,
  Download,
  Edit,
  ExternalLink,
  Eye,
  File,
  FileText,
  Filter,
  Folder,
  FolderOpen,
  FolderSync,
  Gauge,
  Globe,
  GraduationCap,
  Grid2x2,
  HardDrive,
  Heart,
  HelpCircle,
  History,
  Home,
  Image,
  Inbox,
  Info,
  Kanban,
  Key,
  Laptop,
  Layers,
  LayoutDashboard,
  LayoutGrid,
  Lightbulb,
  Link,
  List,
  ListTodo,
  Lock,
  LogOut,
  Mail,
  Map,
  MapPin,
  Menu,
  MessageCircle,
  MessageSquare,
  Mic,
  Monitor,
  Music,
  Network,
  Newspaper,
  NotebookPen,
  PanelLeft,
  Pencil,
  Phone,
  PieChart,
  Play,
  PlugZap,
  Plus,
  Podcast,
  Puzzle,
  RefreshCcw,
  RefreshCw,
  Rocket,
  Rss,
  Save,
  Search,
  Send,
  Server,
  Settings,
  Share2,
  Shield,
  ShieldAlert,
  ShieldCheck,
  ShoppingCart,
  SlidersHorizontal,
  Smartphone,
  Sparkles,
  Star,
  StickyNote,
  Store,
  Table,
  Tag,
  Terminal,
  Timer,
  Trash2,
  Upload,
  User,
  UserPlus,
  Users,
  Video,
  Wallet,
  Wifi,
  Workflow,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import { useAuthzStore } from "@/stores/authz.ts";
import { useAuthStore } from '@/stores/auth.ts';
import { useConfigStore } from "@/stores/config.ts";
import { useThemeStore } from '@/stores/theme';
import { useNavigationStore } from "@/stores/navigation.ts";
import { isChatPluginInstalled } from '@/lib/chat-plugin.ts';
import { cn } from "@/lib/utils.ts";
import { client, extractData } from "@/lib/api";
import { fetchPluginNavItems, isChatPluginNavItem, normalizePluginRoute, type PluginNavItem } from '@/lib/plugin-nav';

type LucideIconComponent = React.ComponentType<{ size?: number; className?: string }>;


const iconRegistry: Record<string, LucideIconComponent> = {
  Activity,
  AppWindow,
  Archive,
  BarChart3,
  Bell,
  Blocks,
  BookOpen,
  Bookmark,
  Bot,
  Box,
  Briefcase,
  Building2,
  Calendar,
  Camera,
  Check,
  CircleHelp,
  ClipboardCheck,
  ClipboardList,
  Clock,
  Cloud,
  Code,
  Compass,
  Contact,
  Copy,
  Cpu,
  CreditCard,
  Database,
  Download,
  Edit,
  ExternalLink,
  Eye,
  File,
  FileText,
  Filter,
  Folder,
  FolderOpen,
  FolderSync,
  Gauge,
  Globe,
  GraduationCap,
  Grid2x2,
  HardDrive,
  Heart,
  HelpCircle,
  History,
  Home,
  Image,
  Inbox,
  Info,
  Kanban,
  Key,
  Laptop,
  Layers,
  LayoutDashboard,
  LayoutGrid,
  Lightbulb,
  Link,
  List,
  ListTodo,
  Lock,
  LogOut,
  Mail,
  Map,
  MapPin,
  Menu,
  MessageCircle,
  MessageSquare,
  Mic,
  Monitor,
  Music,
  Network,
  Newspaper,
  NotebookPen,
  PanelLeft,
  Pencil,
  Phone,
  PieChart,
  Play,
  PlugZap,
  Plus,
  Podcast,
  Puzzle,
  RefreshCcw,
  RefreshCw,
  Rocket,
  Rss,
  Save,
  Search,
  Send,
  Server,
  Settings,
  Share2,
  Shield,
  ShieldAlert,
  ShieldCheck,
  ShoppingCart,
  SlidersHorizontal,
  Smartphone,
  Sparkles,
  Star,
  StickyNote,
  Store,
  Table,
  Tag,
  Terminal,
  Timer,
  Trash2,
  Upload,
  User,
  UserPlus,
  Users,
  Video,
  Wallet,
  Wifi,
  Workflow,
  Wrench,
  X,
  Zap,
};

const IconRenderer = ({ name, size = 18, className }: { name: string, size?: number | undefined, className?: string | undefined }) => {
  const Icon = iconRegistry[name] ?? PanelLeft;
  return <Icon size={size} {...(className ? { className } : {})} />;
};

const navigateToHash = (path: string) => {
  window.location.hash = path.startsWith('#') ? path : `#${path}`;
};

export const DashboardLayout: React.FC<{
  children: React.ReactNode;
  title?: string;
  pathname?: string;
  customSidebar?: React.ReactNode;
  fullWidth?: boolean;
}> = ({
  children,
  title,
  customSidebar,
  fullWidth = false,
}) => {
  const { t } = useTranslation();
  const { params } = useNavigationStore();
  const { isLoggedIn, _hasHydrated, currentUserData } = useAuthStore();
  const { hasPermission } = useAuthzStore();
  const { capabilities } = useConfigStore();
  const { theme } = useThemeStore();
  const [mounted, setMounted] = useState(false);
  const [isMobileMenuOpen, setIsMobileMenuOpen] = useState(false);
  const [domainNavFlags, setDomainNavFlags] = useState<{ moduleEnabled: boolean } | null>(null);
  const [pluginNavItems, setPluginNavItems] = useState<PluginNavItem[]>([]);

  useEffect(() => {
    setMounted(true);
  }, []);

  useEffect(() => {
    if (!_hasHydrated || !isLoggedIn) {
      setPluginNavItems([]);
      return;
    }
    void fetchPluginNavItems()
      .then(async (items) => {
        if (items.some((item) => isChatPluginNavItem(item))) {
          return items;
        }
        const installed = await isChatPluginInstalled();
        if (!installed) {
          return items;
        }
        return [
          ...items,
          {
            plugin_id: 'com.fileuni.chat',
            item_key: 'chat-sidebar-entry',
            label: t('common.chat', { defaultValue: 'Chat' }),
            route: '/chat',
            icon: 'MessageSquare',
            visibility: 'user',
            sort_order: 100,
          } satisfies PluginNavItem,
        ];
      })
      .then((items) => setPluginNavItems(items))
      .catch((error) => {
        console.error('Failed to fetch plugin nav items', error);
      });
  }, [_hasHydrated, isLoggedIn, currentUserData?.access_token, t]);

  const isDark = theme === 'dark' || (theme === 'system' && mounted && typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches);
  const mod = params.mod || 'public';
  const page = params.page || 'index';
  const isAdmin = mounted && hasPermission("admin.access");
  const enableFileManager = capabilities?.enable_api !== false;

  useEffect(() => {
    let cancelled = false;

    if (!mounted || !isAdmin) {
      setDomainNavFlags(null);
      return () => {
        cancelled = true;
      };
    }

    (async () => {
      try {
        const configData = await extractData<Record<string, unknown>>(client.GET('/api/v1/admin/system/config'));

        const getBool = (root: unknown, path: string[]): boolean | null => {
          let cur: unknown = root;
          for (const key of path) {
            if (typeof cur !== 'object' || cur === null) return null;
            const rec = cur as Record<string, unknown>;
            cur = rec[key];
          }
          return typeof cur === 'boolean' ? cur : null;
        };


        const moduleEnabled =
          (getBool(configData, ['externalize_net', 'enabled']) ?? true) &&
          (getBool(configData, ['externalize_net', 'automation_enabled']) ?? true);

        if (!cancelled) {
          setDomainNavFlags({ moduleEnabled });
        }
      } catch {
        if (!cancelled) setDomainNavFlags(null);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [mounted, isAdmin]);


  const { navItems, adminItems } = useMemo(() => ({
    navItems: [
      { name: t("nav.dashboard"), icon: "LayoutDashboard", m: "user", p: "welcome", path: "#mod=user&page=welcome" },
      { name: t("nav.profile"), icon: "User", m: "user", p: "profile", path: "#mod=user&page=profile" },
      { name: t("nav.security"), icon: "ShieldCheck", m: "user", p: "security", path: "#mod=user&page=security" },
      { name: t("nav.sessions"), icon: "Laptop", m: "user", p: "sessions", path: "#mod=user&page=sessions" },
    ],
    adminItems: [
      { name: t("nav.userList"), icon: "Users", m: "admin", p: "users", path: "#mod=admin&page=users" },
      { name: t("nav.maintenance"), icon: "HardDrive", m: "admin", p: "files", path: "#mod=admin&page=files" },
      { name: t('admin.mounts.title') || 'Remote Mounts', icon: 'Cloud', m: 'admin', p: 'mounts', path: '#mod=admin&page=mounts' },
      { name: t("common.manage"), icon: "ShieldAlert", m: "admin", p: "permissions", path: "#mod=admin&page=permissions" },
      { name: t("admin.blacklist.title") || "Access Guard", icon: "ShieldAlert", m: "admin", p: "blacklist", path: "#mod=admin&page=blacklist" },
      { name: t("admin.backup.title") || "System Backup", icon: "Archive", m: "admin", p: "backup", path: "#mod=admin&page=backup" },
      { name: t("nav.domainDdns"), icon: "Globe", m: "admin", p: "domain-ddns", path: "#mod=admin&page=domain-ddns" },
      { name: t("nav.domainSsl"), icon: "ShieldCheck", m: "admin", p: "domain-ssl", path: "#mod=admin&page=domain-ssl" },
      { name: t("admin.web.title"), icon: "Server", m: "admin", p: "web", path: "#mod=admin&page=web" },
      { name: t('common.plugins', { defaultValue: 'Plugins' }), icon: 'PlugZap', m: 'admin', p: 'plugins', path: '#mod=admin&page=plugins' },
      { name: t("admin.tasks.title") || "Background Tasks", icon: "Activity", m: "admin", p: "tasks", path: "#mod=admin&page=tasks" },
      { name: t("admin.audit.title") || "Audit Logs", icon: "ClipboardList", m: "admin", p: "audit", path: "#mod=admin&page=audit" },
      { name: t("nav.settings"), icon: "Settings", m: "admin", p: "config", path: "#mod=admin&page=config" },
      { name: t("nav.about"), icon: "Info", m: "admin", p: "about", path: "#mod=admin&page=about" },
    ]
  }), [t]);

  const filteredAdminItems = useMemo(() => {
    const domainVisible = domainNavFlags ? domainNavFlags.moduleEnabled : true;
    return adminItems.filter((item) => {
      if (item.p === 'domain-ddns') return domainVisible;
      if (item.p === 'domain-ssl') return domainVisible;
      return true;
    });
  }, [adminItems, domainNavFlags]);


  const renderSidebar = (isMobile = false) => (
    <div className="flex-1 flex flex-col h-full overflow-hidden">
      <div className="flex-1 space-y-1 overflow-y-auto custom-scrollbar">
        {customSidebar && (
          <div className={cn("mb-8 pb-4 border-b", isDark ? "border-white/5" : "border-gray-200")}>
            {customSidebar}
          </div>
        )}

        <p className={cn("px-4 text-sm font-black tracking-widest mb-4", isDark ? "text-gray-400" : "text-gray-500")}>
          {t("common.manage")}
        </p>

        {navItems.map((item) => (
          <button
            key={item.path}
            type="button"
            onClick={() => {
              navigateToHash(item.path);
              if (isMobile) setIsMobileMenuOpen(false);
            }}
            className={cn(
              "flex items-center gap-3 px-4 py-3 rounded-xl font-bold transition-all",
              (mod === item.m && (item.p ? page === item.p : true))
                ? "bg-primary text-white shadow-lg shadow-primary/20"
                : cn(isDark ? "text-gray-200 hover:bg-white/5 hover:text-white" : "text-gray-700 hover:bg-gray-100 hover:text-gray-900"),
            )}
          >
            <IconRenderer name={item.icon} size={18} />
            <span className={(mod === item.m && (item.p ? page === item.p : true)) ? "text-primary-foreground" : ""}>{item.name}</span>
          </button>
        ))}

        {enableFileManager && (
          <button
            type="button"
            onClick={() => {
              navigateToHash('#mod=file-manager&page=files');
              if (isMobile) setIsMobileMenuOpen(false);
            }}
            className={cn(
              "flex items-center gap-3 px-4 py-3 rounded-xl font-bold transition-all",
              mod === "file-manager"
                ? "bg-primary text-white shadow-lg shadow-primary/20"
                : cn(isDark ? "text-gray-200 hover:bg-white/5 hover:text-white" : "text-gray-700 hover:bg-gray-100 hover:text-gray-900"),
            )}
          >
            <IconRenderer name="FolderOpen" size={18} />
            <span className={mod === "file-manager" ? "text-primary-foreground" : ""}>{t("nav.filemanager")}</span>
          </button>
        )}

        {pluginNavItems.length > 0 && (
          <div className={cn("mt-8 pt-4 border-t", isDark ? "border-white/5" : "border-gray-200")}>
            <p className={cn("px-4 text-sm font-black tracking-widest mb-4", isDark ? "text-gray-400" : "text-gray-500")}>
              Plugins
            </p>
            {pluginNavItems
              .filter((item) => {
                if (!isChatPluginNavItem(item) && item.position && item.position !== 'sidebar') return false;
                if (item.visibility === 'admin-only' && !isAdmin) return false;
                if (item.required_permission && !hasPermission(item.required_permission)) return false;
                return true;
              })
              .sort((a, b) => a.sort_order - b.sort_order)
              .map((item) => {
                const target = normalizePluginRoute(`mod=plugin&page=view&plugin_id=${encodeURIComponent(item.plugin_id)}&plugin_route=${encodeURIComponent(item.route)}`);
                return (
                  <button
                    key={`${item.plugin_id}:${item.item_key}`}
                    type="button"
                    onClick={() => {
                      navigateToHash(target);
                      if (isMobile) setIsMobileMenuOpen(false);
                    }}
                    className={cn(
                      "flex items-center gap-3 px-4 py-3 rounded-xl font-bold transition-all",
                      mod === 'plugin' && params['plugin_id'] === item.plugin_id
                        ? "bg-primary text-white shadow-lg shadow-primary/20"
                        : cn(isDark ? "text-gray-200 hover:bg-white/5 hover:text-white" : "text-gray-700 hover:bg-gray-100 hover:text-gray-900"),
                    )}
                  >
                    <IconRenderer name={item.icon || 'PanelLeft'} size={18} />
                    <span className={mod === 'plugin' && params['plugin_id'] === item.plugin_id ? "text-primary-foreground" : ""}>{item.label}</span>
                  </button>
                );
              })}
          </div>
        )}

        {isAdmin && (
          <div className={cn("mt-8 pt-4 border-t", isDark ? "border-white/5" : "border-gray-200")}>
            <p className={cn("px-4 text-sm font-black tracking-widest mb-4", isDark ? "text-red-400" : "text-red-700")}>
              {t("common.admin")}
            </p>
            {filteredAdminItems.map((item) => (
              <button
                key={item.path}
                type="button"
                onClick={() => {
                  navigateToHash(item.path);
                  if (isMobile) setIsMobileMenuOpen(false);
                }}
                className={cn(
                  "flex items-center gap-3 px-4 py-3 rounded-xl font-bold transition-all",
                  (mod === item.m && (item.p ? page === item.p : true))
                    ? "bg-red-500 text-white shadow-lg shadow-red-500/20"
                    : cn(isDark ? "text-gray-200 hover:bg-red-500/5 hover:text-red-300" : "text-gray-700 hover:bg-red-50 hover:text-red-700"),
                )}
              >
                <IconRenderer name={item.icon} size={18} />
                <span className={(mod === item.m && (item.p ? page === item.p : true)) ? "text-white" : ""}>{item.name}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className={cn("mt-auto pt-4 border-t flex flex-wrap gap-x-4 gap-y-2 px-2 pb-2", isDark ? "border-white/5" : "border-gray-200")}>
        <button type="button" onClick={() => navigateToHash('#mod=public&page=tos')} className={cn("text-sm font-black tracking-widest hover:text-primary transition-all", isDark ? "text-gray-300" : "text-gray-600")}>{t("pages.tos.title")}</button>
        <button type="button" onClick={() => navigateToHash('#mod=public&page=privacy')} className={cn("text-sm font-black tracking-widest hover:text-primary transition-all", isDark ? "text-gray-300" : "text-gray-600")}>{t("pages.privacy.title")}</button>
        <button
          type="button"
          onClick={() => window.dispatchEvent(new Event('fileuni:open-about'))}
          className={cn("text-sm font-black tracking-widest hover:text-primary transition-all", isDark ? "text-gray-300" : "text-gray-600")}
        >
          {t('about.open')}
        </button>
      </div>
    </div>
  );

  return (
    <div className={cn("h-screen min-h-0 bg-background flex flex-col", isDark ? "" : "bg-gray-50")}>
      {}
      <div
        className={cn("md:hidden fixed top-12 left-0 right-0 h-10 backdrop-blur-md border-b z-40 flex items-center px-2", isDark ? "bg-white/[0.03] border-white/5" : "bg-white border-gray-200")}
        data-toast-top-anchor="true"
      >
        <button
          type="button"
          onClick={() => setIsMobileMenuOpen(!isMobileMenuOpen)}
          className={cn("p-1.5 -ml-1 rounded-lg text-primary", isDark ? "hover:bg-white/5" : "hover:bg-gray-100")}
        >
          {isMobileMenuOpen ? <IconRenderer name="X" size={20} /> : <IconRenderer name="Menu" size={20} />}
        </button>
        <span className={cn("ml-2 text-sm font-black tracking-widest", isDark ? "text-gray-300" : "text-gray-600")}>
          {title || t("nav.dashboard")}
        </span>
      </div>

      <div className="flex-1 flex pt-12 md:pt-16 h-full overflow-hidden">
        {}
        <aside className={cn("hidden md:flex w-64 border-r flex-col p-4 shrink-0", isDark ? "border-white/5 bg-white/[0.02]" : "border-gray-200 bg-white")}>
          {renderSidebar(false)}
        </aside>

        {}
        {isMobileMenuOpen && (
          <button type="button" className="md:hidden fixed inset-0 bg-black/60 backdrop-blur-sm z-[50]" onClick={() => setIsMobileMenuOpen(false)} aria-label={t('common.close')} />
        )}

        {}
        <aside
          className={cn(
            "md:hidden fixed top-0 left-0 bottom-0 w-72 border-r z-[60] p-4 transition-transform duration-300 ease-in-out",
            isDark ? "bg-zinc-950 border-white/10" : "bg-white border-gray-200",
            isMobileMenuOpen ? "translate-x-0" : "-translate-x-full",
          )}
        >
          <div className="flex items-center justify-between mb-8 px-2">
            <div className="flex items-center gap-3">
						<img src="/favicon.svg" alt={t('common.logoAlt')} width={32} height={32} className="shadow-lg rounded-lg" />
              <span className={cn("font-black text-sm tracking-tight", isDark ? "text-white" : "text-gray-900")}>{t('common.brandName')}</span>
            </div>
            <button type="button" onClick={() => setIsMobileMenuOpen(false)} className={cn("p-2 rounded-lg", isDark ? "bg-white/5" : "bg-gray-100")}>
              <IconRenderer name="X" size={18} />
            </button>
          </div>
          {renderSidebar(true)}
        </aside>

        {}
        <main className={cn("mt-10 flex-1 min-w-0 md:mt-0", fullWidth ? "overflow-hidden p-0" : "overflow-y-auto overscroll-contain touch-pan-y custom-scrollbar p-3 md:p-10")}>
          <div className={cn("w-full animate-in fade-in slide-in-from-bottom-2 duration-500", fullWidth ? "max-w-none h-full min-h-0" : "max-w-none")}>
            {title && <h1 className="text-4xl font-black tracking-tight mb-8 hidden md:block">{title}</h1>}
            {children}
          </div>
        </main>
      </div>
    </div>
  );
};
