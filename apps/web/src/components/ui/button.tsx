import * as React from "react";
import { Slot } from "radix-ui";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-[var(--radius-control)] font-bold transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default: "bg-brand text-on-brand hover:brightness-110",
        secondary:
          "bg-bg-interactive text-text-base data-[state=inactive]:hover:bg-bg-card-elevated hover:bg-bg-card-elevated",
        outline: "border border-border-light bg-transparent text-text-base hover:bg-bg-interactive",
        ghost: "bg-transparent text-text-secondary hover:bg-bg-interactive hover:text-text-base",
        destructive: "bg-negative text-on-negative hover:brightness-110",
      },
      size: {
        default: "h-10 px-5 text-[0.875rem]",
        sm: "h-8 px-3 text-[0.75rem]",
        lg: "h-12 px-6 text-[0.875rem]",
        icon: "size-9 p-0",
        "icon-sm": "size-8 p-0",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  },
);

export interface ButtonProps
  extends React.ComponentProps<"button">, VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

function Button({
  className,
  variant,
  size,
  asChild = false,
  type = "button",
  ...props
}: ButtonProps) {
  const Comp = asChild ? Slot.Root : "button";
  return (
    <Comp
      data-slot="button"
      type={asChild ? undefined : type}
      className={cn(buttonVariants({ variant, size, className }))}
      {...props}
    />
  );
}

export { Button, buttonVariants };
