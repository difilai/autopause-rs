//! Плееры и их API — порт Python-версии (YTMD, Pear, Metrolist, ytm-rs).

use crate::audio;
use crate::catalog::{self, PlayerDef};
use crate::config::{Config, PearCfg, SmtcCfg, YtmdCfg};
use crate::i18n::{pick, Lang};
use crate::smtc;
use serde_json::{json, Value};
use std::time::Duration;

const APP_ID: &str = "ytmdautopausegui";

fn http(
    method: &str,
    url: &str,
    headers: &[(&str, String)],
    body: Option<&Value>,
    timeout_secs: u64,
) -> Result<(u16, Option<Value>), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .build();
    let mut req = if method == "POST" {
        agent.post(url)
    } else {
        agent.get(url)
    };
    for (name, value) in headers {
        req = req.set(name, value);
    }
    let result = match body {
        Some(body) => req.send_json(body),
        None if method == "POST" => req.send_string(""),
        None => req.call(),
    };
    match result {
        Ok(resp) => {
            let status = resp.status() as u16;
            let text = resp.into_string().unwrap_or_default();
            let parsed = serde_json::from_str::<Value>(&text).ok();
            Ok((status, parsed))
        }
        Err(ureq::Error::Status(code, _)) => Ok((code as u16, None)),
        Err(error) => Err(error.to_string()),
    }
}

fn track_playing(js: &Value) -> bool {
    let state = js
        .get("player")
        .and_then(|player| player.get("trackState"));
    match state {
        None | Some(Value::Null) => true,
        Some(value) => value
            .as_i64()
            .map(|n| n == 1 || n == 2)
            .unwrap_or(true),
    }
}

// ===================== YouTube Music Desktop (ytmd) =====================
pub struct Ytmd {
    pub cfg: YtmdCfg,
}

impl Ytmd {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/api/v1{}", self.cfg.port, path)
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        if self.cfg.token.is_empty() {
            Vec::new()
        } else {
            vec![("Authorization", self.cfg.token.clone())]
        }
    }

    pub fn is_playing(&self) -> bool {
        match http("GET", &self.url("/state"), &self.headers(), None, 5) {
            Ok((200, Some(js))) => track_playing(&js),
            _ => false,
        }
    }

    fn command(&self, command: &str) {
        let _ = http(
            "POST",
            &self.url("/command"),
            &self.headers(),
            Some(&json!({ "command": command })),
            5,
        );
    }

    pub fn pause(&self) {
        self.command("pause");
    }

    pub fn play(&self) {
        self.command("play");
    }

    pub fn check(&self, lang: Lang) -> String {
        match http("GET", &self.url("/state"), &self.headers(), None, 5) {
            Ok((401 | 403, _)) => pick(
                lang,
                "Нет доступа. Нажмите «Подключить» заново.",
                "No access. Click “Connect” again.",
            )
            .to_string(),
            Ok((status, Some(js))) if status == 200 => {
                let playing = track_playing(&js);
                let state = if playing {
                    pick(lang, "играет.", "is playing.")
                } else {
                    pick(lang, "на паузе.", "is paused.")
                };
                format!(
                    "{} {state}",
                    pick(lang, "Связь есть: музыка", "Connection OK: music")
                )
            }
            Ok((status, _)) => {
                if lang == Lang::En {
                    format!("The app responded with error {status}.")
                } else {
                    format!("Приложение ответило ошибкой {status}.")
                }
            }
            Err(_) => pick(
                lang,
                "Нет связи. Запущено ли приложение и включён ли Companion server?",
                "No connection. Is the app running and the Companion server enabled?",
            )
            .to_string(),
        }
    }

    pub fn connect(&mut self, say: &dyn Fn(&str), lang: Lang) -> Result<(), String> {
        say(pick(
            lang,
            "Включите «Enable companion authorization» в приложении...",
            "Turn on “Enable companion authorization” in the app...",
        ));
        let app = json!({
            "appId": APP_ID,
            "appName": "YTMD AutoPause",
            "appVersion": "1.4.0",
        });
        let (status, body) = http(
            "POST",
            &self.url("/auth/requestcode"),
            &[],
            Some(&app),
            40,
        )
        .map_err(|_| {
            pick(
                lang,
                "Нет связи. Запущено ли приложение и включён ли Companion server?",
                "No connection. Is the app running and the Companion server enabled?",
            )
            .to_string()
        })?;
        let code = body.as_ref().and_then(|js| js.get("code")).cloned();
        let Some(code) = code else {
            return Err(if lang == Lang::En {
                format!("Could not get a code (response {status}).")
            } else {
                format!("Не удалось получить код (ответ {status}).")
            });
        };
        let code_text = match &code {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        say(&if lang == Lang::En {
            format!("Code {code_text}: confirm the request in the YouTube Music Desktop window (30 seconds)")
        } else {
            format!("Код {code_text}: подтвердите запрос в окне YouTube Music Desktop (30 секунд)")
        });
        let (status, body) = http(
            "POST",
            &self.url("/auth/request"),
            &[],
            Some(&json!({ "appId": APP_ID, "code": code })),
            40,
        )
        .map_err(|_| {
            pick(
                lang,
                "Нет связи. Запущено ли приложение и включён ли Companion server?",
                "No connection. Is the app running and the Companion server enabled?",
            )
            .to_string()
        })?;
        let token = body
            .as_ref()
            .and_then(|js| js.get("token"))
            .and_then(|value| value.as_str())
            .map(|text| text.to_string());
        let Some(token) = token else {
            return Err(if lang == Lang::En {
                format!("No token received (response {status}). The request was declined or timed out.")
            } else {
                format!("Токен не получен (ответ {status}). Запрос отклонён или истекло время.")
            });
        };
        self.cfg.token = token;
        Ok(())
    }
}

// ===================== Pear Desktop =====================
pub struct Pear {
    pub cfg: PearCfg,
}

impl Pear {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.cfg.port, path)
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        if self.cfg.token.is_empty() {
            Vec::new()
        } else {
            vec![("Authorization", format!("Bearer {}", self.cfg.token))]
        }
    }

    pub fn is_playing(&self) -> bool {
        match http("GET", &self.url("/api/v1/song"), &self.headers(), None, 5) {
            Ok((200, Some(js))) => !js
                .get("isPaused")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            _ => false,
        }
    }

    fn post(&self, path: &str) {
        let _ = http("POST", &self.url(path), &self.headers(), None, 5);
    }

    pub fn pause(&self) {
        self.post("/api/v1/pause");
    }

    pub fn play(&self) {
        self.post("/api/v1/play");
    }

    pub fn check(&self, lang: Lang) -> String {
        match http("GET", &self.url("/api/v1/song"), &self.headers(), None, 5) {
            Ok((401 | 403, _)) => pick(
                lang,
                "Нет доступа. Нажмите «Подключить» заново.",
                "No access. Click “Connect” again.",
            )
            .to_string(),
            Ok((204, _)) => pick(
                lang,
                "Связь есть, но трек сейчас не выбран.",
                "Connected, but no track is selected.",
            )
            .to_string(),
            Ok((200, Some(js))) => {
                let paused = js
                    .get("isPaused")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false);
                let state = if paused {
                    pick(lang, "на паузе.", "is paused.")
                } else {
                    pick(lang, "играет.", "is playing.")
                };
                format!(
                    "{} {state}",
                    pick(lang, "Связь есть: музыка", "Connection OK: music")
                )
            }
            Ok((status, _)) => {
                if lang == Lang::En {
                    format!("Pear responded with error {status}.")
                } else {
                    format!("Pear ответил ошибкой {status}.")
                }
            }
            Err(_) => pick(
                lang,
                "Нет связи. Запущен ли Pear и включён ли плагин API Server?",
                "No connection. Is Pear running and the API Server plugin enabled?",
            )
            .to_string(),
        }
    }

    pub fn connect(&mut self, say: &dyn Fn(&str), lang: Lang) -> Result<(), String> {
        // 1) возможно, авторизация в Pear выключена («No authorization»)
        if let Ok((200 | 204, _)) = http("GET", &self.url("/api/v1/song"), &self.headers(), None, 5) {
            self.cfg.token = String::new();
            self.cfg.noauth = true;
            return Ok(());
        }
        // 2) обычный вход: Pear покажет окно с запросом доступа
        say(pick(
            lang,
            "В Pear Desktop появится окно с запросом доступа. Нажмите «Разрешить» (30 секунд).",
            "A permission prompt will appear in Pear Desktop. Click “Allow” (30 seconds).",
        ));
        let (status, body) = http("POST", &self.url("/auth/ytmdautopause"), &[], None, 40)
            .map_err(|_| {
                pick(
                    lang,
                    "Нет связи. Запущен ли Pear и включён ли плагин API Server?",
                    "No connection. Is Pear running and the API Server plugin enabled?",
                )
                .to_string()
            })?;
        let token = body
            .as_ref()
            .and_then(|js| js.get("accessToken"))
            .and_then(|value| value.as_str())
            .map(|text| text.to_string());
        let Some(token) = token else {
            return Err(if lang == Lang::En {
                format!("Access was not granted (response {status}). The request was declined or timed out.")
            } else {
                format!("Доступ не получен (ответ {status}). Запрос отклонён или истекло время.")
            });
        };
        self.cfg.token = token;
        self.cfg.noauth = false;
        Ok(())
    }
}

// ===================== SMTC + приглушение =====================
pub struct SmtcPlayer {
    pub cfg: SmtcCfg,
    pub def: &'static PlayerDef,
    mode: Option<u8>, // 1 = пауза через SMTC, 2 = приглушение звука
}

impl SmtcPlayer {
    pub fn new(cfg: SmtcCfg, def: &'static PlayerDef) -> Self {
        Self {
            cfg,
            def,
            mode: None,
        }
    }

    pub fn connected(&self) -> bool {
        self.cfg.ready
    }

    pub fn detail(&self, lang: Lang) -> String {
        let method = if self.cfg.method == "auto" {
            match self.cfg.resolved.as_str() {
                "pause" => "pause",
                "mute" => "mute",
                _ => "auto",
            }
        } else {
            self.cfg.method.as_str()
        };
        match method {
            "pause" => pick(lang, "пауза", "pause"),
            "mute" => pick(lang, "приглушение", "mute"),
            _ => pick(lang, "авто", "auto"),
        }
        .to_string()
    }

    pub fn hint(&self, lang: Lang) -> String {
        let label = self.def.label(lang);
        match lang {
            Lang::En => format!(
                "Start {label}, play any song and click “Connect”: AutoPause will find it in Windows media controls (pause) or by its sound (mute)."
            ),
            Lang::Ru => format!(
                "Запустите {label}, включите любую песню и нажмите «Подключить»: программа найдёт его в медиа Windows (пауза) или по звуку (приглушение)."
            ),
        }
    }

    pub fn is_playing(&mut self) -> bool {
        let method = self.cfg.method.as_str();
        if method == "auto" || method == "pause" {
            if let Some(status) = smtc::status(&self.cfg.app_id) {
                self.mode = Some(1);
                return status == "playing";
            }
            if method == "pause" {
                return false;
            }
        }
        self.mode = Some(2);
        audio::process_audible(&self.cfg.process)
    }

    pub fn pause(&mut self) {
        if self.mode == Some(1) {
            smtc::pause(&self.cfg.app_id);
        } else {
            audio::set_mute_for_process(&self.cfg.process, true);
        }
    }

    pub fn play(&mut self) {
        if self.mode == Some(1) {
            smtc::play(&self.cfg.app_id);
        } else {
            audio::set_mute_for_process(&self.cfg.process, false);
        }
    }

    pub fn check(&self, lang: Lang) -> String {
        let label = self.def.label(lang);
        let method = self.cfg.method.as_str();
        if method == "auto" || method == "pause" {
            if let Some(status) = smtc::status(&self.cfg.app_id) {
                let state = if status == "playing" {
                    pick(lang, "играет.", "playing.")
                } else {
                    pick(lang, "на паузе.", "paused.")
                };
                return if lang == Lang::En {
                    format!("Connected (pause via Windows media controls): {state}")
                } else {
                    format!("Связь есть (пауза через медиа Windows): {state}")
                };
            }
        }
        if method == "auto" || method == "mute" {
            if audio::process_has_session(&self.cfg.process) {
                return if lang == Lang::En {
                    format!("Connected (audio mute): process {label} found.")
                } else {
                    format!("Связь есть (приглушение звука): процесс {label} найден.")
                };
            }
        }
        if lang == Lang::En {
            format!("{label} not found. Is it running, and was music playing in it?")
        } else {
            format!("Не удалось найти: {label}. Запущено ли приложение и играла ли в нём музыка?")
        }
    }

    pub fn connect(&mut self, say: &dyn Fn(&str), lang: Lang) -> Result<(), String> {
        let label = self.def.label(lang);
        if lang == Lang::En {
            say(&format!("Looking for {label}..."));
        } else {
            say(&format!("Ищу {label}..."));
        }
        let method = self.cfg.method.as_str();
        if method == "auto" || method == "pause" {
            if smtc::status(&self.cfg.app_id).is_some() {
                self.cfg.ready = true;
                self.cfg.resolved = "pause".to_string();
                return Ok(());
            }
        }
        if method == "auto" || method == "mute" {
            if audio::process_has_session(&self.cfg.process) {
                self.cfg.ready = true;
                self.cfg.resolved = "mute".to_string();
                return Ok(());
            }
        }
        if lang == Lang::En {
            Err(format!(
                "{label} not found. Start it, play a song and click “Connect” again."
            ))
        } else {
            Err(format!(
                "Не удалось найти: {label}. Запустите приложение, включите песню и нажмите «Подключить» снова."
            ))
        }
    }
}

// ===================== общая обёртка =====================
pub enum Player {
    Ytmd(Ytmd),
    Pear(Pear),
    Smtc(SmtcPlayer),
}

impl Player {
    pub fn new(cfg: &Config) -> Self {
        let def = catalog::by_key(&cfg.player).unwrap_or(&catalog::PLAYERS[0]);
        match def.kind {
            catalog::Kind::Ytmd => Player::Ytmd(Ytmd {
                cfg: cfg.players.ytmd.clone(),
            }),
            catalog::Kind::Pear => Player::Pear(Pear {
                cfg: cfg.players.pear.clone(),
            }),
            catalog::Kind::Smtc => Player::Smtc(SmtcPlayer::new(
                cfg.players.smtc_cfg(def.key).cloned().unwrap_or_default(),
                def,
            )),
        }
    }

    pub fn key(&self) -> &'static str {
        match self {
            Player::Ytmd(_) => "ytmd",
            Player::Pear(_) => "pear",
            Player::Smtc(player) => player.def.key,
        }
    }

    pub fn label(&self, lang: Lang) -> &'static str {
        match self {
            Player::Ytmd(_) => "YouTube Music Desktop",
            Player::Pear(_) => "Pear Desktop",
            Player::Smtc(player) => player.def.label(lang),
        }
    }

    pub fn hint(&self, lang: Lang) -> String {
        match self {
            Player::Ytmd(_) => match lang {
                Lang::En => "In YouTube Music Desktop: Settings → Integrations → enable Companion server. Before clicking “Connect”, turn on “Enable companion authorization”.".to_string(),
                Lang::Ru => "В YouTube Music Desktop: Settings → Integrations → включите Companion server. Перед нажатием «Подключить» включите «Enable companion authorization».".to_string(),
            },
            Player::Pear(_) => match lang {
                Lang::En => "In Pear Desktop: Plugins → API Server → enable it (restart Pear after enabling). Then click “Connect” and allow access in the Pear window.".to_string(),
                Lang::Ru => "В Pear Desktop: Plugins → API Server → включить (после включения перезапустите Pear). Затем нажмите «Подключить» и разрешите доступ в окне Pear.".to_string(),
            },
            Player::Smtc(player) => player.hint(lang),
        }
    }

    pub fn connected(&self) -> bool {
        match self {
            Player::Ytmd(player) => !player.cfg.token.is_empty(),
            Player::Pear(player) => !player.cfg.token.is_empty() || player.cfg.noauth,
            Player::Smtc(player) => player.connected(),
        }
    }

    pub fn detail(&self, lang: Lang) -> Option<String> {
        match self {
            Player::Smtc(player) => Some(player.detail(lang)),
            _ => None,
        }
    }

    pub fn is_playing(&mut self) -> bool {
        match self {
            Player::Ytmd(player) => player.is_playing(),
            Player::Pear(player) => player.is_playing(),
            Player::Smtc(player) => player.is_playing(),
        }
    }

    pub fn pause(&mut self) {
        match self {
            Player::Ytmd(player) => player.pause(),
            Player::Pear(player) => player.pause(),
            Player::Smtc(player) => player.pause(),
        }
    }

    pub fn play(&mut self) {
        match self {
            Player::Ytmd(player) => player.play(),
            Player::Pear(player) => player.play(),
            Player::Smtc(player) => player.play(),
        }
    }

    pub fn check(&self, lang: Lang) -> String {
        match self {
            Player::Ytmd(player) => player.check(lang),
            Player::Pear(player) => player.check(lang),
            Player::Smtc(player) => player.check(lang),
        }
    }

    pub fn connect(&mut self, say: &dyn Fn(&str), lang: Lang) -> Result<(), String> {
        match self {
            Player::Ytmd(player) => player.connect(say, lang),
            Player::Pear(player) => player.connect(say, lang),
            Player::Smtc(player) => player.connect(say, lang),
        }
    }

    /// записать изменённые настройки плеера (токен, ready, resolved) назад в конфиг
    pub fn apply(&self, cfg: &mut Config) {
        match self {
            Player::Ytmd(player) => cfg.players.ytmd = player.cfg.clone(),
            Player::Pear(player) => cfg.players.pear = player.cfg.clone(),
            Player::Smtc(player) => {
                if let Some(cfg) = cfg.players.smtc_cfg_mut(player.def.key) {
                    *cfg = player.cfg.clone();
                }
            }
        }
    }
}
