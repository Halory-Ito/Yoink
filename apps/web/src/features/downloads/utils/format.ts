import type { Task } from "@/lib/yoink-client";

export const TASK_STATE_META: Record<
  Task["state"],
  {
    label: string;
    variant: "secondary" | "default" | "positive" | "negative" | "warning";
  }
> = {
  queued: { label: "等待中", variant: "secondary" },
  running: { label: "下载中", variant: "default" },
  completed: { label: "已完成", variant: "positive" },
  failed: { label: "失败", variant: "negative" },
  paused: { label: "已暂停", variant: "warning" },
  cancelled: { label: "已取消", variant: "secondary" },
};

export function filename(task: Task): string {
  const result = task.result as { path?: string; result?: { files?: string[] } } | null;
  return (result?.path ?? result?.result?.files?.[0])?.split(/[\\/]/).pop() || task.host;
}

export function finished(task: Task): boolean {
  return task.state === "completed" || task.state === "cancelled" || task.state === "failed";
}

export function formatBytes(bytes?: number | null): string {
  if (typeof bytes !== "number" || !Number.isFinite(bytes) || bytes < 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let index = 0;
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024;
    index += 1;
  }
  return `${value.toFixed(value >= 100 ? 0 : 1)} ${units[index]}`;
}

export function extractInspectPreview(data: unknown): string | null {
  if (!data || typeof data !== "object") return null;
  const detail = data as {
    resource?: { filename?: string; size?: number | null };
    result?: { title?: string; items?: string[] };
  };
  const label =
    detail.resource?.filename ??
    detail.result?.title ??
    detail.result?.items?.join("、") ??
    "解析完成";
  const size = formatBytes(detail.resource?.size);
  return size ? `${label} (${size})` : label;
}
