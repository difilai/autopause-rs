// AutoPause Browser Bridge — фоновая часть расширения.
// Держит стек звучащих вкладок (см. focus.js), управляет паузой/продолжением
// через content.js, а в AutoPause отправляет только итог: «в браузере звучит
// вкладка X» или «тишина». Связь — локальный HTTP только на 127.0.0.1.

if (typeof AutoPauseFocus === "undefined" && typeof importScripts === "function") {
  importScripts("focus.js");
}

const api = globalThis.browser || globalThis.chrome;
const BRIDGE = "http://127.0.0.1:48711/v1/tab-state";
const focus = new AutoPauseFocus();
let clientId = null;
let browserInfo = detectBrowser();
let readyPromise = null;
let lastSend = 0;
let sendTimer = null;

function detectBrowser() {
  const nav = globalThis.navigator || {};
  const ua = nav.userAgent || "";
  if (/Edg\//.test(ua)) return { key: "msedge", name: "Microsoft Edge" };
  if (/Firefox\//.test(ua)) return { key: "firefox", name: "Mozilla Firefox" };
  if (/OPR\//.test(ua)) return { key: "opera", name: "Opera" };
  if (/YaBrowser/.test(ua)) return { key: "yandex", name: "Яндекс Браузер" };
  if (/Vivaldi/.test(ua)) return { key: "vivaldi", name: "Vivaldi" };
  if (/Brave\//.test(ua) || nav.brave) return { key: "brave", name: "Brave" };
  if (/Chrome\//.test(ua)) return { key: "chrome", name: "Google Chrome" };
  return { key: "browser", name: "Browser" };
}

function stateStore() {
  return (api.storage && api.storage.session) || api.storage.local;
}

function makeId() {
  try {
    if (globalThis.crypto && crypto.randomUUID) return crypto.randomUUID();
  } catch (e) {}
  return "ap-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 10);
}

function init() {
  if (readyPromise) return readyPromise;
  readyPromise = (async () => {
    const loaded = await api.storage.local.get(["ap_client_id"]).catch(() => ({}));
    clientId = loaded.ap_client_id || makeId();
    if (!loaded.ap_client_id) {
      await api.storage.local.set({ ap_client_id: clientId }).catch(() => {});
    }
    try {
      const saved = await stateStore().get(["ap_focus_state"]);
      if (saved && saved.ap_focus_state) focus.restore(saved.ap_focus_state);
    } catch (e) {}
    try {
      api.alarms.create("autopause-heartbeat", { periodInMinutes: 0.5 });
    } catch (e) {}
    setInterval(() => {
      if (focus.activeId !== null) sendState(true);
    }, 2000);
  })();
  readyPromise.then(() => sendState(true)).catch(() => {});
  return readyPromise;
}

async function persist() {
  try {
    await stateStore().set({ ap_focus_state: focus.serialize() });
  } catch (e) {}
}

function scheduleState(force) {
  const now = Date.now();
  if (!force && now - lastSend < 700) return;
  if (sendTimer) return;
  const wait = force ? 0 : Math.max(0, 700 - (now - lastSend));
  sendTimer = setTimeout(() => {
    sendTimer = null;
    sendState(true);
  }, wait);
}

async function sendState(force) {
  await initIfNeeded();
  const now = Date.now();
  if (!force && now - lastSend < 700) return;
  lastSend = now;
  const payload = {
    client_id: clientId,
    browser: browserInfo.key,
    browser_name: browserInfo.name,
    active: focus.activeId !== null,
    label: focus.activeLabel(browserInfo.name),
    version: api.runtime.getManifest().version,
  };
  try {
    await fetch(BRIDGE, {
      method: "POST",
      cache: "no-store",
      headers: { "Content-Type": "application/json", "X-AutoPause": "1" },
      body: JSON.stringify(payload),
    });
  } catch (e) {
    // AutoPause не запущен. Состояние повторим по следующему пульсу/событию.
  }
}

async function initIfNeeded() {
  if (!readyPromise) await init();
}

async function pauseTab(tabId) {
  let ok = false;
  try {
    const reply = await api.tabs.sendMessage(tabId, { type: "autopause-pause" });
    ok = !!(reply && reply.ok);
  } catch (e) {}
  if (!ok) {
    // Запасной путь: сайт не дал поставить видео на паузу — глушим вкладку.
    try {
      await api.tabs.update(tabId, { muted: true });
      focus.markMutedByUs(tabId, true);
    } catch (e) {}
  }
}

async function resumeTab(tabId) {
  const t = focus.tabs.get(tabId);
  let ok = false;
  if (t && t.mutedByUs) {
    try {
      await api.tabs.update(tabId, { muted: false });
      t.mutedByUs = false;
      ok = true;
    } catch (e) {}
  }
  try {
    const reply = await api.tabs.sendMessage(tabId, { type: "autopause-resume" });
    if (reply && reply.ok) ok = true;
  } catch (e) {}
  return ok;
}

async function applyCommands(commands) {
  for (const cmd of commands || []) {
    if (cmd.cmd === "pause") {
      await pauseTab(cmd.tabId);
    } else if (cmd.cmd === "resume") {
      const ok = await resumeTab(cmd.tabId);
      if (!ok) {
        const next = focus.failResume(cmd.tabId);
        await persist();
        await applyCommands(next);
        return;
      }
    }
  }
  await persist();
  scheduleState(true);
}

async function handleMediaMessage(msg, sender) {
  const id = sender && sender.tab && sender.tab.id;
  if (id == null) return { ok: false };
  const info = { title: msg.title || "", url: (sender.tab && sender.tab.url) || msg.url || "" };
  const commands = focus.onPlaying(id, info, !!msg.playing);
  await applyCommands(commands);
  return { ok: true };
}

api.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (!msg || typeof msg.type !== "string" || !msg.type.startsWith("autopause-")) return false;
  (async () => {
    await init();
    switch (msg.type) {
      case "autopause-media-state":
        return handleMediaMessage(msg, sender);
      case "autopause-ping": {
        const id = sender && sender.tab && sender.tab.id;
        if (id != null) focus.setInfo(id, { title: msg.title || "", url: msg.url || "" });
        scheduleState(true);
        return { ok: true };
      }
      case "autopause-resume-failed": {
        const id = sender && sender.tab && sender.tab.id;
        if (id != null) {
          const next = focus.failResume(id);
          await applyCommands(next);
        }
        return { ok: true };
      }
      case "autopause-status":
        return {
          ok: true,
          active: focus.activeId !== null,
          label: focus.activeLabel(browserInfo.name),
          browser: browserInfo.name,
        };
      default:
        return { ok: false };
    }
  })()
    .then((reply) => sendResponse(reply))
    .catch(() => sendResponse({ ok: false }));
  return true;
});

api.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  init().then(() => {
    if (changeInfo.status === "loading") {
      const commands = focus.onLoading(tabId);
      applyCommands(commands);
      return;
    }
    if (changeInfo.title || changeInfo.url || changeInfo.status === "complete") {
      focus.setInfo(tabId, { title: (tab && tab.title) || "", url: (tab && tab.url) || "" });
      if (focus.activeId === tabId) scheduleState(true);
    }
    if (changeInfo.mutedInfo && changeInfo.mutedInfo.muted === false) {
      const commands = focus.onUnmutedByUser(tabId);
      if (commands.length) applyCommands(commands);
    }
  });
});

api.tabs.onRemoved.addListener((tabId) => {
  init().then(() => {
    const commands = focus.onRemoved(tabId);
    applyCommands(commands);
  });
});

api.runtime.onStartup.addListener(() => {
  init().then(() => sendState(true));
});

api.runtime.onInstalled.addListener(() => {
  init().then(() => {
    sendState(true);
    queryExistingTabs();
  });
});

api.alarms.onAlarm.addListener((alarm) => {
  if (alarm && alarm.name === "autopause-heartbeat") {
    init().then(() => sendState(true));
  }
});

/** После установки/обновления расширения — узнать, что уже играет в открытых вкладках. */
async function queryExistingTabs() {
  try {
    const tabs = await api.tabs.query({});
    for (const tab of tabs) {
      if (!tab.id) continue;
      focus.setInfo(tab.id, { title: tab.title || "", url: tab.url || "" });
      try {
        const state = await api.tabs.sendMessage(tab.id, { type: "autopause-get-state" });
        if (state && typeof state.playing === "boolean" && state.playing) {
          const commands = focus.onPlaying(tab.id, { title: tab.title, url: tab.url }, true);
          await applyCommands(commands);
        }
      } catch (e) {}
    }
  } catch (e) {}
}

init();
