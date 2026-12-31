import type { MessageKey } from "@/lib/i18n";

export type TemplateVarKey = "platform" | "author" | "title" | "id" | "date" | "ext";

export type TemplateToken = { kind: "var"; key: TemplateVarKey } | { kind: "text"; value: string };

export const TEMPLATE_VARS: { key: TemplateVarKey; labelKey: MessageKey; sample: string }[] = [
  { key: "platform", labelKey: "tplVarPlatform", sample: "Bilibili" },
  { key: "author", labelKey: "tplVarAuthor", sample: "_Karaku" },
  { key: "title", labelKey: "tplVarTitle", sample: "Sample_Video" },
  { key: "id", labelKey: "tplVarId", sample: "BV1xx411c7mD" },
  { key: "date", labelKey: "tplVarDate", sample: "20261231" },
  { key: "ext", labelKey: "tplVarExt", sample: "mp4" },
];

export const TEMPLATE_SEPARATORS: { value: string; labelKey: MessageKey }[] = [
  { value: "/", labelKey: "tplSepSlash" },
  { value: " - ", labelKey: "tplSepDash" },
  { value: "_", labelKey: "tplSepUnderscore" },
  { value: ".", labelKey: "tplSepDot" },
];

export const TEMPLATE_PRESETS: { id: string; labelKey: MessageKey; template: string }[] = [
  { id: "default", labelKey: "tplPresetDefault", template: "" },
  { id: "platform", labelKey: "tplPresetByPlatform", template: "{platform}/{title}.{ext}" },
  {
    id: "platform-author",
    labelKey: "tplPresetPlatformAuthor",
    template: "{platform}/{author}/{title}.{ext}",
  },
  { id: "author-title", labelKey: "tplPresetAuthorTitle", template: "{author} - {title}.{ext}" },
  { id: "date-title", labelKey: "tplPresetDateTitle", template: "{date}_{title}.{ext}" },
];

const VAR_SET = new Set<string>(TEMPLATE_VARS.map((v) => v.key));

export function parseTemplateTokens(template: string): TemplateToken[] {
  if (!template) return [];
  const tokens: TemplateToken[] = [];
  const pattern = /\{([a-z]+)\}/g;
  let cursor = 0;
  for (const match of template.matchAll(pattern)) {
    const start = match.index ?? 0;
    const key = match[1];
    if (start > cursor) {
      tokens.push({ kind: "text", value: template.slice(cursor, start) });
    }
    if (VAR_SET.has(key)) {
      tokens.push({ kind: "var", key: key as TemplateVarKey });
    } else {
      tokens.push({ kind: "text", value: match[0] });
    }
    cursor = start + match[0].length;
  }
  if (cursor < template.length) {
    tokens.push({ kind: "text", value: template.slice(cursor) });
  }
  return tokens;
}

export function serializeTemplateTokens(tokens: TemplateToken[]): string {
  return tokens.map((token) => (token.kind === "var" ? `{${token.key}}` : token.value)).join("");
}

export function appendTemplateVar(current: string, key: TemplateVarKey): string {
  const tokens = parseTemplateTokens(current);
  const last = tokens.at(-1);
  if (last?.kind === "var") {
    tokens.push({ kind: "text", value: key === "ext" ? "." : "_" });
  }
  tokens.push({ kind: "var", key });
  return serializeTemplateTokens(tokens);
}

export function renderTemplatePreview(template: string): string {
  const trimmed = template.trim();
  if (!trimmed) return "Sample_Video [BV1xx411c7mD].mp4";
  let out = trimmed;
  for (const item of TEMPLATE_VARS) {
    out = out.replaceAll(`{${item.key}}`, item.sample);
  }
  return out;
}
