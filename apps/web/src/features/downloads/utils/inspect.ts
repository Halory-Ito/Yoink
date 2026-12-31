import { formatBytes } from "./format";

export interface MediaFormat {
  id: string;
  ext: string;
  width?: number;
  height?: number;
  fps?: number;
  tbr?: number;
  bytes?: number;
  video?: string;
  audio?: string;
  note?: string;
}

export interface QualityOption {
  value: string;
  label: string;
  detail?: string;
}

export interface MetadataEntry {
  label: string;
  value: string;
}

export interface ParsedInspect {
  kind: "http" | "video" | "gallery" | "plugin";
  plugin: string;
  title: string;
  subtitle?: string;
  description?: string;
  selectedFormatId?: string;
  metadata: MetadataEntry[];
  qualityOptions: QualityOption[];
  defaultQuality: string;
  formats: MediaFormat[];
  items: string[];
  extraEntries: MetadataEntry[];
}

export function formatDuration(seconds?: number | null): string {
  if (typeof seconds !== "number" || !Number.isFinite(seconds) || seconds < 0) return "";
  const total = Math.floor(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

export function formatUploadDate(raw?: string | null): string {
  if (!raw || !/^\d{8}$/.test(raw)) return raw ?? "";
  return `${raw.slice(0, 4)}-${raw.slice(4, 6)}-${raw.slice(6, 8)}`;
}

function asString(value: unknown): string | undefined {
  return typeof value === "string" && value.trim().length > 0 ? value.trim() : undefined;
}

function asNumber(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function formatCount(value: unknown): string | undefined {
  if (typeof value === "number" && Number.isFinite(value)) return value.toLocaleString();
  return asString(value);
}

function normalizeCodec(value: unknown): string | undefined {
  const s = asString(value);
  if (!s || s === "none") return undefined;
  return s;
}

function formatQualityLabel(height: number): string {
  if (height >= 4320) return `${height}p (8K)`;
  if (height >= 2160) return `${height}p (4K)`;
  if (height >= 1440) return `${height}p (2K)`;
  return `${height}p`;
}

function describeFormat(fmt: MediaFormat): string {
  const parts: string[] = [];
  if (fmt.width && fmt.height) {
    parts.push(`${fmt.width}×${fmt.height}`);
  } else if (fmt.height) {
    parts.push(`${fmt.height}p`);
  }
  if (fmt.fps) parts.push(`${Math.round(fmt.fps)}fps`);
  if (fmt.ext) parts.push(fmt.ext.toUpperCase());
  if (fmt.bytes) parts.push(formatBytes(fmt.bytes));
  else if (fmt.tbr) parts.push(`${Math.round(fmt.tbr)} kbps`);
  return parts.join(" · ");
}

function parseFormats(raw: unknown): MediaFormat[] {
  if (!Array.isArray(raw)) return [];
  const parsed: MediaFormat[] = [];
  for (const entry of raw) {
    if (!entry || typeof entry !== "object") continue;
    const f = entry as Record<string, unknown>;
    const id = asString(f.id);
    if (!id) continue;
    const video = normalizeCodec(f.video);
    const audio = normalizeCodec(f.audio);
    if (!video && !audio) continue;
    parsed.push({
      id,
      ext: asString(f.ext) ?? "",
      width: asNumber(f.width),
      height: asNumber(f.height),
      fps: asNumber(f.fps),
      tbr: asNumber(f.tbr),
      bytes: asNumber(f.bytes),
      video,
      audio,
      note: asString(f.note),
    });
  }
  return parsed.sort((a, b) => {
    const aHasVideo = a.video ? 1 : 0;
    const bHasVideo = b.video ? 1 : 0;
    if (aHasVideo !== bHasVideo) return bHasVideo - aHasVideo;
    const hDiff = (b.height ?? 0) - (a.height ?? 0);
    if (hDiff !== 0) return hDiff;
    const fpsDiff = (b.fps ?? 0) - (a.fps ?? 0);
    if (fpsDiff !== 0) return fpsDiff;
    return (b.tbr ?? b.bytes ?? 0) - (a.tbr ?? a.bytes ?? 0);
  });
}

function buildVideoQualities(formats: MediaFormat[]): QualityOption[] {
  const byHeight = new Map<number, MediaFormat>();
  for (const fmt of formats) {
    if (!fmt.video || !fmt.height || fmt.height <= 0) continue;
    if (!byHeight.has(fmt.height)) {
      byHeight.set(fmt.height, fmt);
    }
  }
  const heights = [...byHeight.keys()].sort((a, b) => b - a);
  const bestFormat = heights.length ? byHeight.get(heights[0]) : formats[0];
  const options: QualityOption[] = [
    {
      value: "best",
      label: "最佳质量",
      detail: bestFormat ? describeFormat(bestFormat) : "自动选择最高可用质量",
    },
  ];
  for (const h of heights) {
    const rep = byHeight.get(h);
    options.push({
      value: `${h}p`,
      label: formatQualityLabel(h),
      detail: rep ? describeFormat(rep) : undefined,
    });
  }
  return options;
}

export function parseInspectResult(data: unknown): ParsedInspect | null {
  if (!data || typeof data !== "object") return null;
  const root = data as Record<string, unknown>;

  // 1. Direct HTTP DownloadPlan
  if (root.resource && typeof root.resource === "object") {
    const resource = root.resource as Record<string, unknown>;
    const name = asString(resource.filename) ?? "未命名文件";
    const size = asNumber(resource.size);
    const contentType = asString(resource.content_type);
    const destination = asString(root.destination);
    const format = asString(root.format) ?? "original";

    const metadata: MetadataEntry[] = [
      { label: "文件大小", value: size !== undefined ? formatBytes(size) : "未知大小" },
      { label: "媒体类型", value: contentType ?? "未知" },
      { label: "传输格式", value: format === "original" ? "原始文件" : format },
    ];
    if (destination) {
      metadata.push({ label: "预计保存路径", value: destination });
    }

    return {
      kind: "http",
      plugin: "http",
      title: name,
      subtitle: contentType ?? "HTTP(S) 直链资源",
      metadata,
      qualityOptions: [
        {
          value: "original",
          label: "原始文件",
          detail: size !== undefined ? formatBytes(size) : "不转码直接保存",
        },
      ],
      defaultQuality: "original",
      formats: [],
      items: [],
      extraEntries: [],
    };
  }

  const plugin = asString(root.plugin) ?? "unknown";
  const result = root.result;

  if (result && typeof result === "object" && !Array.isArray(result)) {
    const res = result as Record<string, unknown>;
    const formats = parseFormats(res.formats);
    const items = Array.isArray(res.items)
      ? res.items.filter((v): v is string => typeof v === "string" && v.length > 0)
      : [];

    // 2. Video / multi-format media (yt-dlp or format-aware plugin)
    if (plugin === "yt-dlp" || formats.length > 0) {
      const title = asString(res.title) ?? "未命名媒体";
      const author = asString(res.author) ?? asString(res.channel);
      const extractor = asString(res.extractor);
      const duration = formatDuration(asNumber(res.duration));
      const uploadDate = formatUploadDate(asString(res.upload_date));
      const viewCount = formatCount(res.view_count);
      const likeCount = formatCount(res.like_count);
      const selectedFormatId = asString(res.selected);
      const description = asString(res.description);

      const videoCount = formats.filter((f) => Boolean(f.video)).length;
      const audioOnlyCount = formats.filter((f) => !f.video && Boolean(f.audio)).length;

      const metadata: MetadataEntry[] = [];
      if (extractor) metadata.push({ label: "来源平台", value: extractor });
      if (author) metadata.push({ label: "作者 / 频道", value: author });
      if (duration) metadata.push({ label: "时长", value: duration });
      if (uploadDate) metadata.push({ label: "发布日期", value: uploadDate });
      if (viewCount) {
        metadata.push({ label: "播放量", value: viewCount });
      }
      if (likeCount) {
        metadata.push({ label: "点赞数", value: likeCount });
      }
      if (formats.length > 0) {
        metadata.push({
          label: "可用媒体流",
          value: `${formats.length} 条（视频 ${videoCount} · 纯音频 ${audioOnlyCount}）`,
        });
      }
      if (selectedFormatId) {
        metadata.push({ label: "默认推荐流", value: selectedFormatId });
      }

      const qualityOptions = buildVideoQualities(formats);
      return {
        kind: "video",
        plugin,
        title,
        subtitle: [extractor, author].filter(Boolean).join(" · ") || undefined,
        description,
        selectedFormatId,
        metadata,
        qualityOptions,
        defaultQuality: qualityOptions[0]?.value ?? "best",
        formats,
        items,
        extraEntries: [],
      };
    }

    // 3. Gallery / item collection (gallery-dl or items plugin)
    if (plugin === "gallery-dl" || items.length > 0) {
      const title = asString(res.title) ?? `共 ${items.length} 个媒体文件`;
      const author = asString(res.author);
      const extractor = asString(res.extractor);
      const format = asString(res.format) ?? "original";
      const metadata: MetadataEntry[] = [];
      if (extractor) metadata.push({ label: "来源平台", value: extractor });
      if (author) metadata.push({ label: "作者", value: author });
      metadata.push(
        { label: "适配器", value: plugin },
        { label: "文件总数", value: `${items.length} 项` },
        { label: "图像质量", value: format === "original" ? "原图 (original)" : format },
      );
      return {
        kind: "gallery",
        plugin,
        title,
        subtitle: [extractor, author].filter(Boolean).join(" · ") || `${plugin} 媒体集合`,
        metadata,
        qualityOptions: [
          {
            value: "original",
            label: "原图质量",
            detail: `${items.length} 个文件保持原始画质`,
          },
        ],
        defaultQuality: "original",
        formats: [],
        items,
        extraEntries: [],
      };
    }

    // 4. Generic external plugin object
    const extraEntries: MetadataEntry[] = Object.entries(res)
      .filter(([, value]) => value !== null && value !== undefined)
      .map(([key, value]) => ({
        label: key,
        value:
          typeof value === "string" || typeof value === "number" || typeof value === "boolean"
            ? String(value)
            : JSON.stringify(value),
      }));

    return {
      kind: "plugin",
      plugin,
      title: asString(res.title) ?? `${plugin} 解析结果`,
      subtitle: `外部插件 · ${plugin}`,
      metadata: [{ label: "适配器", value: plugin }],
      qualityOptions: [{ value: "best", label: "默认最佳" }],
      defaultQuality: "best",
      formats: [],
      items: [],
      extraEntries,
    };
  }

  return {
    kind: "plugin",
    plugin,
    title: `${plugin} 解析完成`,
    subtitle: typeof result === "string" ? result : undefined,
    metadata: [{ label: "适配器", value: plugin }],
    qualityOptions: [{ value: "best", label: "默认最佳" }],
    defaultQuality: "best",
    formats: [],
    items: [],
    extraEntries:
      result !== undefined ? [{ label: "返回内容", value: JSON.stringify(result) }] : [],
  };
}
