//! dfui-composer: draws a layout by hand, shapes and components on layers,
//! and exports it as a Rust module that needs only dfui.

pub mod doc;
pub mod editor;
pub mod export;
mod panels;
mod stage;

use dfui::widgets::{Store, Styled, canvas, column, on_back, on_key, row};
use dfui::{App, Element, EventCx, Key, Theme};

use editor::{Editor, Tool};

pub struct Composer(pub Store<Editor>);

impl App for Composer {
    fn view(&self) -> Element {
        let s = self.0.clone();
        self.0
            .view(move |e| {
                let over = s.clone();
                column([
                    keys(&s),
                    on_back(s.with(|e| match e.tool {
                        Tool::Pen => e.finish(),
                        Tool::Select => e.select(None),
                    }))
                    .into(),
                    panels::toolbar(&s, e),
                    row([
                        panels::left(&s, e),
                        stage::Stage(s.clone()).into(),
                        panels::right(&s, e),
                    ])
                    .fill()
                    .into(),
                    panels::status(e),
                    canvas(move |cx| panels::ghost(cx, &over.lock()))
                        .absolute()
                        .inset(0.0)
                        .into(),
                ])
                .fill()
            })
            .fill()
            .into()
    }
    fn theme(&self) -> Theme {
        match self.0.lock().dark {
            true => Theme::dark(),
            false => Theme::default(),
        }
    }
    fn title(&self) -> String {
        "dfui composer".into()
    }
    fn size(&self) -> Option<(f32, f32)> {
        Some((1280.0, 820.0))
    }
}

fn keys(s: &Store<Editor>) -> Element {
    let s = s.clone();
    on_key(move |cx: &mut EventCx, k| {
        let far = if cx.shift { 10.0 } else { 1.0 };
        let done = |f: &dyn Fn(&mut Editor)| {
            s.update(|e| f(e));
        };
        match k {
            Key::Delete | Key::Backspace => done(&Editor::delete),
            Key::Left => done(&|e| e.nudge(-far, 0.0)),
            Key::Right => done(&|e| e.nudge(far, 0.0)),
            Key::Up => done(&|e| e.nudge(0.0, -far)),
            Key::Down => done(&|e| e.nudge(0.0, far)),
            Key::Enter => done(&Editor::finish),
            Key::Char('v') => done(&Editor::finish),
            // From the end of a selected line, the pen goes on drawing it.
            Key::Char('p') => done(&|e| e.tool = Tool::Pen),
            Key::Char('0') => done(&|e| e.view = None),
            Key::Command('z') => done(&Editor::undo),
            Key::Command('Z' | 'y') => done(&Editor::redo),
            Key::Command('d') => done(&Editor::duplicate),
            Key::Command('s') => done(&Editor::save),
            _ => return,
        }
        cx.stop();
    })
    .into()
}
