import { useState, useEffect, type ChangeEvent } from 'react';
import { FormField, TextInput } from '@fileuni/ts-shared/form-fields';
import { PasswordInput } from '@fileuni/ts-shared/password-fields';
import { X, Mail, KeyRound, Loader2, Save } from 'lucide-react';
import { getAdminUserEditMessages } from '../i18n/admin';
import { readJson, type ApiMessagePayload } from '../lib/http';

interface Props {
  lang?: import('../i18n/core').SupportedLocale;
}


export default function AdminUserEditModal({ lang = 'en' }: Props) {
  const t = getAdminUserEditMessages(lang);

  const [isOpen, setIsOpen] = useState(false);
  const [mode, setMode] = useState<'email' | 'password'>('email');
  const [userId, setUserId] = useState<number | null>(null);
  const [username, setUsername] = useState('');
  const [value, setValue] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const inputId = mode === 'email' ? 'admin-user-email' : 'admin-user-password';

  useEffect(() => {
    const handleOpen = (e: CustomEvent) => {
      const { userId, username, mode, initialValue } = e.detail;
      setUserId(userId);
      setUsername(username);
      setMode(mode);
      setValue(initialValue || '');
      setError('');
      setIsOpen(true);
    };

    window.addEventListener('open-user-edit', handleOpen as EventListener);
    return () => window.removeEventListener('open-user-edit', handleOpen as EventListener);
  }, []);


  const handleSave = async (e: React.SyntheticEvent<HTMLFormElement>) => {
    e.preventDefault();
    setLoading(true);
    setError('');

    const payload: Record<string, unknown> = { id: userId };
    if (mode === 'email') {
      payload['action'] = 'update_info';
      payload['email'] = value;
    } else {
      payload['action'] = 'reset_password';
      payload['password'] = value;
    }

    try {
      const res = await fetch('/api/admin/users/update', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });
      const data = await readJson<ApiMessagePayload>(res);
      if (res.ok) {
        setIsOpen(false);
        window.location.reload();
      } else {
        setError(data.error || t.operationFailed);
      }
    } catch (err) {
      setError(t.unexpectedError);
    } finally {
      setLoading(false);
    }
  };


  useEffect(() => {
    const handleEsc = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && isOpen && !loading) {
        setIsOpen(false);
      }
    };
    window.addEventListener('keydown', handleEsc);
    return () => window.removeEventListener('keydown', handleEsc);
  }, [isOpen, loading]);

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-[100] flex items-center justify-center p-4">
      {}
      <button
        type="button"
        className="absolute inset-0 bg-background/80 backdrop-blur-sm"
        onClick={() => !loading && setIsOpen(false)}
        aria-label={t.cancel}
      />

      {}
      <div className="relative w-full max-w-md bg-card border rounded-3xl shadow-2xl animate-in fade-in zoom-in duration-200">
        <div className="flex items-center justify-between p-6 border-b">
          <div className="flex items-center gap-3">
            <div className="p-2 rounded-xl bg-primary/10 text-primary">
              {mode === 'email' ? <Mail size={20} /> : <KeyRound size={20} />}
            </div>
            <div>
              <h3 className="font-bold text-lg">
                {mode === 'email' ? t.updateEmail : t.resetPassword}
              </h3>
              <p className="text-sm text-muted-foreground">
                {t.user}: <span className="font-bold text-foreground">{username}</span>
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={() => setIsOpen(false)}
            className="p-2 hover:bg-muted rounded-full transition-colors"
            aria-label="Close"
          >
            <X size={20} />
          </button>
        </div>

        <form onSubmit={handleSave} className="p-6 space-y-6">
          {error && (
            <div className="p-3 text-sm bg-destructive/10 text-destructive border border-destructive/20 rounded-xl font-medium">
              {error}
            </div>
          )}

          <FormField label={mode === 'email' ? t.newEmail : t.newSecurePassword} htmlFor={inputId} labelClassName="text-sm font-bold ml-1 opacity-100 tracking-normal">
            {mode === 'email' ? (
              <TextInput
                id={inputId}
                type="email"
                required
                value={value}
                onChange={(e: ChangeEvent<HTMLInputElement>) => setValue(e.target.value)}
                placeholder={t.emailPlaceholder}
                className="rounded-2xl bg-muted/30 font-medium focus:border-primary focus:ring-4 focus:ring-primary/10"
              />
            ) : (
              <PasswordInput
                id={inputId}
                required
                value={value}
                onChange={(e: ChangeEvent<HTMLInputElement>) => setValue(e.target.value)}
                placeholder={t.passwordPlaceholder}
                inputClassName="rounded-2xl bg-muted/30 font-medium focus:border-primary focus:ring-4 focus:ring-primary/10"
              />
            )}
          </FormField>

          <div className="flex gap-3 pt-2">
            <button
              type="button"
              onClick={() => setIsOpen(false)}
              className="flex-1 px-4 py-3 border rounded-xl font-bold hover:bg-muted transition-all"
            >
              {t.cancel}
            </button>
            <button
              type="submit"
              disabled={loading}
              className="flex-1 px-4 py-3 bg-primary text-white rounded-xl font-bold hover:bg-primary/90 transition-all shadow-lg shadow-primary/20 disabled:opacity-50 flex items-center justify-center gap-2"
            >
              {loading ? (
                <Loader2 className="animate-spin" size={18} />
              ) : (
                <Save size={18} />
              )}
              {mode === 'email' ? t.update : t.reset}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
