//! Two languages, one message table.
//!
//! German is the source language. English is chosen when the system locale
//! starts with "en" or when `--lang en` is passed. `tr(de, en)` reads the
//! process-wide language, which keeps the UI code free of language branches.

use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    De,
    En,
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::De) };
}

pub fn set_lang(lang: Lang) {
    CURRENT.with(|c| c.set(lang));
}

pub fn lang() -> Lang {
    CURRENT.with(|c| c.get())
}

pub fn from_lang_name(name: &str) -> Lang {
    from_locale(name)
}

pub fn from_locale(locale: &str) -> Lang {
    if locale.trim().to_ascii_lowercase().starts_with("en") {
        Lang::En
    } else {
        Lang::De
    }
}

pub fn english() -> bool {
    lang() == Lang::En
}

/// Pick the German or English text for the active language.
pub fn tr(de: &'static str, en: &'static str) -> String {
    if english() {
        en.to_string()
    } else {
        de.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_mapping() {
        assert_eq!(from_locale("de_DE.UTF-8"), Lang::De);
        assert_eq!(from_locale("en_US.UTF-8"), Lang::En);
        assert_eq!(from_locale("en"), Lang::En);
        assert_eq!(from_locale("tr_TR.UTF-8"), Lang::De);
    }

    #[test]
    fn tr_follows_language() {
        set_lang(Lang::De);
        assert_eq!(tr("Entwurf", "Draft"), "Entwurf");
        set_lang(Lang::En);
        assert_eq!(tr("Entwurf", "Draft"), "Draft");
        set_lang(Lang::De);
    }
}
