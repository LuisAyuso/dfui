//! Turns a document into Rust source that needs nothing but dfui.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;
use std::io::Write as _;
use std::process::{Command, Stdio};

use dfui::path::Quad;

use crate::doc::{Align, Document, Ink, Item, Kind, Outline, Paint, ROLES};

const KEYWORDS: [&str; 51] = [
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// In the first line of every exported module.
pub const MARK: &str = "drawn in dfui-composer";

/// The module for `doc`, formatted if rustfmt is installed.
pub fn export(doc: &Document) -> String {
    let source = source(doc);
    format(&source).unwrap_or(source)
}

fn format(source: &str) -> Option<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // rustfmt prints nothing before it has read everything.
    child.stdin.take()?.write_all(source.as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// Functions and variables of the module that a shape's name would hide.
const RESERVED: [&str; 21] = [
    "along",
    "area",
    "at",
    "b",
    "button",
    "canvas",
    "color",
    "column",
    "container",
    "cx",
    "default",
    "flatten",
    "from",
    "image",
    "l",
    "length",
    "opacity",
    "shape",
    "spacer",
    "text",
    "view",
];

/// What an item is called in the code, unique in the module.
struct Names(HashSet<String>);

impl Names {
    fn new() -> Names {
        Names(HashSet::new())
    }

    fn take(&mut self, name: &str) -> String {
        let base = snake(name);
        let all = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}_{n}")));
        let free = all.into_iter().find(|s| !self.0.contains(s)).unwrap();
        self.0.insert(free.clone());
        free
    }
}

fn snake(name: &str) -> String {
    let (mut out, mut last) = (String::new(), ' ');
    for c in name.chars() {
        let hump = c.is_ascii_uppercase() && (last.is_ascii_lowercase() || last.is_ascii_digit());
        last = c;
        if c.is_ascii_alphanumeric() {
            if hump {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_end_matches('_');
    match out {
        "" => "item".into(),
        _ if out.starts_with(|c: char| c.is_ascii_digit()) => format!("n{out}"),
        _ if KEYWORDS.contains(&out) => format!("{out}_"),
        _ => out.into(),
    }
}

/// The exported struct's name.
pub fn type_name(name: &str) -> String {
    let camel: String = snake(name)
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| w[..1].to_ascii_uppercase() + &w[1..])
        .collect();
    // Names the module imports itself.
    let taken = [
        "Self",
        "Bitmap",
        "Canvas",
        "Color",
        "Container",
        "Default",
        "Element",
        "EventCx",
        "Fit",
        "Font",
        "From",
        "Into",
        "PaintCx",
        "Path",
        "Point",
        "Quad",
        "Rect",
        "Role",
        "Shape",
        "Some",
        "None",
        "Option",
        "Stroke",
        "String",
        "Styled",
        "Box",
        "Fn",
        "Vec",
        "AlignItems",
    ];
    match taken.contains(&camel.as_str()) {
        true => camel + "Layout",
        false => camel,
    }
}

fn num(v: f32) -> String {
    // Hundredths of a px are plenty, and + 0.0 turns -0 into 0.
    format!("{:?}", (v * 100.0).round() / 100.0 + 0.0)
}

fn quads(q: &[Quad]) -> String {
    let point = |p: [f32; 2]| format!("[{}, {}]", num(p[0]), num(p[1]));
    let quad = |q: &Quad| format!("[{}]", q.map(point).join(", "));
    format!("[{}]", q.iter().map(quad).collect::<Vec<_>>().join(", "))
}

/// The dfui items the module names, by path.
#[derive(Default)]
struct Uses(BTreeSet<(&'static str, &'static str)>);

impl Uses {
    fn root(&mut self, names: &[&'static str]) {
        self.0.extend(names.iter().map(|n| ("dfui", *n)));
    }
    fn widgets(&mut self, names: &[&'static str]) {
        self.0.extend(names.iter().map(|n| ("dfui::widgets", *n)));
    }
    /// `p` without its opacity, as an `Ink` or a `Color`.
    fn paint(&mut self, p: Paint) -> String {
        match p.ink {
            Ink::Role(r) => {
                self.root(&["Role"]);
                format!("Role::{}", ROLES.iter().find(|x| x.2 == r).unwrap().1)
            }
            Ink::Rgb(c) => {
                self.root(&["Color"]);
                format!("Color::hex(0x{c:06x})")
            }
        }
    }
    /// `p` as a `Color` where there is a `PaintCx`.
    fn color(&mut self, p: Paint) -> String {
        let ink = self.paint(p);
        match p.percent {
            100 => format!("cx.color({ink})"),
            _ => format!("cx.color({ink}).alpha({:?})", p.opacity()),
        }
    }
    /// `e`, a widget, at the opacity of `p`.
    fn faded(&mut self, e: String, p: Paint) -> String {
        match p.percent {
            100 => format!("{e}.into()"),
            _ => {
                self.widgets(&["opacity"]);
                // The fade has no box of its own, so it must cover the layout.
                format!(
                    "opacity({:?}, container({e}).absolute().inset(0.0)).absolute().inset(0.0).into()",
                    p.opacity()
                )
            }
        }
    }
}

#[derive(Default)]
struct Parts {
    uses: Uses,
    /// Declaration, default and docs of each field.
    fields: Vec<(String, String, String)>,
    outlines: String,
    /// Code of the elements, bottom first.
    children: String,
    at: bool,
}

fn source(doc: &Document) -> String {
    let mut p = Parts::default();
    let mut names = Names::new();
    let ty = type_name(&doc.name);
    p.uses.root(&["Element"]);
    p.uses.widgets(&["Styled", "container", "spacer"]);
    for layer in doc
        .layers
        .iter()
        .filter(|l| !l.hidden && !l.items.is_empty())
    {
        // A line break would end the comment.
        let name = layer.name.replace(char::is_control, " ");
        writeln!(p.children, "// {name}").unwrap();
        let mut run: Vec<Drawn> = Vec::new();
        for item in &layer.items {
            let base = match &item.kind {
                Kind::Shape(_) if RESERVED.contains(&snake(&item.name).as_str()) => {
                    format!("{} shape", item.name)
                }
                _ => item.name.clone(),
            };
            let name = names.take(&base);
            match &item.kind {
                Kind::Shape(s) => {
                    let line = names.take(&format!("{name} line"));
                    let text = names.take(&format!("{name} text"));
                    run.push(Drawn {
                        what: item.name.replace(char::is_control, " "),
                        path: names.take(&format!("{name} path")),
                        name,
                        line,
                        text,
                        shape: s,
                    });
                }
                _ => {
                    shapes(&mut p, &mut run);
                    component(&mut p, item, name, &mut names);
                }
            }
        }
        shapes(&mut p, &mut run);
    }
    let (w, h) = (num(doc.width), num(doc.height));
    let background = match doc.background {
        Some(b) if b.percent == 100 => format!(".bg({})", p.uses.paint(b)),
        Some(b) => {
            // Under everything else.
            p.uses.widgets(&["canvas"]);
            let c = p.uses.color(b);
            let paint =
                format!("canvas(|cx| cx.fill(cx.rect, 0.0, {c})).absolute().inset(0.0).into(),\n");
            p.children.insert_str(0, &paint);
            String::new()
        }
        None => String::new(),
    };
    module(doc, &ty, p, (&w, &h), &background)
}

/// The module around what `source` collected.
fn module(doc: &Document, ty: &str, mut p: Parts, (w, h): (&str, &str), bg: &str) -> String {
    let drawn = !p.outlines.is_empty();
    p.uses.widgets(&["column"]);
    if !p.children.contains("container(") {
        p.uses.0.remove(&("dfui::widgets", "container"));
    }
    if !p.children.contains("spacer(") {
        p.uses.0.remove(&("dfui::widgets", "spacer"));
    }
    let filled = p.children.contains("shape(Path") || p.children.contains("area(&");
    if filled {
        p.uses.root(&["Path", "Rect", "Shape"]);
    }
    if drawn {
        p.uses.0.insert(("dfui::path", "Quad"));
    }
    let mut out = String::new();
    let title = doc.name.replace(char::is_control, " ");
    writeln!(
        out,
        "//! {title}, {MARK}. Change it there and export it again.\n"
    )
    .unwrap();
    for path in ["dfui", "dfui::path", "dfui::taffy", "dfui::widgets"] {
        let names: Vec<&str> = (p.uses.0.iter())
            .filter(|u| u.0 == path)
            .map(|u| u.1)
            .collect();
        match names.as_slice() {
            [] => {}
            [one] => writeln!(out, "use {path}::{one};").unwrap(),
            more => writeln!(out, "use {path}::{{{}}};", more.join(", ")).unwrap(),
        }
    }
    out.push('\n');
    out.push_str(&p.outlines);
    writeln!(out, "\n/// The layout, with what the app puts into it.").unwrap();
    if p.fields.is_empty() {
        writeln!(out, "#[derive(Default)]\npub struct {ty};").unwrap();
    } else {
        writeln!(out, "pub struct {ty} {{").unwrap();
        for (field, _, docs) in &p.fields {
            writeln!(out, "/// {docs}\npub {field},").unwrap();
        }
        writeln!(
            out,
            "}}\n\nimpl Default for {ty} {{\nfn default() -> Self {{\n{ty} {{"
        )
        .unwrap();
        for (_, default, _) in &p.fields {
            writeln!(out, "{default},").unwrap();
        }
        writeln!(out, "}}\n}}\n}}").unwrap();
    }
    writeln!(
        out,
        "\nimpl {ty} {{\n/// Width and height, logical px.\n\
         pub const SIZE: (f32, f32) = ({w}, {h});\n\n\
         pub fn view(self) -> Element {{\n\
         column([\n{}]){bg}.width({ty}::SIZE.0).height({ty}::SIZE.1).shrink(0.0).into()\n}}\n}}\n\n\
         impl From<{ty}> for Element {{\nfn from(l: {ty}) -> Element {{\nl.view()\n}}\n}}",
        p.children
    )
    .unwrap();
    if p.at {
        out.push_str(
            "\n/// `w` in a box of the layout: left, top, width, height.\n\
             fn at<W: Styled>(w: W, [x, y, width, height]: [f32; 4]) -> W {\n\
             w.absolute().inset_left(x).inset_top(y).width(width).height(height)\n}\n",
        );
    }
    if filled {
        writeln!(
            out,
            "\nfn shape(path: Path) -> Shape {{\n\
             let (w, h) = {ty}::SIZE;\n\
             Shape::new(path, Rect::new(0.0, 0.0, w, h))\n}}"
        )
        .unwrap();
    }
    if p.children.contains("along(cx") {
        out.push_str(
            "\n/// `s` along `line`: how much of the room left lies before it, then px along\n\
             /// the line and off it.\n\
             fn along(cx: &mut PaintCx, s: &str, font: Font, size: f32, color: Color, \
             line: &[Point], [share, x, y]: [f32; 3]) {\n\
             let spare = length(line) - cx.measure(s, font, size, None).width;\n\
             cx.text_along(s, font, size, color, line, (spare * share + x, y));\n}\n",
        );
    }
    if p.children.contains("area(&") {
        out.push_str(
            "\nfn area(edge: &[Quad]) -> Shape {\n\
             shape(Path { contours: vec![edge.to_vec()] })\n}\n",
        );
    }
    out
}

/// A shape to draw and what its parts are called in the code.
struct Drawn<'a> {
    what: String,
    name: String,
    line: String,
    text: String,
    path: String,
    shape: &'a Outline,
}

/// One canvas for shapes that lie directly on each other; empties `run`.
fn shapes(p: &mut Parts, run: &mut Vec<Drawn>) {
    let (mut made, mut drawn) = (String::new(), String::new());
    for d in run.drain(..) {
        let (name, stroked, s) = (d.name, d.line, d.shape);
        let edge = s.drawn();
        let line = s.line.as_ref().filter(|l| l.width > 0.0);
        if edge.is_empty() || (s.fill.is_none() && line.is_none() && s.text.is_none()) {
            continue;
        }
        let upper = name.to_ascii_uppercase();
        let area = s.area().contours.remove(0);
        // An open line's area has one more side than the line.
        let open = s.fill.is_some() && area.len() != edge.len();
        let whole = if s.fill.is_some() { &area } else { &edge };
        let len = whole.len();
        writeln!(
            p.outlines,
            "const {upper}: [Quad; {len}] = {};",
            quads(whole)
        )
        .unwrap();
        if let Some(fill) = s.fill {
            let c = p.uses.color(fill);
            writeln!(made, "let {name} = area(&{upper});").unwrap();
            writeln!(drawn, "cx.shape(&{name}, cx.rect, {c});").unwrap();
        }
        let whole_edge = match open {
            true => format!("&{upper}[..{}]", edge.len()),
            false => format!("&{upper}"),
        };
        if let Some(l) = line {
            p.uses.0.insert(("dfui::path", "Stroke"));
            let c = p.uses.color(l.color);
            let pattern: Vec<String> = l.pattern().into_iter().map(num).collect();
            let stroke = match l.stroke().caps[0] {
                true => "round",
                false => "new",
            };
            writeln!(
                made,
                "let {stroked} = shape(Path::outline({whole_edge}, Stroke::{stroke}({}), &[{}]));",
                num(l.width),
                pattern.join(", ")
            )
            .unwrap();
            writeln!(drawn, "cx.shape(&{stroked}, cx.rect, {c});").unwrap();
        }
        if let Some(t) = &s.text {
            p.uses.root(&["Color", "Font", "PaintCx"]);
            p.uses
                .0
                .extend(["Point", "flatten", "length"].map(|n| ("dfui::path", n)));
            let (path, text) = (d.path, d.text);
            match t.flip {
                true => writeln!(
                    made,
                    "let mut {path} = flatten({whole_edge});\n{path}.reverse();"
                ),
                false => writeln!(made, "let {path} = flatten({whole_edge});"),
            }
            .unwrap();
            let words = match t.bound {
                true => {
                    writeln!(made, "let {text} = self.{text};").unwrap();
                    p.fields.push((
                        format!("{text}: String"),
                        format!("{text}: {:?}.into()", t.text),
                        format!("The text along \"{}\".", d.what),
                    ));
                    format!("&{text}")
                }
                false => format!("{:?}", t.text),
            };
            let font = if t.bold { "BOLD" } else { "DEFAULT" };
            let c = p.uses.color(t.color);
            writeln!(
                drawn,
                "let color = {c};\nalong(cx, {words}, Font::{font}, {}, color, &{path}, [{:?}, {}, {}]);",
                num(t.size),
                t.align.share(),
                num(t.shift),
                num(-t.lift),
            )
            .unwrap();
        }
    }
    if !made.is_empty() {
        p.uses.widgets(&["canvas"]);
        writeln!(
            p.children,
            "{{\n{made}canvas(move |cx| {{\n{drawn}}}).absolute().inset(0.0).into()\n}},"
        )
        .unwrap();
    }
}

fn component(p: &mut Parts, item: &Item, name: String, names: &mut Names) {
    p.at = true;
    let r = item.bounds();
    let at = format!("[{}, {}, {}, {}]", num(r.x), num(r.y), num(r.w), num(r.h));
    let what = item.name.replace(char::is_control, " ");
    let code = match &item.kind {
        Kind::Shape(_) => return,
        Kind::Text(t) => {
            p.uses.widgets(&["text"]);
            let s = match t.bound {
                true => {
                    p.fields.push((
                        format!("{name}: String"),
                        format!("{name}: {:?}.into()", t.text),
                        format!("The text \"{what}\"."),
                    ));
                    format!("self.{name}")
                }
                false => format!("{:?}", t.text),
            };
            let bold = match t.bold {
                true => {
                    p.uses.root(&["Font"]);
                    ".font(Font::BOLD)"
                }
                false => "",
            };
            let c = p.uses.paint(t.color);
            let label = format!("text({s}){bold}.size({}).color({c})", num(t.size));
            let boxed = match t.align {
                Align::Start => label,
                Align::Center | Align::End => {
                    p.uses.0.insert(("dfui::taffy", "AlignItems"));
                    let side = if t.align == Align::End {
                        "END"
                    } else {
                        "CENTER"
                    };
                    format!("container({label}).align(AlignItems::{side})")
                }
            };
            p.uses.faded(format!("at({boxed}, {at})"), t.color)
        }
        Kind::Image(i) => {
            p.uses.root(&["Bitmap", "Fit", "Role"]);
            p.uses.widgets(&["image"]);
            p.fields.push((
                format!("{name}: Option<Bitmap>"),
                format!("{name}: None"),
                format!("The picture \"{what}\", cropped to its box; a plain box without."),
            ));
            let radius = num(i.radius);
            format!(
                "match self.{name} {{\n\
                 Some(b) => at(image(b).fit(Fit::Cover).radius({radius}), {at}).into(),\n\
                 None => at(spacer().bg(Role::Track).radius({radius}), {at}).into(),\n}}"
            )
        }
        Kind::Button(b) => {
            let on = names.take(&format!("on {name}"));
            p.uses.root(&["EventCx"]);
            p.uses.widgets(&["button", "text"]);
            p.fields.push((
                format!("{name}: String"),
                format!("{name}: {:?}.into()", b.text),
                format!("The label of the button \"{what}\"."),
            ));
            p.fields.push((
                format!("{on}: Box<dyn Fn(&mut EventCx)>"),
                format!("{on}: Box::new(|_| {{}})"),
                format!("Runs when \"{what}\" is tapped."),
            ));
            let c = p.uses.paint(b.color);
            let radius = num(b.radius);
            // A button is as tall as the theme's controls unless told not to be.
            let w = format!(
                "at(button(text(self.{name})).color({c}).radius({radius}).padding(0.0)\
                 .min_height(0.0).on_click(self.{on}), {at})"
            );
            p.uses.faded(w, b.color)
        }
        Kind::Slot(_) => {
            p.fields.push((
                format!("{name}: Option<Element>"),
                format!("{name}: None"),
                format!("What goes into the slot \"{what}\"."),
            ));
            format!("at(container(self.{name}.unwrap_or_else(|| spacer().into())), {at}).into()")
        }
    };
    writeln!(p.children, "{code},").unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_identifiers() {
        let mut n = Names::new();
        assert_eq!(n.take("Hero Image"), "hero_image");
        assert_eq!(n.take("heroImage"), "hero_image_2");
        assert_eq!(n.take("SIZE of ID3"), "size_of_id3");
        assert_eq!(n.take("2nd line"), "n2nd_line");
        assert_eq!(n.take("Übung!"), "bung");
        assert_eq!(n.take("type"), "type_");
        assert_eq!(n.take("…"), "item");
        assert_eq!(type_name("boarding pass"), "BoardingPass");
        assert_eq!(type_name("shape"), "ShapeLayout");
    }

    #[test]
    fn numbers_are_short_floats() {
        assert_eq!(num(3.0), "3.0");
        assert_eq!(num(-0.001), "0.0");
        assert_eq!(num(1.23456), "1.23");
    }
}
