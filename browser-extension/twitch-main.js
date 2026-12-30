// AutoPause Browser Bridge — page-world helper for Twitch.
// Twitch periodically resets playbackRate and seeks to live. While the
// isolated-world content script has soft-paused this tab, block all attempts
// to restore a non-zero playback rate or volume, or change currentTime.
(() => {
  "use strict";
  if (window.__autoPauseTwitchLock) return;
  window.__autoPauseTwitchLock = true;

  const rateDesc = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "playbackRate");
  const volumeDesc = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "volume");
  const timeDesc = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "currentTime");
  const nativeFastSeek = HTMLMediaElement.prototype.fastSeek;
  if (!rateDesc || !volumeDesc || !timeDesc) return;

  let softPaused = false;
  const locked = new WeakMap();
  const lockedSet = new Set();

  // Page-level guard for elements without their own playbackRate override.
  Object.defineProperty(HTMLMediaElement.prototype, "playbackRate", {
    configurable: true,
    enumerable: rateDesc.enumerable,
    get() {
      return rateDesc.get.call(this);
    },
    set(value) {
      if (softPaused && value !== 0) return;
      rateDesc.set.call(this, value);
    },
  });
  Object.defineProperty(HTMLMediaElement.prototype, "volume", {
    configurable: true,
    enumerable: volumeDesc.enumerable,
    get() {
      return volumeDesc.get.call(this);
    },
    set(value) {
      if (softPaused && value !== 0) return;
      volumeDesc.set.call(this, value);
    },
  });
  Object.defineProperty(HTMLMediaElement.prototype, "currentTime", {
    configurable: true,
    enumerable: timeDesc.enumerable,
    get() {
      return timeDesc.get.call(this);
    },
    set(value) {
      if (softPaused) return;
      timeDesc.set.call(this, value);
    },
  });
  if (typeof nativeFastSeek === "function") {
    HTMLMediaElement.prototype.fastSeek = function (value) {
      if (softPaused) return;
      return nativeFastSeek.call(this, value);
    };
  }

  function collect(root, out, seen) {
    if (!root || seen.has(root)) return;
    seen.add(root);
    try {
      out.push(...root.querySelectorAll("video, audio"));
    } catch (e) {}
    let nodes = [];
    try {
      nodes = root.querySelectorAll("*");
    } catch (e) {}
    for (const el of nodes) {
      if (el.shadowRoot) collect(el.shadowRoot, out, seen);
    }
  }

  function mediaElements() {
    const out = [];
    collect(document, out, new Set());
    return out;
  }

  function lock(el) {
    if (!(el instanceof HTMLMediaElement) || locked.has(el)) return;
    const ownRate = Object.getOwnPropertyDescriptor(el, "playbackRate");
    const ownVolume = Object.getOwnPropertyDescriptor(el, "volume");
    const ownTime = Object.getOwnPropertyDescriptor(el, "currentTime");
    const rate = rateDesc.get.call(el);
    const volume = volumeDesc.get.call(el);
    locked.set(el, { rate, volume, ownRate, ownVolume, ownTime });
    lockedSet.add(el);
    Object.defineProperty(el, "playbackRate", {
      configurable: true,
      enumerable: true,
      get() {
        return rateDesc.get.call(el);
      },
      set(value) {
        if (softPaused && value !== 0) return;
        rateDesc.set.call(el, value);
      },
    });
    Object.defineProperty(el, "volume", {
      configurable: true,
      enumerable: true,
      get() {
        return volumeDesc.get.call(el);
      },
      set(value) {
        if (softPaused && value !== 0) return;
        volumeDesc.set.call(el, value);
      },
    });
    Object.defineProperty(el, "currentTime", {
      configurable: true,
      enumerable: true,
      get() {
        return timeDesc.get.call(el);
      },
      set(value) {
        if (softPaused) return;
        timeDesc.set.call(el, value);
      },
    });
    rateDesc.set.call(el, 0);
    volumeDesc.set.call(el, 0);
  }

  function unlock(el) {
    const data = locked.get(el);
    if (!data) return;
    locked.delete(el);
    lockedSet.delete(el);
    try {
      delete el.playbackRate;
    } catch (e) {}
    try {
      delete el.volume;
    } catch (e) {}
    try {
      delete el.currentTime;
    } catch (e) {}
    try {
      if (data.ownRate) Object.defineProperty(el, "playbackRate", data.ownRate);
    } catch (e) {}
    try {
      if (data.ownVolume) Object.defineProperty(el, "volume", data.ownVolume);
    } catch (e) {}
    try {
      if (data.ownTime) Object.defineProperty(el, "currentTime", data.ownTime);
    } catch (e) {}
    try {
      rateDesc.set.call(el, data.rate);
    } catch (e) {}
    try {
      volumeDesc.set.call(el, data.volume);
    } catch (e) {}
  }

  function scan() {
    if (!softPaused) return;
    for (const el of mediaElements()) lock(el);
  }

  window.addEventListener(
    "autopause-extension-softpause",
    () => {
      softPaused = true;
      scan();
    },
    true
  );
  window.addEventListener(
    "autopause-extension-softresume",
    () => {
      if (!softPaused) return;
      softPaused = false;
      for (const el of Array.from(lockedSet)) unlock(el);
    },
    true
  );
  window.addEventListener(
    "play",
    (event) => {
      if (softPaused && event.target instanceof HTMLMediaElement) lock(event.target);
    },
    true
  );
  setInterval(scan, 500);
})();
