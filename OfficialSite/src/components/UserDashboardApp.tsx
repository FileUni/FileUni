import { useState, useEffect } from 'react';
import { MessageSquare, ShieldCheck } from 'lucide-react';
import AppShell, { useI18n } from './AppShell';
import SettingsForm from './SettingsForm';
import FeedbackForm from './FeedbackForm';
import { getUserDashboardCopy } from '../i18n/user';


interface UserProfile {
  id: number;
  username: string;
  email: string | null;
  role: string;
  email_verified: number;
}


const DashboardHome = ({ user }: { user: UserProfile }) => {
  const { lang } = useI18n();
  const [stats, setStats] = useState({ feedbacks: -1 });
  const [loading, setLoading] = useState(true);

  useEffect(() => {

    const fetchStats = async () => {
      try {
        const feedbacksRes = await fetch('/api/feedback/list');

        let feedbackCount = 0;

        if (feedbacksRes.ok) {
          const feedbacks = await feedbacksRes.json();
          feedbackCount = Array.isArray(feedbacks) ? feedbacks.length : 0;
        }

        setStats({ feedbacks: feedbackCount });
      } catch (e) {
        console.error('Failed to fetch dashboard stats:', e);
        setStats({ feedbacks: 0 });
      } finally {
        setLoading(false);
      }
    };
    fetchStats();
  }, []);

  const isVerified = user.email_verified === 1;

  const dt = getUserDashboardCopy(lang, user.username);


  const renderStat = (value: number) => {
    if (loading) {
      return <div className="h-9 w-14 bg-muted animate-pulse rounded-lg" />;
    }
    return <div className="text-3xl font-bold tracking-tight text-foreground">{value >= 0 ? value : 0}</div>;
  };

  return (
    <div className="space-y-8">
      {}
      <div className="pb-2">
        <h1 className="text-2xl md:text-3xl font-bold tracking-tight">{dt.welcome}</h1>
        <p className="text-muted-foreground mt-1.5 text-sm">{dt.subtitle}</p>
      </div>

      {}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4 md:gap-5">
        <div className="bg-card border border-border/60 rounded-2xl p-5 md:p-6 hover:border-border transition-colors">
           <div className="flex items-center justify-between mb-4">
             <div className="text-sm font-semibold text-muted-foreground uppercase tracking-wider">{dt.feedbacks}</div>
             <div className="w-8 h-8 rounded-lg bg-blue-500/10 flex items-center justify-center">
               <MessageSquare size={14} className="text-blue-500" />
             </div>
           </div>
           {renderStat(stats.feedbacks)}
           <a href={`#${lang}/feedback`} className="text-sm font-semibold text-primary mt-4 flex items-center gap-1 hover:gap-2 transition-all">
             {dt.viewFeedback}
           </a>
        </div>
        <div className="bg-card border border-border/60 rounded-2xl p-5 md:p-6 hover:border-border transition-colors">
           <div className="flex items-center justify-between mb-4">
             <div className="text-sm font-semibold text-muted-foreground uppercase tracking-wider">{dt.account}</div>
             <div className={`w-8 h-8 rounded-lg flex items-center justify-center ${isVerified ? 'bg-green-500/10' : 'bg-yellow-500/10'}`}>
               <ShieldCheck size={14} className={isVerified ? 'text-green-500' : 'text-yellow-500'} />
             </div>
           </div>
           {isVerified ? (
             <>
               <div className="text-lg font-bold text-green-600 dark:text-green-400 mt-1 flex items-center gap-2">
                 <span className="w-2 h-2 rounded-full bg-green-500 shrink-0" />
                 {dt.verified}
               </div>
               <div className="text-sm text-muted-foreground mt-2 truncate">
                 {user.email || dt.noEmail}
               </div>
             </>
           ) : (
             <>
               <div className="text-lg font-bold text-yellow-600 dark:text-yellow-400 mt-1 flex items-center gap-2">
                 <span className="w-2 h-2 rounded-full bg-yellow-500 animate-pulse shrink-0" />
                 {dt.unverified}
               </div>
               <a href={`#${lang}/settings`} className="text-sm font-semibold text-primary mt-2 hover:underline block">
                 {dt.verifyTip} →
               </a>
             </>
           )}
        </div>
      </div>
    </div>
  );
};


export default function UserDashboardApp({ user }: { user: UserProfile }) {
  const [tab, setTab] = useState('dashboard');

  useEffect(() => {
    const handleHash = () => {
      const parts = window.location.hash.replace('#', '').split('/');
      setTab(parts[1] || 'dashboard');
    };
    handleHash();
    window.addEventListener('hashchange', handleHash);
    return () => window.removeEventListener('hashchange', handleHash);
  }, []);


  const renderContent = () => {
    switch (tab) {
      case 'dashboard': return <DashboardHome user={user} />;
      case 'feedback': return <FeedbackForm />;
      case 'settings': return <SettingsForm />;
      default: return <DashboardHome user={user} />;
    }
  };

  return (
    <AppShell isAdmin={user.role === 'admin'} username={user.username}>
      {renderContent()}
    </AppShell>
  );
}
