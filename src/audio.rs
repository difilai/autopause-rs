//! Сессии звука Windows (WASAPI): кто звучит, с какой громкостью, заглушить/вернуть.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, BOOL};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioSessionControl, IAudioSessionControl2,
    IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// звук самих плееров не считаем посторонним
pub const IGNORE: &[&str] = &[
    "youtube music desktop",
    "ytmd",
    "pear desktop",
    "pear-desktop",
    "metrolist",
    "ytm-rs",
    "spotify",
    "яндекс музыка",
    "yandex music",
    "yandexmusic",
    "applemusic",
    "apple music",
    "vk music",
    "vkmusic",
    "vk музыка",
    "vkмузыка",
    "deezer",
    "tidal",
    "amazon music",
    "amazonmusic",
    "youtube music",
    "youtubemusic",
    "spotube",
    "psst",
];

pub const THRESHOLD: f32 = 0.002;

/// сессии, которые заглушили мы сами: их же и разглушаем, чужие не трогаем
static MUTED_BY_US: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn session_controls() -> Option<Vec<IAudioSessionControl>> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let sessions = manager.GetSessionEnumerator().ok()?;
        let count = sessions.GetCount().ok()?;
        let mut out = Vec::with_capacity(count as usize);
        for index in 0..count {
            if let Ok(control) = sessions.GetSession(index) {
                out.push(control);
            }
        }
        Some(out)
    }
}

fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Some(full.rsplit('\\').next().unwrap_or(&full).to_string())
    }
}

/// Проверяет имя процесса по спецификации `substr` (несколько вариантов через «|»).
fn process_matches(name: &str, spec: &str) -> bool {
    let lower = name.to_lowercase();
    spec.split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .any(|part| lower.contains(&part.to_lowercase()))
}

fn session_pid(control: &IAudioSessionControl) -> Option<u32> {
    let control2: IAudioSessionControl2 = control.cast().ok()?;
    let pid = unsafe { control2.GetProcessId() }.ok()?;
    (pid != 0).then_some(pid)
}

fn peak_of(control: &IAudioSessionControl) -> f32 {
    unsafe {
        if let Ok(volume) = control.cast::<ISimpleAudioVolume>() {
            if volume.GetMute().map(|m| m.as_bool()).unwrap_or(false) {
                return 0.0;
            }
        }
        match control.cast::<IAudioMeterInformation>() {
            Ok(meter) => meter.GetPeakValue().unwrap_or(0.0),
            Err(_) => 0.0,
        }
    }
}

/// {имя процесса: пиковая громкость}. Если задан `only` — остальные программы
/// не трогаем вообще (не читаем громкость), как в исходной версии.
pub fn scan_sessions(only: Option<&HashSet<String>>, ignore: &[&str]) -> HashMap<String, f32> {
    let mut out: HashMap<String, f32> = HashMap::new();
    let Some(controls) = session_controls() else {
        return out;
    };
    for control in controls {
        let Some(pid) = session_pid(&control) else {
            continue;
        };
        let Some(name) = process_name(pid) else {
            continue;
        };
        let lower = name.to_lowercase();
        if ignore.iter().any(|word| lower.contains(word)) {
            continue;
        }
        if let Some(only) = only {
            if !only.contains(&name) {
                continue;
            }
        }
        let peak = peak_of(&control);
        let slot = out.entry(name).or_insert(0.0);
        if peak > *slot {
            *slot = peak;
        }
    }
    out
}

/// Есть ли у процесса (имя содержит `substr`) хоть одна звуковая сессия.
pub fn process_has_session(substr: &str) -> bool {
    let Some(controls) = session_controls() else {
        return false;
    };
    for control in controls {
        let Some(pid) = session_pid(&control) else {
            continue;
        };
        let Some(name) = process_name(pid) else {
            continue;
        };
        if process_matches(&name, substr) {
            return true;
        }
    }
    false
}

/// Есть ли сейчас слышимый звук у процесса, имя которого содержит `substr`.
pub fn process_audible(substr: &str) -> bool {
    let Some(controls) = session_controls() else {
        return false;
    };
    for control in controls {
        let Some(pid) = session_pid(&control) else {
            continue;
        };
        let Some(name) = process_name(pid) else {
            continue;
        };
        if !process_matches(&name, substr) {
            continue;
        }
        if peak_of(&control) > THRESHOLD {
            return true;
        }
    }
    false
}

/// Заглушить/разглушить все сессии процесса (запасной путь, когда нет SMTC).
pub fn set_mute_for_process(substr: &str, mute: bool) {
    let Some(controls) = session_controls() else {
        return;
    };
    for control in controls {
        let Some(pid) = session_pid(&control) else {
            continue;
        };
        let Some(name) = process_name(pid) else {
            continue;
        };
        if !process_matches(&name, substr) {
            continue;
        }
        let Ok(volume) = control.cast::<ISimpleAudioVolume>() else {
            continue;
        };
        unsafe {
            if mute {
                let already = volume.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                if !already {
                    if volume.SetMute(BOOL(1), std::ptr::null()).is_ok() {
                        let mut list = MUTED_BY_US.lock().unwrap();
                        if !list.contains(&pid) {
                            list.push(pid);
                        }
                    }
                }
            } else {
                let mut list = MUTED_BY_US.lock().unwrap();
                if let Some(pos) = list.iter().position(|p| *p == pid) {
                    let _ = volume.SetMute(BOOL(0), std::ptr::null());
                    list.remove(pos);
                }
            }
        }
    }
}

/// при выходе вернуть звук всем, кого мы глушили
pub fn unmute_all() {
    let pids = MUTED_BY_US.lock().unwrap().clone();
    if pids.is_empty() {
        return;
    }
    if let Some(controls) = session_controls() {
        for control in controls {
            let Some(pid) = session_pid(&control) else {
                continue;
            };
            if !pids.contains(&pid) {
                continue;
            }
            if let Ok(volume) = control.cast::<ISimpleAudioVolume>() {
                unsafe {
                    let _ = volume.SetMute(BOOL(0), std::ptr::null());
                }
            }
        }
    }
    MUTED_BY_US.lock().unwrap().clear();
}

pub fn is_muted_by_us(pid: u32) -> bool {
    MUTED_BY_US.lock().unwrap().contains(&pid)
}
