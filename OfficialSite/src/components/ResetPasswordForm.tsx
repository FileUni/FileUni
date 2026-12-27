import { useState, useEffect, type ChangeEvent } from 'react';
import { FormField } from '@fileuni/ts-shared/form-fields';
import { PasswordInput, PasswordStrengthMeter } from '@fileuni/ts-shared/password-fields';
import { getAuthUrl } from '../i18n/routing';
import { getAuthFormMessages } from '../i18n/auth';
import { readJson, type ApiMessagePayload } from '../lib/http';

interface Props {
  lang?: import('../i18n/core').SupportedLocale;
  token?: string;
}


export default function ResetPasswordForm({ lang = 'en', token }: Props) {
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [error, setError] = useState('');
  const [success, setSuccess] = useState(false);
  const [loading, setLoading] = useState(false);
  const [resolvedToken, setResolvedToken] = useState(token);

  const i18n = getAuthFormMessages('reset-password-form', lang);


  const getPasswordStrength = (pw: string) => {
    if (!pw) return 0;
    let strength = 0;
    if (pw.length >= 8) strength++;
    if (/[A-Z]/.test(pw)) strength++;
    if (/[0-9]/.test(pw)) strength++;
    if (/[^A-Za-z0-9]/.test(pw)) strength++;
    return strength;
  };

  const strength = getPasswordStrength(password);
  const strengthLabels = [i18n.weak, i18n.weak, i18n.medium, i18n.strong, i18n.veryStrong];
  const strengthColors = ['text-red-500', 'text-red-500', 'text-orange-500', 'text-blue-500', 'text-green-500'];
  const strengthBgs = ['bg-red-500', 'bg-red-500', 'bg-orange-500', 'bg-blue-500', 'bg-green-500'];

  useEffect(() => {
    if (token) {
      setResolvedToken(token);
      return;
    }

    const tokenFromUrl = new URLSearchParams(window.location.search).get('token') || undefined;
    setResolvedToken(tokenFromUrl);
  }, [token]);

  useEffect(() => {
    if (!success) return;
    const timer = setTimeout(() => {
      window.location.href = getAuthUrl('login', lang);
    }, 2000);
    return () => clearTimeout(timer);
  }, [success, lang]);


  const handleSubmit = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    setLoading(true);
    setError('');

    if (password.length < 8) {
      setError(i18n.passwordTooShort);
      setLoading(false);
      return;
    }

    if (password !== confirmPassword) {
      setError(i18n.passwordMismatch);
      setLoading(false);
      return;
    }

    if (!resolvedToken) {
      setError(i18n.invalidToken);
      setLoading(false);
      return;
    }

    try {
      const res = await fetch('/api/auth/reset-password', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ token: resolvedToken, newPassword: password }),
      });
      const data = await readJson<ApiMessagePayload>(res);

      if (res.ok) {
        setSuccess(true);
      } else {
        setError(data.error || i18n.error);
      }
    } catch (err) {
      setError(i18n.error);
    } finally {
      setLoading(false);
    }
  };

  if (success) {
    return (
      <div className="text-center space-y-4">
        <div className="p-4 bg-green-500/10 text-green-600 rounded-lg border border-green-500/20">
          {i18n.success}
        </div>
      </div>
    );
  }

  if (!resolvedToken) {
    return (
      <div className="text-center space-y-4">
        <div className="p-4 bg-red-500/10 text-red-600 rounded-lg border border-red-500/20">
          {i18n.invalidToken}
        </div>
        <a
          href={getAuthUrl('login', lang)}
          className="text-primary hover:underline text-sm"
        >
          {i18n.backToLogin}
        </a>
      </div>
    );
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-4">
      {error && (
        <div className="p-3 text-sm bg-destructive/10 text-destructive rounded-md border border-destructive/20">
          {error}
        </div>
      )}

      <FormField label={i18n.newPassword} htmlFor="reset-password-new" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <PasswordInput
          id="reset-password-new"
          value={password}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setPassword(e.target.value)}
          placeholder={i18n.passwordPlaceholder}
          toggleLabels={{ show: 'Show', hide: 'Hide' }}
          required
        />

        {password && (
          <div className="space-y-1.5">
            <div className="flex justify-between items-center text-sm font-medium">
              <span className="text-muted-foreground">{i18n.strength}</span>
              <span className={strengthColors[strength]}>{strengthLabels[strength]}</span>
            </div>
            <PasswordStrengthMeter
              password={password}
              className="h-1 px-0"
              segments={[1, 2, 3, 4]}
              inactiveBarClassName="bg-muted"
              getActiveBarClassName={() => strengthBgs[strength] ?? 'bg-muted'}
            />
          </div>
        )}
      </FormField>

      <FormField label={i18n.confirmPassword} htmlFor="reset-password-confirm" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <PasswordInput
          id="reset-password-confirm"
          value={confirmPassword}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setConfirmPassword(e.target.value)}
          placeholder={i18n.confirmPlaceholder}
          required
        />
      </FormField>

      <button
        type="submit"
        disabled={loading}
        className="w-full py-2.5 px-4 bg-primary text-primary-foreground rounded-md font-medium hover:bg-primary/90 transition-all disabled:opacity-50"
      >
        {loading ? i18n.resetting : i18n.submit}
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
