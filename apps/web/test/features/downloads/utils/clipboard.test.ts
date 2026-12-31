import { describe, expect, it } from "vite-plus/test";
import { extractClipboardUrl } from "@/features/downloads/utils/clipboard";

describe("extractClipboardUrl", () => {
  it("accepts clean HTTP and HTTPS links", () => {
    expect(extractClipboardUrl("  https://example.com/video?v=1 \n")).toBe(
      "https://example.com/video?v=1",
    );
    expect(extractClipboardUrl("http://127.0.0.1:8080/file.zip")).toBe(
      "http://127.0.0.1:8080/file.zip",
    );
  });

  it("rejects non-HTTP schemes, credentials, and plain text", () => {
    expect(extractClipboardUrl("")).toBeNull();
    expect(extractClipboardUrl("not a link")).toBeNull();
    expect(extractClipboardUrl("file:///etc/passwd")).toBeNull();
    expect(extractClipboardUrl("ftp://example.com/file")).toBeNull();
    expect(extractClipboardUrl("https://user:pass@example.com/private")).toBeNull();
    expect(extractClipboardUrl("https://token@example.com/private")).toBeNull();
  });
});
