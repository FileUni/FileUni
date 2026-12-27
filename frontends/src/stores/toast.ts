import { create } from 'zustand';
import { storageHub } from '../lib/storageHub';
import { useMessageCenterStore, type MessageCenterActionTarget } from './messageCenter.ts';


export type ToastType = 'info' | 'success' | 'warning' | 'error';


export type ToastDuration = 'short' | 'normal' | 'long' | 'persistent';

export const DURATION_MAP: Record<ToastDuration, number> = {
  short: 2000,
  normal: 3000,
  long: 5000,
  persistent: Infinity,
};


export interface ToastCenterBridgeOptions {
  title?: string;
  content?: string;
  action?: MessageCenterActionTarget;
}

export interface ToastOptions {
  type?: ToastType;
  duration?: ToastDuration;
  details?: string;
  showDoNotShowAgain?: boolean;
  doNotShowAgainKey?: string;
  userId?: string | number;
  channel?: 'toast-only' | 'toast-and-center';
  center?: ToastCenterBridgeOptions;
}


export interface Toast {
  id: string;
  message: string;
  type: ToastType;
  duration: ToastDuration;
  details?: string;
  showDoNotShowAgain: boolean;
  doNotShowAgainKey?: string;
  userId?: string | number;
  showDetails: boolean;
  doNotShowAgainChecked: boolean;
  createdAt: number;
  channel: 'toast-only' | 'toast-and-center';
  center?: ToastCenterBridgeOptions;
}


const DO_NOT_SHOW_PREFIX = 'fileuni_do_not_show_';


const getDoNotShowKey = (key: string, userId?: string | number): string => {
  const userSuffix = userId ? `_${userId}` : '';
  return `${DO_NOT_SHOW_PREFIX}${key}${userSuffix}`;
};


export const shouldShowToast = async (
  key: string,
  userId?: string | number
): Promise<boolean> => {
  const storageKey = getDoNotShowKey(key, userId);
  const value = await storageHub.getItem(storageKey);
  return value !== 'true';
};


export const setDoNotShowAgain = async (
  key: string,
  userId?: string | number,
  value: boolean = true
): Promise<void> => {
  const storageKey = getDoNotShowKey(key, userId);
  if (value) {
    await storageHub.setItem(storageKey, 'true');
  } else {
    await storageHub.removeItem(storageKey);
  }
};


interface ToastState {
  toasts: Toast[];


  addToast: (message: string, options?: ToastOptions | ToastType) => Promise<void>;


  removeToast: (id: string) => void;


  toggleDetails: (id: string) => void;


  setDoNotShowAgainChecked: (id: string, checked: boolean) => void;


  confirmDoNotShowAgain: (id: string) => Promise<void>;


  setDoNotShowAndClose: (id: string) => Promise<void>;


  checkAndShow: (
    message: string,
    key: string,
    userId?: string | number,
    options?: Omit<ToastOptions, 'showDoNotShowAgain' | 'doNotShowAgainKey'>
  ) => Promise<void>;
}

export const useToastStore = create<ToastState>((set, get) => ({
  toasts: [],

  addToast: async (message: string, options?: ToastOptions | ToastType) => {
    const normalizedOptions: ToastOptions = typeof options === 'string'
      ? { type: options }
      : (options || {});

    const {
      type = 'info',
      duration = 'normal',
      details,
      showDoNotShowAgain = false,
      doNotShowAgainKey,
      userId,
      channel = 'toast-only',
      center,
    } = normalizedOptions;

    const id = Math.random().toString(36).substring(2, 15);

    const toast: Toast = {
      id,
      message,
      type,
      duration,
      showDoNotShowAgain,
      showDetails: false,
      doNotShowAgainChecked: false,
      createdAt: Date.now(),
      channel,
      ...(details ? { details } : {}),
      ...(doNotShowAgainKey ? { doNotShowAgainKey } : {}),
      ...(userId !== undefined ? { userId } : {}),
      ...(center ? { center } : {}),
    };

    if (channel === 'toast-and-center') {
      useMessageCenterStore.getState().addItem({
        title: center?.title ?? message.split('\n')[0] ?? message,
        content: center?.content ?? details ?? message,
        level: type,
        ...(center?.action ? { action: center.action } : {}),
      });
    }

    set((state) => ({ toasts: [toast, ...state.toasts] }));


    if (duration !== 'persistent') {
      const timeout = DURATION_MAP[duration];
      setTimeout(() => {
        get().removeToast(id);
      }, timeout);
    }
  },

  removeToast: (id: string) => {
    set((state) => ({
      toasts: state.toasts.filter((t) => t.id !== id),
    }));
  },

  toggleDetails: (id: string) => {
    set((state) => ({
      toasts: state.toasts.map((t) =>
        t.id === id ? { ...t, showDetails: !t.showDetails } : t
      ),
    }));
  },

  setDoNotShowAgainChecked: (id: string, checked: boolean) => {
    set((state) => ({
      toasts: state.toasts.map((t) =>
        t.id === id ? { ...t, doNotShowAgainChecked: checked } : t
      ),
    }));
  },

  confirmDoNotShowAgain: async (id: string) => {
    const toast = get().toasts.find((t) => t.id === id);
    if (toast && toast.doNotShowAgainKey && toast.doNotShowAgainChecked) {
      await setDoNotShowAgain(toast.doNotShowAgainKey, toast.userId, true);
    }
    get().removeToast(id);
  },


  setDoNotShowAndClose: async (id: string) => {
    const toast = get().toasts.find((t) => t.id === id);
    if (toast && toast.doNotShowAgainKey) {
      await setDoNotShowAgain(toast.doNotShowAgainKey, toast.userId, true);
    }
    get().removeToast(id);
  },

  checkAndShow: async (
    message: string,
    key: string,
    userId?: string | number,
    options?: Omit<ToastOptions, 'showDoNotShowAgain' | 'doNotShowAgainKey'>
  ) => {
    const shouldShow = await shouldShowToast(key, userId);
    if (shouldShow) {
      await get().addToast(message, {
        ...options,
        showDoNotShowAgain: true,
        doNotShowAgainKey: key,
        ...(userId !== undefined ? { userId } : {}),
      });
    }
  },
}));


export const toast = {

  success: (msg: string, options?: Omit<ToastOptions, 'type'>) =>
    useToastStore.getState().addToast(msg, { ...options, type: 'success' }),
  error: (msg: string, options?: Omit<ToastOptions, 'type'>) =>
    useToastStore.getState().addToast(msg, { ...options, type: 'error' }),
  info: (msg: string, options?: Omit<ToastOptions, 'type'>) =>
    useToastStore.getState().addToast(msg, { ...options, type: 'info' }),
  warning: (msg: string, options?: Omit<ToastOptions, 'type'>) =>
    useToastStore.getState().addToast(msg, { ...options, type: 'warning' }),


  persistent: {
    success: (msg: string, options?: Omit<ToastOptions, 'type' | 'duration'>) =>
      useToastStore.getState().addToast(msg, { ...options, type: 'success', duration: 'persistent' }),
    error: (msg: string, options?: Omit<ToastOptions, 'type' | 'duration'>) =>
      useToastStore.getState().addToast(msg, { ...options, type: 'error', duration: 'persistent' }),
    info: (msg: string, options?: Omit<ToastOptions, 'type' | 'duration'>) =>
      useToastStore.getState().addToast(msg, { ...options, type: 'info', duration: 'persistent' }),
    warning: (msg: string, options?: Omit<ToastOptions, 'type' | 'duration'>) =>
      useToastStore.getState().addToast(msg, { ...options, type: 'warning', duration: 'persistent' }),
  },


  errorWithDetails: (
    message: string,
    details: string,
    options?: Omit<ToastOptions, 'type' | 'details'>
  ) =>
    useToastStore.getState().addToast(message, {
      ...options,
      type: 'error',
      details,
      duration: options?.duration || 'long',
    }),


  checkAndShow: async (
    message: string,
    key: string,
    userId?: string | number,
    options?: Omit<ToastOptions, 'showDoNotShowAgain' | 'doNotShowAgainKey'>
  ) => {
    await useToastStore.getState().checkAndShow(message, key, userId, options);
  },
};


export const clearDoNotShowSettings = async (userId?: string | number): Promise<void> => {
  const allEntries = await storageHub.listAllEntries();
  const keysToRemove = allEntries
    .filter((entry) => entry.key.startsWith(DO_NOT_SHOW_PREFIX))
    .filter((entry) => {
      if (!userId) return true;
      return entry.key.endsWith(`_${userId}`);
    });

  await Promise.all(keysToRemove.map((entry) => storageHub.removeItem(entry.key)));
};


export const getDoNotShowSettings = async (
  userId?: string | number
): Promise<{ key: string; value: boolean }[]> => {
  const allEntries = await storageHub.listAllEntries();
  const settings = allEntries
    .filter((entry) => entry.key.startsWith(DO_NOT_SHOW_PREFIX))
    .filter((entry) => {
      if (!userId) return true;
      return entry.key.endsWith(`_${userId}`);
    })
    .map((entry) => ({
      key: entry.key.replace(DO_NOT_SHOW_PREFIX, '').replace(/_\d+$/, ''),
      value: entry.value === 'true',
    }));

  return settings;
};
