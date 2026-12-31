import { useState } from "react";
import { AlertCircle, FolderOpen, Search, Trash2 } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import type { Task } from "@/lib/yoink-client";
import type { DownloadsStore } from "../hooks/use-downloads";
import { TaskRow } from "./task-row";

export function TaskListSection({
  store,
  items,
  isHistory,
  search,
  onSearchChange,
}: {
  store: DownloadsStore;
  items: Task[];
  isHistory: boolean;
  search: string;
  onSearchChange: (next: string) => void;
}) {
  const { t } = useAppTheme();
  const [clearDialogOpen, setClearDialogOpen] = useState(false);

  const actionError = store.control.error ?? store.openArtifact.error ?? store.deleteRecord.error;

  return (
    <>
      <section className="mt-6 flex min-w-0 flex-col gap-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="font-[family-name:var(--font-title)] text-[1.125rem] font-bold text-text-bright">
            {isHistory ? t.downloadHistory : t.currentTasks} · {items.length}
          </h2>
          <div className="flex items-center gap-2">
            <div className="relative w-full max-w-56 sm:w-56">
              <Search className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-text-muted" />
              <Input
                aria-label={t.filterTasks}
                placeholder={t.filterTasks}
                value={search}
                onChange={(e) => onSearchChange(e.target.value)}
                className="h-9 pl-9 text-[0.8125rem]"
              />
            </div>
            {isHistory && items.length > 0 && (
              <Button variant="secondary" size="sm" onClick={() => setClearDialogOpen(true)}>
                <Trash2 />
                <span>{t.clearHistory}</span>
              </Button>
            )}
          </div>
        </div>

        {actionError && (
          <Alert variant="destructive">
            <AlertCircle />
            <AlertDescription>{actionError.message}</AlertDescription>
          </Alert>
        )}

        {items.length > 0 && (
          <div className="grid gap-1">
            {items.map((task) => (
              <TaskRow key={task.id} task={task} store={store} />
            ))}
          </div>
        )}

        {!items.length && !store.tasks.error && (
          <Card className="my-4">
            <CardContent className="flex flex-col items-center gap-3 py-14 text-center">
              {store.tasks.isPending ? (
                <LoadingSpinner className="size-7 text-text-secondary" />
              ) : (
                <>
                  <span className="inline-flex size-16 items-center justify-center rounded-full bg-bg-interactive text-text-secondary">
                    <FolderOpen className="size-8" />
                  </span>
                  <h3 className="font-[family-name:var(--font-title)] text-[1.125rem] font-bold text-text-bright">
                    {search
                      ? t.emptySearchTitle
                      : isHistory
                        ? t.emptyHistoryTitle
                        : t.emptyQueueTitle}
                  </h3>
                  <p className="text-[0.875rem] text-text-secondary">
                    {search ? t.emptySearchDesc : isHistory ? t.emptyHistoryDesc : t.emptyQueueDesc}
                  </p>
                </>
              )}
            </CardContent>
          </Card>
        )}

        {store.tasks.hasNextPage && (
          <div className="flex justify-center pt-2">
            <Button variant="secondary" onClick={() => void store.tasks.fetchNextPage()}>
              {t.loadMore}
            </Button>
          </div>
        )}
      </section>

      <Dialog open={clearDialogOpen} onOpenChange={setClearDialogOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t.clearHistoryTitle}</DialogTitle>
            <DialogDescription>{t.clearHistoryDesc}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="secondary" onClick={() => setClearDialogOpen(false)}>
              {t.dialogCancel}
            </Button>
            <Button
              variant="destructive"
              disabled={store.clearHistory.isPending}
              onClick={() =>
                store.clearHistory.mutate(undefined, {
                  onSuccess: () => setClearDialogOpen(false),
                })
              }
            >
              {store.clearHistory.isPending ? <LoadingSpinner /> : <Trash2 />}
              <span>{t.clearHistoryConfirm}</span>
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
