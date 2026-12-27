import { useState, useEffect, useCallback } from 'react';
import LanguageMenuButton from '../LanguageMenuButton';
import ThemeToggleButton from '../ThemeToggleButton';
import {
  LayoutDashboard,
  Users,
  MessageSquare,
  RefreshCw,
  Menu,
  X,
  ChevronRight,
  User,
  LogOut,
  Shield
} from 'lucide-react';

import { useAdminI18n, navigateTo, parseAdminHash } from '../AdminDashboardApp';
import type { Lang } from '../../i18n/routing';
import { writePreferenceCookie } from '../../i18n/preferences';
import { getRoute, getUserUrl } from '../../i18n/routing';

interface AdminShellProps {
  children: React.ReactNode;
  activePage: string;
  lang: Lang;
  setLang: (l: Lang) => void;
  username: string;
}


export default function AdminShell({ children, activePage, lang, setLang, username }: AdminShellProps) {
  const { t } = useAdminI18n();
  const [isMobileMenuOpen, setIsMobileMenuOpen] = useState(false);

  useEffect(() => {

  }, []);


  const handleLangChange = useCallback((newLang: Lang) => {
    setLang(newLang);
    writePreferenceCookie('lang', newLang);
    const parsed = parseAdminHash(window.location.hash);
    navigateTo(newLang, parsed.page, parsed.subId);
  }, [setLang]);


  const handleLogout = useCallback(async () => {
    await fetch('/api/auth/logout', { method: 'POST' });
    window.location.href = getRoute('home', lang);
  }, [lang]);


  const handleNavClick = useCallback(() => {
    setIsMobileMenuOpen(false);
  }, []);

  const menuItems = [
    { id: 'dashboard', icon: LayoutDashboard, label: t('nav.dashboard') },
    { id: 'users', icon: Users, label: t('nav.users') },
    { id: 'feedback', icon: MessageSquare, label: t('nav.feedback') },
    { id: 'cleanup', icon: RefreshCw, label: t('nav.maintenance') },
  ];

  const SidebarContent = () => (
    <>
      <div className="h-16 flex items-center gap-3 px-5 border-b border-border/50 flex-shrink-0">
        <div className="w-9 h-9 flex items-center justify-center rounded-xl bg-amber-500/10 shrink-0">
          <img src="/favicon.svg" alt="FileUni Logo" width={24} height={24} />
        </div>
        <div className="flex flex-col min-w-0">
          <span className="font-black text-lg tracking-tight leading-none">FileUni</span>
          <span className="text-sm text-amber-600 dark:text-amber-400 font-semibold uppercase tracking-wider mt-0.5">Admin</span>
        </div>
      </div>

      <nav className="flex-1 px-3 py-4 space-y-1 overflow-y-auto">
        {menuItems.map(item => {
          const Icon = item.icon;
          const isActive = activePage === item.id;

          return (
            <a
              key={item.id}
              href={`#${lang}/admin/${item.id}`}
              onClick={(e) => {
                e.preventDefault();
                handleNavClick();
                navigateTo(lang, item.id);
              }}
              className={`
                flex items-center gap-3 px-3 py-2.5 rounded-xl transition-all duration-200 group
                ${isActive
                  ? 'bg-primary text-primary-foreground shadow-md shadow-primary/25'
                  : 'text-muted-foreground hover:bg-accent hover:text-accent-foreground'
                }
              `}
            >
              <div className={`
                w-8 h-8 rounded-lg flex items-center justify-center transition-colors shrink-0
                ${isActive ? 'bg-primary-foreground/15' : 'bg-transparent group-hover:bg-accent-foreground/5'}
              `}>
                <Icon size={18} />
              </div>
              <span className="font-medium flex-1 text-sm">{item.label}</span>
              {isActive && <ChevronRight size={14} className="opacity-60" />}
            </a>
          );
        })}
      </nav>

      <div className="px-3 py-4 border-t border-border/50 space-y-1.5 flex-shrink-0">
        <a
          href={getUserUrl(lang, 'dashboard')}
          className="flex items-center gap-3 px-3 py-2.5 rounded-xl bg-blue-500/10 text-blue-600 dark:text-blue-400 border border-blue-500/15 text-sm font-semibold hover:bg-blue-500/15 transition-colors"
        >
          <div className="w-8 h-8 rounded-lg bg-blue-500/10 flex items-center justify-center shrink-0">
            <User size={16} />
          </div>
          <span>{t('nav.backToUser')}</span>
        </a>

        <div className="flex items-center gap-3 px-3 py-2.5">
          <div className="w-8 h-8 rounded-full bg-amber-500/10 flex items-center justify-center shrink-0">
            <Shield size={14} className="text-amber-600 dark:text-amber-400" />
          </div>
          <span className="truncate text-sm font-medium text-foreground/80">{username}</span>
        </div>

        <button
          type="button"
          onClick={handleLogout}
          className="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-muted-foreground hover:text-destructive hover:bg-destructive/10 transition-colors text-sm group"
        >
          <div className="w-8 h-8 rounded-lg flex items-center justify-center group-hover:bg-destructive/10 transition-colors shrink-0">
            <LogOut size={16} />
          </div>
          <span className="font-medium">{t('nav.logout')}</span>
        </button>
      </div>
    </>
  );

  return (
      <div className="min-h-screen bg-muted/30 flex flex-col lg:flex-row">
        {isMobileMenuOpen && (
          <button
            type="button"
            className="fixed inset-0 bg-black/40 backdrop-blur-sm z-40 lg:hidden"
            onClick={() => setIsMobileMenuOpen(false)}
            aria-label={t('nav.closeMenu')}
          />
        )}

      <aside className="hidden lg:flex w-[260px] bg-card/80 backdrop-blur-sm border-r border-border/50 flex-col h-screen sticky top-0 flex-shrink-0">
        <SidebarContent />
      </aside>

      <aside
        className={`
          fixed inset-y-0 left-0 z-50 w-[280px] bg-card border-r border-border/50 flex-col flex shadow-2xl
          transform transition-transform duration-300 ease-out
          lg:hidden
          ${isMobileMenuOpen ? 'translate-x-0' : '-translate-x-full'}
        `}
      >
        <button
          type="button"
          onClick={() => setIsMobileMenuOpen(false)}
          className="absolute top-5 right-3 p-1.5 hover:bg-muted rounded-lg z-10 text-muted-foreground"
        >
          <X size={20} />
        </button>
        <SidebarContent />
      </aside>

      <div className="flex-1 flex flex-col min-w-0 min-h-screen">
        <header
          className="h-16 border-b border-border/50 bg-card/60 backdrop-blur-sm px-6 flex items-center justify-between flex-shrink-0 sticky top-0 z-30"
          data-toast-top-anchor="true"
        >
          <div className="flex items-center gap-3">
            <button
              onClick={() => setIsMobileMenuOpen(true)}
              className="lg:hidden p-2 hover:bg-accent rounded-lg transition-colors"
              type="button"
            >
              <Menu size={22} />
            </button>
          </div>

          <div className="flex items-center gap-2">
            <LanguageMenuButton onLangChange={handleLangChange} />
            <ThemeToggleButton />
          </div>
        </header>

        <main className="flex-1 px-4 py-5 sm:px-6 md:px-8 md:py-8 lg:px-10 lg:py-10 overflow-auto">
          <div className="max-w-5xl mx-auto">
            {children}
          </div>
        </main>
      </div>
    </div>
  );
}
