export const DEFAULT_SERVER_URL = "http://127.0.0.1:7890";

export function normalizeServerUrl(raw) {
  const input = (raw ?? "").trim() || DEFAULT_SERVER_URL;
  let parsed;
  try {
    parsed = new URL(input);
  } catch {
    throw new Error("服务地址格式无效");
  }
  if (parsed.protocol !== "http:") {
    throw new Error("仅支持本机 HTTP 服务地址");
  }
  if (parsed.hostname !== "127.0.0.1" && parsed.hostname !== "localhost") {
    throw new Error("出于安全限制，仅允许连接 127.0.0.1 或 localhost");
  }
  if (parsed.username || parsed.password) {
    throw new Error("服务地址不能包含用户名或密码");
  }
  return parsed.origin;
}

export function isSupportedDownloadUrl(raw) {
  if (!raw || typeof raw !== "string") return false;
  try {
    const parsed = new URL(raw.trim());
    return (
      (parsed.protocol === "http:" || parsed.protocol === "https:") &&
      !parsed.username &&
      !parsed.password
    );
  } catch {
    return false;
  }
}

export function formatBytes(bytes) {
  if (typeof bytes !== "number" || !Number.isFinite(bytes) || bytes < 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return `${value.toFixed(value >= 100 ? 0 : 1)} ${units[idx]}`;
}

export function extractTaskLabel(task) {
  const result = task?.result;
  const path = result?.path ?? result?.result?.files?.[0];
  if (typeof path === "string" && path.length > 0) {
    const name = path.split(/[\\/]/).pop();
    if (name) return name;
  }
  return task?.host || `#${task?.id ?? ""}`;
}

function parseErrorMessage(status, text) {
  try {
    const parsed = JSON.parse(text);
    if (parsed && typeof parsed.error === "string" && parsed.error.trim()) {
      return parsed.error.trim();
    }
  } catch {
    // Fallback to HTTP status message below.
  }
  return text.trim() ? `HTTP ${status}: ${text.trim()}` : `HTTP ${status}`;
}

export function createExtensionClient(serverUrl, token, fetcher = globalThis.fetch) {
  const origin = normalizeServerUrl(serverUrl);
  const auth = `Bearer ${(token ?? "").trim()}`;

  async function request(path, method = "GET", body) {
    const headers = { Authorization: auth };
    if (body !== undefined) {
      headers["Content-Type"] = "application/json";
    }
    const response = await fetcher(`${origin}/api/v1${path}`, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
      redirect: "error",
    });
    if (!response.ok) {
      throw new Error(parseErrorMessage(response.status, await response.text()));
    }
    return response.json();
  }

  return {
    origin,
    config: () => request("/config"),
    plugins: () => request("/plugins"),
    pluginDetails: () => request("/plugins/details"),
    resolve: (input) => request("/resolve", "POST", input),
    add: (input) => request("/tasks", "POST", input),
    listTasks: () => request("/tasks"),
  };
}
