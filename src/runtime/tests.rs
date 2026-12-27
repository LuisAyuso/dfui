use super::*;
use crate::render::{damage, render_offscreen};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use crate::Theme;
use crate::path::{Path, Shape};
use crate::text::Font;
use crate::widget::{Handle, PaintCx, Scope, Widget};
use crate::widgets::{
    Snapshot, Styled, backdrop, button, column, dialog, dropdown, future_builder, icon,
    icon_button, number_input, offset, on_back, on_key, overlays, popup, provide, radio, row,
    scroll, segmented, slider, snackbar, spacer, stateful, stream_builder, text, text_input,
    toggle, tooltip, watch,
};

/// State of the root `stateful`.
fn root<S: Default + 'static, A: App>(rt: &mut Runtime<A>) -> &mut S {
    let id = rt.ids[0];
    rt.states.get_mut(&id).unwrap().get::<S>()
}

#[derive(Default)]
struct Counter {
    dark: Cell<bool>,
}

impl App for Counter {
    fn view(&self) -> Element {
        stateful(|_: &i32, h| {
            button(text("+"))
                .on_click(h.with(|ui| *ui += 1))
                .height(40.0)
        })
        .into()
    }
    fn background(&self) -> Color {
        if self.dark.get() {
            Color::BLACK
        } else {
            Color::WHITE
        }
    }
}

#[test]
fn button_click_updates_only_when_released_inside() {
    let mut rt = Runtime::new(Counter::default());
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    assert_eq!(*root::<i32, _>(&mut rt), 1);
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 100.0 });
    assert_eq!(*root::<i32, _>(&mut rt), 1);
    rt.dispatch(Event::PointerDown { x: 10.0, y: 100.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    assert_eq!(*root::<i32, _>(&mut rt), 1);
}

struct Field;

impl App for Field {
    fn view(&self) -> Element {
        stateful(|v: &String, h| text_input(v.clone()).on_change(h.set(|ui, v| *ui = v))).into()
    }
}

fn field(rt: &mut Runtime<Field>) -> String {
    root::<String, _>(rt).clone()
}

/// Two screens whose fields land in the same tree slot, so share an id.
struct Screens;

#[derive(Default)]
struct TwoFields {
    second: bool,
    a: String,
    b: String,
}

impl App for Screens {
    fn view(&self) -> Element {
        stateful(|s: &TwoFields, h| match s.second {
            false => text_input(s.a.clone()).on_change(h.set(|ui, v| ui.a = v)),
            true => text_input(s.b.clone()).on_change(h.set(|ui, v| ui.b = v)),
        })
        .into()
    }
}

struct Year;

impl App for Year {
    fn view(&self) -> Element {
        crate::widgets::stateful_with(
            || 2021.0,
            |&y: &f64, h| {
                number_input(y)
                    .range(1990.0..=2100.0)
                    .on_change(h.set(|ui, v| *ui = v))
            },
        )
        .into()
    }
}

#[test]
fn number_input_keeps_out_of_range_drafts_until_valid() {
    let mut rt = Runtime::new(Year);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Key(Key::SelectAll));
    for (typed, year) in [("2", 2021.0), ("0", 2021.0), ("2", 2021.0), ("6", 2026.0)] {
        rt.dispatch(Event::Text(typed.into()));
        assert_eq!(*root::<f64, _>(&mut rt), year, "after {typed}");
    }
    rt.dispatch(Event::Text("9".into()));
    assert_eq!(
        *root::<f64, _>(&mut rt),
        2026.0,
        "no fifth digit below 2100"
    );
    rt.dispatch(Event::Key(Key::SelectAll));
    rt.dispatch(Event::Text("3000".into()));
    assert_eq!(*root::<f64, _>(&mut rt), 2026.0, "3000 is out of range");
    rt.dispatch(Event::Key(Key::Enter));
    assert_eq!(*root::<f64, _>(&mut rt), 2100.0, "Enter clamps");
    rt.dispatch(Event::Text("x".into()));
    assert_eq!(
        *root::<f64, _>(&mut rt),
        2100.0,
        "typed after the clamped value"
    );
}

struct Price(f64, Option<u32>);

impl App for Price {
    fn view(&self) -> Element {
        let (start, decimals) = (self.0, self.1);
        crate::widgets::stateful_with(
            move || start,
            move |&p: &f64, h| {
                let mut n = number_input(p).range(0.0..=100.0).step(0.25);
                if let Some(d) = decimals {
                    n = n.decimals(d);
                }
                n.on_change(h.set(|ui, v| *ui = v))
            },
        )
        .into()
    }
}

fn typed(rt: &mut Runtime<Price>, keys: &[&str]) -> f64 {
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Key(Key::SelectAll));
    for k in keys {
        rt.dispatch(Event::Text((*k).into()));
    }
    *root::<f64, _>(rt)
}

#[test]
fn number_input_ignores_keys_that_cannot_make_a_number() {
    let mut rt = Runtime::new(Price(0.0, Some(2)));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    assert_eq!(typed(&mut rt, &["1", "a", "5"]), 15.0, "a letter");
    assert_eq!(
        typed(&mut rt, &["-", "7"]),
        7.0,
        "a minus below no negatives"
    );
    assert_eq!(
        typed(&mut rt, &["1", "0", "0", "0"]),
        100.0,
        "a fourth digit"
    );
    assert_eq!(
        typed(&mut rt, &["1", ".", "2", "5", "9"]),
        1.25,
        "a third decimal"
    );
    let mut rt = Runtime::new(Price(0.0, Some(0)));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    assert_eq!(
        typed(&mut rt, &["4", ".", "5"]),
        45.0,
        "a point with no decimals"
    );
}

#[test]
fn number_input_rounds_to_its_decimals_and_steps() {
    let mut rt = Runtime::new(Price(12.5, Some(2)));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Key(Key::Up));
    assert_eq!(*root::<f64, _>(&mut rt), 12.75);
    rt.dispatch(Event::Key(Key::Down));
    rt.dispatch(Event::Key(Key::Down));
    assert_eq!(*root::<f64, _>(&mut rt), 12.25);
    assert_eq!(typed(&mut rt, &["9", "9", ".", "9"]), 99.9);
    rt.dispatch(Event::Key(Key::Up));
    assert_eq!(*root::<f64, _>(&mut rt), 100.0, "within the range");
}

struct Comma;

impl App for Comma {
    fn view(&self) -> Element {
        stateful(|&(price, point): &(f64, bool), h| {
            number_input(price)
                .decimal_separator(if point { '.' } else { ',' })
                .on_change(h.set(|ui: &mut (f64, bool), v| ui.0 = v))
        })
        .into()
    }
}

#[test]
fn number_input_takes_its_decimal_separator_or_a_point() {
    let mut rt = Runtime::new(Comma);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    for (typed, price) in [("3,5", 3.5), ("4.5", 4.5), ("5,5", 5.5)] {
        rt.dispatch(Event::Key(Key::SelectAll));
        rt.dispatch(Event::Text(typed.into()));
        assert_eq!(root::<(f64, bool), _>(&mut rt).0, price, "{typed}");
    }
    root::<(f64, bool), _>(&mut rt).1 = true;
    rt.rebuild();
    // The field now shows "5.5", so typing on goes on from there.
    rt.dispatch(Event::Key(Key::End));
    rt.dispatch(Event::Text("2".into()));
    assert_eq!(root::<(f64, bool), _>(&mut rt).0, 5.52);
}

#[test]
fn leaving_a_number_input_clamps_the_draft() {
    let year = |rt: &mut Runtime<Year>| *root::<f64, _>(rt);
    let mut rt = Runtime::new(Year);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let enter = |rt: &mut Runtime<Year>, typed: &str| {
        rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
        rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
        rt.dispatch(Event::Key(Key::SelectAll));
        rt.dispatch(Event::Text(typed.into()));
    };
    let leave = |rt: &mut Runtime<Year>| {
        rt.dispatch(Event::PointerDown { x: 10.0, y: 190.0 });
        rt.dispatch(Event::PointerUp { x: 10.0, y: 190.0 });
    };
    enter(&mut rt, "3000");
    assert_eq!(year(&mut rt), 2021.0, "still typing");
    // Another tap in the field doesn't leave it.
    rt.dispatch(Event::PointerDown { x: 12.0, y: 10.0 });
    assert_eq!(year(&mut rt), 2021.0);
    leave(&mut rt);
    assert_eq!(year(&mut rt), 2100.0);
    enter(&mut rt, "x");
    leave(&mut rt);
    assert_eq!(year(&mut rt), 2100.0, "no number: back to the last value");
    enter(&mut rt, "2050");
    leave(&mut rt);
    assert_eq!(year(&mut rt), 2050.0);
}

#[test]
fn tab_blurs_the_field_it_leaves() {
    struct Two(Rc<Cell<u32>>);
    impl App for Two {
        fn view(&self) -> Element {
            let n = self.0.clone();
            let a = text_input("a").on_change(|_, _| {});
            let b = text_input("b").on_change(|_, _| {});
            column([a.on_blur(move |_| n.set(n.get() + 1)).into(), b.into()]).into()
        }
    }
    let n = Rc::new(Cell::new(0));
    let mut rt = Runtime::new(Two(n.clone()));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    for (step, want) in [0, 1, 1, 2].into_iter().enumerate() {
        rt.tab(true);
        assert_eq!(n.get(), want, "after tab {step}");
    }
}

#[test]
fn text_input_types_at_the_end_of_text_it_did_not_write() {
    let mut rt = Runtime::new(Screens);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("abc".into()));
    rt.dispatch(Event::Key(Key::Home));
    let s = root::<TwoFields, _>(&mut rt);
    (s.second, s.b) = (true, "hello".into());
    rt.rebuild();
    rt.dispatch(Event::Text("x".into()));
    assert_eq!(root::<TwoFields, _>(&mut rt).b, "hellox");
}

#[test]
fn text_input_edits_only_while_focused() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::Text("x".into()));
    assert_eq!(field(&mut rt), "");

    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    for ev in [
        Event::Text("aé".into()),
        Event::Key(Key::Left),
        Event::Text("X".into()),
        Event::Key(Key::Home),
        Event::Key(Key::Delete),
        Event::Key(Key::End),
        Event::Key(Key::Backspace),
    ] {
        rt.dispatch(ev);
    }
    assert_eq!(field(&mut rt), "X");

    rt.dispatch(Event::PointerDown { x: 10.0, y: 190.0 });
    rt.dispatch(Event::Text("z".into()));
    assert_eq!(field(&mut rt), "X");
}

#[test]
fn tapping_the_focused_input_requests_the_keyboard_again() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    for y in [10.0, 10.0, 190.0, 190.0] {
        rt.dispatch(Event::PointerDown { x: 10.0, y });
    }
    let text = Some(Keyboard::Text);
    assert_eq!(rt.ime_requests, [text, text, None]);
}

#[test]
fn a_composition_shows_at_the_caret_until_committed() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("a".into()));
    rt.scene(&mut false);
    let before = rt.ime_area.expect("the focused field reports its caret");

    rt.dispatch(Event::Compose("ni".into()));
    rt.scene(&mut false);
    assert_eq!(field(&mut rt), "a", "a composition isn't in the value");
    assert!(
        rt.ime_area.unwrap().x > before.x,
        "the caret follows the composition"
    );

    rt.dispatch(Event::Compose(String::new()));
    rt.dispatch(Event::Text("你".into()));
    assert_eq!(field(&mut rt), "a你");

    rt.dispatch(Event::PointerDown { x: 10.0, y: 190.0 });
    rt.scene(&mut false);
    assert_eq!(rt.ime_area, None, "nothing focused, no caret");
}

struct Notes(std::ops::RangeInclusive<usize>);

impl App for Notes {
    fn view(&self) -> Element {
        let lines = self.0.clone();
        stateful(move |v: &String, h| {
            text_input(v.clone())
                .lines(lines.clone())
                .on_change(h.set(|ui, v| *ui = v))
                .width(200.0)
        })
        .into()
    }
}

fn notes(lines: std::ops::RangeInclusive<usize>) -> Runtime<Notes> {
    let mut rt = Runtime::new(Notes(lines));
    rt.viewport = (300.0, 400.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 20.0, y: 20.0 });
    rt.dispatch(Event::PointerUp { x: 20.0, y: 20.0 });
    rt
}

fn caret<A: App>(rt: &mut Runtime<A>) -> Rect {
    rt.scene(&mut false);
    rt.ime_area.expect("the focused field reports its caret")
}

#[test]
fn a_field_of_several_lines_grows_then_scrolls_to_its_caret() {
    let mut rt = notes(2..=4);
    let height = |rt: &Runtime<Notes>| rt.placed.last().unwrap().rect.h;
    let (first, two) = (caret(&mut rt), height(&rt));
    assert_eq!(rt.ime_requests, [Some(Keyboard::Multiline)]);
    rt.key_pressed(&WKey::Named(NamedKey::Enter), Some("\r"));
    assert_eq!(root::<String, _>(&mut rt), "\n");
    let second = caret(&mut rt);
    assert_eq!((second.x, height(&rt)), (first.x, two));
    let line = second.y - first.y;
    assert!(line > 10.0);

    // Wraps at the width, and the caret goes along.
    rt.dispatch(Event::Text("words that need more than one line".into()));
    let wrapped = caret(&mut rt);
    assert!(wrapped.y > second.y && height(&rt) > two);

    rt.dispatch(Event::Text("\n\n\n\n".into()));
    let end = caret(&mut rt);
    let four = height(&rt);
    assert!((four - two - 2.0 * line).abs() < 1.5, "no taller than four");
    assert!(end.y + end.h <= four, "in view: {end:?}");
    // The wheel leaves the caret, typing comes back to it.
    rt.dispatch(Event::Wheel {
        x: 20.0,
        y: 20.0,
        dx: 0.0,
        dy: -500.0,
    });
    assert!(caret(&mut rt).y > four);
    rt.dispatch(Event::Text("x".into()));
    assert_eq!(caret(&mut rt).y, end.y);
}

#[test]
fn arrows_and_clicks_move_across_lines() {
    let mut rt = notes(3..=3);
    rt.dispatch(Event::Text("mmmm\nm\nmmmm".into()));
    let end = caret(&mut rt);
    let key = |rt: &mut Runtime<Notes>, k| {
        assert!(rt.dispatch(Event::Key(k)));
        caret(rt)
    };
    let short = key(&mut rt, Key::Up);
    assert!(short.y < end.y && short.x < end.x);
    let top = key(&mut rt, Key::Up);
    assert_eq!(top.x, end.x, "back in the column it came from");
    let home = key(&mut rt, Key::Home);
    assert_eq!(home.y, top.y);
    assert_eq!(key(&mut rt, Key::End).x, top.x);
    assert_eq!(key(&mut rt, Key::Right).y, short.y);

    // A click right of the short line goes to its end.
    let y = short.y + 5.0;
    rt.dispatch(Event::PointerDown { x: 150.0, y });
    rt.dispatch(Event::PointerUp { x: 150.0, y });
    assert_eq!(caret(&mut rt), short);
    rt.mods = ModifiersState::SHIFT;
    rt.dispatch(Event::Key(Key::Up));
    rt.dispatch(Event::Key(Key::Copy));
    rt.mods = ModifiersState::empty();
    assert_eq!(rt.clipboard.get().as_deref(), Some("mmm\nm"));
}

#[test]
fn pasted_line_breaks_stay_only_in_a_field_of_several_lines() {
    let paste = |rt: &mut Runtime<Notes>| {
        rt.clipboard.set("a\r\nb\nc".into());
        let id = rt.focused.unwrap();
        rt.edit(super::edit_menu::Edit::Paste, id, (20.0, 20.0));
        root::<String, _>(rt).clone()
    };
    assert_eq!(paste(&mut notes(2..=4)), "a\nb\nc");

    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("a\nb".into()));
    assert_eq!(field(&mut rt), "ab");
    rt.dispatch(Event::Key(Key::SelectAll));
    rt.dispatch(Event::Text("\n".into()));
    assert_eq!(field(&mut rt), "ab", "Return doesn't replace the selection");
}

#[test]
fn the_caret_goes_where_the_input_method_puts_it() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("a".into()));
    let start = caret(&mut rt).x;
    let mut at = |c: Option<std::ops::Range<usize>>| {
        rt.dispatch(Event::Compose("日本語".into()));
        rt.dispatch(Event::ComposeCaret(c));
        caret(&mut rt).x
    };
    assert_eq!(at(Some(0..0)), start);
    let one = at(Some(3..3));
    assert!(one > start);
    assert_eq!(at(Some(0..3)), one, "after the part it is working on");
    let end = at(Some(9..9));
    assert!(end > one);
    assert_eq!(at(Some(0..99)), end);
    assert_eq!(at(None), end, "hidden, candidates still open there");
    rt.dispatch(Event::Compose("日本語".into()));
    assert_eq!(caret(&mut rt).x, end, "at the end unless told");
}

struct Shouting;

impl App for Shouting {
    fn view(&self) -> Element {
        stateful(|v: &String, h| {
            text_input(v.clone()).on_change(h.set(|ui, v: String| *ui = v.to_uppercase()))
        })
        .into()
    }
}

#[test]
fn the_caret_stays_when_the_app_changes_what_is_typed() {
    let mut rt = Runtime::new(Shouting);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("ad".into()));
    rt.dispatch(Event::Key(Key::Left));
    rt.dispatch(Event::Text("b".into()));
    rt.dispatch(Event::Text("c".into()));
    assert_eq!(root::<String, _>(&mut rt), "ABCD");
}

#[test]
fn an_empty_clipboard_leaves_dots_for_paste() {
    use super::edit_menu::Edit;
    let mut rt = Runtime::new(Field);
    rt.viewport = (300.0, 300.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("ab".into()));
    let open = Event::ContextMenu { x: 290.0, y: 20.0 };
    rt.dispatch(open.clone());
    assert_eq!(tap_menu(&mut rt, 0), Edit::Paste);
    assert!(rt.menu.is_some(), "the dots do nothing");
    assert_eq!(field(&mut rt), "ab");
    rt.dispatch(Event::Back);

    rt.clipboard.set("c".into());
    rt.dispatch(open);
    assert_eq!(tap_menu(&mut rt, 0), Edit::Paste);
    assert_eq!(field(&mut rt), "abc");
}

/// Taps item `i` of the open edit menu.
fn tap_menu<A: App>(rt: &mut Runtime<A>, i: usize) -> super::edit_menu::Edit {
    let m = rt.menu.as_ref().expect("the edit menu is open");
    let (r, e) = (m.cell(rt.window_rect(), i), m.item(i));
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.dispatch(Event::PointerDown { x, y });
    rt.dispatch(Event::PointerUp { x, y });
    e
}

#[test]
fn the_edit_menu_cuts_copies_and_pastes() {
    use super::edit_menu::Edit;
    let mut rt = Runtime::new(Field);
    rt.viewport = (300.0, 300.0);
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("hello world".into()));

    // Held still on "hello": the word is selected and the menu opens.
    rt.dispatch(Event::PointerDown { x: 20.0, y: 20.0 });
    task::set_clock(Some(t + Duration::from_millis(600)));
    rt.fire_timers();
    rt.dispatch(Event::PointerUp { x: 20.0, y: 20.0 });
    assert_eq!(tap_menu(&mut rt, 1), Edit::Copy);
    assert!(rt.menu.is_none(), "an item closes the menu");
    assert_eq!(rt.clipboard.get().as_deref(), Some("hello"));

    // A mouse held still is a slow click: no menu.
    rt.mouse = true;
    rt.dispatch(Event::PointerDown { x: 20.0, y: 20.0 });
    task::set_clock(Some(t + Duration::from_millis(1200)));
    rt.fire_timers();
    rt.dispatch(Event::PointerUp { x: 20.0, y: 20.0 });
    assert!(rt.menu.is_none(), "only a finger's long press opens it");

    // A right click at the end: nothing selected, so paste and select all.
    rt.dispatch(Event::Key(Key::End));
    rt.dispatch(Event::ContextMenu { x: 290.0, y: 20.0 });
    assert_eq!(tap_menu(&mut rt, 0), Edit::Paste);
    assert_eq!(field(&mut rt), "hello worldhello");

    rt.dispatch(Event::ContextMenu { x: 290.0, y: 20.0 });
    assert_eq!(tap_menu(&mut rt, 1), Edit::SelectAll);
    assert_eq!(
        tap_menu(&mut rt, 0),
        Edit::Cut,
        "it comes back offering cut"
    );
    assert_eq!(field(&mut rt), "");

    // A press anywhere else closes it; Back too.
    rt.dispatch(Event::ContextMenu { x: 100.0, y: 20.0 });
    rt.dispatch(Event::PointerDown { x: 150.0, y: 250.0 });
    assert!(rt.menu.is_none());
    task::set_clock(None);
}

struct ScrollInOverlays;

impl App for ScrollInOverlays {
    fn view(&self) -> Element {
        overlays(|_| {
            column([
                scroll(spacer().height(1000.0)).grow(1.0).into(),
                button(text("after")).height(40.0).into(),
            ])
            .fill()
        })
        .fill()
        .into()
    }
}

#[test]
fn scroll_inside_overlays_keeps_later_widgets_on_screen() {
    let mut rt = Runtime::new(ScrollInOverlays);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let last = rt.placed.last().unwrap().rect;
    assert!(last.y + last.h <= 200.0, "pushed off screen: {last:?}");
}

struct EqualRow;

impl App for EqualRow {
    fn view(&self) -> Element {
        row([
            button(text("a")).fill().into(),
            button(text("a longer one")).fill().into(),
        ])
        .into()
    }
}

#[test]
fn filling_siblings_in_a_row_get_equal_widths() {
    let mut rt = Runtime::new(EqualRow);
    rt.viewport = (300.0, 100.0);
    rt.relayout();
    let w: Vec<f32> = rt.placed.iter().map(|p| p.rect.w).collect();
    assert_eq!((w[1], w[3]), (150.0, 150.0), "{w:?}");
}

struct Menu;

impl App for Menu {
    fn view(&self) -> Element {
        stateful(|&v: &usize, h| {
            dropdown((0..30).map(|i| i.to_string()), v).on_change(h.set(|ui, v| *ui = v))
        })
        .into()
    }
}

#[test]
fn long_dropdown_scrolls_to_its_last_option() {
    let mut rt = Runtime::new(Menu);
    rt.viewport = (200.0, 800.0);
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    task::set_clock(Some(t + Duration::from_secs(1)));
    rt.reposition();
    let menu = rt.placed.iter().find(|p| p.rect.h == 320.0).unwrap().rect;
    let (x, y) = (menu.x + 10.0, menu.y + menu.h - 10.0);
    rt.dispatch(Event::PointerDown { x, y });
    for dy in [50.0, 5000.0] {
        rt.dispatch(Event::PointerMove { x, y: y - dy });
    }
    rt.dispatch(Event::PointerUp { x, y: y - 5000.0 });
    assert_eq!(*root::<usize, _>(&mut rt), 0, "a drag doesn't choose");
    // Once it has sprung back from past the end.
    task::set_clock(Some(t + Duration::from_secs(3)));
    rt.reposition();
    rt.dispatch(Event::PointerDown { x, y });
    rt.dispatch(Event::PointerUp { x, y });
    task::set_clock(None);
    assert_eq!(*root::<usize, _>(&mut rt), 29);
}

struct Disabled;

impl App for Disabled {
    fn view(&self) -> Element {
        stateful(|_: &i32, h| {
            let bump = h.with(|ui| *ui += 1);
            column([
                button(text("+"))
                    .enabled(false)
                    .on_click(bump.clone())
                    .height(40.0)
                    .into(),
                icon(&Shape::new(
                    Path::polygon(&[[0.0, 0.0], [24.0, 0.0], [0.0, 24.0]]),
                    Rect::new(0.0, 0.0, 24.0, 24.0),
                ))
                .enabled(false)
                .on_click(bump)
                .into(),
            ])
        })
        .into()
    }
}

#[test]
fn disabled_button_and_icon_ignore_taps() {
    let mut rt = Runtime::new(Disabled);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    for y in [10.0, 50.0] {
        rt.dispatch(Event::PointerDown { x: 10.0, y });
        rt.dispatch(Event::PointerUp { x: 10.0, y });
    }
    assert_eq!(*root::<i32, _>(&mut rt), 0);
}

struct BackCounter;

impl App for BackCounter {
    fn view(&self) -> Element {
        stateful(|_: &i32, h| column([on_back(h.with(|ui| *ui += 1)).into()])).into()
    }
}

#[test]
fn on_back_runs_and_keeps_the_app_open() {
    let mut rt = Runtime::new(BackCounter);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    assert!(rt.dispatch(Event::Back), "handled, so Android doesn't exit");
    assert_eq!(*root::<i32, _>(&mut rt), 1);
}

struct Keys;

impl App for Keys {
    fn view(&self) -> Element {
        stateful(|_: &Vec<Key>, h| {
            column([
                on_key(h.set(|ui, v| ui.push(v))).into(),
                text_input("").into(),
            ])
        })
        .into()
    }
}

#[test]
fn commands_reach_on_key_while_a_field_is_focused() {
    let mut rt = Runtime::new(Keys);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let ctrl = winit::keyboard::ModifiersState::CONTROL;
    let shift = winit::keyboard::ModifiersState::SHIFT;
    rt.mods = if cfg!(target_os = "macos") {
        winit::keyboard::ModifiersState::SUPER
    } else {
        ctrl
    };
    let field = rt.placed.last().unwrap().rect;
    let (x, y) = (field.x + 5.0, field.y + 5.0);
    // As winit reports them: the text leaves Ctrl out.
    rt.key_pressed(&WKey::Character("v".into()), Some("v"));
    rt.key_pressed(&WKey::Character("z".into()), Some("z"));
    rt.dispatch(Event::PointerDown { x, y });
    rt.dispatch(Event::PointerUp { x, y });
    rt.key_pressed(&WKey::Character("s".into()), Some("s"));
    rt.mods |= shift;
    rt.key_pressed(&WKey::Character("Z".into()), Some("Z"));
    assert_eq!(
        *root::<Vec<Key>, _>(&mut rt),
        ['v', 'z', 's', 'Z'].map(Key::Command)
    );
}

#[test]
fn keys_reach_on_key_unless_a_field_is_focused() {
    let mut rt = Runtime::new(Keys);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::Key(Key::Down));
    rt.key_pressed(&WKey::Named(NamedKey::Enter), None);
    rt.key_pressed(&WKey::Character("q".into()), Some("q"));
    assert_eq!(
        *root::<Vec<Key>, _>(&mut rt),
        [Key::Down, Key::Enter, Key::Char('q')]
    );
    let field = rt.placed.last().unwrap().rect;
    let (x, y) = (field.x + 5.0, field.y + 5.0);
    rt.dispatch(Event::PointerDown { x, y });
    rt.dispatch(Event::PointerUp { x, y });
    rt.dispatch(Event::Key(Key::Left));
    rt.key_pressed(&WKey::Character("q".into()), Some("q"));
    assert_eq!(
        root::<Vec<Key>, _>(&mut rt).len(),
        3,
        "the focused field took them"
    );
    rt.dispatch(Event::Key(Key::Up));
    assert_eq!(
        root::<Vec<Key>, _>(&mut rt)[3],
        Key::Up,
        "but lets Up through"
    );
}

struct TwoButtons;

impl App for TwoButtons {
    fn view(&self) -> Element {
        stateful(|_: &Vec<u8>, h| {
            let press = move |n: u8| h.with(move |ui| ui.push(n));
            column([
                button(text("a")).on_click(press(1)).into(),
                text("not focusable").into(),
                button(text("b")).on_click(press(2)).into(),
            ])
        })
        .into()
    }
}

#[test]
fn tab_walks_focusable_widgets_and_enter_or_space_presses_them() {
    let mut rt = Runtime::new(TwoButtons);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let tab = |rt: &mut Runtime<TwoButtons>| rt.key_pressed(&WKey::Named(NamedKey::Tab), None);
    let enter = WKey::Named(NamedKey::Enter);
    tab(&mut rt);
    rt.key_pressed(&enter, None);
    tab(&mut rt);
    rt.key_pressed(&WKey::Character(" ".into()), Some(" "));
    // Past the last one it wraps; Shift+Tab goes back.
    tab(&mut rt);
    rt.key_pressed(&enter, None);
    rt.mods = ModifiersState::SHIFT;
    tab(&mut rt);
    rt.key_pressed(&enter, None);
    assert_eq!(*root::<Vec<u8>, _>(&mut rt), [1, 2, 1, 2]);
    assert!(rt.focus_visible, "the ring shows after Tab");
    rt.dispatch(Event::PointerDown { x: 199.0, y: 199.0 });
    assert_eq!(rt.focused, None, "a tap elsewhere drops focus");
}

struct Log;

impl App for Log {
    fn view(&self) -> Element {
        stateful(|&extra: &f32, _| scroll(spacer().height(1000.0 + extra)).stick_to_end()).into()
    }
}

#[test]
fn stick_to_end_follows_until_scrolled_away() {
    // Held still, before the wheel's bounce at the end shows.
    task::set_clock(Some(Instant::now()));
    let mut rt = Runtime::new(Log);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let grow = |rt: &mut Runtime<Log>| {
        *root::<f32, _>(rt) += 100.0;
        rt.rebuild();
        rt.relayout();
        let content = rt.placed[2].rect;
        content.y + content.h
    };
    let wheel = |rt: &mut Runtime<Log>, dy| {
        rt.dispatch(Event::Wheel {
            x: 10.0,
            y: 10.0,
            dx: 0.0,
            dy,
        });
    };
    assert_eq!(grow(&mut rt), 200.0, "follows");
    wheel(&mut rt, -50.0);
    assert_eq!(grow(&mut rt), 350.0, "stays where the user went");
    wheel(&mut rt, 1e5);
    assert_eq!(grow(&mut rt), 200.0, "follows again");
    task::set_clock(None);
}

struct SelectedMenu;

impl App for SelectedMenu {
    fn view(&self) -> Element {
        dropdown((0..30).map(|i| i.to_string()), 25).into()
    }
}

#[test]
fn long_dropdown_opens_at_the_selected_option() {
    let mut rt = Runtime::new(SelectedMenu);
    rt.viewport = (200.0, 800.0);
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    task::set_clock(Some(t + Duration::from_secs(1)));
    rt.reposition();
    task::set_clock(None);
    let k = rt.placed.iter().position(|p| p.rect.h == 320.0).unwrap();
    let (menu, row) = (rt.placed[k].rect, rt.placed[k + 2 + 2 * 25].rect);
    assert!(
        row.y >= menu.y && row.y + row.h <= menu.y + menu.h,
        "{row:?} outside {menu:?}"
    );
}

#[derive(Clone, Default)]
struct AccentProbe(Rc<Cell<Color>>);

impl Widget for AccentProbe {
    fn style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size::from_lengths(10.0, 10.0),
            ..taffy::Style::default()
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        self.0.set(cx.theme.accent);
    }
}

struct Themed([AccentProbe; 3]);

const APP_ACCENT: Color = Color::hex(0x112233);
const INNER_ACCENT: Color = Color::hex(0x445566);

impl App for Themed {
    fn view(&self) -> Element {
        let [a, b, c] = self.0.clone();
        let inner = Theme {
            accent: INNER_ACCENT,
            ..Theme::default()
        };
        column([
            Element::new(a),
            provide(inner, column([Element::new(b)])).into(),
            Element::new(c),
        ])
        .into()
    }
    fn theme(&self) -> Theme {
        Theme {
            accent: APP_ACCENT,
            ..Theme::default()
        }
    }
}

#[test]
fn a_provided_theme_applies_only_inside_its_subtree() {
    let probes: [AccentProbe; 3] = Default::default();
    let mut rt = Runtime::new(Themed(probes.clone()));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.scene(&mut false);
    let seen = probes.map(|p| p.0.get());
    assert_eq!(seen, [APP_ACCENT, INNER_ACCENT, APP_ACCENT]);
}

fn damage_after<A: App>(
    rt: &mut Runtime<A>,
    events: impl IntoIterator<Item = Event>,
) -> Option<Rect> {
    let t = task::now();
    task::set_clock(Some(t));
    let (a, na) = rt.scene(&mut false);
    for ev in events {
        rt.dispatch(ev);
    }
    // Transitions start at the first paint after the event; a second paint
    // a second later shows them settled.
    task::set_clock(Some(t + Duration::from_secs(1)));
    rt.scene(&mut false);
    task::set_clock(Some(t + Duration::from_secs(2)));
    let (b, nb) = rt.scene(&mut false);
    damage(&a, &na, &b, &nb)
}

#[test]
fn interactions_damage_only_the_widget() {
    let mut rt = Runtime::new(Counter::default());
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let hover = damage_after(&mut rt, [Event::PointerMove { x: 10.0, y: 10.0 }]).unwrap();
    // Button is 40px tall; its shadow reaches a few px further.
    assert!(hover.y + hover.h < 50.0, "{hover:?}");
    assert_eq!(
        damage_after(&mut rt, [Event::PointerMove { x: 12.0, y: 10.0 }]),
        None
    );

    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    let field = rt.placed[1].rect;
    let typed = damage_after(&mut rt, [Event::Text("hi".into())]).unwrap();
    assert!(
        typed.h <= field.h + 4.0 && typed.y >= field.y - 2.0,
        "{typed:?} {field:?}"
    );
}

#[test]
fn background_change_damages_everything() {
    let mut rt = Runtime::new(Counter::default());
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let (a, na) = rt.scene(&mut false);
    rt.app.dark.set(true);
    let (b, nb) = rt.scene(&mut false);
    let d = damage(&a, &na, &b, &nb).unwrap();
    assert!(d.w >= 200.0 && d.h >= 200.0, "{d:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn new_device_gets_outlines_already_uploaded_elsewhere() {
    let mut rt = Runtime::new(Counter::default());
    rt.viewport = (40.0, 40.0);
    rt.relayout();
    let (scene, _) = rt.scene(&mut false);
    let draw = |text: &mut Text| render_offscreen(&[(&scene, None)], text, (40, 40), 1.0);
    let first = draw(&mut rt.text);
    // A second device, as after an Android resume, with the same `Text`.
    assert_eq!(draw(&mut rt.text), first);
}

struct Label(Cell<&'static str>);

impl App for Label {
    fn view(&self) -> Element {
        text(self.0.get()).into()
    }
}

#[test]
#[ignore = "needs a GPU"]
fn outlines_stored_after_the_first_frame_reach_the_gpu() {
    let mut rt = Runtime::new(Label(Cell::new("a")));
    rt.viewport = (40.0, 40.0);
    rt.relayout();
    let mut off = crate::render::Offscreen::new((40, 40));
    let (a, _) = rt.scene(&mut false);
    off.draw(&a, &mut rt.text, 1.0, None);
    let first = off.read();
    rt.app.0.set("bq");
    rt.rebuild();
    let (b, _) = rt.scene(&mut false);
    off.draw(&b, &mut rt.text, 1.0, None);
    let fresh = render_offscreen(&[(&b, None)], &mut rt.text, (40, 40), 1.0);
    assert!(off.read() != first, "the new glyphs drew");
    assert!(off.read() == fresh, "same as uploading everything");
}

#[derive(Default)]
struct Controls {
    on: bool,
    level: f32,
    picked: bool,
    seg: usize,
}

struct ControlsApp;

impl App for ControlsApp {
    fn view(&self) -> Element {
        stateful(|s: &Controls, h| {
            column([
                toggle(s.on).on_change(h.set(|ui, v| ui.on = v)).into(),
                slider(s.level, 0.0..=10.0)
                    .on_change(h.set(|ui, v| ui.level = v))
                    .width(122.0)
                    .into(),
                radio(s.picked, text("pick"))
                    .on_select(h.with(|ui| ui.picked = true))
                    .into(),
                segmented(["a", "b", "c"], s.seg)
                    .on_change(h.set(|ui, v| ui.seg = v))
                    .width(150.0)
                    .into(),
            ])
            .align(taffy::AlignItems::START)
        })
        .into()
    }
}

#[test]
fn controls_report_taps_and_drags() {
    let mut rt = Runtime::new(ControlsApp);
    rt.viewport = (300.0, 400.0);
    rt.relayout();
    let center = |rt: &Runtime<ControlsApp>, i: usize| {
        let r = rt.placed[i].rect;
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    };
    let tap = |rt: &mut Runtime<ControlsApp>, (x, y): (f32, f32)| {
        rt.dispatch(Event::PointerDown { x, y });
        rt.dispatch(Event::PointerUp { x, y });
    };
    // Pre-order: stateful, column, toggle, slider, radio, its label, segmented.
    let p = center(&rt, 2);
    tap(&mut rt, p);
    assert!(root::<Controls, _>(&mut rt).on);
    tap(&mut rt, p);
    assert!(!root::<Controls, _>(&mut rt).on);

    // 122px wide with a 22px thumb: 100px of travel from x = 11.
    let (_, y) = center(&rt, 3);
    rt.dispatch(Event::PointerDown { x: 61.0, y });
    assert_eq!(
        root::<Controls, _>(&mut rt).level,
        5.0,
        "tap jumps to the middle"
    );
    rt.dispatch(Event::PointerMove {
        x: 81.0,
        y: y + 300.0,
    });
    assert_eq!(
        root::<Controls, _>(&mut rt).level,
        7.0,
        "captured drag follows x only"
    );
    rt.dispatch(Event::PointerMove { x: 500.0, y });
    rt.dispatch(Event::PointerUp { x: 500.0, y });
    assert_eq!(
        root::<Controls, _>(&mut rt).level,
        10.0,
        "clamped to the range"
    );
    rt.dispatch(Event::PointerMove { x: 11.0, y });
    assert_eq!(root::<Controls, _>(&mut rt).level, 10.0, "released");

    let p = center(&rt, 5);
    tap(&mut rt, p);
    assert!(
        root::<Controls, _>(&mut rt).picked,
        "the label is part of the target"
    );

    let seg = rt.placed[6].rect;
    let y = seg.y + seg.h / 2.0;
    tap(&mut rt, (seg.x + seg.w - 5.0, y));
    assert_eq!(root::<Controls, _>(&mut rt).seg, 2);
    rt.dispatch(Event::PointerDown { x: seg.x + 5.0, y });
    rt.dispatch(Event::PointerUp {
        x: seg.x + seg.w / 2.0,
        y,
    });
    assert_eq!(
        root::<Controls, _>(&mut rt).seg,
        2,
        "released over another option"
    );
}

#[derive(Default)]
struct Layers {
    taps: u32,
    ok: u32,
    dismissed: u32,
}

struct LayersApp;

impl App for LayersApp {
    fn view(&self) -> Element {
        stateful(|_: &Layers, h| {
            let ok = button(text("ok")).on_click(h.with(|ui| ui.ok += 1));
            let anchored = column([
                button(text("+"))
                    .on_click(h.with(|ui| ui.taps += 1))
                    .height(40.0)
                    .into(),
                popup(column([]).width(50.0).height(10.0)).into(),
            ]);
            column([
                dialog(ok).on_dismiss(h.with(|ui| ui.dismissed += 1)).into(),
                scroll(anchored).height(60.0).into(),
            ])
            .padding(10.0)
        })
        .into()
    }
}

struct ScreenApp;

impl App for ScreenApp {
    fn view(&self) -> Element {
        column([
            crate::widgets::screen(column([]).height(10.0)).into(),
            crate::widgets::overlay(column([]).height(10.0)).into(),
            crate::widgets::backdrop(column([]).grow(1.0)).into(),
        ])
        .into()
    }
}

#[test]
fn screen_layers_reach_under_the_bars() {
    let mut rt = Runtime::new(ScreenApp);
    rt.viewport = (200.0, 200.0);
    rt.insets = [20.0, 0.0, 10.0, 0.0];
    rt.relayout();
    // Pre-order: column, screen, its sink, content, overlay, sink, content.
    assert_eq!(rt.placed[1].rect, Rect::new(0.0, 0.0, 200.0, 200.0));
    assert_eq!(rt.placed[4].rect, Rect::new(0.0, 20.0, 200.0, 170.0));
    assert_eq!(rt.placed[3].rect.h, 10.0, "screen content hugs itself");
    assert_eq!(
        rt.placed[9].rect,
        Rect::new(0.0, 0.0, 200.0, 200.0),
        "backdrop fills"
    );
}

#[test]
fn layers_float_above_and_take_input_first() {
    let mut rt = Runtime::new(LayersApp);
    rt.viewport = (200.0, 200.0);
    rt.insets = [20.0, 0.0, 10.0, 0.0];
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    // Past the dialog's slide in.
    task::set_clock(Some(t + Duration::from_secs(1)));
    rt.reposition();
    // Pre-order: stateful, column, dialog, sink, card, ok, its text,
    // scroll, anchor column, +, its text, popup, sink, popup content, scrollbar.
    assert_eq!(rt.order, [0, 1, 7, 8, 9, 10, 14, 2, 3, 4, 5, 6, 11, 12, 13]);
    let full = Rect::new(0.0, 0.0, 200.0, 200.0);
    assert_eq!(
        rt.placed[2].rect,
        Rect::new(0.0, 20.0, 200.0, 170.0),
        "window minus bars"
    );
    let anchor = rt.placed[8].rect;
    assert_eq!(rt.placed[11].rect, anchor, "popup covers its parent");
    assert_eq!(rt.placed[12].rect.y, anchor.y + anchor.h + 4.0);
    assert_eq!(rt.placed[12].rect.w, anchor.w, "at least as wide");
    assert_eq!(rt.placed[13].clip, full, "escapes the scroll clip");
    assert_eq!(rt.placed[7].content.height, 40.0, "not scrollable content");

    let tap = |rt: &mut Runtime<LayersApp>, r: Rect, dx: f32, dy: f32| {
        let (x, y) = (r.x + dx, r.y + dy);
        rt.dispatch(Event::PointerDown { x, y });
        rt.dispatch(Event::PointerUp { x, y });
    };
    let (plus, card, ok) = (rt.placed[9].rect, rt.placed[4].rect, rt.placed[5].rect);
    tap(&mut rt, plus, 5.0, 5.0);
    assert_eq!(root::<Layers, _>(&mut rt).taps, 0, "blocked by the modal");
    assert_eq!(root::<Layers, _>(&mut rt).dismissed, 1);
    tap(&mut rt, card, 5.0, 5.0);
    assert_eq!(root::<Layers, _>(&mut rt).dismissed, 1, "inside the card");
    tap(&mut rt, ok, 5.0, 5.0);
    assert_eq!(root::<Layers, _>(&mut rt).ok, 1);
}

struct Host;

impl App for Host {
    fn view(&self) -> Element {
        overlays(|ov| {
            button(text("open")).height(40.0).on_click(move |cx| {
                ov.show(cx, |me| {
                    dialog(button(text("x")).on_click(move |cx| me.close(cx)))
                })
            })
        })
        .into()
    }
}

#[test]
fn controller_animates_overlays_out_then_removes_them() {
    let mut rt = Runtime::new(Host);
    rt.viewport = (200.0, 200.0);
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    let tap = |rt: &mut Runtime<Host>, x: f32, y: f32| {
        rt.dispatch(Event::PointerDown { x, y });
        rt.dispatch(Event::PointerUp { x, y });
    };
    tap(&mut rt, 5.0, 5.0);
    // Pre-order: host, column, open, its text, then per entry: timer,
    // dialog, sink, card, x, its text.
    assert_eq!(rt.ids.len(), 10);
    assert!(rt.placed[7].rect.y >= 200.0, "starts below the window");
    task::set_clock(Some(t + Duration::from_secs(1)));
    rt.reposition();
    assert!(rt.placed[7].rect.y < 200.0, "slid in");

    tap(&mut rt, 5.0, 5.0);
    assert_eq!(rt.ids.len(), 10, "dismissed, still animating out");
    tap(&mut rt, 5.0, 5.0);
    assert_eq!(rt.ids.len(), 16, "a closing overlay lets input through");

    let due = task::fire_timers(task::now()).expect("removal timer");
    task::set_clock(Some(due));
    task::fire_timers(due);
    assert!(rt.drive());
    assert_eq!(rt.ids.len(), 4 + 2 + 6, "the first builds nothing");
}

#[test]
fn back_dismisses_the_topmost_overlay_only() {
    let mut rt = Runtime::new(Host);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    assert!(!rt.dispatch(Event::Back), "nothing to dismiss");
    rt.dispatch(Event::PointerDown { x: 5.0, y: 5.0 });
    rt.dispatch(Event::PointerUp { x: 5.0, y: 5.0 });
    assert!(rt.dispatch(Event::Back), "closes the dialog");
    assert!(
        !rt.dispatch(Event::Back),
        "a closing dialog lets it through"
    );
}

struct Toasts;

impl App for Toasts {
    fn view(&self) -> Element {
        overlays(|ov| {
            button(text("toast")).height(40.0).on_click(move |cx| {
                ov.show(cx, |_| snackbar("one"));
                ov.show(cx, |_| snackbar("two"));
            })
        })
        .into()
    }
}

#[test]
fn snackbars_queue_one_at_a_time() {
    let mut rt = Runtime::new(Toasts);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 5.0, y: 5.0 });
    rt.dispatch(Event::PointerUp { x: 5.0, y: 5.0 });
    task::fire_timers(Instant::now());
    rt.drive();
    // Host, column, button, its text; the first: queue, timer, overlay,
    // sink, bar, text; the second: queue, its empty column.
    assert_eq!(rt.ids.len(), 4 + 6 + 2, "the second waits for the first");
}

struct Anchored;

impl App for Anchored {
    fn view(&self) -> Element {
        let anchor = || column([popup(column([]).width(50.0).height(30.0)).into()]).height(20.0);
        let list = column([anchor().into(), column([]).height(300.0).into()]);
        column([
            scroll(list).height(100.0).into(),
            spacer().grow(1.0).into(),
            anchor().into(),
        ])
        .into()
    }
}

#[test]
fn popups_flip_into_the_window_and_hide_with_their_anchor() {
    let mut rt = Runtime::new(Anchored);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let menus: Vec<usize> = (0..rt.placed.len())
        .filter(|&i| (rt.placed[i].rect.w, rt.placed[i].rect.h) == (50.0, 30.0))
        .collect();
    let [top, bottom] = menus[..] else {
        panic!("two menus, got {menus:?}")
    };
    assert_eq!(rt.placed[top].rect.y, 24.0, "below its anchor");
    assert_eq!(
        rt.placed[bottom].rect.y,
        180.0 - 4.0 - 30.0,
        "flipped above"
    );
    assert!(rt.placed[top].clip.contains(10.0, 30.0));
    rt.dispatch(Event::Wheel {
        x: 10.0,
        y: 10.0,
        dx: 0.0,
        dy: 50.0,
    });
    let clip = rt.placed[top].clip;
    assert!(clip.w * clip.h == 0.0, "anchor scrolled away: {clip:?}");
}

struct Tip;

impl App for Tip {
    fn view(&self) -> Element {
        tooltip(button(text("b")).height(40.0), "tip").into()
    }
}

#[test]
fn tooltip_shows_on_long_press_and_lingers() {
    let mut rt = Runtime::new(Tip);
    rt.viewport = (200.0, 200.0);
    let t = Instant::now();
    let ms = Duration::from_millis;
    task::set_clock(Some(t));
    rt.relayout();
    let tip = rt.placed.len() - 1;
    let at = |rt: &mut Runtime<Tip>, d: u64| {
        task::set_clock(Some(t + ms(d)));
        rt.reposition();
        rt.placed[tip].rect.y.abs() < 1e5
    };
    let lift = |rt: &mut Runtime<Tip>| {
        rt.dispatch(Event::PointerUp { x: 5.0, y: 5.0 });
        rt.dispatch(Event::Leave);
    };
    rt.dispatch(Event::PointerDown { x: 5.0, y: 5.0 });
    assert!(!at(&mut rt, 100), "not on a short press");
    lift(&mut rt);
    assert!(!at(&mut rt, 200), "nor after a tap");
    rt.dispatch(Event::PointerDown { x: 5.0, y: 5.0 });
    assert!(at(&mut rt, 800), "held long enough");
    lift(&mut rt);
    assert!(at(&mut rt, 1500), "lingers after release");
    assert!(!at(&mut rt, 2500), "then hides");
}

#[test]
fn cancelled_touch_ends_a_tooltip_press() {
    let mut rt = Runtime::new(Tip);
    rt.viewport = (200.0, 200.0);
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    let tip = rt.placed.len() - 1;
    let at = |rt: &mut Runtime<Tip>, d: u64| {
        task::set_clock(Some(t + Duration::from_millis(d)));
        rt.reposition();
        rt.placed[tip].rect.y.abs() < 1e5
    };
    rt.touch(1, TouchPhase::Started, 5.0, 5.0);
    assert!(!at(&mut rt, 100), "not held long enough yet");
    rt.touch(1, TouchPhase::Cancelled, 5.0, 5.0);
    assert!(!at(&mut rt, 800), "a cancelled press never shows it");

    rt.touch(1, TouchPhase::Started, 5.0, 5.0);
    assert!(at(&mut rt, 1600), "held long enough");
    rt.touch(1, TouchPhase::Cancelled, 5.0, 5.0);
    assert!(!at(&mut rt, 60_000), "hides without another touch");
}

#[derive(Default)]
struct Pick {
    selected: usize,
    below: u32,
}

struct PickApp;

impl App for PickApp {
    fn view(&self) -> Element {
        stateful(|s: &Pick, h| {
            column([
                dropdown(["a", "b", "c"], s.selected)
                    .on_change(h.set(|ui, v| ui.selected = v))
                    .into(),
                button(text("below"))
                    .height(150.0)
                    .on_click(h.with(|ui| ui.below += 1))
                    .into(),
            ])
        })
        .into()
    }
}

#[test]
fn closed_dropdown_menu_lets_taps_through() {
    let mut rt = Runtime::new(PickApp);
    rt.viewport = (200.0, 300.0);
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    let tap = |rt: &mut Runtime<PickApp>, x: f32, y: f32| {
        rt.dispatch(Event::PointerDown { x, y });
        rt.dispatch(Event::PointerUp { x, y });
    };
    let field = rt.placed[3].rect;
    // Where the menu's second item rests when open.
    let (x, y) = (field.x + 5.0, field.y + field.h + 60.0);
    tap(&mut rt, x, y);
    assert_eq!(
        root::<Pick, _>(&mut rt).below,
        1,
        "no closed menu in the way"
    );
    tap(&mut rt, field.x + 5.0, field.y + 5.0);
    task::set_clock(Some(t + Duration::from_secs(1)));
    rt.reposition();
    tap(&mut rt, x, y);
    let s = root::<Pick, _>(&mut rt);
    assert_eq!((s.below, s.selected), (1, 1), "picked from the open menu");
}

/// Logs, per pointer event it receives, whether the pointer was over it.
struct Probe(Rc<RefCell<Vec<(char, bool)>>>, char);

impl Widget for Probe {
    fn style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size::from_lengths(50.0, 50.0),
            ..Default::default()
        }
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if let Event::PointerDown { x, y }
        | Event::PointerMove { x, y }
        | Event::PointerUp { x, y } = *ev
        {
            self.0.borrow_mut().push((self.1, cx.hit(x, y)));
        }
    }
}

#[derive(Default)]
struct Probes {
    log: Rc<RefCell<Vec<(char, bool)>>>,
    shifted: Cell<bool>,
}

impl App for Probes {
    fn view(&self) -> Element {
        let probe = |c: char| Element::new(Probe(self.log.clone(), c)).key(c as u64);
        let lead = self.shifted.get().then(|| column([]).width(5.0).into());
        row(lead.into_iter().chain([probe('a'), probe('b')])).into()
    }
}

#[test]
fn pointer_events_reach_nodes_under_them_and_the_ones_they_left() {
    let mut rt = Runtime::new(Probes::default());
    rt.viewport = (200.0, 100.0);
    rt.relayout();
    let step = |rt: &mut Runtime<Probes>, ev: Event| {
        rt.dispatch(ev);
        std::mem::take(&mut *rt.app.log.borrow_mut())
    };
    let mv = |x| Event::PointerMove { x, y: 10.0 };
    assert_eq!(step(&mut rt, mv(10.0)), [('a', true)]);
    assert_eq!(
        step(&mut rt, mv(60.0)),
        [('b', true), ('a', false)],
        "a sees it leave"
    );
    assert_eq!(step(&mut rt, mv(70.0)), [('b', true)], "then a is skipped");

    // A press keeps reaching its node however far the pointer goes.
    step(&mut rt, Event::PointerDown { x: 10.0, y: 10.0 });
    assert_eq!(step(&mut rt, mv(150.0)), [('a', false)]);
    assert_eq!(step(&mut rt, mv(160.0)), [('a', false)]);
    let up = step(&mut rt, Event::PointerUp { x: 160.0, y: 10.0 });
    assert_eq!(up, [('a', false)]);
    assert_eq!(step(&mut rt, mv(170.0)), [], "released");

    // A node that moved in a rebuild still sees the pointer leave.
    step(&mut rt, mv(10.0));
    rt.app.shifted.set(true);
    rt.rebuild();
    rt.relayout();
    assert_eq!(step(&mut rt, mv(150.0)), [('a', false)]);
}

struct Long;

impl App for Long {
    fn view(&self) -> Element {
        let rows = (0..10).map(|_| column([]).height(50.0).into());
        column([scroll(column(rows)).grow(1.0).into()]).into()
    }
}

struct Tall;

impl App for Tall {
    fn view(&self) -> Element {
        let rows = (0..100).map(|_| column([]).height(50.0).bg(Color::BLACK).into());
        column([scroll(column(rows)).grow(1.0).into()]).into()
    }
}

#[test]
fn rows_outside_the_scroll_clip_are_not_painted() {
    let mut rt = Runtime::new(Tall);
    rt.viewport = (100.0, 200.0);
    rt.relayout();
    let painted = |rt: &mut Runtime<Tall>| rt.scene(&mut false).0.len();
    // Background plus the rows within the clip and its overdraw margin.
    assert_eq!(painted(&mut rt), 1 + 5);
    rt.dispatch(Event::Wheel {
        x: 10.0,
        y: 10.0,
        dx: 0.0,
        dy: 2000.0,
    });
    let (scene, _) = rt.scene(&mut false);
    assert_eq!(scene.len(), 1 + 6, "rows scrolled into view paint");
}

#[test]
fn wheel_scroll_moves_content_without_relayout() {
    let mut rt = Runtime::new(Long);
    rt.viewport = (100.0, 200.0);
    rt.relayout();
    let row = rt.placed[3].rect;
    rt.measured.clear();
    rt.dispatch(Event::Wheel {
        x: 10.0,
        y: 10.0,
        dx: 0.0,
        dy: 30.0,
    });
    // A cleared taffy result forces a full relayout, which must agree.
    assert_eq!(rt.placed[3].rect.y, row.y - 30.0);
    rt.dispatch(Event::Wheel {
        x: 10.0,
        y: 10.0,
        dx: 0.0,
        dy: 30.0,
    });
    assert_eq!(rt.placed[3].rect.y, row.y - 60.0);
}

#[test]
fn transitions_request_frames_until_settled() {
    let mut rt = Runtime::new(Counter::default());
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let t = Instant::now();
    let frame_at = |ms: u64, rt: &mut Runtime<Counter>| {
        task::set_clock(Some(t + Duration::from_millis(ms)));
        let mut frame = false;
        rt.scene(&mut frame);
        frame
    };
    assert!(!frame_at(0, &mut rt));
    rt.dispatch(Event::PointerMove { x: 10.0, y: 10.0 });
    assert!(frame_at(10, &mut rt), "hover fade starts");
    assert!(frame_at(60, &mut rt), "still fading");
    assert!(!frame_at(500, &mut rt), "settled, loop stops");
}

#[test]
fn caret_moves_and_deletes_whole_graphemes() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    // "a", "e" + combining acute, a flag (two regional indicators), "b".
    rt.dispatch(Event::Text("ae\u{301}\u{1f1ea}\u{1f1f8}b".into()));
    let keys = |rt: &mut Runtime<Field>, keys: &[Key]| {
        for &k in keys {
            rt.dispatch(Event::Key(k));
        }
    };
    // Left twice from the end skips "b", then the whole flag.
    keys(&mut rt, &[Key::Left, Key::Left]);
    rt.dispatch(Event::Text("|".into()));
    assert_eq!(field(&mut rt), "ae\u{301}|\u{1f1ea}\u{1f1f8}b");
    // Backspace removes "|", then "e" together with its accent.
    keys(&mut rt, &[Key::Backspace, Key::Backspace]);
    assert_eq!(field(&mut rt), "a\u{1f1ea}\u{1f1f8}b");
    // Delete removes the whole flag.
    keys(&mut rt, &[Key::Delete]);
    assert_eq!(field(&mut rt), "ab");
}

#[test]
fn selection_extends_with_shift_and_is_replaced_by_edits() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("hello world".into()));
    // Shift+Left x5 selects "world"; typing replaces it.
    rt.mods = ModifiersState::SHIFT;
    for _ in 0..5 {
        rt.dispatch(Event::Key(Key::Left));
    }
    rt.mods = ModifiersState::empty();
    rt.dispatch(Event::Text("there".into()));
    assert_eq!(field(&mut rt), "hello there");
    // Shift+Home selects back to the start; Left collapses to it.
    rt.mods = ModifiersState::SHIFT;
    rt.dispatch(Event::Key(Key::Home));
    rt.mods = ModifiersState::empty();
    rt.dispatch(Event::Key(Key::Left));
    rt.dispatch(Event::Text(">".into()));
    assert_eq!(field(&mut rt), ">hello there");
    // Select all, then Backspace clears it.
    rt.dispatch(Event::Key(Key::SelectAll));
    rt.dispatch(Event::Key(Key::Backspace));
    assert_eq!(field(&mut rt), "");
    // Dragging from the start of new text selects it.
    rt.dispatch(Event::Text("drag".into()));
    rt.dispatch(Event::PointerDown { x: 0.0, y: 10.0 });
    rt.dispatch(Event::PointerMove { x: 190.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 190.0, y: 10.0 });
    rt.dispatch(Event::Text("x".into()));
    assert_eq!(field(&mut rt), "x");
}

#[test]
fn copy_and_cut_take_the_selection() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("héllo wörld".into()));
    rt.dispatch(Event::Key(Key::Copy));
    assert_eq!(rt.clipboard.get(), None, "nothing selected");
    rt.mods = ModifiersState::SHIFT;
    for _ in 0..5 {
        rt.dispatch(Event::Key(Key::Left));
    }
    rt.mods = ModifiersState::empty();
    rt.dispatch(Event::Key(Key::Cut));
    assert_eq!(rt.clipboard.get().as_deref(), Some("wörld"));
    assert_eq!(field(&mut rt), "héllo ");
    rt.dispatch(Event::Key(Key::SelectAll));
    rt.dispatch(Event::Key(Key::Copy));
    assert_eq!(rt.clipboard.get().as_deref(), Some("héllo "));
    assert_eq!(field(&mut rt), "héllo ");
}

#[test]
fn caret_blinks_on_timed_wakeups() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let t = Instant::now();
    let paint_at = |ms: u64, rt: &mut Runtime<Field>| {
        task::set_clock(Some(t + Duration::from_millis(ms)));
        let mut frame = false;
        let n = rt.scene(&mut frame).0.len();
        assert!(!frame, "a blink never asks for every frame");
        n
    };
    let idle = paint_at(0, &mut rt);
    assert_eq!(rt.wake, None, "unfocused fields don't wake");
    // Pressed a while before, so the press's long-press deadline has passed.
    task::set_clock(Some(t - Duration::from_secs(1)));
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    let on = paint_at(100, &mut rt);
    assert_eq!(on, idle + 1, "caret shown");
    assert_eq!(rt.wake, Some(t + Duration::from_millis(600)));
    assert_eq!(paint_at(600, &mut rt), idle, "caret hidden");
    assert_eq!(rt.wake, Some(t + Duration::from_millis(1100)));
    // Typing restarts the cycle with the caret shown.
    rt.dispatch(Event::Text("a".into()));
    let typed = paint_at(700, &mut rt);
    assert_eq!(rt.wake, Some(t + Duration::from_millis(1200)));
    assert!(typed > paint_at(1200, &mut rt), "hidden again 500ms later");
}

#[test]
fn released_drag_flings_and_settles_at_the_edge() {
    let mut rt = Runtime::new(Long);
    rt.viewport = (100.0, 200.0);
    rt.relayout();
    let t = Instant::now();
    let at = |ms: u64| t + Duration::from_millis(ms);
    let offset = |rt: &Runtime<Long>| -rt.placed[3].rect.y;
    let paint_at = |ms: u64, rt: &mut Runtime<Long>| {
        task::set_clock(Some(at(ms)));
        let mut frame = false;
        rt.scene(&mut frame);
        frame
    };
    // Drag up 80px over 64ms: 1250 px/s.
    task::set_clock(Some(at(0)));
    rt.dispatch(Event::PointerDown { x: 50.0, y: 150.0 });
    for i in 1..=4 {
        task::set_clock(Some(at(16 * i)));
        let y = 150.0 - 20.0 * i as f32;
        rt.dispatch(Event::PointerMove { x: 50.0, y });
    }
    rt.dispatch(Event::PointerUp { x: 50.0, y: 70.0 });
    assert_eq!(offset(&rt), 80.0);
    assert!(paint_at(64, &mut rt), "fling animates");
    // 80 + 1250·τ·(1 - e^(-0.1/τ)) at 100ms in, τ = 0.35s.
    let want = 80.0 + 1250.0 * 0.35 * (1.0 - (-0.1f32 / 0.35).exp());
    assert!(paint_at(164, &mut rt));
    assert!(
        (offset(&rt) - want).abs() < 0.5,
        "{} vs {want}",
        offset(&rt)
    );
    // Would travel past the end (300): stops there.
    assert!(paint_at(2000, &mut rt), "the scrollbar leaves");
    assert!(!paint_at(2400, &mut rt), "settled");
    assert_eq!(offset(&rt), 300.0);

    // A drag that pauses before lifting doesn't fling.
    task::set_clock(Some(at(3000)));
    rt.dispatch(Event::PointerDown { x: 50.0, y: 50.0 });
    task::set_clock(Some(at(3016)));
    rt.dispatch(Event::PointerMove { x: 50.0, y: 100.0 });
    task::set_clock(Some(at(3300)));
    rt.dispatch(Event::PointerUp { x: 50.0, y: 100.0 });
    paint_at(3300, &mut rt);
    paint_at(3600, &mut rt);
    assert_eq!(offset(&rt), 250.0);
}

/// A stream fed by hand: items queued, then closed.
#[derive(Clone, Default)]
struct Queue(Rc<RefCell<(VecDeque<u32>, bool)>>);

impl futures_core::Stream for Queue {
    type Item = u32;
    fn poll_next(self: Pin<&mut Self>, _: &mut Context) -> Poll<Option<u32>> {
        let mut q = self.0.borrow_mut();
        match q.0.pop_front() {
            Some(v) => Poll::Ready(Some(v)),
            None if q.1 => Poll::Ready(None),
            None => Poll::Pending,
        }
    }
}

#[derive(Default)]
struct Feed {
    queue: Queue,
    run: Cell<u32>,
    hidden: Cell<bool>,
}

impl App for Feed {
    fn view(&self) -> Element {
        if self.hidden.get() {
            return column([]).into();
        }
        let feed = stream_builder(
            self.run.get(),
            |s: Scope| s.get::<Queue>().unwrap().clone(),
            |snap: &Snapshot<Vec<u32>>| text(format!("{:?}", snap.data)),
        );
        provide(self.queue.clone(), feed).into()
    }
}

fn snap(rt: &mut Runtime<Feed>) -> (Vec<u32>, bool) {
    let id = rt.ids[1];
    let s = rt.states.get_mut(&id).unwrap().get::<Snapshot<Vec<u32>>>();
    (s.data.clone(), s.done)
}

#[test]
fn stream_builder_collects_restarts_and_cancels() {
    let mut rt = Runtime::new(Feed::default());
    assert!(!rt.drive(), "nothing queued yet");
    rt.app.queue.0.borrow_mut().0.extend([1, 2]);
    assert!(rt.drive());
    assert_eq!(snap(&mut rt), (vec![1, 2], false));

    rt.app.run.set(1);
    rt.rebuild();
    assert_eq!(snap(&mut rt), (vec![], false), "new deps start fresh");
    rt.app.queue.0.borrow_mut().0.push_back(3);
    rt.app.queue.0.borrow_mut().1 = true;
    assert!(rt.drive());
    assert_eq!(snap(&mut rt), (vec![3], true));
    rt.rebuild();
    assert!(!rt.drive(), "a finished stream isn't restarted");

    rt.app.hidden.set(true);
    rt.rebuild();
    assert!(rt.tasks.is_empty());
    assert_eq!(Rc::strong_count(&rt.app.queue.0), 1, "stream dropped");
}

struct Answer;

impl App for Answer {
    fn view(&self) -> Element {
        let answer = future_builder(
            (),
            |s: Scope| {
                let x = *s.get::<u32>().unwrap();
                async move { x * 2 }
            },
            |snap: &Snapshot<Option<u32>>| text(format!("{:?}", snap.data)),
        );
        provide(21u32, answer).into()
    }
}

#[test]
fn future_builder_reads_providers_and_resolves() {
    let mut rt = Runtime::new(Answer);
    assert!(rt.drive());
    let id = rt.ids[1];
    let s = rt
        .states
        .get_mut(&id)
        .unwrap()
        .get::<Snapshot<Option<u32>>>();
    assert_eq!((s.data, s.done), (Some(42), true));
}

struct Later;

impl App for Later {
    fn view(&self) -> Element {
        future_builder(
            (),
            |_| async {
                crate::sleep(Duration::from_millis(20)).await;
                7
            },
            |snap: &Snapshot<Option<u32>>| text(format!("{:?}", snap.data)),
        )
        .into()
    }
}

#[test]
fn sleep_resolves_after_its_deadline() {
    let mut rt = Runtime::new(Later);
    assert!(!rt.drive());
    let due = task::fire_timers(Instant::now()).expect("timer registered");
    assert!(!rt.drive(), "polling again doesn't finish early");
    std::thread::sleep(due - Instant::now());
    assert_eq!(task::fire_timers(Instant::now()), None, "fired and removed");
    assert!(rt.drive());
    let id = rt.ids[0];
    let s = rt
        .states
        .get_mut(&id)
        .unwrap()
        .get::<Snapshot<Option<u32>>>();
    assert_eq!(s.data, Some(7));
}

struct Secret;

impl App for Secret {
    fn view(&self) -> Element {
        stateful(|v: &String, h| {
            text_input(v.clone())
                .password()
                .on_change(h.set(|ui, v| *ui = v))
        })
        .into()
    }
}

#[test]
fn password_keeps_the_value_but_doesnt_copy_it() {
    let mut rt = Runtime::new(Secret);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("hunter2".into()));
    assert_eq!(root::<String, _>(&mut rt), "hunter2");
    rt.dispatch(Event::Key(Key::SelectAll));
    rt.dispatch(Event::Key(Key::Copy));
    assert_eq!(rt.clipboard.get(), None);
}

struct Title;

impl App for Title {
    fn view(&self) -> Element {
        column([text("A title far too long for the window")
            .max_lines(1)
            .into()])
        .into()
    }
}

#[test]
fn max_lines_keeps_a_label_to_one_line() {
    let mut rt = Runtime::new(Title);
    rt.viewport = (100.0, 200.0);
    rt.relayout();
    let line = rt.text.line_height(Font::DEFAULT, 16.0);
    let r = rt.placed[1].rect;
    assert!(r.h <= line.ceil() && r.w <= 100.0, "{r:?}");
}

struct Tapper(Shape);

impl App for Tapper {
    fn view(&self) -> Element {
        column([icon_button(&self.0).on_click(|_| {}).into()]).into()
    }
}

#[test]
fn icon_button_shrinks_while_pressed_and_overshoots_on_release() {
    let sq = Path::polygon(&[[0.0, 0.0], [24.0, 0.0], [24.0, 24.0], [0.0, 24.0]]);
    let mut rt = Runtime::new(Tapper(Shape::new(sq, Rect::new(0.0, 0.0, 24.0, 24.0))));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let t = Instant::now();
    let width = |rt: &mut Runtime<Tapper>, ms: u64| {
        task::set_clock(Some(t + Duration::from_millis(ms)));
        let (scene, _) = rt.scene(&mut false);
        scene.instances[1].rect[2]
    };
    let rest = width(&mut rt, 0);
    rt.dispatch(Event::PointerDown { x: 20.0, y: 20.0 });
    width(&mut rt, 10);
    assert!(width(&mut rt, 200) < rest * 0.85, "pressed");
    task::set_clock(Some(t + Duration::from_millis(200)));
    rt.dispatch(Event::PointerUp { x: 20.0, y: 20.0 });
    width(&mut rt, 210);
    let peak = 200 + crate::tokens::motion::LONG.as_millis() as u64 / 2;
    assert!(width(&mut rt, peak) > rest * 1.04, "springs past its size");
    assert!((width(&mut rt, 2000) - rest).abs() < 0.01, "settles");
}

struct Watched {
    notifier: crate::Notifier,
    count: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

impl App for Watched {
    fn view(&self) -> Element {
        let count = self.count.clone();
        watch(&self.notifier, move || {
            let n = count.load(std::sync::atomic::Ordering::Relaxed);
            text(n.to_string())
        })
        .into()
    }
}

#[test]
fn watch_rebuilds_when_another_thread_notifies() {
    use std::sync::atomic::Ordering::Relaxed;
    let app = Watched {
        notifier: crate::Notifier::new(),
        count: Default::default(),
    };
    let (n, count) = (app.notifier.clone(), app.count.clone());
    let mut rt = Runtime::new(app);
    assert!(!rt.drive(), "nothing to rebuild yet");
    for i in 1..=2 {
        let (n, count) = (n.clone(), count.clone());
        std::thread::spawn(move || {
            count.store(i, Relaxed);
            n.notify();
            n.notify();
        })
        .join()
        .unwrap();
        assert!(rt.drive(), "notify {i} rebuilds");
        assert!(!rt.drive(), "a burst is one rebuild");
    }
}

/// A fling over rows from `row`, caught by a press; returns the state after.
struct FlingOver(fn(Handle<i32>) -> Element);

impl App for FlingOver {
    fn view(&self) -> Element {
        let row = self.0;
        stateful(move |_: &i32, h| scroll(column((0..20).map(|_| row(h)))).height(200.0)).into()
    }
}

fn flinging(row: fn(Handle<i32>) -> Element) -> Runtime<FlingOver> {
    let mut rt = Runtime::new(FlingOver(row));
    rt.viewport = (100.0, 200.0);
    rt.relayout();
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.dispatch(Event::PointerDown { x: 50.0, y: 150.0 });
    for i in 1..=4 {
        task::set_clock(Some(t + Duration::from_millis(16 * i)));
        let y = 150.0 - 20.0 * i as f32;
        rt.dispatch(Event::PointerMove { x: 50.0, y });
    }
    rt.dispatch(Event::PointerUp { x: 50.0, y: 70.0 });
    rt
}

#[test]
fn press_that_catches_a_fling_does_not_tap() {
    let mut rt = flinging(|h| {
        button(text("x"))
            .on_click(h.with(|ui| *ui += 1))
            .height(50.0)
            .into()
    });
    rt.dispatch(Event::PointerDown { x: 50.0, y: 100.0 });
    rt.dispatch(Event::PointerUp { x: 50.0, y: 100.0 });
    assert_eq!(
        *root::<i32, _>(&mut rt),
        0,
        "the press only stops the fling"
    );
    rt.dispatch(Event::PointerDown { x: 50.0, y: 100.0 });
    rt.dispatch(Event::PointerUp { x: 50.0, y: 100.0 });
    assert_eq!(*root::<i32, _>(&mut rt), 1, "the next tap lands");
}

#[test]
fn press_that_catches_a_fling_does_not_focus() {
    let mut rt = flinging(|_| text_input("x").height(50.0).into());
    rt.dispatch(Event::PointerDown { x: 50.0, y: 100.0 });
    assert_eq!(rt.focused, None);
}

#[test]
fn delete_before_counts_utf16_units_and_takes_whole_graphemes() {
    let mut rt = Runtime::new(Field);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    rt.dispatch(Event::Text("abe\u{301}\u{1f600}".into()));
    rt.dispatch(Event::Key(Key::DeleteBefore(2)));
    assert_eq!(
        root::<String, _>(&mut rt),
        "abe\u{301}",
        "one emoji, two units"
    );
    rt.dispatch(Event::Key(Key::DeleteBefore(1)));
    assert_eq!(
        root::<String, _>(&mut rt),
        "ab",
        "the whole accented letter"
    );
    rt.dispatch(Event::Key(Key::DeleteBefore(9)));
    assert_eq!(root::<String, _>(&mut rt), "", "stops at the start");
}

mod fast_sources {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[derive(Default)]
    struct Discard;

    impl Extend<()> for Discard {
        fn extend<I: IntoIterator<Item = ()>>(&mut self, items: I) {
            items.into_iter().for_each(drop);
        }
    }

    struct AlwaysReady;

    impl futures_core::Stream for AlwaysReady {
        type Item = ();
        fn poll_next(self: Pin<&mut Self>, _: &mut Context) -> Poll<Option<()>> {
            Poll::Ready(Some(()))
        }
    }

    #[derive(Default)]
    struct SelfWaking(bool);

    impl futures_core::Stream for SelfWaking {
        type Item = ();
        fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context) -> Poll<Option<()>> {
            self.0 = !self.0;
            if self.0 {
                return Poll::Ready(Some(()));
            }
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }

    struct Streamed<St>(fn() -> St);

    impl<St: futures_core::Stream<Item = ()> + 'static> App for Streamed<St> {
        fn view(&self) -> Element {
            let start = self.0;
            stream_builder(0, move |_| start(), |_: &Snapshot<Discard>| text("x")).into()
        }
    }

    /// Notified during every rebuild, like a producer faster than `view`.
    struct NotifiedInView(crate::Notifier);

    impl App for NotifiedInView {
        fn view(&self) -> Element {
            self.0.notify();
            watch(&self.0, || text("x")).into()
        }
    }

    fn drive_returns<A: App>(make: impl FnOnce() -> A + Send + 'static) -> bool {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            Runtime::new(make()).drive();
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(10)).is_ok()
    }

    #[test]
    fn always_ready_stream_returns() {
        assert!(drive_returns(|| Streamed(|| AlwaysReady)));
    }

    #[test]
    fn self_waking_stream_returns() {
        assert!(drive_returns(|| Streamed(SelfWaking::default)));
    }

    #[test]
    fn updates_during_a_rebuild_wait_for_the_next_wake() {
        assert!(drive_returns(|| NotifiedInView(crate::Notifier::new())));
    }
}

thread_local! {
    static SEEN: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

struct Recorder;

impl Widget for Recorder {
    fn style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size::from_lengths(200.0, 200.0),
            ..Default::default()
        }
    }
    fn event(&self, ev: &Event, _: &mut EventCx) {
        SEEN.with(|s| s.borrow_mut().push(ev.clone()));
    }
}

struct Pinchy;

impl App for Pinchy {
    fn view(&self) -> Element {
        Element::new(Recorder)
    }
}

#[test]
fn two_fingers_pinch_and_keep_the_pointer_steady() {
    let mut rt = Runtime::new(Pinchy);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.touch(1, TouchPhase::Started, 50.0, 50.0);
    rt.touch(2, TouchPhase::Started, 150.0, 50.0);
    rt.touch(2, TouchPhase::Moved, 250.0, 50.0);
    rt.touch(1, TouchPhase::Ended, 50.0, 50.0);
    rt.touch(2, TouchPhase::Moved, 260.0, 50.0);
    rt.touch(2, TouchPhase::Ended, 260.0, 50.0);
    let seen = SEEN.with(|s| s.take());
    assert_eq!(
        seen,
        [
            Event::PointerDown { x: 50.0, y: 50.0 },
            // Midpoint moved 50 px: the pointer follows by as much.
            Event::PointerMove { x: 100.0, y: 50.0 },
            Event::Pinch {
                x: 150.0,
                y: 50.0,
                scale: 2.0
            },
            Event::PointerMove { x: 110.0, y: 50.0 },
            // Nothing captured the two-finger gesture, so it isn't a tap.
            Event::Cancel,
        ]
    );
}

#[test]
fn finger_moves_in_one_pass_reach_widgets_once() {
    let mut rt = Runtime::new(Pinchy);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.touch(1, TouchPhase::Started, 10.0, 10.0);
    for x in [20.0, 30.0, 40.0] {
        rt.touch(1, TouchPhase::Moved, x, 10.0);
    }
    rt.touch(1, TouchPhase::Ended, 40.0, 10.0);
    assert_eq!(
        SEEN.with(|s| s.take()),
        [
            Event::PointerDown { x: 10.0, y: 10.0 },
            Event::PointerMove { x: 40.0, y: 10.0 },
            Event::PointerUp { x: 40.0, y: 10.0 },
            Event::Leave,
        ]
    );
}

thread_local! {
    /// The item `Shelves` keeps in view, by index; none when negative.
    static REVEAL: Cell<i32> = const { Cell::new(-1) };
}

/// A page that scrolls down, with a row of ten 80 px items that scrolls sideways.
struct Shelves;

impl App for Shelves {
    fn view(&self) -> Element {
        let items = (0..10).map(|_| {
            column([])
                .width(80.0)
                .height(50.0)
                .shrink(0.0)
                .bg(Color::BLACK)
                .into()
        });
        let mut shelf = scroll(row(items)).horizontal();
        if let Ok(i) = u32::try_from(REVEAL.get()) {
            let x = i as f32 * 80.0;
            shelf = shelf.reveal((x, x + 80.0));
        }
        let rows = (0..20).map(|_| column([]).height(50.0).into());
        let page = column(std::iter::once(shelf.height(50.0).into()).chain(rows));
        column([scroll(page).grow(1.0).into()]).into()
    }
}

/// The first shelf item's top-left corner.
fn first_item(rt: &Runtime<Shelves>) -> (f32, f32) {
    let r = rt
        .placed
        .iter()
        .map(|p| p.rect)
        .find(|r| (r.w, r.h) == (80.0, 50.0))
        .unwrap();
    (r.x, r.y)
}

fn wheel(dx: f32, dy: f32) -> Event {
    Event::Wheel {
        x: 10.0,
        y: 10.0,
        dx,
        dy,
    }
}

#[test]
fn a_horizontal_scroll_takes_sideways_wheels_and_passes_vertical_ones_on() {
    // Held still, before the wheel's bounce at the end shows.
    task::set_clock(Some(Instant::now()));
    REVEAL.set(-1);
    let mut rt = Runtime::new(Shelves);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    assert_eq!(first_item(&rt), (0.0, 0.0));
    rt.dispatch(wheel(100.0, 0.0));
    assert_eq!(
        first_item(&rt),
        (-100.0, 0.0),
        "the row moved, not the page"
    );
    rt.dispatch(wheel(0.0, 30.0));
    assert_eq!(
        first_item(&rt),
        (-100.0, -30.0),
        "the page moved, not the row"
    );
    // Past the end stops at the last item: 800 px of items in a 200 px box.
    rt.dispatch(wheel(5000.0, 0.0));
    assert_eq!(first_item(&rt).0, -600.0);
    task::set_clock(None);
}

#[test]
fn dragging_a_horizontal_scroll_moves_only_the_row() {
    REVEAL.set(-1);
    let mut rt = Runtime::new(Shelves);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.dispatch(Event::PointerDown { x: 150.0, y: 25.0 });
    for x in [140.0, 120.0, 100.0, 80.0] {
        rt.dispatch(Event::PointerMove { x, y: 25.0 });
    }
    rt.dispatch(Event::PointerUp { x: 80.0, y: 25.0 });
    let (x, y) = first_item(&rt);
    assert!(x < -40.0, "followed the finger: {x}");
    assert_eq!(y, 0.0);
}

#[test]
fn reveal_glides_to_the_focused_item_and_then_lets_go() {
    let t = Instant::now();
    task::set_clock(Some(t));
    REVEAL.set(0);
    let mut rt = Runtime::new(Shelves);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    assert_eq!(first_item(&rt).0, 0.0);
    // Item 5 spans 400..480: the least move that shows it puts its end at 200.
    REVEAL.set(5);
    rt.rebuild();
    rt.relayout();
    task::set_clock(Some(t + Duration::from_millis(500)));
    rt.reposition();
    assert_eq!(first_item(&rt).0, -280.0);
    // The user's own scrolling stays while the focus doesn't move.
    rt.dispatch(wheel(-100.0, 0.0));
    rt.rebuild();
    rt.relayout();
    assert_eq!(first_item(&rt).0, -180.0);
    task::set_clock(None);
}

struct Hud;

impl App for Hud {
    fn view(&self) -> Element {
        column([button(text("+")).height(40.0).into()]).into()
    }
    fn background(&self) -> Color {
        Color::TRANSPARENT
    }
}

#[test]
#[ignore = "needs a GPU"]
fn embedded_draws_an_overlay_into_the_hosts_texture() {
    let off = crate::render::Offscreen::new((1, 1));
    let (device, queue) = off.device();
    let (device, queue) = (device.clone(), queue.clone());
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut ui = super::Embedded::new(Hud, device.clone(), queue.clone(), format, (100, 100), 1.0);
    let mut enc = device.create_command_encoder(&Default::default());
    ui.render(&mut enc, &target.create_view(&Default::default()));
    queue.submit([enc.finish()]);
    let px = crate::render::read_texture(&device, &queue, &target);
    let alpha = |x: u32, y: u32| px.rgba[((y * 100 + x) * 4 + 3) as usize];
    assert_eq!(alpha(50, 20), 255, "the button is drawn");
    assert_eq!(alpha(50, 80), 0, "the game shows below it");

    assert!(ui.event(Event::PointerDown { x: 50.0, y: 20.0 }));
    assert!(ui.event(Event::PointerUp { x: 50.0, y: 20.0 }));
    assert!(!ui.event(Event::PointerDown { x: 50.0, y: 80.0 }));
}

/// Records the `u32` an ancestor provides each time it is expanded.
struct Provided(Rc<Cell<Option<u32>>>);

impl Widget for Provided {
    fn expand(&self, cx: &mut crate::widget::BuildCx) {
        self.0.set(cx.scope.get::<u32>().copied());
    }
}

struct Partial {
    store: crate::Store<u32>,
    views: Rc<Cell<u32>>,
    seen: Rc<Cell<Option<u32>>>,
}

impl App for Partial {
    fn view(&self) -> Element {
        self.views.set(self.views.get() + 1);
        let seen = self.seen.clone();
        column([
            stateful(|n: &u32, h| {
                column([
                    button(text("add"))
                        .on_click(h.with(|n| *n += 1))
                        .height(40.0)
                        .into(),
                    column((0..*n).map(|i| text(format!("row {i}")).into())).into(),
                    // A layer inside the rebuilt subtree, and one after it that moves.
                    column([popup(text(format!("{n} rows"))).into()]).into(),
                    stateful(|m: &u32, _| text(format!("inner {m}"))).into(),
                ])
            })
            .into(),
            provide(
                7u32,
                self.store.view(move |v| {
                    column([
                        text(format!("store {v}")).into(),
                        Element::new(Provided(seen.clone())),
                    ])
                }),
            )
            .into(),
            column([popup(text("tail")).into()]).into(),
        ])
        .into()
    }
}

/// Everything a rebuild and layout produce, to compare against a full rebuild.
#[allow(clippy::type_complexity)]
fn tree<A: App>(
    rt: &Runtime<A>,
) -> (
    Vec<u64>,
    Vec<usize>,
    Vec<usize>,
    Vec<usize>,
    Vec<Measured>,
    Vec<Rect>,
) {
    let placed = rt.placed.iter().map(|p| p.rect).collect();
    let (ids, ends, order) = (rt.ids.clone(), rt.ends.clone(), rt.order.clone());
    (
        ids,
        ends,
        order,
        rt.layers.clone(),
        rt.measured.clone(),
        placed,
    )
}

#[test]
fn state_changes_rebuild_only_their_subtree_and_match_a_full_rebuild() {
    let (views, seen) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(None)));
    let store = crate::Store::new(0);
    let mut rt = Runtime::new(Partial {
        store: store.clone(),
        views: views.clone(),
        seen: seen.clone(),
    });
    rt.viewport = (300.0, 600.0);
    rt.drive();
    rt.relayout();
    assert_eq!(seen.get(), Some(7));
    let before = rt.ids.len();
    for _ in 0..2 {
        rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
        rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    }
    assert_eq!(rt.ids.len(), before + 2, "two rows");
    seen.set(None);
    store.update(|v| *v = 5);
    rt.drive();
    rt.relayout();
    assert_eq!(seen.get(), Some(7), "rebuilt below its provider");
    assert_eq!(views.get(), 1, "App::view ran only at the start");
    let partial = tree(&rt);
    rt.rebuild();
    rt.drive();
    rt.relayout();
    assert_eq!(partial, tree(&rt));
}

struct LongScroll;

impl App for LongScroll {
    fn view(&self) -> Element {
        let rows = (0..200).map(|i| {
            let row = column([text(format!("row {i}")).into()]).height(20.0);
            // A window layer inside a row far out of view still shows.
            match i {
                150 => row.child(backdrop(text("over all"))).into(),
                _ => row.into(),
            }
        });
        scroll(column(rows)).height(100.0).into()
    }
}

#[test]
fn rows_out_of_view_are_not_walked_but_layers_in_them_paint() {
    let mut rt = Runtime::new(LongScroll);
    rt.viewport = (200.0, 300.0);
    rt.relayout();
    let (_, spans) = rt.scene(&mut false);
    let painted: IdSet = spans.iter().map(|s| s.0).collect();
    let id = |i: usize| rt.ids[i];
    // Pre-order: scroll, column, then per row its column and label.
    assert!(painted.contains(&id(2)), "the first row");
    assert!(!painted.contains(&id(2 + 2 * 100)), "row 100, far below");
    assert!(spans.len() < rt.ids.len() / 4);
    let layer = rt.layers[0];
    assert!(painted.contains(&id(layer)) && painted.contains(&id(layer + 1)));
}

#[test]
fn resizes_lay_out_once_at_the_last_size() {
    let mut rt = Runtime::new(Counter::default());
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.resized(300, 400);
    rt.resized(320, 480);
    assert_eq!(rt.measured[0].rect.w, 200.0, "not laid out per event");
    rt.flush_input();
    assert_eq!(rt.viewport, (320.0, 480.0));
    assert_eq!(
        (rt.measured[0].rect.w, rt.measured[0].rect.h),
        (320.0, 480.0)
    );
}

struct Tab(bool);

impl App for Tab {
    fn view(&self) -> Element {
        let label = text("Home").size(27.0).emphasized(true);
        let label = if self.0 { label.center() } else { label };
        column([label.into()])
            .align(taffy::AlignItems::CENTER)
            .width(300.0)
            .into()
    }
}

#[test]
fn centered_emphasis_grows_both_ways() {
    let offset = |center: bool| {
        let mut rt = Runtime::new(Tab(center));
        rt.viewport = (300.0, 100.0);
        rt.relayout();
        let t = Instant::now();
        task::set_clock(Some(t));
        rt.scene(&mut false);
        task::set_clock(Some(t + Duration::from_secs(1)));
        let (scene, _) = rt.scene(&mut false);
        let glyphs = scene.instances.iter().filter(|i| i.rect[2] < 300.0);
        let (lo, hi) = glyphs.fold((f32::MAX, f32::MIN), |(lo, hi), i| {
            (lo.min(i.rect[0]), hi.max(i.rect[0] + i.rect[2]))
        });
        (lo + hi) / 2.0 - 150.0
    };
    assert!(offset(false) > 2.0, "keeps its start: {}", offset(false));
    assert!(offset(true).abs() < 0.5, "centered: {}", offset(true));
}

/// Debug builds only: release builds skip the check.
#[cfg(debug_assertions)]
mod unscrolled {
    use super::*;

    struct Shifts(bool);

    impl Widget for Shifts {
        fn scrolls(&self) -> bool {
            self.0
        }
        fn scroll(
            &self,
            _: &mut State,
            _: crate::widget::Placement,
            _: Instant,
        ) -> Option<(f32, f32)> {
            Some((0.0, 10.0))
        }
    }

    struct Forgot(bool);

    impl App for Forgot {
        fn view(&self) -> Element {
            column([Element::new(Shifts(self.0))]).into()
        }
    }

    #[test]
    fn debug_builds_flag_a_scroll_without_scrolls() {
        for opted_in in [false, true] {
            let mut rt = Runtime::new(Forgot(opted_in));
            rt.viewport = (100.0, 100.0);
            rt.relayout();
            rt.scene(&mut false);
            assert_eq!(rt.unscrolled.1.is_some(), !opted_in);
        }
    }
}

struct Quitter;

impl App for Quitter {
    fn view(&self) -> Element {
        button(text("Quit"))
            .on_click(|_| crate::quit())
            .height(40.0)
            .into()
    }
}

#[test]
fn quit_is_requested_once_after_a_tap() {
    let mut rt = Runtime::new(Quitter);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    assert!(!super::quit_requested());
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    assert!(super::quit_requested());
    assert!(!super::quit_requested(), "cleared once seen");
}

#[derive(Clone, Default)]
struct ScaleProbe(Rc<Cell<f32>>);

impl Widget for ScaleProbe {
    fn style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size::from_lengths(10.0, 10.0),
            ..taffy::Style::default()
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        self.0.set(cx.scale());
    }
}

struct Scaled(ScaleProbe);

impl App for Scaled {
    fn view(&self) -> Element {
        Element::new(self.0.clone())
    }
}

#[test]
fn paint_sees_the_scale_factor() {
    let probe = ScaleProbe::default();
    let mut rt = Runtime::new(Scaled(probe.clone()));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.scene(&mut false);
    // No window here, so one physical pixel per logical px.
    assert_eq!(probe.0.get(), 1.0);
}

/// Asks for a frame 500 ms after pointer down and records when it paints.
#[derive(Clone, Default)]
struct LongPress {
    down: Rc<Cell<Option<Instant>>>,
    painted: Rc<RefCell<Vec<Instant>>>,
}

impl Widget for LongPress {
    fn style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size::from_lengths(100.0, 100.0),
            ..taffy::Style::default()
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        self.painted.borrow_mut().push(cx.now);
    }
    fn event(&self, ev: &Event, cx: &mut crate::widget::EventCx) {
        if let Event::PointerDown { .. } = ev {
            self.down.set(Some(cx.now));
            cx.request_frame_at(cx.now + Duration::from_millis(500));
        }
    }
}

struct Pressing(LongPress);

impl App for Pressing {
    fn view(&self) -> Element {
        Element::new(self.0.clone())
    }
}

#[test]
fn a_frame_asked_for_in_an_event_paints_when_due() {
    let w = LongPress::default();
    let mut b = crate::Bench::new(Pressing(w.clone()), (200.0, 200.0));
    b.event(Event::PointerDown { x: 10.0, y: 10.0 });
    let down = w.down.get().expect("pointer down reached the widget");
    w.painted.borrow_mut().clear();
    b.advance(Duration::from_millis(400));
    let due = down + Duration::from_millis(500);
    assert!(
        w.painted.borrow().iter().all(|&t| t < due),
        "not before it's due"
    );
    b.advance(Duration::from_millis(200));
    assert!(
        w.painted.borrow().iter().any(|&t| t >= due),
        "painted once due"
    );
    // Not again: the request was used up.
    w.painted.borrow_mut().clear();
    b.advance(Duration::from_secs(5));
    assert!(
        w.painted.borrow().len() <= 1,
        "{:?}",
        w.painted.borrow().len()
    );
}

/// A padded bar with a button, floating over a full-window tappable, as a
/// toolbar over a page.
struct Floating(bool);

impl App for Floating {
    fn view(&self) -> Element {
        let shielded = self.0;
        stateful(move |_: &(i32, i32), h| {
            let next = button(text("Next"))
                .on_click(h.with(|s| s.0 += 1))
                .height(40.0);
            let bar: Element = crate::widgets::container(next).padding(20.0).into();
            let bar = match shielded {
                true => crate::widgets::block_pointer(bar).into(),
                false => bar,
            };
            column([
                button(spacer())
                    .on_click(h.with(|s| s.1 += 1))
                    .fill()
                    .into(),
                crate::widgets::container(bar)
                    .absolute()
                    .inset_top(0.0)
                    .inset_left(0.0)
                    .into(),
            ])
            .fill()
        })
        .into()
    }
}

#[test]
fn block_pointer_keeps_taps_from_what_is_under_it() {
    for (shielded, page_taps) in [(false, 1), (true, 0)] {
        let mut rt = Runtime::new(Floating(shielded));
        rt.viewport = (200.0, 200.0);
        rt.relayout();
        let tap = |rt: &mut Runtime<Floating>, x: f32, y: f32| {
            rt.dispatch(Event::PointerDown { x, y });
            rt.dispatch(Event::PointerUp { x, y });
            *root::<(i32, i32), _>(rt)
        };
        assert_eq!(tap(&mut rt, 30.0, 30.0), (1, 0), "the button keeps its tap");
        // The bar's padding passes taps on unless it is shielded.
        assert_eq!(
            tap(&mut rt, 5.0, 5.0),
            (1, page_taps),
            "shielded: {shielded}"
        );
        // Outside the bar the page still gets taps.
        assert_eq!(tap(&mut rt, 150.0, 150.0).1, page_taps + 1);
    }
}

/// A `watch` on one screen, then a `stateful` in the same place on the next:
/// both get the same node id.
struct Swapped(crate::Notifier);

impl App for Swapped {
    fn view(&self) -> Element {
        let n = self.0.clone();
        stateful(move |second: &bool, h| -> Element {
            match second {
                false => column([
                    watch(&n, || text("first")).into(),
                    button(text("Next"))
                        .on_click(h.with(|s| *s = true))
                        .height(40.0)
                        .into(),
                ])
                .into(),
                true => column([stateful(|taps: &i32, h2| {
                    button(text(format!("{taps}")))
                        .on_click(h2.with(|t| *t += 1))
                        .height(40.0)
                })
                .into()])
                .into(),
            }
        })
        .into()
    }
}

#[test]
fn a_replaced_watch_leaves_no_task_behind() {
    let n = crate::Notifier::new();
    let mut rt = Runtime::new(Swapped(n.clone()));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.drive();
    let tap = |rt: &mut Runtime<Swapped>, y: f32| {
        rt.dispatch(Event::PointerDown { x: 10.0, y });
        rt.dispatch(Event::PointerUp { x: 10.0, y });
    };
    tap(&mut rt, 30.0); // Next: the stateful takes the watch's place
    // The watch's task, had it survived, would write its state over the
    // stateful's here, and the next rebuild would lose the count.
    n.notify();
    rt.woken();
    tap(&mut rt, 10.0);
    tap(&mut rt, 10.0);
    assert_eq!(rt.tasks.len(), 0, "the watch's task went with it");
}

/// A watch's child that becomes a different widget at the same slot.
struct Morph {
    n: crate::Notifier,
    second: Rc<Cell<bool>>,
    got: Rc<Cell<Option<i32>>>,
}

impl App for Morph {
    fn view(&self) -> Element {
        let (second, got) = (self.second.clone(), self.got.clone());
        watch(&self.n, move || -> Element {
            let got = got.clone();
            match second.get() {
                false => stream_builder(
                    (),
                    |_| futures_util::stream::pending::<i32>(),
                    |_: &Snapshot<Vec<i32>>| text("stream"),
                )
                .into(),
                true => future_builder(
                    (),
                    |_| std::future::ready(7),
                    move |s: &Snapshot<Option<i32>>| {
                        got.set(s.data);
                        text("future")
                    },
                )
                .into(),
            }
        })
        .into()
    }
}

#[test]
fn a_builder_does_not_take_another_kinds_task() {
    let app = Morph {
        n: crate::Notifier::new(),
        second: Rc::default(),
        got: Rc::default(),
    };
    let (n, second, got) = (app.n.clone(), app.second.clone(), app.got.clone());
    let mut rt = Runtime::new(app);
    rt.drive();
    second.set(true);
    n.notify();
    rt.woken();
    assert_eq!(
        got.get(),
        Some(7),
        "the future ran, with deps equal to the stream's"
    );
}

struct Unfocused(crate::Notifier, Rc<Cell<bool>>);

impl App for Unfocused {
    fn view(&self) -> Element {
        let gone = self.1.clone();
        watch(&self.0, move || -> Element {
            match gone.get() {
                false => text_input("x").height(40.0).into(),
                true => text("plain").height(40.0).into(),
            }
        })
        .into()
    }
}

#[test]
fn focus_goes_with_a_replaced_widget() {
    let (n, gone) = (crate::Notifier::new(), Rc::new(Cell::new(false)));
    let mut rt = Runtime::new(Unfocused(n.clone(), gone.clone()));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.drive();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    assert!(rt.focused.is_some());
    gone.set(true);
    n.notify();
    rt.woken();
    assert_eq!(
        rt.focused, None,
        "a label at the input's place isn't focused"
    );
}

/// A counter per screen, the same widget type at the same place.
struct TwoCounters {
    n: crate::Notifier,
    second: Rc<Cell<bool>>,
    shown: Rc<Cell<i32>>,
}

impl App for TwoCounters {
    fn view(&self) -> Element {
        let (second, shown) = (self.second.clone(), self.shown.clone());
        watch(&self.n, move || {
            let shown = shown.clone();
            let counter = move || {
                let shown = shown.clone();
                stateful(move |taps: &i32, h| {
                    shown.set(*taps);
                    button(text("+")).on_click(h.with(|t| *t += 1)).height(40.0)
                })
            };
            match second.get() {
                false => crate::OneOf2::A(counter()),
                true => crate::OneOf2::B(counter()),
            }
        })
        .into()
    }
}

#[test]
fn arms_of_one_of_do_not_share_state() {
    let app = TwoCounters {
        n: crate::Notifier::new(),
        second: Rc::default(),
        shown: Rc::default(),
    };
    let (n, second, shown) = (app.n.clone(), app.second.clone(), app.shown.clone());
    let mut rt = Runtime::new(app);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.drive();
    rt.dispatch(Event::PointerDown { x: 10.0, y: 10.0 });
    rt.dispatch(Event::PointerUp { x: 10.0, y: 10.0 });
    assert_eq!(shown.get(), 1);
    second.set(true);
    n.notify();
    rt.woken();
    assert_eq!(shown.get(), 0, "the second screen's counter starts over");
}

#[derive(Hash)]
struct OtherKey(u64);

/// Counters keyed `1`, `1` again, and `OtherKey(1)`.
struct SameKeys(Rc<RefCell<[i32; 3]>>);

impl App for SameKeys {
    fn view(&self) -> Element {
        let counter = |i: usize| {
            let shown = self.0.clone();
            Element::from(stateful(move |taps: &i32, h| {
                shown.borrow_mut()[i] = *taps;
                button(text("+")).on_click(h.with(|t| *t += 1)).height(40.0)
            }))
        };
        column([
            counter(0).key(1u64),
            counter(1).key(1u64),
            counter(2).key(OtherKey(1)),
        ])
        .into()
    }
}

#[test]
fn repeated_and_differently_typed_keys_keep_their_own_state() {
    let shown = Rc::new(RefCell::new([0; 3]));
    let mut rt = Runtime::new(SameKeys(shown.clone()));
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let tap = |rt: &mut Runtime<SameKeys>, y: f32| {
        rt.dispatch(Event::PointerDown { x: 10.0, y });
        rt.dispatch(Event::PointerUp { x: 10.0, y });
        rt.relayout();
    };
    tap(&mut rt, 10.0);
    tap(&mut rt, 50.0);
    tap(&mut rt, 50.0);
    tap(&mut rt, 90.0);
    tap(&mut rt, 90.0);
    tap(&mut rt, 90.0);
    assert_eq!(*shown.borrow(), [1, 2, 3]);
    let unique: IdSet = rt.ids.iter().copied().collect();
    assert_eq!(unique.len(), rt.ids.len());
}

thread_local!(static TAPPED: RefCell<Vec<&'static str>> = RefCell::default());

/// A full-size tappable page with a small button floating over its corner.
struct Toolbar;

impl App for Toolbar {
    fn view(&self) -> Element {
        let log = |s: &'static str| move |_: &mut EventCx| TAPPED.with(|t| t.borrow_mut().push(s));
        column([
            button(text("page"))
                .on_click(log("page"))
                .width(200.0)
                .height(200.0)
                .into(),
            button(text("tool"))
                .on_click(log("tool"))
                .absolute()
                .inset_top(10.0)
                .width(40.0)
                .height(40.0)
                .into(),
        ])
        .into()
    }
}

#[test]
fn a_tapped_button_keeps_the_tap_from_what_lies_under_it() {
    let mut rt = Runtime::new(Toolbar);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    for (x, y) in [(20.0, 20.0), (100.0, 150.0)] {
        rt.dispatch(Event::PointerDown { x, y });
        rt.dispatch(Event::PointerUp { x, y });
    }
    assert_eq!(TAPPED.with(|t| t.take()), ["tool", "page"]);
}

struct ButtonsInScroll;

impl App for ButtonsInScroll {
    fn view(&self) -> Element {
        let rows = (0..10).map(|_| {
            button(text("row"))
                .on_click(|_| TAPPED.with(|t| t.borrow_mut().push("row")))
                .height(50.0)
                .into()
        });
        scroll(column(rows)).height(100.0).into()
    }
}

#[test]
fn a_drag_that_starts_on_a_button_still_scrolls() {
    let mut rt = Runtime::new(ButtonsInScroll);
    rt.viewport = (200.0, 100.0);
    rt.relayout();
    let first =
        |rt: &Runtime<ButtonsInScroll>| rt.placed.iter().find(|p| p.rect.h == 50.0).unwrap().rect.y;
    let y0 = first(&rt);
    rt.dispatch(Event::PointerDown { x: 10.0, y: 80.0 });
    for y in [70.0, 40.0, 20.0] {
        rt.dispatch(Event::PointerMove { x: 10.0, y });
    }
    rt.dispatch(Event::PointerUp { x: 10.0, y: 20.0 });
    rt.reposition();
    assert!(first(&rt) < y0, "scrolled: {} → {}", y0, first(&rt));
    assert_eq!(
        TAPPED.with(|t| t.take()),
        Vec::<&str>::new(),
        "a drag isn't a tap"
    );
}

#[test]
fn two_still_fingers_dont_tap() {
    let mut rt = Runtime::new(Toolbar);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    rt.touch(1, TouchPhase::Started, 100.0, 150.0);
    rt.touch(2, TouchPhase::Started, 120.0, 150.0);
    rt.touch(2, TouchPhase::Ended, 120.0, 150.0);
    rt.touch(1, TouchPhase::Ended, 100.0, 150.0);
    assert_eq!(TAPPED.with(|t| t.take()), Vec::<&str>::new());
    rt.touch(1, TouchPhase::Started, 100.0, 150.0);
    rt.touch(1, TouchPhase::Ended, 100.0, 150.0);
    assert_eq!(TAPPED.with(|t| t.take()), ["page"], "one finger still taps");
}

/// A button under a provided theme with a red accent.
struct RedAccent;

impl App for RedAccent {
    fn view(&self) -> Element {
        let red = crate::Theme {
            accent: crate::Color::hex(0xd02020),
            ..crate::Theme::default()
        };
        crate::widgets::provide(red, button(text("x")).on_click(|_| {})).into()
    }
}

#[test]
fn the_focus_ring_takes_the_local_accent() {
    let mut rt = Runtime::new(RedAccent);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.key_pressed(&WKey::Named(NamedKey::Tab), None);
    rt.scene(&mut false);
    // Past its fade-in.
    task::set_clock(Some(t + Duration::from_secs(1)));
    let (scene, spans) = rt.scene(&mut false);
    task::set_clock(None);
    let ring = spans.iter().find(|s| s.0 == u64::MAX).unwrap().1.clone();
    let c = scene.instances[ring.start].border_color;
    assert!(c[0] > c[2], "red, not the app's blue: {c:?}");
}

thread_local!(static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(20) });

/// Thirty 20 px rows in a 100 px scroll, the current one revealed.
struct Rows;

impl App for Rows {
    fn view(&self) -> Element {
        let current = CURRENT.get();
        let rows = (0..30).map(|i| {
            crate::widgets::revealed(i == current, text(format!("row {i}")).height(20.0)).into()
        });
        scroll(column(rows)).height(100.0).into()
    }
}

#[test]
fn a_revealed_row_is_scrolled_into_view_when_it_moves() {
    let mut rt = Runtime::new(Rows);
    rt.viewport = (200.0, 100.0);
    let t = Instant::now();
    let at = |rt: &mut Runtime<Rows>, ms: u64| {
        task::set_clock(Some(t + Duration::from_millis(ms)));
        rt.reposition();
    };
    // Scroll, column, then each row's wrapper and its label.
    let row_y = |rt: &Runtime<Rows>, i: usize| rt.placed[2 + 2 * i].rect.y;
    at(&mut rt, 0);
    rt.relayout();
    at(&mut rt, 1000);
    assert_eq!(row_y(&rt, 20), 80.0, "row 20 ends at the bottom edge");
    rt.dispatch(Event::Wheel {
        x: 10.0,
        y: 10.0,
        dx: 0.0,
        dy: -100.0,
    });
    at(&mut rt, 2000);
    assert_eq!(row_y(&rt, 20), 180.0, "the user scrolls away freely");
    CURRENT.set(5);
    rt.rebuild();
    rt.relayout();
    at(&mut rt, 3000);
    assert_eq!(row_y(&rt, 5), 0.0, "row 5 at the top");
    task::set_clock(None);
}

struct Cards;

impl App for Cards {
    fn view(&self) -> Element {
        let card = |w: Option<f32>| {
            let c = crate::widgets::container(text("x")).aspect(2.0);
            match w {
                Some(w) => c.width(w).into(),
                None => c.into(),
            }
        };
        let filling = || column([card(None)]).fill().into();
        column([
            row([card(Some(200.0))]).into(),
            // Stretched across the column.
            card(None),
            // Sharing a row: each stretched across a filling column.
            row([filling(), filling()]).gap(20.0).into(),
        ])
        .into()
    }
}

#[test]
fn an_aspect_ratio_takes_the_height_from_the_width() {
    let mut rt = Runtime::new(Cards);
    rt.viewport = (420.0, 800.0);
    rt.relayout();
    let sizes: Vec<_> = rt
        .placed
        .iter()
        .filter(|p| p.rect.h > 50.0 && p.rect.h < 800.0)
        .map(|p| (p.rect.w, p.rect.h))
        .collect();
    let (w2, wide, half) = ((200.0, 100.0), (420.0, 210.0), (420.0, 100.0));
    // Each row is listed too, before its cards.
    assert_eq!(sizes, [half, w2, wide, half, w2, w2, w2, w2]);
}

/// One keyed row of `label` while `show`, else `batch` rows keyed after `batch`.
#[derive(Default)]
struct Comeback {
    show: bool,
    label: &'static str,
    batch: u64,
}

impl App for Comeback {
    fn view(&self) -> Element {
        let rows: Vec<Element> = if self.show {
            vec![Element::from(row([text(self.label).into()])).key(0u64)]
        } else {
            (0..self.batch)
                .map(|k| Element::from(row([text("x").into()])).key(self.batch * 1000 + k))
                .collect()
        };
        column(rows).into()
    }
}

#[test]
fn a_row_that_comes_back_changed_is_measured_again() {
    let mut rt = Runtime::new(Comeback {
        show: true,
        label: "a",
        ..Default::default()
    });
    rt.relayout();
    let short = rt.placed[2].rect.w;
    rt.app.show = false;
    rt.rebuild();
    rt.relayout();
    (rt.app.show, rt.app.label) = (true, "a much longer label");
    rt.rebuild();
    rt.relayout();
    assert!(
        rt.placed[2].rect.w > short * 4.0,
        "{short} {:?}",
        rt.placed[2].rect
    );
}

#[test]
fn detached_layout_nodes_stay_bounded() {
    let mut rt = Runtime::new(Comeback::default());
    for batch in 1..40 {
        rt.app.batch = batch;
        rt.rebuild();
        rt.relayout();
    }
    // Each batch is new ids; at most the largest tree is kept besides the live one.
    assert!(
        rt.layout.held() <= 2 * rt.ids.len() + 2,
        "{} held",
        rt.layout.held()
    );
}

struct Shifted;

impl App for Shifted {
    fn view(&self) -> Element {
        stateful(|n: &i32, h| {
            let dx = if *n == 0 { 0.0 } else { 100.0 };
            let b = button(text("+")).on_click(h.with(|n| *n += 1));
            // Narrower than the move, so the button ends up outside its box.
            offset(dx, 0.0, b.width(50.0).height(40.0))
                .ease(Duration::from_secs(1))
                .width(60.0)
        })
        .into()
    }
}

#[test]
fn offset_moves_drawing_and_taps_and_eases() {
    let mut rt = Runtime::new(Shifted);
    rt.viewport = (300.0, 100.0);
    let t = Instant::now();
    task::set_clock(Some(t));
    rt.relayout();
    let tap = |rt: &mut Runtime<Shifted>, x| {
        rt.dispatch(Event::PointerDown { x, y: 10.0 });
        rt.dispatch(Event::PointerUp { x, y: 10.0 });
    };
    let button_x =
        |rt: &Runtime<Shifted>| rt.placed.iter().find(|p| p.rect.w == 50.0).unwrap().rect.x;
    tap(&mut rt, 10.0);
    assert_eq!(*root::<i32, _>(&mut rt), 1);
    task::set_clock(Some(t + Duration::from_millis(500)));
    rt.reposition();
    let mid = button_x(&rt);
    assert!(mid > 0.0 && mid < 100.0, "easing, at {mid}");
    task::set_clock(Some(t + Duration::from_secs(2)));
    rt.reposition();
    assert_eq!(button_x(&rt), 100.0);
    tap(&mut rt, 10.0);
    assert_eq!(*root::<i32, _>(&mut rt), 1, "nothing left where it was");
    tap(&mut rt, 110.0);
    task::set_clock(None);
    assert_eq!(
        *root::<i32, _>(&mut rt),
        2,
        "the tap lands where it is drawn"
    );
}

struct Mirrored;

impl App for Mirrored {
    fn view(&self) -> Element {
        use taffy::Direction::{Ltr, Rtl};
        let cell = || column([]).width(20.0).height(10.0).into();
        let pair = || row([cell(), cell()]).padding_left(30.0);
        provide(Rtl, column([pair().into(), provide(Ltr, pair()).into()])).into()
    }
}

#[test]
fn a_provided_direction_mirrors_rows_and_sides_below_it() {
    let mut rt = Runtime::new(Mirrored);
    rt.viewport = (200.0, 100.0);
    rt.relayout();
    let x = |i: usize| rt.placed[i].rect.x;
    // provide, column, row, two cells; provide, row, two cells.
    assert_eq!((x(3), x(4)), (150.0, 130.0), "from the right, padded there");
    assert_eq!((x(7), x(8)), (30.0, 50.0), "turned back");
}

/// What the widgets in [`Turned`] last reported.
#[derive(Default)]
struct Turned {
    value: Rc<Cell<f32>>,
    picked: Rc<Cell<usize>>,
}

impl App for Turned {
    fn view(&self) -> Element {
        let (value, picked) = (self.value.clone(), self.picked.clone());
        let item = || column([]).width(80.0).height(20.0).shrink(0.0).into();
        let controls = column([
            slider(0.5, 0.0..=1.0)
                .on_change(move |_, v| value.set(v))
                .into(),
            crate::widgets::segmented(["a", "b", "c"], 1)
                .on_change(move |_, i| picked.set(i))
                .into(),
            scroll(row([item(), item(), item(), item()]).shrink(0.0))
                .horizontal()
                .into(),
        ]);
        provide(taffy::Direction::Rtl, controls).into()
    }
}

#[test]
fn values_grow_leftward_where_the_interface_reads_right_to_left() {
    let app = Turned::default();
    let (value, picked) = (app.value.clone(), app.picked.clone());
    let mut rt = Runtime::new(app);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let tap = |rt: &mut Runtime<Turned>, x: f32, y: f32| {
        rt.dispatch(Event::PointerDown { x, y });
        rt.dispatch(Event::PointerUp { x, y });
    };
    let mid = |i: usize| rt.placed[i].rect.y + rt.placed[i].rect.h / 2.0;
    let (slide, segments) = (mid(2), mid(3));
    tap(&mut rt, 5.0, slide);
    assert_eq!(value.get(), 1.0);
    tap(&mut rt, 195.0, slide);
    assert_eq!(value.get(), 0.0);
    rt.key_pressed(&WKey::Named(NamedKey::Tab), None);
    rt.dispatch(Event::Key(Key::Left));
    assert!(value.get() > 0.5, "Left is toward more");
    tap(&mut rt, 10.0, segments);
    assert_eq!(picked.get(), 2, "the last option is leftmost");
    tap(&mut rt, 190.0, segments);
    assert_eq!(picked.get(), 0);
}

#[test]
fn a_sideways_scroll_starts_at_the_right_in_a_right_to_left_interface() {
    // Held still, before the wheel's bounce at the end shows.
    task::set_clock(Some(Instant::now()));
    let mut rt = Runtime::new(Turned::default());
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    let item = |rt: &Runtime<Turned>, i: usize| rt.placed[6 + i].rect;
    assert_eq!(item(&rt, 0).x, 120.0);
    let y = item(&rt, 0).y + 5.0;
    let wheel = |dx| Event::Wheel {
        x: 100.0,
        y,
        dx,
        dy: 0.0,
    };
    rt.dispatch(wheel(-1000.0));
    rt.relayout();
    assert_eq!(item(&rt, 3).x, 0.0, "scrolled left to the last item");
    rt.dispatch(wheel(1000.0));
    rt.relayout();
    assert_eq!(item(&rt, 0).x, 120.0);
    task::set_clock(None);
}

struct Drawers;

impl App for Drawers {
    fn view(&self) -> Element {
        let panel = |w: f32| column([]).width(w).into();
        let open: [Element; 2] = [
            crate::widgets::drawer(column([])).width(80.0).into(),
            crate::widgets::side_panel(column([panel(10.0)]), 60.0).into(),
        ];
        provide(taffy::Direction::Rtl, column(open).fill()).into()
    }
}

#[test]
fn drawers_and_side_panels_swap_edges_right_to_left() {
    let mut b = crate::Bench::new(Drawers, (400.0, 300.0));
    b.advance(Duration::from_millis(60));
    let find = |b: &crate::Bench<Drawers>, w: f32| {
        let r = b.0.placed.iter().map(|p| p.rect);
        r.rev().find(|r| r.w == w).unwrap().x
    };
    let (drawer, panel) = (find(&b, 80.0), find(&b, 60.0));
    assert!(drawer > 320.0, "comes in from the right: {drawer}");
    assert!(panel < 0.0, "comes in from the left: {panel}");
    b.advance(Duration::from_secs(2));
    assert_eq!((find(&b, 80.0), find(&b, 60.0)), (320.0, 0.0));
}

struct RtlField;

impl App for RtlField {
    fn view(&self) -> Element {
        provide(taffy::Direction::Rtl, Field.view()).into()
    }
}

#[test]
fn typing_arabic_moves_the_caret_left_and_arrows_go_as_seen() {
    let mut rt = Runtime::new(RtlField);
    rt.viewport = (200.0, 200.0);
    rt.relayout();
    fn caret(rt: &mut Runtime<RtlField>) -> f32 {
        rt.scene(&mut false);
        rt.ime_area.expect("the focused field reports its caret").x
    }
    fn value(rt: &mut Runtime<RtlField>) -> String {
        rt.dispatch(Event::Key(Key::SelectAll));
        rt.dispatch(Event::Key(Key::Copy));
        rt.clipboard.get().unwrap()
    }
    let tap = |rt: &mut Runtime<RtlField>, x: f32| {
        rt.dispatch(Event::PointerDown { x, y: 10.0 });
        rt.dispatch(Event::PointerUp { x, y: 10.0 });
    };
    tap(&mut rt, 10.0);
    let empty = caret(&mut rt);
    assert_eq!(empty, 186.0, "at the right edge, inside the padding");
    rt.dispatch(Event::Text("سلام".into()));
    let typed = caret(&mut rt);
    assert!(typed < empty - 20.0, "after the last letter, at its left");
    rt.dispatch(Event::Key(Key::Left));
    assert_eq!(caret(&mut rt), typed, "nothing further left");
    rt.dispatch(Event::Key(Key::Right));
    assert!(caret(&mut rt) > typed);
    rt.dispatch(Event::Key(Key::Backspace));
    assert_eq!(value(&mut rt), "سلم", "the letter before the caret");
    // A tap at the right of the text is its start.
    tap(&mut rt, 185.0);
    rt.dispatch(Event::Text("א".into()));
    assert_eq!(value(&mut rt), "אسلم");
    // Left after selecting all goes to the end, which is the left one.
    rt.dispatch(Event::Key(Key::Left));
    rt.dispatch(Event::Text("!".into()));
    assert_eq!(value(&mut rt), "אسلم!");
}

#[test]
fn absolute_boxes_go_by_their_parent() {
    use crate::widgets::{canvas, spacer};
    let seen = Rc::new(Cell::new(Rect::new(0.0, 0.0, 0.0, 0.0)));
    struct Inside(Rc<Cell<Rect>>);
    impl App for Inside {
        fn view(&self) -> Element {
            let seen = self.0.clone();
            let over = canvas(move |cx| seen.set(cx.rect)).absolute().inset(5.0);
            let parent = row([over.into()]).width(50.0).height(40.0);
            row([spacer().width(100.0).into(), parent.into()]).into()
        }
    }
    let mut b = crate::Bench::new(Inside(seen.clone()), (400.0, 300.0));
    b.paint();
    assert_eq!(seen.get(), Rect::new(105.0, 5.0, 40.0, 30.0));
}

/// Paints with a closure over the whole window.
struct Painted(fn(&mut PaintCx));

impl App for Painted {
    fn view(&self) -> Element {
        let f = self.0;
        crate::widgets::canvas(f).fill().into()
    }
}

#[test]
fn letters_follow_a_line_and_stop_at_its_end() {
    let glyphs = |f: fn(&mut PaintCx)| {
        let mut rt = Runtime::new(Painted(f));
        rt.viewport = (200.0, 200.0);
        rt.relayout();
        let scene = rt.scene(&mut false).0;
        let all = scene.instances.iter().filter(|i| i.params[3] == 1.0);
        all.map(|i| (i.rect, i.border_color)).collect::<Vec<_>>()
    };
    fn along(cx: &mut PaintCx, points: &[crate::path::Point], x: f32) {
        cx.text_along("HHHH", Font::DEFAULT, 20.0, Color::BLACK, points, (x, 0.0));
    }
    // On a level line it is plain text, its baseline on the line.
    let level = glyphs(|cx| along(cx, &[[10.0, 50.0], [190.0, 50.0]], 0.0));
    let plain = glyphs(|cx| {
        let y = 50.0 - cx.text_engine().ascent(Font::DEFAULT, 20.0);
        cx.text("HHHH", Font::DEFAULT, 20.0, Color::BLACK, None, (10.0, y));
    });
    assert_eq!(level.len(), 4);
    for (a, b) in level.iter().zip(&plain) {
        assert!(
            (0..4).all(|k| (a.0[k] - b.0[k]).abs() < 1e-3),
            "{a:?} {b:?}"
        );
        assert_eq!(a.1, b.1);
    }
    // Downward, each stands on the line's right with width and height swapped.
    let down = glyphs(|cx| along(cx, &[[50.0, 10.0], [50.0, 190.0]], 0.0));
    for (d, l) in down.iter().zip(&level) {
        assert!((d.0[2] - l.0[3]).abs() < 1e-3 && (d.0[3] - l.0[2]).abs() < 1e-3);
        assert!((d.0[0] - 50.0).abs() < 1e-3, "{d:?}");
        assert_eq!(d.1[3], 2.0);
    }
    let short = |cx: &mut PaintCx| along(cx, &[[10.0, 50.0], [40.0, 50.0]], 0.0);
    assert!((1..4).contains(&glyphs(short).len()), "cut at the end");
    let square: fn(&mut PaintCx) = |cx| {
        let p = [
            [50.0, 50.0],
            [150.0, 50.0],
            [150.0, 150.0],
            [50.0, 150.0],
            [50.0, 50.0],
        ];
        along(cx, &p, 390.0);
    };
    assert_eq!(glyphs(square).len(), 4, "around a closed line");
}

#[test]
#[ignore = "needs a GPU"]
fn text_down_a_line_is_the_upright_text_turned() {
    let shot = |f| crate::Bench::new(Painted(f), (100.0, 100.0)).shot(1.0);
    let level = shot(|cx| {
        let line = [[5.0, 50.0], [95.0, 50.0]];
        cx.text_along(
            "Rag&@",
            Font::DEFAULT,
            26.0,
            Color::BLACK,
            &line,
            (0.0, 0.0),
        );
    });
    let down = shot(|cx| {
        let line = [[50.0, 5.0], [50.0, 95.0]];
        cx.text_along(
            "Rag&@",
            Font::DEFAULT,
            26.0,
            Color::BLACK,
            &line,
            (0.0, 0.0),
        );
    });
    let at = |p: &crate::Pixels, x: usize, y: usize| p.rgba[4 * (y * 100 + x)];
    let mut dark = 0;
    for (x, y) in (0..98).flat_map(|x| (2..98).map(move |y| (x, y))) {
        let (a, b) = (at(&level, x, y), at(&down, 99 - y, x));
        dark += usize::from(a < 100);
        assert!(a.abs_diff(b) <= 3, "{x},{y}: {a} and {b}");
    }
    assert!(dark > 100);
}

#[test]
#[ignore = "needs a GPU"]
fn turned_letters_look_the_same_when_a_clip_cuts_them() {
    fn slanted(cx: &mut PaintCx) {
        let line = [[10.0, 20.0], [90.0, 80.0]];
        cx.text_along(
            "Rag&@",
            Font::DEFAULT,
            26.0,
            Color::BLACK,
            &line,
            (0.0, 0.0),
        );
    }
    let shot = |f| crate::Bench::new(Painted(f), (100.0, 100.0)).shot(1.0);
    let whole = shot(slanted);
    let cut = shot(|cx| cx.with_clip(Rect::new(0.0, 0.0, 50.0, 40.0), slanted));
    for (x, y) in (0..50).flat_map(|x| (0..40).map(move |y| (x, y))) {
        let i = 4 * (y * 100 + x);
        assert!(whole.rgba[i].abs_diff(cut.rgba[i]) <= 3, "{x},{y}");
    }
    assert_eq!(cut.rgba[4 * (60 * 100 + 60)], cut.rgba[4 * (5 * 100 + 95)]);
}
