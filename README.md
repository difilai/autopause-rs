# AutoPause

**English** | [Русский](README.ru.md)

**AutoPause** is a lightweight Windows utility that pauses your music when another app starts making sound (a browser, a game, a call) and resumes it when things go quiet.

This is the Rust version: one small exe (~600 KB), no Python and no Electron. It uses about 3–4 MB of RAM in the background and barely touches the CPU. The settings format is compatible with the original Python version.

![Main window](docs/screenshot-main.png)

## Features

- Monitors sound from selected apps via WASAPI and highlights the app that is currently making sound.
- Pauses and resumes the selected music player. Music is paused only when the player is actually playing, and resumed after the monitored apps go quiet.
- 14 supported players: YouTube Music Desktop, Pear Desktop, Metrolist Desktop and ytm-rs (Aeri), plus Spotify, Yandex Music, Apple Music, VK Music, Deezer, TIDAL, Amazon Music, YouTube Music (th-ch), Spotube and psst.
- For Windows media apps you can choose how to pause: Windows media keys (SMTC) or muting the player's audio.
- Interface languages: Russian and English — switch with the RU / EN buttons in the footer of the Players page.
- The main window has everything at hand: the player picker, pause method, the "Monitoring" toggle, monitored programs, and poll / pause / resume delay fields (arrow buttons ±0.5 s, mouse wheel ±0.1 s), plus autostart.
- The gear button opens the "Players" reference page: a scrollable card list with phone availability, a link for each player, and an "About" block with a "Suggest an idea" button.
- Autostart with Windows, tray icon, single instance, dark interface.

![Players page](docs/screenshot-player.png)

## Players

| Player | Why choose it | Mobile | Official page |
| --- | --- | --- | --- |
| YouTube Music Desktop | The most features: plugins, themes, hotkeys, Discord, Last.fm and a Companion Server for third-party apps. | PC only | https://github.com/ytmdesktop/ytmdesktop |
| Pear Desktop | A rich set of built-in plugins: SponsorBlock, equalizer, track downloading, synced lyrics and many themes. | PC only | https://github.com/pear-devs/pear-desktop |
| Metrolist Desktop | A clean Material Design client without ads: the same player on your PC and phone. | Android and iOS | https://github.com/MetrolistGroup/Metrolist |
| ytm-rs (Aeri) | Written in Rust, no Electron: the lightest option, using far less memory and energy than browser-based clients. | PC only | https://github.com/grapedjuice/ytm-rs |
| Spotify | The most popular service. Spicetify and SpotX mods work as regular Spotify. | Android and iOS | https://www.spotify.com/download/windows/ |
| Yandex Music | Curated mixes, My Wave and favourite tracks. | Android and iOS | https://music.yandex.ru/ |
| Apple Music | Lossless, Spatial Audio and iPhone sync. | Android and iOS | https://music.apple.com/ |
| VK Music | Playlists, recommendations and podcasts. | Android and iOS | https://vk.com/music |
| Deezer | Over 120 million tracks, Flow and Hi-Fi. | Android and iOS | https://www.deezer.com/download |
| TIDAL | Hi-Fi and Hi-Res audio, curated editorial picks. | Android and iOS | https://tidal.com/download |
| Amazon Music | Prime library, podcasts and HD audio. | Android and iOS | https://music.amazon.com/ |
| YouTube Music (th-ch) | The original YouTube Music desktop client: plugins, themes and no ads. | PC only | https://github.com/th-ch/youtube-music |
| Spotube | Open-source Spotify client using YouTube audio: free and ad-free. | Android and iOS | https://github.com/KRTirtho/spotube |
| psst | A lightweight open-source Spotify client written in Rust. | PC only | https://github.com/jpochyla/psst |

Windows media apps are paused and resumed through Windows media controls (SMTC). If an app has no media session, AutoPause can mute its audio instead. Spicetify, SpotX and BlockTheSpot are modifications of the official Spotify app — choose Spotify to use them.

## Ideas and suggestions

Have an idea for a feature or a new player? [Submit an idea](https://github.com/difilai/autopause-rs/issues/new?template=idea.yml) — it opens a short issue form. You can write in English or Russian.

All suggestions are public in [Issues](https://github.com/difilai/autopause-rs/issues), where they can be discussed. The same form is available from the "Suggest an idea" ("Предложить идею") button at the bottom of the Players page in the app.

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
- `src/catalog.rs` — the player catalog: names, descriptions, app IDs and process names;
- `src/i18n.rs` — Russian / English interface strings and helpers;
- `src/config.rs` — settings;
- `src/autostart.rs` — registry;
- `src/sysutil.rs` — process priority and working-set trimming;
- `app.rc`, `build.rs`, `icon.ico` — application icon and Windows resources;
- `.github/ISSUE_TEMPLATE/` — issue forms for ideas and suggestions;
- `docs/` — screenshots.

## License

[MIT](LICENSE). Not affiliated with Google, YouTube or the listed players; all names and trademarks belong to their respective owners.
