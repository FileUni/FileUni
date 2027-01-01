import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { GlassModalShell } from '@fileuni/ts-shared/modal-shell';
import { Cloud, FolderSync, HardDrive, Plus, Trash2, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { client, extractData, handleApiError } from '@/lib/api';
import type { components } from '@/lib/api';
import { useToastStore } from '@/stores/toast';
import { useThemeStore } from '@/stores/theme';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { cn } from '@/lib/utils';

type MountDto = components['schemas']['RemoteMountDto'];
type MountListDto = components['schemas']['RemoteMountListDto'];
type MountPolicyDto = components['schemas']['RemoteMountPolicyDto'];
type AdminMountListDto = components['schemas']['AdminRemoteMountListDto'];

interface Draft {
  name: string;
  kind: 'backend' | 'local';
  backend_name: string;
  local_path: string;
  mount_dir: string;
  quota_bytes: string;
  enable: boolean;
}

const createDraft = (policy: MountPolicyDto | null): Draft => ({
  name: '',
  kind: 'backend',
  backend_name: policy?.available_backends[0]?.name ?? '',
  local_path: '',
  mount_dir: '/disk2',
  quota_bytes: String(policy?.default_quota_bytes ?? 0),
  enable: true,
});

const mountToDraft = (mount: MountDto): Draft => ({
  name: mount.name,
  kind: mount.kind === 'local' ? 'local' : 'backend',
  backend_name: mount.backend_name ?? '',
  local_path: mount.local_path ?? '',
  mount_dir: mount.mount_dir,
  quota_bytes: String(mount.quota_bytes),
  enable: mount.enable,
});

const formatBytes = (value: number): string => {
  if (!Number.isFinite(value) || value <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size.toFixed(size >= 100 ? 0 : 1)} ${units[unit]}`;
};

export const RemoteMountManagerModal: React.FC<{
  isOpen: boolean;
  onClose: () => void;
  currentPath: string;
  onChanged?: () => void;
  targetUserId?: string;
  title?: string;
}> = ({ isOpen, onClose, onChanged, targetUserId, title }) => {
  const { t } = useTranslation();
  const { addToast } = useToastStore();
  const { theme } = useThemeStore();
  const [mounted, setMounted] = useState(false);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [mounts, setMounts] = useState<MountDto[]>([]);
  const [policy, setPolicy] = useState<MountPolicyDto | null>(null);
  const [draft, setDraft] = useState<Draft>(() => createDraft(null));
  const [editingId, setEditingId] = useState<string | null>(null);
  const [syncSourceId, setSyncSourceId] = useState('');
  const [syncTargetId, setSyncTargetId] = useState('');
  const autoSelectedRef = useRef(false);

  useEffect(() => {
    setMounted(true);
  }, []);

  const isDark = theme === 'dark' || (theme === 'system' && mounted && typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches);

  const refreshMounts = useCallback(async () => {
    setLoading(true);
    try {
      if (targetUserId) {
        const result = await extractData<AdminMountListDto>(client.GET('/api/v1/file/admin/mounts', {}));
        const userItems = result.items.filter((item) => item.user.user_id === targetUserId);
        setMounts(userItems.map((item) => item.mount));
        setPolicy(result.users.find((item) => item.user.user_id === targetUserId)?.policy ?? userItems[0]?.policy ?? null);
      } else {
        const result = await extractData<MountListDto>(client.GET('/api/v1/file/mounts', {}));
        setMounts(result.mounts);
        setPolicy(result.policy);
      }
    } catch (error) {
      addToast(handleApiError(error, t), 'error');
    } finally {
      setLoading(false);
    }
  }, [addToast, t, targetUserId]);

  useEffect(() => {
    if (!isOpen) {
      autoSelectedRef.current = false;
      return;
    }
    void refreshMounts();
  }, [isOpen, refreshMounts]);

  useEffect(() => {
    if (!isOpen || loading) return;
    const firstMount = mounts[0] ?? null;
    if (firstMount && editingId === null && !autoSelectedRef.current) {
      autoSelectedRef.current = true;
      setEditingId(firstMount.id);
      setDraft(mountToDraft(firstMount));
    }
    const secondMount = mounts[1] ?? null;
    if (firstMount && secondMount) {
      setSyncSourceId((prev) => (mounts.some((mount) => mount.id === prev) ? prev : firstMount.id));
      setSyncTargetId((prev) => (mounts.some((mount) => mount.id === prev && mount.id !== firstMount.id) ? prev : secondMount.id));
    }
  }, [editingId, isOpen, loading, mounts]);

  const editingMount = useMemo(
    () => mounts.find((mount) => mount.id === editingId) ?? null,
    [editingId, mounts],
  );
  const syncSource = mounts.find((mount) => mount.id === syncSourceId) ?? null;
  const syncTarget = mounts.find((mount) => mount.id === syncTargetId) ?? null;

  const startNew = () => {
    setEditingId(null);
    setDraft(createDraft(policy));
  };

  const handleSave = async () => {
    const quota = Number.parseInt(draft.quota_bytes, 10);
    if (!draft.name.trim() || !draft.mount_dir.trim() || !Number.isFinite(quota) || quota < 0) {
      addToast(t('filemanager.mounts.messages.invalidNumber'), 'error');
      return;
    }
    if (draft.kind === 'backend' && !draft.backend_name) {
      addToast(t('filemanager.mounts.messages.backendRequired'), 'error');
      return;
    }
    if (draft.kind === 'local' && !draft.local_path.trim()) {
      addToast(t('filemanager.mounts.messages.localPathRequired'), 'error');
      return;
    }
    setSaving(true);
    try {
      const payload = {
        name: draft.name.trim(),
        kind: draft.kind,
        backend_name: draft.kind === 'backend' ? draft.backend_name : targetUserId && draft.backend_name ? draft.backend_name : null,
        local_path: draft.kind === 'local' ? draft.local_path.trim() : null,
        mount_dir: draft.mount_dir.trim(),
        quota_bytes: quota,
        enable: draft.enable,
      };
      const request = targetUserId
        ? editingId
          ? client.PUT('/api/v1/file/admin/mounts/{user_id}/{mount_id}', { params: { path: { user_id: targetUserId, mount_id: editingId } }, body: payload })
          : client.POST('/api/v1/file/admin/mounts/{user_id}', { params: { path: { user_id: targetUserId } }, body: payload })
        : editingId
          ? client.PUT('/api/v1/file/mounts/{mount_id}', { params: { path: { mount_id: editingId } }, body: payload })
          : client.POST('/api/v1/file/mounts', { body: payload });
      await extractData(request);
      addToast(t('filemanager.mounts.messages.saved'), 'success');
      await refreshMounts();
      onChanged?.();
    } catch (error) {
      const message = handleApiError(error, t);
      if (message.includes('not in the whitelist')) {
        addToast(t('filemanager.mounts.messages.localPathNotWhitelisted'), 'error');
      } else if (message.includes('Normal users may only mount')) {
        addToast(t('filemanager.mounts.messages.normalUserLocalPathOnly'), 'error');
      } else {
        addToast(message, 'error');
      }
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (mountId: string) => {
    if (!window.confirm(t('filemanager.mounts.messages.confirmDelete'))) return;
    try {
      if (targetUserId) {
        await extractData(client.DELETE('/api/v1/file/admin/mounts/{user_id}/{mount_id}', { params: { path: { user_id: targetUserId, mount_id: mountId } } }));
      } else {
        await extractData(client.DELETE('/api/v1/file/mounts/{mount_id}', { params: { path: { mount_id: mountId } } }));
      }
      addToast(t('filemanager.mounts.messages.deleted'), 'success');
      setEditingId(null);
      await refreshMounts();
      onChanged?.();
    } catch (error) {
      addToast(handleApiError(error, t), 'error');
    }
  };

  const handleSync = async (mode: 'source_to_target' | 'target_to_source' | 'merge_latest') => {
    if (!syncSource || !syncTarget || syncSource.id === syncTarget.id) return;
    setSyncing(true);
    try {
      const body = { source_mount_id: syncSource.id, target_mount_id: syncTarget.id, mode };
      const request = targetUserId
        ? client.POST('/api/v1/file/admin/mounts/{user_id}/sync', { params: { path: { user_id: targetUserId } }, body })
        : client.POST('/api/v1/file/mounts/sync', { body });
      await extractData(request);
      addToast(t('filemanager.mounts.messages.synced'), 'success');
      await refreshMounts();
      onChanged?.();
    } catch (error) {
      addToast(handleApiError(error, t), 'error');
    } finally {
      setSyncing(false);
    }
  };

  if (!isOpen) return null;

  const sectionClass = cn(
    'rounded-2xl border p-4 sm:p-5',
    isDark ? 'bg-zinc-900 border-white/10' : 'bg-white border-gray-200 shadow-sm',
  );
  const labelClass = cn('text-sm font-bold', isDark ? 'text-white/70' : 'text-gray-700');
  const selectClass = cn(
    'h-10 w-full rounded-lg border px-3 text-sm font-mono',
    isDark ? 'border-white/15 bg-black/30 text-white' : 'border-gray-300 bg-white text-gray-900',
  );

  return (
    <GlassModalShell
      title={title || t('filemanager.mounts.title')}
      subtitle={editingMount?.name || t('filemanager.mounts.button')}
      icon={<Cloud size={24} />}
      onClose={onClose}
      compact="all"
      maxWidthClassName="max-w-5xl"
      panelClassName={cn(
        'h-[calc(100dvh-1rem)] overflow-hidden sm:h-auto',
        isDark ? 'bg-zinc-900 border-white/10 text-white' : 'bg-white border-gray-200 text-gray-900',
      )}
      bodyClassName="overflow-hidden p-0"
      closeButton={(
        <Button variant="ghost" size="sm" onClick={onClose} className="rounded-2xl h-12 w-12 p-0 hover:bg-white/5 shrink-0">
          <X size={24} className="opacity-40" />
        </Button>
      )}
    >
      <div className={cn('flex h-full min-h-0 flex-col sm:min-h-[560px]', isDark ? 'bg-zinc-900' : 'bg-gray-50')}>
        <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain custom-scrollbar px-3 py-3 sm:px-6 sm:py-5">
          {loading ? (
            <div className={cn('flex min-h-[280px] items-center justify-center rounded-2xl', isDark ? 'bg-white/[0.03] text-white/50' : 'bg-white border border-gray-200 text-gray-400')}>
              <p className="text-sm">{t('common.loading')}</p>
            </div>
          ) : (
            <div className="space-y-4">
              <div className={cn('rounded-xl border p-4 text-sm leading-6', isDark ? 'border-cyan-500/30 bg-cyan-500/10 text-cyan-100' : 'border-cyan-200 bg-cyan-50 text-cyan-900')}>
                <p>{t('filemanager.mounts.virtualRootNotice')}</p>
                <p className="mt-1">{t('filemanager.mounts.clientFolderNotice')}</p>
                {policy && (
                  <p className="mt-1">
                    {t('filemanager.mounts.policySummary', { current: policy.current_mounts, max: policy.max_mounts })}
                  </p>
                )}
              </div>

              <section className={sectionClass}>
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                  <h3 className="text-sm font-black">{t('filemanager.mounts.myMounts')}</h3>
                  <Button variant="outline" size="sm" onClick={startNew}>
                    <Plus size={16} className="mr-1" />
                    {t('filemanager.mounts.add')}
                  </Button>
                </div>
                {mounts.length === 0 ? (
                  <p className={cn('text-sm', isDark ? 'text-white/50' : 'text-gray-500')}>{t('filemanager.mounts.noMounts')}</p>
                ) : (
                  <div className="grid gap-2 md:grid-cols-2">
                    {mounts.map((mount) => (
                      <button
                        key={mount.id}
                        type="button"
                        onClick={() => {
                          setEditingId(mount.id);
                          setDraft(mountToDraft(mount));
                        }}
                        className={cn(
                          'rounded-xl border p-3 text-left',
                          editingId === mount.id
                            ? 'border-primary bg-primary/10'
                            : isDark ? 'border-white/10 bg-white/[0.03]' : 'border-gray-200 bg-gray-50',
                        )}
                      >
                        <div className="flex items-center gap-2 font-black">
                          <HardDrive size={16} />
                          <span className="truncate">{mount.name}</span>
                          <span className="font-mono text-sm opacity-70">{mount.mount_dir}</span>
                        </div>
                        <div className={cn('mt-1 text-xs', isDark ? 'text-white/50' : 'text-gray-500')}>
                          {mount.kind === 'local'
                            ? `${t('filemanager.mounts.localKind')}: ${mount.local_path ?? ''}`
                            : `${t('filemanager.mounts.backendKind')}: ${mount.backend_name ?? ''}`}
                          {' · '}
                          {formatBytes(mount.storage_used)}
                          {mount.quota_bytes > 0 ? ` / ${formatBytes(mount.quota_bytes)}` : ''}
                          {mount.enable ? '' : ` · ${t('filemanager.mounts.disabled')}`}
                        </div>
                        {mount.last_error && <div className="mt-1 text-xs text-rose-500">{mount.last_error}</div>}
                      </button>
                    ))}
                  </div>
                )}
              </section>

              <section className={sectionClass}>
                <h3 className="mb-4 text-sm font-black">
                  {editingId ? t('filemanager.mounts.editMount') : t('filemanager.mounts.add')}
                </h3>
                <div className="grid gap-4 md:grid-cols-2">
                  <div className="space-y-2">
                    <label htmlFor="mount-name" className={labelClass}>{t('common.name')}</label>
                    <Input id="mount-name" value={draft.name} onChange={(event) => setDraft((prev) => ({ ...prev, name: event.target.value }))} />
                  </div>
                  <div className="space-y-2">
                    <label htmlFor="mount-dir" className={labelClass}>{t('filemanager.mounts.mountDir')}</label>
                    <Input id="mount-dir" value={draft.mount_dir} onChange={(event) => setDraft((prev) => ({ ...prev, mount_dir: event.target.value }))} className="font-mono" placeholder="/disk" />
                    <p className={cn('text-xs', isDark ? 'text-white/50' : 'text-gray-500')}>{t('filemanager.mounts.mountDirHint')}</p>
                  </div>
                  <div className="space-y-2">
                    <label htmlFor="mount-kind" className={labelClass}>{t('filemanager.mounts.kind')}</label>
                    <select
                      id="mount-kind"
                      className={selectClass}
                      value={draft.kind}
                      disabled={Boolean(editingId)}
                      onChange={(event) => setDraft((prev) => ({ ...prev, kind: event.target.value as Draft['kind'] }))}
                    >
                      <option value="backend">{t('filemanager.mounts.backendKind')}</option>
                      <option value="local">{t('filemanager.mounts.localKind')}</option>
                    </select>
                  </div>
                  {draft.kind === 'backend' ? (
                    <div className="space-y-2">
                      <label htmlFor="mount-backend" className={labelClass}>{t('filemanager.mounts.storageBackend')}</label>
                      <select
                        id="mount-backend"
                        className={selectClass}
                        value={draft.backend_name}
                        disabled={Boolean(editingId)}
                        onChange={(event) => setDraft((prev) => ({ ...prev, backend_name: event.target.value }))}
                      >
                        <option value="">{t('common.none')}</option>
                        {(policy?.available_backends ?? []).map((backend) => (
                          <option key={backend.name} value={backend.name}>
                            {backend.name} ({backend.driver})
                          </option>
                        ))}
                        {editingMount?.backend_name && !(policy?.available_backends ?? []).some((backend) => backend.name === editingMount.backend_name) && (
                          <option value={editingMount.backend_name}>{editingMount.backend_name}</option>
                        )}
                      </select>
                      <p className={cn('text-xs', isDark ? 'text-white/50' : 'text-gray-500')}>{t('filemanager.mounts.backendHint')}</p>
                    </div>
                  ) : (
                    <>
                    <div className="space-y-2">
                      <label htmlFor="mount-local-path" className={labelClass}>{t('filemanager.mounts.localPath')}</label>
                      <Input id="mount-local-path" value={draft.local_path} disabled={Boolean(editingId)} onChange={(event) => setDraft((prev) => ({ ...prev, local_path: event.target.value }))} className="font-mono" />
                      <p className={cn('text-xs', isDark ? 'text-white/50' : 'text-gray-500')}>
                        {t('filemanager.mounts.localPathHint')}
                        {(policy?.user_local_mount_bases ?? []).length > 0 && (
                          <span className="font-mono"> {(policy?.user_local_mount_bases ?? []).join(', ')}</span>
                        )}
                      </p>
                    </div>
                    {targetUserId && (
                      <div className="space-y-2">
                        <label htmlFor="mount-local-backend" className={labelClass}>{t('filemanager.mounts.storageBackend')}</label>
                        <select
                          id="mount-local-backend"
                          className={selectClass}
                          value={draft.backend_name}
                          disabled={Boolean(editingId)}
                          onChange={(event) => setDraft((prev) => ({ ...prev, backend_name: event.target.value }))}
                        >
                          <option value="">{t('common.none')}</option>
                          {(policy?.available_backends ?? []).filter((backend) => backend.driver === 'fs').map((backend) => (
                            <option key={backend.name} value={backend.name}>
                              {backend.name} ({backend.driver})
                            </option>
                          ))}
                        </select>
                        <p className={cn('text-xs', isDark ? 'text-white/50' : 'text-gray-500')}>{t('filemanager.mounts.backendHint')}</p>
                      </div>
                    )}
                    </>
                  )}
                  <div className="space-y-2">
                    <label htmlFor="mount-quota" className={labelClass}>{t('filemanager.mounts.quotaBytes')}</label>
                    <Input id="mount-quota" type="number" inputMode="numeric" min={0} value={draft.quota_bytes} onChange={(event) => setDraft((prev) => ({ ...prev, quota_bytes: event.target.value }))} />
                    <p className={cn('text-xs', isDark ? 'text-white/50' : 'text-gray-500')}>{t('filemanager.mounts.quotaHint')}</p>
                  </div>
                  <label className={cn('flex items-center gap-3 self-end pb-2 text-sm font-bold', isDark ? 'text-white/70' : 'text-gray-700')}>
                    <input type="checkbox" className="h-5 w-5" checked={draft.enable} onChange={(event) => setDraft((prev) => ({ ...prev, enable: event.target.checked }))} />
                    {t('filemanager.mounts.enabled')}
                  </label>
                </div>
                {editingId && (
                  <p className={cn('mt-3 text-xs', isDark ? 'text-white/50' : 'text-gray-500')}>{t('filemanager.mounts.targetLockedHint')}</p>
                )}
              </section>

              {mounts.length >= 2 && (
                <section className={sectionClass}>
                  <h3 className="mb-2 flex items-center gap-2 text-sm font-black">
                    <FolderSync size={16} />
                    {t('filemanager.mounts.manualSync')}
                  </h3>
                  <p className={cn('mb-4 text-sm leading-6', isDark ? 'text-white/60' : 'text-gray-600')}>
                    {t('filemanager.mounts.manualSyncHint')}
                  </p>
                  <div className="grid gap-4 md:grid-cols-2">
                    <div className="space-y-2">
                      <label htmlFor="sync-source" className={labelClass}>{t('filemanager.mounts.syncFirst')}</label>
                      <select id="sync-source" className={selectClass} value={syncSourceId} onChange={(event) => setSyncSourceId(event.target.value)}>
                        {mounts.map((mount) => (
                          <option key={mount.id} value={mount.id}>{mount.mount_dir} ({mount.name})</option>
                        ))}
                      </select>
                    </div>
                    <div className="space-y-2">
                      <label htmlFor="sync-target" className={labelClass}>{t('filemanager.mounts.syncSecond')}</label>
                      <select id="sync-target" className={selectClass} value={syncTargetId} onChange={(event) => setSyncTargetId(event.target.value)}>
                        {mounts.map((mount) => (
                          <option key={mount.id} value={mount.id}>{mount.mount_dir} ({mount.name})</option>
                        ))}
                      </select>
                    </div>
                  </div>
                  {syncSource && syncTarget && syncSource.id !== syncTarget.id && (
                    <div className="mt-4 flex flex-col gap-2 sm:flex-row sm:flex-wrap">
                      <Button variant="outline" disabled={syncing} onClick={() => void handleSync('source_to_target')}>
                        {t('filemanager.mounts.syncDirection', { from: syncSource.mount_dir, to: syncTarget.mount_dir })}
                      </Button>
                      <Button variant="outline" disabled={syncing} onClick={() => void handleSync('target_to_source')}>
                        {t('filemanager.mounts.syncDirection', { from: syncTarget.mount_dir, to: syncSource.mount_dir })}
                      </Button>
                      <Button variant="outline" disabled={syncing} onClick={() => void handleSync('merge_latest')}>
                        {t('filemanager.mounts.syncMergeLatest')}
                      </Button>
                    </div>
                  )}
                </section>
              )}
            </div>
          )}
        </div>

        <div className={cn('shrink-0 border-t px-3 py-3 sm:px-6 sm:py-4', isDark ? 'border-white/10 bg-zinc-900/95' : 'border-gray-200 bg-white/95')}>
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-end">
            {editingId && (
              <Button variant="destructive" className="h-11 w-full rounded-xl text-sm sm:w-auto" onClick={() => void handleDelete(editingId)}>
                <Trash2 size={16} className="mr-2" />
                {t('filemanager.mounts.ui.deleteMount')}
              </Button>
            )}
            <Button className="h-11 w-full rounded-xl text-sm font-bold sm:w-auto" onClick={() => void handleSave()} disabled={saving}>
              {saving ? t('common.processing') : editingId ? t('filemanager.mounts.ui.applyChanges') : t('filemanager.mounts.ui.establishConnection')}
            </Button>
          </div>
        </div>
      </div>
    </GlassModalShell>
  );
};
