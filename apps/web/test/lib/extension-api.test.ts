import { describe, expect, it, vi } from "vite-plus/test";
import {
  createExtensionClient,
  DEFAULT_SERVER_URL,
  extractTaskLabel,
  formatBytes,
  isSupportedDownloadUrl,
  normalizeServerUrl,
} from "../../../extension/api.js";

describe("extension api helpers", () => {
  it("restricts server URLs strictly to loopback HTTP", () => {
    expect(normalizeServerUrl("")).toBe(DEFAULT_SERVER_URL);
    expect(normalizeServerUrl("http://127.0.0.1:7890/api/v1")).toBe("http://127.0.0.1:7890");
    expect(normalizeServerUrl("http://localhost:8123/")).toBe("http://localhost:8123");
    expect(() => normalizeServerUrl("https://127.0.0.1:7890")).toThrow();
    expect(() => normalizeServerUrl("http://example.com:7890")).toThrow();
    expect(() => normalizeServerUrl("http://user:pass@127.0.0.1:7890")).toThrow();
    expect(() => normalizeServerUrl("not a url")).toThrow();
  });

  it("validates download URLs without embedded credentials", () => {
    expect(isSupportedDownloadUrl("https://example.com/video")).toBe(true);
    expect(isSupportedDownloadUrl("http://127.0.0.1:8080/file.txt")).toBe(true);
    expect(isSupportedDownloadUrl("chrome://extensions")).toBe(false);
    expect(isSupportedDownloadUrl("file:///etc/passwd")).toBe(false);
    expect(isSupportedDownloadUrl("https://user:pw@example.com/file")).toBe(false);
  });

  it("formats sizes and extracts task filenames", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(null)).toBe("");
    expect(
      extractTaskLabel({ id: 1, host: "example.com", result: { path: "C:\\dl\\demo.mp4" } }),
    ).toBe("demo.mp4");
    expect(extractTaskLabel({ id: 2, host: "pixiv.net", result: null })).toBe("pixiv.net");
  });

  it("sends Bearer auth and parses structured API errors", async () => {
    const fetcher = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce(Response.json({ id: 3, state: "queued" }))
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ error: "Bearer token required" }), { status: 401 }),
      );
    const client = createExtensionClient("http://127.0.0.1:7890/", "token123", fetcher);
    expect(await client.add({ url: "https://example.com/a.zip" })).toEqual({
      id: 3,
      state: "queued",
    });
    expect(fetcher).toHaveBeenCalledWith(
      "http://127.0.0.1:7890/api/v1/tasks",
      expect.objectContaining({
        method: "POST",
        headers: {
          Authorization: "Bearer token123",
          "Content-Type": "application/json",
        },
        redirect: "error",
      }),
    );
    await expect(client.config()).rejects.toThrow("Bearer token required");
  });
});
