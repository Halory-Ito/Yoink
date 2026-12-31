import * as React from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1 rounded-[var(--radius-control)] px-2.5 py-0.5 text-[0.75rem] font-bold whitespace-nowrap",
  {
    variants: {
      variant: {
        default: "bg-brand text-on-brand",
        secondary: "bg-bg-card-elevated text-text-secondary",
        positive: "bg-bg-card-elevated text-positive",
        warning: "bg-bg-card-elevated text-warning",
        negative: "bg-bg-card-elevated text-negative",
        announcement: "bg-bg-card-elevated text-announcement",
        outline: "bg-bg-card-elevated/70 text-text-secondary",
      },
    },
    defaultVariants: {
      variant: "secondary",
    },
  },
);

export interface BadgeProps
  extends React.ComponentProps<"span">, VariantProps<typeof badgeVariants> {}

function Badge({ className, variant, ...props }: BadgeProps) {
  return (
    <span data-slot="badge" className={cn(badgeVariants({ variant }), className)} {...props} />
  );
}

export { Badge, badgeVariants };
