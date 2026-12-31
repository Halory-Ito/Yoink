import { useMemo, useState } from "react";
import { AlertCircle, CheckCircle2, KeyRound, Search, ShieldCheck, Trash2 } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { StatusDot } from "@/features/downloads/components/status-dot";
import type { DownloadsStore } from "@/features/downloads/hooks/use-downloads";
import type { AccountSummary } from "@/lib/yoink-client";
import type { AccountsStore } from "../hooks/use-accounts";
import { classifyPlatformGroup, type PlatformGroupId } from "../utils/platform-groups";
import { AccountAvatar } from "./account-avatar";
import { BindAccountDialog } from "./bind-account-dialog";

function formatIdentity(account: AccountSummary): string | null {
  const parts: string[] = [];
  if (account.label) parts.push(account.label);
  if (account.handle) {
    const isNumericUid = /^\d+$/.test(account.handle);
    parts.push(isNumericUid ? `UID ${account.handle}` : `@${account.handle}`);
  }
  return parts.length > 0 ? parts.join(" · ") : null;
}

export function PlatformAccountsTab({
  accountsStore,
  downloadsStore,
}: {
  accountsStore: AccountsStore;
  downloadsStore: DownloadsStore;
}) {
  const { t } = useAppTheme();
  const [editing, setEditing] = useState<AccountSummary | null>(null);
  const [verifiedPlatform, setVerifiedPlatform] = useState<string | null>(null);
  const [groupFilter, setGroupFilter] = useState<"all" | PlatformGroupId>("all");
  const [query, setQuery] = useState("");

  const list = useMemo(() => accountsStore.accounts.data ?? [], [accountsStore.accounts.data]);
  const boundCount = useMemo(() => list.filter((a) => a.bound).length, [list]);
  const pluginCount = useMemo(
    () => list.filter((a) => classifyPlatformGroup(a) === "plugins").length,
    [list],
  );
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return list.filter((acct) => {
      if (groupFilter === "bound" && !acct.bound) return false;
      if (
        groupFilter !== "all" &&
        groupFilter !== "bound" &&
        classifyPlatformGroup(acct) !== groupFilter
      ) {
        return false;
      }
      if (!q) return true;
      return (
        acct.name.toLowerCase().includes(q) ||
        acct.platform.toLowerCase().includes(q) ||
        (acct.label?.toLowerCase().includes(q) ?? false) ||
        (acct.handle?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [list, groupFilter, query]);
  const actionError = accountsStore.verifyAccount.error ?? accountsStore.unbindAccount.error;

  return (
    <>
      <Card>
        <CardHeader>
          <CardTitle>{t.accountsTitle}</CardTitle>
          <CardDescription>{t.accountsDesc}</CardDescription>
        </CardHeader>
        <CardContent className="grid gap-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2.5">
            <Tabs
              value={groupFilter}
              onValueChange={(v) => setGroupFilter(v as "all" | PlatformGroupId)}
            >
              <TabsList className="h-auto flex-wrap">
                <TabsTrigger value="all">
                  {t.platformGroupAll} ({list.length})
                </TabsTrigger>
                {boundCount > 0 && (
                  <TabsTrigger value="bound">
                    {t.platformGroupBound} ({boundCount})
                  </TabsTrigger>
                )}
                <TabsTrigger value="video">{t.platformGroupVideo}</TabsTrigger>
                <TabsTrigger value="gallery">{t.platformGroupGallery}</TabsTrigger>
                {pluginCount > 0 && (
                  <TabsTrigger value="plugins">
                    {t.platformGroupPlugins} ({pluginCount})
                  </TabsTrigger>
                )}
              </TabsList>
            </Tabs>
            <div className="relative w-full sm:w-52">
              <Search className="pointer-events-none absolute top-1/2 left-3 size-3.5 -translate-y-1/2 text-text-secondary" />
              <Input
                aria-label={t.accountsSearchPlaceholder}
                autoComplete="off"
                value={query}
                placeholder={t.accountsSearchPlaceholder}
                onChange={(e) => setQuery(e.target.value)}
                className="h-9 pl-8 text-[0.8125rem]"
              />
            </div>
          </div>

          {actionError && (
            <Alert variant="destructive">
              <AlertCircle />
              <AlertDescription>{actionError.message}</AlertDescription>
            </Alert>
          )}

          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {filtered.map((account) => {
              const verifying =
                accountsStore.verifyAccount.isPending &&
                accountsStore.verifyAccount.variables === account.platform;
              const identity = formatIdentity(account);
              return (
                <div
                  key={account.platform}
                  data-account={account.platform}
                  data-bound={account.bound ? "true" : "false"}
                  className="flex min-w-0 flex-col justify-between gap-3 rounded-[var(--radius-surface)] bg-bg-interactive/85 p-4"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <AccountAvatar
                      token={downloadsStore.token}
                      platform={account.platform}
                      name={account.label || account.name}
                      hasAvatar={account.has_avatar}
                      version={account.updated_epoch}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="truncate text-[0.9375rem] font-bold text-text-bright">
                          {account.name}
                        </span>
                        <Badge variant={account.bound ? "positive" : "secondary"}>
                          {account.bound ? t.accountBound : t.accountUnbound}
                        </Badge>
                        {verifiedPlatform === account.platform && account.bound && (
                          <Badge variant="positive">
                            <CheckCircle2 className="size-3" />
                            {t.accountVerifiedOk}
                          </Badge>
                        )}
                      </div>
                      {identity && (
                        <p className="mt-1 truncate text-[0.75rem] text-text-secondary">
                          {identity}
                        </p>
                      )}
                    </div>
                    {account.bound && <StatusDot status="ready" />}
                  </div>

                  <div className="flex flex-wrap items-center justify-end gap-1.5">
                    <Button
                      variant="secondary"
                      size="sm"
                      aria-label={`${account.bound ? t.accountEditBtn : t.accountBindBtn} ${account.name}`}
                      onClick={() => {
                        accountsStore.bindAccount.reset();
                        setEditing(account);
                      }}
                    >
                      <KeyRound />
                      <span>{account.bound ? t.accountEditBtn : t.accountBindBtn}</span>
                    </Button>
                    {account.bound && (
                      <>
                        <Button
                          variant="secondary"
                          size="sm"
                          disabled={verifying}
                          onClick={() => {
                            setVerifiedPlatform(null);
                            accountsStore.verifyAccount.mutate(account.platform, {
                              onSuccess: () => setVerifiedPlatform(account.platform),
                            });
                          }}
                        >
                          {verifying ? <LoadingSpinner /> : <ShieldCheck />}
                          <span>{t.accountVerifyBtn}</span>
                        </Button>
                        <Button
                          variant="secondary"
                          size="icon-sm"
                          aria-label={`${t.accountUnbindBtn} ${account.name}`}
                          title={t.accountUnbindBtn}
                          disabled={accountsStore.unbindAccount.isPending}
                          onClick={() => {
                            setVerifiedPlatform(null);
                            accountsStore.unbindAccount.mutate(account.platform);
                          }}
                        >
                          <Trash2 />
                        </Button>
                      </>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </CardContent>
      </Card>

      <BindAccountDialog
        key={editing ? `${editing.platform}-${editing.updated_epoch ?? 0}` : "closed"}
        account={editing}
        open={Boolean(editing)}
        onOpenChange={(open) => {
          if (!open) setEditing(null);
        }}
        accountsStore={accountsStore}
        downloadsStore={downloadsStore}
      />
    </>
  );
}
