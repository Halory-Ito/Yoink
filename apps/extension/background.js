import { createExtensionClient, DEFAULT_SERVER_URL, isSupportedDownloadUrl } from "./api.js";

const MENU_ID = "yoink-send";

function setupContextMenu() {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create(
      {
        id: MENU_ID,
        title: "发送到 Yoink!",
        contexts: ["page", "link", "image", "video", "audio"],
      },
      () => {
        void chrome.runtime.lastError;
      },
    );
  });
}

chrome.runtime.onInstalled.addListener(setupContextMenu);
chrome.runtime.onStartup.addListener(setupContextMenu);

async function flashBadge(text, color, durationMs = 3000) {
  try {
    await chrome.action.setBadgeBackgroundColor({ color });
    await chrome.action.setBadgeText({ text });
    setTimeout(() => {
      void chrome.action.setBadgeText({ text: "" });
    }, durationMs);
  } catch {
    // Ignore badge errors if action is unavailable.
  }
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== MENU_ID) return;
  const target = info.srcUrl || info.linkUrl || info.pageUrl || tab?.url || "";
  if (!isSupportedDownloadUrl(target)) {
    await flashBadge("!", "#f3727f", 3000);
    return;
  }
  const stored = await chrome.storage.local.get(["serverUrl", "token"]);
  if (!stored.token) {
    await flashBadge("?", "#f59e0b", 4000);
    return;
  }
  try {
    const client = createExtensionClient(stored.serverUrl || DEFAULT_SERVER_URL, stored.token);
    await client.add({ url: target });
    await flashBadge("OK", "#1ed760", 3000);
  } catch {
    await flashBadge("!", "#f3727f", 4000);
  }
});
