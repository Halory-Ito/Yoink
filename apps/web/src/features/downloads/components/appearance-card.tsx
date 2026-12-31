import { useMemo } from "react";
import { RotateCcw } from "lucide-react";
import { LoadingSpinner } from "@/components/loading-spinner";
import { useAppTheme } from "@/components/theme-provider";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { detectSystemLocale, type LanguagePreference } from "@/lib/i18n";
import {
  BRAND_PRESETS,
  formatSystemFonts,
  type FontScale,
  type RadiusPreset,
  type ThemeMode,
} from "@/lib/theme";
import type { DownloadsStore } from "../hooks/use-downloads";

export function AppearanceCard({ store }: { store: DownloadsStore }) {
  const { theme, t } = useAppTheme();
  const systemLocale = useMemo(() => detectSystemLocale(), []);
  const installedFonts = useMemo(
    () => formatSystemFonts(store.fonts.data ?? [], systemLocale),
    [store.fonts.data, systemLocale],
  );

  return (
    <Card>
      <CardHeader className="flex-row items-center justify-between gap-2">
        <div className="min-w-0">
          <CardTitle>{t.appearanceTitle}</CardTitle>
          <CardDescription>{t.appearanceDesc}</CardDescription>
        </div>
        <Button variant="ghost" size="sm" onClick={store.resetAllPreferences}>
          <RotateCcw />
          <span>{t.reset}</span>
        </Button>
      </CardHeader>
      <CardContent className="grid min-w-0 gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <Label className="text-text-base">{t.languageLabel}</Label>
          <Tabs
            value={theme.language}
            onValueChange={(v) => store.persistTheme({ language: v as LanguagePreference })}
          >
            <TabsList aria-label={t.languageLabel}>
              <TabsTrigger value="system">{t.langSystem}</TabsTrigger>
              <TabsTrigger value="zh-CN">{t.langZh}</TabsTrigger>
              <TabsTrigger value="en">{t.langEn}</TabsTrigger>
            </TabsList>
          </Tabs>
        </div>

        <Separator />

        <div className="flex flex-wrap items-center justify-between gap-3">
          <Label className="text-text-base">{t.modeLabel}</Label>
          <Tabs
            value={theme.mode}
            onValueChange={(v) => store.persistTheme({ mode: v as ThemeMode })}
          >
            <TabsList aria-label={t.modeLabel}>
              <TabsTrigger value="system">{t.modeSystem}</TabsTrigger>
              <TabsTrigger value="dark">{t.modeDark}</TabsTrigger>
              <TabsTrigger value="light">{t.modeLight}</TabsTrigger>
            </TabsList>
          </Tabs>
        </div>

        <Separator />

        <div className="flex flex-wrap items-center justify-between gap-3">
          <Label className="text-text-base">{t.brandLabel}</Label>
          <div className="flex flex-wrap items-center gap-2">
            {BRAND_PRESETS.map((preset) => {
              const active = theme.brand.toLowerCase() === preset.value.toLowerCase();
              return (
                <Button
                  key={preset.value}
                  variant="ghost"
                  size="icon-sm"
                  aria-label={preset.label}
                  aria-pressed={active}
                  onClick={() => store.persistTheme({ brand: preset.value })}
                  className={
                    active
                      ? "rounded-full ring-2 ring-brand ring-offset-2 ring-offset-bg-surface"
                      : "rounded-full"
                  }
                >
                  <span className="size-5 rounded-full" style={{ backgroundColor: preset.value }} />
                </Button>
              );
            })}
          </div>
        </div>

        <Separator />

        <div className="flex flex-wrap items-center justify-between gap-3">
          <Label className="text-text-base">{t.radiusLabel}</Label>
          <Tabs
            value={theme.radius}
            onValueChange={(v) => store.persistTheme({ radius: v as RadiusPreset })}
          >
            <TabsList aria-label={t.radiusLabel}>
              <TabsTrigger value="pill">{t.radiusPill}</TabsTrigger>
              <TabsTrigger value="rounded">{t.radiusRounded}</TabsTrigger>
              <TabsTrigger value="compact">{t.radiusCompact}</TabsTrigger>
            </TabsList>
          </Tabs>
        </div>

        <Separator />

        <div className="flex flex-wrap items-center justify-between gap-3">
          <Label className="text-text-base">{t.fontLabel}</Label>
          <div className="flex items-center gap-2">
            {store.fonts.isPending && <LoadingSpinner className="text-text-secondary" />}
            <Select
              value={theme.font}
              onValueChange={(value) => store.persistTheme({ font: value })}
            >
              <SelectTrigger aria-label={t.fontLabel} className="min-w-52 max-w-72">
                <SelectValue placeholder={t.fontPresetDefault} />
              </SelectTrigger>
              <SelectContent className="max-h-72">
                <SelectGroup>
                  <SelectItem value="default">{t.fontPresetDefault}</SelectItem>
                  <SelectItem value="system">{t.fontPresetSystem}</SelectItem>
                  <SelectItem value="mono">{t.fontPresetMono}</SelectItem>
                </SelectGroup>
                {installedFonts.length > 0 && (
                  <>
                    <SelectSeparator />
                    <SelectGroup>
                      <SelectLabel>
                        {t.fontInstalledGroup} ({installedFonts.length})
                      </SelectLabel>
                      {installedFonts.map((font) => (
                        <SelectItem
                          key={font.value}
                          value={font.value}
                          style={{ fontFamily: font.familyCss }}
                        >
                          {font.label}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </>
                )}
              </SelectContent>
            </Select>
          </div>
        </div>

        <Separator />

        <div className="flex flex-wrap items-center justify-between gap-3">
          <Label className="text-text-base">{t.scaleLabel}</Label>
          <Tabs
            value={String(theme.scale)}
            onValueChange={(v) => store.persistTheme({ scale: Number(v) as FontScale })}
          >
            <TabsList aria-label={t.scaleLabel}>
              <TabsTrigger value="90">90%</TabsTrigger>
              <TabsTrigger value="100">100%</TabsTrigger>
              <TabsTrigger value="110">110%</TabsTrigger>
            </TabsList>
          </Tabs>
        </div>

        {store.isDesktop && (
          <>
            <Separator />
            <div className="flex items-center justify-between gap-4">
              <div className="min-w-0">
                <Label htmlFor="native-titlebar-switch" className="text-text-base">
                  {t.nativeTitlebarLabel}
                </Label>
                <p className="mt-1 text-[0.75rem] text-text-secondary">{t.nativeTitlebarDesc}</p>
              </div>
              <Switch
                id="native-titlebar-switch"
                checked={theme.nativeTitlebar}
                onCheckedChange={(checked) => store.persistTheme({ nativeTitlebar: checked })}
              />
            </div>
          </>
        )}
      </CardContent>
    </Card>
  );
}
