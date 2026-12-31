import { Check, ChevronDown, Film, Images, Plug, ShieldCheck } from "lucide-react";
import { PlatformIcon } from "@/components/platform-icon";
import { useAppTheme } from "@/components/theme-provider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { AccountSummary } from "@/lib/yoink-client";
import { groupAccountsByCategory, type PlatformGroupId } from "../utils/platform-groups";

function GroupIcon({ id }: { id: PlatformGroupId }) {
  switch (id) {
    case "bound":
      return <ShieldCheck className="size-4 text-positive" />;
    case "video":
      return <Film className="size-4 text-text-secondary" />;
    case "gallery":
      return <Images className="size-4 text-text-secondary" />;
    case "plugins":
      return <Plug className="size-4 text-brand" />;
  }
}

export function PlatformCascader({
  accounts,
  value,
  onChange,
}: {
  accounts: AccountSummary[];
  value: string;
  onChange: (platform: string) => void;
}) {
  const { t } = useAppTheme();
  const active = accounts.find((a) => a.platform === value) ?? accounts[0] ?? null;
  const groups = groupAccountsByCategory(accounts);

  if (!active) return null;

  const groupLabels: Record<PlatformGroupId, string> = {
    bound: t.platformGroupBound,
    video: t.platformGroupVideo,
    gallery: t.platformGroupGallery,
    plugins: t.platformGroupPlugins,
  };

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="secondary"
          aria-label={t.collectionsPlatformLabel}
          className="h-9 min-w-40 justify-between gap-2 px-3.5"
        >
          <span className="inline-flex min-w-0 items-center gap-2">
            <PlatformIcon id={active.platform} />
            <span className="truncate">{active.name}</span>
            {active.bound && (
              <span
                aria-hidden="true"
                className="inline-block size-1.5 shrink-0 rounded-full bg-positive"
              />
            )}
          </span>
          <ChevronDown className="size-4 shrink-0 opacity-60" />
        </Button>
      </DropdownMenuTrigger>

      <DropdownMenuContent align="start" className="w-52">
        {groups.map((group, idx) => (
          <div key={group.id}>
            {idx === 1 && groups[0]?.id === "bound" && <DropdownMenuSeparator />}
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                <GroupIcon id={group.id} />
                <span className="truncate">{groupLabels[group.id]}</span>
                <Badge variant="outline" className="ml-1 px-1.5 py-0 text-[0.6875rem]">
                  {group.items.length}
                </Badge>
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                {group.items.map((acct) => {
                  const selected = acct.platform === active.platform;
                  return (
                    <DropdownMenuItem
                      key={`${group.id}-${acct.platform}`}
                      onSelect={() => onChange(acct.platform)}
                      className="justify-between"
                    >
                      <span className="inline-flex min-w-0 items-center gap-2">
                        <PlatformIcon id={acct.platform} />
                        <span className="truncate">{acct.name}</span>
                        {acct.bound && (
                          <span
                            aria-hidden="true"
                            className="inline-block size-1.5 shrink-0 rounded-full bg-positive"
                          />
                        )}
                      </span>
                      {selected && <Check className="size-4 shrink-0 text-brand" />}
                    </DropdownMenuItem>
                  );
                })}
              </DropdownMenuSubContent>
            </DropdownMenuSub>
          </div>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
