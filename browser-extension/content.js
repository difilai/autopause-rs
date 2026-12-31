// AutoPause Browser Bridge — content script на каждой http(s)-странице.
// Сообщает о реально играющем видео/аудио и умеет поставить его на паузу /
// продолжить, не перезагружая страницу.

(() => {
  if (window.__autoPauseBridgeInstalled) return;
  window.__autoPauseBridgeInstalled = true;

  const api = globalThis.browser || globalThis.chrome;
  const pausedByUs = new Set();
  // Twitch сам снимает обычную паузу при потере фокуса окном. Для него
  // используем «мягкую паузу»: playbackRate=0 и volume=0, без события pause.
  // Идея подсмотрена у NDevTK/AutoPause (MIT).
  const softPaused = new Map();
  const rateGuarded = new WeakSet();
  const softPauseSite = /(^|\.)twitch\.tv$/i.test(location.hostname);
  const SOFT_PAUSE_EVENT = "autopause-extension-softpause";
  const SOFT_RESUME_EVENT = "autopause-extension-softresume";
  let softPauseRequested = false;
  let lastPlaying = null;
  let reportTimer = null;
  let mediaCache = [];
  let lastMediaScan = 0;

  function shadowRootOf(el) {
    try {
      if ("openOrClosedShadowRoot" in el) return el.openOrClosedShadowRoot;
      if (api.dom && typeof api.dom.openOrClosedShadowRoot === "function") {
        return api.dom.openOrClosedShadowRoot(el);
      }
      if (el.shadowRoot) return el.shadowRoot;
    } catch (e) {}
    return null;
  }

  function collectMedia(root, out, seenRoots) {
    if (!root || seenRoots.has(root)) return;
    seenRoots.add(root);
    try {
      out.push(...root.querySelectorAll("video, audio"));
    } catch (e) {}
    let nodes = [];
    try {
      nodes = root.querySelectorAll("*");
    } catch (e) {}
    for (const el of nodes) {
      const shadow = shadowRootOf(el);
      if (shadow) collectMedia(shadow, out, seenRoots);
    }
  }

  function mediaElements(force) {
    const now = Date.now();
    if (!force && now - lastMediaScan < 500) return mediaCache;
    lastMediaScan = now;
    const out = [];
    collectMedia(document, out, new Set());
    mediaCache = out;
    return mediaCache;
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

  function nowPlaying(force) {
    return mediaElements(force).filter(
      (el) => !el.paused && !el.ended && !el.muted && el.volume > 0
    );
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

  function guardRateChange(el) {
    if (rateGuarded.has(el)) return;
    rateGuarded.add(el);
    el.addEventListener(
      "ratechange",
      (event) => {
        if (softPaused.has(el) && el.playbackRate === 0) event.stopPropagation();
      },
      true
    );
  }

  function pauseMedia() {
    if (softPauseSite) softPauseRequested = true;
    const active = nowPlaying(true);
    if (!active.length) {
      if (softPauseSite) {
        try {
          document.dispatchEvent(
            new CustomEvent(SOFT_PAUSE_EVENT, { bubbles: true, composed: true })
          );
        } catch (e) {}
        return true;
      }
      return softPaused.size > 0 || pausedByUs.size > 0;
    }
    if (softPauseSite) {
      // Сначала запоминаем элементы, потом включаем замок страницы: иначе он
      // успевает обнулить громкость, и сканирование уже не видит видео.
      for (const el of active) {
        guardRateChange(el);
        if (!softPaused.has(el)) {
          softPaused.set(el, { volume: el.volume, playbackRate: el.playbackRate });
        }
      }
      try {
        document.dispatchEvent(
          new CustomEvent(SOFT_PAUSE_EVENT, { bubbles: true, composed: true })
        );
      } catch (e) {}
      for (const el of active) {
        try {
          el.playbackRate = 0;
          el.volume = 0;
        } catch (e) {
          softPaused.delete(el);
          pausedByUs.add(el);
          try {
            el.pause();
          } catch (e2) {}
        }
      }
    } else {
      for (const el of active) {
        pausedByUs.add(el);
        try {
          el.pause();
        } catch (e) {}
      }
    }
    lastPlaying = false;
    report(true);
    return true;
  }

  function resumeMedia() {
    const wasRequested = softPauseRequested;
    softPauseRequested = false;
    let any = false;
    for (const el of Array.from(softPaused.keys())) {
      const data = softPaused.get(el);
      softPaused.delete(el);
      if (!el.isConnected) continue;
      try {
        el.playbackRate = data.playbackRate;
        el.volume = data.volume;
        any = true;
        if (el.paused) {
          const promise = el.play();
          if (promise && promise.then) {
            promise.catch(() => send({ type: "autopause-resume-failed", url: location.href }));
          }
        }
      } catch (e) {
        send({ type: "autopause-resume-failed", url: location.href });
      }
    }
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
    try {
      document.dispatchEvent(
        new CustomEvent(SOFT_RESUME_EVENT, { bubbles: true, composed: true })
      );
    } catch (e) {}
    if (any || wasRequested) report(true);
    return any || wasRequested;
  }

  function enforceSoftPause() {
    if (!softPauseSite || !softPauseRequested) return;
    let changed = false;
    for (const [el] of softPaused) {
      if (!el.isConnected) continue;
      try {
        if (el.playbackRate !== 0) el.playbackRate = 0;
        if (el.volume !== 0) el.volume = 0;
      } catch (e) {}
    }
    for (const el of nowPlaying(true)) {
      if (softPaused.has(el)) continue;
      guardRateChange(el);
      softPaused.set(el, { volume: el.volume, playbackRate: el.playbackRate });
      try {
        el.playbackRate = 0;
        el.volume = 0;
        changed = true;
      } catch (e) {
        softPaused.delete(el);
        pausedByUs.add(el);
        try {
          el.pause();
        } catch (e2) {}
      }
    }
    if (changed) {
      lastPlaying = false;
      report(true);
    }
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
      sendResponse({
        ok: true,
        playing: hasActiveMedia(),
        softPaused: softPaused.size > 0,
        resumable: softPaused.size > 0 || pausedByUs.size > 0,
      });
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

  // Twitch умеет сбрасывать скорость воспроизведения. Пока вкладка
  // приостановлена нами, не даём сайту вернуть скорость и громкость.
  window.addEventListener(
    "ratechange",
    (event) => {
      const el = event.target;
      if (!el || !softPaused.has(el)) return;
      event.stopImmediatePropagation();
      if (el.playbackRate !== 0) {
        try {
          el.playbackRate = 0;
        } catch (e) {}
      }
    },
    true
  );
  window.addEventListener(
    "volumechange",
    (event) => {
      const el = event.target;
      if (!el || !softPaused.has(el)) return;
      event.stopImmediatePropagation();
      if (el.volume !== 0) {
        try {
          el.volume = 0;
        } catch (e) {}
      }
    },
    true
  );

  // when the page is restored from the back/forward cache or becomes visible
  window.addEventListener("pageshow", () => report(true));
  document.addEventListener("visibilitychange", () => report(false));

  // Пульс держит service worker Chromium живым, пока открыта хотя бы одна страница.
  setInterval(() => {
    enforceSoftPause();
    report(false);
  }, 1500);

  setInterval(() => {
    send({ type: "autopause-ping", title: document.title, url: location.href });
  }, 5000);
  setTimeout(() => report(true), 700);
  report(true);
})();
