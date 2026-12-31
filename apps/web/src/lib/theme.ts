import {
  detectSystemLocale,
  resolveLanguage,
  type LanguagePreference,
  type ResolvedLanguage,
} from "./i18n";
import type { SystemFont } from "./yoink-client";

export type ThemeMode = "system" | "dark" | "light";
export type ResolvedThemeMode = "dark" | "light";
export type RadiusPreset = "pill" | "rounded" | "compact";
export type FontScale = 90 | 100 | 110;

export function resolveThemeMode(mode: ThemeMode, prefersLight?: boolean): ResolvedThemeMode {
  if (mode === "dark" || mode === "light") return mode;
  const isLight =
    prefersLight ??
    (typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-color-scheme: light)").matches);
  return isLight ? "light" : "dark";
}

export interface ThemeSettings {
  language: LanguagePreference;
  mode: ThemeMode;
  brand: string;
  radius: RadiusPreset;
  font: string;
  scale: FontScale;
  nativeTitlebar: boolean;
  askSavePath: boolean;
  watchClipboard: boolean;
}

export interface FontOption {
  value: string;
  label: string;
  familyCss: string;
}

export const BRAND_PRESETS = [
  { label: "Spotify 绿", value: "#1ed760" },
  { label: "电光蓝", value: "#539df5" },
  { label: "琥珀橙", value: "#ffa42b" },
  { label: "珊瑚粉", value: "#f3727f" },
  { label: "薰衣草紫", value: "#a78bfa" },
] as const;

const STORAGE_KEY = "yoink-theme";

export const DEFAULT_THEME: ThemeSettings = {
  language: "system",
  mode: "dark",
  brand: "#1ed760",
  radius: "pill",
  font: "default",
  scale: 100,
  nativeTitlebar: false,
  askSavePath: false,
  watchClipboard: false,
};

const FALLBACK_SANS =
  '"Helvetica Neue", Arial, "PingFang SC", "Microsoft YaHei UI", "Microsoft YaHei", sans-serif';

const PRESET_STACKS: Record<string, { sans: string; title: string }> = {
  default: {
    sans: `SpotifyMixUI, ${FALLBACK_SANS}`,
    title: `SpotifyMixUITitle, SpotifyMixUI, ${FALLBACK_SANS}`,
  },
  system: {
    sans: `system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei UI", sans-serif`,
    title: `system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei UI", sans-serif`,
  },
  mono: {
    sans: '"JetBrains Mono", "Cascadia Code", ui-monospace, SFMono-Regular, monospace',
    title: '"JetBrains Mono", "Cascadia Code", ui-monospace, SFMono-Regular, monospace',
  },
};

export function sanitizeFontFamily(raw: string): string {
  return raw
    .replace(/["';\\{}<>`\r\n\t]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 80);
}

export function resolveFontStacks(font: string): { sans: string; title: string } {
  const key = font.trim();
  if (key in PRESET_STACKS) return PRESET_STACKS[key];
  const clean = sanitizeFontFamily(key);
  if (!clean) return PRESET_STACKS.default;
  const stack = `"${clean}", ${FALLBACK_SANS}`;
  return { sans: stack, title: stack };
}

function localizedLabelFor(font: SystemFont, locale: string): { label: string; matched: boolean } {
  const lower = locale.toLowerCase();
  if (lower.startsWith("zh")) {
    const exact =
      lower.includes("tw") || lower.includes("hk") || lower.includes("hant")
        ? (font.localized["zh-TW"] ?? font.localized["zh-CN"])
        : (font.localized["zh-CN"] ?? font.localized["zh-TW"]);
    if (exact) return { label: exact, matched: true };
    const heuristic =
      /[\u4e00-\u9fff]/.test(font.family) ||
      /(yahei|pingfang|simsun|simhei|kaiti|fangsong|dengxian|noto sans sc|noto serif sc|source han|harmonyos|misans|sarasa|lxgw|heiti|songti|youyuan|stxihei|stsong)/i.test(
        font.family,
      );
    return { label: font.family, matched: heuristic };
  }
  if (lower.startsWith("ja")) {
    if (font.localized.ja) return { label: font.localized.ja, matched: true };
    const heuristic =
      /[\u3040-\u30ff]/.test(font.family) ||
      /(meiryo|yu gothic|hiragino|noto sans jp|msgothic|msmincho)/i.test(font.family);
    return { label: font.family, matched: heuristic };
  }
  if (lower.startsWith("ko")) {
    if (font.localized.ko) return { label: font.localized.ko, matched: true };
    const heuristic =
      /[\uac00-\ud7af]/.test(font.family) ||
      /(malgun|gulim|dotum|batang|nanum|noto sans kr|apple sd)/i.test(font.family);
    return { label: font.family, matched: heuristic };
  }
  const label = font.localized.en ?? font.family;
  const isLatin = !/[\u3040-\u30ff\u4e00-\u9fff\uac00-\ud7af]/.test(label);
  return { label, matched: isLatin };
}

export function formatSystemFonts(
  fonts: SystemFont[],
  locale = detectSystemLocale(),
): FontOption[] {
  const mapped = fonts
    .map((font) => {
      const value = sanitizeFontFamily(font.family);
      if (!value) return null;
      const { label, matched } = localizedLabelFor(font, locale);
      return {
        value,
        label: sanitizeFontFamily(label) || value,
        familyCss: resolveFontStacks(value).sans,
        matched,
      };
    })
    .filter((item): item is NonNullable<typeof item> => item !== null);

  mapped.sort((a, b) => {
    if (a.matched !== b.matched) return a.matched ? -1 : 1;
    return a.label.localeCompare(b.label, locale);
  });

  return mapped.map(({ value, label, familyCss }) => ({ value, label, familyCss }));
}

export function computeOnBrandColor(hex: string): string {
  const clean = hex.replace("#", "").trim();
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return "#121212";
  const r = Number.parseInt(clean.slice(0, 2), 16) / 255;
  const g = Number.parseInt(clean.slice(2, 4), 16) / 255;
  const b = Number.parseInt(clean.slice(4, 6), 16) / 255;
  const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return luminance > 0.45 ? "#121212" : "#fdfdfd";
}

export function normalizeThemeSettings(parsed: Partial<ThemeSettings>): ThemeSettings {
  const font =
    typeof parsed.font === "string" && sanitizeFontFamily(parsed.font)
      ? parsed.font in PRESET_STACKS
        ? parsed.font
        : sanitizeFontFamily(parsed.font)
      : DEFAULT_THEME.font;
  return {
    language: parsed.language === "zh-CN" || parsed.language === "en" ? parsed.language : "system",
    mode: parsed.mode === "light" || parsed.mode === "system" ? parsed.mode : "dark",
    brand:
      typeof parsed.brand === "string" && /^#[0-9a-fA-F]{6}$/.test(parsed.brand)
        ? parsed.brand
        : DEFAULT_THEME.brand,
    radius: parsed.radius === "rounded" || parsed.radius === "compact" ? parsed.radius : "pill",
    font,
    scale: parsed.scale === 90 || parsed.scale === 110 ? parsed.scale : 100,
    nativeTitlebar: parsed.nativeTitlebar === true,
    askSavePath: parsed.askSavePath === true,
    watchClipboard: parsed.watchClipboard === true,
  };
}

export function loadThemeSettings(): ThemeSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_THEME;
    return normalizeThemeSettings(JSON.parse(raw) as Partial<ThemeSettings>);
  } catch {
    return DEFAULT_THEME;
  }
}

export function saveThemeSettings(settings: ThemeSettings) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage failures in restricted contexts.
  }
}

export function applyThemeSettings(settings: ThemeSettings): ResolvedLanguage {
  const root = document.documentElement;
  const resolvedLang = resolveLanguage(settings.language);
  const stacks = resolveFontStacks(settings.font);
  root.lang = resolvedLang;
  root.dataset.theme = resolveThemeMode(settings.mode);
  root.dataset.radius = settings.radius;
  root.style.setProperty("--color-brand", settings.brand);
  root.style.setProperty("--color-on-brand", computeOnBrandColor(settings.brand));
  root.style.setProperty("--font-sans", stacks.sans);
  root.style.setProperty("--font-title", stacks.title);
  root.style.fontSize = `${settings.scale}%`;
  return resolvedLang;
}
