import { useState, useEffect, type ChangeEvent } from 'react';
import { FormField, TextInput } from '@fileuni/ts-shared/form-fields';
import { PasswordInput, PasswordStrengthMeter } from '@fileuni/ts-shared/password-fields';
import { getUserUrl } from '../i18n/routing';
import { getAuthFormMessages } from '../i18n/auth';
import { readJson, type ApiMessagePayload } from '../lib/http';

interface Props {
  lang?: import('../i18n/core').SupportedLocale;
}


export default function RegisterForm({ lang = 'en' }: Props) {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);
  const [strength, setStrength] = useState(0);

  const i18n = getAuthFormMessages('register-form', lang);

  useEffect(() => {
    let s = 0;
    if (password.length >= 8) s++;
    if (/[A-Z]/.test(password)) s++;
    if (/[0-9]/.test(password)) s++;
    if (/[^A-Za-z0-9]/.test(password)) s++;
    setStrength(s);
  }, [password]);


  const getStrengthLabel = () => {
    if (password.length === 0) return '';
    if (strength <= 1) return i18n.weak;
    if (strength <= 3) return i18n.medium;
    return i18n.strong;
  };


  const getStrengthColor = () => {
    if (strength <= 1) return 'bg-red-500';
    if (strength <= 3) return 'bg-yellow-500';
    return 'bg-green-500';
  };


  const handleSubmit = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (username.length < 3) {
      setError(i18n.usernameTooShort);
      return;
    }
    if (password.length < 8) {
      setError(i18n.passwordTooShort);
      return;
    }
    if (password !== confirmPassword) {
      setError(i18n.passwordsMismatch);
      return;
    }
    setLoading(true);
    setError('');

    try {
      const res = await fetch('/api/auth/register', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ username, password }),
      });
      const data = await readJson<ApiMessagePayload>(res);
      if (res.ok) {
        window.location.href = getUserUrl(lang, 'dashboard');
      } else {
        setError(data.error || i18n.registrationFailed);
      }
    } catch (err) {
      setError(i18n.errorOccurred);
    } finally {
      setLoading(false);
    }
  };

  return (
    <form onSubmit={handleSubmit} className="space-y-4">
      {error && <div className="p-3 text-sm bg-destructive/10 text-destructive rounded-md border border-destructive/20">{error}</div>}
      <FormField label={i18n.username} htmlFor="register-username" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <TextInput
          id="register-username"
          type="text"
          value={username}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setUsername(e.target.value)}
          className="p-2"
          placeholder={i18n.usernamePlaceholder}
          required
        />
      </FormField>
      <FormField label={i18n.password} htmlFor="register-password" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <PasswordInput
          id="register-password"
          value={password}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setPassword(e.target.value)}
          inputClassName="p-2"
          required
        />
        {password.length > 0 && (
          <div className="space-y-1">
            <div className="flex justify-between text-sm">
              <span>{i18n.passwordStrength}: {getStrengthLabel()}</span>
            </div>
            <PasswordStrengthMeter
              password={password}
              className="h-1.5 w-full overflow-hidden rounded-full bg-transparent px-0"
              segments={[1, 2, 3, 4]}
              inactiveBarClassName="bg-muted"
              getActiveBarClassName={() => getStrengthColor()}
            />
          </div>
        )}
      </FormField>
      <FormField label={i18n.confirmPassword} htmlFor="register-confirm-password" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <PasswordInput
          id="register-confirm-password"
          value={confirmPassword}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setConfirmPassword(e.target.value)}
          inputClassName="p-2"
          required
        />
      </FormField>
      <button
        type="submit"
        disabled={loading}
        className="w-full py-2 px-4 bg-primary text-primary-foreground rounded-md font-medium hover:bg-primary/90 transition-all disabled:opacity-50"
      >
        {loading ? i18n.creating : i18n.register}
      </button>
    </form>
  );
}
