import { useState, type FormEvent } from "react";
import { AlertCircle, Check, FileKey2, FolderOpen, Save } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { PathPickerField } from "@/components/path-picker-field";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import type { DownloadsStore } from "../hooks/use-downloads";
import { OutputTemplateBuilder } from "./output-template-builder";

const QUALITY_OPTIONS = ["best", "original", "2160p", "1440p", "1080p", "720p", "480p"] as const;

interface ConfigDraft {
  directory: string;
  concurrency: string;
  quality: string;
  retries: string;
  proxy: string;
  video_cookies: string;
  gallery_config: string;
  rate_limit_kbps: string;
  output_template: string;
  port: string;
}

export function ServiceConfigCard({ store }: { store: DownloadsStore }) {
  const { t } = useAppTheme();
  const [draft, setDraft] = useState<ConfigDraft | null>(null);
  const [savedNotice, setSavedNotice] = useState(false);

  const serverConfig = store.config.data;
  if (!serverConfig) return null;

  const activePort = typeof window !== "undefined" ? window.location.port : "";

  const current: ConfigDraft = {
    directory: draft?.directory ?? serverConfig.directory,
    concurrency: draft?.concurrency ?? String(serverConfig.concurrency),
    quality: draft?.quality ?? serverConfig.quality,
    retries: draft?.retries ?? String(serverConfig.retries),
    proxy: draft?.proxy ?? serverConfig.proxy ?? "",
    video_cookies: draft?.video_cookies ?? serverConfig.video_cookies ?? "",
    gallery_config: draft?.gallery_config ?? serverConfig.gallery_config ?? "",
    rate_limit_kbps:
      draft?.rate_limit_kbps ??
      (serverConfig.rate_limit_kbps ? String(serverConfig.rate_limit_kbps) : ""),
    output_template: draft?.output_template ?? serverConfig.output_template ?? "",
    port: draft?.port ?? (serverConfig.port ? String(serverConfig.port) : ""),
  };

  function updateDraft(patch: Partial<ConfigDraft>) {
    setSavedNotice(false);
    setDraft({ ...current, ...patch });
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSavedNotice(false);
    const parsedLimit = current.rate_limit_kbps.trim()
      ? Number.parseInt(current.rate_limit_kbps.trim(), 10)
      : null;
    const parsedPort = current.port.trim() ? Number.parseInt(current.port.trim(), 10) : null;
    store.saveConfig.mutate(
      {
        directory: current.directory.trim(),
        concurrency: Number.parseInt(current.concurrency, 10),
        quality: current.quality,
        retries: Number.parseInt(current.retries, 10),
        proxy: current.proxy.trim() || null,
        video_cookies: current.video_cookies.trim() || null,
        gallery_config: current.gallery_config.trim() || null,
        rate_limit_kbps: parsedLimit && Number.isFinite(parsedLimit) ? parsedLimit : null,
        output_template: current.output_template.trim() || null,
        port: parsedPort && Number.isFinite(parsedPort) ? parsedPort : null,
      },
      {
        onSuccess: () => {
          setDraft(null);
          setSavedNotice(true);
        },
      },
    );
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t.serviceConfigTitle}</CardTitle>
        <CardDescription>{t.serviceConfigDesc}</CardDescription>
      </CardHeader>
      <CardContent>
        <form autoComplete="off" onSubmit={handleSubmit} className="grid gap-3.5">
          <PathPickerField
            id="cfg-directory"
            label={t.cfgDirectory}
            required
            value={current.directory}
            onChange={(directory) => updateDraft({ directory })}
            showBrowse={store.isDesktop}
            browseLabel={t.browseFolder}
            browsePending={store.pickDirectory.isPending}
            browseIcon={<FolderOpen />}
            onBrowse={() =>
              store.pickDirectory.mutate(current.directory, {
                onSuccess: (res) => {
                  if (res.path) updateDraft({ directory: res.path });
                },
              })
            }
          />

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="grid gap-1.5">
              <Label htmlFor="cfg-concurrency">{t.cfgConcurrency}</Label>
              <Input
                id="cfg-concurrency"
                type="number"
                min={1}
                max={32}
                required
                value={current.concurrency}
                onChange={(e) => updateDraft({ concurrency: e.target.value })}
                className="h-9"
              />
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="cfg-retries">{t.cfgRetries}</Label>
              <Input
                id="cfg-retries"
                type="number"
                min={0}
                max={20}
                required
                value={current.retries}
                onChange={(e) => updateDraft({ retries: e.target.value })}
                className="h-9"
              />
            </div>

            <div className="grid gap-1.5">
              <Label>{t.cfgQuality}</Label>
              <Select value={current.quality} onValueChange={(quality) => updateDraft({ quality })}>
                <SelectTrigger aria-label={t.cfgQuality} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {QUALITY_OPTIONS.map((q) => (
                    <SelectItem key={q} value={q}>
                      {q}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <Label htmlFor="cfg-proxy">{t.cfgProxy}</Label>
              <Input
                id="cfg-proxy"
                value={current.proxy}
                placeholder={t.cfgProxyPlaceholder}
                onChange={(e) => updateDraft({ proxy: e.target.value })}
                className="h-10"
              />
            </div>
            <div className="grid gap-1.5">
              <div className="flex items-center justify-between gap-2">
                <Label htmlFor="cfg-port">{t.cfgPort}</Label>
                {activePort && (
                  <Badge variant="secondary">
                    {t.cfgPortCurrent.replace("{port}", activePort)}
                  </Badge>
                )}
              </div>
              <Input
                id="cfg-port"
                type="number"
                min={1}
                max={65535}
                value={current.port}
                placeholder={t.cfgPortPlaceholder}
                onChange={(e) => updateDraft({ port: e.target.value })}
                className="h-10"
              />
            </div>
          </div>

          <PathPickerField
            id="cfg-video-cookies"
            label={t.cfgVideoCookies}
            value={current.video_cookies}
            placeholder={t.cfgVideoCookiesPlaceholder}
            onChange={(video_cookies) => updateDraft({ video_cookies })}
            showBrowse={store.isDesktop}
            browseLabel={t.browseFile}
            browsePending={store.pickFile.isPending}
            browseIcon={<FileKey2 />}
            onBrowse={() =>
              store.pickFile.mutate(
                { initialPath: current.video_cookies, extensions: ["txt"] },
                {
                  onSuccess: (res) => {
                    if (res.path) updateDraft({ video_cookies: res.path });
                  },
                },
              )
            }
          />

          <PathPickerField
            id="cfg-gallery-config"
            label={t.cfgGalleryConfig}
            value={current.gallery_config}
            placeholder={t.cfgGalleryConfigPlaceholder}
            onChange={(gallery_config) => updateDraft({ gallery_config })}
            showBrowse={store.isDesktop}
            browseLabel={t.browseFile}
            browsePending={store.pickFile.isPending}
            browseIcon={<FileKey2 />}
            onBrowse={() =>
              store.pickFile.mutate(
                { initialPath: current.gallery_config, extensions: ["json", "conf"] },
                {
                  onSuccess: (res) => {
                    if (res.path) updateDraft({ gallery_config: res.path });
                  },
                },
              )
            }
          />

          <div className="grid gap-1.5">
            <Label htmlFor="cfg-rate-limit">{t.cfgRateLimit}</Label>
            <Input
              id="cfg-rate-limit"
              type="number"
              min={1}
              max={1048576}
              value={current.rate_limit_kbps}
              placeholder={t.cfgRateLimitPlaceholder}
              onChange={(e) => updateDraft({ rate_limit_kbps: e.target.value })}
              className="h-10"
            />
          </div>

          <OutputTemplateBuilder
            value={current.output_template}
            onChange={(output_template) => updateDraft({ output_template })}
          />

          {store.saveConfig.error && (
            <Alert variant="destructive">
              <AlertCircle />
              <AlertDescription>{store.saveConfig.error.message}</AlertDescription>
            </Alert>
          )}

          <div className="flex items-center justify-end gap-2.5">
            {savedNotice && (
              <Badge variant="positive">
                <Check className="size-3" />
                {t.savedBadge}
              </Badge>
            )}
            <Button type="submit" size="sm" disabled={store.saveConfig.isPending}>
              {store.saveConfig.isPending ? <LoadingSpinner /> : <Save />}
              <span>{t.saveConfig}</span>
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  );
}
