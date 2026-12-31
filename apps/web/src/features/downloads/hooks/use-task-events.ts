import { useEffect, useRef, useState } from "react";
import type { QueryClient } from "@tanstack/react-query";
import type { YoinkClient } from "@/lib/yoink-client";

export interface TaskProgress {
  total?: number | null;
  bytes?: number;
  speedBps?: number;
}

interface SpeedSample {
  bytes: number;
  time: number;
}

export function useTaskEvents({
  api,
  cache,
  token,
  notificationsEnabled,
  completedTemplate,
}: {
  api: YoinkClient;
  cache: QueryClient;
  token: string;
  notificationsEnabled: boolean;
  completedTemplate: string;
}) {
  const [progress, setProgress] = useState<Record<number, TaskProgress>>({});
  const samplesRef = useRef<Record<number, SpeedSample>>({});
  const notificationsRef = useRef(notificationsEnabled);
  const templateRef = useRef(completedTemplate);

  useEffect(() => {
    notificationsRef.current = notificationsEnabled;
    templateRef.current = completedTemplate;
  }, [notificationsEnabled, completedTemplate]);

  useEffect(() => {
    if (!token) return;
    const abort = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    async function listen() {
      try {
        void cache.invalidateQueries({ queryKey: ["tasks"] });
        for await (const e of api.events(abort.signal)) {
          if ("state" in e) {
            if (
              e.state === "completed" &&
              notificationsRef.current &&
              document.hidden &&
              "Notification" in window &&
              Notification.permission === "granted"
            ) {
              new Notification("Yoink!", {
                body: templateRef.current.replace("{id}", String(e.id)),
                tag: `yoink-${e.id}`,
              });
            }
            void cache.invalidateQueries({ queryKey: ["tasks"] });
            if ("id" in e) {
              delete samplesRef.current[e.id];
              setProgress((old) => {
                const next = { ...old };
                delete next[e.id];
                return next;
              });
            }
          } else if ("total" in e) {
            delete samplesRef.current[e.id];
            setProgress((old) => ({
              ...old,
              [e.id]: { ...old[e.id], total: e.total },
            }));
          } else if ("bytes" in e) {
            const now = performance.now();
            const prev = samplesRef.current[e.id];
            if (prev && e.bytes >= prev.bytes && now - prev.time >= 100) {
              const instant = ((e.bytes - prev.bytes) * 1000) / (now - prev.time);
              samplesRef.current[e.id] = { bytes: e.bytes, time: now };
              setProgress((old) => {
                const existing = old[e.id];
                const smoothed =
                  existing?.speedBps && instant > 0
                    ? existing.speedBps * 0.6 + instant * 0.4
                    : instant;
                return {
                  ...old,
                  [e.id]: {
                    ...existing,
                    bytes: e.bytes,
                    speedBps: smoothed > 0 ? smoothed : existing?.speedBps,
                  },
                };
              });
              continue;
            }
            if (!prev || e.bytes < prev.bytes) {
              samplesRef.current[e.id] = { bytes: e.bytes, time: now };
            }
            setProgress((old) => ({
              ...old,
              [e.id]: { ...old[e.id], bytes: e.bytes },
            }));
          }
        }
      } catch {
        /* Polling stays active while the stream reconnects. */
      }
      if (!abort.signal.aborted) timer = setTimeout(listen, 3000);
    }
    void listen();
    return () => {
      abort.abort();
      clearTimeout(timer);
    };
  }, [api, cache, token]);

  return progress;
}
