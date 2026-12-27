import { useState, type ChangeEvent } from 'react';
import { FormField, TextInput } from '@fileuni/ts-shared/form-fields';
import { PasswordInput } from '@fileuni/ts-shared/password-fields';
import { getAuthUrl, getUserUrl } from '../i18n/routing';
import { getAuthFormMessages } from '../i18n/auth';
import { readJson, type ApiMessagePayload } from '../lib/http';

interface Props {
  lang?: import('../i18n/core').SupportedLocale;
}


export default function LoginForm({ lang = 'en' }: Props) {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);

  const i18n = getAuthFormMessages('login-form', lang);


  const handleSubmit = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    setLoading(true);
    setError('');

    try {
      const res = await fetch('/api/auth/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ username, password }),
      });
      const data = await readJson<ApiMessagePayload>(res);
      if (res.ok) {
        window.location.href = getUserUrl(lang, 'dashboard');
      } else {
        setError(data.error || i18n.loginFailed);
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
      <FormField label={i18n.username} htmlFor="login-username" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <TextInput
          id="login-username"
          type="text"
          value={username}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setUsername(e.target.value)}
          className="p-2"
          required
        />
      </FormField>
      <FormField label={i18n.password} htmlFor="login-password" labelClassName="text-sm font-medium ml-0 opacity-100 tracking-normal">
        <PasswordInput
          id="login-password"
          value={password}
          onChange={(e: ChangeEvent<HTMLInputElement>) => setPassword(e.target.value)}
          inputClassName="p-2"
          required
        />
      </FormField>
      <button
        type="submit"
        disabled={loading}
        className="w-full py-2 px-4 bg-primary text-primary-foreground rounded-md font-medium hover:bg-primary/90 transition-all disabled:opacity-50"
      >
        {loading ? i18n.loggingIn : i18n.login}
      </button>
      <p className="text-center text-sm">
        <a
          href={getAuthUrl('forgotPassword', lang)}
          className="text-muted-foreground hover:text-primary"
        >
          {i18n.forgotPassword}
        </a>
      </p>
    </form>
  );
}
