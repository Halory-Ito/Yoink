export interface DownloadInput {
  url: string;
  plugin?: string;
  quality?: string;
  directory?: string;
  audio_only?: boolean;
  subtitles?: boolean;
  thumbnail?: boolean;
}

export interface TaskState {
  id: number;
  state: "queued" | "running" | "paused" | "cancelled" | "completed" | "failed";
}

export interface Task extends TaskState {
  host: string;
  updated_utc: string;
  result: unknown;
}

export interface PluginDetail {
  id: string;
  name?: string;
  kind: "builtin" | "external";
  source: "builtin" | "registered" | "env";
  domains: string[];
  priority: number;
  capabilities?: string[];
}

export interface ServiceConfig {
  directory: string;
  retries: number;
  quality: string;
  concurrency: number;
  proxy?: string | null;
  video_cookies?: string | null;
  gallery_config?: string | null;
  rate_limit_kbps?: number | null;
  output_template?: string | null;
  port?: number | null;
}

export interface SystemFont {
  family: string;
  localized: Record<string, string>;
}

export interface UiPreferences {
  language: "system" | "zh-CN" | "en";
  mode: "system" | "dark" | "light";
  brand: string;
  radius: "pill" | "rounded" | "compact";
  font: string;
  scale: 90 | 100 | 110;
  notifications: boolean;
  nativeTitlebar: boolean;
  askSavePath: boolean;
  watchClipboard: boolean;
}

export interface WindowState {
  supported: boolean;
  maximized: boolean;
  decorations: boolean;
  path?: string;
}

export interface ToolStatus {
  id: string;
  name: string;
  status: "ready" | "missing";
  required: boolean;
  path: string | null;
  note: string;
}

export interface PlatformStatus {
  id: string;
  name: string;
  category: "direct" | "video" | "gallery" | "plugin";
  plugin: string;
  domains: string[];
  status: "ready" | "degraded" | "unavailable";
  auth_configured: boolean;
  detail: string;
  probe_url?: string;
}

export interface StatusReport {
  tools: ToolStatus[];
  platforms: PlatformStatus[];
}

export interface ProbeResult {
  id: string;
  reachable: boolean;
  latency_ms: number | null;
  error: string | null;
}

export type WindowAction =
  | "minimize"
  | "toggle_maximize"
  | "close"
  | "drag"
  | "decorations"
  | "pick_directory"
  | "pick_file";

export type AuthKind =
  | "browser"
  | "cookies_file"
  | "cookie_text"
  | "pixiv_token"
  | "gallery_config";

export interface CollectionPreset {
  id: string;
  label_key?: string;
  label?: string;
  url?: string;
  requires_handle: boolean;
}

export interface AccountSummary {
  platform: string;
  name: string;
  plugin: string;
  bound: boolean;
  supports_pixiv_token: boolean;
  supports_gallery_config: boolean;
  auth_kind?: AuthKind;
  browser?: string;
  profile?: string;
  file_path?: string;
  cookie_count?: number;
  label?: string;
  handle?: string;
  has_avatar: boolean;
  updated_epoch?: number;
  presets: CollectionPreset[];
}

export interface BindAccountInput {
  kind: AuthKind;
  browser?: string | null;
  profile?: string | null;
  file_path?: string | null;
  secret?: string | null;
  label?: string | null;
  handle?: string | null;
}

export interface RemoteFolder {
  id: string;
  title: string;
  count: number;
  url: string;
}

export interface VerifyAccountResult {
  ok: boolean;
  username?: string | null;
  uid?: string | null;
  account: AccountSummary;
  folders: RemoteFolder[];
}

export interface CollectionItem {
  id: string;
  title: string;
  url: string;
  author?: string;
  duration?: number;
  item_count?: number;
  media_type: "video" | "gallery" | "file";
}

export interface CollectionListing {
  plugin: string;
  source_url: string;
  title: string;
  total: number;
  truncated: boolean;
  items: CollectionItem[];
}

export interface BatchInspectResult {
  url: string;
  ok: boolean;
  data?: Record<string, unknown>;
  error?: string;
}

export interface BatchImportResponse {
  created: { id: number; url: string; state: string }[];
  failed: { url: string; error: string }[];
}

export type TaskEvent =
  | TaskState
  | { state: "resync" }
  | { id: number; bytes: number }
  | { id: number; total: number | null }
  | { id: number; retry: number };

export function createYoinkClient(token: string, base = "/api/v1") {
  async function request(path: string, method = "GET", input?: unknown, signal?: AbortSignal) {
    const headers: Record<string, string> = { Authorization: "Bearer " + token };
    if (input !== undefined) headers["Content-Type"] = "application/json";
    const response = await fetch(base + path, {
      method,
      headers,
      body: input !== undefined ? JSON.stringify(input) : undefined,
      redirect: "error",
      signal,
    });
    if (!response.ok) {
      const text = await response.text();
      try {
        const parsed = JSON.parse(text) as { error?: string };
        if (parsed.error) throw new Error(parsed.error);
      } catch (err) {
        if (err instanceof Error && !(err instanceof SyntaxError)) throw err;
      }
      throw new Error(`Yoink HTTP ${response.status}: ${text}`);
    }
    return response;
  }

  async function json<T>(path: string, method?: string, input?: unknown): Promise<T> {
    return (await request(path, method, input)).json();
  }

  async function* events(signal?: AbortSignal): AsyncGenerator<TaskEvent> {
    const { body } = await request("/events", "GET", undefined, signal);
    if (!body) throw new Error("Missing event stream");
    const reader = body.pipeThrough(new TextDecoderStream()).getReader();
    let pending = "";
    try {
      while (true) {
        const chunk = await reader.read();
        if (chunk.done) return;
        const lines = (pending + chunk.value).split("\n");
        pending = lines.pop() ?? "";
        for (const line of lines) {
          if (line.startsWith("data:")) yield JSON.parse(line.slice(5));
        }
      }
    } finally {
      await reader.cancel();
    }
  }

  return {
    resolve: (input: DownloadInput) => json<unknown>("/resolve", "POST", input),
    add: (input: DownloadInput) => json<TaskState>("/tasks", "POST", input),
    list: (before?: number) =>
      json<Task[]>(before === undefined ? "/tasks" : "/tasks?before=" + before),
    task: (id: number) => json<Task>("/tasks/" + id),
    pause: (id: number) => json<TaskState>(`/tasks/${id}/pause`, "POST"),
    resume: (id: number) => json<TaskState>(`/tasks/${id}/resume`, "POST"),
    cancel: (id: number) => json<TaskState>("/tasks/" + id, "DELETE"),
    deleteRecord: (id: number) =>
      json<{ id: number; deleted: boolean }>(`/tasks/${id}/record`, "DELETE"),
    clearHistory: () => json<{ deleted: number }>("/history", "DELETE"),
    openArtifact: (id: number) => json<{ id: number; path: string }>(`/tasks/${id}/open`, "POST"),
    revealArtifact: (id: number) =>
      json<{ id: number; path: string }>(`/tasks/${id}/reveal`, "POST"),
    taskThumbnail: async (id: number, signal?: AbortSignal) => {
      const response = await request(`/tasks/${id}/thumbnail`, "GET", undefined, signal);
      return response.blob();
    },
    plugins: () => json<string[]>("/plugins"),
    pluginDetails: () => json<PluginDetail[]>("/plugins/details"),
    installPlugin: (path: string) => json<PluginDetail>("/plugins/install", "POST", { path }),
    removePlugin: (id: string) =>
      json<{ id: string; removed: boolean }>(`/plugins/${encodeURIComponent(id)}`, "DELETE"),
    reloadPlugins: () => json<PluginDetail[]>("/plugins/reload", "POST"),
    config: () => json<ServiceConfig>("/config"),
    saveConfig: (cfg: ServiceConfig) => json<ServiceConfig>("/config", "PUT", cfg),
    preferences: () => json<UiPreferences>("/preferences"),
    savePreferences: (prefs: UiPreferences) => json<UiPreferences>("/preferences", "PUT", prefs),
    fonts: () => json<SystemFont[]>("/fonts"),
    status: () => json<StatusReport>("/status"),
    probeStatus: () => json<ProbeResult[]>("/status/probe", "POST"),
    installDeps: (names: string[] = []) => json<StatusReport>("/deps/install", "POST", { names }),
    updateDeps: (names: string[] = []) => json<StatusReport>("/deps/update", "POST", { names }),
    windowState: () => json<WindowState>("/window"),
    controlWindow: (action: WindowAction, value?: boolean, path?: string) =>
      json<WindowState>("/window", "POST", {
        action,
        ...(value !== undefined ? { value } : {}),
        ...(path !== undefined ? { path } : {}),
      }),
    pickDirectory: (initialPath?: string) =>
      json<WindowState>("/window", "POST", {
        action: "pick_directory",
        ...(initialPath ? { path: initialPath } : {}),
      }),
    pickFile: (initialPath?: string, extensions?: string[]) =>
      json<WindowState>("/window", "POST", {
        action: "pick_file",
        ...(initialPath ? { path: initialPath } : {}),
        ...(extensions?.length ? { extensions } : {}),
      }),
    accounts: () => json<AccountSummary[]>("/accounts"),
    bindAccount: (platform: string, input: BindAccountInput) =>
      json<AccountSummary>(`/accounts/${encodeURIComponent(platform)}`, "PUT", input),
    unbindAccount: (platform: string) =>
      json<AccountSummary>(`/accounts/${encodeURIComponent(platform)}`, "DELETE"),
    verifyAccount: (platform: string) =>
      json<VerifyAccountResult>(`/accounts/${encodeURIComponent(platform)}/verify`, "POST"),
    accountAvatar: async (platform: string, signal?: AbortSignal) => {
      const response = await request(
        `/accounts/${encodeURIComponent(platform)}/avatar`,
        "GET",
        undefined,
        signal,
      );
      return response.blob();
    },
    fetchCollection: (input: { url: string; platform?: string; limit?: number }) =>
      json<CollectionListing>("/collections/fetch", "POST", input),
    inspectBatch: (items: { url: string; plugin?: string }[]) =>
      json<{ results: BatchInspectResult[] }>("/collections/inspect-batch", "POST", { items }),
    addBatch: (items: DownloadInput[]) =>
      json<BatchImportResponse>("/tasks/batch", "POST", { items }),
    events,
  };
}

export type YoinkClient = ReturnType<typeof createYoinkClient>;
