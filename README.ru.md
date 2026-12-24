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

| Плеер | Почему выбрать | Телефон | Официальная страница |
| --- | --- | --- | --- |
| YouTube Music Desktop | Максимум возможностей: плагины, темы, горячие клавиши, Discord, Last.fm и Companion Server для сторонних приложений. | Только ПК | https://github.com/ytmdesktop/ytmdesktop |
| Pear Desktop | Богатые встроенные плагины: SponsorBlock, эквалайзер, скачивание треков, синхронизированные тексты и много тем. | Только ПК | https://github.com/pear-devs/pear-desktop |
| Metrolist Desktop | Красивый клиент в стиле Material Design без рекламы: один и тот же плеер на компьютере и телефоне. | Android и iOS | https://github.com/MetrolistGroup/Metrolist |
| ytm-rs (Aeri) | Написан на Rust, без Electron: самый лёгкий — в разы меньше памяти и энергии, чем у браузерных клиентов. | Только ПК | https://github.com/grapedjuice/ytm-rs |
| Spotify | Самый популярный сервис. Моды Spicetify и SpotX работают как обычный Spotify. | Android и iOS | https://www.spotify.com/download/windows/ |
| Яндекс Музыка | Подборки, «Моя волна» и любимые треки. | Android и iOS | https://music.yandex.ru/ |
| Apple Music | Lossless, Spatial Audio и синхронизация с iPhone. | Android и iOS | https://music.apple.com/ |
| VK Музыка | Плейлисты, рекомендации и подкасты. | Android и iOS | https://vk.com/music |
| Deezer | Более 120 миллионов треков, Flow и Hi-Fi. | Android и iOS | https://www.deezer.com/download |
| TIDAL | Hi-Fi и Hi-Res звук, редакционные подборки. | Android и iOS | https://tidal.com/download |
| Amazon Music | Prime-библиотека, подкасты и HD-звук. | Android и iOS | https://music.amazon.com/ |
| YouTube Music (th-ch) | Оригинальный клиент YouTube Music: плагины, темы и без рекламы. | Только ПК | https://github.com/th-ch/youtube-music |
| Spotube | Открытый клиент Spotify на аудио из YouTube: бесплатно и без рекламы. | Android и iOS | https://github.com/KRTirtho/spotube |
| psst | Лёгкий открытый Spotify-клиент на Rust. | Только ПК | https://github.com/jpochyla/psst |

Плееры, зарегистрированные в медиа-системе Windows, ставятся на паузу и возобновляются через неё (SMTC). Если медиа-сессии у приложения нет, AutoPause может приглушать его звук. Spicetify, SpotX и BlockTheSpot — это модификации официального Spotify, поэтому для них выбирайте Spotify.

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
