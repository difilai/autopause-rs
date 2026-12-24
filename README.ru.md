# AutoPause

[English](README.md) | **Русский**

**AutoPause** — лёгкая утилита для Windows, которая ставит музыку на паузу, когда в другой программе (браузер, игра, звонок) появляется звук, и возобновляет её после тишины.

Это версия на Rust: один небольшой exe (~600 КБ), без Python и Electron. В фоне занимает около 3–4 МБ памяти и почти не нагружает процессор. Формат настроек совместим с исходной Python-версией.

![Главное окно](docs/screenshot-main.png)

## Возможности

- Слежение за звуком выбранных программ через WASAPI; в списке видно, какая программа сейчас звучит.
- Пауза и автоматическое продолжение выбранного плеера. Музыка ставится на паузу, только если плеер действительно играет; после тишины воспроизведение возобновляется.
- 14 плееров: YouTube Music Desktop, Pear Desktop, Metrolist Desktop и ytm-rs (Aeri), а также Spotify, Яндекс Музыка, Apple Music, VK Музыка, Deezer, TIDAL, Amazon Music, YouTube Music (th-ch), Spotube и psst.
- У плееров с медиа-сессией Windows можно выбрать способ: пауза через медиа-кнопки Windows (SMTC) или приглушение звука процесса.
- Язык интерфейса: русский и английский — переключается кнопками RU / EN внизу страницы «Плееры».
- На главном экране — всё для работы: выбор плеера, способ, «Слежение», список программ, задержки проверки/паузы/продолжения (стрелки ±0,5 с, колесо мыши ±0,1 с) и автозапуск.
- Кнопка-шестерёнка открывает справочник «Плееры»: прокручиваемый список карточек с описанием каждого плеера, пометкой о телефоне и ссылкой, а также «О программе». Внизу есть кнопки «Проект на GitHub» и «Предложить идею».
- Автозапуск вместе с Windows, значок в трее, один экземпляр программы, тёмный интерфейс.

![Страница «Плееры»](docs/screenshot-player.png)

## Плееры

| Плееры |
| --- |
| [YouTube Music Desktop](https://github.com/ytmdesktop/ytmdesktop) |
| [Pear Desktop](https://github.com/pear-devs/pear-desktop) |
| [Metrolist Desktop](https://github.com/MetrolistGroup/Metrolist) |
| [ytm-rs (Aeri)](https://github.com/grapedjuice/ytm-rs) |
| [Spotify](https://www.spotify.com/download/windows/) |
| [Яндекс Музыка](https://music.yandex.ru/) |
| [Apple Music](https://music.apple.com/) |
| [VK Музыка](https://vk.com/music) |
| [Deezer](https://www.deezer.com/download) |
| [TIDAL](https://tidal.com/download) |
| [Amazon Music](https://music.amazon.com/) |
| [YouTube Music (th-ch)](https://github.com/th-ch/youtube-music) |
| [Spotube](https://github.com/KRTirtho/spotube) |
| [psst](https://github.com/jpochyla/psst) |

## Идеи и предложения

Есть идея, что улучшить, или какой плеер добавить? [Предложить идею](https://github.com/difilai/autopause-rs/issues/new?template=idea.yml) — откроется короткая форма в Issues. Писать можно по-русски или по-английски.

Все идеи открыты в [Issues](https://github.com/difilai/autopause-rs/issues), там же их можно обсудить. Та же форма доступна по кнопке «Предложить идею» внизу страницы «Плееры» в приложении.

## Установка

1. Скачайте `YTMD.AutoPause.exe` со страницы [Releases](https://github.com/difilai/autopause-rs/releases).
2. Запустите файл. Приложение появится в системном трее; окно открывается из меню значка.
3. При желании включите «Запускать вместе с Windows» на главном экране.

Exe не подписан, поэтому Windows SmartScreen может предупредить при первом запуске — это обычное дело для программ с открытым исходным кодом без цифровой подписи.

## Сборка

Нужны [Rust](https://rustup.rs/) и Visual Studio Build Tools с C++ (MSVC) и Windows SDK.

```powershell
cargo build --release
```

Готовый файл: `target\release\autopause.exe`.

## Настройки и данные

- Настройки: `%APPDATA%\YTMD AutoPause\config.json` (формат совместим с Python-версией).
- Автозапуск: значение `YTMD AutoPause` в `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Лог ошибок (если случится): `%APPDATA%\YTMD AutoPause\crash.log`.

## Структура

- `src/main.rs` — запуск, один экземпляр, автозапуск;
- `src/ui.rs` — окно, главная страница, страница «Плееры», трей;
- `src/worker.rs` — цикл слежения и пауза/продолжение;
- `src/audio.rs` — сессии звука Windows (WASAPI);
- `src/smtc.rs` — медиа-кнопки Windows (SMTC);
- `src/players.rs` — работа с плеерами;
- `src/catalog.rs` — каталог плееров: названия, описания, app ID и имена процессов;
- `src/i18n.rs` — русские и английские строки интерфейса;
- `src/config.rs` — настройки;
- `src/autostart.rs` — реестр;
- `src/sysutil.rs` — приоритет процесса и очистка рабочего набора;
- `app.rc`, `build.rs`, `icon.ico` — иконка exe;
- `.github/ISSUE_TEMPLATE/` — формы для идей и предложений;
- `docs/` — скриншоты.

## Лицензия

[MIT](LICENSE). Проект не связан с Google, YouTube и перечисленными плеерами; названия и товарные знаки принадлежат их владельцам.
