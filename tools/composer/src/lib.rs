//! dfui-composer: draws a layout by hand, shapes and components on layers,
//! and exports it as a Rust module that needs only dfui.

pub mod doc;
pub mod editor;
pub mod export;
mod files;
mod menu;
mod panels;
mod stage;

use dfui::widgets::{Store, Styled, canvas, column, on_back, on_key, opacity, overlays, row};
use dfui::{App, Element, EventCx, Key, Radii, TextSizes, Theme};

use editor::{Editor, Tool};
use files::Files;

/// Height of the editor's controls, sized for a mouse.
const CONTROL: f32 = 26.0;

pub struct Composer(pub Store<Editor>);

impl App for Composer {
    fn view(&self) -> Element {
        let store = self.0.clone();
        overlays(move |overlays| {
            let s = store.clone();
            let files = Files {
                store: s.clone(),
                overlays,
            };
            store
                .view(move |e| {
                    let over = s.clone();
                    column([
                        keys(&files),
                        on_back(s.with(|e| match e.tool {
                            Tool::Pen => e.finish(),
                            Tool::Select => e.select(None),
                        }))
                        .into(),
                        panels::toolbar(&s, &files, e),
                        row([
                            panels::left(&s, e),
                            artboard(&s, e.faded),
                            panels::right(&s, &files, e),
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
        })
        .fill()
        .into()
    }
    fn theme(&self) -> Theme {
        let theme = match self.0.lock().dark {
            true => Theme::dark(),
            false => Theme::default(),
        };
        Theme {
            text: TextSizes {
                small: 11.0.into(),
                label: 12.0.into(),
                body: 13.0.into(),
                title: 16.0.into(),
                headline: 20.0.into(),
            },
            radius: Radii {
                medium: 6.0.into(),
                ..theme.radius
            },
            ..theme
        }
    }
    fn title(&self) -> String {
        "dfui composer".into()
    }
    fn size(&self) -> Option<(f32, f32)> {
        Some((1280.0, 820.0))
    }
}

fn artboard(s: &Store<Editor>, faded: bool) -> Element {
    let (page, items) = (s.clone(), s.clone());
    let items = canvas(move |cx| stage::items(cx, &items.lock())).fill();
    column([
        canvas(move |cx| stage::page(cx, &mut page.lock()))
            .absolute()
            .inset(0.0)
            .into(),
        opacity(if faded { 0.4 } else { 1.0 }, items)
            .absolute()
            .inset(0.0)
            .into(),
        stage::Stage(s.clone()).into(),
    ])
    .grow(1.0)
    .min_width(0.0)
    .into()
}

fn keys(files: &Files) -> Element {
    let (s, files) = (files.store.clone(), files.clone());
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
            Key::Char('r') => done(&|e| e.unreferenced = !e.unreferenced),
            Key::Char('t') => done(&|e| e.faded = !e.faded),
            Key::Char('0') => done(&|e| e.view = None),
            Key::Command('z') => done(&Editor::undo),
            Key::Command('Z' | 'y') => done(&Editor::redo),
            Key::Command('q') => files.quit(cx),
            Key::Command('d') => done(&Editor::duplicate),
            Key::Command('n') => files.new_drawing(cx),
            Key::Command('o') => files.open(cx),
            Key::Command('s') => files.save(),
            Key::Command('S') => files.save_as(),
            _ => return,
        }
        cx.stop();
    })
    .into()
}
