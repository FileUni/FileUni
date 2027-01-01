import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import '@/lib/i18n';
import { Copy, KeyRound, Trash2 } from 'lucide-react';
import { client, extractData, isApiError } from '@/lib/api.ts';
import { hashAccountPassword } from '@/lib/accountPassword.ts';
import { copyTextWithToast, showApiErrorToast } from '@/lib/feedback.ts';
import { useToastStore } from '@/stores/toast';
import { Button } from '@/components/ui/Button.tsx';
import { Input } from '@/components/ui/Input.tsx';
import { FormField } from '@/components/common/FormField.tsx';
import { PasswordInput } from '@/components/common/PasswordInput.tsx';
import type { components } from '@/types/api.ts';
import { DashboardSection } from './dashboard-ui';

type ClientPasswordItem = components['schemas']['ClientPasswordItem'];
type ClientPasswordListResponse = components['schemas']['ClientPasswordListResponse'];
type ClientPasswordCreatedResponse = components['schemas']['ClientPasswordCreatedResponse'];

const NO_TOAST_HEADERS = { 'X-No-Toast': 'true' };

export const ClientPasswordPanel = () => {
  const { t, i18n } = useTranslation();
  const { addToast } = useToastStore();
  const [items, setItems] = useState<ClientPasswordItem[] | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [name, setName] = useState('');
  const [password, setPassword] = useState('');
  const [created, setCreated] = useState<ClientPasswordCreatedResponse | null>(null);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [revokingId, setRevokingId] = useState<string | null>(null);

  const showError = useCallback((error: unknown) => {
    if (isApiError(error)) {
      if (error.biz_code === 'client_password_not_found') {
        addToast(t('errors.client_password_not_found'), 'error');
        return;
      }
      if (error.biz_code === 'client_password_limit_reached') {
        addToast(t('errors.client_password_limit_reached'), 'error');
        return;
      }
      if (error.biz_code === 'invalid_client_password_name') {
        addToast(t('errors.invalid_client_password_name'), 'error');
        return;
      }
      if (error.biz_code === 'INVALID_PASSWORD') {
        addToast(t('errors.INVALID_PASSWORD'), 'error');
        return;
      }
    }
    showApiErrorToast(addToast, t, error);
  }, [addToast, t]);

  const loadItems = useCallback(async () => {
    try {
      const next = await extractData<ClientPasswordListResponse>(
        client.GET('/api/v1/users/me/client-passwords', { headers: NO_TOAST_HEADERS }),
      );
      setItems(next.items);
      setLoadFailed(false);
    } catch {
      setLoadFailed(true);
    }
  }, []);

  useEffect(() => {
    void loadItems();
  }, [loadItems]);

  const formatDate = (value: string) => {
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? value : date.toLocaleString(i18n.language);
  };

  const handleCreate = async () => {
    const trimmedName = name.trim();
    if (!trimmedName || [...trimmedName].length > 64) {
      addToast(t('security.clientPasswordNameRequired'), 'warning');
      return;
    }
    if (!password) {
      addToast(t('security.clientPasswordPasswordRequired'), 'warning');
      return;
    }
    setBusy(true);
    try {
      const next = await extractData<ClientPasswordCreatedResponse>(
        client.POST('/api/v1/users/me/client-passwords', {
          headers: NO_TOAST_HEADERS,
          body: { name: trimmedName, password: await hashAccountPassword(password) },
        }),
      );
      setItems((current) => [
        ...(current ?? []),
        {
          id: next.id,
          name: next.name,
          created_at: next.created_at,
          last_used_at: next.last_used_at ?? null,
        },
      ]);
      setName('');
      setPassword('');
      setSaved(false);
      setCreated(next);
    } catch (error) {
      showError(error);
    } finally {
      setBusy(false);
    }
  };

  const handleRevoke = async (item: ClientPasswordItem) => {
    if (!confirm(t('security.clientPasswordRevokeConfirm', { name: item.name }))) return;
    setRevokingId(item.id);
    try {
      await extractData(
        client.DELETE('/api/v1/users/me/client-passwords/{id}', {
          headers: NO_TOAST_HEADERS,
          params: { path: { id: item.id } },
        }),
      );
      setItems((current) => (current ?? []).filter((entry) => entry.id !== item.id));
      addToast(t('security.clientPasswordRevoked'), 'success');
    } catch (error) {
      showError(error);
      void loadItems();
    } finally {
      setRevokingId(null);
    }
  };

  return (
    <DashboardSection
      variant="glass"
      className="p-8 md:col-span-2 relative overflow-hidden group"
      title={t('security.clientPasswordTitle')}
      subtitle={t('security.clientPasswordDesc')}
      icon={(
        <div className="w-12 h-12 rounded-2xl bg-teal-500/10 text-teal-500 flex items-center justify-center shadow-inner">
          <KeyRound size={24} />
        </div>
      )}
      titleClassName="text-xl font-black"
      subtitleClassName="text-sm opacity-50 font-bold"
    >
      <div className="space-y-6">
        <p className="rounded-2xl border border-amber-500/20 bg-amber-500/5 px-4 py-3 text-sm font-bold leading-relaxed text-amber-700 dark:text-amber-300">
          {t('security.clientPasswordNotice')}
        </p>

        {loadFailed && (
          <div className="flex flex-col sm:flex-row sm:items-center gap-4">
            <p className="text-sm font-bold opacity-60 flex-1">{t('security.clientPasswordLoadFailed')}</p>
            <Button variant="outline" onClick={() => void loadItems()}>
              {t('security.clientPasswordRetry')}
            </Button>
          </div>
        )}

        {!loadFailed && !items && (
          <p className="text-sm font-bold opacity-50">{t('security.loading')}</p>
        )}

        {created && (
          <div className="space-y-5 rounded-2xl border border-teal-500/20 bg-teal-500/5 p-5">
            <div>
              <p className="text-lg font-black">{t('security.clientPasswordCreatedTitle')}</p>
              <p className="text-sm font-bold opacity-60 mt-1">
                {t('security.clientPasswordCreatedDesc', { name: created.name })}
              </p>
            </div>
            <div className="bg-black/5 dark:bg-black/40 px-4 py-3 rounded-xl font-mono text-base font-black break-all select-all border border-black/10 dark:border-white/5">
              {created.password}
            </div>
            <Button
              variant="outline"
              className="w-full sm:w-auto px-8"
              onClick={() => void copyTextWithToast({
                text: created.password,
                addToast,
                t,
                successMessage: t('security.clientPasswordCopied'),
              })}
            >
              <Copy size={16} className="mr-2" /> {t('security.clientPasswordCopy')}
            </Button>
            <label className="flex items-center gap-3 cursor-pointer select-none p-1">
              <input
                type="checkbox"
                checked={saved}
                onChange={(e) => setSaved(e.target.checked)}
                className="w-4 h-4 rounded cursor-pointer"
              />
              <span className="text-sm font-bold opacity-70">{t('security.clientPasswordSavedConfirm')}</span>
            </label>
            <Button
              className="w-full sm:w-auto px-10"
              disabled={!saved}
              onClick={() => {
                setCreated(null);
                setSaved(false);
              }}
            >
              {t('security.clientPasswordFinish')}
            </Button>
          </div>
        )}

        {!loadFailed && items && items.length === 0 && (
          <p className="text-sm font-bold opacity-50">{t('security.clientPasswordEmpty')}</p>
        )}

        {!loadFailed && items && items.length > 0 && (
          <div className="space-y-3">
            {items.map((item) => (
              <div
                key={item.id}
                className="flex flex-col sm:flex-row sm:items-center gap-4 rounded-2xl border border-black/10 dark:border-white/5 bg-black/5 dark:bg-white/5 px-4 py-3"
              >
                <div className="flex-1 min-w-0">
                  <p className="font-black break-words">{item.name}</p>
                  <p className="text-sm font-bold opacity-50 mt-1">
                    {t('security.clientPasswordCreatedAt')}: {formatDate(item.created_at)}
                  </p>
                  <p className="text-sm font-bold opacity-50">
                    {t('security.clientPasswordLastUsedAt')}: {item.last_used_at
                      ? formatDate(item.last_used_at)
                      : t('security.clientPasswordNeverUsed')}
                  </p>
                </div>
                <Button
                  variant="outline"
                  className="shrink-0 border-red-500/20 text-red-500 hover:bg-red-500 hover:text-white"
                  disabled={busy || revokingId !== null || created !== null}
                  onClick={() => void handleRevoke(item)}
                >
                  <Trash2 size={16} className="mr-2" /> {t('security.clientPasswordRevoke')}
                </Button>
              </div>
            ))}
          </div>
        )}

        {!loadFailed && items && !created && (
          <div className="space-y-5">
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
              <FormField label={t('security.clientPasswordName')}>
                <Input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder={t('security.clientPasswordNamePlaceholder')}
                  autoComplete="off"
                  spellCheck={false}
                />
              </FormField>
              <FormField label={t('security.currentPassword')}>
                <PasswordInput
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder={t('security.currentPassword')}
                  autoComplete="current-password"
                />
              </FormField>
            </div>
            <Button className="w-full sm:w-auto px-10" disabled={busy} onClick={() => void handleCreate()}>
              {t('security.clientPasswordGenerate')}
            </Button>
          </div>
        )}
      </div>
    </DashboardSection>
  );
};
