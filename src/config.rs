use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::catalog;

pub const APP_NAME: &str = "YTMD AutoPause";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn default_true() -> bool {
    true
}
fn default_poll() -> f64 {
    0.5
}
fn default_pause_delay() -> f64 {
    1.0
}
fn default_resume_delay() -> f64 {
    2.5
}
fn default_player() -> String {
    "ytmd".to_string()
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_NAME)
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct YtmdCfg {
    pub port: u16,
    pub token: String,
}
impl Default for YtmdCfg {
    fn default() -> Self {
        Self {
            port: 9863,
            token: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PearCfg {
    pub port: u16,
    pub token: String,
    pub noauth: bool,
}
impl Default for PearCfg {
    fn default() -> Self {
        Self {
            port: 26538,
            token: String::new(),
            noauth: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SmtcCfg {
    pub ready: bool,
    pub method: String,
    pub app_id: String,
    pub process: String,
    pub resolved: String,
}
impl Default for SmtcCfg {
    fn default() -> Self {
        Self {
            ready: false,
            method: "auto".to_string(),
            app_id: String::new(),
            process: String::new(),
            resolved: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Players {
    pub ytmd: YtmdCfg,
    pub pear: PearCfg,
    pub metrolist: SmtcCfg,
    pub ytmrs: SmtcCfg,
    /// Настройки остальных SMTC-плееров хранятся по ключу из каталога.
    #[serde(flatten)]
    pub extra: BTreeMap<String, SmtcCfg>,
}
impl Players {
    pub fn new() -> Self {
        let mut p = Players::default();
        p.fill_defaults();
        p
    }

    pub fn smtc_cfg(&self, key: &str) -> Option<&SmtcCfg> {
        match key {
            "metrolist" => Some(&self.metrolist),
            "ytmrs" => Some(&self.ytmrs),
            _ if catalog::by_key(key).map(|d| d.is_smtc()).unwrap_or(false) => self.extra.get(key),
            _ => None,
        }
    }

    pub fn smtc_cfg_mut(&mut self, key: &str) -> Option<&mut SmtcCfg> {
        match key {
            "metrolist" => Some(&mut self.metrolist),
            "ytmrs" => Some(&mut self.ytmrs),
            _ if catalog::by_key(key).map(|d| d.is_smtc()).unwrap_or(false) => {
                Some(self.extra.entry(key.to_string()).or_default())
            }
            _ => None,
        }
    }

    /// Подставить параметры поиска для всех SMTC-плееров и починить пустые поля.
    pub fn fill_defaults(&mut self) {
        for def in catalog::PLAYERS.iter().filter(|d| d.is_smtc()) {
            let Some(cfg) = self.smtc_cfg_mut(def.key) else {
                continue;
            };
            if cfg.app_id.is_empty() {
                cfg.app_id = def.app_id.to_string();
            }
            if cfg.process.is_empty() {
                cfg.process = def.process.to_string();
            }
            if !["auto", "pause", "mute"].contains(&cfg.method.as_str()) {
                cfg.method = "auto".to_string();
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub player: String,
    /// Язык интерфейса: "ru" или "en".
    pub language: String,
    pub monitored: Vec<String>,
    pub enabled: bool,
    pub autostart: bool,
    pub poll: f64,
    pub pause_delay: f64,
    pub resume_delay: f64,
    /// После окончания вкладки сразу возвращать музыку, не возвращая предыдущую вкладку.
    pub browser_direct_resume: bool,
    pub players: Players,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            player: default_player(),
            language: "ru".to_string(),
            monitored: Vec::new(),
            enabled: true,
            autostart: true,
            poll: default_poll(),
            pause_delay: default_pause_delay(),
            resume_delay: default_resume_delay(),
            browser_direct_resume: false,
            players: Players::new(),
        }
    }
}

impl Config {
    pub fn validate(&mut self) {
        if !catalog::PLAYERS.iter().any(|d| d.key == self.player) {
            self.player = "ytmd".to_string();
        }
        if self.language != "ru" && self.language != "en" {
            self.language = "ru".to_string();
        }
        self.poll = clampf(self.poll, 0.2, 5.0, default_poll());
        self.pause_delay = clampf(self.pause_delay, 0.0, 10.0, default_pause_delay());
        self.resume_delay = clampf(self.resume_delay, 0.0, 30.0, default_resume_delay());
        self.players.fill_defaults();
    }
}

fn clampf(value: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(lo, hi)
    }
}

pub fn load() -> Config {
    let mut cfg = match fs::read_to_string(config_path()) {
        Ok(text) => serde_json::from_str::<Config>(&text).unwrap_or_else(|_| Config::default()),
        Err(_) => Config::default(),
    };
    // перенос старых настроек: token и port лежали в корне файла
    cfg.validate();
    cfg
}

pub fn save(cfg: &Config) -> std::io::Result<()> {
    fs::create_dir_all(config_dir())?;
    let path = config_path();
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(cfg).unwrap_or_else(|_| "{}".to_string());
    fs::write(&tmp, text)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

/// как parse_num в исходном скрипте: запятая как разделитель, кламп в диапазон
pub fn parse_num(text: &str, default: f64, lo: f64, hi: f64) -> f64 {
    match text.trim().replace(',', ".").parse::<f64>() {
        Ok(v) => (v.clamp(lo, hi) * 100.0).round() / 100.0,
        Err(_) => default,
    }
}
