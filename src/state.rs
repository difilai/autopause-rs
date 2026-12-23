use crate::config::Config;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

pub struct Shared {
    pub config: Mutex<Config>,
    /// строка состояния, которую показывает окно (и ставит рабочий поток/кнопки)
    pub status: Mutex<String>,
    pub paused_by_us: AtomicBool,
    pub window_open: AtomicBool,
    pub stop: AtomicBool,
}

impl Shared {
    pub fn new(config: Config) -> Self {
        Self {
            config: Mutex::new(config),
            status: Mutex::new(String::new()),
            paused_by_us: AtomicBool::new(false),
            window_open: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }
}
