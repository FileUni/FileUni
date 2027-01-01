import { useCallback, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import '@/lib/i18n';
import { QRCodeSVG } from 'qrcode.react';
import { Copy, Download, HelpCircle, ShieldCheck } from 'lucide-react';
import { client, extractData } from '@/lib/api.ts';
import { hashAccountPassword } from '@/lib/accountPassword.ts';
import { copyTextWithToast, showApiErrorToast } from '@/lib/feedback.ts';
import { useToastStore } from '@/stores/toast';
import { Badge } from '@/components/ui/Badge.tsx';
import { Button } from '@/components/ui/Button.tsx';
import { Input } from '@/components/ui/Input.tsx';
import { FormField } from '@/components/common/FormField.tsx';
import { PasswordInput } from '@/components/common/PasswordInput.tsx';
import { DashboardSection } from './dashboard-ui';

export interface TotpStatus {
  enabled: boolean;
  backup_remaining: number;
}

export interface TotpBeginResponse {
  secret: string;
  otpauth_url: string;
  setup_token: string;
}

export interface TotpBackupCodesResponse {
  backup_codes: string[];
}

export const TotpPanel = () => {
  const { t } = useTranslation();
  const { addToast } = useToastStore();
  const [status, setStatus] = useState<TotpStatus | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [password, setPassword] = useState('');
  const [setup, setSetup] = useState<TotpBeginResponse | null>(null);
  const [code, setCode] = useState('');
  const [backupCodes, setBackupCodes] = useState<string[]>([]);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [showAppHint, setShowAppHint] = useState(false);

  const loadStatus = useCallback(async () => {
    try {
      const next = await extractData<TotpStatus>(client.GET('/api/v1/users/me/totp/status'));
      setStatus(next);
      setLoadFailed(false);
    } catch {
      setLoadFailed(true);
    }
  }, []);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  const groupedSecret = useMemo(
    () => (setup ? setup.secret.replace(/(.{4})/g, '$1 ').trim() : ''),
    [setup],
  );

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    try {
      await action();
    } catch (error) {
      showApiErrorToast(addToast, t, error);
    } finally {
      setBusy(false);
    }
  };

  const handleBegin = () =>
    run(async () => {
      if (!password) {
        addToast(t('security.totpPasswordRequired'), 'warning');
        return;
      }
      const next = await extractData<TotpBeginResponse>(
        client.POST('/api/v1/users/me/totp/begin', { body: { password: await hashAccountPassword(password) } }),
      );
      setPassword('');
      setCode('');
      setShowAppHint(false);
      setSetup(next);
    });

  const handleConfirm = () =>
    run(async () => {
      if (!setup) return;
      if (!code.trim()) {
        addToast(t('security.totpCodeRequired'), 'warning');
        return;
      }
      const next = await extractData<TotpBackupCodesResponse>(
        client.POST('/api/v1/users/me/totp/confirm', {
          body: { setup_token: setup.setup_token, code: code.trim() },
        }),
      );
      const verified = await extractData<TotpStatus>(client.GET('/api/v1/users/me/totp/status'));
      if (!verified.enabled) {
        throw new Error(t('security.totpConfirmNotSaved'));
      }
      setSetup(null);
      setCode('');
      setStatus(verified);
      setBackupCodes(next.backup_codes);
      setSaved(false);
      addToast(t('security.totpEnableSuccess'), 'success');
    });

  const handleDisable = () =>
    run(async () => {
      if (!code.trim()) {
        addToast(t('security.totpCodeRequired'), 'warning');
        return;
      }
      await extractData(client.POST('/api/v1/users/me/totp/disable', { body: { code: code.trim() } }));
      setCode('');
      setStatus({ enabled: false, backup_remaining: 0 });
      addToast(t('security.totpDisableSuccess'), 'success');
    });

  const handleRegenerate = () =>
    run(async () => {
      if (!code.trim()) {
        addToast(t('security.totpCodeRequired'), 'warning');
        return;
      }
      const next = await extractData<TotpBackupCodesResponse>(
        client.POST('/api/v1/users/me/totp/regenerate', { body: { code: code.trim() } }),
      );
      setCode('');
      setStatus({ enabled: true, backup_remaining: next.backup_codes.length });
      setBackupCodes(next.backup_codes);
      setSaved(false);
    });

  const downloadBackupCodes = () => {
    const blob = new Blob([`${backupCodes.join('\n')}\n`], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = 'backup-codes.txt';
    link.click();
    URL.revokeObjectURL(url);
  };

  const codeField = (
    <FormField label={t('security.totpCodeLabel')}>
      <Input
        value={code}
        onChange={(e) => setCode(e.target.value.replace(/\s+/g, ''))}
        placeholder={t('security.totpCodePlaceholder')}
        autoComplete="one-time-code"
        spellCheck={false}
        className="font-mono tracking-widest"
      />
    </FormField>
  );

  return (
    <DashboardSection
      variant="glass"
      className="p-8 md:col-span-2 relative overflow-hidden group"
      title={t('security.totpTitle')}
      subtitle={t('security.totpDesc')}
      icon={(
        <div className="w-12 h-12 rounded-2xl bg-violet-500/10 text-violet-500 flex items-center justify-center shadow-inner">
          <ShieldCheck size={24} />
        </div>
      )}
      actions={status ? (
        <Badge variant={status.enabled ? 'success' : 'secondary'}>
          {status.enabled ? t('security.totpEnabled') : t('security.totpDisabled')}
        </Badge>
      ) : undefined}
      titleClassName="text-xl font-black"
      subtitleClassName="text-sm opacity-50 font-bold"
    >
      {loadFailed && (
        <div className="flex flex-col sm:flex-row sm:items-center gap-4">
          <p className="text-sm font-bold opacity-60 flex-1">{t('security.totpLoadFailed')}</p>
          <Button variant="outline" onClick={() => void loadStatus()}>
            {t('security.totpRetry')}
          </Button>
        </div>
      )}

      {!loadFailed && !status && (
        <p className="text-sm font-bold opacity-50">{t('security.loading')}</p>
      )}

      {!loadFailed && status && backupCodes.length > 0 && (
        <div className="space-y-5">
          <div>
            <p className="text-lg font-black">{t('security.totpBackupTitle')}</p>
            <p className="text-sm font-bold opacity-60 mt-1">{t('security.totpBackupDesc')}</p>
          </div>
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
            {backupCodes.map((item) => (
              <div
                key={item}
                className="bg-black/5 dark:bg-black/40 px-4 py-3 rounded-xl font-mono text-sm font-black text-center border border-black/10 dark:border-white/5 select-all"
              >
                {item}
              </div>
            ))}
          </div>
          <div className="flex flex-col sm:flex-row gap-3">
            <Button
              variant="outline"
              className="flex-1"
              onClick={() => void copyTextWithToast({
                text: backupCodes.join('\n'),
                addToast,
                t,
                successMessage: t('security.totpCopied'),
              })}
            >
              <Copy size={16} className="mr-2" /> {t('security.totpCopyBackupCodes')}
            </Button>
            <Button variant="outline" className="flex-1" onClick={downloadBackupCodes}>
              <Download size={16} className="mr-2" /> {t('security.totpDownloadBackupCodes')}
            </Button>
          </div>
          <label className="flex items-center gap-3 cursor-pointer select-none p-1">
            <input
              type="checkbox"
              checked={saved}
              onChange={(e) => setSaved(e.target.checked)}
              className="w-4 h-4 rounded cursor-pointer"
            />
            <span className="text-sm font-bold opacity-70">{t('security.totpSavedConfirm')}</span>
          </label>
          <Button
            className="w-full sm:w-auto px-10"
            disabled={!saved}
            onClick={() => {
              setBackupCodes([]);
              setSaved(false);
              void loadStatus();
            }}
          >
            {t('security.totpFinish')}
          </Button>
        </div>
      )}

      {!loadFailed && status && backupCodes.length === 0 && !status.enabled && !setup && (
        <div className="space-y-5">
          <FormField label={t('security.currentPassword')}>
            <PasswordInput
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder={t('security.currentPassword')}
              autoComplete="current-password"
            />
          </FormField>
          <Button className="w-full sm:w-auto px-10" disabled={busy} onClick={() => void handleBegin()}>
            {t('security.totpEnable')}
          </Button>
        </div>
      )}

      {!loadFailed && status && backupCodes.length === 0 && !status.enabled && setup && (
        <div className="space-y-5">
          <div className="flex items-start gap-3">
            <p className="text-sm font-bold opacity-60 flex-1">{t('security.totpSetupDesc')}</p>
            <Button
              variant="ghost"
              size="icon"
              className="shrink-0 border border-black/10 dark:border-white/5 bg-black/5 dark:bg-black/20 hover:bg-black/10 dark:hover:bg-white/10"
              onClick={() => setShowAppHint((value) => !value)}
              title={t('security.totpAppHintLabel')}
              aria-label={t('security.totpAppHintLabel')}
            >
              <HelpCircle size={18} />
            </Button>
          </div>
          {showAppHint && (
            <div className="bg-black/5 dark:bg-white/5 px-4 py-3 rounded-xl border border-black/10 dark:border-white/5 text-sm font-bold opacity-80">
              {t('security.totpAppHint')}
            </div>
          )}
          <div className="flex flex-col gap-5">
            <div className="order-2 md:order-1 flex justify-center">
              <div className="bg-white p-4 rounded-2xl">
                <QRCodeSVG value={setup.otpauth_url} size={220} level="M" />
              </div>
            </div>
            <div className="order-1 md:order-2 space-y-3">
              <div className="bg-black/5 dark:bg-black/40 px-4 py-3 rounded-xl border border-black/10 dark:border-white/5">
                <p className="text-sm font-black tracking-widest opacity-40">{t('security.totpSecretLabel')}</p>
                <p className="font-mono text-base font-black break-all select-all mt-1">{groupedSecret}</p>
              </div>
              <Button
                variant="outline"
                className="w-full sm:w-auto px-8"
                onClick={() => void copyTextWithToast({
                  text: setup.secret,
                  addToast,
                  t,
                  successMessage: t('security.totpCopied'),
                })}
              >
                <Copy size={16} className="mr-2" /> {t('security.totpCopySecret')}
              </Button>
            </div>
          </div>
          {codeField}
          <div className="flex flex-col sm:flex-row gap-3">
            <Button className="px-10" disabled={busy} onClick={() => void handleConfirm()}>
              {t('security.totpConfirmEnable')}
            </Button>
            <Button
              variant="outline"
              className="px-10"
              disabled={busy}
              onClick={() => {
                setSetup(null);
                setCode('');
              }}
            >
              {t('security.totpCancelSetup')}
            </Button>
          </div>
        </div>
      )}

      {!loadFailed && status && backupCodes.length === 0 && status.enabled && (
        <div className="space-y-5">
          <p className="text-sm font-bold opacity-60">
            {t('security.totpBackupRemaining', { count: status.backup_remaining })}
          </p>
          {codeField}
          <div className="flex flex-col sm:flex-row gap-3">
            <Button variant="outline" className="px-8" disabled={busy} onClick={() => void handleRegenerate()}>
              {t('security.totpRegenerate')}
            </Button>
            <Button variant="destructive" className="px-8" disabled={busy} onClick={() => void handleDisable()}>
              {t('security.totpDisable')}
            </Button>
          </div>
        </div>
      )}
    </DashboardSection>
  );
};
