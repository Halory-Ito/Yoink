import type { FormEvent } from "react";
import { AlertCircle, Download, FolderOpen } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { PathPickerField } from "@/components/path-picker-field";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { DownloadsStore } from "../hooks/use-downloads";

export function SavePathDialog({
  store,
  open,
  onOpenChange,
  summaryTitle,
  quality,
  directory,
  onDirectoryChange,
  onConfirm,
  pending,
  error,
}: {
  store: DownloadsStore;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  summaryTitle: string;
  quality: string;
  directory: string;
  onDirectoryChange: (next: string) => void;
  onConfirm: (directory: string) => void;
  pending?: boolean;
  error?: Error | null;
}) {
  const { t } = useAppTheme();
  const isPending = pending ?? store.add.isPending;
  const activeError = error !== undefined ? error : store.add.error;

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const target = directory.trim();
    if (target) onConfirm(target);
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.savePathDialogTitle}</DialogTitle>
          <DialogDescription>{t.savePathDialogDesc}</DialogDescription>
        </DialogHeader>

        <form autoComplete="off" onSubmit={handleSubmit} className="grid gap-4">
          <div className="flex flex-wrap items-center gap-2 rounded-[var(--radius-surface)] bg-bg-interactive px-3.5 py-2.5 text-[0.8125rem]">
            <span className="min-w-0 flex-1 truncate font-semibold text-text-base">
              {summaryTitle}
            </span>
            <Badge variant="secondary">{quality}</Badge>
          </div>

          <PathPickerField
            id="download-save-dir"
            label={t.savePathInputLabel}
            required
            value={directory}
            onChange={onDirectoryChange}
            showBrowse={store.isDesktop}
            browseLabel={t.browseFolder}
            browsePending={store.pickDirectory.isPending}
            browseIcon={<FolderOpen />}
            onBrowse={() =>
              store.pickDirectory.mutate(directory, {
                onSuccess: (res) => {
                  if (res.path) onDirectoryChange(res.path);
                },
              })
            }
          />

          {activeError && (
            <Alert variant="destructive">
              <AlertCircle />
              <AlertDescription>{activeError.message}</AlertDescription>
            </Alert>
          )}

          <DialogFooter>
            <Button variant="secondary" onClick={() => onOpenChange(false)}>
              {t.dialogCancel}
            </Button>
            <Button type="submit" disabled={!directory.trim() || isPending}>
              {isPending ? <LoadingSpinner /> : <Download />}
              <span>{t.startDownload}</span>
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
