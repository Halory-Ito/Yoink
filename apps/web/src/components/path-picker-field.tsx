import type { ReactNode } from "react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function PathPickerField({
  id,
  label,
  value,
  placeholder,
  required,
  onChange,
  showBrowse,
  browseLabel,
  browsePending,
  browseIcon,
  onBrowse,
}: {
  id: string;
  label: string;
  value: string;
  placeholder?: string;
  required?: boolean;
  onChange: (value: string) => void;
  showBrowse: boolean;
  browseLabel: string;
  browsePending: boolean;
  browseIcon: ReactNode;
  onBrowse: () => void;
}) {
  return (
    <div className="grid gap-1.5">
      <Label htmlFor={id}>{label}</Label>
      <div className="flex items-center gap-2">
        <Input
          id={id}
          required={required}
          value={value}
          placeholder={placeholder}
          onChange={(e) => onChange(e.target.value)}
          className="h-10 flex-1"
        />
        {showBrowse && (
          <Button
            variant="secondary"
            size="sm"
            disabled={browsePending}
            onClick={onBrowse}
            className="h-10 shrink-0 px-3.5"
          >
            {browsePending ? <LoadingSpinner /> : browseIcon}
            <span>{browseLabel}</span>
          </Button>
        )}
      </div>
    </div>
  );
}
