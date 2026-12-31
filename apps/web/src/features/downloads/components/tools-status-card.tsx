import { AlertCircle, Download, RefreshCw } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { ToolStatus } from "@/lib/yoink-client";
import type { DownloadsStore } from "../hooks/use-downloads";
import { StatusDot } from "./status-dot";

const MANAGED_TOOLS = new Set(["yt-dlp", "gallery-dl", "ffmpeg"]);

export function ToolsStatusCard({ tools, store }: { tools: ToolStatus[]; store: DownloadsStore }) {
  const { t } = useAppTheme();

  function toolSubtitle(tool: ToolStatus): string {
    if (tool.path) return tool.path;
    if (tool.note === "builtin") return t.statusToolBuiltin;
    if (tool.note === "js_runtime") return t.statusToolJsRuntime;
    if (tool.note === "optional") return t.statusToolOptional;
    return tool.note;
  }

  return (
    <Card>
      <CardHeader className="flex-row flex-wrap items-center justify-between gap-3 pb-4">
        <CardTitle>{t.statusToolsTitle}</CardTitle>
        <Button
          variant="secondary"
          size="sm"
          disabled={store.manageDeps.isPending}
          onClick={() => store.manageDeps.mutate({ names: [], upgrade: true })}
        >
          {store.manageDeps.isPending ? <LoadingSpinner /> : <RefreshCw />}
          <span>{t.depsUpdateAll}</span>
        </Button>
      </CardHeader>
      <CardContent className="grid gap-3">
        {store.manageDeps.error && (
          <Alert variant="destructive">
            <AlertCircle />
            <AlertDescription>{store.manageDeps.error.message}</AlertDescription>
          </Alert>
        )}
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {tools.map((tool) => {
            const manageable = MANAGED_TOOLS.has(tool.id);
            const isBusy =
              store.manageDeps.isPending &&
              (store.manageDeps.variables?.names.length === 0 ||
                store.manageDeps.variables?.names.includes(tool.id));
            return (
              <div
                key={tool.id}
                title={toolSubtitle(tool)}
                className="flex min-w-0 items-center justify-between gap-2.5 rounded-[var(--radius-surface)] bg-bg-interactive/85 px-3.5 py-2.5"
              >
                <div className="flex min-w-0 items-center gap-2.5">
                  <StatusDot
                    status={
                      tool.status === "ready" ? "ready" : tool.required ? "missing" : "degraded"
                    }
                  />
                  <span className="truncate text-[0.875rem] font-semibold text-text-base">
                    {tool.name}
                  </span>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  <Badge
                    variant={
                      tool.status === "ready"
                        ? "positive"
                        : tool.required
                          ? "negative"
                          : "secondary"
                    }
                  >
                    {tool.status === "ready"
                      ? t.statusReady
                      : tool.required
                        ? t.statusMissing
                        : t.statusOptional}
                  </Badge>
                  {manageable && (
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`${tool.status === "ready" ? t.depsUpdate : t.depsInstall} ${tool.name}`}
                      title={tool.status === "ready" ? t.depsUpdate : t.depsInstall}
                      disabled={store.manageDeps.isPending}
                      onClick={() =>
                        store.manageDeps.mutate({
                          names: [tool.id],
                          upgrade: tool.status === "ready",
                        })
                      }
                      className="size-7 text-text-secondary hover:bg-bg-card-elevated hover:text-text-bright"
                    >
                      {isBusy ? (
                        <LoadingSpinner className="size-3.5" />
                      ) : tool.status === "ready" ? (
                        <RefreshCw className="size-3.5" />
                      ) : (
                        <Download className="size-3.5" />
                      )}
                    </Button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </CardContent>
    </Card>
  );
}
