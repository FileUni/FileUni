import { useState, useEffect } from 'react';
import { Users, MessageSquare, ChevronRight } from 'lucide-react';
import { useAdminI18n, navigateTo } from '../AdminDashboardApp';
import type { AdminUser, FeedbackItem } from '../AdminDashboardApp';
import { readJson } from '../../lib/http';


export default function AdminDashboardHome() {
  const { t, lang } = useAdminI18n();
  const [stats, setStats] = useState({ users: 0, openFeedback: 0 });

  useEffect(() => {


    const fetchStats = async () => {
      try {
        const [usersRes, feedbackRes] = await Promise.all([
          fetch('/api/admin/users/list'),
          fetch('/api/admin/feedback/list'),
        ]);
        const users = await readJson<AdminUser[]>(usersRes);
        const feedbacks = await readJson<FeedbackItem[]>(feedbackRes);
        setStats({
          users: Array.isArray(users) ? users.filter(u => !u.deleted_at).length : 0,
          openFeedback: Array.isArray(feedbacks) ? feedbacks.filter(f => f.status === 'open').length : 0,
        });
      } catch {  }
    };
    fetchStats();
  }, []);

  const modules = [
    {
      name: t('dash.userMgmt'), desc: t('dash.userDesc'),
      icon: Users, page: 'users', count: stats.users, highlight: false,
    },
    {
      name: t('dash.feedbackMgmt'), desc: t('dash.feedbackDesc'),
      icon: MessageSquare, page: 'feedback', count: stats.openFeedback, highlight: stats.openFeedback > 0,
    },
  ];

  return (
    <div className="space-y-8">
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2">
        <div>
          <h1 className="text-2xl md:text-3xl font-bold tracking-tight">{t('dash.title')}</h1>
          <p className="text-muted-foreground mt-1.5 text-sm">{t('dash.subtitle')}</p>
        </div>
        <div className="px-3 py-1.5 bg-green-500/10 text-green-600 dark:text-green-400 rounded-lg border border-green-500/15 text-sm font-semibold flex items-center gap-1.5 shrink-0 self-start">
          <span className="w-1.5 h-1.5 rounded-full bg-green-500" />
          {t('dash.systemHealthy')}
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 md:gap-5">
        {modules.map(m => (
          <button
            type="button"
            key={m.page}
            onClick={() => navigateTo(lang, m.page)}
            className={`
              p-5 md:p-6 border border-border/60 rounded-2xl bg-card transition-all duration-200 group
              relative overflow-hidden text-left hover:border-border hover:shadow-sm
              ${m.highlight ? 'ring-1 ring-primary/20 border-primary/30' : ''}
            `}
          >
            {m.highlight && (
              <div className="absolute top-4 right-4 flex h-2 w-2">
                <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-primary opacity-75" />
                <span className="relative inline-flex rounded-full h-2 w-2 bg-primary" />
              </div>
            )}
            <div className={`
              w-10 h-10 rounded-xl flex items-center justify-center mb-4 transition-colors
              ${m.highlight
                ? 'bg-primary text-primary-foreground'
                : 'bg-primary/10 text-primary group-hover:bg-primary group-hover:text-primary-foreground'
              }
            `}>
              <m.icon className="h-5 w-5" />
            </div>
            <h3 className="text-base font-bold mb-1">{m.name}</h3>
            <p className="text-sm text-muted-foreground mb-5 leading-relaxed">{m.desc}</p>
            <div className="flex items-center justify-between">
              <span className="text-2xl font-bold tracking-tight">{m.count}</span>
              <span className="flex items-center gap-0.5 text-sm font-semibold text-primary opacity-0 group-hover:opacity-100 transition-opacity">
                {t('dash.manage')} <ChevronRight className="h-3.5 w-3.5" />
              </span>
            </div>
          </button>
        ))}
      </div>
    </div>
  );
}
