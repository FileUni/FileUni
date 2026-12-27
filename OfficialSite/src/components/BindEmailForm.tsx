import { useState, useEffect } from 'react';
import { getAuthUrl, getUserUrl } from '../i18n/routing';
import { getAuthFormMessages } from '../i18n/auth';
import { readJson, type ApiMessagePayload } from '../lib/http';

interface Props {
  lang?: import('../i18n/core').SupportedLocale;
  token?: string;
}


export default function BindEmailForm({ lang = 'en', token }: Props) {
  const [status, setStatus] = useState<'loading' | 'success' | 'error'>('loading');
  const [error, setError] = useState('');
  const [resolvedToken, setResolvedToken] = useState(token);

  const i18n = getAuthFormMessages('bind-email-form', lang);

  useEffect(() => {
    if (token) {
      setResolvedToken(token);
      return;
    }

    const tokenFromUrl = new URLSearchParams(window.location.search).get('token') || undefined;
    setResolvedToken(tokenFromUrl);
  }, [token]);

  useEffect(() => {
    if (!resolvedToken) {
      setStatus('error');
      setError(i18n.invalidToken);
      return;
    }

    const verifyToken = async () => {
      try {
        const res = await fetch('/api/auth/verify-bind-email', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ token: resolvedToken }),
        });
        const data = await readJson<ApiMessagePayload>(res);

        if (res.ok) {
          setStatus('success');
          setTimeout(() => {
            window.location.href = getUserUrl(lang, 'settings');
          }, 2000);
        } else {
          setStatus('error');
          setError(data.error || i18n.error);
        }
      } catch (err) {
        setStatus('error');
        setError(i18n.error);
      }
    };

    verifyToken();
  }, [resolvedToken, lang, i18n.invalidToken, i18n.error]);

  if (status === 'loading') {
    return (
      <div className="text-center space-y-4">
        <div className="animate-spin w-8 h-8 border-2 border-primary border-t-transparent rounded-full mx-auto" />
        <p className="text-muted-foreground">{i18n.verifying}</p>
      </div>
    );
  }

  if (status === 'success') {
    return (
      <div className="text-center space-y-4">
        <div className="p-4 bg-green-500/10 text-green-600 rounded-lg border border-green-500/20">
          {i18n.success}
        </div>
      </div>
    );
  }

  return (
    <div className="text-center space-y-4">
      <div className="p-4 bg-red-500/10 text-red-600 rounded-lg border border-red-500/20">
        {error}
      </div>
      <p className="text-sm">
        <a
          href={getAuthUrl('login', lang)}
          className="text-primary hover:underline"
        >
          {i18n.login}
        </a>
      </p>
    </div>
  );
}
