import type { AccountSummary } from "@/lib/yoink-client";

export type PlatformGroupId = "bound" | "video" | "gallery" | "plugins";

export interface PlatformGroup {
  id: PlatformGroupId;
  items: AccountSummary[];
}

export function classifyPlatformGroup(account: AccountSummary): Exclude<PlatformGroupId, "bound"> {
  if (account.plugin === "yt-dlp") return "video";
  if (account.plugin === "gallery-dl") return "gallery";
  return "plugins";
}

export function groupAccountsByCategory(accounts: AccountSummary[]): PlatformGroup[] {
  const bound = accounts.filter((a) => a.bound);
  const video = accounts.filter((a) => classifyPlatformGroup(a) === "video");
  const gallery = accounts.filter((a) => classifyPlatformGroup(a) === "gallery");
  const plugins = accounts.filter((a) => classifyPlatformGroup(a) === "plugins");

  const groups: PlatformGroup[] = [];
  if (bound.length > 0) groups.push({ id: "bound", items: bound });
  if (video.length > 0) groups.push({ id: "video", items: video });
  if (gallery.length > 0) groups.push({ id: "gallery", items: gallery });
  if (plugins.length > 0) groups.push({ id: "plugins", items: plugins });
  return groups;
}
