import { useMemo, useState } from "react";
import { AlertCircle, Check, Download, FolderOpen, Search, Sparkles } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { SavePathDialog } from "@/features/downloads/components/save-path-dialog";
import type { DownloadsStore } from "@/features/downloads/hooks/use-downloads";
import type { BatchInspectResult, CollectionListing } from "@/lib/yoink-client";
import type { AccountsStore } from "../hooks/use-accounts";
import { CollectionItemRow } from "./collection-item-row";
import { CollectionSourceCard } from "./collection-source-card";

const BATCH_QUALITIES = ["best", "2160p", "1440p", "1080p", "720p", "480p", "original"] as const;

export function CollectionsTab({
  mode,
  accountsStore,
  downloadsStore,
  onNavigateQueue,
}: {
  mode: "fetch" | "paste";
  accountsStore: AccountsStore;
  downloadsStore: DownloadsStore;
  onNavigateQueue: () => void;
}) {
  const { theme, t } = useAppTheme();
  const [listing, setListing] = useState<CollectionListing | null>(null);
  const [sourceNotice, setSourceNotice] = useState<string | null>(null);
  const [selectedUrls, setSelectedUrls] = useState<Set<string>>(() => new Set());
  const [inspectResults, setInspectResults] = useState<Record<string, BatchInspectResult>>({});
  const [inspectingUrls, setInspectingUrls] = useState<Set<string>>(() => new Set());
  const [filter, setFilter] = useState("");
  const [quality, setQuality] = useState<string>(downloadsStore.config.data?.quality ?? "best");
  const [audioOnly, setAudioOnly] = useState(false);
  const [subtitles, setSubtitles] = useState(false);
  const [thumbnail, setThumbnail] = useState(false);
  const [saveDialogOpen, setSaveDialogOpen] = useState(false);
  const [chosenDir, setChosenDir] = useState("");
  const [importNotice, setImportNotice] = useState<string | null>(null);

  const visibleItems = useMemo(() => {
    const items = listing?.items ?? [];
    const q = filter.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (item) =>
        item.title.toLowerCase().includes(q) ||
        (item.author ?? "").toLowerCase().includes(q) ||
        item.url.toLowerCase().includes(q),
    );
  }, [listing, filter]);

  const selectedItems = useMemo(
    () => (listing?.items ?? []).filter((item) => selectedUrls.has(item.url)),
    [listing, selectedUrls],
  );
  const hasVideoSelected = selectedItems.some((item) => item.media_type === "video");

  function handleListingLoaded(next: CollectionListing, notice?: string) {
    setListing(next);
    setSourceNotice(notice ?? null);
    setSelectedUrls(new Set(next.items.map((item) => item.url)));
    setInspectResults({});
    setInspectingUrls(new Set());
    setImportNotice(null);
    setFilter("");
  }

  function toggleOne(url: string, checked: boolean) {
    setSelectedUrls((prev) => {
      const next = new Set(prev);
      if (checked) next.add(url);
      else next.delete(url);
      return next;
    });
  }

  function handleBatchInspect() {
    const targets = selectedItems.slice(0, 50);
    if (targets.length === 0) return;
    setInspectingUrls(new Set(targets.map((i) => i.url)));
    accountsStore.inspectBatch.mutate(
      targets.map((item) => ({ url: item.url })),
      {
        onSuccess: (res) => {
          setInspectResults((prev) => {
            const next = { ...prev };
            for (const entry of res.results) {
              next[entry.url] = entry;
            }
            return next;
          });
        },
        onSettled: () => setInspectingUrls(new Set()),
      },
    );
  }

  function executeBatchImport(directory?: string) {
    if (selectedItems.length === 0) return;
    setImportNotice(null);
    accountsStore.importBatch.mutate(
      selectedItems.map((item) => ({
        url: item.url,
        quality: item.media_type === "video" ? quality : "best",
        ...(directory ? { directory } : {}),
        ...(item.media_type === "video" && audioOnly ? { audio_only: true } : {}),
        ...(item.media_type === "video" && subtitles ? { subtitles: true } : {}),
        ...(item.media_type === "video" && thumbnail ? { thumbnail: true } : {}),
      })),
      {
        onSuccess: (res) => {
          setSaveDialogOpen(false);
          const msg =
            res.failed.length > 0
              ? t.collectionsImportedPartial
                  .replace("{created}", String(res.created.length))
                  .replace("{failed}", String(res.failed.length))
              : t.collectionsImportedNotice.replace("{created}", String(res.created.length));
          setImportNotice(msg);
        },
      },
    );
  }

  function triggerBatchImport() {
    if (selectedItems.length === 0) return;
    if (theme.askSavePath) {
      setChosenDir(downloadsStore.config.data?.directory ?? "");
      setSaveDialogOpen(true);
      return;
    }
    executeBatchImport();
  }

  return (
    <div className="grid min-w-0 gap-4">
      <CollectionSourceCard
        mode={mode}
        accountsStore={accountsStore}
        onListingLoaded={handleListingLoaded}
      />

      {sourceNotice && (
        <Alert>
          <Check className="text-positive" />
          <AlertDescription>{sourceNotice}</AlertDescription>
        </Alert>
      )}

      {importNotice && (
        <Alert>
          <Check className="text-positive" />
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
            <span>{importNotice}</span>
            <Button variant="secondary" size="sm" onClick={onNavigateQueue}>
              {t.collectionsGoQueue}
            </Button>
          </AlertDescription>
        </Alert>
      )}

      {(accountsStore.inspectBatch.error || accountsStore.importBatch.error) && (
        <Alert variant="destructive">
          <AlertCircle />
          <AlertDescription>
            {(accountsStore.inspectBatch.error ?? accountsStore.importBatch.error)?.message}
          </AlertDescription>
        </Alert>
      )}

      {listing ? (
        <Card>
          <CardHeader className="gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2.5">
              <div className="flex min-w-0 flex-wrap items-center gap-2">
                <CardTitle className="truncate">{listing.title}</CardTitle>
                <Badge variant="secondary">
                  {t.collectionsItemsTitle} · {listing.items.length}
                </Badge>
                <Badge variant="announcement">
                  {t.collectionsSelectedCount.replace("{n}", String(selectedItems.length))}
                </Badge>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => setSelectedUrls(new Set(visibleItems.map((i) => i.url)))}
                >
                  {t.collectionsSelectAll}
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() =>
                    setSelectedUrls((prev) => {
                      const next = new Set(prev);
                      for (const item of visibleItems) {
                        if (next.has(item.url)) next.delete(item.url);
                        else next.add(item.url);
                      }
                      return next;
                    })
                  }
                >
                  {t.collectionsInvert}
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setSelectedUrls(new Set())}>
                  {t.collectionsClearSel}
                </Button>
              </div>
            </div>

            {listing.truncated && (
              <p className="text-[0.75rem] text-warning">
                {t.collectionsTruncatedHint
                  .replace("{shown}", String(listing.items.length))
                  .replace("{total}", String(listing.total))}
              </p>
            )}

            <div className="flex flex-wrap items-center gap-2.5">
              <div className="relative min-w-48 flex-1">
                <Search className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-text-muted" />
                <Input
                  aria-label={t.collectionsFilterPlaceholder}
                  placeholder={t.collectionsFilterPlaceholder}
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  className="h-9 pl-9 text-[0.8125rem]"
                />
              </div>

              <Select value={quality} onValueChange={setQuality}>
                <SelectTrigger aria-label={t.cfgQuality} className="h-9 w-28">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {BATCH_QUALITIES.map((q) => (
                    <SelectItem key={q} value={q}>
                      {q}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>

              <Button
                variant="secondary"
                size="sm"
                disabled={selectedItems.length === 0 || accountsStore.inspectBatch.isPending}
                onClick={handleBatchInspect}
              >
                {accountsStore.inspectBatch.isPending ? <LoadingSpinner /> : <Sparkles />}
                <span>{t.collectionsBatchInspectBtn}</span>
              </Button>

              <Button
                size="sm"
                disabled={selectedItems.length === 0 || accountsStore.importBatch.isPending}
                onClick={triggerBatchImport}
              >
                {accountsStore.importBatch.isPending ? <LoadingSpinner /> : <Download />}
                <span>
                  {t.collectionsBatchImportBtn} ({selectedItems.length})
                </span>
              </Button>
            </div>

            {hasVideoSelected && (
              <div className="flex flex-wrap items-center gap-4">
                <div className="flex items-center gap-2">
                  <Switch id="batch-opt-audio" checked={audioOnly} onCheckedChange={setAudioOnly} />
                  <Label htmlFor="batch-opt-audio" className="text-[0.75rem] text-text-base">
                    {t.optAudioOnly}
                  </Label>
                </div>
                <div className="flex items-center gap-2">
                  <Switch id="batch-opt-subs" checked={subtitles} onCheckedChange={setSubtitles} />
                  <Label htmlFor="batch-opt-subs" className="text-[0.75rem] text-text-base">
                    {t.optSubtitles}
                  </Label>
                </div>
                <div className="flex items-center gap-2">
                  <Switch id="batch-opt-thumb" checked={thumbnail} onCheckedChange={setThumbnail} />
                  <Label htmlFor="batch-opt-thumb" className="text-[0.75rem] text-text-base">
                    {t.optThumbnail}
                  </Label>
                </div>
              </div>
            )}
          </CardHeader>

          <CardContent className="grid gap-1.5">
            {visibleItems.map((item) => (
              <CollectionItemRow
                key={item.url}
                item={item}
                checked={selectedUrls.has(item.url)}
                inspecting={inspectingUrls.has(item.url)}
                inspectResult={inspectResults[item.url]}
                onToggle={(checked) => toggleOne(item.url, checked)}
              />
            ))}
          </CardContent>
        </Card>
      ) : (
        <Card>
          <CardContent className="flex flex-col items-center gap-3 py-14 text-center">
            <span className="inline-flex size-16 items-center justify-center rounded-full bg-bg-interactive text-text-secondary">
              <FolderOpen className="size-8" />
            </span>
            <h3 className="font-[family-name:var(--font-title)] text-[1.125rem] font-bold text-text-bright">
              {t.collectionsEmptyTitle}
            </h3>
            <p className="max-w-md text-[0.875rem] text-text-secondary">{t.collectionsEmptyDesc}</p>
          </CardContent>
        </Card>
      )}

      <SavePathDialog
        store={downloadsStore}
        open={saveDialogOpen}
        onOpenChange={setSaveDialogOpen}
        summaryTitle={t.collectionsSelectedCount.replace("{n}", String(selectedItems.length))}
        quality={quality}
        directory={chosenDir}
        onDirectoryChange={setChosenDir}
        onConfirm={executeBatchImport}
        pending={accountsStore.importBatch.isPending}
        error={accountsStore.importBatch.error}
      />
    </div>
  );
}
