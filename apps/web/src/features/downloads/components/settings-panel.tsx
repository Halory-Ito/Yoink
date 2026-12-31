import type { DownloadsStore } from "../hooks/use-downloads";
import { AppearanceCard } from "./appearance-card";
import { BehaviorSettingsCards } from "./behavior-settings-cards";
import { ServiceConfigCard } from "./service-config-card";

export function SettingsPanel({ store }: { store: DownloadsStore }) {
  return (
    <div className="grid min-w-0 gap-4">
      <ServiceConfigCard store={store} />
      <BehaviorSettingsCards store={store} />
      <AppearanceCard store={store} />
    </div>
  );
}
