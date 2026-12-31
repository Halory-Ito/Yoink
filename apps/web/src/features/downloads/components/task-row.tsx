import { ExternalLink, FolderOpen, Pause, Play, Trash2, X } from "lucide-react";
import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import type { Task } from "@/lib/yoink-client";
import type { DownloadsStore } from "../hooks/use-downloads";
import { filename, finished, formatBytes, TASK_STATE_META } from "../utils/format";
import { TaskThumbnail } from "./task-thumbnail";

export function TaskRow({ task, store }: { task: Task; store: DownloadsStore }) {
  const { t } = useAppTheme();
  const progress = store.progress[task.id];
  const percent = progress?.total
    ? Math.min(100, Math.floor(((progress.bytes ?? 0) * 100) / progress.total))
    : null;
  const meta = TASK_STATE_META[task.state];
  const stateLabels: Record<Task["state"], string> = {
    queued: t.stateQueued,
    running: t.stateRunning,
    completed: t.stateCompleted,
    failed: t.stateFailed,
    paused: t.statePaused,
    cancelled: t.stateCancelled,
  };
  const runAction = (action: "pause" | "resume" | "cancel") =>
    store.control.mutate({ id: task.id, action });

  const canPause = task.state === "queued" || task.state === "running";
  const canResume = task.state === "paused" || task.state === "failed";
  const canCancel = !finished(task) || task.state === "failed";
  const isCompleted = task.state === "completed";
  const isFinished = finished(task);

  const speedText =
    progress?.speedBps && progress.speedBps > 0 ? `${formatBytes(progress.speedBps)}/s` : null;
  const progressMeta = (() => {
    if (task.state !== "running") return null;
    const parts: string[] = [];
    if (percent !== null) parts.push(`${percent}%`);
    if (progress?.bytes && progress?.total) {
      parts.push(`${formatBytes(progress.bytes)} / ${formatBytes(progress.total)}`);
    } else if (progress?.bytes) {
      parts.push(formatBytes(progress.bytes));
    }
    if (speedText) parts.push(speedText);
    return parts.length > 0 ? parts.join(" · ") : t.progressPreparing;
  })();

  return (
    <div className="flex items-center gap-3 rounded-[var(--radius-surface)] px-3 py-3 transition-colors hover:bg-bg-surface">
      <TaskThumbnail task={task} token={store.token} />

      <div className="min-w-0 flex-1">
        <div className="truncate text-[0.875rem] font-bold text-text-base">{filename(task)}</div>
        <div className="truncate text-[0.75rem] text-text-secondary">
          #{task.id} · {task.host} ·{" "}
          {new Date(`${task.updated_utc.replace(" ", "T")}Z`).toLocaleString()}
        </div>
        {task.state === "running" && (
          <div className="mt-2 grid gap-1">
            <Progress value={percent} />
            <div className="text-[0.75rem] font-medium text-text-secondary tabular-nums">
              {progressMeta}
            </div>
          </div>
        )}
      </div>

      <div className="flex shrink-0 items-center gap-1.5">
        <Badge variant={meta.variant}>
          {stateLabels[task.state]}
          {task.state === "running" &&
            (percent !== null
              ? ` ${percent}%`
              : progress?.bytes
                ? ` ${formatBytes(progress.bytes)}`
                : "")}
        </Badge>

        {isCompleted && (
          <>
            <Button
              variant="secondary"
              size="icon-sm"
              aria-label={t.openFile}
              title={t.openFile}
              onClick={() => store.openArtifact.mutate({ id: task.id, reveal: false })}
            >
              <ExternalLink />
            </Button>
            <Button
              variant="secondary"
              size="icon-sm"
              aria-label={t.revealFolder}
              title={t.revealFolder}
              onClick={() => store.openArtifact.mutate({ id: task.id, reveal: true })}
            >
              <FolderOpen />
            </Button>
          </>
        )}
        {canPause && (
          <Button
            variant="secondary"
            size="icon-sm"
            aria-label={t.pause}
            onClick={() => runAction("pause")}
          >
            <Pause />
          </Button>
        )}
        {canResume && (
          <Button
            variant="secondary"
            size="icon-sm"
            aria-label={t.resume}
            onClick={() => runAction("resume")}
          >
            <Play />
          </Button>
        )}
        {canCancel && (
          <Button
            variant="secondary"
            size="icon-sm"
            aria-label={t.cancel}
            onClick={() => runAction("cancel")}
          >
            <X />
          </Button>
        )}
        {isFinished && (
          <Button
            variant="secondary"
            size="icon-sm"
            aria-label={t.deleteRecord}
            title={t.deleteRecord}
            onClick={() => store.deleteRecord.mutate(task.id)}
          >
            <Trash2 />
          </Button>
        )}
      </div>
    </div>
  );
}
