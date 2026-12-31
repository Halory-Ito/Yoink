import { useState } from "react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import type { DownloadsStore } from "@/features/downloads/hooks/use-downloads";
import { useAccounts } from "../hooks/use-accounts";
import { CollectionsTab } from "./collections-tab";
import { PlatformAccountsTab } from "./platform-accounts-tab";

export type AccountsSection = "fetch" | "paste" | "accounts";

export function AccountsPanel({
  store,
  onNavigateQueue,
}: {
  store: DownloadsStore;
  onNavigateQueue: () => void;
}) {
  const { t } = useAppTheme();
  const accountsStore = useAccounts(store.token);
  const [section, setSection] = useState<AccountsSection>("fetch");

  if (accountsStore.accounts.isPending) {
    return (
      <div className="flex justify-center py-12">
        <LoadingSpinner className="size-6 text-text-secondary" />
      </div>
    );
  }

  const accounts = accountsStore.accounts.data ?? [];
  const boundCount = accounts.filter((a) => a.bound).length;

  return (
    <div className="grid min-w-0 gap-4">
      <Tabs value={section} onValueChange={(v) => setSection(v as AccountsSection)}>
        <TabsList>
          <TabsTrigger value="fetch">{t.collectionsModeFetch}</TabsTrigger>
          <TabsTrigger value="paste">{t.collectionsModePaste}</TabsTrigger>
          <TabsTrigger value="accounts">
            {t.accountsTabAccounts}
            {boundCount > 0 ? ` (${boundCount})` : ""}
          </TabsTrigger>
        </TabsList>
      </Tabs>

      {section === "accounts" ? (
        <PlatformAccountsTab accountsStore={accountsStore} downloadsStore={store} />
      ) : (
        <CollectionsTab
          mode={section}
          accountsStore={accountsStore}
          downloadsStore={store}
          onNavigateQueue={onNavigateQueue}
        />
      )}
    </div>
  );
}
