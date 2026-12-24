# AutoPause

**English** | [Русский](README.ru.md)

**AutoPause** is a lightweight Windows utility that pauses your music when another app starts making sound (a browser, a game, a call) and resumes it when things go quiet.

This is the Rust version: one small exe (~600 KB), no Python and no Electron. It uses about 3–4 MB of RAM in the background and barely touches the CPU. The settings format is compatible with the original Python version.

![Main window](docs/screenshot-main.png)

## Features

- Monitors sound from selected apps via WASAPI and highlights the app that is currently making sound.
- Pauses and resumes the selected music player. Music is paused only when the player is actually playing, and resumed after the monitored apps go quiet.
- Four supported players: YouTube Music Desktop, Pear Desktop, Metrolist and ytm-rs (now called Aeri).
- For Metrolist and ytm-rs you can choose how to pause: Windows media keys (SMTC) or muting the player's audio.
- The main window has everything at hand: the player picker, pause method, the "Monitoring" toggle, monitored programs, and poll / pause / resume delay fields (arrow buttons ±0.5 s, mouse wheel ±0.1 s), plus autostart.
- The gear button opens the "Players" reference page: a card for each player, phone availability, a GitHub link, and an "About" block with a "Suggest an idea" button.
- Autostart with Windows, tray icon, single instance, dark interface. The app interface is currently in Russian.

![Players page](docs/screenshot-player.png)

## Players

| Player | Why choose it | Mobile | Official page |
| --- | --- | --- | --- |
| YouTube Music Desktop | The most features: plugins, themes, hotkeys, Discord, Last.fm and a Companion Server for third-party apps. | PC only | https://github.com/ytmdesktop/ytmdesktop |
| Pear Desktop | A rich set of built-in plugins: SponsorBlock, equalizer, track downloading, synced lyrics and many themes. | PC only | https://github.com/pear-devs/pear-desktop |
| Metrolist | A clean Material Design client without ads: the same player on your PC and phone. | Android and iOS | https://github.com/MetrolistGroup/Metrolist |
| ytm-rs (Aeri) | Written in Rust, no Electron: the lightest option, using far less memory and energy than browser-based clients. | PC only | https://github.com/grapedjuice/ytm-rs |

## Ideas and suggestions

Have an idea for a feature or a new player? [Submit an idea](https://github.com/difilai/autopause-rs/issues/new?template=idea.yml) — it opens a short issue form. You can write in English or Russian.

All suggestions are public in [Issues](https://github.com/difilai/autopause-rs/issues), where they can be discussed. The same form is available from the "Предложить идею" button at the bottom of the "Плееры" page in the app.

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

## Project structure

- `src/main.rs` — startup, single instance, autostart;
- `src/ui.rs` — window, main page, settings page, tray;
- `src/worker.rs` — monitoring loop and pause/resume logic;
- `src/audio.rs` — Windows audio sessions (WASAPI);
- `src/smtc.rs` — Windows media controls (SMTC);
- `src/players.rs` — player integrations;
- `src/config.rs` — settings;
- `src/autostart.rs` — registry;
- `src/sysutil.rs` — process priority and working-set trimming;
- `app.rc`, `build.rs`, `icon.ico` — application icon and Windows resources;
- `.github/ISSUE_TEMPLATE/` — issue forms for ideas and suggestions;
- `docs/` — screenshots.

## License

[MIT](LICENSE). Not affiliated with Google, YouTube or the listed players; all names and trademarks belong to their respective owners.
