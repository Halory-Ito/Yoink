import { useMemo, useState } from "react";
import { ChevronLeft, ChevronRight, Code2, Eye, Plus, RotateCcw, X } from "lucide-react";
import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  appendTemplateVar,
  parseTemplateTokens,
  renderTemplatePreview,
  serializeTemplateTokens,
  TEMPLATE_PRESETS,
  TEMPLATE_SEPARATORS,
  TEMPLATE_VARS,
  type TemplateToken,
} from "../utils/output-template";

export function OutputTemplateBuilder({
  value,
  onChange,
}: {
  value: string;
  onChange: (next: string) => void;
}) {
  const { t } = useAppTheme();
  const [showRaw, setShowRaw] = useState(false);

  const tokens = useMemo(() => parseTemplateTokens(value), [value]);
  const preview = useMemo(() => renderTemplatePreview(value), [value]);

  const varLabelMap = useMemo(
    () => new Map(TEMPLATE_VARS.map((item) => [item.key, t[item.labelKey]])),
    [t],
  );

  function commitTokens(next: TemplateToken[]) {
    onChange(serializeTemplateTokens(next));
  }

  function removeAt(index: number) {
    commitTokens(tokens.filter((_, idx) => idx !== index));
  }

  function moveAt(index: number, delta: -1 | 1) {
    const target = index + delta;
    if (target < 0 || target >= tokens.length) return;
    const next = [...tokens];
    const [moved] = next.splice(index, 1);
    next.splice(target, 0, moved);
    commitTokens(next);
  }

  function appendSeparator(sep: string) {
    if (!value && sep === "/") return;
    onChange(value + sep);
  }

  return (
    <div className="grid min-w-0 gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Label>{t.cfgOutputTemplate}</Label>
        <div className="flex items-center gap-1">
          {value && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => onChange("")}
              className="h-7 px-2 text-[0.75rem] text-text-secondary"
            >
              <RotateCcw className="size-3.5" />
              <span>{t.tplClearBtn}</span>
            </Button>
          )}
          <Button
            variant="ghost"
            size="sm"
            aria-pressed={showRaw}
            onClick={() => setShowRaw((prev) => !prev)}
            className="h-7 px-2 text-[0.75rem] text-text-secondary"
          >
            <Code2 className="size-3.5" />
            <span>{t.tplCustomToggle}</span>
          </Button>
        </div>
      </div>

      {/* Quick preset pills */}
      <div className="flex flex-wrap items-center gap-1.5">
        {TEMPLATE_PRESETS.map((preset) => {
          const active = value.trim() === preset.template;
          return (
            <Button
              key={preset.id}
              variant={active ? "default" : "secondary"}
              size="sm"
              onClick={() => onChange(preset.template)}
              className="h-7 px-3 text-[0.75rem]"
            >
              {t[preset.labelKey]}
            </Button>
          );
        })}
      </div>

      {/* Composed visual blocks canvas */}
      <div className="flex min-h-12 flex-wrap items-center gap-1.5 rounded-[var(--radius-surface)] bg-bg-interactive px-3 py-2.5">
        {tokens.length === 0 ? (
          <span className="text-[0.8125rem] text-text-muted">{t.tplEmptyHint}</span>
        ) : (
          tokens.map((token, index) => (
            <div
              key={`${index}-${token.kind === "var" ? token.key : token.value}`}
              className="inline-flex items-center gap-0.5 rounded-[var(--radius-control)] bg-bg-card-elevated py-0.5 pr-1 pl-2.5 text-[0.75rem] font-semibold text-text-bright"
            >
              <span>
                {token.kind === "var" ? (varLabelMap.get(token.key) ?? token.key) : token.value}
              </span>
              {index > 0 && (
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t.tplMoveLeft}
                  onClick={() => moveAt(index, -1)}
                  className="size-5 text-text-muted hover:bg-bg-interactive hover:text-text-bright"
                >
                  <ChevronLeft className="size-3" />
                </Button>
              )}
              {index < tokens.length - 1 && (
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t.tplMoveRight}
                  onClick={() => moveAt(index, 1)}
                  className="size-5 text-text-muted hover:bg-bg-interactive hover:text-text-bright"
                >
                  <ChevronRight className="size-3" />
                </Button>
              )}
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={t.tplRemoveToken}
                onClick={() => removeAt(index)}
                className="size-5 text-text-muted hover:bg-negative/20 hover:text-negative"
              >
                <X className="size-3" />
              </Button>
            </div>
          ))
        )}
      </div>

      {/* Add variable / separator palette */}
      <div className="flex flex-wrap items-center gap-1.5">
        {TEMPLATE_VARS.map((item) => (
          <Button
            key={item.key}
            variant="secondary"
            size="sm"
            onClick={() => onChange(appendTemplateVar(value, item.key))}
            className="h-7 px-2.5 text-[0.75rem]"
          >
            <Plus className="size-3 text-brand" />
            <span>{t[item.labelKey]}</span>
          </Button>
        ))}
        {TEMPLATE_SEPARATORS.map((sep) => (
          <Button
            key={sep.value}
            variant="ghost"
            size="sm"
            onClick={() => appendSeparator(sep.value)}
            className="h-7 bg-bg-interactive/70 px-2.5 text-[0.75rem] text-text-secondary hover:bg-bg-card-elevated hover:text-text-bright"
          >
            {t[sep.labelKey]}
          </Button>
        ))}
      </div>

      {showRaw && (
        <Input
          id="cfg-output-template"
          aria-label={t.cfgOutputTemplate}
          value={value}
          placeholder={t.cfgOutputTemplatePlaceholder}
          onChange={(e) => onChange(e.target.value)}
          className="h-9 font-mono text-[0.8125rem]"
        />
      )}

      {/* Live path preview */}
      <div className="flex min-w-0 flex-wrap items-center gap-2 rounded-[var(--radius-surface)] bg-bg-surface/80 px-3 py-2 text-[0.75rem]">
        <Badge variant="secondary" className="shrink-0">
          <Eye className="size-3" />
          {t.tplPreviewLabel}
        </Badge>
        <span className="min-w-0 flex-1 truncate font-mono text-text-secondary">{preview}</span>
      </div>
    </div>
  );
}
