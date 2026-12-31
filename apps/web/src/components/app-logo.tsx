import { ArrowDownToLine } from "lucide-react";
import { cn } from "@/lib/utils";

export function AppLogo({ className }: { className?: string }) {
  return (
    <div className={cn("inline-flex items-center gap-2.5 select-none", className)}>
      <span className="inline-flex size-9 shrink-0 items-center justify-center rounded-full bg-brand text-on-brand">
        <ArrowDownToLine className="size-5 stroke-[2.75]" />
      </span>
      <span className="font-[family-name:var(--font-title)] text-[1.5rem] font-black tracking-tight text-text-bright">
        Yoink!
      </span>
    </div>
  );
}
