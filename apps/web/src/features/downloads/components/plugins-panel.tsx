import { useState } from "react";
import { AlertCircle, Info, Plus, RefreshCw, Trash2 } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { PlatformIcon } from "@/components/platform-icon";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { DownloadsStore } from "../hooks/use-downloads";
import { InstallPluginDialog } from "./install-plugin-dialog";

export function PluginsPanel({ store }: { store: DownloadsStore }) {
  const { t } = useAppTheme();
  const [dialogOpen, setDialogOpen] = useState(false);

  if (store.pluginDetails.isPending) {
    return (
      <div className="flex justify-center py-12">
        <LoadingSpinner className="size-6 text-text-secondary" />
      </div>
    );
  }

  const sourceLabels = {
    builtin: { label: t.sourceBuiltin, variant: "secondary" as const },
    registered: { label: t.sourceRegistered, variant: "positive" as const },
    env: { label: t.sourceEnv, variant: "announcement" as const },
  };
  const list = store.pluginDetails.data ?? [];
  const actionError =
    store.installPlugin.error ?? store.removePlugin.error ?? store.reloadPlugins.error;

  return (
    <div className="grid min-w-0 gap-3">
      <Card>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-2 pb-3">
          <CardTitle>
            {t.navPlugins} ({list.length})
          </CardTitle>
          <div className="flex items-center gap-2">
            <Button
              variant="secondary"
              size="sm"
              disabled={store.reloadPlugins.isPending}
              onClick={() => store.reloadPlugins.mutate()}
            >
              {store.reloadPlugins.isPending ? <LoadingSpinner /> : <RefreshCw />}
              <span>{t.pluginReloadBtn}</span>
            </Button>
            <Button
              size="sm"
              onClick={() => {
                store.installPlugin.reset();
                setDialogOpen(true);
              }}
            >
              <Plus />
              <span>{t.pluginInstallBtn}</span>
            </Button>
          </div>
        </CardHeader>

        <CardContent className="grid gap-1 p-2 pt-0">
          {actionError && !dialogOpen && (
            <div className="px-2 pb-2">
              <Alert variant="destructive">
                <AlertCircle />
                <AlertDescription>{actionError.message}</AlertDescription>
              </Alert>
            </div>
          )}

          {list.map((plugin) => {
            const source = sourceLabels[plugin.source];
            return (
              <div
                key={plugin.id}
                className="flex min-w-0 items-center gap-3 rounded-[var(--radius-surface)] px-3 py-3 transition-colors hover:bg-bg-interactive/60"
              >
                <span className="inline-flex size-9 shrink-0 items-center justify-center rounded-[var(--radius-media)] bg-bg-card-elevated text-text-secondary">
                  <PlatformIcon id={plugin.id} />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate text-[0.875rem] font-bold text-text-base">
                      {plugin.name ?? plugin.id}
                    </span>
                    {plugin.name && plugin.name !== plugin.id && (
                      <span className="text-[0.75rem] text-text-secondary">{plugin.id}</span>
                    )}
                    {plugin.priority !== 0 && (
                      <Badge variant="outline">
                        {t.priorityLabel} {plugin.priority}
                      </Badge>
                    )}
                  </div>
                  <p className="break-words text-[0.75rem] text-text-secondary">
                    {plugin.domains.length ? plugin.domains.join(" · ") : t.fallbackDomains}
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  <Badge variant={source.variant}>{source.label}</Badge>
                  {plugin.source === "registered" && (
                    <Button
                      variant="secondary"
                      size="icon-sm"
                      aria-label={`${t.pluginRemoveBtn} ${plugin.id}`}
                      title={t.pluginRemoveBtn}
                      disabled={store.removePlugin.isPending}
                      onClick={() => store.removePlugin.mutate(plugin.id)}
                    >
                      <Trash2 />
                    </Button>
                  )}
                </div>
              </div>
            );
          })}
        </CardContent>
      </Card>

      <Alert>
        <Info className="text-announcement" />
        <AlertDescription>
          {t.pluginInstallHintPrefix}{" "}
          <span className="font-semibold text-text-base">yoink plugin install &lt;dir&gt;</span>{" "}
          {t.pluginInstallHintSuffix}
        </AlertDescription>
      </Alert>

      <InstallPluginDialog store={store} open={dialogOpen} onOpenChange={setDialogOpen} />
    </div>
  );
}
