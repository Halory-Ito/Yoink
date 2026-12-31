export function extractClipboardUrl(raw: string): string | null {
  const text = raw.trim();
  if (!text) return null;
  try {
    const parsed = new URL(text);
    if (
      (parsed.protocol === "http:" || parsed.protocol === "https:") &&
      !parsed.username &&
      !parsed.password
    ) {
      return text;
    }
  } catch {
    return null;
  }
  return null;
}
