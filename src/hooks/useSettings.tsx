import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { api, DEFAULT_SETTINGS, inTauri } from "../lib/api";
import type { ModelInfo, Settings } from "../types";

interface Ctx {
  settings: Settings;
  update: (patch: Partial<Settings>) => Promise<void>;
  models: ModelInfo[];
  loaded: boolean;
}

const SettingsContext = createContext<Ctx | null>(null);

function applyTheme(theme: Settings["theme"]) {
  const resolved = theme === "system" ? (window.matchMedia?.("(prefers-color-scheme: light)").matches ? "light" : "dark") : theme;
  document.documentElement.dataset.theme = resolved;
}

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let alive = true;
    (async () => {
      if (inTauri()) {
        try {
          const [s, m] = await Promise.all([api.getSettings(), api.models()]);
          if (alive) {
            setSettings(s);
            setModels(m);
          }
        } catch (e) {
          console.error("failed to load settings", e);
        }
      }
      if (alive) setLoaded(true);
    })();
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    applyTheme(settings.theme);
    if (settings.theme !== "system") return;
    const mq = window.matchMedia?.("(prefers-color-scheme: light)");
    const h = () => applyTheme("system");
    mq?.addEventListener?.("change", h);
    return () => mq?.removeEventListener?.("change", h);
  }, [settings.theme]);

  const update = useCallback(
    async (patch: Partial<Settings>) => {
      const next = { ...settings, ...patch };
      setSettings(next);
      if (inTauri()) await api.saveSettings(next);
    },
    [settings],
  );

  const value = useMemo(() => ({ settings, update, models, loaded }), [settings, update, models, loaded]);
  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
}

export function useSettings(): Ctx {
  const c = useContext(SettingsContext);
  if (!c) throw new Error("useSettings must be used inside SettingsProvider");
  return c;
}
