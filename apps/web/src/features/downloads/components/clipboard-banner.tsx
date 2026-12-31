import { Clipboard } from "lucide-react";
import { useAppTheme } from "@/components/theme-provider";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

export function ClipboardBanner({
  url,
  onFill,
  onDownload,
  onDismiss,
}: {
  url: string;
  onFill: () => void;
  onDownload: () => void;
  onDismiss: () => void;
}) {
  const { t } = useAppTheme();

  return (
    <Card className="mb-4 bg-bg-surface">
      <CardContent className="flex flex-wrap items-center gap-3 p-3.5">
        <Clipboard className="size-4 shrink-0 text-brand" />
        <div className="min-w-0 flex-1">
          <div className="text-[0.75rem] font-bold text-text-bright">{t.clipboardDetected}</div>
          <div className="truncate text-[0.75rem] text-text-secondary">{url}</div>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          <Button variant="secondary" size="sm" onClick={onFill}>
            {t.clipboardFill}
          </Button>
          <Button size="sm" onClick={onDownload}>
            {t.clipboardDownload}
          </Button>
          <Button variant="ghost" size="sm" onClick={onDismiss}>
            {t.clipboardDismiss}
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
