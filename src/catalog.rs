//! Каталог поддерживаемых плееров: подписи, описания и параметры поиска.

use crate::i18n::{pick, Lang};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ytmd,
    Pear,
    Smtc,
}

pub struct PlayerDef {
    pub key: &'static str,
    pub kind: Kind,
    pub label_ru: &'static str,
    pub label_en: &'static str,
    pub info_ru: &'static str,
    pub info_en: &'static str,
    pub phone: bool,
    pub url: &'static str,
    /// AUMID (или несколько вариантов через «|») для поиска медиа-сессии Windows.
    pub app_id: &'static str,
    /// Имя процесса (или несколько вариантов через «|») для запасного приглушения.
    pub process: &'static str,
}

impl PlayerDef {
    pub fn label(&self, lang: Lang) -> &'static str {
        pick(lang, self.label_ru, self.label_en)
    }

    pub fn info(&self, lang: Lang) -> &'static str {
        pick(lang, self.info_ru, self.info_en)
    }

    pub fn phone_text(&self, lang: Lang) -> &'static str {
        if self.phone {
            pick(
                lang,
                "Есть на телефоне (Android и iOS)",
                "Phone app (Android and iOS)",
            )
        } else {
            pick(lang, "Только для ПК", "PC only")
        }
    }

    pub fn is_smtc(&self) -> bool {
        self.kind == Kind::Smtc
    }
}

pub const PLAYERS: &[PlayerDef] = &[
    PlayerDef {
        key: "ytmd",
        kind: Kind::Ytmd,
        label_ru: "YouTube Music Desktop",
        label_en: "YouTube Music Desktop",
        info_ru: "Максимум возможностей: плагины, темы, Discord, Last.fm и Companion Server.",
        info_en: "The most features: plugins, themes, Discord, Last.fm and a Companion Server.",
        phone: false,
        url: "https://github.com/ytmdesktop/ytmdesktop",
        app_id: "",
        process: "",
    },
    PlayerDef {
        key: "pear",
        kind: Kind::Pear,
        label_ru: "Pear Desktop",
        label_en: "Pear Desktop",
        info_ru: "Куча встроенных плагинов: SponsorBlock, эквалайзер, скачивание и тексты.",
        info_en: "A rich set of built-in plugins: SponsorBlock, equalizer, downloads and lyrics.",
        phone: false,
        url: "https://github.com/pear-devs/pear-desktop",
        app_id: "",
        process: "",
    },
    PlayerDef {
        key: "metrolist",
        kind: Kind::Smtc,
        label_ru: "Metrolist Desktop",
        label_en: "Metrolist Desktop",
        info_ru: "Material Design без рекламы; один плеер на ПК и телефоне.",
        info_en: "Clean Material Design without ads; one player on PC and phone.",
        phone: true,
        url: "https://github.com/MetrolistGroup/Metrolist",
        app_id: "metrolist",
        process: "metrolist",
    },
    PlayerDef {
        key: "ytmrs",
        kind: Kind::Smtc,
        label_ru: "ytm-rs (Aeri)",
        label_en: "ytm-rs (Aeri)",
        info_ru: "На Rust, без Electron: самый лёгкий по памяти и энергии.",
        info_en: "Written in Rust without Electron: the lightest on memory and energy.",
        phone: false,
        url: "https://github.com/grapedjuice/ytm-rs",
        app_id: "ytm-rs.exe",
        process: "ytm-rs",
    },
    PlayerDef {
        key: "spotify",
        kind: Kind::Smtc,
        label_ru: "Spotify",
        label_en: "Spotify",
        info_ru: "Самый популярный сервис. Моды Spicetify и SpotX работают как обычный Spotify.",
        info_en: "The most popular service. Spicetify and SpotX mods work as regular Spotify.",
        phone: true,
        url: "https://www.spotify.com/download/windows/",
        app_id: "spotify",
        process: "spotify",
    },
    PlayerDef {
        key: "yandex",
        kind: Kind::Smtc,
        label_ru: "Яндекс Музыка",
        label_en: "Yandex Music",
        info_ru: "Музыка Яндекса: подборки, «Моя волна» и любимые треки.",
        info_en: "Yandex Music: curated mixes, My Wave and favourite tracks.",
        phone: true,
        url: "https://music.yandex.ru/",
        app_id: "yandex",
        process: "яндекс музыка|yandex music|yandexmusic",
    },
    PlayerDef {
        key: "apple",
        kind: Kind::Smtc,
        label_ru: "Apple Music",
        label_en: "Apple Music",
        info_ru: "Экосистема Apple: Lossless, Spatial Audio и синхронизация с iPhone.",
        info_en: "The Apple ecosystem: Lossless, Spatial Audio and iPhone sync.",
        phone: true,
        url: "https://music.apple.com/",
        app_id: "applemusic|apple music",
        process: "applemusic|apple music",
    },
    PlayerDef {
        key: "vk",
        kind: Kind::Smtc,
        label_ru: "VK Музыка",
        label_en: "VK Music",
        info_ru: "Музыка ВКонтакте: плейлисты, рекомендации и подкасты.",
        info_en: "VK Music: playlists, recommendations and podcasts.",
        phone: true,
        url: "https://vk.com/music",
        app_id: "vkmusic|vk music",
        process: "vkmusic|vk music|vkмузыка|vk музыка",
    },
    PlayerDef {
        key: "deezer",
        kind: Kind::Smtc,
        label_ru: "Deezer",
        label_en: "Deezer",
        info_ru: "Более 120 миллионов треков, Flow и Hi-Fi.",
        info_en: "Over 120 million tracks, Flow and Hi-Fi.",
        phone: true,
        url: "https://www.deezer.com/download",
        app_id: "deezer",
        process: "deezer",
    },
    PlayerDef {
        key: "tidal",
        kind: Kind::Smtc,
        label_ru: "TIDAL",
        label_en: "TIDAL",
        info_ru: "Hi-Fi и Hi-Res звук, редакционные подборки.",
        info_en: "Hi-Fi and Hi-Res audio, curated editorial picks.",
        phone: true,
        url: "https://tidal.com/download",
        app_id: "tidal",
        process: "tidal",
    },
    PlayerDef {
        key: "amazon",
        kind: Kind::Smtc,
        label_ru: "Amazon Music",
        label_en: "Amazon Music",
        info_ru: "Prime-библиотека, подкасты и HD-звук.",
        info_en: "Prime library, podcasts and HD audio.",
        phone: true,
        url: "https://music.amazon.com/",
        app_id: "amazonmusic|amazon music",
        process: "amazonmusic|amazon music",
    },
    PlayerDef {
        key: "ytmusic",
        kind: Kind::Smtc,
        label_ru: "YouTube Music (th-ch)",
        label_en: "YouTube Music (th-ch)",
        info_ru: "Оригинальный клиент YouTube Music: плагины, темы и без рекламы.",
        info_en: "The original YouTube Music client: plugins, themes and no ads.",
        phone: false,
        url: "https://github.com/th-ch/youtube-music",
        app_id: "th-ch",
        process: "youtube music|youtubemusic",
    },
    PlayerDef {
        key: "spotube",
        kind: Kind::Smtc,
        label_ru: "Spotube",
        label_en: "Spotube",
        info_ru: "Открытый клиент Spotify на аудио из YouTube: бесплатно и без рекламы.",
        info_en: "Open-source Spotify client using YouTube audio: free and ad-free.",
        phone: true,
        url: "https://github.com/KRTirtho/spotube",
        app_id: "spotube",
        process: "spotube",
    },
    PlayerDef {
        key: "psst",
        kind: Kind::Smtc,
        label_ru: "psst",
        label_en: "psst",
        info_ru: "Лёгкий открытый Spotify-клиент на Rust.",
        info_en: "A lightweight open-source Spotify client written in Rust.",
        phone: false,
        url: "https://github.com/jpochyla/psst",
        app_id: "psst",
        process: "psst",
    },
];

pub fn by_key(key: &str) -> Option<&'static PlayerDef> {
    PLAYERS.iter().find(|def| def.key == key)
}
