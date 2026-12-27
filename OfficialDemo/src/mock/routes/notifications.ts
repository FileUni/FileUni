import { demoUnsupportedWriteResponse, ok } from '../response';

interface DemoNotificationItem {
  id: string;
  title: string;
  content: string;
  msg_type: string;
  level: 'info' | 'warning' | 'error' | 'success';
  sender_id?: string;
  extra_data?: ({ task_id?: string } & Record<string, unknown>) | undefined;
  created_at: string;
  is_read: boolean;
  read_at?: string;
}

const notifications = new Map<string, DemoNotificationItem>([
  ['notif-demo-1', {
    id: 'notif-demo-1',
    title: 'OfficialDemo ready',
    content: 'Admin dashboard, file previews, and Nextcloud Notes are available for demo walkthroughs.',
    msg_type: 'system',
    level: 'success',
    created_at: '2026-04-07T00:20:00.000Z',
    is_read: false,
  }],
  ['notif-demo-2', {
    id: 'notif-demo-2',
    title: 'Plugin showcase is simplified',
    content: 'The current official demo focuses on file management, previews, plugin basics, and Nextcloud walkthroughs.',
    msg_type: 'plugin',
    level: 'info',
    created_at: '2026-04-07T00:10:00.000Z',
    is_read: false,
  }],
  ['notif-demo-3', {
    id: 'notif-demo-3',
    title: 'Document integrations are demo-only',
    content: 'WOPI, Microsoft Online, and Google Viewer are presented as feature previews and do not open a real editing session.',
    msg_type: 'office',
    level: 'warning',
    created_at: '2026-04-06T23:50:00.000Z',
    is_read: true,
    read_at: '2026-04-07T00:00:00.000Z',
  }],
]);

const listNotifications = () => [...notifications.values()].sort((a, b) => b.created_at.localeCompare(a.created_at));
const unreadCount = () => listNotifications().filter((item) => !item.is_read).length;

export const handleNotificationRequest = async (pathname: string, request: Request): Promise<Response | null> => {
  if (pathname === '/api/v1/notifications' && request.method === 'GET') {
    return ok(listNotifications());
  }

  if (pathname === '/api/v1/notifications/unread-count' && request.method === 'GET') {
    return ok(unreadCount());
  }

  if (pathname === '/api/v1/notifications/read' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not change notification read state.');
  }

  if (pathname === '/api/v1/notifications/read-all' && request.method === 'POST') {
    return demoUnsupportedWriteResponse('OfficialDemo does not change notification read state.');
  }

  if (pathname === '/api/v1/notifications' && request.method === 'DELETE') {
    return demoUnsupportedWriteResponse('OfficialDemo does not delete notifications.');
  }

  return null;
};
