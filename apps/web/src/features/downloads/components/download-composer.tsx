import { useMemo, useState, type DragEvent, type FormEvent } from "react";
import { AlertCircle, Download, Link2, Sparkles } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import type { DownloadsStore } from "../hooks/use-downloads";
import { parseInspectResult } from "../utils/inspect";
import { InspectResultCard, type MediaDownloadOptions } from "./inspect-result-card";
import { SavePathDialog } from "./save-path-dialog";

const AUTO_PLUGIN = "__auto__";
const DEFAULT_MEDIA_OPTIONS: MediaDownloadOptions = {
  audioOnly: false,
  subtitles: false,
  thumbnail: false,
};

export function DownloadComposer({
  store,
  url,
  onUrlChange,
}: {
  store: DownloadsStore;
  url: string;
  onUrlChange: (next: string) => void;
}) {
  const { theme, t } = useAppTheme();
  const [plugin, setPlugin] = useState<string>(AUTO_PLUGIN);
  const [selectedQuality, setSelectedQuality] = useState<string | null>(null);
  const [mediaOptions, setMediaOptions] = useState<MediaDownloadOptions>(DEFAULT_MEDIA_OPTIONS);
  const [saveDialogOpen, setSaveDialogOpen] = useState(false);
  const [chosenDir, setChosenDir] = useState("");

  const trimmedUrl = url.trim();
  const parsed = useMemo(() => parseInspectResult(store.inspect.data), [store.inspect.data]);
  const activeQuality =
    selectedQuality && parsed?.qualityOptions.some((o) => o.value === selectedQuality)
      ? selectedQuality
      : (parsed?.defaultQuality ?? "best");

  const inspectRequest = {
    url: trimmedUrl,
    ...(plugin !== AUTO_PLUGIN ? { plugin } : {}),
  };

  const errorMessage = (store.inspect.error ?? store.add.error)?.message;

  function resetDraft() {
    setSelectedQuality(null);
    setMediaOptions(DEFAULT_MEDIA_OPTIONS);
    store.inspect.reset();
    store.add.reset();
  }

  function executeDownload(directory?: string) {
    if (!trimmedUrl || store.add.isPending) return;
    store.add.mutate(
      {
        url: trimmedUrl,
        quality: activeQuality,
        ...(plugin !== AUTO_PLUGIN ? { plugin } : {}),
        ...(directory ? { directory } : {}),
        ...(mediaOptions.audioOnly ? { audio_only: true } : {}),
        ...(mediaOptions.subtitles ? { subtitles: true } : {}),
        ...(mediaOptions.thumbnail ? { thumbnail: true } : {}),
      },
      {
        onSuccess: () => {
          onUrlChange("");
          setSelectedQuality(null);
          setMediaOptions(DEFAULT_MEDIA_OPTIONS);
          setSaveDialogOpen(false);
          store.inspect.reset();
        },
      },
    );
  }

  function triggerDownload() {
    if (!trimmedUrl || store.add.isPending) return;
    if (theme.askSavePath) {
      setChosenDir(store.config.data?.directory ?? "");
      setSaveDialogOpen(true);
      return;
    }
    executeDownload();
  }

  function handleDrop(event: DragEvent<HTMLFormElement>) {
    event.preventDefault();
    const dropped = (
      event.dataTransfer.getData("text/uri-list") || event.dataTransfer.getData("text/plain")
    )
      .trim()
      .split(/\r?\n/)
      .find((value) => /^https?:\/\//i.test(value));
    if (dropped && !store.add.isPending) {
      onUrlChange(dropped);
      resetDraft();
    }
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    triggerDownload();
  }

  return (
    <>
      <Card>
        <CardContent className="p-4 sm:p-5">
          <form
            autoComplete="off"
            onDragOver={(e) => e.preventDefault()}
            onDrop={handleDrop}
            onSubmit={handleSubmit}
            className="grid min-w-0 gap-3.5"
          >
            <div className="flex flex-col gap-2.5 sm:flex-row sm:items-center">
              <div className="relative flex min-w-0 flex-1 items-center">
                <Link2 className="pointer-events-none absolute left-4 size-4 text-text-secondary" />
                <Input
                  aria-label={t.urlLabel}
                  type="url"
                  required
                  placeholder={t.urlPlaceholder}
                  value={url}
                  disabled={store.add.isPending}
                  onChange={(e) => {
                    onUrlChange(e.target.value);
                    resetDraft();
                  }}
                  className="h-12 pl-11"
                />
              </div>
              <Button
                type="submit"
                size="lg"
                disabled={!trimmedUrl || store.add.isPending}
                className="shrink-0"
              >
                {store.add.isPending ? <LoadingSpinner /> : <Download />}
                <span>{t.addDownload}</span>
              </Button>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <Select
                value={plugin}
                onValueChange={(next) => {
                  setPlugin(next);
                  setSelectedQuality(null);
                  store.inspect.reset();
                }}
              >
                <SelectTrigger aria-label={t.pluginLabel}>
                  <SelectValue placeholder={t.autoRoute} />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={AUTO_PLUGIN}>{t.autoRoute}</SelectItem>
                  {store.plugins.data?.map((name) => (
                    <SelectItem key={name} value={name}>
                      {name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>

              <Button
                variant="secondary"
                size="sm"
                className="ml-auto"
                disabled={!trimmedUrl || store.inspect.isPending}
                onClick={() => {
                  setSelectedQuality(null);
                  store.inspect.mutate(inspectRequest);
                }}
              >
                {store.inspect.isPending ? <LoadingSpinner /> : <Sparkles />}
                <span>{t.inspectAction}</span>
              </Button>
            </div>

            {parsed && (
              <InspectResultCard
                parsed={parsed}
                quality={activeQuality}
                options={mediaOptions}
                onQualityChange={setSelectedQuality}
                onOptionsChange={(patch) => setMediaOptions((prev) => ({ ...prev, ...patch }))}
                onDownload={triggerDownload}
                downloading={store.add.isPending}
              />
            )}

            {errorMessage && (
              <Alert variant="destructive">
                <AlertCircle />
                <AlertDescription>{errorMessage}</AlertDescription>
              </Alert>
            )}
          </form>
        </CardContent>
      </Card>

      <SavePathDialog
        store={store}
        open={saveDialogOpen}
        onOpenChange={setSaveDialogOpen}
        summaryTitle={parsed?.title ?? trimmedUrl}
        quality={activeQuality}
        directory={chosenDir}
        onDirectoryChange={setChosenDir}
        onConfirm={executeDownload}
      />
    </>
  );
}
