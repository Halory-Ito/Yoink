import { describe, expect, it } from "vite-plus/test";
import { getMessages, resolveLanguage } from "@/lib/i18n";

describe("i18n language resolution", () => {
  it("prioritizes the current system language when set to system", () => {
    expect(resolveLanguage("system", "zh-CN")).toBe("zh-CN");
    expect(resolveLanguage("system", "zh-Hant-TW")).toBe("zh-CN");
    expect(resolveLanguage("system", "en-US")).toBe("en");
    expect(resolveLanguage("zh-CN", "en-US")).toBe("zh-CN");
    expect(resolveLanguage("en", "zh-CN")).toBe("en");
  });

  it("provides complete message dictionaries for both languages", () => {
    expect(getMessages("zh-CN").inspectResultTitle).toBe("解析结果");
    expect(getMessages("en").inspectResultTitle).toBe("Inspection details");
  });
});
