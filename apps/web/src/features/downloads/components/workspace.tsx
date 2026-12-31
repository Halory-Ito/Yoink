import { lazy, Suspense, useState, type MouseEvent } from "react";
import {
  Activity,
  AlertCircle,
  Bookmark,
  Download,
  History,
  LogOut,
  Plug,
  RefreshCw,
  Settings2,
} from "lucide-react";
import { AppLogo } from "@/components/app-logo";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { WindowControls } from "@/components/window-controls";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useClipboardWatcher } from "../hooks/use-clipboard-watcher";
import { useDownloads } from "../hooks/use-downloads";
import { filename, finished } from "../utils/format";
import { ClipboardBanner } from "./clipboard-banner";
import { DownloadComposer } from "./download-composer";
import { LoginScreen } from "./login-screen";
import { TaskListSection } from "./task-list-section";

const AccountsPanel = lazy(() =>
  import("@/features/accounts/components/accounts-panel").then((mod) => ({
    default: mod.AccountsPanel,
  })),
);
const PluginsPanel = lazy(() =>
  import("./plugins-panel").then((mod) => ({ default: mod.PluginsPanel })),
);
const SettingsPanel = lazy(() =>
  import("./settings-panel").then((mod) => ({ default: mod.SettingsPanel })),
);
const StatusPanel = lazy(() =>
  import("./status-panel").then((mod) => ({ default: mod.StatusPanel })),
);

const INTERACTIVE_SELECTOR =
  "button, input, select, textarea, a, [role='button'], [role='combobox'], [role='tab'], [role='switch']";

export function Workspace() {
  const { theme, t } = useAppTheme();
  const store = useDownloads();
  const [tab, setTab] = useState(0);
  const [search, setSearch] = useState("");
  const [draftUrl, setDraftUrl] = useState("");
  const { clipboardUrl, dismissClipboard } = useClipboardWatcher(
    Boolean(store.token) && theme.watchClipboard,
  );

  if (!store.token) {
    return <LoginScreen store={store} />;
  }

  const navTabs = [
    { title: t.navQueue, Icon: Download },
    { title: t.navCollections, Icon: Bookmark },
    { title: t.navHistory, Icon: History },
    { title: t.navPlugins, Icon: Plug },
    { title: t.navSettings, Icon: Settings2 },
    { title: t.navStatus, Icon: Activity },
  ] as const;

  const isQueueOrHistory = tab === 0 || tab === 2;
  const items = store.items.filter(
    (task) =>
      finished(task) === (tab === 2) && filename(task).toLowerCase().includes(search.toLowerCase()),
  );
  const showFloatingControls = store.isDesktop && !theme.nativeTitlebar;

  function handleDragRegionMouseDown(event: MouseEvent<HTMLElement>) {
    if (!showFloatingControls || event.button !== 0 || event.detail !== 1) return;
    if ((event.target as HTMLElement).closest(INTERACTIVE_SELECTOR)) return;
    store.windowControl.mutate({ action: "drag" });
  }

  function handleDragRegionDoubleClick(event: MouseEvent<HTMLElement>) {
    if (!showFloatingControls) return;
    if ((event.target as HTMLElement).closest(INTERACTIVE_SELECTOR)) return;
    store.windowControl.mutate({ action: "toggle_maximize" });
  }

  return (
    <div className="relative flex h-dvh max-h-dvh flex-col overflow-hidden bg-bg-base text-text-base md:grid md:grid-cols-[232px_1fr]">
      {showFloatingControls && (
        <WindowControls
          maximized={store.windowState.data?.maximized ?? false}
          onMinimize={() => store.windowControl.mutate({ action: "minimize" })}
          onToggleMaximize={() => store.windowControl.mutate({ action: "toggle_maximize" })}
          onClose={() => store.windowControl.mutate({ action: "close" })}
        />
      )}

      <aside className="flex shrink-0 flex-col gap-4 bg-bg-surface px-4 py-3 md:min-h-0 md:gap-7 md:py-5">
        <div
          onMouseDown={handleDragRegionMouseDown}
          onDoubleClick={handleDragRegionDoubleClick}
          className="px-2 py-1 select-none"
        >
          <AppLogo />
        </div>
        <nav className="fixed inset-x-0 bottom-0 z-20 grid grid-cols-6 gap-1 bg-bg-surface p-2 shadow-[var(--shadow-heavy)] md:static md:grid-cols-1 md:gap-1.5 md:p-0 md:shadow-none">
          {navTabs.map(({ title, Icon }, index) => {
            const active = tab === index;
            return (
              <Button
                key={title}
                variant="ghost"
                aria-pressed={active}
                data-state={active ? "active" : "inactive"}
                onClick={() => {
                  setTab(index);
                  setSearch("");
                }}
                className={cn(
                  "h-14 min-w-0 flex-col gap-1 overflow-hidden px-1 text-[0.75rem] md:h-10 md:flex-row md:justify-start md:gap-3 md:px-4 md:text-[0.875rem]",
                  active
                    ? "bg-bg-card-elevated text-brand hover:bg-bg-card-elevated hover:text-brand"
                    : "text-text-secondary data-[state=inactive]:hover:bg-bg-interactive data-[state=inactive]:hover:text-text-base",
                )}
              >
                <Icon className="size-4 shrink-0" />
                <span className="max-w-full truncate">{title}</span>
              </Button>
            );
          })}
        </nav>
        <small
          data-yoink-ready={store.config.data ? "true" : "false"}
          className="mt-auto hidden px-3 text-[0.75rem] text-text-secondary md:block"
        >
          {store.config.data ? t.statusConnected : t.statusLocal}
        </small>
      </aside>

      <main className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-bg-base">
        <header
          onMouseDown={handleDragRegionMouseDown}
          onDoubleClick={handleDragRegionDoubleClick}
          className="flex shrink-0 items-center gap-3 px-4 pt-5 pb-4 select-none sm:px-8 md:px-8 md:pt-5"
        >
          <h1 className="font-[family-name:var(--font-title)] text-[1.5rem] font-bold text-text-bright">
            {navTabs[tab].title}
          </h1>
          {(tab === 0 || tab === 5) && (
            <Button
              variant="secondary"
              size="icon-sm"
              aria-label={t.refresh}
              onClick={() => void store.refresh()}
            >
              {(tab === 5 ? store.status.isFetching : store.tasks.isFetching) ? (
                <LoadingSpinner />
              ) : (
                <RefreshCw />
              )}
            </Button>
          )}
          {!store.isDesktop && (
            <Button
              variant="secondary"
              size="icon"
              aria-label={t.disconnect}
              onClick={store.logout}
              className="ml-auto"
            >
              <LogOut />
            </Button>
          )}
        </header>

        <ScrollArea className="min-h-0 flex-1">
          <div className="flex min-w-0 flex-col px-4 pb-24 sm:px-8 md:px-8 md:pb-6">
            {(store.tasks.error || store.config.error) && (
              <Alert variant="destructive" className="mb-4">
                <AlertCircle />
                <AlertDescription>{t.serviceError}</AlertDescription>
              </Alert>
            )}

            {clipboardUrl && (
              <ClipboardBanner
                url={clipboardUrl}
                onFill={() => {
                  setTab(0);
                  setDraftUrl(clipboardUrl);
                  store.inspect.reset();
                  store.add.reset();
                  dismissClipboard();
                }}
                onDownload={() => {
                  const target = clipboardUrl;
                  dismissClipboard();
                  store.add.mutate({ url: target });
                }}
                onDismiss={dismissClipboard}
              />
            )}

            <div hidden={tab !== 0}>
              <DownloadComposer store={store} url={draftUrl} onUrlChange={setDraftUrl} />
            </div>

            {isQueueOrHistory && (
              <TaskListSection
                store={store}
                items={items}
                isHistory={tab === 2}
                search={search}
                onSearchChange={setSearch}
              />
            )}

            <Suspense
              fallback={
                <div className="flex justify-center py-12">
                  <LoadingSpinner className="size-6 text-text-secondary" />
                </div>
              }
            >
              {tab === 1 && <AccountsPanel store={store} onNavigateQueue={() => setTab(0)} />}
              {tab === 3 && <PluginsPanel store={store} />}
              {tab === 4 && <SettingsPanel store={store} />}
              {tab === 5 && <StatusPanel store={store} />}
            </Suspense>
          </div>
        </ScrollArea>
      </main>
    </div>
  );
}
