import { useState, useEffect, createContext, useContext, useCallback } from 'react';
import LanguageMenuButton from './LanguageMenuButton';
import ThemeToggleButton from './ThemeToggleButton';
import {
   LayoutDashboard,
   Settings,
   MessageSquare,
   User,
   LogOut,
   Menu,
   X,
   ChevronRight,
   Shield
 } from 'lucide-react';

import { detectNavigatorLangPreference, parseLangPreference, readPreferenceCookie, writePreferenceCookie } from '../i18n/preferences';
import { getAdminUrl, getRoute } from '../i18n/routing';
import type { Lang } from '../i18n/routing';
import { appShellTranslations, type AppShellMessages } from '../i18n/app-shell';

type AppShellMessageKey = keyof AppShellMessages;

interface I18nContextType {
  lang: Lang;
  setLang: (l: Lang) => void;
  t: (key: AppShellMessageKey) => string;
}

const LangContext = createContext<I18nContextType>({
  lang: 'en',
  setLang: () => {},
  t: (k) => k
});


export const useI18n = () => useContext(LangContext);

interface AppShellProps {
  children: React.ReactNode;
  isAdmin?: boolean;
  username?: string;
}


export default function AppShell({ children, isAdmin, username }: AppShellProps) {
  const [lang, setLangState] = useState<Lang>('en');
  const [isMobileMenuOpen, setIsMobileMenuOpen] = useState(false);
  const [activeTab, setActiveTab] = useState('dashboard');

  useEffect(() => {

  }, []);

  useEffect(() => {
    const hashParts = window.location.hash.replace('#', '').split('/');
    let targetLang: Lang = 'en';

    const hashLang = parseLangPreference(hashParts[0]);
    if (hashLang) {
      targetLang = hashLang;
    } else {
      const cookieLang = parseLangPreference(readPreferenceCookie('lang'));
      targetLang = cookieLang || detectNavigatorLangPreference(navigator.language);
    }

    setLangState(targetLang);
    setActiveTab(hashParts[1] || 'dashboard');

    if (!window.location.hash || window.location.hash === '#') {
      window.location.hash = `${targetLang}/dashboard`;
    }
  }, []);

  useEffect(() => {
    const handleHashChange = () => {
      const parts = window.location.hash.replace('#', '').split('/');
      const nextLang = parseLangPreference(parts[0]);
      if (nextLang) setLangState(nextLang);
      if (parts[1]) {
        setActiveTab(parts[1]);
      }
    };

    window.addEventListener('hashchange', handleHashChange);
    return () => window.removeEventListener('hashchange', handleHashChange);
  }, []);


  const setLang = useCallback((newLang: Lang) => {
    setLangState(newLang);
    writePreferenceCookie('lang', newLang);

    const currentHash = window.location.hash.replace('#', '');
    const parts = currentHash.split('/');
    const tab = parts[1] || 'dashboard';
    window.location.hash = `${newLang}/${tab}`;
  }, []);


  const handleLogout = useCallback(async () => {
    await fetch('/api/auth/logout', { method: 'POST' });
    window.location.href = getRoute('home', lang);
  }, [lang]);


  const handleNavClick = useCallback((tabId: string) => {
    setActiveTab(tabId);
    setIsMobileMenuOpen(false);
    window.location.hash = `${lang}/${tabId}`;
  }, [lang]);


  const t = useCallback((key: AppShellMessageKey) => appShellTranslations[lang][key], [lang]);

  const menuItems = [
    { id: 'dashboard', icon: LayoutDashboard, label: t('nav.dashboard') },
    { id: 'feedback', icon: MessageSquare, label: t('nav.feedback') },
    { id: 'settings', icon: Settings, label: t('nav.settings') },
  ];


  const SidebarContent = () => (
    <>
      {}
      <div className="h-16 flex items-center gap-3 px-5 border-b border-border/50 flex-shrink-0">
        <div className="w-9 h-9 flex items-center justify-center rounded-xl bg-primary/10 shrink-0">
          <img src="/favicon.svg" alt="FileUni Logo" width={24} height={24} />
        </div>
        <div className="flex flex-col min-w-0">
          <span className="font-black text-lg tracking-tight leading-none">{t('app.name')}</span>
          <span className="text-sm text-muted-foreground font-medium tracking-wider uppercase mt-0.5">{t('app.userCenter')}</span>
        </div>
      </div>

      {}
      <nav className="flex-1 px-3 py-4 space-y-1 overflow-y-auto">
        {menuItems.map((item) => {
          const Icon = item.icon;
          const isActive = activeTab === item.id;

          return (
            <button
              key={item.id}
              type="button"
              onClick={() => handleNavClick(item.id)}
              className={`
                w-full flex items-center gap-3 px-3 py-2.5 rounded-xl transition-all duration-200 group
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
              <span className="font-medium flex-1 text-left text-sm">{item.label}</span>
              {isActive && <ChevronRight size={14} className="opacity-60" />}
            </button>
          );
        })}
      </nav>

      {}
      <div className="px-3 py-4 border-t border-border/50 space-y-1.5 flex-shrink-0">
        {}
        {isAdmin && (
          <a
            href={getAdminUrl(lang, 'dashboard')}
            className="flex items-center gap-3 px-3 py-2.5 rounded-xl bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/15 text-sm font-semibold hover:bg-amber-500/15 transition-colors"
          >
            <div className="w-8 h-8 rounded-lg bg-amber-500/10 flex items-center justify-center shrink-0">
              <Shield size={16} />
            </div>
            <span>{t('nav.admin')}</span>
          </a>
        )}

        {}
        <div className="flex items-center gap-3 px-3 py-2.5">
          <div className="w-8 h-8 rounded-full bg-muted flex items-center justify-center shrink-0">
            <User size={14} className="text-muted-foreground" />
          </div>
          <span className="truncate text-sm font-medium text-foreground/80">{username || 'User'}</span>
        </div>

        {}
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
    <LangContext.Provider value={{ lang, setLang, t }}>
      <div className="min-h-screen bg-muted/30 flex flex-col lg:flex-row">
        {}
        {isMobileMenuOpen && (
          <button
            type="button"
            className="fixed inset-0 bg-black/40 backdrop-blur-sm z-40 lg:hidden"
            aria-label={t('nav.closeMenu')}
            onClick={() => setIsMobileMenuOpen(false)}
          />
        )}

        {}
        <aside className="hidden lg:flex w-[260px] bg-card/80 backdrop-blur-sm border-r border-border/50 flex-col h-screen sticky top-0 flex-shrink-0">
          <SidebarContent />
        </aside>

        {}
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
            aria-label={t('nav.closeMenu')}
          >
            <X size={20} />
          </button>
          <SidebarContent />
        </aside>

        {}
        <div className="flex-1 flex flex-col min-w-0 min-h-screen">
          {}
          <header
            className="h-16 border-b border-border/50 bg-card/60 backdrop-blur-sm px-6 flex items-center justify-between flex-shrink-0 sticky top-0 z-30"
            data-toast-top-anchor="true"
          >
            {}
            <div className="flex items-center gap-3">
              <button
                onClick={() => setIsMobileMenuOpen(true)}
                className="lg:hidden p-2 hover:bg-accent rounded-lg transition-colors"
                type="button"
              >
                <Menu size={22} />
              </button>
            </div>

            {}
            <div className="flex items-center gap-2">
              <LanguageMenuButton onLangChange={setLang} />
              <ThemeToggleButton />
            </div>
          </header>

          {}
          <main className="flex-1 px-4 py-5 sm:px-6 md:px-8 md:py-8 lg:px-10 lg:py-10 overflow-auto">
            <div className="max-w-5xl mx-auto">
              {children}
            </div>
          </main>
        </div>
      </div>
    </LangContext.Provider>
  );
}
