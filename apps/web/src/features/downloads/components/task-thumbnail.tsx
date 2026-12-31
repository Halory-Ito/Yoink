import { useEffect, useState } from "react";
import { Check, Clock3 } from "lucide-react";
import { PlatformIcon } from "@/components/platform-icon";
import { createYoinkClient, type Task } from "@/lib/yoink-client";
import { filename } from "../utils/format";

const HOST_TO_PLATFORM: [string, string][] = [
  ["youtube.com", "youtube"],
  ["youtu.be", "youtube"],
  ["bilibili.com", "bilibili"],
  ["b23.tv", "bilibili"],
  ["tiktok.com", "tiktok"],
  ["vimeo.com", "vimeo"],
  ["pixiv.net", "pixiv"],
  ["x.com", "x"],
  ["twitter.com", "x"],
  ["instagram.com", "instagram"],
  ["pinterest.com", "pinterest"],
  ["reddit.com", "reddit"],
  ["redd.it", "reddit"],
  ["soundcloud.com", "soundcloud"],
  ["bandcamp.com", "bandcamp"],
  ["twitch.tv", "twitch"],
  ["nicovideo.jp", "niconico"],
  ["bsky.app", "bluesky"],
  ["tumblr.com", "tumblr"],
  ["artstation.com", "artstation"],
  ["deviantart.com", "deviantart"],
  ["flickr.com", "flickr"],
  ["danbooru.donmai.us", "danbooru"],
  ["yande.re", "yandere"],
  ["gelbooru.com", "gelbooru"],
  ["kuaishou.com", "kuaishou"],
  ["gifshow.com", "kuaishou"],
  ["xiaohongshu.com", "xiaohongshu"],
  ["xhslink.com", "xiaohongshu"],
  ["weibo.com", "weibo"],
  ["weibo.cn", "weibo"],
  ["douyin.com", "douyin"],
  ["iesdouyin.com", "douyin"],
  ["threads.com", "threads"],
  ["threads.net", "threads"],
  ["github.com", "github"],
  ["spotify.com", "spotify"],
  ["weixin.qq.com", "web-media"],
  ["zhihu.com", "web-media"],
];

function hostToPlatformId(host: string): string | null {
  const lower = host.toLowerCase();
  for (const [suffix, id] of HOST_TO_PLATFORM) {
    if (lower === suffix || lower.endsWith(`.${suffix}`)) return id;
  }
  return null;
}

export function TaskThumbnail({ task, token }: { task: Task; token: string }) {
  const canHaveThumb = task.state === "completed";
  const cacheKey = `${task.id}:${task.updated_utc}`;
  const [loaded, setLoaded] = useState<{ key: string; url: string } | null>(null);

  useEffect(() => {
    if (!token || !canHaveThumb) return;
    const abort = new AbortController();
    let created: string | null = null;
    void createYoinkClient(token)
      .taskThumbnail(task.id, abort.signal)
      .then((blob) => {
        if (abort.signal.aborted) return;
        created = URL.createObjectURL(blob);
        setLoaded({ key: cacheKey, url: created });
      })
      .catch(() => {
        /* Gracefully fall back to platform / status icon. */
      });
    return () => {
      abort.abort();
      if (created) URL.revokeObjectURL(created);
    };
  }, [token, task.id, canHaveThumb, cacheKey]);

  const objectUrl = canHaveThumb && loaded?.key === cacheKey ? loaded.url : null;

  if (objectUrl) {
    return (
      <div className="relative size-11 shrink-0 overflow-hidden rounded-[var(--radius-media)] bg-bg-card-elevated shadow-[var(--shadow-medium)]">
        <img
          src={objectUrl}
          alt={filename(task)}
          loading="lazy"
          className="size-full object-cover"
        />
      </div>
    );
  }

  const platformId = hostToPlatformId(task.host);
  return (
    <span className="relative inline-flex size-11 shrink-0 items-center justify-center rounded-[var(--radius-media)] bg-bg-card-elevated text-text-secondary">
      {platformId ? (
        <PlatformIcon id={platformId} />
      ) : task.state === "completed" ? (
        <Check className="size-4 text-positive" />
      ) : (
        <Clock3 className="size-4" />
      )}
      {platformId && task.state === "completed" && (
        <span className="absolute -right-1 -bottom-1 inline-flex size-4 items-center justify-center rounded-full bg-bg-surface text-positive shadow-[var(--shadow-medium)]">
          <Check className="size-2.5" />
        </span>
      )}
    </span>
  );
}
