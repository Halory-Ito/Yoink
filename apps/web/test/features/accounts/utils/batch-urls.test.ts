import { describe, expect, it } from "vite-plus/test";
import { parseBatchUrls } from "@/features/accounts/utils/batch-urls";

describe("parseBatchUrls", () => {
  it("parses valid links, skips comments/invalid/credentials, and deduplicates", () => {
    const input = `
      # My batch
      https://www.youtube.com/watch?v=abc
      https://www.youtube.com/watch?v=abc
      https://www.pixiv.net/artworks/12345
      https://example.org/files/archive.zip
      file:///etc/passwd
      https://user:pass@example.org/secret
      not a url
    `;
    const result = parseBatchUrls(input);
    expect(result.skipped).toBe(3);
    expect(result.items).toHaveLength(3);
    expect(result.items[0].media_type).toBe("video");
    expect(result.items[1].media_type).toBe("gallery");
    expect(result.items[2].media_type).toBe("file");
    expect(result.items[2].title).toBe("archive.zip");
  });
});
