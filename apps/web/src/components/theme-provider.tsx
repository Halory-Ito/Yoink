import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { getMessages, resolveLanguage, type MessageKey, type ResolvedLanguage } from "@/lib/i18n";
import {
  applyThemeSettings,
  DEFAULT_THEME,
  loadThemeSettings,
  normalizeThemeSettings,
  saveThemeSettings,
  type ThemeSettings,
} from "@/lib/theme";

interface ThemeContextValue {
  theme: ThemeSettings;
  lang: ResolvedLanguage;
  t: Record<MessageKey, string>;
  hydrateTheme: (incoming: Partial<ThemeSettings>) => void;
  updateTheme: (patch: Partial<ThemeSettings>) => ThemeSettings;
  resetTheme: () => ThemeSettings;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setTheme] = useState<ThemeSettings>(loadThemeSettings);

  useEffect(() => {
    applyThemeSettings(theme);
    saveThemeSettings(theme);
    if (theme.mode !== "system" || typeof window.matchMedia !== "function") return;
    const media = window.matchMedia("(prefers-color-scheme: light)");
    const handleChange = () => applyThemeSettings(theme);
    media.addEventListener("change", handleChange);
    return () => media.removeEventListener("change", handleChange);
  }, [theme]);

  const hydrateTheme = useCallback((incoming: Partial<ThemeSettings>) => {
    setTheme(normalizeThemeSettings(incoming));
  }, []);

  const updateTheme = useCallback(
    (patch: Partial<ThemeSettings>) => {
      const next = normalizeThemeSettings({ ...theme, ...patch });
      setTheme(next);
      return next;
    },
    [theme],
  );

  const resetTheme = useCallback(() => {
    setTheme(DEFAULT_THEME);
    return DEFAULT_THEME;
  }, []);

  const value = useMemo<ThemeContextValue>(() => {
    const lang = resolveLanguage(theme.language);
    return {
      theme,
      lang,
      t: getMessages(lang),
      hydrateTheme,
      updateTheme,
      resetTheme,
    };
  }, [theme, hydrateTheme, updateTheme, resetTheme]);

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useAppTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useAppTheme must be used within ThemeProvider");
  return ctx;
}
