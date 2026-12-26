//! The scrollbar, driven through the runtime.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use proptest::prelude::*;
use taffy::Direction;

use crate::model::Keyed;
use crate::render::Rect;
use crate::widget::{Element, Event, Key};
use crate::widgets::Scrollbar;
use crate::widgets::scroll::ScrollState;
use crate::widgets::scrollbar::{Bar, ENTER, LEAVE, LINGER, STRIP};
use crate::widgets::{
    Styled, column, list, provide, row, scroll, spacer, stateful_with, text, text_input,
};
use crate::{App, Bench};

/// Content four times as long as the 100 px in view.
struct Page {
    show: Scrollbar,
    horizontal: bool,
    rtl: bool,
}

impl App for Page {
    fn view(&self) -> Element {
        let s = match self.horizontal {
            true => {
                scroll(row([spacer().width(400.0).height(50.0).shrink(0.0).into()])).horizontal()
            }
            false => scroll(column([spacer().height(400.0).into()])),
        };
        let s = s.scrollbar(self.show).width(100.0).height(100.0);
        let direction = [Direction::Ltr, Direction::Rtl][usize::from(self.rtl)];
        provide(direction, column([s.into()])).into()
    }
}

fn page(show: Scrollbar, horizontal: bool, rtl: bool) -> Bench<Page> {
    let page = Page {
        show,
        horizontal,
        rtl,
    };
    let mut b = Bench::new(page, (100.0, 100.0));
    b.settle();
    b
}

fn state<A: App, S: Default + 'static, R>(
    b: &mut Bench<A>,
    i: usize,
    f: impl Fn(&mut S) -> R,
) -> R {
    let id = b.0.ids[i];
    f(b.0.states.get_mut(&id).unwrap().get::<S>())
}

fn shown(b: &mut Bench<Page>) -> f32 {
    let (now, last) = (b.0.now(), b.0.ids.len() - 1);
    state(b, last, |bar: &mut Bar| bar.shown.get(now))
}

fn offset(b: &mut Bench<Page>) -> f32 {
    let i = b.0.kinds.iter().position(|k| k.scrolls).unwrap();
    state(b, i, |s: &mut ScrollState| s.offset)
}

fn wheel(dx: f32, dy: f32) -> Event {
    let (x, y) = (50.0, 50.0);
    Event::Wheel { x, y, dx, dy }
}

#[test]
fn it_enters_fast_and_leaves_slowly_when_left_alone() {
    let mut b = page(Scrollbar::Auto, false, false);
    assert_eq!(shown(&mut b), 0.0);
    b.event(wheel(0.0, 40.0));
    b.paint();
    b.advance(ENTER);
    assert_eq!(shown(&mut b), 1.0);
    b.advance(LINGER - ENTER);
    assert!(shown(&mut b) > 0.9);
    b.advance(ENTER);
    let leaving = shown(&mut b);
    assert!(
        leaving > 0.0 && leaving < 1.0,
        "still on its way: {leaving}"
    );
    b.advance(LEAVE);
    assert_eq!(shown(&mut b), 0.0);

    // The mouse at the edge holds it there.
    b.hover(90.0, 50.0);
    b.advance(LINGER * 3);
    assert_eq!(shown(&mut b), 1.0);
    b.event(Event::Leave);
    b.settle();
    assert_eq!(shown(&mut b), 0.0);
}

#[test]
fn the_thumb_drags_and_the_track_jumps() {
    let mut b = page(Scrollbar::Auto, false, false);
    b.hover(95.0, 10.0);
    b.event(Event::PointerDown { x: 95.0, y: 10.0 });
    assert_eq!(offset(&mut b), 0.0, "grabbed, not moved");
    // 94 px of track, 24 of them thumb: a quarter of it, rounded up to the least.
    let scale = 300.0 / (94.0 - 24.0);
    b.event(Event::PointerMove { x: 60.0, y: 30.0 });
    assert!((offset(&mut b) - 20.0 * scale).abs() < 0.01);
    b.event(Event::PointerMove { x: 60.0, y: 500.0 });
    assert_eq!(offset(&mut b), 300.0);
    b.event(Event::PointerUp { x: 60.0, y: 500.0 });
    b.event(Event::PointerMove { x: 60.0, y: 10.0 });
    assert_eq!(offset(&mut b), 300.0, "let go");
    b.event(Event::PointerDown { x: 95.0, y: 50.0 });
    assert!((offset(&mut b) - 150.0).abs() < 0.01, "centred there");
}

#[test]
fn a_finger_scrolls_the_content_under_it() {
    let mut b = page(Scrollbar::Always, false, false);
    b.event(Event::PointerDown { x: 95.0, y: 50.0 });
    b.event(Event::PointerMove { x: 95.0, y: 20.0 });
    assert!(offset(&mut b) > 0.0 && offset(&mut b) <= 30.0);
}

#[test]
fn sideways_right_to_left_it_starts_at_the_right() {
    let mut b = page(Scrollbar::Auto, true, true);
    b.hover(90.0, 95.0);
    b.event(Event::PointerDown { x: 90.0, y: 95.0 });
    assert_eq!(offset(&mut b), 0.0);
    b.event(Event::PointerMove { x: 0.0, y: 95.0 });
    assert_eq!(offset(&mut b), 300.0);
}

#[test]
fn always_reserves_its_strip_on_its_side() {
    let content = |show, horizontal, rtl| {
        let mut b = page(show, horizontal, rtl);
        b.frame();
        let i = b.0.kinds.iter().position(|k| k.scrolls).unwrap();
        (b.0.placed[i + 1].rect, b.0.placed.last().unwrap().rect)
    };
    let (c, bar) = content(Scrollbar::Always, false, false);
    assert_eq!((c.x, c.w), (0.0, 100.0 - STRIP));
    assert_eq!(bar, Rect::new(0.0, 0.0, 100.0, 100.0));
    let (c, _) = content(Scrollbar::Always, false, true);
    assert_eq!((c.x, c.w), (STRIP, 100.0 - STRIP));
    assert_eq!(content(Scrollbar::Auto, false, false).0.w, 100.0);
}

/// A list, and a field of several lines, whose bar has its strip.
struct Strips(bool);

impl App for Strips {
    fn view(&self) -> Element {
        let items = Rc::new(RefCell::new((0..50).map(It).collect::<Vec<_>>()));
        let rows = list(items, |_: &It| spacer().height(30.0));
        let rows = rows.scrollbar(Scrollbar::Always).height(100.0);
        let field = text_input("m".repeat(60)).lines(2..=2);
        let field = field.scrollbar(Scrollbar::Always).on_change(|_, _| {});
        let direction = [Direction::Ltr, Direction::Rtl][usize::from(self.0)];
        provide(direction, column([rows.into(), field.into()])).into()
    }
}

#[test]
fn a_bar_that_stays_never_covers_content() {
    for rtl in [false, true] {
        let mut b = Bench::new(Strips(rtl), (200.0, 300.0));
        b.settle();
        let strip = if rtl {
            0.0..STRIP
        } else {
            200.0 - STRIP..200.0
        };
        let rows: Vec<Rect> =
            b.0.placed
                .iter()
                .map(|p| p.rect)
                .filter(|r| r.h == 30.0)
                .collect();
        assert!(rows.len() > 3);
        assert!(
            rows.iter()
                .all(|r| r.x >= strip.end || r.x + r.w <= strip.start),
            "{rows:?}"
        );
        // The caret at the end of a full line, wherever it is scrolled.
        b.tap(100.0, 120.0);
        for key in [Key::End, Key::Down, Key::Up, Key::End] {
            b.event(Event::Key(key));
            b.paint();
            let c = b.0.ime_area.unwrap();
            assert!(c.x >= strip.end || c.x + c.w <= strip.start, "{c:?}");
        }
    }
}

/// A field of four lines on a page that scrolls, showing two.
struct Notes(Rc<Cell<Option<bool>>>);

impl App for Notes {
    fn view(&self) -> Element {
        let field = stateful_with(
            || "one\ntwo\nthree\nfour".to_string(),
            |v: &String, h| {
                text_input(v.clone())
                    .lines(2..=2)
                    .on_change(h.set(|ui, v| *ui = v))
            },
        );
        let page = [
            field.into(),
            text("below").into(),
            spacer().height(900.0).into(),
        ];
        scroll(column(page).padding_right(20.0)).into()
    }
    fn fullscreen_changed(&self, on: bool) {
        self.0.set(Some(on));
    }
}

#[test]
fn a_finger_scrolls_a_field_and_taps_place_its_caret() {
    let mut b = Bench::new(Notes(Rc::default()), (200.0, 300.0));
    b.settle();
    let caret = |b: &mut Bench<Notes>| {
        b.paint();
        b.0.ime_area
    };
    // It starts at its end; dragging down goes back up, without focus.
    b.drag((60.0, 20.0), (60.0, 200.0), Duration::from_millis(300));
    b.settle();
    assert_eq!(caret(&mut b), None, "a scroll isn't a tap");
    assert_eq!(b.0.placed[2].rect.y, 0.0, "the page stays");
    b.tap(60.0, 20.0);
    let first = caret(&mut b).expect("a tap focuses");
    assert!(first.y < 20.0);
    b.type_text("X");
    b.event(Event::Key(Key::SelectAll));
    b.event(Event::Key(Key::Copy));
    let text = b.0.clipboard.get().unwrap();
    assert!(
        text.lines().next().unwrap().contains('X'),
        "on line one: {text}"
    );

    // Taking the page's scrollbar, or the field's, keeps the focus.
    b.hover(195.0, 15.0);
    b.event(Event::PointerDown { x: 195.0, y: 15.0 });
    b.event(Event::PointerUp { x: 195.0, y: 15.0 });
    assert!(caret(&mut b).is_some());
    // Selecting all left the caret at the end, two lines below the first.
    b.hover(175.0, 40.0);
    b.event(Event::PointerDown { x: 175.0, y: 40.0 });
    b.event(Event::PointerMove { x: 175.0, y: -60.0 });
    b.event(Event::PointerUp { x: 175.0, y: -60.0 });
    let away = caret(&mut b).expect("still focused");
    let field = b.0.placed[3].rect;
    assert!(
        away.y > field.y + field.h,
        "scrolled to the top: {away:?} {field:?}"
    );
}

#[test]
fn content_bounces_at_its_ends() {
    let mut b = page(Scrollbar::Auto, false, false);
    let top = |b: &Bench<Page>| b.0.placed[3].rect.y;
    let start = top(&b);
    // Pulled past the top it follows, less and less, and springs back.
    b.event(Event::PointerDown { x: 20.0, y: 20.0 });
    b.event(Event::PointerMove { x: 20.0, y: 60.0 });
    let near = top(&b) - start;
    b.event(Event::PointerMove { x: 20.0, y: 100.0 });
    let far = top(&b) - start;
    assert!(
        near > 10.0 && far > near && far < 2.0 * near,
        "{near} {far}"
    );
    assert_eq!(offset(&mut b), 0.0, "the offset itself stays in range");
    b.advance(Duration::from_millis(300));
    b.event(Event::PointerUp { x: 20.0, y: 100.0 });
    b.advance(Duration::from_millis(100));
    let back = top(&b) - start;
    assert!(back > 0.0 && back < far);
    b.settle();
    assert_eq!(top(&b), start);

    // The wheel bounces as it gets there, not again at the end.
    b.event(wheel(0.0, 1000.0));
    b.advance(Duration::from_millis(80));
    assert!(start - top(&b) > 305.0, "past the end: {}", top(&b));
    b.settle();
    assert_eq!(start - top(&b), 300.0);
    b.event(wheel(0.0, 40.0));
    b.advance(Duration::from_millis(80));
    assert_eq!(start - top(&b), 300.0);
}

#[test]
fn apps_hear_when_fullscreen_changes() {
    let heard = Rc::new(Cell::new(None));
    let mut b = Bench::new(Notes(heard.clone()), (200.0, 300.0));
    b.0.fullscreen_is(false);
    assert_eq!(heard.take(), None, "nothing changed");
    b.0.fullscreen_is(true);
    assert_eq!(heard.take(), Some(true));
    assert!(crate::fullscreen() && b.0.rebuild_due);
    b.0.fullscreen_is(false);
    assert_eq!(heard.take(), Some(false));
}

#[derive(Clone)]
struct It(u64);
impl Keyed for It {
    fn key(&self) -> u64 {
        self.0
    }
}

struct Rows(Rc<RefCell<Vec<It>>>);
impl App for Rows {
    fn view(&self) -> Element {
        // Taller than the list guesses before it has seen them.
        let row = |it: &It| spacer().height(40.0 + (it.0 % 3) as f32 * 20.0);
        column([list(self.0.clone(), row).height(200.0).into()]).into()
    }
}

#[test]
fn dragging_through_a_long_list_always_shows_rows() {
    let items = Rc::new(RefCell::new((0..5000).map(It).collect()));
    let mut b = Bench::new(Rows(items), (100.0, 200.0));
    b.settle();
    b.hover(95.0, 10.0);
    b.event(Event::PointerDown { x: 95.0, y: 10.0 });
    for y in [60.0, 150.0, 30.0, 500.0] {
        b.event(Event::PointerMove { x: 95.0, y });
        b.paint();
        let rows = b.0.placed.iter().map(|p| p.rect);
        let rows: Vec<Rect> = rows.filter(|r| [40.0, 60.0, 80.0].contains(&r.h)).collect();
        let top = rows.iter().map(|r| r.y).fold(f32::MAX, f32::min);
        let end = rows.iter().map(|r| r.y + r.h).fold(f32::MIN, f32::max);
        assert!(top <= 0.0 && end >= 199.0, "at {y}: {top}..{end}");
    }
}

/// Something a user or the app does to a scroller.
#[derive(Clone, Debug)]
enum Act {
    /// Dragged by this over so many ms, by a finger or the mouse, from its
    /// right edge, where the scrollbar is, or beside it.
    Drag(f32, u64, bool, bool),
    Wheel(f32),
    Wait(u64),
    /// Its content gets this many rows.
    Rows(usize),
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        3 => (-400.0..400.0f32, 1..300u64, any::<bool>(), any::<bool>())
            .prop_map(|(by, ms, mouse, edge)| {
                // No finger is faster than 8 px/ms; a list shows a frame or
                // two without rows when flung past those it has built.
                Act::Drag(by, ms.max((by.abs() / 8.0) as u64), mouse, edge)
            }),
        2 => (-300.0..300.0f32).prop_map(Act::Wheel),
        2 => (0..600u64).prop_map(Act::Wait),
        1 => (0..80usize).prop_map(Act::Rows),
    ]
}

/// A page, a list or a text field of so many rows, 200 px tall.
struct Any(u8, Rc<RefCell<Vec<It>>>, Scrollbar);

impl App for Any {
    fn view(&self) -> Element {
        let n = self.1.borrow().len();
        let page: Element = match self.0 {
            0 => {
                let rows = (0..n).map(|_| spacer().height(30.0).into());
                scroll(column(rows)).scrollbar(self.2).height(200.0).into()
            }
            1 => list(self.1.clone(), |it: &It| {
                spacer().height(30.0 + (it.0 % 3) as f32 * 15.0)
            })
            .animate(false)
            .scrollbar(self.2)
            .height(200.0)
            .into(),
            _ => text_input(vec!["line"; n.max(1)].join("\n"))
                .lines(8..=8)
                .scrollbar(self.2)
                .on_change(|_, _| {})
                .into(),
        };
        column([page]).into()
    }
}

proptest! {
    #[test]
    fn scrollers_stay_in_range_settle_and_never_show_a_gap(
        kind in 0..3u8,
        rows in 0..80usize,
        always in any::<bool>(),
        acts in proptest::collection::vec(act(), 1..12),
    ) {
        let fill = |n: usize| (0..n as u64).map(It).collect::<Vec<_>>();
        let items = Rc::new(RefCell::new(fill(rows)));
        let show = if always { Scrollbar::Always } else { Scrollbar::Auto };
        let mut b = Bench::new(Any(kind, items.clone(), show), (200.0, 300.0));
        b.settle();
        // Where the content shows, whether it has come to rest or not.
        let covered = |b: &mut Bench<Any>, slack: f32| -> Result<(), TestCaseError> {
            let heights = [30.0, 45.0, 60.0];
            let placed: Vec<Rect> = b.0.placed.iter().map(|p| p.rect).collect();
            let rows: Vec<&Rect> = placed.iter().filter(|r| heights.contains(&r.h)).collect();
            let top = rows.iter().map(|r| r.y).fold(f32::MAX, f32::min);
            let end = rows.iter().map(|r| r.y + r.h).fold(f32::MIN, f32::max);
            // Short content has nothing to cover the rest with.
            if kind < 2 && b.0.app.1.borrow().len() >= 7 {
                prop_assert!(top <= slack && end >= 199.0 - slack, "rows at {top}..{end}");
            }
            Ok(())
        };
        for a in &acts {
            match *a {
                Act::Drag(by, ms, mouse, edge) => {
                    let x = if edge { 195.0 } else { 80.0 };
                    match mouse {
                        true => b.hover(x, 100.0),
                        false => b.0.mouse = false,
                    }
                    b.drag((x, 100.0), (x, 100.0 + by), Duration::from_millis(ms));
                }
                Act::Wheel(dy) => b.event(Event::Wheel { x: 80.0, y: 100.0, dx: 0.0, dy }),
                Act::Wait(ms) => b.advance(Duration::from_millis(ms)),
                Act::Rows(n) => {
                    *items.borrow_mut() = fill(n);
                    b.frame();
                }
            }
            // Past an end there is a gap, but less than the box.
            b.advance(Duration::from_millis(40));
            covered(&mut b, 190.0)?;
        }
        // Out of a text field, whose caret blinks on. Panics if it never
        // comes to rest.
        b.tap(100.0, 290.0);
        b.settle();
        covered(&mut b, 0.5)?;
    }
}

#[test]
fn a_list_flung_to_its_end_rests_there() {
    let items = Rc::new(RefCell::new((0..3).map(It).collect::<Vec<_>>()));
    let mut b = Bench::new(Any(1, items.clone(), Scrollbar::Auto), (200.0, 300.0));
    b.settle();
    // The new rows count with an estimate until they are built.
    *items.borrow_mut() = (0..19).map(It).collect();
    b.frame();
    b.drag((80.0, 100.0), (80.0, -160.0), Duration::from_millis(1));
    b.settle();
    let rows = b.0.placed.iter().map(|p| p.rect);
    let rows = rows.filter(|r| [30.0, 45.0, 60.0].contains(&r.h));
    let end = rows.map(|r| r.y + r.h).fold(f32::MIN, f32::max);
    assert!((end - 200.0).abs() < 0.5, "the last row ends at {end}");
}
