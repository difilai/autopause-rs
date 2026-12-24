//! Небольшой выбор языка интерфейса. Приложение говорит по-русски и по-английски.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("en") {
            Self::En
        } else {
            Self::Ru
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
        }
    }
}

/// Выбрать русскую или английскую строку.
pub fn pick<'a>(lang: Lang, ru: &'a str, en: &'a str) -> &'a str {
    if lang == Lang::En {
        en
    } else {
        ru
    }
}
