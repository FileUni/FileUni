import { useCallback, useState } from "react";
import type { ConfigError, ConfigNoteEntry } from "./ConfigRawEditor";
import type { SystemHardwareInfo } from "./ConfigQuickSettingsModal";

export type ConfigWorkbenchSummaryLevel =
  | "success"
  | "warning"
  | "error"
  | "info";

export type ConfigFileFormat = "yaml" | "lua";

export type ConfigWorkbenchData = {
  configPath: string;
  content: string;
  rawContent?: string;
  configFormat?: ConfigFileFormat;
  notes: Record<string, ConfigNoteEntry>;
  runtimeOs?: string;
  systemHardware?: SystemHardwareInfo | null;
};

export type UseConfigWorkbenchControllerOptions = {
  initialLoading?: boolean;
  load?: (() => Promise<ConfigWorkbenchData>) | undefined;
};

type ConfigWorkbenchValidationLike = {
  message: string;
  line?: number | null;
  column?: number | null;
  key?: string | null;
};

export const normalizeConfigValidationErrors = (raw: unknown): ConfigError[] => {
  if (!Array.isArray(raw)) {
    return [];
  }
  return raw
    .filter((item): item is ConfigWorkbenchValidationLike => {
      if (typeof item !== "object" || item === null) {
        return false;
      }
      const candidate = item as Record<string, unknown>;
      if (typeof candidate["message"] !== "string") {
        return false;
      }
      if (
        candidate["line"] !== undefined &&
        candidate["line"] !== null &&
        typeof candidate["line"] !== "number"
      ) {
        return false;
      }
      if (
        candidate["column"] !== undefined &&
        candidate["column"] !== null &&
        typeof candidate["column"] !== "number"
      ) {
        return false;
      }
      if (
        candidate["key"] !== undefined &&
        candidate["key"] !== null &&
        typeof candidate["key"] !== "string"
      ) {
        return false;
      }
      return true;
    })
    .map((item) => ({
      message: item.message,
      line: typeof item.line === "number" ? item.line : 0,
      column: typeof item.column === "number" ? item.column : 0,
      key: typeof item.key === "string" ? item.key : null,
    }));
};

export const extractConfigValidationErrorsFromException = (
  error: unknown,
): ConfigError[] => {
  if (typeof error !== "object" || error === null) {
    return [];
  }
  const payload = (error as Record<string, unknown>)["data"];
  return normalizeConfigValidationErrors(payload);
};

export const normalizeConfigNotes = <
  TNote extends {
    desc_en?: string | null;
    desc_zh?: string | null;
    example?: string | null;
  },
>(
  notes: Record<string, TNote>,
): Record<string, ConfigNoteEntry> => {
  return Object.fromEntries(
    Object.entries(notes).map(([key, note]) => [
      key,
      {
        desc_en: note.desc_en ?? "",
        desc_zh: note.desc_zh ?? "",
        example: note.example ?? "",
      },
    ]),
  );
};

export const useConfigWorkbenchController = ({
  initialLoading = true,
  load,
}: UseConfigWorkbenchControllerOptions) => {
  const [loading, setLoading] = useState(initialLoading);
  const [configPath, setConfigPath] = useState("");
  const [content, setContent] = useState("");
  const [savedContent, setSavedContent] = useState("");
  const [rawContent, setRawContent] = useState("");
  const [savedRawContent, setSavedRawContent] = useState("");
  const [configFormat, setConfigFormat] = useState<ConfigFileFormat>("yaml");
  const [editedSource, setEditedSource] = useState<"visual" | "raw">("visual");
  const [notes, setNotes] = useState<Record<string, ConfigNoteEntry>>({});
  const [validationErrors, setValidationErrors] = useState<ConfigError[]>([]);
  const [saveSummary, setSaveSummary] = useState("");
  const [saveSummaryLevel, setSaveSummaryLevel] =
    useState<ConfigWorkbenchSummaryLevel>("info");
  const [runtimeOs, setRuntimeOs] = useState("");
  const [systemHardware, setSystemHardware] =
    useState<SystemHardwareInfo | null>(null);

  const clearSaveSummary = useCallback(() => {
    setSaveSummary("");
    setSaveSummaryLevel("info");
  }, []);

  const applyWorkbenchData = useCallback(
    (data: ConfigWorkbenchData) => {
      setConfigPath(data.configPath);
      setContent(data.content);
      setSavedContent(data.content);
      setRawContent(data.rawContent ?? data.content);
      setSavedRawContent(data.rawContent ?? data.content);
      setConfigFormat(
        data.configFormat ??
          (data.configPath.toLowerCase().endsWith(".lua") ? "lua" : "yaml"),
      );
      setEditedSource("visual");
      setNotes(data.notes);
      setValidationErrors([]);
      clearSaveSummary();
      setRuntimeOs(data.runtimeOs ?? "");
      setSystemHardware(data.systemHardware ?? null);
    },
    [clearSaveSummary],
  );

  const loadWorkbench = useCallback(async () => {
    if (!load) {
      throw new Error("Config workbench loader is not configured");
    }
    setLoading(true);
    try {
      const data = await load();
      applyWorkbenchData(data);
      return data;
    } finally {
      setLoading(false);
    }
  }, [applyWorkbenchData, load]);

  const resetToSaved = useCallback(() => {
    setContent(savedContent);
    setRawContent(savedRawContent);
    setEditedSource("visual");
    setValidationErrors([]);
  }, [savedContent, savedRawContent]);

  const clearValidationErrors = useCallback(() => {
    setValidationErrors([]);
  }, []);

  const setSummary = useCallback(
    (summary: string, level: ConfigWorkbenchSummaryLevel) => {
      setSaveSummary(summary);
      setSaveSummaryLevel(level);
    },
    [],
  );

  return {
    loading,
    setLoading,
    configPath,
    setConfigPath,
    content,
    setContent,
    savedContent,
    setSavedContent,
    rawContent,
    setRawContent,
    savedRawContent,
    setSavedRawContent,
    configFormat,
    setConfigFormat,
    editedSource,
    setEditedSource,
    notes,
    setNotes,
    validationErrors,
    setValidationErrors,
    clearValidationErrors,
    saveSummary,
    saveSummaryLevel,
    setSummary,
    clearSaveSummary,
    runtimeOs,
    setRuntimeOs,
    systemHardware,
    setSystemHardware,
    loadWorkbench,
    applyWorkbenchData,
    resetToSaved,
  };
};
