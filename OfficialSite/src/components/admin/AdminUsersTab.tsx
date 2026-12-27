import { useState, useEffect, useCallback } from 'react';
import {
  Search,
  Trash2,
  Mail,
  KeyRound,
  RotateCcw,
  Eye,
  EyeOff,
  MessageSquare,
  Loader2
} from 'lucide-react';
import { useAdminI18n, navigateTo } from '../AdminDashboardApp';
import type { AdminUser } from '../AdminDashboardApp';
import { readJson, type ApiMessagePayload } from '../../lib/http';


export default function AdminUsersTab() {
  const { t, lang } = useAdminI18n();
  const [users, setUsers] = useState<AdminUser[]>([]);
  const [loading, setLoading] = useState(true);
  const [search, setSearch] = useState('');
  const [showDeleted, setShowDeleted] = useState(false);


  const fetchUsers = useCallback(async () => {
    setLoading(true);
    try {
      const res = await fetch(`/api/admin/users/list?includeDeleted=true`);
      const data = await readJson<AdminUser[]>(res);
      setUsers(Array.isArray(data) ? data : []);
    } catch { setUsers([]); }
    setLoading(false);
  }, []);

  useEffect(() => { fetchUsers(); }, [fetchUsers]);

  const filteredUsers = users.filter(u => {
    if (!showDeleted && u.deleted_at) return false;
    if (search) {
      const q = search.toLowerCase();
      return u.username.toLowerCase().includes(q) || (u.email || '').toLowerCase().includes(q);
    }
    return true;
  });

  const activeCount = users.filter(u => !u.deleted_at).length;
  const deletedCount = users.filter(u => u.deleted_at).length;


  const handleUpdateRole = async (id: number, currentRole: string) => {
    const newRole = currentRole === 'admin' ? 'user' : 'admin';
    if (!confirm(`${t('users.role')}: ${newRole}?`)) return;
    const res = await fetch('/api/admin/users/update', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id, role: newRole }),
    });
    if (res.ok) fetchUsers();
    else {
      const data = await readJson<ApiMessagePayload>(res);
      alert(data.error || t('common.error'));
    }
  };


  const handleDelete = async (id: number, username: string) => {
    if (!confirm(`${t('users.confirmDelete')} "${username}"?\n${t('users.cannotBeUndone')}\n${t('users.dataHidden')}`)) return;
    const res = await fetch('/api/admin/users/update', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id, action: 'delete' }),
    });
    if (res.ok) fetchUsers();
    else {
      const data = await readJson<ApiMessagePayload>(res);
      alert(data.error || t('common.error'));
    }
  };


  const handleRestore = async (id: number, username: string) => {
    if (!confirm(`${t('users.confirmRestore')} "${username}"?`)) return;
    const res = await fetch('/api/admin/users/update', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id, action: 'restore' }),
    });
    if (res.ok) fetchUsers();
    else {
      const data = await readJson<ApiMessagePayload>(res);
      alert(data.error || t('common.error'));
    }
  };


  const openEditModal = (userId: number, username: string, mode: 'email' | 'password', initialValue?: string) => {
    window.dispatchEvent(new CustomEvent('open-user-edit', {
      detail: { userId, username, mode, initialValue },
    }));
  };

  if (loading) {
    return <div className="flex items-center justify-center py-20"><Loader2 className="animate-spin h-8 w-8 text-muted-foreground" /></div>;
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
        <div>
          <h2 className="text-2xl font-bold mb-1">{t('users.title')}</h2>
          <p className="text-muted-foreground text-sm">
            {search
              ? `${t('users.foundUsers')} ${filteredUsers.length} ${t('users.usersLabel')}`
              : `${t('users.totalUsers')}: ${activeCount} | ${t('users.deletedUsers')}: ${deletedCount}`
            }
          </p>
        </div>
        <div className="flex flex-col sm:flex-row gap-3 w-full md:w-auto">
          <div className="relative flex-1 sm:w-64">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-muted-foreground" />
            <input
              type="text"
              value={search}
              onChange={e => setSearch(e.target.value)}
              placeholder={t('users.search')}
              className="w-full pl-10 pr-4 py-2 border rounded-xl bg-card focus:ring-2 focus:ring-primary/20 outline-none text-sm"
            />
          </div>
          <button
            type="button"
            onClick={() => setShowDeleted(!showDeleted)}
            className={`flex items-center justify-center gap-2 px-4 py-2 border rounded-xl transition-all text-sm ${showDeleted ? 'bg-primary text-white border-primary' : 'bg-card hover:bg-muted'}`}
          >
            {showDeleted ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
            {showDeleted ? t('users.hideDeleted') : t('users.showDeleted')}
            {deletedCount > 0 && (
              <span className="px-1.5 py-0.5 rounded-full text-sm font-bold bg-red-500 text-white">{deletedCount}</span>
            )}
          </button>
        </div>
      </div>

      <div className="border rounded-2xl overflow-hidden bg-card shadow-sm">
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="bg-muted/50 border-b">
              <tr>
                <th className="px-6 py-4 font-bold">{t('users.user')}</th>
                <th className="px-6 py-4 font-bold">{t('users.role')}</th>
                <th className="px-6 py-4 font-bold">{t('users.actions')}</th>
                <th className="px-6 py-4 font-bold text-right">{t('users.manage')}</th>
              </tr>
            </thead>
            <tbody className="divide-y">
              {filteredUsers.length === 0 ? (
                <tr>
                  <td colSpan={4} className="px-6 py-12 text-center text-muted-foreground">{t('users.noUsersFound')}</td>
                </tr>
              ) : filteredUsers.map(u => (
                <tr key={u.id} className={`hover:bg-muted/30 transition-colors ${u.deleted_at ? 'opacity-60 bg-red-50/30 dark:bg-red-900/10' : ''}`}>
                  <td className="px-6 py-4">
                    <div className="flex items-center gap-3">
                      <div className={`w-10 h-10 rounded-full flex items-center justify-center font-bold text-lg ${u.deleted_at ? 'bg-red-100 text-red-600 dark:bg-red-900/30 dark:text-red-400' : 'bg-primary/10 text-primary'}`}>
                        {u.username.charAt(0).toUpperCase()}
                      </div>
                      <div>
                        <div className="flex items-center gap-2 flex-wrap">
                          <p className="font-bold text-base">{u.username}</p>
                          <span className="text-sm text-muted-foreground border px-1 rounded uppercase">
                            {t('users.registered')} {new Date(u.created_at).toLocaleDateString()}
                          </span>
                          {u.deleted_at && (
                            <span className="text-sm text-red-600 bg-red-100 dark:bg-red-900/30 dark:text-red-400 px-1.5 py-0.5 rounded uppercase font-bold">
                              {t('users.deleted')} {new Date(u.deleted_at).toLocaleDateString()}
                            </span>
                          )}
                        </div>
                        <p className="text-sm text-muted-foreground flex items-center gap-1 mt-0.5">
                          <Mail className="h-3 w-3" /> {u.email || t('users.noEmail')}
                        </p>
                      </div>
                    </div>
                  </td>
                  <td className="px-6 py-4">
                    <button
                      type="button"
                      onClick={() => handleUpdateRole(u.id, u.role)}
                      className={`px-2 py-0.5 rounded text-sm font-bold uppercase transition-all hover:ring-2 hover:ring-primary/20 ${u.role === 'admin' ? 'bg-primary text-white' : 'bg-muted text-muted-foreground hover:bg-muted/80'}`}
                    >
                      {u.role}
                    </button>
                  </td>
                  <td className="px-6 py-4">
                    <div className="flex items-center gap-2">
                      {u.deleted_at ? (
                        <button
                          type="button"
                          className="p-2 bg-green-50 hover:bg-green-100 dark:bg-green-900/20 dark:hover:bg-green-900/30 text-green-600 dark:text-green-400 rounded-lg transition-all"
                          title={t('users.restoreUser')}
                          onClick={() => handleRestore(u.id, u.username)}
                        >
                          <RotateCcw className="h-4 w-4" />
                        </button>
                      ) : (
                        <>
                          <button
                            type="button"
                            className="p-2 hover:bg-primary/10 hover:text-primary rounded-lg transition-colors"
                            title={t('users.updateEmail')}
                            onClick={() => openEditModal(u.id, u.username, 'email', u.email || '')}
                          >
                            <Mail className="h-4 w-4" />
                          </button>
                          <button
                            type="button"
                            className="p-2 hover:bg-primary/10 hover:text-primary rounded-lg transition-colors"
                            title={t('users.resetPassword')}
                            onClick={() => openEditModal(u.id, u.username, 'password')}
                          >
                            <KeyRound className="h-4 w-4" />
                          </button>
                          <button
                            type="button"
                            className="p-2 hover:bg-destructive/10 hover:text-destructive rounded-lg transition-colors"
                            title={t('users.deleteUser')}
                            onClick={() => handleDelete(u.id, u.username)}
                          >
                            <Trash2 className="h-4 w-4" />
                          </button>
                        </>
                      )}
                    </div>
                  </td>
                  <td className="px-6 py-4 text-right">
                    <div className="flex justify-end gap-2">
                      <button
                        type="button"
                        onClick={() => { setSearch(''); navigateTo(lang, 'feedback'); setTimeout(() => window.dispatchEvent(new CustomEvent('admin-search', { detail: u.username })), 100); }}
                        className="p-2 bg-muted/50 rounded-lg hover:bg-primary/10 hover:text-primary transition-all"
                        title={t('users.viewFeedback')}
                      >
                        <MessageSquare className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
