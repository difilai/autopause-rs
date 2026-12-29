use crate::audio;
use crate::i18n::{pick, Lang};
use crate::players::Player;
use crate::state::Shared;
use crate::sysutil;
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Фоновый цикл слежения — порт run_background из Python-версии.
pub fn run(shared: Arc<Shared>) {
    crate::smtc::init_thread();

    let mut paused_by_us = false;
    let mut handled = false;
    let mut sound_since: Option<f64> = None;
    let mut last_sound: f64 = 0.0;
    let mut last_trim: f64 = 0.0;

    let initial = shared.config.lock().unwrap().clone();
    let mut last_player = initial.player.clone();
    let mut last_players = initial.players.clone();
    let mut player = Player::new(&initial);

    loop {
        if shared.stop.load(Ordering::Relaxed) {
            break;
        }

        let cfg = shared.config.lock().unwrap().clone();

        // плеер пересобираем, только если поменяли выбор или его настройки
        if cfg.player != last_player || cfg.players != last_players {
            last_player = cfg.player.clone();
            last_players = cfg.players.clone();
            player = Player::new(&cfg);
        }

        let now = now();
        let lang = Lang::from_code(&cfg.language);
        let monitored: HashSet<String> = cfg.monitored.iter().cloned().collect();
        // Браузерное расширение присылает сюда «в браузере сейчас звучит вкладка X»
        // (а внутри браузера само решает, какая вкладка главная). Для цикла паузы
        // это такой же источник звука, как отмеченная программа из списка.
        let browser_label = crate::browser::active_label();
        let browser_connected = crate::browser::any_connected();
        let working =
            cfg.enabled && player.connected() && (!monitored.is_empty() || browser_connected);

        if working {
            let sessions = audio::scan_sessions(Some(&monitored), audio::IGNORE);
            let mut active: Vec<String> = sessions
                .into_iter()
                .filter(|(_, peak)| *peak > audio::THRESHOLD)
                .map(|(name, _)| name)
                .collect();
            if let Some(label) = &browser_label {
                active.push(label.clone());
            }

            if !active.is_empty() {
                last_sound = now;
                if sound_since.is_none() {
                    sound_since = Some(now);
                }
                if !handled && !paused_by_us && now - sound_since.unwrap_or(now) >= cfg.pause_delay {
                    // решение принимаем один раз на эпизод звука
                    handled = true;
                    if player.is_playing() {
                        player.pause();
                        paused_by_us = true;
                        shared.paused_by_us.store(true, Ordering::Relaxed);
                        active.sort();
                        *shared.status.lock().unwrap() = format!(
                            "{}: {}",
                            pick(lang, "Пауза", "Paused"),
                            active.join(", ")
                        );
                    }
                }
            } else {
                sound_since = None;
                handled = false;
                if paused_by_us && now - last_sound >= cfg.resume_delay {
                    player.play();
                    paused_by_us = false;
                    shared.paused_by_us.store(false, Ordering::Relaxed);
                    shared.status.lock().unwrap().clear();
                }
            }
        } else {
            sound_since = None;
            handled = false;
            if paused_by_us {
                // слежение выключили или плеер сменили, пока музыка стояла на паузе из-за нас
                player.play();
                paused_by_us = false;
                shared.paused_by_us.store(false, Ordering::Relaxed);
                shared.status.lock().unwrap().clear();
            }
        }

        if now - last_trim > 60.0 {
            last_trim = now;
            sysutil::trim_memory();
        }

        let sleep = if working {
            cfg.poll.clamp(0.2, 5.0)
        } else {
            1.0
        };
        std::thread::sleep(Duration::from_secs_f64(sleep));
    }

    // выходим: если музыка на паузе из-за нас — вернуть
    if paused_by_us {
        player.play();
        paused_by_us = false;
        shared.paused_by_us.store(false, Ordering::Relaxed);
    }
    audio::unmute_all();
}
