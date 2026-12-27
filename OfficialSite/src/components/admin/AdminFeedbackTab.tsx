import { useState, useEffect } from 'react';
import {
  Search,
  Clock,
  CheckCircle,
  User,
  ArrowLeft,
  Send,
  XCircle,
  Loader2
} from 'lucide-react';
import { useAdminI18n, navigateTo } from '../AdminDashboardApp';
import type { FeedbackItem } from '../AdminDashboardApp';
import { readJson, type ApiMessagePayload } from '../../lib/http';

interface AdminFeedbackTabProps {
  feedbackId?: string;
}


export default function AdminFeedbackTab({ feedbackId }: AdminFeedbackTabProps) {
  const { t, lang } = useAdminI18n();
  const [feedbacks, setFeedbacks] = useState<FeedbackItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [search, setSearch] = useState('');
  const [replyContent, setReplyContent] = useState('');
  const [submitting, setSubmitting] = useState(false);


  useEffect(() => {
    fetch('/api/admin/feedback/list')
      .then((response) => readJson<FeedbackItem[]>(response))
      .then((data) => { setFeedbacks(Array.isArray(data) ? data : []); setLoading(false); })
      .catch(() => { setFeedbacks([]); setLoading(false); });
  }, []);


  useEffect(() => {
    const handler = (e: Event) => {
      const detail = (e as CustomEvent).detail;
      if (typeof detail === 'string') setSearch(detail);
    };
    window.addEventListener('admin-search', handler);
    return () => window.removeEventListener('admin-search', handler);
  }, []);

  const filtered = feedbacks.filter(f => {
    if (!search) return true;
    const q = search.toLowerCase();
    return f.title.toLowerCase().includes(q) || f.content.toLowerCase().includes(q) || (f.username || '').toLowerCase().includes(q);
  });


  const sorted = [...filtered].sort((a, b) => {
    if (a.status === 'open' && b.status !== 'open') return -1;
    if (a.status !== 'open' && b.status === 'open') return 1;
    return new Date(b.created_at).getTime() - new Date(a.created_at).getTime();
  });

  const openCount = feedbacks.filter(f => f.status === 'open').length;


  const getStatusStyle = (status: string) => {
    switch (status) {
      case 'replied': return 'text-green-600 bg-green-100 dark:bg-green-900/30 dark:text-green-400 border-green-200 dark:border-green-800';
      case 'closed': return 'text-gray-600 bg-gray-100 dark:bg-gray-900/30 dark:text-gray-400 border-gray-200 dark:border-gray-800';
      default: return 'text-blue-600 bg-blue-100 dark:bg-blue-900/30 dark:text-blue-400 border-blue-200 dark:border-blue-800 ring-4 ring-blue-500/10 animate-pulse';
    }
  };


  const getStatusLabel = (status: string) => {
    switch (status) {
      case 'replied': return t('feedback.replied');
      case 'closed': return t('feedback.closed');
      default: return t('feedback.pending');
    }
  };


  const currentFeedback = feedbackId ? feedbacks.find(f => String(f.id) === feedbackId) : null;


  const handleSendReply = async () => {
    if (!replyContent.trim() || submitting || !feedbackId) return;
    setSubmitting(true);
    try {
      const res = await fetch('/api/admin/feedback/reply', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ feedbackId: parseInt(feedbackId), content: replyContent }),
      });
      if (res.ok) {
        setReplyContent('');

        fetch('/api/admin/feedback/list')
          .then((response) => readJson<FeedbackItem[]>(response))
          .then((data) => setFeedbacks(Array.isArray(data) ? data : []));
      } else {
        const data = await readJson<ApiMessagePayload>(res);
        alert(data.error || t('common.error'));
      }
    } catch { alert(t('common.error')); }
    setSubmitting(false);
  };


  const handleStatusChange = async (newStatus: string) => {
    const msg = newStatus === 'closed' ? t('feedback.confirmClose') : t('feedback.confirmReopen');
    if (!confirm(msg) || !feedbackId) return;
    try {
      const res = await fetch('/api/admin/feedback/status', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ feedbackId: parseInt(feedbackId), status: newStatus }),
      });
      if (res.ok) {

        fetch('/api/admin/feedback/list')
          .then((response) => readJson<FeedbackItem[]>(response))
          .then((data) => setFeedbacks(Array.isArray(data) ? data : []));
      }
      else alert(t('common.error'));
    } catch { alert(t('common.error')); }
  };


  if (feedbackId) {
    if (!currentFeedback) {
      return (
        <div className="text-center py-20">
          <p className="text-muted-foreground">{t('feedback.noFeedback')}</p>
          <button type="button" onClick={() => navigateTo(lang, 'feedback')} className="mt-4 text-primary font-bold hover:underline">{t('feedback.backToList')}</button>
        </div>
      );
    }


    const detailStatusStyle = (status: string) => {
      switch (status) {
        case 'replied': return 'bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-400';
        case 'closed': return 'bg-gray-100 text-gray-700 dark:bg-gray-900/30 dark:text-gray-400';
        default: return 'bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-400';
      }
    };


    const detailStatusLabel = (status: string) => {
      switch (status) {
        case 'replied': return t('feedback.replied');
        case 'closed': return t('feedback.closed');
        default: return t('feedback.open');
      }
    };

    return (
      <div className="max-w-4xl mx-auto space-y-6">
        <button type="button" onClick={() => navigateTo(lang, 'feedback')} className="inline-flex items-center gap-2 text-sm text-muted-foreground hover:text-primary transition-colors">
          <ArrowLeft className="h-4 w-4" /> {t('feedback.backToList')}
        </button>

        <div className="p-8 border rounded-3xl bg-card shadow-sm">
          <div className="flex justify-between items-start mb-6">
            <div>
              <h1 className="text-2xl font-bold mb-2">{currentFeedback.title}</h1>
              <div className="flex items-center gap-3 text-sm text-muted-foreground flex-wrap">
                <span className="flex items-center gap-1 font-medium text-primary bg-primary/5 px-2 py-0.5 rounded">
                  <User className="h-3.5 w-3.5" /> {currentFeedback.username || `User ${currentFeedback.user_id}`}
                </span>
                {currentFeedback.user_deleted && (
                  <span className="text-sm font-bold bg-red-100 text-red-600 dark:bg-red-900/30 dark:text-red-400 px-2 py-0.5 rounded">{t('feedback.userDeleted')}</span>
                )}
                <span>{new Date(currentFeedback.created_at).toLocaleString()}</span>
              </div>
            </div>
            <span className={`px-3 py-1 rounded-full text-sm font-bold uppercase tracking-wider ${detailStatusStyle(currentFeedback.status)}`}>
              {detailStatusLabel(currentFeedback.status)}
            </span>
          </div>

          <div className="prose dark:prose-invert max-w-none mb-8 p-4 bg-muted/30 rounded-xl border border-dashed">
            <p className="whitespace-pre-wrap">{currentFeedback.content}</p>
          </div>

          {}
          <div className="border-t pt-8">
            <h4 className="text-sm font-bold text-muted-foreground uppercase tracking-widest mb-6">{t('feedback.conversation')}</h4>

            <div className="space-y-4 mb-8">
              <p className="text-center text-sm text-muted-foreground py-4 italic">{t('feedback.noReplies')}</p>
            </div>

            <div className="space-y-4">
              <textarea
                value={replyContent}
                onChange={e => setReplyContent(e.target.value)}
                className="w-full p-4 border rounded-2xl bg-background min-h-[120px] focus:ring-2 focus:ring-primary/50 outline-none transition-all shadow-inner"
                placeholder={t('feedback.replyPlaceholder')}
              />
              <div className="flex flex-col sm:flex-row gap-3">
                <button
                  type="button"
                  onClick={handleSendReply}
                  disabled={submitting || !replyContent.trim()}
                  className="flex-1 flex items-center justify-center gap-2 px-6 py-3 bg-primary text-white rounded-xl font-bold hover:bg-primary/90 transition-all shadow-lg shadow-primary/20 disabled:opacity-50"
                >
                  {submitting ? <Loader2 className="h-4 w-4 animate-spin" /> : <Send className="h-4 w-4" />}
                  {t('feedback.sendReply')}
                </button>
                {currentFeedback.status !== 'closed' ? (
                  <button
                    type="button"
                    onClick={() => handleStatusChange('closed')}
                    className="flex items-center justify-center gap-2 px-6 py-3 border rounded-xl font-bold hover:bg-muted transition-all"
                  >
                    <XCircle className="h-4 w-4" /> {t('feedback.closeFeedback')}
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => handleStatusChange('open')}
                    className="flex items-center justify-center gap-2 px-6 py-3 border rounded-xl font-bold hover:bg-muted transition-all"
                  >
                    <CheckCircle className="h-4 w-4" /> {t('feedback.reopenFeedback')}
                  </button>
                )}
              </div>
            </div>
          </div>
        </div>
      </div>
    );
  }


  if (loading) {
    return <div className="flex items-center justify-center py-20"><Loader2 className="animate-spin h-8 w-8 text-muted-foreground" /></div>;
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div>
          <h2 className="text-2xl font-bold mb-1">{t('feedback.title')}</h2>
          <p className="text-muted-foreground text-sm">
            {t('feedback.subtitle')}
            {openCount > 0 && (
              <span className="ml-2 px-2 py-0.5 rounded-full bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-400 text-sm font-bold animate-pulse">
                {openCount} {t('feedback.openItems')}
              </span>
            )}
          </p>
        </div>
        <div className="relative w-full md:w-80">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-muted-foreground" />
          <input
            type="text"
            value={search}
            onChange={e => setSearch(e.target.value)}
            placeholder={t('feedback.search')}
            className="w-full pl-10 pr-4 py-2 border rounded-xl bg-card focus:ring-2 focus:ring-primary/20 outline-none text-sm"
          />
        </div>
      </div>

      {sorted.length === 0 ? (
        <div className="text-center py-20 border rounded-2xl bg-card border-dashed">
          <p className="text-muted-foreground">{t('feedback.noFeedback')}</p>
        </div>
      ) : (
        <div className="grid gap-4">
          {sorted.map(f => (
            <button
              type="button"
              key={f.id}
              onClick={() => navigateTo(lang, 'feedback', String(f.id))}
              className={`w-full text-left p-6 border rounded-2xl bg-card hover:border-primary transition-all group shadow-sm ${f.status === 'open' ? 'border-primary/20 bg-primary/5 shadow-primary/5' : ''} ${f.user_deleted ? 'opacity-70' : ''}`}
            >
              <div className="flex justify-between items-start">
                <div className="flex-1">
                  <div className="flex items-center gap-2 mb-3 flex-wrap">
                    <div className="flex items-center gap-1.5 text-sm font-black uppercase tracking-widest text-primary bg-primary/10 px-2.5 py-1 rounded-md">
                      <User className="h-3 w-3" /> {f.username || `User ${f.user_id}`}
                    </div>
                    {f.user_deleted && (
                      <span className="text-sm font-bold bg-red-100 text-red-600 dark:bg-red-900/30 dark:text-red-400 px-2 py-0.5 rounded">{t('feedback.userDeleted')}</span>
                    )}
                    <span className="text-sm text-muted-foreground font-medium uppercase tracking-tighter">{new Date(f.created_at).toLocaleString()}</span>
                  </div>
                  <h3 className="font-bold text-xl mb-2 group-hover:text-primary transition-colors">{f.title}</h3>
                  <p className="text-sm text-muted-foreground line-clamp-2 leading-relaxed">{f.content}</p>
                </div>
                <div className="flex items-center gap-2 ml-4">
                  <span className={`flex items-center gap-1 text-sm font-black px-3 py-1.5 rounded-full uppercase tracking-widest border ${getStatusStyle(f.status)}`}>
                    {f.status === 'open' && <Clock className="h-3.5 w-3.5" />}
                    {f.status === 'replied' && <CheckCircle className="h-3.5 w-3.5" />}
                    {getStatusLabel(f.status)}
                  </span>
                </div>
              </div>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
