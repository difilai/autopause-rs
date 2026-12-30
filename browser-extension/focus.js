// Чистая логика «аудио-фокуса»: стек звучащих вкладок.
// Файл не использует API браузера — его можно проверять в Node.
//
// Правило: вкладка, которая только что зазвучала, становится главной.
// Предыдущая главная вкладка ставится на паузу и кладётся в стек.
// Когда главная затихает, из стека возвращается последняя приостановленная.
(function (root) {
  "use strict";

  class AutoPauseFocus {
    constructor() {
      this.activeId = null;
      this.suspended = [];
      this.tabs = new Map();
    }

    ensure(id, info) {
      let t = this.tabs.get(id);
      if (!t) {
        t = { id, title: "", url: "", state: "idle", mutedByUs: false };
        this.tabs.set(id, t);
      }
      if (info) {
        if (typeof info.title === "string" && info.title) t.title = info.title.slice(0, 120);
        if (typeof info.url === "string" && info.url) t.url = info.url.slice(0, 300);
      }
      return t;
    }

    setInfo(id, info) {
      return this.ensure(id, info);
    }

    activeTab() {
      return this.activeId === null ? null : this.tabs.get(this.activeId) || null;
    }

    activeLabel(browserName) {
      const t = this.activeTab();
      if (!t) return "";
      const title = (t.title || "Browser").replace(/\s+/g, " ").trim();
      return browserName ? title + " — " + browserName : title;
    }

    /**
     * playing=true, когда на вкладке реально играет видео/аудио.
     * userIntent=false — вкладка зазвучала сама, без действия пользователя
     * (например, сайт возобновил воспроизведение при потере фокуса окном).
     */
    onPlaying(id, info, playing, userIntent = true) {
      const t = this.ensure(id, info);
      if (!playing) {
        if (t.state === "suspended") return []; // это наша же пауза — не считаем её «концом»
        if (this.activeId === id) {
          t.state = "idle";
          this.activeId = null;
          return this.restoreNext();
        }
        return [];
      }

      if (this.activeId === id) {
        t.state = "active";
        return [];
      }
      if (t.mutedByUs) return []; // просто продолжилось приглушённое нами — не трогаем

      // Пользователь сам вернул приостановленную вкладку — уважаем его выбор.
      if (this.suspended.includes(id)) {
        if (!userIntent) return [];
        this.suspended = this.suspended.filter((x) => x !== id);
      }
      const commands = [];
      if (this.activeId !== null) {
        const prev = this.ensure(this.activeId, null);
        if (prev.id !== id) {
          prev.state = "suspended";
          this.suspended.push(prev.id);
          commands.push({ cmd: "pause", tabId: prev.id });
        }
      }
      t.state = "active";
      this.activeId = id;
      return commands;
    }

    restoreNext() {
      while (this.suspended.length) {
        const id = this.suspended.pop();
        const t = this.tabs.get(id);
        if (!t) continue;
        t.state = "active";
        this.activeId = id;
        return [{ cmd: "resume", tabId: id }];
      }
      this.activeId = null;
      return [];
    }

    failResume(id) {
      if (this.activeId !== id) return [];
      const t = this.tabs.get(id);
      if (t) t.state = "idle";
      this.activeId = null;
      return this.restoreNext();
    }

    onRemoved(id) {
      const t = this.tabs.get(id);
      if (!t) return [];
      this.tabs.delete(id);
      if (this.activeId === id) {
        this.activeId = null;
        return this.restoreNext();
      }
      this.suspended = this.suspended.filter((x) => x !== id);
      return [];
    }

    /** Вкладка перезагружается/переходит на другой адрес: её пауза больше не актуальна. */
    onLoading(id) {
      const t = this.tabs.get(id);
      if (!t) return [];
      this.tabs.delete(id);
      if (this.activeId === id) {
        this.activeId = null;
        return this.restoreNext();
      }
      this.suspended = this.suspended.filter((x) => x !== id);
      return [];
    }

    markMutedByUs(id, muted) {
      const t = this.ensure(id, null);
      t.mutedByUs = !!muted;
      return t;
    }

    /** Пользователь сам снял приглушение вкладки — считаем, что он её вернул. */
    onUnmutedByUser(id) {
      const t = this.tabs.get(id);
      if (!t || !t.mutedByUs) return [];
      t.mutedByUs = false;
      return this.onPlaying(id, t, true);
    }

    serialize() {
      return {
        activeId: this.activeId,
        suspended: this.suspended.slice(),
        tabs: Array.from(this.tabs.values()).map((t) => ({
          id: t.id,
          title: t.title,
          url: t.url,
          state: t.state,
          mutedByUs: !!t.mutedByUs,
        })),
      };
    }

    restore(data) {
      this.activeId = data && data.activeId != null ? data.activeId : null;
      this.suspended = data && Array.isArray(data.suspended) ? data.suspended.slice() : [];
      this.tabs = new Map();
      if (data && Array.isArray(data.tabs)) {
        for (const t of data.tabs) {
          this.tabs.set(t.id, {
            id: t.id,
            title: t.title || "",
            url: t.url || "",
            state: t.state || "idle",
            mutedByUs: !!t.mutedByUs,
          });
        }
      }
    }
  }

  root.AutoPauseFocus = AutoPauseFocus;
  if (typeof module !== "undefined" && module.exports) module.exports = AutoPauseFocus;
})(typeof globalThis !== "undefined" ? globalThis : this);
