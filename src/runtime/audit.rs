//! Measures the default widgets against the rules in `docs/design-rules.md`
//! and holds them to the ones they meet. Print the measurements with
//! `cargo test -p dfui audit -- --nocapture`.

use super::*;
use crate::Theme;
use crate::icons;
use crate::layout::{child_indices, walk};
use crate::widgets::CONTROL_HEIGHT;
use crate::widgets::Styled;
use crate::widgets::{
    button, checkbox, choice_chip, column, dropdown, icon_button, number_input, radio, row,
    segmented, slider, tabs, text, text_input, toggle,
};

struct Gallery;

/// Controls meant to sit in one row, so they share [`CONTROL_HEIGHT`].
const FORM: [&str; 7] = [
    "button",
    "button \"OK\"",
    "text_input",
    "number_input",
    "segmented",
    "tabs",
    "dropdown",
];

fn controls() -> Vec<(&'static str, Element)> {
    vec![
        ("button", button(text("Save")).on_click(|_| {}).into()),
        ("button \"OK\"", button(text("OK")).on_click(|_| {}).into()),
        (
            "tabs, one-letter labels",
            tabs(["A", "B", "C"], 0).on_change(|_, _| {}).into(),
        ),
        (
            "icon_button",
            icon_button(&icons::close()).on_click(|_| {}).into(),
        ),
        ("toggle", toggle(false).on_change(|_, _| {}).into()),
        ("checkbox", checkbox(false).on_change(|_, _| {}).into()),
        ("radio", radio(false, text("One")).on_select(|_| {}).into()),
        ("slider", slider(0.5, 0.0..=1.0).on_change(|_, _| {}).into()),
        ("text_input", text_input("abc").on_change(|_, _| {}).into()),
        (
            "number_input",
            number_input(1.0).on_change(|_, _| {}).into(),
        ),
        (
            "segmented",
            segmented(["A", "B"], 0).on_change(|_, _| {}).into(),
        ),
        (
            "tabs",
            tabs(["Home", "Settings"], 0).on_change(|_, _| {}).into(),
        ),
        (
            "choice_chip",
            choice_chip("Tag", false).on_click(|_| {}).into(),
        ),
        (
            "dropdown",
            dropdown(["One", "Two"], 0).on_change(|_, _| {}).into(),
        ),
    ]
}

impl App for Gallery {
    fn view(&self) -> Element {
        column(controls().into_iter().map(|(_, c)| row([c]).into())).into()
    }
}

#[test]
fn audit() {
    let mut rt = Runtime::new(Gallery);
    rt.viewport = (400.0, 2000.0);
    rt.relayout();
    let nodes = walk(&rt.root, &rt.ids);
    println!("\n| control | visible focus targets (w × h) | min side |");
    println!("|---|---|---|");
    for ((name, _), entry) in controls().iter().zip(child_indices(&rt.ends, 0)) {
        let sizes: Vec<_> = (entry..rt.ends[entry])
            .filter(|&i| nodes[i].w.focus().is_some())
            .map(|i| rt.placed[i].rect.intersect(&rt.placed[i].clip))
            .filter(|r| r.w > 0.0 && r.h > 0.0)
            .collect();
        let list: Vec<_> = sizes
            .iter()
            .map(|r| format!("{:.0} × {:.0}", r.w, r.h))
            .collect();
        let min = sizes.iter().map(|r| r.w.min(r.h)).fold(f32::MAX, f32::min);
        println!("| {name} | {} | {min:.0} |", list.join(", "));
        assert!(min >= 24.0, "{name}: target {min} below WCAG 2.5.8's 24");
        if FORM.contains(name) {
            for r in &sizes {
                assert_eq!(r.h, CONTROL_HEIGHT, "{name}: height");
            }
        }
    }

    let line = rt.text.line_height(crate::text::Font::DEFAULT, 16.0);
    println!("\n16 px text line: {line} px");

    let t = Theme::default();
    println!("\n| pair | contrast |");
    println!("|---|---|");
    for (name, fg, bg) in [
        ("ink / background", t.ink, t.background),
        ("muted / background", t.muted, t.background),
        ("on_accent / accent", t.on_accent, t.accent),
        ("on_danger / danger", t.on_danger, t.danger),
        ("on_inverse / inverse", t.on_inverse, t.inverse),
        ("accent / background", t.accent, t.background),
        ("outline / background", t.outline, t.background),
        ("track / background", t.track, t.background),
        ("divider / background", t.divider, t.background),
        ("selected / background", t.selected, t.background),
        ("ink / selected", t.ink, t.selected),
        ("accent / track", t.accent, t.track),
    ] {
        println!("| {name} | {:.2} |", fg.contrast(bg));
    }
}

/// Nodes drawn outside their parent's box, other than in a layer or a
/// scroller's content, as "parent > child" node indices with both boxes.
fn escapes<A: App>(rt: &Runtime<A>) -> Vec<String> {
    let nodes = walk(&rt.root, &rt.ids);
    let mut free = vec![false; nodes.len()];
    let mut out = vec![];
    for (i, n) in nodes.iter().enumerate() {
        let Some(p) = n.parent else { continue };
        free[i] = free[p] || nodes[p].w.scrolls() || n.w.layer().is_some();
        let (r, pr) = (rt.placed[i].rect, rt.placed[p].rect);
        let inside = r.x >= pr.x - 0.5
            && r.y >= pr.y - 0.5
            && r.x + r.w <= pr.x + pr.w + 0.5
            && r.y + r.h <= pr.y + pr.h + 0.5;
        if !free[i] && r.w > 0.0 && r.h > 0.0 && !inside {
            out.push(format!("{p} {pr:?} > {i} {r:?}"));
        }
    }
    out
}

#[test]
fn controls_stay_inside_their_parents() {
    let mut rt = Runtime::new(Gallery);
    rt.viewport = (400.0, 2000.0);
    rt.relayout();
    assert_eq!(escapes(&rt), Vec::<String>::new());
}

/// The demo's Focus tab on a narrow phone: segments and a dropdown in a row
/// too short for both at their natural widths.
struct Squeezed;

impl App for Squeezed {
    fn view(&self) -> Element {
        let pickers = row([
            segmented(["Day", "Week", "Month"], 0).into(),
            dropdown(["Apple", "Pear", "Plum"], 0).into(),
        ]);
        column([pickers.gap(12.0).width(272.0).into()]).into()
    }
}

#[test]
fn a_short_row_shrinks_segments_and_dropdowns() {
    let mut rt = Runtime::new(Squeezed);
    rt.viewport = (400.0, 400.0);
    rt.relayout();
    assert_eq!(escapes(&rt), Vec::<String>::new());
}

/// Text sizes, corner radii and animation durations in widgets come from
/// `tokens`, so the scales stay small and change together.
#[test]
fn widgets_use_tokens() {
    // Timers that aren't animation, icon sizes, and square corners.
    let allowed = [
        "const FIRST_FRAME",
        "const BLINK",
        "const LONG_PRESS",
        "const LINGER",
        "size: 24.0",
        "radius(0.0)",
        "radius: 0.0",
    ];
    let banned = ["from_millis(", ".size(", "size: ", ".radius(", "radius: "];
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/widgets");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        let code = src.split("#[cfg(test)]").next().unwrap();
        for (n, line) in code.lines().enumerate() {
            if line.trim_start().starts_with("//") || allowed.iter().any(|a| line.contains(a)) {
                continue;
            }
            for b in banned {
                let literal = line
                    .match_indices(b)
                    .any(|(i, _)| line[i + b.len()..].starts_with(|c: char| c.is_ascii_digit()));
                assert!(
                    !literal,
                    "{}:{}: use tokens: {}",
                    path.display(),
                    n + 1,
                    line.trim()
                );
            }
        }
    }
}
