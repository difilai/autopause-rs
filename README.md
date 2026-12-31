# AutoPause

**English** | [Русский](README.ru.md)

**AutoPause** is a lightweight Windows utility that pauses your music when another app starts making sound (a browser, a game, a call) and resumes it when things go quiet.

This is the Rust version: one small exe (~0.8 MB), no Python and no Electron. It uses about 3–4 MB of RAM in the background and barely touches the CPU. The settings format is compatible with the original Python version.

![Main window](docs/screenshot-main.png)

## Features

- Monitors sound from selected apps via WASAPI and highlights the app that is currently making sound.
- Pauses and resumes the selected music player. Music is paused only when the player is actually playing, and resumed after the monitored apps go quiet.
- 14 supported players — see [Players](#players) below.
- **Browser tab audio focus:** a newly sounding tab pauses the previous one (YouTube → TikTok → back to YouTube → music). Requires the [browser extension](browser-extension/README.md).
- **"Music after a tab ends" toggle** on the Browser page: when enabled, music resumes immediately after the active tab ends, and previous tabs stay paused. Off by default.
- **Browser audio focus** — a card in settings (gear icon): detects installed browsers and opens the extension instructions in the browser you choose, even if another one is set as default.
- **Fast updates:** when a new release is published, a small "Update player" window offers a one-click update — download, close, replace the exe and reopen the new version.
- For Windows media apps you can choose how to pause: Windows media keys (SMTC) or muting the player's audio.
- Interface languages: Russian and English — switch with the RU / EN buttons in the footer of the Settings page.
- The main window has everything at hand: the player picker, pause method, the "Monitoring" toggle, monitored programs, and poll / pause / resume delay fields (arrow buttons ±0.5 s, mouse wheel ±0.1 s), plus autostart.
- The gear button opens the "Settings" page: on top is the "Browser audio focus" card, below it a scrollable list of player cards with descriptions, phone availability and links. At the bottom are "Project on GitHub" and "Suggest an idea".
- Autostart with Windows, tray icon, single instance, dark interface.

![Settings page](docs/screenshot-player.png)

![Browser page](docs/screenshot-browser.png)

## Players

| Players |
| --- |
| [YouTube Music Desktop](https://github.com/ytmdesktop/ytmdesktop) |
| [Pear Desktop](https://github.com/pear-devs/pear-desktop) |
| [Metrolist Desktop](https://github.com/MetrolistGroup/Metrolist) |
| [ytm-rs (Aeri)](https://github.com/grapedjuice/ytm-rs) |
| [Spotify](https://www.spotify.com/download/windows/) |
| [Yandex Music](https://music.yandex.ru/) |
| [Apple Music](https://music.apple.com/) |
| [VK Music](https://vk.com/music) |
| [Deezer](https://www.deezer.com/download) |
| [TIDAL](https://tidal.com/download) |
| [Amazon Music](https://music.amazon.com/) |
| [YouTube Music (th-ch)](https://github.com/th-ch/youtube-music) |
| [Spotube](https://github.com/KRTirtho/spotube) |
| [psst](https://github.com/jpochyla/psst) |

## Browser integration

The `browser-extension` extension makes tabs yield audio to each other: YouTube plays → TikTok starts → YouTube is paused; TikTok goes quiet → YouTube resumes; YouTube ends → music resumes. The extension keeps the tab stack itself and tells AutoPause only the result: "a browser tab is sounding" or "silence". The link is local (`127.0.0.1:48711`) and only works while AutoPause is running.

By default, when TikTok ends, YouTube resumes. The Browser page has a **"Music after a tab ends"** toggle (off by default): when enabled, ending the active tab resumes music immediately and parks previous tabs instead of returning to them.

To install, open AutoPause settings (gear icon) → the "Browser audio focus" card → "Open" next to a browser and follow the instructions on the page (RU / EN switch; English by default). The page also has a download button for the extension archive. Until the extension is published in stores it is loaded manually (developer mode; temporary add-on in Firefox). Chromium and Firefox packages live in `browser-extension/`.

The primary sound detector is HTML5 `<video>`/`<audio>` in the page. If a tab uses Web Audio, a cross-origin iframe or the content script cannot see the media, the fallback uses `tab.audible` (computed by the browser): the tab still joins the stack, and pausing for it is done by muting the tab. Your own manual pause or mute is respected.

## Ideas and suggestions

Have an idea for a feature or a new player? [Submit an idea](https://github.com/difilai/autopause-rs/issues/new?template=idea.yml) — it opens a short issue form. You can write in English or Russian.

All suggestions are public in [Issues](https://github.com/difilai/autopause-rs/issues), where they can be discussed. The same form is available from the "Suggest an idea" ("Предложить идею") button at the bottom of the Settings page in the app.

## Installation

1. Download `YTMD.AutoPause.exe` from [Releases](https://github.com/difilai/autopause-rs/releases).
2. Run the file. The app appears in the system tray; the window opens from the tray icon menu.
3. Optionally enable "Launch with Windows" ("Запускать вместе с Windows") on the main screen.

The exe is unsigned, so Windows SmartScreen may warn you on first launch — this is normal for open-source software without a code-signing certificate.

## Building

You need [Rust](https://rustup.rs/) and Visual Studio Build Tools with C++ (MSVC) and the Windows SDK.

```powershell
cargo build --release
```

The result is `target\release\autopause.exe`.

## Settings and data

- Settings: `%APPDATA%\YTMD AutoPause\config.json` (format compatible with the Python version).
- Autostart: a value named `YTMD AutoPause` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Error log (if something goes wrong): `%APPDATA%\YTMD AutoPause\crash.log`.
- Update log: `%APPDATA%\YTMD AutoPause\update.log`.
- Browser bridge: `127.0.0.1:48711`, local machine only.

## Project structure

- `src/main.rs` — startup, single instance, autostart;
- `src/ui.rs` — window, main page, Settings and Browser pages, update window, tray;
- `src/worker.rs` — monitoring loop and pause/resume logic;
- `src/audio.rs` — Windows audio sessions (WASAPI);
- `src/smtc.rs` — Windows media controls (SMTC);
- `src/players.rs` — player integrations;
- `src/browser.rs` — local bridge to the extension and installed-browser detection;
- `src/update.rs` — GitHub release check, download and self-replace with restart;
- `src/catalog.rs` — the player catalog: names, descriptions, app IDs and process names;
- `src/i18n.rs` — Russian / English interface strings and helpers;
- `src/config.rs` — settings;
- `src/autostart.rs` — registry;
- `src/sysutil.rs` — process priority and working-set trimming;
- `app.rc`, `build.rs`, `icon.ico` — application icon and Windows resources;
- `.github/ISSUE_TEMPLATE/` — issue forms for ideas and suggestions;
- `browser-extension/` — the Chromium/Firefox extension: tab stack, content script, popup;
- `docs/` — screenshots.

## License

[MIT](LICENSE). Not affiliated with Google, YouTube or the listed players; all names and trademarks belong to their respective owners.
