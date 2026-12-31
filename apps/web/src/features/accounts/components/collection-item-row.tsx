import { CheckCircle2, FileText, Film, Images, XCircle } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Checkbox } from "@/components/ui/checkbox";
import { parseInspectResult } from "@/features/downloads/utils/inspect";
import type { BatchInspectResult, CollectionItem } from "@/lib/yoink-client";

function formatDuration(seconds?: number): string | null {
  if (!seconds || !Number.isFinite(seconds) || seconds <= 0) return null;
  const total = Math.round(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h > 0
    ? `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`
    : `${m}:${String(s).padStart(2, "0")}`;
}

export function CollectionItemRow({
  item,
  checked,
  inspecting,
  inspectResult,
  onToggle,
}: {
  item: CollectionItem;
  checked: boolean;
  inspecting: boolean;
  inspectResult?: BatchInspectResult;
  onToggle: (checked: boolean) => void;
}) {
  const { t } = useAppTheme();
  const Icon =
    item.media_type === "video" ? Film : item.media_type === "gallery" ? Images : FileText;
  const duration = formatDuration(item.duration);
  const parsed =
    inspectResult?.ok && inspectResult.data ? parseInspectResult(inspectResult.data) : null;
  const displayTitle = parsed?.title || item.title;

  return (
    <div className="flex min-w-0 items-start gap-3 rounded-[var(--radius-surface)] bg-bg-interactive/65 px-3.5 py-3 transition-colors hover:bg-bg-interactive">
      <div className="pt-1">
        <Checkbox
          checked={checked}
          aria-label={displayTitle}
          onCheckedChange={(val) => onToggle(val === true)}
        />
      </div>

      <span className="hidden size-9 shrink-0 items-center justify-center rounded-[var(--radius-media)] bg-bg-surface text-text-secondary sm:inline-flex">
        <Icon className="size-4" />
      </span>

      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="min-w-0 break-words text-[0.875rem] font-bold text-text-base">
            {displayTitle}
          </span>
          {duration && <Badge variant="secondary">{duration}</Badge>}
          {item.item_count && item.item_count > 1 && (
            <Badge variant="secondary">
              {t.collectionsMediaCount.replace("{n}", String(item.item_count))}
            </Badge>
          )}
        </div>

        <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[0.75rem] text-text-secondary">
          {item.author && <span className="truncate">{item.author}</span>}
          <span className="truncate text-text-muted">{item.url}</span>
        </div>

        {parsed && (
          <div className="mt-2 flex flex-wrap items-center gap-1.5">
            <Badge variant="positive">
              <CheckCircle2 className="size-3" />
              {t.collectionsInspectedBadge}
            </Badge>
            <Badge variant="secondary">{parsed.plugin}</Badge>
            {parsed.qualityOptions.slice(0, 4).map((opt) => (
              <Badge key={opt.value} variant="outline">
                {opt.label}
              </Badge>
            ))}
            {parsed.metadata.slice(0, 2).map((m) => (
              <span key={m.label} className="text-[0.75rem] text-text-secondary">
                {m.label}: {m.value}
              </span>
            ))}
          </div>
        )}

        {inspectResult && !inspectResult.ok && (
          <div className="mt-2 flex flex-wrap items-center gap-1.5">
            <Badge variant="negative">
              <XCircle className="size-3" />
              {t.collectionsInspectFailedBadge}
            </Badge>
            <span className="break-words text-[0.75rem] text-negative">{inspectResult.error}</span>
          </div>
        )}
      </div>

      {inspecting && (
        <Badge variant="announcement" className="shrink-0">
          <LoadingSpinner className="size-3" />
          <span>{t.collectionsInspectingBadge}</span>
        </Badge>
      )}
    </div>
  );
}
