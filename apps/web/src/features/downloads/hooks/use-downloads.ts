import { useEffect, useMemo, useRef, useState } from "react";
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useAppTheme } from "@/components/theme-provider";
import {
  createYoinkClient,
  type DownloadInput,
  type ServiceConfig,
  type UiPreferences,
  type WindowAction,
} from "@/lib/yoink-client";
import { getFreshnessPolicy } from "@/lib/query-freshness";
import type { ThemeSettings } from "@/lib/theme";
import { useTaskEvents } from "./use-task-events";

export function useDownloads() {
  const { theme, t, hydrateTheme, updateTheme, resetTheme } = useAppTheme();
  const [notifications, setNotifications] = useState(
    () =>
      "Notification" in window &&
      Notification.permission === "granted" &&
      localStorage.getItem("notifications") === "yes",
  );
  const notificationsRef = useRef(notifications);
  useEffect(() => {
    notificationsRef.current = notifications;
  }, [notifications]);

  const cache = useQueryClient();
  const [token, setToken] = useState(() => sessionStorage.getItem("yoink") ?? "");
  const api = useMemo(() => createYoinkClient(token), [token]);
  const isDesktop = "__YOINK_DESKTOP__" in window;

  const progress = useTaskEvents({
    api,
    cache,
    token,
    notificationsEnabled: notifications,
    completedTemplate: t.notifyTaskCompleted,
  });

  const login = useMutation({
    mutationFn: async (value: string) => {
      await createYoinkClient(value).config();
      return value;
    },
    onSuccess: (value) => {
      sessionStorage.setItem("yoink", value);
      setToken(value);
    },
  });

  const config = useQuery({ queryKey: ["config"], queryFn: api.config, enabled: !!token });
  const preferences = useQuery({
    queryKey: ["preferences"],
    queryFn: api.preferences,
    enabled: !!token,
    ...getFreshnessPolicy("LONG"),
  });
  const fonts = useQuery({
    queryKey: ["fonts"],
    queryFn: api.fonts,
    enabled: !!token,
    ...getFreshnessPolicy("STATIC"),
  });
  const status = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    enabled: !!token,
    ...getFreshnessPolicy("SHORT"),
  });
  const windowState = useQuery({
    queryKey: ["window-state"],
    queryFn: api.windowState,
    enabled: !!token && isDesktop,
    ...getFreshnessPolicy("REALTIME"),
  });
  const plugins = useQuery({ queryKey: ["plugins"], queryFn: api.plugins, enabled: !!token });
  const pluginDetails = useQuery({
    queryKey: ["plugin-details"],
    queryFn: api.pluginDetails,
    enabled: !!token,
  });
  const tasks = useInfiniteQuery({
    queryKey: ["tasks"],
    queryFn: ({ pageParam }) => api.list(pageParam),
    initialPageParam: undefined as number | undefined,
    getNextPageParam: (last) => (last.length === 100 ? last.at(-1)?.id : undefined),
    enabled: !!token,
    refetchInterval: 10000,
    ...getFreshnessPolicy("REALTIME"),
  });

  const refresh = () => cache.invalidateQueries();
  const refreshTasks = () => cache.invalidateQueries({ queryKey: ["tasks"] });
  const invalidatePlugins = () => {
    void cache.invalidateQueries({ queryKey: ["plugins"] });
    void cache.invalidateQueries({ queryKey: ["plugin-details"] });
    void cache.invalidateQueries({ queryKey: ["status"] });
    void cache.invalidateQueries({ queryKey: ["accounts"] });
  };

  const probeStatus = useMutation({ mutationFn: api.probeStatus });
  const manageDeps = useMutation({
    mutationFn: ({ names, upgrade }: { names: string[]; upgrade: boolean }) =>
      upgrade ? api.updateDeps(names) : api.installDeps(names),
    onSuccess: (report) => cache.setQueryData(["status"], report),
  });
  const installPlugin = useMutation({
    mutationFn: (path: string) => api.installPlugin(path),
    onSuccess: invalidatePlugins,
  });
  const removePlugin = useMutation({
    mutationFn: (id: string) => api.removePlugin(id),
    onSuccess: invalidatePlugins,
  });
  const reloadPlugins = useMutation({
    mutationFn: () => api.reloadPlugins(),
    onSuccess: invalidatePlugins,
  });
  const saveConfig = useMutation({
    mutationFn: (next: ServiceConfig) => api.saveConfig(next),
    onSuccess: (saved) => {
      cache.setQueryData(["config"], saved);
      void cache.invalidateQueries({ queryKey: ["status"] });
    },
  });
  const savePreferences = useMutation({
    mutationFn: (next: UiPreferences) => api.savePreferences(next),
    onSuccess: (saved) => {
      cache.setQueryData(["preferences"], saved);
      if (isDesktop) void cache.invalidateQueries({ queryKey: ["window-state"] });
    },
  });
  const windowControl = useMutation({
    mutationFn: ({ action, value }: { action: WindowAction; value?: boolean }) =>
      api.controlWindow(action, value),
    onSuccess: (state) => cache.setQueryData(["window-state"], state),
  });
  const pickDirectory = useMutation({
    mutationFn: (initialPath?: string) => api.pickDirectory(initialPath),
  });
  const pickFile = useMutation({
    mutationFn: ({ initialPath, extensions }: { initialPath?: string; extensions?: string[] }) =>
      api.pickFile(initialPath, extensions),
  });
  const add = useMutation({ mutationFn: api.add, onSuccess: refreshTasks });
  const inspect = useMutation({ mutationFn: (input: DownloadInput) => api.resolve(input) });
  const control = useMutation({
    mutationFn: ({ id, action }: { id: number; action: "pause" | "resume" | "cancel" }) =>
      api[action](id),
    onSettled: refreshTasks,
  });
  const deleteRecord = useMutation({
    mutationFn: (id: number) => api.deleteRecord(id),
    onSettled: refreshTasks,
  });
  const clearHistory = useMutation({
    mutationFn: () => api.clearHistory(),
    onSettled: refreshTasks,
  });
  const openArtifact = useMutation({
    mutationFn: ({ id, reveal }: { id: number; reveal: boolean }) =>
      reveal ? api.revealArtifact(id) : api.openArtifact(id),
  });

  useEffect(() => {
    if (!token || !isDesktop) return;
    let timer: ReturnType<typeof setTimeout>;
    function handleResize() {
      clearTimeout(timer);
      timer = setTimeout(() => {
        void cache.invalidateQueries({ queryKey: ["window-state"] });
      }, 120);
    }
    window.addEventListener("resize", handleResize);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("resize", handleResize);
    };
  }, [cache, isDesktop, token]);

  const hydratedTokenRef = useRef<string>("");
  useEffect(() => {
    if (!token || !preferences.data || hydratedTokenRef.current === token) return;
    hydratedTokenRef.current = token;
    hydrateTheme(preferences.data);
    const allowed =
      "Notification" in window &&
      Notification.permission === "granted" &&
      preferences.data.notifications;
    localStorage.setItem("notifications", allowed ? "yes" : "no");
    setNotifications(allowed);
  }, [token, preferences.data, hydrateTheme]);

  function persistTheme(patch: Partial<ThemeSettings>) {
    const next = updateTheme(patch);
    if (token) {
      savePreferences.mutate({ ...next, notifications: notificationsRef.current });
    }
  }

  function resetAllPreferences() {
    const next = resetTheme();
    if (token) {
      savePreferences.mutate({ ...next, notifications: notificationsRef.current });
    }
  }

  async function toggleNotifications() {
    const enabled = !notifications && (await Notification.requestPermission()) === "granted";
    localStorage.setItem("notifications", enabled ? "yes" : "no");
    setNotifications(enabled);
    if (token) {
      savePreferences.mutate({ ...theme, notifications: enabled });
    }
  }

  function logout() {
    sessionStorage.removeItem("yoink");
    location.reload();
  }

  return {
    notifications,
    toggleNotifications,
    persistTheme,
    resetAllPreferences,
    isDesktop,
    token,
    login,
    logout,
    config,
    saveConfig,
    preferences,
    savePreferences,
    fonts,
    status,
    probeStatus,
    manageDeps,
    installPlugin,
    removePlugin,
    reloadPlugins,
    windowState,
    windowControl,
    pickDirectory,
    pickFile,
    deleteRecord,
    clearHistory,
    openArtifact,
    plugins,
    pluginDetails,
    tasks,
    add,
    inspect,
    control,
    progress,
    refresh,
    items: tasks.data?.pages.flat() ?? [],
  };
}

export type DownloadsStore = ReturnType<typeof useDownloads>;
