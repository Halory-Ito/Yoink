import * as React from "react";
import { cn } from "@/lib/utils";

function Textarea({
  className,
  autoComplete = "off",
  autoCorrect = "off",
  autoCapitalize = "off",
  spellCheck = false,
  ...props
}: React.ComponentProps<"textarea">) {
  return (
    <textarea
      autoComplete={autoComplete}
      autoCorrect={autoCorrect}
      autoCapitalize={autoCapitalize}
      spellCheck={spellCheck}
      data-slot="textarea"
      className={cn(
        "flex min-h-24 w-full min-w-0 resize-y rounded-[var(--radius-surface)] bg-bg-interactive px-3.5 py-2.5 text-[0.8125rem] text-text-base placeholder:text-text-muted transition-shadow outline-none focus-visible:ring-2 focus-visible:ring-brand disabled:cursor-not-allowed disabled:opacity-50",
        className,
      )}
      {...props}
    />
  );
}

export { Textarea };
