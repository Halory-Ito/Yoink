import * as React from "react";
import { cn } from "@/lib/utils";

function Input({
  className,
  type,
  autoComplete,
  autoCorrect = "off",
  autoCapitalize = "off",
  spellCheck = false,
  ...props
}: React.ComponentProps<"input">) {
  return (
    <input
      type={type}
      autoComplete={autoComplete ?? (type === "password" ? "new-password" : "off")}
      autoCorrect={autoCorrect}
      autoCapitalize={autoCapitalize}
      spellCheck={spellCheck}
      data-slot="input"
      className={cn(
        "flex h-11 w-full min-w-0 rounded-[var(--radius-control)] bg-bg-interactive px-4 text-[0.875rem] text-text-base placeholder:text-text-muted transition-shadow outline-none focus-visible:ring-2 focus-visible:ring-brand disabled:cursor-not-allowed disabled:opacity-50",
        className,
      )}
      {...props}
    />
  );
}

export { Input };
