import { useState, type FormEvent } from "react";
import { AlertCircle, ChevronDown, ChevronRight, FileKey2, Save } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { PathPickerField } from "@/components/path-picker-field";
import { PlatformIcon } from "@/components/platform-icon";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import type { DownloadsStore } from "@/features/downloads/hooks/use-downloads";
import type { AccountSummary, AuthKind } from "@/lib/yoink-client";
import type { AccountsStore } from "../hooks/use-accounts";

const BROWSERS = [
  { id: "edge", label: "Microsoft Edge" },
  { id: "chrome", label: "Google Chrome" },
  { id: "firefox", label: "Mozilla Firefox" },
  { id: "brave", label: "Brave" },
  { id: "chromium", label: "Chromium" },
  { id: "vivaldi", label: "Vivaldi" },
  { id: "opera", label: "Opera" },
  { id: "safari", label: "Safari" },
] as const;

export function BindAccountDialog({
  account,
  open,
  onOpenChange,
  accountsStore,
  downloadsStore,
}: {
  account: AccountSummary | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  accountsStore: AccountsStore;
  downloadsStore: DownloadsStore;
}) {
  const { t } = useAppTheme();
  const [kind, setKind] = useState<AuthKind>(account?.auth_kind ?? "browser");
  const [browser, setBrowser] = useState(account?.browser ?? "edge");
  const [profile, setProfile] = useState(account?.profile ?? "");
  const [filePath, setFilePath] = useState(account?.file_path ?? "");
  const [secret, setSecret] = useState("");
  const [label, setLabel] = useState(account?.label ?? "");
  const [handle, setHandle] = useState(account?.handle ?? "");
  const [showMore, setShowMore] = useState(false);

  if (!account) return null;

  const modes: { value: AuthKind; label: string }[] = [
    { value: "browser", label: t.accountAuthBrowser },
    { value: "cookie_text", label: t.accountAuthCookieText },
    { value: "cookies_file", label: t.accountAuthCookiesFile },
  ];
  if (account.supports_pixiv_token) {
    modes.push({ value: "pixiv_token", label: t.accountAuthPixivToken });
  }
  if (account.supports_gallery_config) {
    modes.push({ value: "gallery_config", label: t.accountAuthGalleryConfig });
  }

  const keepsExistingSecret =
    account.bound &&
    ((kind === "cookie_text" && account.auth_kind === "cookie_text") ||
      (kind === "pixiv_token" && account.auth_kind === "pixiv_token"));

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!account) return;
    accountsStore.bindAccount.mutate(
      {
        platform: account.platform,
        input: {
          kind,
          browser: kind === "browser" ? browser : null,
          profile: kind === "browser" ? profile.trim() || null : null,
          file_path: kind === "cookies_file" || kind === "gallery_config" ? filePath.trim() : null,
          secret: kind === "cookie_text" || kind === "pixiv_token" ? secret.trim() || null : null,
          label: label.trim() || null,
          handle: handle.trim() || null,
        },
      },
      {
        onSuccess: () => onOpenChange(false),
      },
    );
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2.5">
            <PlatformIcon id={account.platform} />
            <span>{account.name}</span>
          </DialogTitle>
          <DialogDescription className="sr-only">{t.accountBindDialogDesc}</DialogDescription>
        </DialogHeader>

        <form autoComplete="off" onSubmit={handleSubmit} className="grid gap-4">
          <Tabs value={kind} onValueChange={(v) => setKind(v as AuthKind)}>
            <TabsList aria-label={t.accountAuthModeLabel} className="h-auto flex-wrap">
              {modes.map((m) => (
                <TabsTrigger key={m.value} value={m.value}>
                  {m.label}
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>

          {kind === "browser" && (
            <Select value={browser} onValueChange={setBrowser}>
              <SelectTrigger aria-label={t.accountBrowserLabel} className="h-10 w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {BROWSERS.map((b) => (
                  <SelectItem key={b.id} value={b.id}>
                    {b.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}

          {(kind === "cookies_file" || kind === "gallery_config") && (
            <PathPickerField
              id="acct-file-path"
              label={
                kind === "cookies_file" ? t.accountCookiesFileLabel : t.accountGalleryConfigLabel
              }
              required
              value={filePath}
              placeholder={
                kind === "cookies_file"
                  ? t.accountCookiesFilePlaceholder
                  : t.accountGalleryConfigPlaceholder
              }
              onChange={setFilePath}
              showBrowse={downloadsStore.isDesktop}
              browseLabel={t.browseFile}
              browsePending={downloadsStore.pickFile.isPending}
              browseIcon={<FileKey2 />}
              onBrowse={() =>
                downloadsStore.pickFile.mutate(
                  {
                    initialPath: filePath,
                    extensions: kind === "cookies_file" ? ["txt"] : ["json", "conf"],
                  },
                  {
                    onSuccess: (res) => {
                      if (res.path) setFilePath(res.path);
                    },
                  },
                )
              }
            />
          )}

          {kind === "cookie_text" && (
            <Textarea
              id="acct-cookie-text"
              aria-label={t.accountCookieTextLabel}
              rows={3}
              required={!keepsExistingSecret}
              value={secret}
              placeholder={
                keepsExistingSecret
                  ? t.accountCookieKeepPlaceholder
                  : t.accountCookieTextPlaceholder
              }
              onChange={(e) => setSecret(e.target.value)}
            />
          )}

          {kind === "pixiv_token" && (
            <Input
              id="acct-pixiv-token"
              aria-label={t.accountPixivTokenLabel}
              type="password"
              required={!keepsExistingSecret}
              value={secret}
              placeholder={
                keepsExistingSecret
                  ? t.accountPixivTokenKeepPlaceholder
                  : t.accountPixivTokenPlaceholder
              }
              onChange={(e) => setSecret(e.target.value)}
              className="h-10"
            />
          )}

          {showMore && (
            <div className="grid gap-3 rounded-[var(--radius-surface)] bg-bg-interactive/50 p-3">
              {kind === "browser" && (
                <div className="grid gap-1.5">
                  <Label htmlFor="acct-browser-profile">{t.accountProfileLabel}</Label>
                  <Input
                    id="acct-browser-profile"
                    value={profile}
                    placeholder={t.accountProfilePlaceholder}
                    onChange={(e) => setProfile(e.target.value)}
                    className="h-9"
                  />
                </div>
              )}
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="grid gap-1.5">
                  <Label htmlFor="acct-label">{t.accountLabelField}</Label>
                  <Input
                    id="acct-label"
                    value={label}
                    placeholder={t.accountLabelPlaceholder}
                    onChange={(e) => setLabel(e.target.value)}
                    className="h-9"
                  />
                </div>
                <div className="grid gap-1.5">
                  <Label htmlFor="acct-handle">{t.accountHandleField}</Label>
                  <Input
                    id="acct-handle"
                    value={handle}
                    placeholder={t.accountHandlePlaceholder}
                    onChange={(e) => setHandle(e.target.value)}
                    className="h-9"
                  />
                </div>
              </div>
            </div>
          )}

          {accountsStore.bindAccount.error && (
            <Alert variant="destructive">
              <AlertCircle />
              <AlertDescription>{accountsStore.bindAccount.error.message}</AlertDescription>
            </Alert>
          )}

          <div className="flex items-center justify-between gap-2 pt-1">
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setShowMore((prev) => !prev)}
              className="px-2 text-text-secondary"
            >
              {showMore ? <ChevronDown /> : <ChevronRight />}
              <span>{t.accountMoreOptions}</span>
            </Button>
            <div className="flex items-center gap-2">
              <Button variant="secondary" size="sm" onClick={() => onOpenChange(false)}>
                {t.dialogCancel}
              </Button>
              <Button type="submit" size="sm" disabled={accountsStore.bindAccount.isPending}>
                {accountsStore.bindAccount.isPending ? <LoadingSpinner /> : <Save />}
                <span>{t.accountSaveBtn}</span>
              </Button>
            </div>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
