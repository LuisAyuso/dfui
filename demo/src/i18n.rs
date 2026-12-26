//! The demo's texts, from the Fluent files in `i18n/`.

use std::cell::Cell;

use dfui::Direction;
use i18n_embed::LanguageLoader;
use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};

#[derive(rust_embed::RustEmbed)]
#[folder = "i18n/"]
struct Translations;

pub struct Language {
    pub id: &'static str,
    /// What the picker shows.
    pub code: &'static str,
    // Fluent doesn't localize numbers. ponytail: an app with many locales takes this from `icu`.
    pub decimal: char,
    pub direction: Direction,
}

const fn language(
    id: &'static str,
    code: &'static str,
    decimal: char,
    direction: Direction,
) -> Language {
    Language {
        id,
        code,
        decimal,
        direction,
    }
}

pub const LANGUAGES: [Language; 4] = [
    language("en", "EN", '.', Direction::Ltr),
    language("de", "DE", ',', Direction::Ltr),
    language("es", "ES", ',', Direction::Ltr),
    language("ar", "AR", '.', Direction::Rtl),
];

thread_local! {
    pub static LOADER: FluentLanguageLoader = {
        let loader = fluent_language_loader!();
        load(&loader, 0);
        loader
    };
    static CURRENT: Cell<usize> = const { Cell::new(0) };
}

fn load(loader: &FluentLanguageLoader, i: usize) {
    let id = LANGUAGES[i].id.parse().expect("a language id");
    loader
        .load_languages(&Translations, &[id])
        .expect("embedded translations");
}

/// Makes `tr!` speak `LANGUAGES[i]` from here on; the app's view calls it
/// before building any text.
pub fn select(i: usize) -> &'static Language {
    if CURRENT.replace(i) != i {
        LOADER.with(|l| load(l, i));
    }
    current()
}

pub fn current() -> &'static Language {
    const { &LANGUAGES }.get(CURRENT.get()).expect("a language")
}

/// The message `id` in the current language, e.g. `tr!("clicks", n = 3)`.
macro_rules! tr {
    ($id:literal $($args:tt)*) => {
        $crate::i18n::LOADER.with(|l| i18n_embed_fl::fl!(l, $id $($args)*))
    };
}
pub(crate) use tr;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_language_changes_texts_and_plurals() {
        let counts = [0, 1, 2].map(|i| {
            select(i);
            LOADER.with(|l| l.set_use_isolating(false));
            [1, 2].map(|n: u32| tr!("clicks", n = n))
        });
        assert_eq!(
            counts,
            [
                ["1 click", "2 clicks"],
                ["1 Klick", "2 Klicks"],
                ["1 clic", "2 clics"],
            ]
        );
    }

    /// `fl!` checks messages against English only; one missing elsewhere
    /// would silently show in English.
    #[test]
    fn every_language_has_every_message() {
        let ids = |id: &str| {
            let file = Translations::get(&format!("{id}/dfui_demo.ftl")).unwrap();
            let src = String::from_utf8(file.data.into_owned()).unwrap();
            let mut ids: Vec<String> = (src.lines())
                .filter(|l| l.starts_with(|c: char| c.is_ascii_alphabetic()))
                .filter_map(|l| Some(l.split_once(" =")?.0.to_owned()))
                .collect();
            ids.sort();
            ids
        };
        for l in &LANGUAGES[1..] {
            assert_eq!(ids(l.id), ids("en"), "{}", l.id);
        }
    }
}
