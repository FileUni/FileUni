import { useTranslation } from 'react-i18next';
import { GlassModalShell } from '@fileuni/ts-shared/modal-shell';
import { Button } from '@/components/ui/Button.tsx';
import { AlertTriangle, X } from 'lucide-react';

interface ConfirmDestructiveModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSubmit: (actionType: 'physical_delete' | 'mode_remove') => void;
  title: string;
  message: string;
  confirmLabel?: string;
  mode?: string | undefined;
  isModeSpecific?: boolean;
}


export const ConfirmDestructiveModal = ({
  isOpen,
  onClose,
  onSubmit,
  title,
  message,
  confirmLabel,
  mode,
  isModeSpecific = false
}: ConfirmDestructiveModalProps) => {
  const { t } = useTranslation();

  const handleAction = (type: 'physical_delete' | 'mode_remove') => {
    onSubmit(type);
    onClose();
  };

  if (!isOpen) {
    return null;
  }

  return (
    <GlassModalShell
      title={title}
      icon={<AlertTriangle size={24} />}
      onClose={onClose}
      compact="all"
      maxWidthClassName="max-w-sm"
      closeButton={(
        <Button
          variant="ghost"
          size="sm"
          onClick={onClose}
          className="rounded-2xl h-12 w-12 p-0 hover:bg-zinc-100/80 dark:hover:bg-white/10 text-foreground/50 dark:text-white/40 shrink-0"
        >
          <X size={24} />
        </Button>
      )}
    >
      <div className="flex flex-col items-center gap-4 py-2 text-center">
        <div className="relative">
          <div className="w-16 h-16 rounded-full bg-red-500/10 flex items-center justify-center mb-2">
            <AlertTriangle className="text-red-500" size={32} />
          </div>
        </div>

        <p className="text-sm font-medium leading-6 text-slate-600 dark:text-white/65">
          {message}
        </p>

        <div className="flex flex-col w-full gap-2 mt-4">
          <Button
            variant="destructive"
            onClick={() => handleAction('physical_delete')}
            data-testid="file-destructive-confirm"
            className="rounded-xl w-full"
          >
            {confirmLabel || t('filemanager.actions.deletePhysical')}
          </Button>

          {isModeSpecific && mode === 'favorites' && (
            <Button
              variant="outline"
              onClick={() => handleAction('mode_remove')}
              className="rounded-xl w-full border-primary/20 bg-white text-primary hover:bg-primary/5 dark:bg-white/[0.03]"
            >
              {t('filemanager.actions.removeFavorite')}
            </Button>
          )}

          {isModeSpecific && mode === 'recent' && (
            <Button
              variant="outline"
              onClick={() => handleAction('mode_remove')}
              className="rounded-xl w-full border-primary/20 bg-white text-primary hover:bg-primary/5 dark:bg-white/[0.03]"
            >
              {t('filemanager.actions.removeHistory')}
            </Button>
          )}

          {isModeSpecific && mode === 'shares' && (
            <Button
              variant="outline"
              onClick={() => handleAction('mode_remove')}
              className="rounded-xl w-full border-primary/20 bg-white text-primary hover:bg-primary/5 dark:bg-white/[0.03]"
            >
              {t('filemanager.actions.cancelShare')}
            </Button>
          )}

          <Button variant="ghost" onClick={onClose} className="rounded-xl w-full">
            {t('common.cancel')}
          </Button>
        </div>
      </div>
    </GlassModalShell>
  );
};
