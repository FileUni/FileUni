import { useState } from 'react';
import { Trash2, AlertTriangle } from 'lucide-react';
import { useAdminI18n } from '../AdminDashboardApp';
import { readJson, type ApiMessagePayload } from '../../lib/http';


export default function AdminMaintenanceTab() {
  const { t } = useAdminI18n();
  const [loading, setLoading] = useState(false);


  const handleCleanup = async (period: string) => {
    if (!confirm(`${t('maint.confirmCleanup')} ${period}?`)) return;
    setLoading(true);
    try {
      const res = await fetch('/api/admin/maintenance/cleanup', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ type: 'feedback', period }),
      });
      const data = await readJson<ApiMessagePayload>(res);
      alert(data.message || t('common.success'));
    } catch { alert(t('common.error')); }
    setLoading(false);
  };

  const cleanupItems = [
    { label: t('maint.cleanup30'), id: '30' },
    { label: t('maint.cleanup90'), id: '90' },
    { label: t('maint.cleanup180'), id: '180' },
    { label: t('maint.cleanupAll'), id: 'all' },
  ];

  return (
    <div className="space-y-6 max-w-2xl">
      <h2 className="text-2xl font-bold">{t('maint.title')}</h2>

      <div className="bg-amber-500/10 border border-amber-500/20 p-4 rounded-xl flex items-start gap-4 text-amber-700 dark:text-amber-400">
        <AlertTriangle size={24} className="shrink-0" />
        <div>
          <p className="text-sm font-bold">{t('maint.warning')}</p>
          <p className="text-sm mt-1">{t('maint.warningDesc')}</p>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {cleanupItems.map(item => (
          <button
            type="button"
            key={item.id}
            disabled={loading}
            onClick={() => handleCleanup(item.id)}
            className="p-6 bg-card border rounded-2xl flex flex-col items-center gap-3 hover:border-primary/50 transition-all group disabled:opacity-50"
          >
            <Trash2 className="text-muted-foreground group-hover:text-destructive transition-colors" size={24} />
            <span className="text-sm font-bold">{item.label}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
