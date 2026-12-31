import { useMemo } from "react";
import { KeyRound, Plug, Radar } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { PlatformIcon } from "@/components/platform-icon";
import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";
import type { PlatformStatus, ProbeResult } from "@/lib/yoink-client";
import type { DownloadsStore } from "../hooks/use-downloads";
import { StatusDot } from "./status-dot";
import { ToolsStatusCard } from "./tools-status-card";

const PLUGIN_ORDER = ["yt-dlp", "gallery-dl", "http"];

export function StatusPanel({ store }: { store: DownloadsStore }) {
  const { t } = useAppTheme();

  const probeMap = useMemo(() => {
    const map = new Map<string, ProbeResult>();
    for (const item of store.probeStatus.data ?? []) {
      map.set(item.id, item);
    }
    return map;
  }, [store.probeStatus.data]);

  const groups = useMemo(() => {
    const platforms = store.status.data?.platforms ?? [];
    const byPlugin = new Map<string, PlatformStatus[]>();
    for (const platform of platforms) {
      const bucket = byPlugin.get(platform.plugin);
      if (bucket) {
        bucket.push(platform);
      } else {
        byPlugin.set(platform.plugin, [platform]);
      }
    }
    return [...byPlugin.entries()].sort(([a], [b]) => {
      const ia = PLUGIN_ORDER.indexOf(a);
      const ib = PLUGIN_ORDER.indexOf(b);
      if (ia !== -1 || ib !== -1) {
        return (ia === -1 ? 999 : ia) - (ib === -1 ? 999 : ib);
      }
      return a.localeCompare(b);
    });
  }, [store.status.data?.platforms]);

  if (store.status.isPending) {
    return (
      <div className="flex justify-center py-12">
        <LoadingSpinner className="size-6 text-text-secondary" />
      </div>
    );
  }

  const report = store.status.data;
  const platforms = report?.platforms ?? [];
  const tools = report?.tools ?? [];
  const readyCount = platforms.filter((p) => p.status === "ready").length;

  function groupSubtitle(plugin: string): string {
    if (plugin === "yt-dlp") return t.statusGroupVideo;
    if (plugin === "gallery-dl") return t.statusGroupGallery;
    if (plugin === "http") return t.statusGroupDirect;
    return t.statusGroupExternal;
  }

  function platformSubtitle(platform: PlatformStatus, probe?: ProbeResult): string {
    if (platform.status !== "ready") {
      if (platform.detail === "missing_yt_dlp") return t.statusDetailMissingYtDlp;
      if (platform.detail === "missing_gallery_dl") return t.statusDetailMissingGalleryDl;
      if (platform.detail === "missing_ffmpeg") return t.statusDetailMissingFfmpeg;
    }
    if (probe) {
      return probe.reachable && probe.latency_ms !== null
        ? `${probe.latency_ms} ms`
        : t.statusUnreachable;
    }
    return platform.domains[0] ?? platform.plugin;
  }

  function effectiveDotStatus(
    platform: PlatformStatus,
    probe?: ProbeResult,
  ): "ready" | "degraded" | "unavailable" {
    if (platform.status !== "ready") return platform.status;
    if (probe && !probe.reachable) return "degraded";
    return "ready";
  }

  return (
    <div className="grid min-w-0 gap-4">
      <Card>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-3 pb-4">
          <div className="flex flex-wrap items-center gap-2.5">
            <CardTitle>{t.statusPlatformsTitle}</CardTitle>
            <Badge variant={readyCount === platforms.length ? "positive" : "warning"}>
              {readyCount} / {platforms.length} {t.statusReadySummary}
            </Badge>
          </div>
          <Button
            variant="secondary"
            size="sm"
            disabled={store.probeStatus.isPending}
            onClick={() => store.probeStatus.mutate()}
          >
            {store.probeStatus.isPending ? <LoadingSpinner /> : <Radar />}
            <span>{t.statusProbeBtn}</span>
          </Button>
        </CardHeader>

        <CardContent className="grid gap-5">
          {groups.map(([plugin, items]) => {
            const groupReady = items.filter((item) => item.status === "ready").length;
            return (
              <div key={plugin} className="grid gap-2.5">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Plug className="size-3.5 text-text-muted" />
                    <span className="text-[0.8125rem] font-bold text-text-bright">{plugin}</span>
                    <span className="text-[0.75rem] text-text-muted">{groupSubtitle(plugin)}</span>
                  </div>
                  <Badge variant={groupReady === items.length ? "positive" : "warning"}>
                    {groupReady} / {items.length}
                  </Badge>
                </div>

                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                  {items.map((platform) => {
                    const probe = probeMap.get(platform.id);
                    const displayName = platform.id === "http" ? t.statusDirectName : platform.name;
                    const subtitle = platformSubtitle(platform, probe);
                    const dotStatus = effectiveDotStatus(platform, probe);
                    return (
                      <div
                        key={platform.id}
                        data-platform={platform.id}
                        data-status={platform.status}
                        title={
                          platform.domains.length
                            ? `${platform.plugin} · ${platform.domains.join(", ")}`
                            : platform.plugin
                        }
                        className="flex min-w-0 items-center gap-3 rounded-[var(--radius-surface)] bg-bg-interactive/85 px-3.5 py-3 transition-colors hover:bg-bg-card-elevated/80"
                      >
                        <span className="inline-flex size-9 shrink-0 items-center justify-center rounded-[var(--radius-media)] bg-bg-surface">
                          <PlatformIcon id={platform.id} />
                        </span>

                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-1.5">
                            <span className="truncate text-[0.875rem] font-bold text-text-bright">
                              {displayName}
                            </span>
                            {platform.auth_configured && (
                              <KeyRound
                                className="size-3 shrink-0 text-announcement"
                                aria-label={t.statusAuthConfigured}
                              />
                            )}
                          </div>
                          <p
                            className={cn(
                              "truncate text-[0.75rem]",
                              probe && !probe.reachable
                                ? "text-warning"
                                : platform.status === "ready"
                                  ? "text-text-secondary"
                                  : platform.status === "degraded"
                                    ? "text-warning"
                                    : "text-negative",
                            )}
                          >
                            {subtitle}
                          </p>
                        </div>

                        <StatusDot status={dotStatus} />
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </CardContent>
      </Card>

      <ToolsStatusCard tools={tools} store={store} />
    </div>
  );
}
