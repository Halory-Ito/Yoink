import { describe, expect, it } from "vite-plus/test";
import {
  formatDuration,
  formatUploadDate,
  parseInspectResult,
} from "@/features/downloads/utils/inspect";

describe("inspect parser", () => {
  it("formats durations and upload dates", () => {
    expect(formatDuration(65)).toBe("1:05");
    expect(formatDuration(3661)).toBe("1:01:01");
    expect(formatDuration(null)).toBe("");
    expect(formatUploadDate("20261230")).toBe("2026-12-30");
  });

  it("parses direct HTTP download plans with full metadata", () => {
    const parsed = parseInspectResult({
      resource: {
        filename: "rfc9110.txt",
        size: 4096,
        content_type: "text/plain; charset=utf-8",
      },
      destination: "C:\\Downloads\\rfc9110.txt",
      format: "original",
    });
    expect(parsed).not.toBeNull();
    expect(parsed?.kind).toBe("http");
    expect(parsed?.title).toBe("rfc9110.txt");
    expect(parsed?.defaultQuality).toBe("original");
    expect(parsed?.metadata).toEqual(
      expect.arrayContaining([
        { label: "文件大小", value: "4.0 KB" },
        { label: "媒体类型", value: "text/plain; charset=utf-8" },
      ]),
    );
  });

  it("parses yt-dlp video summaries and builds dynamic quality options from formats", () => {
    const parsed = parseInspectResult({
      plugin: "yt-dlp",
      result: {
        title: "Demo 4K Video",
        author: "Creator",
        extractor: "Youtube",
        duration: 125,
        upload_date: "20260501",
        view_count: 12345,
        selected: "313+251",
        description: "Sample video description",
        formats: [
          {
            id: "251",
            ext: "webm",
            tbr: 160,
            bytes: 2_000_000,
            video: "none",
            audio: "opus",
          },
          {
            id: "137",
            ext: "mp4",
            width: 1920,
            height: 1080,
            fps: 60,
            bytes: 40_000_000,
            video: "avc1",
            audio: "none",
          },
          {
            id: "313",
            ext: "webm",
            width: 3840,
            height: 2160,
            fps: 30,
            bytes: 120_000_000,
            video: "vp9",
            audio: "none",
          },
        ],
      },
    });
    expect(parsed?.kind).toBe("video");
    expect(parsed?.title).toBe("Demo 4K Video");
    expect(parsed?.qualityOptions.map((q) => q.value)).toEqual(["best", "2160p", "1080p"]);
    expect(parsed?.qualityOptions[1]?.label).toBe("2160p (4K)");
    expect(parsed?.formats).toHaveLength(3);
    expect(parsed?.formats[0]?.id).toBe("313");
  });

  it("parses gallery-dl collections with item lists", () => {
    const parsed = parseInspectResult({
      plugin: "gallery-dl",
      result: {
        items: ["art_p0.png", "art_p1.png"],
        format: "original",
      },
    });
    expect(parsed?.kind).toBe("gallery");
    expect(parsed?.items).toEqual(["art_p0.png", "art_p1.png"]);
    expect(parsed?.defaultQuality).toBe("original");
  });

  it("parses external plugin video and atlas inspect payloads (e.g. Kuaishou)", () => {
    const video = parseInspectResult({
      plugin: "kuaishou",
      result: {
        title: "快手无水印测试",
        author: "创作者",
        extractor: "Kuaishou",
        duration: 15.2,
        view_count: "5万",
        like_count: 1234,
        selected: "hd1080",
        formats: [
          {
            id: "hd1080",
            ext: "mp4",
            width: 1080,
            height: 1920,
            fps: 30,
            tbr: 2400,
            video: "avc1",
            audio: "aac",
          },
        ],
      },
    });
    expect(video?.kind).toBe("video");
    expect(video?.plugin).toBe("kuaishou");
    expect(video?.qualityOptions.map((q) => q.value)).toEqual(["best", "1920p"]);
    expect(video?.metadata).toEqual(
      expect.arrayContaining([
        { label: "播放量", value: "5万" },
        { label: "点赞数", value: "1,234" },
      ]),
    );

    const atlas = parseInspectResult({
      plugin: "kuaishou",
      result: {
        title: "夏日图集",
        author: "摄影师",
        extractor: "Kuaishou Atlas",
        format: "original",
        items: ["01.png", "02.png"],
      },
    });
    expect(atlas?.kind).toBe("gallery");
    expect(atlas?.subtitle).toBe("Kuaishou Atlas · 摄影师");
    expect(atlas?.items).toEqual(["01.png", "02.png"]);
  });
});
