use std::ops::RangeInclusive;
use std::rc::Rc;

use taffy::{FlexDirection, LengthPercentageAuto, Style};

use super::{Styled, stateful, text_input};
use crate::theme::Role;
use crate::widget::{Element, EventCx, Key, Keyboard, OnChange};

/// A field for a number in `range`; see [`number_input`].
pub struct NumberInput {
    value: f64,
    range: RangeInclusive<f64>,
    decimals: Option<u32>,
    separator: char,
    step: Option<f64>,
    on_change: Option<Rc<OnChange<f64>>>,
    style: Style,
}

/// Text field for a number. What's typed stays as typed ("3.", "-", "2" on
/// the way to "2026") and shows red while it isn't a number in range;
/// `on_change` gets each value that is. Enter, or leaving the field, clamps
/// the draft into range. Keys that can't make a number are ignored: letters,
/// a minus when the range has no negatives, digits past what the range and
/// [`decimals`](NumberInput::decimals) allow. Padding and a minimum height
/// are the field's, as on a `text_input`.
#[doc = example!("number_input")]
pub fn number_input(value: f64) -> NumberInput {
    NumberInput {
        value,
        range: f64::NEG_INFINITY..=f64::INFINITY,
        decimals: None,
        separator: '.',
        step: None,
        on_change: None,
        style: Style {
            flex_direction: FlexDirection::Column,
            ..text_input("").style_mut().clone()
        },
    }
}

impl NumberInput {
    /// Values `on_change` may report; any finite number by default.
    pub fn range(mut self, r: RangeInclusive<f64>) -> Self {
        self.range = r;
        self
    }
    /// Shows the value with `n` decimals, "12.50", and reports values rounded
    /// to them; 0 takes whole numbers only. Without it the value shows at
    /// most 10 decimals, so `0.1 + 0.2` shows as 0.3.
    pub fn decimals(mut self, n: u32) -> Self {
        self.decimals = Some(n);
        self
    }
    /// Decimal separator to show and accept, e.g. `','` for German; `.` is
    /// accepted too. Changing it rewrites the text shown.
    pub fn decimal_separator(mut self, c: char) -> Self {
        self.separator = c;
        self
    }
    /// Up and Down add and take `step` while the field is focused, within
    /// the range.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }
    /// Called with each valid value typed, and the clamped one on Enter or
    /// when the field is left.
    pub fn on_change(mut self, f: impl Fn(&mut EventCx, f64) + 'static) -> Self {
        self.on_change = Some(Rc::new(Box::new(f)));
        self
    }
}

/// What was typed, with the value and separator it was typed over; when the
/// app changes either, the draft is dropped.
type Draft = Option<(f64, char, String)>;

/// Whether `to` is `from` with one stretch of it removed.
fn deletes(from: &str, to: &str) -> bool {
    let start = from
        .bytes()
        .zip(to.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    to.len() < from.len() && from.ends_with(&to[start..])
}

struct Rules {
    range: RangeInclusive<f64>,
    decimals: Option<u32>,
    separator: char,
}

impl Rules {
    fn parse(&self, s: &str) -> Option<f64> {
        s.trim()
            .replace(self.separator, ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }

    fn show(&self, v: f64) -> String {
        // + 0.0 turns -0 into 0.
        let v = v + 0.0;
        let s = match self.decimals {
            Some(n) => format!("{v:.*}", n as usize),
            None => {
                let s = format!("{v:.10}");
                s.trim_end_matches('0').trim_end_matches('.').to_owned()
            }
        };
        s.replace('.', self.separator.encode_utf8(&mut [0; 4]))
    }

    /// `v` rounded to the decimals and clamped into range.
    fn fit(&self, v: f64) -> f64 {
        let v = match self.decimals {
            Some(n) => {
                let k = 10f64.powi(n as i32);
                (v * k).round() / k
            }
            None => v,
        };
        v.max(*self.range.start()).min(*self.range.end())
    }

    /// Whether typing may leave `s` in the field: on its way to a number.
    fn accepts(&self, s: &str) -> bool {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let s = &s.replace(self.separator, ".");
        let s = match s.strip_prefix('-') {
            Some(rest) if lo < 0.0 => rest,
            _ => s,
        };
        let biggest = lo.abs().max(hi.abs());
        let int_cap = match biggest.is_finite() {
            true => (biggest.trunc() as u64).to_string().len(),
            false => 15,
        };
        let frac_cap = self.decimals.unwrap_or(10) as usize;
        let digits = |p: &str, cap: usize| p.len() <= cap && p.bytes().all(|b| b.is_ascii_digit());
        match s.split_once('.') {
            Some((int, frac)) => frac_cap > 0 && digits(int, int_cap) && digits(frac, frac_cap),
            None => digits(s, int_cap),
        }
    }
}

impl Styled for NumberInput {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl From<NumberInput> for Element {
    fn from(n: NumberInput) -> Self {
        let NumberInput {
            value,
            range,
            decimals,
            separator,
            step,
            on_change,
            mut style,
        } = n;
        let padding = std::mem::replace(&mut style.padding, <Style>::default().padding);
        let min_height =
            std::mem::replace(&mut style.min_size.height, LengthPercentageAuto::auto());
        let rules = Rc::new(Rules {
            range,
            decimals,
            separator,
        });
        let mut s = stateful(move |draft: &Draft, h| {
            let shown = match draft {
                Some((v, c, s)) if *v == value && *c == separator => s.clone(),
                _ => rules.show(value),
            };
            let typed = rules.parse(&shown);
            let valid = typed.is_some_and(|v| rules.range.contains(&v));
            let (r, f) = (rules.clone(), on_change.clone());
            let (f2, f3, f4) = (on_change.clone(), on_change.clone(), on_change.clone());
            let clamped = rules.fit(typed.unwrap_or(value));
            let edited = matches!(draft, Some((v, c, _)) if *v == value && *c == separator);
            let (r2, base) = (rules.clone(), typed.unwrap_or(value));
            let r3 = rules.clone();
            let mut field = text_input(shown)
                .keyboard(Keyboard::Number)
                // Deleting is always fine, even from a value longer than allowed.
                .accept(move |old, new| deletes(old, new) || r3.accepts(new))
                .on_change(move |cx, s| {
                    let v = r
                        .parse(&s)
                        .filter(|v| r.range.contains(v))
                        .map(|v| r.fit(v));
                    if let (Some(v), Some(f)) = (v, &f) {
                        f(cx, v);
                    }
                    let over = v.unwrap_or(value);
                    cx.update(h, move |d: &mut Draft| *d = Some((over, separator, s)));
                })
                .on_submit(move |cx: &mut EventCx| {
                    if let Some(f) = &f2 {
                        f(cx, clamped);
                    }
                    cx.update(h, |d: &mut Draft| *d = None);
                })
                .on_blur(move |cx: &mut EventCx| {
                    if !edited {
                        return;
                    }
                    if let Some(f) = f3.as_ref().filter(|_| clamped != value) {
                        f(cx, clamped);
                    }
                    cx.update(h, |d: &mut Draft| *d = None);
                });
            if let Some(step) = step {
                field = field.on_arrow(move |cx, k| {
                    let to = r2.fit(base + if k == Key::Up { step } else { -step });
                    if let Some(f) = f4.as_ref().filter(|_| to != value) {
                        f(cx, to);
                    }
                    cx.update(h, |d: &mut Draft| *d = None);
                });
            }
            if !valid {
                field = field.color(Role::Danger);
            }
            field.style_mut().padding = padding;
            field.style_mut().min_size.height = min_height;
            field
        });
        *s.style_mut() = style;
        s.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_without_float_noise_or_with_set_decimals() {
        let rules = |decimals| Rules {
            range: f64::NEG_INFINITY..=f64::INFINITY,
            decimals,
            separator: '.',
        };
        assert_eq!(rules(None).show(0.1 + 0.2), "0.3");
        assert_eq!(rules(None).show(2026.0), "2026");
        assert_eq!(rules(None).show(-0.0), "0");
        assert_eq!(rules(Some(2)).show(12.5), "12.50");
        assert_eq!(rules(Some(0)).show(2.6), "3");
    }

    #[test]
    fn only_removing_a_stretch_counts_as_deleting() {
        assert!(deletes("12345", "125"));
        assert!(deletes("12345", ""));
        assert!(!deletes("15.00", "-"));
        assert!(!deletes("12", "12"));
    }
}
