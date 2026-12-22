//! The public test driver: an app tapped, typed into, dragged and held
//! through `Bench`, on its virtual clock.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use dfui::taffy::{AvailableSpace, Size};
use dfui::widgets::{Gesture, Styled, Tap, button, column, scroll, stateful, text, text_input};
use dfui::{App, Bench, Element, Event, EventCx, Key, PaintCx, Text, Widget};

type Log = Rc<RefCell<Vec<String>>>;

/// A 100 px square that logs the gestures its `Tap` recognizes.
struct Hold(Log);

impl Widget for Hold {
    fn measure(&self, _: Size<Option<f32>>, _: Size<AvailableSpace>, _: &Text) -> Size<f32> {
        Size {
            width: 100.0,
            height: 100.0,
        }
    }
    fn paint(&self, _: &mut PaintCx) {}
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if let Some(g) = cx.with_state(|t: &mut Tap, cx| t.gesture(ev, cx)) {
            let name = match g {
                Gesture::Tap => "tap",
                Gesture::DoubleTap => "double tap",
                Gesture::LongPress => "long press",
            };
            self.0.borrow_mut().push(name.into());
        }
    }
}

struct Driven {
    log: Log,
    insets: Rc<Cell<[f32; 4]>>,
}

impl App for Driven {
    fn view(&self) -> Element {
        self.insets.set(dfui::insets());
        let (log, typed) = (self.log.clone(), self.log.clone());
        let rows = (0..30).map(move |i| {
            let log = log.clone();
            button(text(format!("Row {i}")))
                .list_item()
                .height(40.0)
                .on_click(move |_| log.borrow_mut().push(format!("row {i}")))
                .into()
        });
        let field = stateful(move |s: &String, h| {
            let typed = typed.clone();
            text_input(s.clone()).on_change(move |cx, v: String| {
                typed.borrow_mut().push(format!("typed {v}"));
                cx.update(h, |s: &mut String| *s = v);
            })
        });
        column([
            Element::new(Hold(self.log.clone())),
            field.height(40.0).into(),
            scroll(column(rows)).height(160.0).into(),
        ])
        .into()
    }
}

fn driven() -> (Bench<Driven>, Log, Rc<Cell<[f32; 4]>>) {
    let (log, insets) = (Log::default(), Rc::new(Cell::new([0.0; 4])));
    let app = Driven {
        log: log.clone(),
        insets: insets.clone(),
    };
    (Bench::new(app, (200.0, 300.0)), log, insets)
}

fn last(log: &Log) -> String {
    log.borrow().last().cloned().unwrap_or_default()
}

#[test]
fn taps_hold_types_and_drags() {
    let (mut b, log, _) = driven();
    b.tap(50.0, 50.0);
    assert_eq!(last(&log), "tap");

    // A press held past half a second on the virtual clock.
    b.event(Event::PointerDown { x: 50.0, y: 50.0 });
    b.advance(Duration::from_millis(600));
    assert_eq!(last(&log), "long press");
    b.event(Event::PointerUp { x: 50.0, y: 50.0 });

    b.tap(100.0, 120.0);
    b.type_text("hi");
    assert_eq!(last(&log), "typed hi");
    b.key(Key::Backspace);
    assert_eq!(last(&log), "typed h");

    b.tap(100.0, 160.0);
    assert_eq!(last(&log), "row 0");
    // Dragged up by 200 px, at 40 px/s: too slow to fling.
    b.drag((100.0, 280.0), (100.0, 80.0), Duration::from_secs(5));
    b.settle();
    b.tap(100.0, 160.0);
    assert_eq!(last(&log), "row 5", "200 px is five 40 px rows");
    // The same drag in a fifth of a second flings on past it.
    b.drag((100.0, 280.0), (100.0, 80.0), Duration::from_millis(200));
    b.settle();
    b.tap(100.0, 160.0);
    let row: usize = last(&log)[4..].parse().unwrap();
    assert!(row > 10, "flung to {row}");
}

#[test]
fn insets_reach_the_view() {
    let (mut b, _, insets) = driven();
    assert_eq!(insets.get(), [0.0; 4]);
    b.insets([24.0, 0.0, 48.0, 0.0]);
    assert_eq!(insets.get(), [24.0, 0.0, 48.0, 0.0]);
}
