import { describe, expect, it } from "vite-plus/test";
import {
  appendTemplateVar,
  parseTemplateTokens,
  renderTemplatePreview,
  serializeTemplateTokens,
} from "@/features/downloads/utils/output-template";

describe("output-template helpers", () => {
  it("parses and round-trips known placeholders and separators", () => {
    const raw = "{platform}/{author}/{date}_{title}.{ext}";
    const tokens = parseTemplateTokens(raw);
    expect(tokens).toEqual([
      { kind: "var", key: "platform" },
      { kind: "text", value: "/" },
      { kind: "var", key: "author" },
      { kind: "text", value: "/" },
      { kind: "var", key: "date" },
      { kind: "text", value: "_" },
      { kind: "var", key: "title" },
      { kind: "text", value: "." },
      { kind: "var", key: "ext" },
    ]);
    expect(serializeTemplateTokens(tokens)).toBe(raw);
  });

  it("auto-inserts smart separators when appending variables consecutively", () => {
    let tpl = "";
    tpl = appendTemplateVar(tpl, "author");
    tpl = appendTemplateVar(tpl, "title");
    tpl = appendTemplateVar(tpl, "ext");
    expect(tpl).toBe("{author}_{title}.{ext}");
  });

  it("renders a realistic live preview path", () => {
    expect(renderTemplatePreview("{platform}/{author}/{title}.{ext}")).toBe(
      "Bilibili/_Karaku/Sample_Video.mp4",
    );
    expect(renderTemplatePreview("")).toContain(".mp4");
  });
});
