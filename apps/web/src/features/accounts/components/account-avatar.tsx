import { useEffect, useState } from "react";
import { PlatformIcon } from "@/components/platform-icon";
import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar";
import { createYoinkClient } from "@/lib/yoink-client";

export function AccountAvatar({
  token,
  platform,
  name,
  hasAvatar,
  version,
}: {
  token: string;
  platform: string;
  name: string;
  hasAvatar: boolean;
  version?: number;
}) {
  const cacheKey = `${platform}:${version ?? 0}`;
  const [loaded, setLoaded] = useState<{ key: string; url: string } | null>(null);

  useEffect(() => {
    if (!token || !hasAvatar) return;
    const abort = new AbortController();
    let created: string | null = null;
    void createYoinkClient(token)
      .accountAvatar(platform, abort.signal)
      .then((blob) => {
        if (abort.signal.aborted) return;
        created = URL.createObjectURL(blob);
        setLoaded({ key: cacheKey, url: created });
      })
      .catch(() => {
        /* Fallback cleanly to platform icon. */
      });
    return () => {
      abort.abort();
      if (created) URL.revokeObjectURL(created);
    };
  }, [token, platform, hasAvatar, cacheKey]);

  const objectUrl = hasAvatar && loaded?.key === cacheKey ? loaded.url : null;

  if (!objectUrl) {
    return (
      <span className="inline-flex size-10 shrink-0 items-center justify-center rounded-[var(--radius-media)] bg-bg-surface">
        <PlatformIcon id={platform} />
      </span>
    );
  }

  return (
    <div className="relative size-10 shrink-0">
      <Avatar className="size-10 bg-bg-surface">
        <AvatarImage src={objectUrl} alt={name} />
        <AvatarFallback>
          <PlatformIcon id={platform} />
        </AvatarFallback>
      </Avatar>
      <span className="absolute -right-1 -bottom-1 inline-flex size-5 items-center justify-center rounded-full bg-bg-surface shadow-[var(--shadow-medium)] [&_svg]:size-3">
        <PlatformIcon id={platform} />
      </span>
    </div>
  );
}
