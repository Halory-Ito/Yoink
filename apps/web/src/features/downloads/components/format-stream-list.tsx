import { useState } from "react";
import { ChevronDown, ChevronUp } from "lucide-react";
import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { formatBytes } from "../utils/format";
import type { MediaFormat } from "../utils/inspect";

function StreamTypeBadge({ format }: { format: MediaFormat }) {
  const { t } = useAppTheme();
  if (format.video && format.audio) {
    return <Badge variant="positive">{t.videoAndAudio}</Badge>;
  }
  if (format.video) {
    return <Badge variant="announcement">{t.videoOnly}</Badge>;
  }
  return <Badge variant="warning">{t.audioOnly}</Badge>;
}

export function FormatStreamList({
  formats,
  selectedFormatId,
}: {
  formats: MediaFormat[];
  selectedFormatId?: string;
}) {
  const { t } = useAppTheme();
  const [showAllStreams, setShowAllStreams] = useState(false);

  const visibleFormats = showAllStreams ? formats : formats.slice(0, 6);
  const selectedIds = new Set((selectedFormatId ?? "").split("+").filter(Boolean));

  return (
    <div className="grid min-w-0 gap-2">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[0.8125rem] font-bold text-text-bright">
          {t.availableStreams} ({formats.length})
        </span>
        {formats.length > 6 && (
          <Button variant="ghost" size="sm" onClick={() => setShowAllStreams((prev) => !prev)}>
            {showAllStreams ? <ChevronUp /> : <ChevronDown />}
            <span>{showAllStreams ? t.collapseStreams : t.showAllStreams}</span>
          </Button>
        )}
      </div>

      <ScrollArea className="max-h-60">
        <div className="grid gap-1.5 pr-2.5">
          {visibleFormats.map((fmt) => {
            const isRecommended = selectedIds.has(fmt.id);
            const resolution =
              fmt.width && fmt.height
                ? `${fmt.width}×${fmt.height}`
                : fmt.height
                  ? `${fmt.height}p`
                  : "";
            const codecs = [fmt.video, fmt.audio].filter(Boolean).join(" / ");
            return (
              <div
                key={fmt.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-surface)] bg-bg-surface px-3 py-2 text-[0.75rem]"
              >
                <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                  <Badge variant="outline">#{fmt.id}</Badge>
                  <StreamTypeBadge format={fmt} />
                  {isRecommended && <Badge variant="default">{t.recommended}</Badge>}
                  {resolution && <span className="font-bold text-text-base">{resolution}</span>}
                  {fmt.fps ? (
                    <span className="text-text-secondary">{Math.round(fmt.fps)}fps</span>
                  ) : null}
                  {fmt.ext && <span className="uppercase text-text-secondary">{fmt.ext}</span>}
                  {fmt.note && <span className="text-text-muted">{fmt.note}</span>}
                </div>
                <div className="flex flex-wrap items-center gap-2 text-text-secondary">
                  {codecs && <span className="max-w-44 truncate">{codecs}</span>}
                  {fmt.tbr ? <span>{Math.round(fmt.tbr)} kbps</span> : null}
                  {fmt.bytes ? (
                    <span className="font-semibold text-text-base">{formatBytes(fmt.bytes)}</span>
                  ) : null}
                </div>
              </div>
            );
          })}
        </div>
      </ScrollArea>
    </div>
  );
}
