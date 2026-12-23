//! Плееры и их API — порт Python-версии (YTMD, Pear, Metrolist, ytm-rs).

use crate::audio;
use crate::config::{Config, PearCfg, SmtcCfg, YtmdCfg};
use crate::smtc;
use serde_json::{json, Value};
use std::time::Duration;

pub const YTMD_LABEL: &str = "YouTube Music Desktop";
pub const PEAR_LABEL: &str = "Pear Desktop";
pub const METROLIST_LABEL: &str = "Metrolist Desktop";
pub const YTMRS_LABEL: &str = "ytm-rs";

pub const YTMD_HINT: &str = "В YouTube Music Desktop: Settings → Integrations → включите Companion server. Перед нажатием «Подключить» включите «Enable companion authorization».";
pub const PEAR_HINT: &str = "В Pear Desktop: Plugins → API Server → включить (после включения перезапустите Pear). Затем нажмите «Подключить» и разрешите доступ в окне Pear.";
pub const METROLIST_HINT: &str = "Запустите Metrolist и включите любую песню, затем нажмите «Подключить»: программа найдёт его в медиа Windows (пауза) или по звуку (приглушение).";
pub const YTMRS_HINT: &str = "Запустите ytm-rs и включите любую песню, затем нажмите «Подключить»: программа найдёт его в медиа Windows (пауза) или по звуку (приглушение).";

const YTMD_NO_LINK: &str = "Нет связи. Запущено ли приложение и включён ли Companion server?";
const PEAR_NO_LINK: &str = "Нет связи. Запущен ли Pear и включён ли плагин API Server?";
const METROLIST_NO_LINK: &str = "Metrolist не найден. Запустите его и включите песню.";
const YTMRS_NO_LINK: &str = "ytm-rs не найден. Запустите его и включите песню.";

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

    pub fn check(&self) -> String {
        match http("GET", &self.url("/state"), &self.headers(), None, 5) {
            Ok((401 | 403, _)) => "Нет доступа. Нажмите «Подключить» заново.".to_string(),
            Ok((status, Some(js))) if status == 200 => {
                let playing = track_playing(&js);
                format!(
                    "Связь есть: музыка {}",
                    if playing { "играет." } else { "на паузе." }
                )
            }
            Ok((status, _)) => format!("Приложение ответило ошибкой {status}."),
            Err(_) => YTMD_NO_LINK.to_string(),
        }
    }

    pub fn connect(&mut self, say: &dyn Fn(&str)) -> Result<(), String> {
        say("Включите «Enable companion authorization» в приложении...");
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
        .map_err(|_| YTMD_NO_LINK.to_string())?;
        let code = body.as_ref().and_then(|js| js.get("code")).cloned();
        let Some(code) = code else {
            return Err(format!("Не удалось получить код (ответ {status})."));
        };
        let code_text = match &code {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        say(&format!(
            "Код {code_text}: подтвердите запрос в окне YouTube Music Desktop (30 секунд)"
        ));
        let (status, body) = http(
            "POST",
            &self.url("/auth/request"),
            &[],
            Some(&json!({ "appId": APP_ID, "code": code })),
            40,
        )
        .map_err(|_| YTMD_NO_LINK.to_string())?;
        let token = body
            .as_ref()
            .and_then(|js| js.get("token"))
            .and_then(|value| value.as_str())
            .map(|text| text.to_string());
        let Some(token) = token else {
            return Err(format!(
                "Токен не получен (ответ {status}). Запрос отклонён или истекло время."
            ));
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

    pub fn check(&self) -> String {
        match http("GET", &self.url("/api/v1/song"), &self.headers(), None, 5) {
            Ok((401 | 403, _)) => "Нет доступа. Нажмите «Подключить» заново.".to_string(),
            Ok((204, _)) => "Связь есть, но трек сейчас не выбран.".to_string(),
            Ok((200, Some(js))) => {
                let paused = js
                    .get("isPaused")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false);
                format!(
                    "Связь есть: музыка {}",
                    if paused { "на паузе." } else { "играет." }
                )
            }
            Ok((status, _)) => format!("Pear ответил ошибкой {status}."),
            Err(_) => PEAR_NO_LINK.to_string(),
        }
    }

    pub fn connect(&mut self, say: &dyn Fn(&str)) -> Result<(), String> {
        // 1) возможно, авторизация в Pear выключена («No authorization»)
        if let Ok((200 | 204, _)) = http("GET", &self.url("/api/v1/song"), &self.headers(), None, 5) {
            self.cfg.token = String::new();
            self.cfg.noauth = true;
            return Ok(());
        }
        // 2) обычный вход: Pear покажет окно с запросом доступа
        say("В Pear Desktop появится окно с запросом доступа. Нажмите «Разрешить» (30 секунд).");
        let (status, body) = http("POST", &self.url("/auth/ytmdautopause"), &[], None, 40)
            .map_err(|_| PEAR_NO_LINK.to_string())?;
        let token = body
            .as_ref()
            .and_then(|js| js.get("accessToken"))
            .and_then(|value| value.as_str())
            .map(|text| text.to_string());
        let Some(token) = token else {
            return Err(format!(
                "Доступ не получен (ответ {status}). Запрос отклонён или истекло время."
            ));
        };
        self.cfg.token = token;
        self.cfg.noauth = false;
        Ok(())
    }
}

// ===================== Metrolist / ytm-rs: SMTC + приглушение =====================
pub struct SmtcPlayer {
    pub cfg: SmtcCfg,
    pub label: &'static str,
    pub hint: &'static str,
    pub no_link: &'static str,
    mode: Option<u8>, // 1 = пауза через SMTC, 2 = приглушение звука
}

impl SmtcPlayer {
    pub fn new(cfg: SmtcCfg, label: &'static str, hint: &'static str, no_link: &'static str) -> Self {
        Self {
            cfg,
            label,
            hint,
            no_link,
            mode: None,
        }
    }

    pub fn connected(&self) -> bool {
        self.cfg.ready
    }

    pub fn detail(&self) -> String {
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
            "pause" => "пауза",
            "mute" => "приглушение",
            _ => "авто",
        }
        .to_string()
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

    pub fn check(&self) -> String {
        let method = self.cfg.method.as_str();
        if method == "auto" || method == "pause" {
            if let Some(status) = smtc::status(&self.cfg.app_id) {
                return format!(
                    "Связь есть (пауза через медиа Windows): {}",
                    if status == "playing" { "играет." } else { "на паузе." }
                );
            }
        }
        if method == "auto" || method == "mute" {
            if audio::process_has_session(&self.cfg.process) {
                return format!("Связь есть (приглушение звука): процесс {} найден.", self.label);
            }
        }
        format!("{} не найден. Запущен ли он и играла ли в нём музыка?", self.label)
    }

    pub fn connect(&mut self, say: &dyn Fn(&str)) -> Result<(), String> {
        say(&format!("Ищу {}...", self.label));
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
        Err(format!(
            "{} не найден. Запустите его, включите песню и нажмите «Подключить» снова.",
            self.label
        ))
    }
}

// ===================== общая обёртка =====================
pub enum Player {
    Ytmd(Ytmd),
    Pear(Pear),
    Metrolist(SmtcPlayer),
    Ytmrs(SmtcPlayer),
}

impl Player {
    pub fn new(cfg: &Config) -> Self {
        match cfg.player.as_str() {
            "pear" => Player::Pear(Pear {
                cfg: cfg.players.pear.clone(),
            }),
            "metrolist" => Player::Metrolist(SmtcPlayer::new(
                cfg.players.metrolist.clone(),
                METROLIST_LABEL,
                METROLIST_HINT,
                METROLIST_NO_LINK,
            )),
            "ytmrs" => Player::Ytmrs(SmtcPlayer::new(
                cfg.players.ytmrs.clone(),
                YTMRS_LABEL,
                YTMRS_HINT,
                YTMRS_NO_LINK,
            )),
            _ => Player::Ytmd(Ytmd {
                cfg: cfg.players.ytmd.clone(),
            }),
        }
    }

    pub fn key(&self) -> &'static str {
        match self {
            Player::Ytmd(_) => "ytmd",
            Player::Pear(_) => "pear",
            Player::Metrolist(_) => "metrolist",
            Player::Ytmrs(_) => "ytmrs",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Player::Ytmd(_) => YTMD_LABEL,
            Player::Pear(_) => PEAR_LABEL,
            Player::Metrolist(player) => player.label,
            Player::Ytmrs(player) => player.label,
        }
    }

    pub fn hint(&self) -> &'static str {
        match self {
            Player::Ytmd(_) => YTMD_HINT,
            Player::Pear(_) => PEAR_HINT,
            Player::Metrolist(player) => player.hint,
            Player::Ytmrs(player) => player.hint,
        }
    }

    pub fn no_link(&self) -> &'static str {
        match self {
            Player::Ytmd(_) => YTMD_NO_LINK,
            Player::Pear(_) => PEAR_NO_LINK,
            Player::Metrolist(player) => player.no_link,
            Player::Ytmrs(player) => player.no_link,
        }
    }

    pub fn connected(&self) -> bool {
        match self {
            Player::Ytmd(player) => !player.cfg.token.is_empty(),
            Player::Pear(player) => !player.cfg.token.is_empty() || player.cfg.noauth,
            Player::Metrolist(player) => player.connected(),
            Player::Ytmrs(player) => player.connected(),
        }
    }

    pub fn detail(&self) -> Option<String> {
        match self {
            Player::Metrolist(player) => Some(player.detail()),
            Player::Ytmrs(player) => Some(player.detail()),
            _ => None,
        }
    }

    pub fn is_playing(&mut self) -> bool {
        match self {
            Player::Ytmd(player) => player.is_playing(),
            Player::Pear(player) => player.is_playing(),
            Player::Metrolist(player) => player.is_playing(),
            Player::Ytmrs(player) => player.is_playing(),
        }
    }

    pub fn pause(&mut self) {
        match self {
            Player::Ytmd(player) => player.pause(),
            Player::Pear(player) => player.pause(),
            Player::Metrolist(player) => player.pause(),
            Player::Ytmrs(player) => player.pause(),
        }
    }

    pub fn play(&mut self) {
        match self {
            Player::Ytmd(player) => player.play(),
            Player::Pear(player) => player.play(),
            Player::Metrolist(player) => player.play(),
            Player::Ytmrs(player) => player.play(),
        }
    }

    pub fn check(&self) -> String {
        match self {
            Player::Ytmd(player) => player.check(),
            Player::Pear(player) => player.check(),
            Player::Metrolist(player) => player.check(),
            Player::Ytmrs(player) => player.check(),
        }
    }

    pub fn connect(&mut self, say: &dyn Fn(&str)) -> Result<(), String> {
        match self {
            Player::Ytmd(player) => player.connect(say),
            Player::Pear(player) => player.connect(say),
            Player::Metrolist(player) => player.connect(say),
            Player::Ytmrs(player) => player.connect(say),
        }
    }

    /// записать изменённые настройки плеера (токен, ready, resolved) назад в конфиг
    pub fn apply(&self, cfg: &mut Config) {
        match self {
            Player::Ytmd(player) => cfg.players.ytmd = player.cfg.clone(),
            Player::Pear(player) => cfg.players.pear = player.cfg.clone(),
            Player::Metrolist(player) => cfg.players.metrolist = player.cfg.clone(),
            Player::Ytmrs(player) => cfg.players.ytmrs = player.cfg.clone(),
        }
    }
}
