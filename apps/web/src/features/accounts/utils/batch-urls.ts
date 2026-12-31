import type { CollectionItem } from "@/lib/yoink-client";

export interface ParsedBatchUrls {
  items: CollectionItem[];
  skipped: number;
}

export function parseBatchUrls(raw: string): ParsedBatchUrls {
  const seen = new Set<string>();
  const items: CollectionItem[] = [];
  let skipped = 0;

  for (const line of raw.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    try {
      const parsed = new URL(trimmed);
      if (
        (parsed.protocol !== "http:" && parsed.protocol !== "https:") ||
        parsed.username ||
        parsed.password
      ) {
        skipped += 1;
        continue;
      }
      if (seen.has(trimmed)) continue;
      seen.add(trimmed);
      const host = parsed.hostname.toLowerCase();
      const mediaType: CollectionItem["media_type"] =
        /youtube\.com|youtu\.be|bilibili\.com|b23\.tv|vimeo\.com|tiktok\.com/.test(host)
          ? "video"
          : /pixiv\.net|pixiv\.me|x\.com|twitter\.com|instagram\.com|pinterest\.com/.test(host)
            ? "gallery"
            : "file";
      items.push({
        id: `paste-${items.length + 1}`,
        title: decodeURIComponent(parsed.pathname.split("/").filter(Boolean).at(-1) || host),
        url: trimmed,
        author: host,
        media_type: mediaType,
      });
    } catch {
      skipped += 1;
    }
  }

  return { items, skipped };
}
