export const DEFAULT_SERVER_URL: string;

export interface ExtensionTask {
  id: number;
  state: "queued" | "running" | "paused" | "cancelled" | "completed" | "failed";
  host: string;
  updated_utc: string;
  result: unknown;
}

export interface ExtensionPluginDetail {
  id: string;
  kind: "builtin" | "external";
  source: "builtin" | "registered" | "env";
  domains: string[];
  priority: number;
}

export function normalizeServerUrl(raw?: string): string;
export function isSupportedDownloadUrl(raw?: string): boolean;
export function formatBytes(bytes?: number | null): string;
export function extractTaskLabel(task?: Partial<ExtensionTask> | null): string;
export function createExtensionClient(
  serverUrl: string,
  token: string,
  fetcher?: typeof fetch,
): {
  origin: string;
  config: () => Promise<{ directory: string; retries: number; quality: string; concurrency: number }>;
  plugins: () => Promise<string[]>;
  pluginDetails: () => Promise<ExtensionPluginDetail[]>;
  resolve: (input: { url: string; quality?: string; plugin?: string }) => Promise<unknown>;
  add: (input: { url: string; quality?: string; plugin?: string }) => Promise<{ id: number; state: string }>;
  listTasks: () => Promise<ExtensionTask[]>;
};
