import { describe, expect, it } from "vite-plus/test";
import {
  computeOnBrandColor,
  formatSystemFonts,
  normalizeThemeSettings,
  resolveFontStacks,
  resolveThemeMode,
  sanitizeFontFamily,
} from "@/lib/theme";
import type { SystemFont } from "@/lib/yoink-client";

describe("theme helpers", () => {
  it("chooses high-contrast foreground color based on brand luminance", () => {
    expect(computeOnBrandColor("#1ed760")).toBe("#121212");
    expect(computeOnBrandColor("#1e293b")).toBe("#fdfdfd");
    expect(computeOnBrandColor("invalid")).toBe("#121212");
  });

  it("sanitizes custom font names and builds safe font stacks", () => {
    expect(sanitizeFontFamily('HarmonyOS Sans SC"; color:red')).toBe("HarmonyOS Sans SC color:red");
    const stack = resolveFontStacks("PingFang SC");
    expect(stack.sans).toContain('"PingFang SC"');
    expect(stack.title).toContain('"PingFang SC"');
  });

  it("localizes and sorts installed system fonts prioritizing the current system language", () => {
    const sample: SystemFont[] = [
      { family: "Arial", localized: { en: "Arial" } },
      { family: "Microsoft YaHei", localized: { en: "Microsoft YaHei", "zh-CN": "微软雅黑" } },
      { family: "Segoe UI", localized: { en: "Segoe UI" } },
      { family: "Yu Gothic", localized: { en: "Yu Gothic", ja: "游ゴシック" } },
    ];

    const zhList = formatSystemFonts(sample, "zh-CN");
    expect(zhList[0]).toMatchObject({ value: "Microsoft YaHei", label: "微软雅黑" });

    const jaList = formatSystemFonts(sample, "ja-JP");
    expect(jaList[0]).toMatchObject({ value: "Yu Gothic", label: "游ゴシック" });

    const enList = formatSystemFonts(sample, "en-US");
    expect(enList.map((f) => f.label)).toEqual([
      "Arial",
      "Microsoft YaHei",
      "Segoe UI",
      "Yu Gothic",
    ]);
  });

  it("resolves system theme mode from prefers-color-scheme and preserves system preference", () => {
    expect(resolveThemeMode("dark", true)).toBe("dark");
    expect(resolveThemeMode("light", false)).toBe("light");
    expect(resolveThemeMode("system", true)).toBe("light");
    expect(resolveThemeMode("system", false)).toBe("dark");
    expect(normalizeThemeSettings({ mode: "system" }).mode).toBe("system");
  });
});
