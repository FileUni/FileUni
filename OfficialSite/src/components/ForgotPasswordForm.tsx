import { useEffect, useState, type ChangeEvent } from 'react';
import { FormField, TextInput } from '@fileuni/ts-shared/form-fields';
import { getAuthUrl } from '../i18n/routing';
import { getAuthFormMessages } from '../i18n/auth';
import { readJson, type ApiMessagePayload } from '../lib/http';

interface Props {
  lang?: import('../i18n/core').SupportedLocale;
}


export default function ForgotPasswordForm({ lang = 'en' }: Props) {
  const [email, setEmail] = useState('');
  const [error, setError] = useState('');
  const [success, setSuccess] = useState(false);
  const [loading, setLoading] = useState(false);
  const [countdown, setCountdown] = useState(0);

  const i18n = getAuthFormMessages('forgot-password-form', lang);

  useEffect(() => {
    if (countdown <= 0) {
      return;
    }

    const timer = window.setInterval(() => {
      setCountdown((current) => {
        if (current <= 1) {
          window.clearInterval(timer);
          return 0;
        }
        return current - 1;
      });
    }, 1000);

    return () => window.clearInterval(timer);
  }, [countdown]);


  const handleSubmit = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (countdown > 0) {
      return;
    }

    setLoading(true);
    setError('');
    setSuccess(false);

    if (!email.includes('@')) {
      setError(i18n.invalidEmail);
      setLoading(false);
      return;
    }

    try {
      const res = await fetch('/api/auth/forgot-password', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ email }),
      });
      const data = await readJson<ApiMessagePayload>(res);

      if (res.ok) {
        setSuccess(true);
        setCountdown(typeof data.retryAfter === 'number' ? data.retryAfter : 60);
      } else {
        if (typeof data.retryAfter === 'number' && data.retryAfter > 0) {
          setCountdown(data.retryAfter);
        }
        setError(data.error || i18n.error);
      }
    } catch (err) {
      setError(i18n.error);
    } finally {
      setLoading(false);
    }
  };

  return (
    <form onSubmit={handleSubmit} className="space-y-4">
      {success && (
        <div className="p-4 bg-green-500/10 text-green-600 rounded-lg border border-green-500/20">
          {i18n.success}
        </div>
      )}
      {error && (
        <div className="p-3 text-sm bg-destructive/10 text-destructive rounded-md border border-destructive/20">
          {error}
        </div>
      )}

      <FormField label={i18n.email} htmlFor="forgot-password-email" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <TextInput
          id="forgot-password-email"
          type="email"
          value={email}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setEmail(e.target.value)}
          placeholder={i18n.emailPlaceholder}
          className="focus:ring-primary/50"
          required
        />
      </FormField>

      <button
        type="submit"
        disabled={loading || countdown > 0}
        className="w-full py-2.5 px-4 bg-primary text-primary-foreground rounded-md font-medium hover:bg-primary/90 transition-all disabled:opacity-50"
      >
        {loading ? i18n.sending : (countdown > 0 ? i18n.cooldown.replace('{s}', countdown.toString()) : i18n.submit)}
      </button>

      <p className="text-center text-sm">
        <a
          href={getAuthUrl('login', lang)}
          className="text-muted-foreground hover:text-primary"
        >
          {i18n.backToLogin}
        </a>
      </p>
    </form>
  );
}
