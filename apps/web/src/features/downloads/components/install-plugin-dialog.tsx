import { useState, type FormEvent } from "react";
import { AlertCircle, FolderOpen, Plus } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { PathPickerField } from "@/components/path-picker-field";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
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

export function InstallPluginDialog({
  store,
  open,
  onOpenChange,
}: {
  store: DownloadsStore;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useAppTheme();
  const [pluginPath, setPluginPath] = useState("");

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const target = pluginPath.trim();
    if (!target) return;
    store.installPlugin.mutate(target, {
      onSuccess: () => {
        setPluginPath("");
        onOpenChange(false);
      },
    });
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.pluginInstallTitle}</DialogTitle>
          <DialogDescription>{t.pluginInstallDesc}</DialogDescription>
        </DialogHeader>
        <form autoComplete="off" onSubmit={handleSubmit} className="grid gap-4">
          <PathPickerField
            id="plugin-dir-input"
            label={t.pluginPathLabel}
            required
            value={pluginPath}
            placeholder={t.pluginPathPlaceholder}
            onChange={setPluginPath}
            showBrowse={store.isDesktop}
            browseLabel={t.browseFolder}
            browsePending={store.pickDirectory.isPending}
            browseIcon={<FolderOpen />}
            onBrowse={() =>
              store.pickDirectory.mutate(pluginPath, {
                onSuccess: (res) => {
                  if (res.path) setPluginPath(res.path);
                },
              })
            }
          />

          {store.installPlugin.error && (
            <Alert variant="destructive">
              <AlertCircle />
              <AlertDescription>{store.installPlugin.error.message}</AlertDescription>
            </Alert>
          )}

          <DialogFooter>
            <Button variant="secondary" onClick={() => onOpenChange(false)}>
              {t.dialogCancel}
            </Button>
            <Button type="submit" disabled={!pluginPath.trim() || store.installPlugin.isPending}>
              {store.installPlugin.isPending ? <LoadingSpinner /> : <Plus />}
              <span>{t.pluginInstallConfirm}</span>
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
