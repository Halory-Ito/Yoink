import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import type { DownloadsStore } from "../hooks/use-downloads";

export function BehaviorSettingsCards({ store }: { store: DownloadsStore }) {
  const { theme, t } = useAppTheme();
  const notificationSupported = "Notification" in window;
  const notificationDenied = notificationSupported && Notification.permission === "denied";

  return (
    <>
      <Card>
        <CardContent className="flex items-center justify-between gap-4 p-5">
          <div className="min-w-0">
            <Label htmlFor="ask-save-path-switch" className="text-[0.875rem] text-text-base">
              {t.askSavePathTitle}
            </Label>
            <p className="mt-1 text-[0.75rem] text-text-secondary">{t.askSavePathDesc}</p>
          </div>
          <Switch
            id="ask-save-path-switch"
            checked={theme.askSavePath}
            onCheckedChange={(checked) => store.persistTheme({ askSavePath: checked })}
          />
        </CardContent>
      </Card>

      <Card>
        <CardContent className="flex items-center justify-between gap-4 p-5">
          <div className="min-w-0">
            <Label htmlFor="watch-clipboard-switch" className="text-[0.875rem] text-text-base">
              {t.watchClipboardTitle}
            </Label>
            <p className="mt-1 text-[0.75rem] text-text-secondary">{t.watchClipboardDesc}</p>
          </div>
          <Switch
            id="watch-clipboard-switch"
            checked={theme.watchClipboard}
            onCheckedChange={(checked) => store.persistTheme({ watchClipboard: checked })}
          />
        </CardContent>
      </Card>

      {notificationSupported && (
        <Card>
          <CardContent className="flex items-center justify-between gap-4 p-5">
            <div className="min-w-0">
              <Label htmlFor="notify-switch" className="text-[0.875rem] text-text-base">
                {t.notifyTitle}
              </Label>
              <p className="mt-1 text-[0.75rem] text-text-secondary">
                {notificationDenied ? t.notifyDeniedDesc : t.notifyDesc}
              </p>
            </div>
            <div className="flex items-center gap-2">
              {notificationDenied && <Badge variant="negative">{t.deniedBadge}</Badge>}
              <Switch
                id="notify-switch"
                checked={store.notifications}
                disabled={notificationDenied}
                onCheckedChange={() => void store.toggleNotifications()}
              />
            </div>
          </CardContent>
        </Card>
      )}
    </>
  );
}
