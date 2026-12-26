//! Texts from the Fluent files in `i18n/`, their language switched while the
//! app runs.

use dfui::taffy::AlignItems;
use dfui::widgets::{
    Styled, button, column, number_input, provide, row, segmented, stateful, text, text_input,
};
use dfui::{Direction, Element, Font, Handle, Role};
use i18n_embed::LanguageLoader;
use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use i18n_embed_fl::fl;

use super::{panel, section};

#[derive(rust_embed::RustEmbed)]
#[folder = "i18n/"]
struct Translations;

struct Language {
    id: &'static str,
    /// In the language itself, so its speakers find it.
    name: &'static str,
    // Fluent doesn't localize numbers. ponytail: an app with many locales takes these from `icu`.
    decimal: char,
    thousands: char,
    direction: Direction,
}

const LANGUAGES: [Language; 4] = [
    Language {
        id: "en",
        name: "English",
        decimal: '.',
        thousands: ',',
        direction: Direction::Ltr,
    },
    Language {
        id: "de",
        name: "Deutsch",
        decimal: ',',
        thousands: '.',
        direction: Direction::Ltr,
    },
    Language {
        id: "es",
        name: "Español",
        decimal: ',',
        thousands: '.',
        direction: Direction::Ltr,
    },
    Language {
        id: "ar",
        name: "العربية",
        decimal: '.',
        thousands: ',',
        direction: Direction::Rtl,
    },
];

impl Language {
    /// `v` with two decimals and grouped thousands.
    fn amount(&self, v: f64) -> String {
        let s = format!("{v:.2}");
        let (whole, cents) = s.split_once('.').unwrap_or((&s, "00"));
        let mut out = String::new();
        for (i, c) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) {
                out.push(self.thousands);
            }
            out.push(c);
        }
        format!("{out}{}{cents}", self.decimal)
    }
}

struct Booking {
    language: usize,
    tr: FluentLanguageLoader,
    name: String,
    tickets: u32,
    price: f64,
}

impl Default for Booking {
    fn default() -> Self {
        let mut b = Booking {
            language: 0,
            tr: fluent_language_loader!(),
            name: String::new(),
            tickets: 1,
            price: 1249.5,
        };
        b.set_language(0);
        b
    }
}

/// The language is state like any other: picking one rebuilds the page's texts.
pub fn page() -> Element {
    stateful(Booking::view).into()
}

impl Booking {
    fn set_language(&mut self, i: usize) {
        let id = LANGUAGES[i].id.parse().expect("a language id");
        self.tr
            .load_languages(&Translations, &[id])
            .expect("embedded translations");
        self.language = i;
    }

    fn view(&self, h: Handle<Booking>) -> Element {
        let s = self;
        let (tr, lang) = (&s.tr, &LANGUAGES[s.language]);
        let mut name = vec![
            text_input(s.name.clone())
                .placeholder(fl!(tr, "name-hint"))
                .on_change(h.set(|ui, v| ui.name = v))
                .into(),
        ];
        if !s.name.is_empty() {
            let hello = fl!(tr, "hello", name = s.name.as_str());
            name.push(text(hello).size(16.0).into());
        }
        let tickets = row([
            button(text("−").size(22.0))
                .on_click(h.with(|ui| ui.tickets = ui.tickets.saturating_sub(1)))
                .width(64.0)
                .into(),
            button(text("+").size(22.0))
                .on_click(h.with(|ui| ui.tickets += 1))
                .width(64.0)
                .into(),
            text(fl!(tr, "ticket-count", n = s.tickets))
                .size(18.0)
                .into(),
        ])
        .align(AlignItems::CENTER)
        .gap(12.0);
        let price = number_input(s.price)
            .range(0.0..=100_000.0)
            .decimals(2)
            .decimal_separator(lang.decimal)
            .on_change(h.set(|ui, v| ui.price = v));
        let total = lang.amount(s.price * f64::from(s.tickets));

        let page = column([
            text(fl!(tr, "title")).font(Font::BOLD).size(24.0).into(),
            text(fl!(tr, "intro")).size(15.0).color(Role::Muted).into(),
            section(&fl!(tr, "name"), column(name).gap(8.0).into()),
            section(&fl!(tr, "tickets"), tickets.into()),
            section(&fl!(tr, "price"), price.into()),
            panel(text(fl!(tr, "total", amount = total)).size(18.0).into()),
        ])
        .gap(16.0);
        column([
            // Stays put while the page below turns around.
            segmented(LANGUAGES.map(|l| l.name), s.language)
                .on_change(h.set(|ui, v| ui.set_language(v)))
                .into(),
            provide(lang.direction, page).into(),
        ])
        .gap(16.0)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_follow_the_language() {
        let amounts = LANGUAGES.map(|l| l.amount(1234567.5));
        assert_eq!(
            amounts,
            [
                "1,234,567.50",
                "1.234.567,50",
                "1.234.567,50",
                "1,234,567.50"
            ]
        );
        assert_eq!(LANGUAGES[1].amount(999.0), "999,00");
    }

    #[test]
    fn switching_language_changes_texts_and_plurals() {
        let mut b = Booking::default();
        let counts = [0, 1, 2].map(|i| {
            b.set_language(i);
            b.tr.set_use_isolating(false);
            [1, 2].map(|n: u32| fl!(b.tr, "ticket-count", n = n))
        });
        assert_eq!(
            counts,
            [
                ["1 ticket", "2 tickets"],
                ["1 Fahrkarte", "2 Fahrkarten"],
                ["1 billete", "2 billetes"],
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

    /// The language shown.
    struct Page(usize);

    impl dfui::App for Page {
        fn view(&self) -> Element {
            let language = self.0;
            let booking = move || {
                let mut b = Booking {
                    name: "Ana".into(),
                    tickets: 3,
                    ..Booking::default()
                };
                b.set_language(language);
                b
            };
            column([dfui::widgets::stateful_with(booking, Booking::view).into()])
                .padding(20.0)
                .into()
        }
    }

    #[test]
    #[ignore = "needs a GPU; writes target/localization-*.png for eyeballing"]
    fn snapshot() {
        for (i, l) in LANGUAGES.iter().enumerate() {
            let mut b = dfui::Bench::new(Page(i), (600.0, 640.0));
            b.advance(std::time::Duration::from_secs(2));
            let p = b.shot(1.0);
            let img = image::RgbaImage::from_raw(p.width, p.height, p.rgba).unwrap();
            let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target");
            img.save(format!("{dir}/localization-{}.png", l.id))
                .unwrap();
        }
    }
}
