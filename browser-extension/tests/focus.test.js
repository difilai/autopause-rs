// Простые проверки логики стека вкладок (без браузера): node tests/focus.test.js
const assert = require("assert");
const Focus = require("../focus.js");
const names = (cmds) => cmds.map((c) => c.cmd + ":" + c.tabId).join(",");

// 1. YouTube → TikTok → обратно YouTube → тишина.
let f = new Focus();
assert.strictEqual(names(f.onPlaying(1, { title: "YouTube" }, true)), "");
assert.strictEqual(f.activeId, 1);
assert.strictEqual(names(f.onPlaying(2, { title: "TikTok" }, true)), "pause:1");
assert.strictEqual(f.activeId, 2);
assert.deepStrictEqual(f.suspended, [1]);
// Событие pause от нашей же паузы YouTube не должно восприниматься как конец.
assert.strictEqual(names(f.onPlaying(1, { title: "YouTube" }, false)), "");
assert.strictEqual(f.activeId, 2);
assert.strictEqual(names(f.onPlaying(2, { title: "TikTok" }, false)), "resume:1");
assert.strictEqual(f.activeId, 1);
assert.strictEqual(names(f.onPlaying(1, { title: "YouTube" }, false)), "");
assert.strictEqual(f.activeId, null);
assert.strictEqual(f.activeLabel("Edge"), "");

// 2. Пользователь сам вернул приостановленную вкладку — она снова главная.
f = new Focus();
f.onPlaying(1, { title: "YouTube" }, true);
f.onPlaying(2, { title: "TikTok" }, true);
assert.strictEqual(names(f.onPlaying(1, { title: "YouTube" }, true)), "pause:2");
assert.strictEqual(f.activeId, 1);
assert.deepStrictEqual(f.suspended, [2]);

// 3. Закрытие вкладок: активной — возвращает предыдущую; приостановленной — убирает из стека.
f = new Focus();
f.onPlaying(1, { title: "A" }, true);
f.onPlaying(2, { title: "B" }, true);
assert.strictEqual(names(f.onRemoved(2)), "resume:1");
assert.strictEqual(f.activeId, 1);
assert.strictEqual(names(f.onRemoved(1)), "");
assert.strictEqual(f.activeId, null);

// 4. Если не удалось продолжить вкладку — возвращаем следующую из стека.
f = new Focus();
f.onPlaying(1, { title: "A" }, true);
f.onPlaying(2, { title: "B" }, true);
assert.strictEqual(names(f.failResume(2)), "resume:1");
assert.strictEqual(f.activeId, 1);

// 5. Состояние переживает перезапуск service worker.
f = new Focus();
f.onPlaying(1, { title: "A" }, true);
f.onPlaying(2, { title: "B" }, true);
const g = new Focus();
g.restore(f.serialize());
assert.strictEqual(g.activeId, 2);
assert.deepStrictEqual(g.suspended, [1]);
assert.strictEqual(g.activeLabel("Edge"), "B — Edge");

// 6. Приглушённая вкладка (fallback) не считается зазвучавшей, пока пользователь не снимет mute.
f = new Focus();
f.onPlaying(1, { title: "A" }, true);
f.onPlaying(2, { title: "B" }, true);
f.markMutedByUs(1, true);
assert.strictEqual(names(f.onPlaying(1, { title: "A" }, true)), "");
assert.strictEqual(f.activeId, 2);
assert.strictEqual(names(f.onUnmutedByUser(1)), "pause:2");
assert.strictEqual(f.activeId, 1);

// 7. Перезагрузка активной вкладки: она считается затихшей и возвращает предыдущую.
f = new Focus();
f.onPlaying(1, { title: "A" }, true);
f.onPlaying(2, { title: "B" }, true);
assert.strictEqual(names(f.onLoading(2)), "resume:1");
assert.strictEqual(f.activeId, 1);

// 8. Авто-возобновление приостановленной вкладки, когда её окно не в фокусе,
// не должно делать её главной (Twitch так делает при переключении окон).
f = new Focus();
f.onPlaying(1, { title: "Twitch" }, true);
f.onPlaying(2, { title: "YouTube" }, true);
assert.strictEqual(names(f.onPlaying(1, { title: "Twitch" }, true, false)), "");
assert.strictEqual(f.activeId, 2);
assert.deepStrictEqual(f.suspended, [1]);

// 9. Пользователь сам вернул вкладку в активном окне — переключаемся на неё.
f = new Focus();
f.onPlaying(1, { title: "Twitch" }, true);
f.onPlaying(2, { title: "YouTube" }, true);
assert.strictEqual(names(f.onPlaying(1, { title: "Twitch" }, true, true)), "pause:2");
assert.strictEqual(f.activeId, 1);

// 10. Режим «после вкладки сразу музыка»: YouTube паркуется, после TikTok музыка.
f = new Focus();
f.setDirectResume(true);
f.onPlaying(1, { title: "YouTube" }, true);
f.onPlaying(2, { title: "TikTok" }, true);
assert.deepStrictEqual(f.suspended, []);
assert.deepStrictEqual(f.parked, [1]);
assert.strictEqual(names(f.onPlaying(2, { title: "TikTok" }, false)), "");
assert.strictEqual(f.activeId, null);
assert.strictEqual(f.tabs.get(1).state, "suspended");
assert.deepStrictEqual(f.parked, [1]);

// 11. Припаркованную вкладку можно вернуть вручную.
f = new Focus();
f.setDirectResume(true);
f.onPlaying(1, { title: "YouTube" }, true);
f.onPlaying(2, { title: "TikTok" }, true);
f.onPlaying(2, { title: "TikTok" }, false);
assert.strictEqual(names(f.onPlaying(1, { title: "YouTube" }, true, true)), "");
assert.strictEqual(f.activeId, 1);
assert.deepStrictEqual(f.parked, []);

// 12. Выключение режима возвращает обычный стек для текущей активной вкладки.
f = new Focus();
f.setDirectResume(true);
f.onPlaying(1, { title: "YouTube" }, true);
f.onPlaying(2, { title: "TikTok" }, true);
assert.strictEqual(f.setDirectResume(false), true);
assert.deepStrictEqual(f.parked, []);
assert.deepStrictEqual(f.suspended, [1]);
assert.strictEqual(names(f.onPlaying(2, { title: "TikTok" }, false)), "resume:1");
assert.strictEqual(f.activeId, 1);

// 13. Включение режима убирает старый стек из автоматического возврата.
f = new Focus();
f.onPlaying(1, { title: "YouTube" }, true);
f.onPlaying(2, { title: "TikTok" }, true);
assert.strictEqual(f.setDirectResume(true), true);
assert.deepStrictEqual(f.suspended, []);
assert.deepStrictEqual(f.parked, [1]);
assert.strictEqual(names(f.onPlaying(2, { title: "TikTok" }, false)), "");
assert.strictEqual(f.activeId, null);

// 14. Припаркованные вкладки переживают перезапуск фоновой части.
f = new Focus();
f.setDirectResume(true);
f.onPlaying(1, { title: "YouTube" }, true);
f.onPlaying(2, { title: "TikTok" }, true);
const h = new Focus();
h.restore(f.serialize());
assert.strictEqual(h.directResume, true);
assert.strictEqual(h.activeId, 2);
assert.deepStrictEqual(h.parked, [1]);
assert.strictEqual(h.tabs.get(1).state, "suspended");

console.log("focus.test.js: all 14 scenarios passed");
