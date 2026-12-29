(() => {
  const el = document.getElementById("status");
  const api = globalThis.browser || globalThis.chrome;
  api.runtime.sendMessage({ type: "autopause-status" }).then((reply) => {
    if (!reply || !reply.ok) {
      el.textContent = "Фоновая часть расширения не отвечает.";
      return;
    }
    el.textContent = reply.active
      ? "Сейчас главная вкладка:\n" + reply.label
      : "Звучащих вкладок нет.\nМузыка играет как обычно.";
    if (reply.active) el.className = "ok";
  }).catch(() => {
    el.textContent = "Фоновая часть расширения не отвечает.";
  });
})();
