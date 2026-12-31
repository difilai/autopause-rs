//! Мост между AutoPause и браузерным расширением, плюс поиск установленных браузеров.
//!
//! Расширение само реализует стек звучащих вкладок (кто зазвучал последним — тот
//! главный) и посылает сюда единственный итог: «в браузере сейчас есть звук» или
//! «тишина». AutoPause считает это дополнительным источником звука наряду с
//! программами из списка. HTTP-сервер слушает только 127.0.0.1.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::i18n::Lang;

pub const BRIDGE_PORT: u16 = 48711;
pub const BRIDGE_URL: &str = "http://127.0.0.1:48711";
pub const EXTENSION_DIR_URL: &str = "https://github.com/difilai/autopause-rs/tree/main/browser-extension";

/// Активное состояние расширения считаем живым, только если оно обновлялось недавно.
const ACTIVE_FRESH: Duration = Duration::from_secs(15);
/// Для галочки «подключено» в интерфейсе достаточно более редкого пульса.
const CONNECTED_FRESH: Duration = Duration::from_secs(120);
/// Настройка «после вкладки сразу возвращать музыку» (без стека вкладок).
static DIRECT_RESUME: AtomicBool = AtomicBool::new(false);

pub fn set_direct_resume(enabled: bool) {
    DIRECT_RESUME.store(enabled, Ordering::Relaxed);
}

pub fn direct_resume() -> bool {
    DIRECT_RESUME.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BrowserFamily {
    Chromium,
    Firefox,
}

#[derive(Clone)]
pub struct InstalledBrowser {
    pub key: &'static str,
    pub label_ru: &'static str,
    pub label_en: &'static str,
    pub exe: PathBuf,
    pub family: BrowserFamily,
}

impl InstalledBrowser {
    pub fn label(&self, lang: Lang) -> &'static str {
        if lang == Lang::En {
            self.label_en
        } else {
            self.label_ru
        }
    }

    pub fn is_connected(&self) -> bool {
        is_connected(self.key)
    }

    /// Локальная страница-инструкция. Открываем её именно в выбранном браузере,
    /// поэтому «браузер по умолчанию» (например, Firefox) не мешает открыть Chrome.
    pub fn help_url(&self, lang: Lang) -> String {
        format!(
            "{BRIDGE_URL}/extension?browser={}&lang={}",
            self.key,
            lang.code()
        )
    }
}

struct Client {
    browser_key: String,
    browser_name: String,
    active: bool,
    label: String,
    extension_version: String,
    last_seen: Instant,
}

#[derive(Default)]
struct State {
    clients: HashMap<String, Client>,
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::default()))
}

fn fresh(client: &Client, max_age: Duration) -> bool {
    client.last_seen.elapsed() <= max_age
}

pub fn active_label() -> Option<String> {
    let guard = state().lock().ok()?;
    let mut labels: Vec<String> = guard
        .clients
        .values()
        .filter(|c| c.active && fresh(c, ACTIVE_FRESH) && !c.label.is_empty())
        .map(|c| c.label.clone())
        .collect();
    labels.sort();
    if labels.is_empty() {
        None
    } else {
        Some(labels.join(", "))
    }
}

pub fn any_active() -> bool {
    active_label().is_some()
}

pub fn connected_keys() -> Vec<String> {
    let Some(guard) = state().lock().ok() else {
        return Vec::new();
    };
    let mut keys: Vec<String> = guard
        .clients
        .values()
        .filter(|c| fresh(c, CONNECTED_FRESH))
        .map(|c| c.browser_key.clone())
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

pub fn is_connected(key: &str) -> bool {
    let Some(guard) = state().lock().ok() else {
        return false;
    };
    guard
        .clients
        .values()
        .any(|c| c.browser_key == key && fresh(c, CONNECTED_FRESH))
}

pub fn any_connected() -> bool {
    let Some(guard) = state().lock().ok() else {
        return false;
    };
    guard
        .clients
        .values()
        .any(|c| fresh(c, CONNECTED_FRESH))
}

/// Запускает локальный HTTP-мост. Ошибка (например, порт занят) не должна ронять
/// приложение — просто не будет браузерной интеграции в этом запуске.
pub fn start() {
    std::thread::Builder::new()
        .name("autopause-browser-bridge".into())
        .spawn(|| {
            let listener = match TcpListener::bind(("127.0.0.1", BRIDGE_PORT)) {
                Ok(l) => l,
                Err(_) => return,
            };
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let _ = handle_connection(stream);
                });
            }
        })
        .ok();
}

fn find_subslice(data: &[u8], needle: &[u8]) -> Option<usize> {
    data.windows(needle.len()).position(|w| w == needle)
}

fn handle_connection(mut stream: TcpStream) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > 256 * 1024 {
            return Ok(());
        }
        match stream.read(&mut tmp) {
            Ok(0) => return Ok(()),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => return Ok(()),
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request = lines.next().unwrap_or("").to_string();
    let mut req_parts = request.split_whitespace();
    let method = req_parts.next().unwrap_or("").to_string();
    let path = req_parts.next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    let mut origin = String::new();
    let mut has_header = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let n = name.trim().to_ascii_lowercase();
            let v = value.trim();
            match n.as_str() {
                "content-length" => content_length = v.parse().unwrap_or(0),
                "origin" => origin = v.to_string(),
                "x-autopause" => has_header = true,
                _ => {}
            }
        }
    }
    if method == "POST" && content_length > 128 * 1024 {
        return respond(&mut stream, 413, "text/plain; charset=utf-8", "too large");
    }
    while buf.len() < header_end + content_length {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => break,
        }
    }
    let body = &buf[header_end..buf.len().min(header_end + content_length)];

    if method == "OPTIONS" {
        return respond(&mut stream, 204, "text/plain; charset=utf-8", "");
    }
    let path_only = path.split('?').next().unwrap_or("/");
    match (method.as_str(), path_only) {
        ("GET", "/health") => respond(&mut stream, 200, "text/plain; charset=utf-8", "ok"),
        ("GET", "/v1/status") => {
            let json = status_json();
            respond(&mut stream, 200, "application/json; charset=utf-8", &json)
        }
        ("GET", "/v1/settings") => {
            let json = format!(r#"{{"direct_resume":{}}}"#, direct_resume());
            respond(&mut stream, 200, "application/json; charset=utf-8", &json)
        }
        ("GET", "/extension") => {
            let query = path.split_once('?').map(|x| x.1).unwrap_or("");
            let browser: String = query_value(query, "browser")
                .unwrap_or_default()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .take(20)
                .collect();
            // Если параметр языка не передан — страница на английском.
            let lang = if query_value(query, "lang").as_deref() == Some("ru") {
                "ru"
            } else {
                "en"
            };
            let html = extension_page(&browser, lang);
            respond(&mut stream, 200, "text/html; charset=utf-8", &html)
        }
        ("POST", "/v1/tab-state") => {
            if !has_header || !extension_origin(&origin) {
                return respond(&mut stream, 403, "text/plain; charset=utf-8", "forbidden");
            }
            if let Ok(json) = serde_json::from_slice::<serde_json::Value>(body) {
                let client_id = json
                    .get("client_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(80)
                    .collect::<String>();
                if !client_id.is_empty() {
                    let active = json.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
                    let browser_key = json
                        .get("browser")
                        .and_then(|v| v.as_str())
                        .unwrap_or("browser")
                        .chars()
                        .take(32)
                        .collect();
                    let browser_name = json
                        .get("browser_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Browser")
                        .chars()
                        .take(32)
                        .collect();
                    let label = json
                        .get("label")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .chars()
                        .take(120)
                        .collect();
                    let extension_version = json
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .chars()
                        .take(20)
                        .collect();
                    if let Ok(mut guard) = state().lock() {
                        guard.clients.insert(
                            client_id,
                            Client {
                                browser_key,
                                browser_name,
                                active,
                                label,
                                extension_version,
                                last_seen: Instant::now(),
                            },
                        );
                    }
                }
            }
            respond(
                &mut stream,
                200,
                "application/json",
                r#"{"ok":true,"heartbeat_ms":2000}"#,
            )
        }
        _ => respond(&mut stream, 404, "text/plain; charset=utf-8", "not found"),
    }
}

fn extension_origin(origin: &str) -> bool {
    // Сервис-воркер Chromium может не присылать Origin; в этом случае требуется
    // наш собственный заголовок X-AutoPause, который нельзя поставить с чужой страницы
    // без CORS-preflight. Поэтому origin проверяем только если он есть.
    if origin.is_empty() {
        return true;
    }
    origin.starts_with("chrome-extension://") || origin.starts_with("moz-extension://")
}

/// Диагностика для страницы расширения/тестов: кто подключён и что звучит.
pub fn status_json() -> String {
    let Some(guard) = state().lock().ok() else {
        return r#"{"connected":[],"active":false,"label":""}"#.to_string();
    };
    let mut browsers: Vec<serde_json::Value> = Vec::new();
    for c in guard.clients.values() {
        if !fresh(c, CONNECTED_FRESH) {
            continue;
        }
        browsers.push(serde_json::json!({
            "browser": c.browser_key,
            "browser_name": c.browser_name,
            "active": c.active && fresh(c, ACTIVE_FRESH),
            "label": c.label,
            "version": c.extension_version,
        }));
    }
    let active = browsers
        .iter()
        .any(|b| b.get("active").and_then(|v| v.as_bool()).unwrap_or(false));
    drop(guard);
    serde_json::json!({
        "connected": browsers,
        "active": active,
        "label": active_label().unwrap_or_default(),
        "direct_resume": direct_resume(),
    })
    .to_string()
}

fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            Some(v.replace("%20", " ").replace("+", " "))
        } else {
            None
        }
    })
}

fn respond(stream: &mut TcpStream, status: u16, content_type: &str, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "OK",
    };
    let bytes = body.as_bytes();
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type, x-autopause\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\n\r\n",
        bytes.len()
    );
    stream.write_all(head.as_bytes())?;
    if status != 204 {
        stream.write_all(bytes)?;
    }
    stream.flush()
}

fn extension_page(browser: &str, lang: &str) -> String {
    let ru = lang == "ru";
    let name = match browser {
        "chrome" => "Google Chrome",
        "msedge" => "Microsoft Edge",
        "firefox" => "Mozilla Firefox",
        "brave" => "Brave",
        "opera" => "Opera",
        "vivaldi" => "Vivaldi",
        "yandex" => "Яндекс Браузер",
        _ => "",
    };
    let is_firefox = browser == "firefox";
    let zip = if is_firefox {
        "autopause-extension-firefox.zip"
    } else {
        "autopause-extension-chromium.zip"
    };
    let title = if ru {
        "AutoPause — подключение браузера"
    } else {
        "AutoPause — browser connection"
    };
    let heading = if ru {
        "Расширение AutoPause Bridge"
    } else {
        "AutoPause Bridge extension"
    };
    let lead = if ru {
        format!(
            "Эта страница открыта в <b>{}</b>. Расширение добавляет вкладкам аудио-фокус: YouTube → TikTok → обратно YouTube → музыка. Работает со всеми сайтами, где играет обычное видео или аудио.",
            if name.is_empty() { "вашем браузере" } else { name }
        )
    } else {
        format!(
            "This page was opened in <b>{}</b>. The extension adds audio focus to browser tabs: YouTube → TikTok → back to YouTube → music. It works on every site that plays ordinary HTML5 video or audio.",
            if name.is_empty() { "your browser" } else { name }
        )
    };
    let cta = if ru {
        if is_firefox {
            "Скачать расширение для Firefox"
        } else if name.is_empty() {
            "Скачать расширение"
        } else {
            "Скачать расширение для этого браузера"
        }
    } else if is_firefox {
        "Download the Firefox extension"
    } else if name.is_empty() {
        "Download the extension"
    } else {
        "Download the extension for this browser"
    };
    let steps = if ru {
        if is_firefox {
            format!(
                r#"<div class="box"><b>Как установить (один раз):</b>
<ol><li>Нажмите кнопку выше — скачается <code>{zip}</code>. Распакуйте архив в отдельную папку.</li>
<li>Откройте <code>about:debugging#/runtime/this-firefox</code>, нажмите <b>«Загрузить временное дополнение»</b> и выберите <code>manifest.json</code> из этой папки.</li>
<li>Вернитесь в AutoPause → «Браузер». Напротив Firefox появится зелёная надпись <b>«Расширение подключено»</b>.</li></ol>
<p class="muted">Временное дополнение работает до закрытия Firefox; для постоянной установки нужна публикация в addons.mozilla.org.</p></div>"#,
            )
        } else {
            format!(
                r#"<div class="box"><b>Как установить (один раз):</b>
<ol><li>Нажмите кнопку выше — скачается <code>{zip}</code>. Распакуйте архив в отдельную папку.</li>
<li>Откройте страницу расширений: <code>chrome://extensions</code> (в Edge — <code>edge://extensions</code>), включите <b>«Режим разработчика»</b>, нажмите <b>«Загрузить распакованное расширение»</b> и выберите эту папку.</li>
<li>Вернитесь в AutoPause → «Браузер». Напротив браузера появится зелёная надпись <b>«Расширение подключено»</b>.</li></ol>
<p class="muted">Если расширение уже установлено и подключено — просто закройте эту вкладку и вернитесь в AutoPause.</p></div>"#,
            )
        }
    } else if is_firefox {
        format!(
            r#"<div class="box"><b>How to install (once):</b>
<ol><li>Click the button above to download <code>{zip}</code>. Unpack it into a folder.</li>
<li>Open <code>about:debugging#/runtime/this-firefox</code>, click <b>“Load Temporary Add-on…”</b> and choose <code>manifest.json</code> in that folder.</li>
<li>Return to AutoPause → “Browser”. Firefox will show the green <b>“Extension connected”</b> status.</li></ol>
<p class="muted">A temporary add-on lives until Firefox closes; permanent installation requires publishing on addons.mozilla.org.</p></div>"#,
        )
    } else {
        format!(
            r#"<div class="box"><b>How to install (once):</b>
<ol><li>Click the button above to download <code>{zip}</code>. Unpack it into a folder.</li>
<li>Open <code>chrome://extensions</code> (in Edge: <code>edge://extensions</code>), enable <b>Developer mode</b>, click <b>“Load unpacked”</b> and choose that folder.</li>
<li>Return to AutoPause → “Browser”. The browser will show the green <b>“Extension connected”</b> status.</li></ol>
<p class="muted">If the extension is already installed and connected, just close this tab and return to AutoPause.</p></div>"#,
        )
    };
    let class_ru = if ru { "active" } else { "" };
    let class_en = if ru { "" } else { "active" };
    let switch = format!(
        r#"<div class="lang"><a class="{class_ru}" href="?browser={browser}&amp;lang=ru" title="Русский">RU</a><a class="{class_en}" href="?browser={browser}&amp;lang=en" title="English">EN</a></div>"#
    );
    let button = format!(
        r#"<p class="cta"><a class="btn" href="https://github.com/difilai/autopause-rs/releases/latest/download/{zip}">{cta}</a></p>"#
    );
    let foot = if ru {
        r#"<p class="muted">Связь идёт только по адресу 127.0.0.1:48711, пока запущен AutoPause. Никакие данные не уходят в интернет. Исходники: <a href="https://github.com/difilai/autopause-rs/tree/main/browser-extension">browser-extension</a>.</p>"#
    } else {
        r#"<p class="muted">The link goes only to 127.0.0.1:48711 while AutoPause is running. No data leaves your computer. Sources: <a href="https://github.com/difilai/autopause-rs/tree/main/browser-extension">browser-extension</a>.</p>"#
    };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title><style>
body{{font:16px/1.5 "Segoe UI",system-ui,sans-serif;background:#141212;color:#f1ecec;max-width:760px;margin:0 auto;padding:34px 24px 50px}}
h1{{font-size:28px;margin:32px 0 8px;color:#f1ecec}}h3{{margin:24px 0 8px}}
a{{color:#9fa0ff}}.muted{{color:#9f9595;font-size:14px}}
code{{background:#252020;padding:2px 6px;border-radius:5px;white-space:nowrap}}
.lang{{text-align:right;font-size:15px}}.lang a{{margin-left:14px;text-decoration:none;color:#9f9595}}.lang a.active{{color:#84dc3d;font-weight:700}}
.cta{{margin:26px 0 18px}}.btn{{display:inline-block;background:#84dc3d;color:#151212!important;font-weight:700;font-size:17px;text-decoration:none;padding:13px 22px;border-radius:8px}}
.btn:hover{{background:#9be75b}}.box{{background:#1b1818;border:1px solid #33302c;border-radius:10px;padding:16px 22px 14px}}
li{{margin:8px 0}} h1 span{{color:#84dc3d}}
</style></head><body>{switch}<h1><span>●</span> {heading}</h1><p>{lead}</p>{button}{steps}<hr style="border:0;border-top:1px solid #33302c;margin:24px 0">{foot}</body></html>"#
    )
}

// ------------------------------------------------------------------ установленные браузеры

struct Candidate {
    key: &'static str,
    label_ru: &'static str,
    label_en: &'static str,
    family: BrowserFamily,
    exe: &'static str,
    paths: &'static [&'static str],
}

const CANDIDATES: &[Candidate] = &[
    Candidate {
        key: "chrome",
        label_ru: "Google Chrome",
        label_en: "Google Chrome",
        family: BrowserFamily::Chromium,
        exe: "chrome.exe",
        paths: &[
            r"%PROGRAMFILES%\Google\Chrome\Application\chrome.exe",
            r"%PROGRAMFILES(X86)%\Google\Chrome\Application\chrome.exe",
            r"%LOCALAPPDATA%\Google\Chrome\Application\chrome.exe",
        ],
    },
    Candidate {
        key: "msedge",
        label_ru: "Microsoft Edge",
        label_en: "Microsoft Edge",
        family: BrowserFamily::Chromium,
        exe: "msedge.exe",
        paths: &[
            r"%PROGRAMFILES(X86)%\Microsoft\Edge\Application\msedge.exe",
            r"%PROGRAMFILES%\Microsoft\Edge\Application\msedge.exe",
        ],
    },
    Candidate {
        key: "firefox",
        label_ru: "Mozilla Firefox",
        label_en: "Mozilla Firefox",
        family: BrowserFamily::Firefox,
        exe: "firefox.exe",
        paths: &[
            r"%PROGRAMFILES%\Mozilla Firefox\firefox.exe",
            r"%PROGRAMFILES(X86)%\Mozilla Firefox\firefox.exe",
        ],
    },
    Candidate {
        key: "brave",
        label_ru: "Brave",
        label_en: "Brave",
        family: BrowserFamily::Chromium,
        exe: "brave.exe",
        paths: &[
            r"%PROGRAMFILES%\BraveSoftware\Brave-Browser\Application\brave.exe",
            r"%LOCALAPPDATA%\BraveSoftware\Brave-Browser\Application\brave.exe",
        ],
    },
    Candidate {
        key: "opera",
        label_ru: "Opera",
        label_en: "Opera",
        family: BrowserFamily::Chromium,
        exe: "opera.exe",
        paths: &[
            r"%LOCALAPPDATA%\Programs\Opera\opera.exe",
            r"%PROGRAMFILES%\Opera\opera.exe",
        ],
    },
    Candidate {
        key: "vivaldi",
        label_ru: "Vivaldi",
        label_en: "Vivaldi",
        family: BrowserFamily::Chromium,
        exe: "vivaldi.exe",
        paths: &[
            r"%LOCALAPPDATA%\Vivaldi\Application\vivaldi.exe",
            r"%PROGRAMFILES%\Vivaldi\Application\vivaldi.exe",
        ],
    },
    Candidate {
        key: "yandex",
        label_ru: "Яндекс Браузер",
        label_en: "Yandex Browser",
        family: BrowserFamily::Chromium,
        exe: "browser.exe",
        paths: &[
            r"%LOCALAPPDATA%\Yandex\YandexBrowser\Application\browser.exe",
            r"%PROGRAMFILES%\Yandex\YandexBrowser\Application\browser.exe",
            r"%PROGRAMFILES(X86)%\Yandex\YandexBrowser\Application\browser.exe",
        ],
    },
];

fn expand(path: &str) -> Option<PathBuf> {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        let var = &after[..end];
        let value = std::env::var(var).ok()?;
        out.push_str(&value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(PathBuf::from(out))
}

fn from_registry(exe: &str) -> Option<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    let keys = [
        format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}"),
        format!(r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\{exe}"),
    ];
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let base = RegKey::predef(root);
        for key in &keys {
            if let Ok(sub) = base.open_subkey_with_flags(key, KEY_READ) {
                if let Ok(value) = sub.get_value::<String, _>("") {
                    let cleaned = value.trim().trim_matches('"').trim();
                    let p = PathBuf::from(cleaned);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

pub fn detect_browsers() -> Vec<InstalledBrowser> {
    let mut out = Vec::new();
    for c in CANDIDATES {
        let found = from_registry(c.exe).or_else(|| {
            c.paths
                .iter()
                .filter_map(|p| expand(p))
                .find(|p| p.is_file())
        });
        if let Some(exe) = found {
            out.push(InstalledBrowser {
                key: c.key,
                label_ru: c.label_ru,
                label_en: c.label_en,
                exe,
                family: c.family,
            });
        }
    }
    out
}

pub fn open_in_browser(browser: &InstalledBrowser, url: &str) -> Result<(), String> {
    std::process::Command::new(&browser.exe)
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
