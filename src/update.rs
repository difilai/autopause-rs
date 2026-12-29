//! Проверка обновлений на GitHub и быстрое самообновление.
//!
//! В фоне раз в несколько часов запрашиваем последний стабильный релиз. Если его
//! версия новее нашей — UI показывает маленькое окно «Обновить плеер». По нажатию
//! скачивается новый exe, старый процесс закрывается, а скачанный exe
//! (аргумент `--apply-update`) ждёт выхода старого, копирует себя на его место и
//! запускает уже новую версию с обычным `--window`.

use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::config::{self, APP_VERSION};

const DEFAULT_API_URL: &str =
    "https://api.github.com/repos/difilai/autopause-rs/releases/latest";
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Available,
    Downloading,
    Error,
}

#[derive(Clone)]
struct Release {
    version: String,
    url: String,
    size: u64,
    digest: Option<String>,
}

struct Inner {
    phase: Phase,
    latest: Option<Release>,
    error: Option<String>,
    dismissed: bool,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            latest: None,
            error: None,
            dismissed: false,
        }
    }
}

fn inner() -> &'static Mutex<Inner> {
    static INNER: OnceLock<Mutex<Inner>> = OnceLock::new();
    INNER.get_or_init(|| Mutex::new(Inner::default()))
}

#[derive(Clone)]
pub struct Snapshot {
    pub phase: Phase,
    pub latest: Option<String>,
    pub error: Option<String>,
    pub dismissed: bool,
}

pub fn snapshot() -> Snapshot {
    let guard = inner().lock().unwrap();
    Snapshot {
        phase: guard.phase,
        latest: guard.latest.as_ref().map(|r| r.version.clone()),
        error: guard.error.clone(),
        dismissed: guard.dismissed,
    }
}

pub fn dismiss() {
    if let Ok(mut g) = inner().lock() {
        g.dismissed = true;
    }
}

fn api_url() -> String {
    std::env::var("AUTOPAUSE_UPDATE_API").unwrap_or_else(|_| DEFAULT_API_URL.to_string())
}

fn normalize_version(tag: &str) -> String {
    tag.trim().trim_start_matches('v').trim().to_string()
}

fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let clean = normalize_version(v);
    let mut nums = clean
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<u64>().ok()
        });
    Some((nums.next()??, nums.next()??, nums.next()??))
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// ureq с фичей `native-tls` не включает TLS сам по себе — нужен явный connector.
/// На Windows native-tls использует SChannel и системное хранилище сертификатов.
fn http_agent(timeout: Duration) -> Result<ureq::Agent, String> {
    let connector = ureq::native_tls::TlsConnector::new().map_err(|e| format!("{e}"))?;
    Ok(ureq::AgentBuilder::new()
        .timeout(timeout)
        .tls_connector(Arc::new(connector))
        .build())
}

fn fetch_latest() -> Result<Release, String> {
    let agent = http_agent(Duration::from_secs(12))?;
    let response = agent
        .get(&api_url())
        .set("User-Agent", "AutoPause-Updater")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("{e}"))?;
    let json: Value = response.into_json().map_err(|e| format!("{e}"))?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "no tag_name".to_string())?;
    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "no assets".to_string())?;
    let exe = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|v| v.as_str())
                .map(|n| n.to_ascii_lowercase().ends_with(".exe"))
                .unwrap_or(false)
        })
        .ok_or_else(|| "no exe asset".to_string())?;
    let url = exe
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "no download url".to_string())?
        .to_string();
    let size = exe.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
    let digest = exe
        .get("digest")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    Ok(Release {
        version: normalize_version(tag),
        url,
        size,
        digest,
    })
}

/// Запускает фоновую проверку: сразу после старта и затем раз в 6 часов.
pub fn start_background_check() {
    std::thread::Builder::new()
        .name("autopause-update-check".into())
        .spawn(|| loop {
            match fetch_latest() {
                Ok(rel) if is_newer(&rel.version, APP_VERSION) => {
                    let mut notify = false;
                    if let Ok(mut g) = inner().lock() {
                        let new_version = g
                            .latest
                            .as_ref()
                            .map(|r| r.version.as_str() != rel.version.as_str())
                            .unwrap_or(true);
                        if new_version {
                            g.latest = Some(rel);
                            g.phase = Phase::Available;
                            g.error = None;
                            g.dismissed = false;
                            notify = true;
                        }
                    }
                    if notify {
                        crate::ui::notify_update_ready();
                    }
                }
                _ => {
                    // Сеть недоступна или релиз не новее — тихо ждём следующей попытки.
                    if let Ok(mut g) = inner().lock() {
                        if g.phase != Phase::Downloading && g.phase != Phase::Error {
                            g.phase = Phase::Idle;
                        }
                    }
                }
            }
            std::thread::sleep(CHECK_INTERVAL);
        })
        .ok();
}

/// Начинает загрузку обновления в фоне. Результат — либо запуск нового exe с
/// закрытием текущего, либо переход в Phase::Error с текстом ошибки.
pub fn start_download() {
    let rel = {
        let Ok(mut g) = inner().lock() else {
            return;
        };
        if g.phase == Phase::Downloading {
            return;
        }
        let Some(rel) = g.latest.clone() else {
            return;
        };
        g.phase = Phase::Downloading;
        g.error = None;
        rel
    };
    std::thread::Builder::new()
        .name("autopause-update-download".into())
        .spawn(move || {
            let result = download_and_verify(&rel).and_then(|path| launch_updater(&path));
            if let Err(message) = result {
                if let Ok(mut g) = inner().lock() {
                    g.phase = Phase::Error;
                    g.error = Some(message);
                }
            }
        })
        .ok();
}

fn download_to_bytes(url: &str) -> Result<Vec<u8>, String> {
    let agent = http_agent(Duration::from_secs(90))?;
    let response = agent
        .get(url)
        .set("User-Agent", "AutoPause-Updater")
        .call()
        .map_err(|e| format!("{e}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(80 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{e}"))?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn download_and_verify(rel: &Release) -> Result<PathBuf, String> {
    let bytes = download_to_bytes(&rel.url)?;
    if bytes.len() < 100 * 1024 {
        return Err("слишком маленький файл".to_string());
    }
    if &bytes[..2] != b"MZ" {
        return Err("это не exe".to_string());
    }
    if rel.size > 0 && bytes.len() as u64 != rel.size {
        return Err(format!(
            "размер не совпал ({} вместо {})",
            bytes.len(),
            rel.size
        ));
    }
    if let Some(digest) = &rel.digest {
        if let Some(expected) = digest.strip_prefix("sha256:") {
            let actual = hex(&Sha256::digest(&bytes));
            if !actual.eq_ignore_ascii_case(expected) {
                return Err("контрольная сумма не совпала".to_string());
            }
        }
    }
    let path = std::env::temp_dir().join(format!("autopause-update-{}.exe", rel.version));
    std::fs::write(&path, &bytes).map_err(|e| format!("{e}"))?;
    Ok(path)
}

fn launch_updater(path: &PathBuf) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("{e}"))?;
    let mut cmd = std::process::Command::new(path);
    cmd.arg("--apply-update")
        .arg(std::process::id().to_string())
        .arg(exe.as_os_str())
        .arg("--window");
    cmd.spawn().map_err(|e| format!("{e}"))?;
    crate::ui::request_quit_for_update();
    Ok(())
}

fn log_update_error(message: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(config::config_dir().join("update.log"))
    {
        use std::io::Write as _;
        let _ = writeln!(file, "{message}");
    }
}

/// Вызывается из main до создания окна: скачанный exe ждёт выхода старого
/// процесса, копирует себя поверх старого exe и запускает его с `--window`.
pub fn apply_update(old_pid: u32, target: &str, restart_args: &[String]) -> i32 {
    let _ = old_pid; // ждём не по PID, а повторными попытками скопировать файл
    let Ok(me) = std::env::current_exe() else {
        return 1;
    };
    let target = PathBuf::from(target);
    let mut copied = false;
    for _ in 0..80 {
        if std::fs::copy(&me, &target).is_ok() {
            copied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if !copied {
        log_update_error("apply-update: не удалось заменить exe");
        return 1;
    }
    let mut cmd = std::process::Command::new(&target);
    for arg in restart_args {
        cmd.arg(arg);
    }
    if cmd.spawn().is_ok() {
        0
    } else {
        log_update_error("apply-update: не удалось запустить новую версию");
        1
    }
}

/// Проверка без фонового потока — используется в тестах.
#[allow(dead_code)]
pub fn check_once() -> bool {
    match fetch_latest() {
        Ok(rel) if is_newer(&rel.version, APP_VERSION) => {
            if let Ok(mut g) = inner().lock() {
                g.latest = Some(rel);
                g.phase = Phase::Available;
                g.error = None;
            }
            true
        }
        _ => false,
    }
}
