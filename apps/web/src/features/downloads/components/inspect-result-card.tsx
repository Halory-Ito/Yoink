import { Download, FileText, Film, Images, Plug, Sparkles } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import type { ParsedInspect } from "../utils/inspect";
import { FormatStreamList } from "./format-stream-list";

export interface MediaDownloadOptions {
  audioOnly: boolean;
  subtitles: boolean;
  thumbnail: boolean;
}

interface InspectResultCardProps {
  parsed: ParsedInspect;
  quality: string;
  options: MediaDownloadOptions;
  onQualityChange: (quality: string) => void;
  onOptionsChange: (patch: Partial<MediaDownloadOptions>) => void;
  onDownload: () => void;
  downloading: boolean;
}

const KIND_ICONS = {
  http: FileText,
  video: Film,
  gallery: Images,
  plugin: Plug,
} as const;

export function InspectResultCard({
  parsed,
  quality,
  options,
  onQualityChange,
  onOptionsChange,
  onDownload,
  downloading,
}: InspectResultCardProps) {
  const { t } = useAppTheme();
  const KindIcon = KIND_ICONS[parsed.kind];
  const activeOption =
    parsed.qualityOptions.find((opt) => opt.value === quality) ?? parsed.qualityOptions[0];

  return (
    <Card className="bg-bg-interactive/60 shadow-none">
      <CardHeader className="gap-2 p-4 pb-3">
        <div className="flex flex-wrap items-start gap-2.5">
          <span className="inline-flex size-9 shrink-0 items-center justify-center rounded-[var(--radius-media)] bg-bg-card-elevated text-brand">
            <KindIcon className="size-4" />
          </span>
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <Badge variant="announcement">
                <Sparkles className="size-3" />
                {t.inspectResultTitle}
              </Badge>
              <Badge variant="secondary">{parsed.plugin}</Badge>
            </div>
            <CardTitle className="mt-1.5 break-words text-[1rem]">{parsed.title}</CardTitle>
            {parsed.subtitle && (
              <p className="mt-0.5 break-words text-[0.75rem] text-text-secondary">
                {parsed.subtitle}
              </p>
            )}
          </div>
        </div>
        {parsed.description && (
          <p className="break-words text-[0.8125rem] leading-relaxed text-text-secondary">
            {parsed.description}
          </p>
        )}
      </CardHeader>

      <CardContent className="grid min-w-0 gap-3.5 p-4 pt-0">
        {parsed.metadata.length > 0 && (
          <dl className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {parsed.metadata.map((entry) => (
              <div
                key={`${entry.label}-${entry.value}`}
                className="min-w-0 rounded-[var(--radius-surface)] bg-bg-surface px-3 py-2"
              >
                <dt className="text-[0.75rem] text-text-muted">{entry.label}</dt>
                <dd className="mt-0.5 break-all text-[0.8125rem] font-semibold text-text-base">
                  {entry.value}
                </dd>
              </div>
            ))}
          </dl>
        )}

        <Separator />

        <div className="grid min-w-0 gap-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-[0.8125rem] font-bold text-text-bright">
              {t.qualitySelectLabel}
            </span>
            {activeOption?.detail && (
              <span className="text-[0.75rem] text-text-secondary">{activeOption.detail}</span>
            )}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2.5">
            <Tabs value={activeOption?.value ?? quality} onValueChange={onQualityChange}>
              <TabsList
                aria-label={t.qualitySelectLabel}
                className="h-auto flex-wrap bg-bg-surface p-1"
              >
                {parsed.qualityOptions.map((option) => (
                  <TabsTrigger key={option.value} value={option.value}>
                    {option.label}
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>

            <Button size="sm" disabled={downloading} onClick={onDownload}>
              {downloading ? <LoadingSpinner /> : <Download />}
              <span>{t.downloadSelected}</span>
            </Button>
          </div>

          {parsed.kind === "video" && (
            <div className="flex flex-wrap items-center gap-4 pt-1">
              <div className="flex items-center gap-2">
                <Switch
                  id="opt-audio-only"
                  checked={options.audioOnly}
                  onCheckedChange={(checked) => onOptionsChange({ audioOnly: checked })}
                />
                <Label htmlFor="opt-audio-only" className="text-[0.75rem] text-text-base">
                  {t.optAudioOnly}
                </Label>
              </div>
              <div className="flex items-center gap-2">
                <Switch
                  id="opt-subtitles"
                  checked={options.subtitles}
                  onCheckedChange={(checked) => onOptionsChange({ subtitles: checked })}
                />
                <Label htmlFor="opt-subtitles" className="text-[0.75rem] text-text-base">
                  {t.optSubtitles}
                </Label>
              </div>
              <div className="flex items-center gap-2">
                <Switch
                  id="opt-thumbnail"
                  checked={options.thumbnail}
                  onCheckedChange={(checked) => onOptionsChange({ thumbnail: checked })}
                />
                <Label htmlFor="opt-thumbnail" className="text-[0.75rem] text-text-base">
                  {t.optThumbnail}
                </Label>
              </div>
            </div>
          )}
        </div>

        {parsed.formats.length > 0 && (
          <>
            <Separator />
            <FormatStreamList formats={parsed.formats} selectedFormatId={parsed.selectedFormatId} />
          </>
        )}

        {parsed.items.length > 0 && (
          <>
            <Separator />
            <div className="grid min-w-0 gap-2">
              <span className="text-[0.8125rem] font-bold text-text-bright">
                {t.mediaFilesList} ({parsed.items.length})
              </span>
              <ScrollArea className="max-h-48 rounded-[var(--radius-surface)] bg-bg-surface">
                <div className="grid gap-1 p-2.5">
                  {parsed.items.map((item, idx) => (
                    <div
                      key={`${idx}-${item}`}
                      className="flex items-center gap-2 text-[0.75rem] text-text-secondary"
                    >
                      <span className="w-6 shrink-0 text-text-muted">#{idx + 1}</span>
                      <span className="min-w-0 flex-1 break-all text-text-base">{item}</span>
                    </div>
                  ))}
                </div>
              </ScrollArea>
            </div>
          </>
        )}

        {parsed.extraEntries.length > 0 && (
          <>
            <Separator />
            <div className="grid min-w-0 gap-2">
              <span className="text-[0.8125rem] font-bold text-text-bright">{t.extraMetadata}</span>
              <dl className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                {parsed.extraEntries.map((entry) => (
                  <div
                    key={entry.label}
                    className="min-w-0 rounded-[var(--radius-surface)] bg-bg-surface px-3 py-2"
                  >
                    <dt className="text-[0.75rem] text-text-muted">{entry.label}</dt>
                    <dd className="mt-0.5 break-all text-[0.8125rem] text-text-base">
                      {entry.value}
                    </dd>
                  </div>
                ))}
              </dl>
            </div>
          </>
        )}
      </CardContent>
    </Card>
  );
}
