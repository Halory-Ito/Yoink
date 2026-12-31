import { useState, type FormEvent } from "react";
import { AlertCircle, Bookmark, ClipboardList, FolderHeart, Link2, RefreshCw } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { PlatformCascader } from "./platform-cascader";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Textarea } from "@/components/ui/textarea";
import type { MessageKey } from "@/lib/i18n";
import type { CollectionListing } from "@/lib/yoink-client";
import type { AccountsStore } from "../hooks/use-accounts";
import { parseBatchUrls } from "../utils/batch-urls";

const LIMIT_OPTIONS = ["20", "50", "100", "200"] as const;

export function CollectionSourceCard({
  mode,
  accountsStore,
  onListingLoaded,
}: {
  mode: "fetch" | "paste";
  accountsStore: AccountsStore;
  onListingLoaded: (listing: CollectionListing, notice?: string) => void;
}) {
  const { t } = useAppTheme();
  const [selectedPlatform, setSelectedPlatform] = useState("youtube");
  const [url, setUrl] = useState("");
  const [limit, setLimit] = useState("50");
  const [pasteText, setPasteText] = useState("");

  const accounts = accountsStore.accounts.data ?? [];
  const activeAccount =
    accounts.find((a) => a.platform === selectedPlatform) ?? accounts[0] ?? null;
  const discoveredFolders = activeAccount
    ? (accountsStore.foldersByPlatform[activeAccount.platform] ?? [])
    : [];

  function runFetch(targetUrl: string, platform?: string) {
    const clean = targetUrl.trim();
    if (!clean) return;
    accountsStore.fetchCollection.mutate(
      { url: clean, platform, limit: Number.parseInt(limit, 10) },
      {
        onSuccess: (listing) => onListingLoaded(listing),
      },
    );
  }

  function handleFetchSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    runFetch(url, activeAccount?.platform);
  }

  function handlePasteLoad(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const parsed = parseBatchUrls(pasteText);
    if (parsed.items.length === 0) return;
    const notice = t.collectionsPasteSummary
      .replace("{valid}", String(parsed.items.length))
      .replace("{skipped}", String(parsed.skipped));
    onListingLoaded(
      {
        plugin: "batch",
        source_url: "batch://pasted",
        title: t.collectionsModePaste,
        total: parsed.items.length,
        truncated: false,
        items: parsed.items,
      },
      notice,
    );
  }

  return (
    <Card>
      <CardContent className="grid gap-3.5 p-4 sm:p-5">
        {mode === "fetch" ? (
          <>
            <form
              autoComplete="off"
              onSubmit={handleFetchSubmit}
              className="flex flex-col gap-2.5 sm:flex-row sm:items-center"
            >
              <div className="relative flex min-w-0 flex-1 items-center">
                <Link2 className="pointer-events-none absolute left-4 size-4 text-text-secondary" />
                <Input
                  aria-label={t.collectionsUrlLabel}
                  type="url"
                  required
                  value={url}
                  placeholder={t.collectionsUrlPlaceholder}
                  onChange={(e) => setUrl(e.target.value)}
                  className="h-12 pl-11"
                />
              </div>

              <div className="flex shrink-0 items-center gap-2">
                <Select value={limit} onValueChange={setLimit}>
                  <SelectTrigger aria-label={t.collectionsLimitLabel} className="h-12 w-24">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {LIMIT_OPTIONS.map((n) => (
                      <SelectItem key={n} value={n}>
                        {n}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>

                <Button
                  type="submit"
                  size="lg"
                  disabled={!url.trim() || accountsStore.fetchCollection.isPending}
                  className="shrink-0"
                >
                  {accountsStore.fetchCollection.isPending ? <LoadingSpinner /> : <RefreshCw />}
                  <span>{t.collectionsFetchBtn}</span>
                </Button>
              </div>
            </form>

            {activeAccount && (
              <div className="flex flex-wrap items-center gap-2">
                <PlatformCascader
                  accounts={accounts}
                  value={activeAccount.platform}
                  onChange={setSelectedPlatform}
                />

                {activeAccount.presets.map((preset) => {
                  const label =
                    preset.label ??
                    (preset.label_key ? t[preset.label_key as MessageKey] : undefined) ??
                    preset.id;
                  const disabled = !preset.url || accountsStore.fetchCollection.isPending;
                  return (
                    <Button
                      key={preset.id}
                      variant="secondary"
                      size="sm"
                      disabled={disabled}
                      title={preset.url ?? t.collectionsNeedHandle}
                      onClick={() => {
                        if (!preset.url) return;
                        setUrl(preset.url);
                        runFetch(preset.url, activeAccount.platform);
                      }}
                    >
                      <Bookmark className="size-3.5" />
                      <span>{label}</span>
                    </Button>
                  );
                })}

                {activeAccount.platform === "bilibili" && activeAccount.bound && (
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={accountsStore.verifyAccount.isPending}
                    onClick={() => accountsStore.verifyAccount.mutate("bilibili")}
                  >
                    {accountsStore.verifyAccount.isPending ? (
                      <LoadingSpinner />
                    ) : (
                      <FolderHeart className="size-3.5" />
                    )}
                    <span>{t.collectionsLoadFoldersBtn}</span>
                  </Button>
                )}
              </div>
            )}

            {discoveredFolders.length > 0 && (
              <>
                <Separator />
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="mr-1 text-[0.75rem] font-semibold text-text-secondary">
                    {t.collectionsFoldersLabel}
                  </span>
                  {discoveredFolders.map((folder) => (
                    <Button
                      key={folder.id}
                      variant="secondary"
                      size="sm"
                      disabled={accountsStore.fetchCollection.isPending}
                      onClick={() => {
                        setUrl(folder.url);
                        runFetch(folder.url, "bilibili");
                      }}
                    >
                      <span>{folder.title}</span>
                      <Badge variant="outline">{folder.count}</Badge>
                    </Button>
                  ))}
                </div>
              </>
            )}

            {(accountsStore.fetchCollection.error || accountsStore.verifyAccount.error) && (
              <Alert variant="destructive">
                <AlertCircle />
                <AlertDescription>
                  {
                    (accountsStore.fetchCollection.error ?? accountsStore.verifyAccount.error)
                      ?.message
                  }
                </AlertDescription>
              </Alert>
            )}
          </>
        ) : (
          <form autoComplete="off" onSubmit={handlePasteLoad} className="grid gap-3">
            <div className="grid gap-1.5">
              <Label htmlFor="batch-paste-urls">{t.collectionsPasteLabel}</Label>
              <Textarea
                id="batch-paste-urls"
                rows={5}
                value={pasteText}
                placeholder={t.collectionsPastePlaceholder}
                onChange={(e) => setPasteText(e.target.value)}
              />
            </div>
            <div className="flex justify-end">
              <Button type="submit" disabled={!pasteText.trim()}>
                <ClipboardList />
                <span>{t.collectionsPasteLoadBtn}</span>
              </Button>
            </div>
          </form>
        )}
      </CardContent>
    </Card>
  );
}
