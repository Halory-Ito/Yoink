import { cn } from "@/lib/utils";

export function StatusDot({
  status,
}: {
  status: "ready" | "degraded" | "unavailable" | "missing";
}) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "inline-block size-2.5 shrink-0 rounded-full",
        status === "ready" && "bg-positive shadow-[0_0_8px_var(--color-positive)]",
        status === "degraded" && "bg-warning",
        (status === "unavailable" || status === "missing") && "bg-negative",
      )}
    />
  );
}
