//! Системные медиа-кнопки Windows (SMTC) — тот же путь, которым управлялись
//! Metrolist и ytm-rs в Python-версии.

use windows::Media::Control::GlobalSystemMediaTransportControlsSession as Session;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Инициализирует COM/WinRT в текущем потоке. Вызывать один раз на поток,
/// прежде чем трогать SMTC (рабочий поток или поток кнопки «Подключить»).
pub fn init_thread() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn find(app_id_spec: &str) -> Option<Session> {
    let needles: Vec<String> = app_id_spec
        .split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| part.to_lowercase())
        .collect();
    if needles.is_empty() {
        return None;
    }
    let manager = Manager::RequestAsync().ok()?.get().ok()?;
    let sessions = manager.GetSessions().ok()?;
    let count = sessions.Size().ok()?;
    for i in 0..count {
        let Ok(session) = sessions.GetAt(i) else {
            continue;
        };
        let Ok(id) = session.SourceAppUserModelId() else {
            continue;
        };
        let id = String::from_utf16_lossy(id.as_wide()).to_lowercase();
        if needles.iter().any(|needle| id.contains(needle.as_str())) {
            return Some(session);
        }
    }
    None
}

/// "playing" | "paused" | "other" — или None, если сессии этого приложения нет.
pub fn status(app_id: &str) -> Option<&'static str> {
    let session = find(app_id)?;
    let info = session.GetPlaybackInfo().ok()?;
    let status = info.PlaybackStatus().ok()?;
    if status == Status::Playing {
        Some("playing")
    } else if status == Status::Paused {
        Some("paused")
    } else {
        Some("other")
    }
}

pub fn pause(app_id: &str) -> bool {
    let Some(session) = find(app_id) else {
        return false;
    };
    matches!(session.TryPauseAsync(), Ok(op) if op.get().map(|ok| ok).unwrap_or(false))
}

pub fn play(app_id: &str) -> bool {
    let Some(session) = find(app_id) else {
        return false;
    };
    matches!(session.TryPlayAsync(), Ok(op) if op.get().map(|ok| ok).unwrap_or(false))
}
