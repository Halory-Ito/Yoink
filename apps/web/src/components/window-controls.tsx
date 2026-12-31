import { useEffect, useRef, useState } from "react";
import { Copy, Minus, Square, X } from "lucide-react";
import { useAppTheme } from "@/components/theme-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

interface WindowControlsProps {
  maximized: boolean;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
}

export function WindowControls({
  maximized,
  onMinimize,
  onToggleMaximize,
  onClose,
}: WindowControlsProps) {
  const { t } = useAppTheme();
  const [visible, setVisible] = useState(false);
  const hideTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  function showNow() {
    if (hideTimerRef.current) {
      clearTimeout(hideTimerRef.current);
      hideTimerRef.current = null;
    }
    setVisible(true);
  }

  function scheduleHide() {
    if (hideTimerRef.current) clearTimeout(hideTimerRef.current);
    hideTimerRef.current = setTimeout(() => {
      setVisible(false);
    }, 240);
  }

  useEffect(() => {
    return () => {
      if (hideTimerRef.current) clearTimeout(hideTimerRef.current);
    };
  }, []);

  return (
    <div
      data-slot="window-controls-zone"
      onMouseEnter={showNow}
      onMouseLeave={scheduleHide}
      onFocusCapture={showNow}
      onBlurCapture={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
          scheduleHide();
        }
      }}
      className="fixed top-0 right-0 z-50 flex items-start justify-end pt-3 pr-3 pb-2 pl-3 select-none"
    >
      <div
        data-slot="window-controls"
        data-visible={visible ? "true" : "false"}
        className={cn(
          "inline-flex items-center gap-0.5 rounded-[var(--radius-control)] bg-bg-surface/95 p-1 shadow-[var(--shadow-heavy)] backdrop-blur-md transition-all duration-200",
          visible
            ? "translate-y-0 opacity-100 pointer-events-auto"
            : "-translate-y-2 opacity-0 pointer-events-none",
        )}
      >
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t.winMinimize}
          onClick={onMinimize}
          className="size-8 text-text-secondary hover:bg-bg-card-elevated hover:text-text-bright"
        >
          <Minus className="size-3.5" />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={maximized ? t.winRestore : t.winMaximize}
          onClick={onToggleMaximize}
          className="size-8 text-text-secondary hover:bg-bg-card-elevated hover:text-text-bright"
        >
          {maximized ? <Copy className="size-3.5" /> : <Square className="size-3.5" />}
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t.winClose}
          onClick={onClose}
          className="size-8 text-text-secondary hover:bg-negative hover:text-on-negative"
        >
          <X className="size-4" />
        </Button>
      </div>
    </div>
  );
}
