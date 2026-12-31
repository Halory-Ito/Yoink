import {
  createExtensionClient,
  DEFAULT_SERVER_URL,
  extractTaskLabel,
  formatBytes,
  isSupportedDownloadUrl,
  normalizeServerUrl,
} from "./api.js";

const STATE_LABELS = {
  queued: "等待中",
  running: "下载中",
  completed: "已完成",
  failed: "失败",
  paused: "已暂停",
  cancelled: "已取消",
};

const setupView = document.getElementById("setup-view");
const mainView = document.getElementById("main-view");
const openWebBtn = document.getElementById("open-web-btn");
const settingsBtn = document.getElementById("settings-btn");
const setupForm = document.getElementById("setup-form");
const serverInput = document.getElementById("server-input");
const tokenInput = document.getElementById("token-input");
const setupError = document.getElementById("setup-error");
const saveBtn = document.getElementById("save-btn");
const disconnectBtn = document.getElementById("disconnect-btn");

const downloadForm = document.getElementById("download-form");
const urlInput = document.getElementById("url-input");
const pluginSelect = document.getElementById("plugin-select");
const resolveBtn = document.getElementById("resolve-btn");
const sendBtn = document.getElementById("send-btn");
const previewBox = document.getElementById("preview-box");
const statusMsg = document.getElementById("status-msg");
const errorMsg = document.getElementById("error-msg");
const refreshBtn = document.getElementById("refresh-btn");
const taskList = document.getElementById("task-list");
const taskEmpty = document.getElementById("task-empty");
const qualityButtons = [...document.querySelectorAll(".pill[data-quality]")];

let currentConfig = { serverUrl: DEFAULT_SERVER_URL, token: "" };
let selectedQuality = "best";
let editingSettings = false;

function showMessage(el, text) {
  if (!text) {
    el.hidden = true;
    el.textContent = "";
    return;
  }
  el.textContent = text;
  el.hidden = false;
}

function getClient() {
  return createExtensionClient(currentConfig.serverUrl, currentConfig.token);
}

function renderView() {
  const connected = Boolean(currentConfig.token);
  const showSetup = !connected || editingSettings;
  setupView.hidden = !showSetup;
  mainView.hidden = showSetup;
  openWebBtn.hidden = !connected;
  disconnectBtn.hidden = !connected;
  serverInput.value = currentConfig.serverUrl || DEFAULT_SERVER_URL;
  tokenInput.value = currentConfig.token || "";
}

async function fillActiveTabUrl() {
  try {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
    if (tab?.url && isSupportedDownloadUrl(tab.url) && !urlInput.value) {
      urlInput.value = tab.url;
    }
  } catch {
    // Active tab URL may be unavailable on internal pages.
  }
}

async function loadPlugins(client) {
  const plugins = await client.plugins();
  const previous = pluginSelect.value;
  pluginSelect.replaceChildren();
  const autoOpt = document.createElement("option");
  autoOpt.value = "";
  autoOpt.textContent = "自动路由";
  pluginSelect.append(autoOpt);
  for (const id of plugins) {
    const opt = document.createElement("option");
    opt.value = id;
    opt.textContent = id;
    pluginSelect.append(opt);
  }
  if (plugins.includes(previous)) {
    pluginSelect.value = previous;
  }
}

function renderTasks(tasks) {
  taskList.replaceChildren();
  const recent = tasks.slice(0, 5);
  taskEmpty.hidden = recent.length > 0;
  for (const task of recent) {
    const li = document.createElement("li");
    li.className = "task-item";

    const name = document.createElement("span");
    name.className = "task-name";
    name.textContent = `#${task.id} ${extractTaskLabel(task)}`;

    const badge = document.createElement("span");
    badge.className = `badge ${task.state}`;
    badge.textContent = STATE_LABELS[task.state] || task.state;

    li.append(name, badge);
    taskList.append(li);
  }
}

async function refreshData() {
  if (!currentConfig.token) return;
  showMessage(errorMsg, "");
  try {
    const client = getClient();
    const [tasks] = await Promise.all([client.listTasks(), loadPlugins(client)]);
    renderTasks(tasks);
  } catch (err) {
    showMessage(errorMsg, err instanceof Error ? err.message : "无法连接到本地 Yoink 服务");
  }
}

function buildPayload() {
  const url = urlInput.value.trim();
  if (!isSupportedDownloadUrl(url)) {
    throw new Error("请输入有效的 HTTP 或 HTTPS 链接");
  }
  const payload = { url, quality: selectedQuality };
  if (pluginSelect.value) {
    payload.plugin = pluginSelect.value;
  }
  return payload;
}

for (const btn of qualityButtons) {
  btn.addEventListener("click", () => {
    selectedQuality = btn.dataset.quality || "best";
    for (const item of qualityButtons) {
      item.setAttribute("aria-pressed", String(item === btn));
    }
    showMessage(previewBox, "");
    showMessage(errorMsg, "");
  });
}

urlInput.addEventListener("input", () => {
  showMessage(previewBox, "");
  showMessage(statusMsg, "");
  showMessage(errorMsg, "");
});

pluginSelect.addEventListener("change", () => {
  showMessage(previewBox, "");
  showMessage(errorMsg, "");
});

settingsBtn.addEventListener("click", () => {
  if (!currentConfig.token) return;
  editingSettings = !editingSettings;
  showMessage(setupError, "");
  renderView();
});

openWebBtn.addEventListener("click", () => {
  try {
    const origin = normalizeServerUrl(currentConfig.serverUrl);
    void chrome.tabs.create({ url: origin });
  } catch {
    // Ignore invalid URL.
  }
});

disconnectBtn.addEventListener("click", async () => {
  await chrome.storage.local.remove(["token"]);
  currentConfig = { serverUrl: currentConfig.serverUrl || DEFAULT_SERVER_URL, token: "" };
  editingSettings = false;
  showMessage(setupError, "");
  showMessage(statusMsg, "");
  showMessage(errorMsg, "");
  showMessage(previewBox, "");
  renderView();
});

setupForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  showMessage(setupError, "");
  saveBtn.disabled = true;
  try {
    const serverUrl = normalizeServerUrl(serverInput.value);
    const token = tokenInput.value.trim();
    if (!token) throw new Error("请输入访问令牌");
    const client = createExtensionClient(serverUrl, token);
    await client.config();
    await chrome.storage.local.set({ serverUrl, token });
    currentConfig = { serverUrl, token };
    editingSettings = false;
    renderView();
    await fillActiveTabUrl();
    await refreshData();
  } catch (err) {
    showMessage(setupError, err instanceof Error ? err.message : "连接失败，请检查地址与令牌");
  } finally {
    saveBtn.disabled = false;
  }
});

resolveBtn.addEventListener("click", async () => {
  showMessage(errorMsg, "");
  showMessage(statusMsg, "");
  showMessage(previewBox, "");
  resolveBtn.disabled = true;
  try {
    const payload = buildPayload();
    const detail = await getClient().resolve(payload);
    const label =
      detail?.resource?.filename ??
      detail?.result?.title ??
      detail?.result?.items?.join("、") ??
      "解析完成";
    const size = formatBytes(detail?.resource?.size);
    showMessage(previewBox, size ? `${label} (${size})` : label);
  } catch (err) {
    showMessage(errorMsg, err instanceof Error ? err.message : "解析失败");
  } finally {
    resolveBtn.disabled = false;
  }
});

downloadForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  showMessage(errorMsg, "");
  showMessage(statusMsg, "");
  sendBtn.disabled = true;
  try {
    const payload = buildPayload();
    const created = await getClient().add(payload);
    showMessage(statusMsg, `任务 #${created.id} 已加入下载队列`);
    await refreshData();
  } catch (err) {
    showMessage(errorMsg, err instanceof Error ? err.message : "添加下载失败");
  } finally {
    sendBtn.disabled = false;
  }
});

refreshBtn.addEventListener("click", () => {
  void refreshData();
});

async function init() {
  const stored = await chrome.storage.local.get(["serverUrl", "token"]);
  currentConfig = {
    serverUrl: stored.serverUrl || DEFAULT_SERVER_URL,
    token: stored.token || "",
  };
  renderView();
  if (currentConfig.token) {
    await fillActiveTabUrl();
    await refreshData();
  }
}

void init();
