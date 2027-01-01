import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";
import { client } from "@/lib/api";
import { useResolvedTheme } from "@/hooks/useResolvedTheme";
import { PasswordInput } from "@/components/common/PasswordInput";

export type TelegramLoginStep = "phone" | "code" | "password" | "done";

export type TelegramLoginStatus = {
  configured: boolean;
  authorized: boolean;
  step: TelegramLoginStep;
  account_label?: string | null;
  password_hint?: string | null;
  backend_name?: string;
};

type Props = {
  backendName: string;
};

export const TelegramLoginPanel: React.FC<Props> = ({ backendName }) => {
  const { t } = useTranslation();
  const isDark = useResolvedTheme() === "dark";
  const [status, setStatus] = useState<TelegramLoginStatus | null>(null);
  const [unavailable, setUnavailable] = useState(false);
  const [busy, setBusy] = useState(false);
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [rebuildMessage, setRebuildMessage] = useState("");

  const applyResult = useCallback(
    (data: { data?: TelegramLoginStatus } | undefined, error: unknown) => {
      if (error || !data?.data) {
        setUnavailable(true);
        return;
      }
      setUnavailable(false);
      setStatus(data.data);
    },
    [],
  );

  const refresh = useCallback(async () => {
    const { data, error } = await client.GET(
      "/api/v1/file/admin/telegram/status",
    );
    applyResult(data, error);
  }, [applyResult]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    try {
      await action();
    } finally {
      setBusy(false);
    }
  };

  const submitPhone = () =>
    run(async () => {
      const { data, error } = await client.POST(
        "/api/v1/file/admin/telegram/login/phone",
        { body: { backend_name: backendName, phone } },
      );
      applyResult(data, error);
    });

  const submitCode = () =>
    run(async () => {
      const { data, error } = await client.POST(
        "/api/v1/file/admin/telegram/login/code",
        { body: { backend_name: backendName, code } },
      );
      applyResult(data, error);
    });

  const submitPassword = () =>
    run(async () => {
      const { data, error } = await client.POST(
        "/api/v1/file/admin/telegram/login/password",
        { body: { backend_name: backendName, password } },
      );
      applyResult(data, error);
      setPassword("");
    });

  const rebuild = () =>
    run(async () => {
      const { data, error } = await client.POST(
        "/api/v1/file/admin/telegram/rebuild-index",
        { body: { backend_name: backendName } },
      );
      if (!error && data?.data) {
        setRebuildMessage(
          t("telegramStorage.login.rebuildDone", {
            count: data.data.rebuilt_files,
          }),
        );
      }
    });

  const inputClass = cn(
    "mt-1 h-11 w-full rounded-xl border px-3 text-sm",
    isDark
      ? "border-white/10 bg-black/30 text-white"
      : "border-slate-300 bg-white text-slate-900",
  );
  const buttonClass =
    "inline-flex h-10 items-center rounded-xl border px-4 text-sm font-black disabled:opacity-50";
  const step = status?.authorized ? "done" : (status?.step ?? "phone");

  return (
    <div
      className={cn(
        "mt-4 rounded-2xl border p-4",
        isDark
          ? "border-white/10 bg-black/20"
          : "border-slate-200 bg-slate-50",
      )}
    >
      <div
        className={cn(
          "text-sm font-black",
          isDark ? "text-slate-100" : "text-slate-900",
        )}
      >
        {t("telegramStorage.login.title")}
      </div>
      <div className="mt-1 text-sm leading-6 text-slate-600 dark:text-slate-400">
        {t("telegramStorage.login.desc")}
      </div>
      <div className="mt-3 text-sm font-black text-slate-700 dark:text-slate-200">
        {unavailable
          ? t("telegramStorage.login.statusUnavailable")
          : status === null
            ? t("telegramStorage.login.statusLoading")
            : status.authorized
              ? t("telegramStorage.login.signedInAs", {
                  account: status.account_label ?? "",
                })
              : t("telegramStorage.login.notSignedIn")}
      </div>

      {!unavailable && step === "phone" && (
        <div className="mt-4 space-y-3">
          <div className="text-sm font-black">
            {t("telegramStorage.login.stepPhone")}
          </div>
          <label className="block text-sm font-black text-slate-700 dark:text-slate-200">
            {t("telegramStorage.login.phoneLabel")}
            <input
              className={inputClass}
              value={phone}
              placeholder={t("telegramStorage.login.phonePlaceholder")}
              onChange={(event) => setPhone(event.target.value)}
            />
          </label>
          <button
            type="button"
            className={buttonClass}
            disabled={busy || phone.trim().length === 0}
            onClick={() => void submitPhone()}
          >
            {busy
              ? t("telegramStorage.login.working")
              : t("telegramStorage.login.sendCode")}
          </button>
        </div>
      )}

      {!unavailable && step === "code" && (
        <div className="mt-4 space-y-3">
          <div className="text-sm font-black">
            {t("telegramStorage.login.stepCode")}
          </div>
          <label className="block text-sm font-black text-slate-700 dark:text-slate-200">
            {t("telegramStorage.login.codeLabel")}
            <input
              className={inputClass}
              value={code}
              inputMode="numeric"
              placeholder={t("telegramStorage.login.codePlaceholder")}
              onChange={(event) => setCode(event.target.value)}
            />
          </label>
          <div className="flex gap-2">
            <button
              type="button"
              className={buttonClass}
              disabled={busy || code.trim().length === 0}
              onClick={() => void submitCode()}
            >
              {busy
                ? t("telegramStorage.login.working")
                : t("telegramStorage.login.submitCode")}
            </button>
            <button
              type="button"
              className={buttonClass}
              disabled={busy}
              onClick={() => setStatus((prev) => (prev ? { ...prev, step: "phone" } : prev))}
            >
              {t("telegramStorage.login.restart")}
            </button>
          </div>
        </div>
      )}

      {!unavailable && step === "password" && (
        <div className="mt-4 space-y-3">
          <div className="text-sm font-black">
            {t("telegramStorage.login.stepPassword")}
          </div>
          {status?.password_hint ? (
            <div className="text-sm text-slate-600 dark:text-slate-400">
              {t("telegramStorage.login.passwordHint", {
                hint: status.password_hint,
              })}
            </div>
          ) : null}
          <label className="block text-sm font-black text-slate-700 dark:text-slate-200">
            {t("telegramStorage.login.passwordLabel")}
            <PasswordInput
              value={password}
              wrapperClassName="mt-1"
              inputClassName={cn(
                "h-11 w-full rounded-xl border px-3 text-sm",
                isDark
                  ? "border-white/10 bg-black/30 text-white"
                  : "border-slate-300 bg-white text-slate-900",
              )}
              onChange={(event) => setPassword(event.target.value)}
            />
          </label>
          <button
            type="button"
            className={buttonClass}
            disabled={busy || password.length === 0}
            onClick={() => void submitPassword()}
          >
            {busy
              ? t("telegramStorage.login.working")
              : t("telegramStorage.login.submitPassword")}
          </button>
        </div>
      )}

      {!unavailable && step === "done" && (
        <div className="mt-4 space-y-3">
          <button
            type="button"
            className={buttonClass}
            disabled={busy}
            onClick={() => void rebuild()}
          >
            {busy
              ? t("telegramStorage.login.working")
              : t("telegramStorage.login.rebuildIndex")}
          </button>
          {rebuildMessage ? (
            <div className="text-sm text-slate-600 dark:text-slate-400">
              {rebuildMessage}
            </div>
          ) : null}
        </div>
      )}
    </div>
  );
};
