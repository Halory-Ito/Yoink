import * as React from "react";
import { Progress as ProgressPrimitive } from "radix-ui";
import { cn } from "@/lib/utils";

function Progress({
  className,
  value,
  ...props
}: React.ComponentProps<typeof ProgressPrimitive.Root>) {
  const determinate = typeof value === "number" && Number.isFinite(value);
  const clamped = determinate ? Math.max(0, Math.min(100, value)) : 0;
  return (
    <ProgressPrimitive.Root
      data-slot="progress"
      value={determinate ? clamped : null}
      className={cn(
        "relative h-1.5 w-full overflow-hidden rounded-full bg-bg-card-elevated",
        className,
      )}
      {...props}
    >
      {determinate ? (
        <ProgressPrimitive.Indicator
          data-slot="progress-indicator"
          className="h-full w-full flex-1 rounded-full bg-brand transition-transform duration-150"
          style={{ transform: `translateX(-${100 - clamped}%)` }}
        />
      ) : (
        <ProgressPrimitive.Indicator
          data-slot="progress-indicator"
          className="h-full w-2/5 rounded-full bg-brand/90 animate-[yoink-indeterminate_1.35s_ease-in-out_infinite]"
        />
      )}
    </ProgressPrimitive.Root>
  );
}

export { Progress };
