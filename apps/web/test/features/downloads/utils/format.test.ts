import { describe, expect, it } from "vite-plus/test";
import {
  extractInspectPreview,
  filename,
  finished,
  formatBytes,
} from "@/features/downloads/utils/format";
import type { Task } from "@/lib/yoink-client";

const baseTask: Task = {
  id: 1,
  state: "completed",
  host: "example.com",
  updated_utc: "2026-01-01 00:00:00",
  result: null,
};

describe("download format helpers", () => {
  it("extracts filenames from HTTP or plugin results and falls back to host", () => {
    expect(filename({ ...baseTask, result: { path: "C:\\downloads\\video.mp4" } })).toBe(
      "video.mp4",
    );
    expect(filename({ ...baseTask, result: { result: { files: ["/tmp/gallery/01.png"] } } })).toBe(
      "01.png",
    );
    expect(filename(baseTask)).toBe("example.com");
  });

  it("classifies terminal task states", () => {
    expect(finished({ ...baseTask, state: "completed" })).toBe(true);
    expect(finished({ ...baseTask, state: "failed" })).toBe(true);
    expect(finished({ ...baseTask, state: "cancelled" })).toBe(true);
    expect(finished({ ...baseTask, state: "running" })).toBe(false);
    expect(finished({ ...baseTask, state: "queued" })).toBe(false);
    expect(finished({ ...baseTask, state: "paused" })).toBe(false);
  });

  it("formats byte sizes and inspection previews", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(undefined)).toBe("");
    expect(extractInspectPreview({ resource: { filename: "a.txt", size: 6 } })).toBe("a.txt (6 B)");
    expect(extractInspectPreview({ result: { title: "Demo Video" } })).toBe("Demo Video");
  });
});
