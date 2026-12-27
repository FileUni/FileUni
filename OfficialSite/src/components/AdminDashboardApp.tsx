import { useState, useEffect, createContext, useContext } from 'react';
import AdminUserEditModal from './AdminUserEditModal';
import AdminShell from './admin/AdminShell';


import AdminDashboardHome from './admin/AdminDashboardHome';
import AdminUsersTab from './admin/AdminUsersTab';
import AdminFeedbackTab from './admin/AdminFeedbackTab';
import AdminMaintenanceTab from './admin/AdminMaintenanceTab';
import { detectNavigatorLangPreference, parseLangPreference, readPreferenceCookie } from '../i18n/preferences';
import type { Lang } from '../i18n/routing';
import { adminDashboardTranslationsEn, getAdminDashboardMessages } from '../i18n/admin';


export interface AdminUser {
  id: number;
  username: string;
  email: string | null;
  role: string;
  created_at: string;
  deleted_at: string | null;
}


export interface FeedbackItem {
  id: number;
  user_id: number;
  username?: string;
  title: string;
  content: string;
  status: string;
  created_at: string;
  updated_at: string | null;
  user_deleted?: string | null;
}

export interface FeedbackReply {
  id: number;
  feedback_id: number;
  user_id: number;
  username: string;
  content: string;
  created_at: string;
}

export interface FeedbackAttachment {
  id: number;
  feedback_id: number;
  file_name: string;
  r2_key: string;
  created_at: string;
}


export const AdminLangContext = createContext<{
  lang: Lang;
  setLang: (l: Lang) => void;
  t: (key: string) => string;
}>({ lang: 'en', setLang: () => {}, t: (k) => k });


export const useAdminI18n = () => useContext(AdminLangContext);


export function parseAdminHash(hash: string): { lang: Lang; page: string; subId?: string } {
  const raw = hash.replace('#', '');
  const parts = raw.split('/');
  const parsedLang = parseLangPreference(parts[0]);
  const lang: Lang = parsedLang || 'en';

  const page = parts[2] || 'dashboard';
  const subId = parts[3] || undefined;
  return { lang, page, ...(subId ? { subId } : {}) };
}


export function navigateTo(lang: Lang, page: string, subId?: string) {
  const path = subId ? `${lang}/admin/${page}/${subId}` : `${lang}/admin/${page}`;
  window.location.hash = path;
}


interface AdminDashboardAppProps {
  user: { username: string; role: string };
}


export default function AdminDashboardApp({ user }: AdminDashboardAppProps) {
  const [lang, setLangState] = useState<Lang>('en');
  const [page, setPage] = useState('dashboard');
  const [subId, setSubId] = useState<string | undefined>();


  useEffect(() => {
    const syncHash = () => {
      const parsed = parseAdminHash(window.location.hash);
      setLangState(parsed.lang);
      setPage(parsed.page);
      setSubId(parsed.subId);
    };


    if (!window.location.hash || window.location.hash === '#') {
      const cookieLang = parseLangPreference(readPreferenceCookie('lang'));
      const initLang: Lang = cookieLang || detectNavigatorLangPreference(navigator.language);
      window.location.hash = `${initLang}/admin/dashboard`;
    }

    syncHash();
    window.addEventListener('hashchange', syncHash);
    return () => window.removeEventListener('hashchange', syncHash);
  }, []);


  const setLang = (l: Lang) => {
    setLangState(l);
  };

  const adminMessages = getAdminDashboardMessages(lang);


  const t = (key: string) => adminMessages[key] || adminDashboardTranslationsEn[key] || key;


  const renderContent = () => {
    switch (page) {
      case 'dashboard': return <AdminDashboardHome />;
      case 'users': return <AdminUsersTab />;
      case 'feedback': return <AdminFeedbackTab {...(subId ? { feedbackId: subId } : {})} />;
      case 'cleanup': return <AdminMaintenanceTab />;
      default: return <AdminDashboardHome />;
    }
  };

  return (
    <AdminLangContext.Provider value={{ lang, setLang, t }}>
      <AdminShell activePage={page} lang={lang} setLang={setLang} username={`[ADMIN] ${user.username}`}>
        {renderContent()}
      </AdminShell>
      <AdminUserEditModal lang={lang} />
    </AdminLangContext.Provider>
  );
}
