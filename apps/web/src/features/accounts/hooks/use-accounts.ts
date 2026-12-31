import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { getFreshnessPolicy } from "@/lib/query-freshness";
import {
  createYoinkClient,
  type BindAccountInput,
  type DownloadInput,
  type RemoteFolder,
} from "@/lib/yoink-client";

export function useAccounts(token: string) {
  const cache = useQueryClient();
  const api = useMemo(() => createYoinkClient(token), [token]);
  const [foldersByPlatform, setFoldersByPlatform] = useState<Record<string, RemoteFolder[]>>({});

  const accounts = useQuery({
    queryKey: ["accounts"],
    queryFn: api.accounts,
    enabled: !!token,
    ...getFreshnessPolicy("SHORT"),
  });

  const invalidateAccountState = () => {
    void cache.invalidateQueries({ queryKey: ["accounts"] });
    void cache.invalidateQueries({ queryKey: ["status"] });
  };

  const bindAccount = useMutation({
    mutationFn: ({ platform, input }: { platform: string; input: BindAccountInput }) =>
      api.bindAccount(platform, input),
    onSuccess: invalidateAccountState,
  });

  const unbindAccount = useMutation({
    mutationFn: (platform: string) => api.unbindAccount(platform),
    onSuccess: (_data, platform) => {
      setFoldersByPlatform((prev) => {
        const next = { ...prev };
        delete next[platform];
        return next;
      });
      invalidateAccountState();
    },
  });

  const verifyAccount = useMutation({
    mutationFn: (platform: string) => api.verifyAccount(platform),
    onSuccess: (res, platform) => {
      if (res.folders.length > 0) {
        setFoldersByPlatform((prev) => ({ ...prev, [platform]: res.folders }));
      }
      invalidateAccountState();
    },
  });

  const fetchCollection = useMutation({
    mutationFn: (input: { url: string; platform?: string; limit?: number }) =>
      api.fetchCollection(input),
  });

  const inspectBatch = useMutation({
    mutationFn: (items: { url: string; plugin?: string }[]) => api.inspectBatch(items),
  });

  const importBatch = useMutation({
    mutationFn: (items: DownloadInput[]) => api.addBatch(items),
    onSuccess: () => {
      void cache.invalidateQueries({ queryKey: ["tasks"] });
    },
  });

  return {
    accounts,
    foldersByPlatform,
    bindAccount,
    unbindAccount,
    verifyAccount,
    fetchCollection,
    inspectBatch,
    importBatch,
  };
}

export type AccountsStore = ReturnType<typeof useAccounts>;
