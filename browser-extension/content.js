// AutoPause Browser Bridge — content script на каждой http(s)-странице.
// Сообщает о реально играющем видео/аудио и умеет поставить его на паузу /
// продолжить, не перезагружая страницу.

(() => {
  if (window.__autoPauseBridgeInstalled) return;
  window.__autoPauseBridgeInstalled = true;

  const api = globalThis.browser || globalThis.chrome;
  const pausedByUs = new Set();
  let lastPlaying = null;
  let reportTimer = null;

  function mediaElements() {
    return Array.from(document.querySelectorAll("video, audio"));
  }

  function hasActiveMedia() {
    return mediaElements().some(
      (el) =>
        !el.paused &&
        !el.ended &&
        el.readyState >= 2 &&
        !el.muted &&
        el.volume > 0
    );
  }

  function nowPlaying() {
    return mediaElements().filter((el) => !el.paused && !el.ended);
  }

  function send(message) {
    try {
      const p = api.runtime.sendMessage(message);
      if (p && p.catch) p.catch(() => {});
    } catch (e) {}
  }

  function report(force) {
    if (reportTimer) return;
    reportTimer = setTimeout(() => {
      reportTimer = null;
      const playing = hasActiveMedia();
      if (force || playing !== lastPlaying) {
        lastPlaying = playing;
        send({
          type: "autopause-media-state",
          playing,
          title: document.title,
          url: location.href,
        });
      }
    }, 90);
  }

  function pauseMedia() {
    const active = nowPlaying();
    if (!active.length) return false;
    for (const el of active) {
      pausedByUs.add(el);
      try {
        el.pause();
      } catch (e) {}
    }
    lastPlaying = false;
    report(true);
    return true;
  }

  function resumeMedia() {
    let any = false;
    for (const el of Array.from(pausedByUs)) {
      if (!el.isConnected) {
        pausedByUs.delete(el);
        continue;
      }
      try {
        const promise = el.play();
        any = true;
        if (promise && promise.then) {
          promise
            .then(() => report(true))
            .catch(() => send({ type: "autopause-resume-failed", url: location.href }));
        } else {
          setTimeout(() => report(true), 150);
        }
      } catch (e) {
        send({ type: "autopause-resume-failed", url: location.href });
      }
    }
    return any;
  }

  api.runtime.onMessage.addListener((msg, sender, sendResponse) => {
    if (!msg || typeof msg.type !== "string") return false;
    if (msg.type === "autopause-pause") {
      sendResponse({ ok: pauseMedia() });
      return false;
    }
    if (msg.type === "autopause-resume") {
      const ok = resumeMedia();
      sendResponse({ ok });
      return false;
    }
    if (msg.type === "autopause-get-state") {
      sendResponse({ ok: true, playing: hasActiveMedia() });
      return false;
    }
    return false;
  });

  const mediaEvents = [
    "play",
    "playing",
    "pause",
    "ended",
    "emptied",
    "volumechange",
    "loadedmetadata",
    "ratechange",
  ];
  for (const name of mediaEvents) {
    document.addEventListener(name, () => report(false), true);
  }

  // when the page is restored from the back/forward cache or becomes visible
  window.addEventListener("pageshow", () => report(true));
  document.addEventListener("visibilitychange", () => report(false));

  // Пульс держит service worker Chromium живым, пока открыта хотя бы одна страница.
  setInterval(() => {
    report(false);
    send({ type: "autopause-ping", title: document.title, url: location.href });
  }, 5000);
  setTimeout(() => report(true), 700);
  report(true);
})();
