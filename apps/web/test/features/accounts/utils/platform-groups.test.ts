import { describe, expect, it } from "vite-plus/test";
import {
  classifyPlatformGroup,
  groupAccountsByCategory,
} from "@/features/accounts/utils/platform-groups";
import type { AccountSummary } from "@/lib/yoink-client";

function makeAccount(platform: string, plugin: string, bound = false): AccountSummary {
  return {
    platform,
    name: platform,
    plugin,
    bound,
    supports_pixiv_token: false,
    supports_gallery_config: false,
    has_avatar: false,
    presets: [],
  };
}

describe("platform groups", () => {
  it("classifies built-in video, built-in gallery, and external plugins", () => {
    expect(classifyPlatformGroup(makeAccount("youtube", "yt-dlp"))).toBe("video");
    expect(classifyPlatformGroup(makeAccount("reddit", "yt-dlp"))).toBe("video");
    expect(classifyPlatformGroup(makeAccount("danbooru", "gallery-dl"))).toBe("gallery");
    expect(classifyPlatformGroup(makeAccount("kuaishou", "kuaishou"))).toBe("plugins");
  });

  it("prepends bound group only when accounts are bound and keeps groups in order", () => {
    const accounts = [
      makeAccount("youtube", "yt-dlp", false),
      makeAccount("bilibili", "yt-dlp", true),
      makeAccount("pixiv", "gallery-dl", false),
      makeAccount("kuaishou", "kuaishou", true),
    ];
    const grouped = groupAccountsByCategory(accounts);
    expect(grouped.map((g) => g.id)).toEqual(["bound", "video", "gallery", "plugins"]);
    expect(grouped[0]?.items.map((a) => a.platform)).toEqual(["bilibili", "kuaishou"]);

    const unbound = groupAccountsByCategory([makeAccount("youtube", "yt-dlp", false)]);
    expect(unbound.map((g) => g.id)).toEqual(["video"]);
  });
});
