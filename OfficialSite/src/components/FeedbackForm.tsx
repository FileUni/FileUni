import { useCallback, useEffect, useMemo, useState } from 'react';
import { ArrowRight, CheckCircle2, MessageSquarePlus } from 'lucide-react';

import { useI18n } from './AppShell';
import ImageUploader from './ImageUploader';
import { getFeedbackFormMessages, getFeedbackListMessages } from '../i18n/user';
import { translatePath } from '../i18n/routing';
import { readJson, type ApiMessagePayload } from '../lib/http';

type FeedbackRecord = {
  id: number;
  title: string;
  content: string;
  status: 'open' | 'replied' | 'closed';
  created_at: string;
  updated_at: string;
  reply_count: number;
  latest_reply_content: string | null;
  latest_reply_at: string | null;
};

type Props = {
  lang?: import('../i18n/core').SupportedLocale | undefined;
};

function getFeedbackStatusClass(status: FeedbackRecord['status']): string {
  if (status === 'replied') {
    return 'bg-green-500/10 text-green-600 border border-green-500/20';
  }
  if (status === 'closed') {
    return 'bg-zinc-500/10 text-zinc-600 dark:text-zinc-300 border border-zinc-500/20';
  }
  return 'bg-amber-500/10 text-amber-600 border border-amber-500/20';
}


export default function FeedbackForm({ lang }: Props) {
  const { lang: contextLang } = useI18n();
  const resolvedLang = lang || contextLang;
  const [title, setTitle] = useState('');
  const [content, setContent] = useState('');
  const [files, setFiles] = useState<File[]>([]);
  const [feedbacks, setFeedbacks] = useState<FeedbackRecord[]>([]);
  const [view, setView] = useState<'list' | 'new'>('list');
  const [listLoading, setListLoading] = useState(true);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [successOpen, setSuccessOpen] = useState(false);

  const i18n = getFeedbackFormMessages(resolvedLang);
  const listI18n = getFeedbackListMessages(resolvedLang);
  const statusLabels = useMemo(
    () => ({
      open: listI18n.status_open,
      replied: listI18n.status_replied,
      closed: listI18n.status_closed,
    }),
    [listI18n],
  );

  const fetchFeedbacks = useCallback(async () => {
    setListLoading(true);
    try {
      const res = await fetch('/api/feedback/list');
      if (!res.ok) {
        throw new Error('Failed to fetch feedback list');
      }
      const data = await readJson<FeedbackRecord[]>(res);
      setFeedbacks(Array.isArray(data) ? data : []);
    } catch (fetchError) {
      console.error('Fetch feedback list failed:', fetchError);
      setFeedbacks([]);
    } finally {
      setListLoading(false);
    }
  }, []);

  useEffect(() => {
    void fetchFeedbacks();
  }, [fetchFeedbacks]);


  const handleSubmit = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    setLoading(true);
    setError('');

    const formData = new FormData();
    formData.append('title', title);
    formData.append('content', content);
    files.forEach((file) => {
      formData.append('files', file);
    });

    try {
      const res = await fetch('/api/feedback/submit', {
        method: 'POST',
        body: formData,
      });
      const data = await readJson<ApiMessagePayload>(res);
      if (res.ok) {
        setTitle('');
        setContent('');
        setFiles([]);
        setView('list');
        setSuccessOpen(true);
        await fetchFeedbacks();
      } else {
        setError(data.error || i18n.submissionFailed);
      }
    } catch (err) {
      setError(i18n.errorOccurred);
    } finally {
      setLoading(false);
    }
  };

  if (view === 'list') {
    return (
      <>
        <div className="space-y-8">
          <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
            <div className="space-y-1">
              <h1 className="text-3xl font-black tracking-tight">{listI18n.title}</h1>
              <p className="text-sm text-muted-foreground">{listI18n.subtitle}</p>
            </div>
            <button
              type="button"
              onClick={() => {
                setError('');
                setView('new');
              }}
              className="inline-flex items-center justify-center gap-2 rounded-xl bg-primary px-5 py-2.5 font-bold text-primary-foreground shadow-lg shadow-primary/20 transition-all hover:bg-primary/90"
            >
              <MessageSquarePlus size={18} />
              {listI18n.newFeedback}
            </button>
          </div>

          {listLoading ? (
            <div className="grid gap-4">
              {[1, 2, 3].map((item) => (
                <div key={item} className="h-36 animate-pulse rounded-2xl border bg-muted/40" />
              ))}
            </div>
          ) : feedbacks.length === 0 ? (
            <div className="rounded-3xl border-2 border-dashed bg-card py-20 text-center">
              <p className="font-medium text-muted-foreground">{listI18n.noFeedbacks}</p>
              <button
                type="button"
                onClick={() => setView('new')}
                className="mt-4 font-bold text-primary hover:underline"
              >
                {listI18n.newFeedback}
              </button>
            </div>
          ) : (
            <div className="grid gap-5">
              {feedbacks.map((feedback) => (
                <article key={feedback.id} className="rounded-2xl border bg-card p-6 shadow-sm transition-all hover:shadow-md">
                  <div className="flex flex-col gap-4 md:flex-row md:items-start md:justify-between">
                    <div className="min-w-0 space-y-3">
                      <div className="flex flex-wrap items-center gap-3">
                        <h2 className="truncate text-xl font-bold">{feedback.title}</h2>
                        <span className={`rounded-full px-3 py-1 text-sm font-black tracking-wide ${getFeedbackStatusClass(feedback.status)}`}>
                          {statusLabels[feedback.status]}
                        </span>
                      </div>
                      <p className="line-clamp-2 text-sm text-muted-foreground">{feedback.content}</p>
                    </div>
                    <a
                      href={translatePath(`/user/feedback/${feedback.id}`, resolvedLang)}
                      className="inline-flex shrink-0 items-center gap-2 rounded-xl border px-4 py-2 text-sm font-bold transition-colors hover:bg-muted"
                    >
                      {listI18n.viewDetail}
                      <ArrowRight size={16} />
                    </a>
                  </div>

                  <div className="mt-6 grid gap-4 text-sm md:grid-cols-3">
                    <div>
                      <p className="mb-1 text-muted-foreground">{listI18n.submittedAt}</p>
                      <p className="font-bold">{new Date(feedback.created_at).toLocaleString()}</p>
                    </div>
                    <div>
                      <p className="mb-1 text-muted-foreground">{listI18n.replyCount}</p>
                      <p className="font-bold">{feedback.reply_count}</p>
                    </div>
                    <div>
                      <p className="mb-1 text-muted-foreground">{listI18n.latestReply}</p>
                      <p className="font-bold">{feedback.latest_reply_at ? new Date(feedback.latest_reply_at).toLocaleString() : listI18n.noReplyYet}</p>
                    </div>
                  </div>

                  <div className="mt-5 rounded-2xl border bg-muted/20 p-4">
                    <p className="mb-2 text-sm font-bold text-muted-foreground">{listI18n.latestReply}</p>
                    <p className="whitespace-pre-wrap text-sm leading-6 text-foreground/90">
                      {feedback.latest_reply_content || listI18n.noReplyYet}
                    </p>
                  </div>
                </article>
              ))}
            </div>
          )}
        </div>

        {successOpen && (
          <div className="fixed inset-0 z-[100] flex items-center justify-center p-4">
            <button
              type="button"
              className="absolute inset-0 bg-background/80 backdrop-blur-sm"
              onClick={() => setSuccessOpen(false)}
              aria-label={listI18n.close}
            />
            <div className="relative w-full max-w-md rounded-3xl border bg-card p-6 shadow-2xl">
              <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-full bg-green-500/10 text-green-600 dark:text-green-400">
                <CheckCircle2 size={24} />
              </div>
              <h2 className="text-center text-xl font-bold">{listI18n.successTitle}</h2>
              <p className="mt-3 text-center text-sm leading-6 text-muted-foreground">{listI18n.successBody}</p>
              <button
                type="button"
                onClick={() => setSuccessOpen(false)}
                className="mt-6 w-full rounded-xl bg-primary px-4 py-3 font-bold text-primary-foreground transition-colors hover:bg-primary/90"
              >
                {listI18n.close}
              </button>
            </div>
          </div>
        )}
      </>
    );
  }

  return (
    <div className="space-y-8">
      <div className="flex items-center justify-between gap-4">
        <div>
          <h1 className="text-3xl font-black tracking-tight">{listI18n.newFeedback}</h1>
          <p className="mt-1 text-sm text-muted-foreground">{listI18n.subtitle}</p>
        </div>
        <button
          type="button"
          onClick={() => {
            setError('');
            setView('list');
          }}
          className="rounded-xl border px-4 py-2 text-sm font-bold transition-colors hover:bg-muted"
        >
          {listI18n.title}
        </button>
      </div>

      <form onSubmit={handleSubmit} className="space-y-6">
        {error && <div className="p-3 text-sm bg-destructive/10 text-destructive rounded-md border border-destructive/20">{error}</div>}

        <div className="space-y-2">
          <label htmlFor="feedback-title" className="text-sm font-medium">{i18n.title}</label>
          <input
            id="feedback-title"
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            className="w-full p-2 border rounded-md bg-background focus:ring-2 focus:ring-primary/50 outline-none"
            placeholder={i18n.titlePlaceholder}
            required
          />
        </div>

        <div className="space-y-2">
          <label htmlFor="feedback-desc" className="text-sm font-medium">{i18n.desc}</label>
          <textarea
            id="feedback-desc"
            value={content}
            onChange={(e) => setContent(e.target.value)}
            className="w-full p-2 border rounded-md bg-background min-h-[150px] focus:ring-2 focus:ring-primary/50 outline-none"
            placeholder={i18n.descPlaceholder}
            required
          />
        </div>

        <div className="space-y-2">
          <div className="text-sm font-medium">{i18n.attachments}</div>
          <ImageUploader
            lang={resolvedLang}
            maxFiles={5}
            onFilesChange={setFiles}
            accept="image/*,.log,.txt"
          />
        </div>

        <button
          type="submit"
          disabled={loading}
          className="w-full py-3 px-4 bg-primary text-primary-foreground rounded-md font-medium hover:bg-primary/90 transition-all disabled:opacity-50 flex items-center justify-center gap-2"
        >
          {loading ? i18n.submitting : i18n.submit}
        </button>
      </form>

      <div className="p-4 bg-muted/50 rounded-lg border border-border/50">
        <h3 className="text-sm font-semibold mb-2">{i18n.otherChannels}</h3>
        <p className="text-sm text-muted-foreground">
          {i18n.otherChannelsHint}
        </p>
      </div>
    </div>
  );
}
