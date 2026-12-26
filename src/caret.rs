//! Where a caret goes in typed text: on a line, whose parts may read either
//! way, and across the rows of a wrapped one.

use std::ops::Range;

use taffy::Direction;
use unicode_segmentation::UnicodeSegmentation;

use crate::text::{Font, Text};

/// A caret position in chars. Where the direction changes, one position shows
/// in two places: after the char before it or, with `lead`, before the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spot {
    pub pos: usize,
    pub lead: bool,
}

/// One grapheme, so a caret never lands between a letter and its accent.
struct Cell {
    chars: Range<usize>,
    left: f32,
    right: f32,
    rtl: bool,
}

impl Cell {
    fn edge(&self, right: bool) -> Spot {
        // Its end is on the right if it reads left to right.
        match right != self.rtl {
            true => Spot {
                pos: self.chars.end,
                lead: false,
            },
            false => Spot {
                pos: self.chars.start,
                lead: true,
            },
        }
    }
}

/// Room for the caret itself after a row's last letter.
const CARET: f32 = 2.0;

/// One unwrapped line, laid out as [`Text::layout`] draws it.
pub(crate) struct CaretLine {
    /// In reading order.
    cells: Vec<Cell>,
    /// The cells left to right, and each cell's place in that.
    seen: Vec<usize>,
    place: Vec<usize>,
    /// The first char's place in the whole text.
    start: usize,
    width: f32,
    /// The interface reads right to left, so the line keeps to the right.
    rtl: bool,
    /// Its paragraph does, so spaces at its end are on the left.
    para_rtl: bool,
}

impl CaretLine {
    fn new(text: &Text, row: &Row, font: Font, size: f32) -> CaretLine {
        let (boxes, width) = text.char_boxes(&row.text, font, size);
        let start = row.chars.start;
        // The mark isn't part of the typed text.
        let (boxes, s) = match row.mark {
            true => (&boxes[1..], &row.text[MARK_LEN..]),
            false => (&boxes[..], row.text.as_str()),
        };
        let mut at = start;
        let (mut cells, mut order) = (Vec::new(), Vec::new());
        for g in s.graphemes(true) {
            let chars = at..at + g.chars().count();
            at = chars.end;
            let all = &boxes[chars.start - start..chars.end - start];
            cells.push(Cell {
                chars,
                left: all.iter().fold(f32::MAX, |x, b| x.min(b.left)),
                right: all.iter().fold(f32::MIN, |x, b| x.max(b.right)),
                rtl: all[0].rtl,
            });
            order.push(all[0].order);
        }
        let mut seen: Vec<usize> = (0..cells.len()).collect();
        seen.sort_by_key(|&i| order[i]);
        let mut place = vec![0; cells.len()];
        for (p, &i) in seen.iter().enumerate() {
            place[i] = p;
        }
        CaretLine {
            cells,
            seen,
            place,
            start,
            width,
            rtl: text.direction() == Direction::Rtl,
            para_rtl: row.rtl,
        }
    }

    /// The cell a caret at `s` touches, and whether on its right side.
    fn touched(&self, s: Spot) -> Option<(usize, bool)> {
        let next = self.cells.partition_point(|c| c.chars.start < s.pos);
        let lead = next == 0 || (s.lead && next < self.cells.len());
        let i = if lead { next } else { next - 1 };
        Some((i, self.cells.get(i)?.rtl == lead))
    }

    fn x(&self, s: Spot) -> f32 {
        match self.touched(s) {
            Some((i, true)) => self.cells[i].right,
            Some((i, false)) => self.cells[i].left,
            None => 0.0,
        }
    }

    /// One grapheme to the right of `s` as seen, or to the left; `s` at the end.
    fn step(&self, s: Spot, right: bool) -> Spot {
        let Some((i, after)) = self.touched(s) else {
            return s;
        };
        // How many cells are left of the caret.
        let before = self.place[i] + usize::from(after);
        let over = match right {
            true => self.seen.get(before),
            false => before.checked_sub(1).map(|p| &self.seen[p]),
        };
        over.map_or(s, |&i| self.cells[i].edge(right))
    }

    /// The spot nearest to `x`.
    fn at(&self, x: f32) -> Spot {
        let i = self.seen.iter().rposition(|&i| self.cells[i].left <= x);
        let Some(&i) = self.seen.get(i.unwrap_or(0)) else {
            return Spot {
                pos: self.start,
                lead: true,
            };
        };
        let c = &self.cells[i];
        c.edge(x > (c.left + c.right) / 2.0)
    }

    /// The end of `chars` that is further right as seen, or further left.
    fn side(&self, chars: &Range<usize>, right: bool) -> Spot {
        let start = Spot {
            pos: chars.start,
            lead: true,
        };
        let end = Spot {
            pos: chars.end,
            lead: false,
        };
        match (self.x(end) >= self.x(start)) == right {
            true => end,
            false => start,
        }
    }

    /// What `chars` covers, as (left, right): one span per part that is seen
    /// in one piece.
    pub(crate) fn spans(&self, chars: &Range<usize>) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        let mut joined = false;
        for c in self.seen.iter().map(|&i| &self.cells[i]) {
            let inside = c.chars.start < chars.end && chars.start < c.chars.end;
            match out.last_mut() {
                Some(last) if inside && joined => last.1 = c.right,
                _ if inside => out.push((c.left, c.right)),
                _ => {}
            }
            joined = inside;
        }
        out
    }

    /// How far to scroll the line in a box `width` wide to show a caret at
    /// `s`. Negative for a line that keeps to the right edge.
    fn shift(&self, s: Spot, width: f32) -> f32 {
        let over = |x: f32| x + CARET - width;
        match self.rtl {
            true => over(self.width).min(self.x(s)),
            false => over(self.x(s)).max(0.0),
        }
    }
}

/// Invisible letters that give a row its paragraph's direction.
const LTR_MARK: &str = "\u{200e}";
const RTL_MARK: &str = "\u{200f}";
const MARK_LEN: usize = LTR_MARK.len();

/// What `s` needs in front to be drawn in a paragraph that reads right to
/// left, or doesn't.
fn mark(text: &Text, s: &str, rtl: bool) -> &'static str {
    match !s.is_empty() && text.reads_rtl(s) != rtl {
        true if rtl => RTL_MARK,
        true => LTR_MARK,
        false => "",
    }
}

struct Row {
    /// Its part of the whole text, without the line break after it.
    chars: Range<usize>,
    /// What is drawn: that part, after a mark if `mark`.
    text: String,
    mark: bool,
    /// Its paragraph goes on in the next row, which starts where this ends.
    wraps: bool,
    /// Its paragraph reads right to left.
    rtl: bool,
}

/// Typed text in rows: one per line of a field with several, else just one.
// ponytail: laid out again on every paint and event; cache it by text and
// width if fields ever hold whole documents.
pub(crate) struct Rows {
    rows: Vec<Row>,
    font: Font,
    size: f32,
    single: bool,
}

impl Rows {
    /// `s` wrapped to `width`, at spaces and inside words longer than a row;
    /// `None` keeps it in one row.
    pub(crate) fn new(text: &Text, s: &str, font: Font, size: f32, width: Option<f32>) -> Rows {
        let mut rows = Vec::new();
        let mut row = |s: &str, chars: Range<usize>, wraps: bool, rtl: bool| {
            // Wrapped, a row may start with a word of the other direction.
            let first = match width {
                Some(_) => mark(text, s, rtl),
                None => "",
            };
            rows.push(Row {
                chars,
                text: format!("{first}{s}"),
                mark: !first.is_empty(),
                wraps,
                rtl,
            });
        };
        match width {
            None => row(s, 0..s.chars().count(), false, text.reads_rtl(s)),
            Some(width) => {
                let mut at = 0;
                for p in s.split('\n') {
                    let rtl = text.reads_rtl(p);
                    let parts = wrap(text, p, rtl, font, size, width - CARET);
                    let last = parts.len() - 1;
                    for (i, part) in parts.into_iter().enumerate() {
                        let n = part.chars().count();
                        row(part, at..at + n, i < last, rtl);
                        at += n;
                    }
                    at += 1;
                }
            }
        }
        Rows {
            rows,
            font,
            size,
            single: width.is_none(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    /// Row `i` as it is drawn.
    pub(crate) fn text(&self, i: usize) -> &str {
        &self.rows[i].text
    }

    pub(crate) fn line(&self, text: &Text, i: usize) -> CaretLine {
        CaretLine::new(text, &self.rows[i], self.font, self.size)
    }

    /// The row a caret at `s` is in.
    pub(crate) fn row_of(&self, s: Spot) -> usize {
        let i = self.rows.partition_point(|r| r.chars.end < s.pos);
        let i = i.min(self.rows.len() - 1);
        i + usize::from(s.lead && self.rows[i].wraps && s.pos == self.rows[i].chars.end)
    }

    /// The end of row `i`.
    pub(crate) fn end(&self, i: usize) -> Spot {
        Spot {
            pos: self.rows[i].chars.end,
            lead: false,
        }
    }

    /// Whether the paragraph of row `i` reads right to left.
    pub(crate) fn reads_rtl(&self, i: usize) -> bool {
        self.rows[i].rtl
    }

    /// Whether `chars` goes on past the line break after row `i`.
    pub(crate) fn takes_break(&self, i: usize, chars: &Range<usize>) -> bool {
        let r = &self.rows[i];
        !r.wraps && chars.contains(&r.chars.end) && i + 1 < self.rows.len()
    }

    /// How far left of a box `width` wide `line` starts, with the caret at
    /// `s`: one row scrolls to show it, wrapped ones fit but for the spaces at
    /// their end, which hang out on the side their paragraph ends.
    pub(crate) fn shift(&self, line: &CaretLine, s: Spot, width: f32) -> f32 {
        let over = line.width + CARET - width;
        match (line.rtl, line.para_rtl) {
            _ if self.single => line.shift(s, width),
            (true, true) => over,
            (true, false) => over.min(0.0),
            (false, true) => over.max(0.0),
            (false, false) => 0.0,
        }
    }

    /// Where in a box `width` wide the caret at `s` is. A space that a row
    /// wraps at may hang out of it, the caret doesn't.
    pub(crate) fn x(&self, text: &Text, s: Spot, width: f32) -> f32 {
        let line = self.line(text, self.row_of(s));
        let x = line.x(s) - self.shift(&line, s, width);
        match self.single {
            true => x,
            false => x.min(width - CARET).max(0.0),
        }
    }

    /// The spot in row `i` nearest to `x` in a box `width` wide, with the
    /// caret at `s` before.
    pub(crate) fn at(&self, text: &Text, i: usize, x: f32, s: Spot, width: f32) -> Spot {
        let line = self.line(text, i);
        self.inside(&line, i, line.at(x + self.shift(&line, s, width)))
    }

    /// `s`, but before the space row `i` wraps at rather than after it, where
    /// the next row starts.
    fn inside(&self, line: &CaretLine, i: usize, s: Spot) -> Spot {
        let r = &self.rows[i];
        let past = r.wraps && !s.lead && s.pos == r.chars.end && r.text.ends_with(' ');
        if past { line.step(s, r.rtl) } else { s }
    }

    /// One grapheme to the right of `s` as seen, or to the left, going on in
    /// the next or previous row at the end of one.
    pub(crate) fn step(&self, text: &Text, s: Spot, right: bool) -> Spot {
        let i = self.row_of(s);
        let (r, line) = (&self.rows[i], self.line(text, i));
        let start = |r: &Row| Spot {
            pos: r.chars.start,
            lead: true,
        };
        let to = line.step(s, right);
        if to != s {
            // The end of a row that wraps is the start of the next.
            let over = r.wraps && to.pos == r.chars.end;
            return Spot {
                lead: to.lead || over,
                ..to
            };
        }
        if right != r.rtl {
            match self.rows.get(i + 1) {
                Some(n) if r.wraps => self.line(text, i + 1).step(start(n), !n.rtl),
                Some(n) => start(n),
                None => s,
            }
        } else if i > 0 {
            let p = &self.rows[i - 1];
            let end = Spot {
                pos: p.chars.end,
                lead: false,
            };
            match p.wraps {
                true => self.line(text, i - 1).step(end, p.rtl),
                false => end,
            }
        } else {
            s
        }
    }

    /// `by` rows down from `s` or, negative, up, nearest to `x`; the start or
    /// the end of the text past its rows.
    pub(crate) fn rows_from(&self, text: &Text, s: Spot, by: isize, x: f32, width: f32) -> Spot {
        let to = self.row_of(s) as isize + by;
        if to < 0 {
            return Spot::default();
        }
        match (to as usize) < self.len() {
            true => self.at(text, to as usize, x, s, width),
            false => Spot {
                pos: self.rows[self.len() - 1].chars.end,
                lead: false,
            },
        }
    }

    /// The start of the row `s` is in, or its end.
    pub(crate) fn row_edge(&self, text: &Text, s: Spot, end: bool) -> Spot {
        let i = self.row_of(s);
        let chars = &self.rows[i].chars;
        match end {
            true => {
                let end = Spot {
                    pos: chars.end,
                    lead: false,
                };
                self.inside(&self.line(text, i), i, end)
            }
            false => Spot {
                pos: chars.start,
                lead: true,
            },
        }
    }

    /// Where a caret goes when an arrow key drops the selection `chars`.
    pub(crate) fn side(&self, text: &Text, chars: &Range<usize>, right: bool) -> Spot {
        let start = Spot {
            pos: chars.start,
            lead: true,
        };
        let end = Spot {
            pos: chars.end,
            lead: false,
        };
        let i = self.row_of(start);
        match (i == self.row_of(end), right != self.rows[i].rtl) {
            (true, _) => self.line(text, i).side(chars, right),
            (false, true) => end,
            (false, false) => start,
        }
    }
}

/// `s`, a paragraph that reads right to left if `rtl`, cut into rows at most `width` wide. A row keeps
/// the spaces it wraps at, which may hang out of it.
fn wrap<'a>(text: &Text, s: &'a str, rtl: bool, font: Font, size: f32, width: f32) -> Vec<&'a str> {
    let measure = |s: &str| -> Vec<f32> {
        let first = mark(text, s, rtl);
        let (boxes, _) = text.char_boxes(&format!("{first}{s}"), font, size);
        let boxes = boxes.iter().skip(first.chars().count());
        boxes.map(|c| c.right - c.left).collect()
    };
    let mut widths = measure(s);
    let mut char = 0;
    let letters: Vec<(usize, usize, &str)> = (s.grapheme_indices(true))
        .map(|(b, g)| {
            let at = char;
            char += g.chars().count();
            (b, at, g)
        })
        .collect();
    let mut out = Vec::new();
    // Bytes where the row starts and where it could wrap, and the widths since.
    let (mut start, mut space) = (0, 0);
    let (mut x, mut since) = (0.0f32, 0.0f32);
    let mut i = 0;
    while let Some(&(b, at, g)) = letters.get(i) {
        let w: f32 = widths[at..at + g.chars().count()].iter().sum();
        if g == " " {
            x += w;
            (space, since) = (b + 1, 0.0);
            i += 1;
            continue;
        }
        if x + w > width && space > start {
            out.push(&s[start..space]);
            (start, x) = (space, since);
        }
        // A word longer than a row.
        if x + w > width && b > start {
            let mut end = i;
            // Letters beside a cut lose their kerning, or join differently.
            let wide = |end: usize| {
                let row = &s[start..letters[end].0];
                measure(row).iter().sum::<f32>() > width
            };
            while letters[end - 1].0 > start && wide(end) {
                end -= 1;
            }
            let (from, first, _) = letters[end];
            let word = s[from..].split(' ').next().unwrap_or("");
            let again = measure(word);
            widths[first..first + again.len()].copy_from_slice(&again);
            out.push(&s[start..letters[end].0]);
            (start, x, since) = (letters[end].0, 0.0, 0.0);
            i = end;
            continue;
        }
        x += w;
        since += w;
        i += 1;
    }
    out.push(&s[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::mixed_text;
    use proptest::prelude::*;

    fn line_in(t: &Text, s: &str) -> CaretLine {
        Rows::new(t, s, Font::DEFAULT, 20.0, None).line(t, 0)
    }

    fn line(s: &str) -> CaretLine {
        line_in(&Text::default(), s)
    }

    /// Positions passed from the left end to the right one.
    fn walk(l: &CaretLine) -> Vec<usize> {
        let mut s = l.at(-1.0);
        let mut out = vec![s.pos];
        loop {
            let next = l.step(s, true);
            if next == s {
                return out;
            }
            assert!(l.x(next) > l.x(s), "each step goes right");
            assert_eq!(l.x(l.step(next, false)), l.x(s), "and back");
            s = next;
            out.push(s.pos);
        }
    }

    #[test]
    fn arrows_follow_the_line_as_seen() {
        assert_eq!(walk(&line("ab c")), [0, 1, 2, 3, 4]);
        assert_eq!(walk(&line("אב ג")), [4, 3, 2, 1, 0]);
        // Seen as "ab " and then the Hebrew letters from the last to the first.
        assert_eq!(walk(&line("ab אבג")), [0, 1, 2, 3, 5, 4, 3]);
        // A number in Hebrew reads left to right.
        assert_eq!(walk(&line("א 12")), [2, 3, 4, 1, 0]);
        // Lam and alef join into one glyph, still two letters.
        assert_eq!(walk(&line("سلام")), [4, 3, 2, 1, 0]);
    }

    #[test]
    fn a_click_lands_on_the_side_it_is_nearer_to() {
        let l = line("ab אבג");
        for (i, c) in l.cells.iter().enumerate() {
            for (x, right) in [(c.left + 0.5, false), (c.right - 0.5, true)] {
                let s = l.at(x);
                let edge = if right { c.right } else { c.left };
                assert_eq!(l.x(s), edge, "cell {i}");
            }
        }
        // Between both parts the caret belongs to the one clicked.
        assert_eq!(l.at(l.cells[2].right - 0.5).pos, 3);
        assert_eq!(l.at(l.cells[5].left + 0.5).pos, 6);
    }

    #[test]
    fn a_selection_across_directions_is_seen_in_parts() {
        let l = line("ab אבג");
        assert_eq!(l.spans(&(0..6)).len(), 1);
        let parts = l.spans(&(1..4));
        assert_eq!(parts.len(), 2, "\"b \" and the first Hebrew letter");
        assert_eq!(parts[0], (l.cells[1].left, l.cells[2].right));
        assert_eq!(parts[1], (l.cells[3].left, l.cells[3].right));
        assert!(l.spans(&(2..2)).is_empty());
    }

    #[test]
    fn boxes_match_what_is_drawn() {
        let t = Text::default();
        for rtl in [false, true] {
            t.set_rtl(rtl);
            for s in ["Ta ké", "אב one גד", "+43 12", "سلام 5!", "••", "אב "] {
                let l = line_in(&t, s);
                let drawn = t.layout(s, Font::DEFAULT, 20.0, None);
                let right = l.cells.iter().map(|c| c.right).fold(0.0, f32::max);
                assert_eq!(right.ceil(), drawn.width, "{s:?} {rtl}");
                let words = t.wrap(s, Font::DEFAULT, 20.0, None).words;
                for w in words {
                    let chars = s[..w.range.start].chars().count();
                    let chars = chars..chars + s[w.range].chars().count();
                    let spans = l.spans(&chars);
                    let (a, b) = (spans[0].0, spans[spans.len() - 1].1);
                    assert!((a - w.rect.x).abs() < 0.01, "{s:?} {rtl}");
                    assert!((b - w.rect.x - w.rect.w).abs() < 0.01, "{s:?} {rtl}");
                }
            }
        }
    }

    #[test]
    fn a_long_line_scrolls_to_its_caret() {
        let t = Text::default();
        t.set_rtl(true);
        let long = "אב ".repeat(20);
        let l = line_in(&t, &long);
        let spot = |pos| Spot { pos, lead: false };
        for pos in 0..=long.chars().count() {
            let x = l.x(spot(pos)) - l.shift(spot(pos), 100.0);
            assert!((0.0..=98.0).contains(&x), "{pos} at {x}");
        }
        let short = line_in(&t, "אב");
        assert_eq!(short.x(spot(0)) - short.shift(spot(0), 100.0), 98.0);
    }

    fn rows(t: &Text, s: &str, width: f32) -> Rows {
        Rows::new(t, s, Font::DEFAULT, 20.0, Some(width))
    }

    fn texts(r: &Rows) -> Vec<&str> {
        (0..r.len()).map(|i| r.text(i)).collect()
    }

    #[test]
    fn rows_wrap_at_spaces_and_inside_long_words() {
        let t = Text::default();
        assert_eq!(texts(&rows(&t, "", 100.0)), [""]);
        assert_eq!(texts(&rows(&t, "a\n\nb\n", 100.0)), ["a", "", "b", ""]);
        let w = |s: &str| t.char_boxes(s, Font::DEFAULT, 20.0).1;
        let two = w("one two") + CARET + 0.5;
        assert_eq!(
            texts(&rows(&t, "one two one", two)),
            ["one two ", "one"],
            "the space hangs"
        );
        for s in ["mmmmmmmmmmmm", "a mmmmmmmmmmm b", "אבגדהוזחטיכלמנ"] {
            let r = rows(&t, s, 60.0);
            assert!(r.len() > 2);
            assert_eq!(texts(&r).concat(), s);
            for i in 0..r.len() {
                assert!(w(r.text(i).trim_end()) <= 60.5, "{:?}", r.text(i));
            }
        }
        // Narrower than any letter, still one letter a row.
        assert_eq!(texts(&rows(&t, "abc", 1.0)), ["a", "b", "c"]);
    }

    #[test]
    fn rows_keep_their_paragraphs_direction() {
        let t = Text::default();
        let width = t.char_boxes("אבגד", Font::DEFAULT, 20.0).1 + CARET + 1.0;
        let r = rows(&t, "אבגד one", width);
        assert_eq!(r.len(), 2);
        assert!(r.rows[1].mark, "starts with an English word");
        assert_eq!(r.rows[1].chars, 5..8, "the mark isn't counted");
        assert_eq!(r.line(&t, 1).cells.len(), 3);
        let plain = t.char_boxes("one", Font::DEFAULT, 20.0).1;
        assert!((r.line(&t, 1).width - plain).abs() < 0.01, "nor seen");
    }

    #[test]
    fn arrows_cross_rows_without_stopping_twice() {
        let t = Text::default();
        for s in ["one two one", "ab\n\ncd", "mmmmmm", "אב גד הו", "אב\nab"] {
            let r = rows(&t, s, 45.0);
            assert!(r.len() > 1, "{s:?}");
            let n = s.chars().count();
            let forward = !r.rows[0].rtl;
            let mut at = Spot::default();
            // Rows of the other direction are crossed the other way.
            if r.rows.iter().any(|x| x.rtl == forward) {
                continue;
            }
            for pos in 1..=n {
                at = r.step(&t, at, forward);
                assert_eq!(at.pos, pos, "{s:?}");
            }
            assert_eq!(r.step(&t, at, forward), at);
            for pos in (0..n).rev() {
                at = r.step(&t, at, !forward);
                assert_eq!(at.pos, pos, "{s:?} back");
            }
        }
    }

    /// Every spot a caret can be at, but for those after spaces that hang out
    /// of the box and the one after the space a row wraps at: clicks and
    /// arrows go before that one.
    fn spots(t: &Text, r: &Rows, s: &str, width: f32) -> Vec<Spot> {
        let mut at = vec![0];
        for g in s.graphemes(true) {
            at.push(at[at.len() - 1] + g.chars().count());
        }
        let both = |pos| [false, true].map(|lead| Spot { pos, lead });
        let hangs = |s: &Spot| {
            let i = r.row_of(*s);
            let (row, line) = (&r.rows[i], r.line(t, i));
            let x = line.x(*s) - r.shift(&line, *s, width);
            row.wraps && s.pos == row.chars.end && row.text.ends_with(' ')
                || !(-0.01..=width - CARET + 0.01).contains(&x)
        };
        let all = at.into_iter().flat_map(both);
        all.filter(|s| !hangs(s)).collect()
    }

    proptest! {
        #[test]
        fn rows_hold_all_text_and_keep_to_the_width(
            s in mixed_text(), width in 20.0..200.0f32, rtl in any::<bool>(),
        ) {
            let t = Text::default();
            t.set_rtl(rtl);
            let r = rows(&t, &s, width);
            let chars: Vec<char> = s.chars().collect();
            let mut at = 0;
            for (i, row) in r.rows.iter().enumerate() {
                prop_assert_eq!(row.chars.start, at);
                let text: String = chars[row.chars.clone()].iter().collect();
                prop_assert_eq!(&row.text[if row.mark { MARK_LEN } else { 0 }..], &text);
                let line = r.line(&t, i);
                let shift = r.shift(&line, Spot::default(), width);
                let letters = text.trim_end_matches(' ').chars().count() + at;
                let one = text.trim().graphemes(true).count() <= 1;
                for c in line.cells.iter().filter(|c| c.chars.end <= letters) {
                    let (left, right) = (c.left - shift, c.right - shift);
                    // Widths are rounded up to whole pixels.
                    let inside = left >= -1.0 && right <= width + 1.0;
                    prop_assert!(inside || one, "{text:?} has a letter at {left}..{right}");
                }
                at = row.chars.end + usize::from(!row.wraps && i + 1 < r.len());
            }
            prop_assert_eq!(at, chars.len());
        }

        #[test]
        fn a_click_on_the_caret_leaves_it_there(
            s in mixed_text(), width in 20.0..200.0f32, rtl in any::<bool>(),
        ) {
            let t = Text::default();
            t.set_rtl(rtl);
            let r = rows(&t, &s, width);
            for spot in spots(&t, &r, &s, width) {
                let (row, x) = (r.row_of(spot), r.x(&t, spot, width));
                prop_assert!((0.0..=width).contains(&x), "{spot:?} at {x}");
                let again = r.at(&t, row, x, spot, width);
                prop_assert_eq!(r.row_of(again), row, "{:?} to {:?}", spot, again);
                let back = r.x(&t, again, width);
                prop_assert!((back - x).abs() < 0.6, "{spot:?} at {x}, {again:?} at {back}");
            }
        }

        #[test]
        fn up_and_down_move_by_one_row(
            s in mixed_text(), width in 20.0..200.0f32, rtl in any::<bool>(),
        ) {
            let t = Text::default();
            t.set_rtl(rtl);
            let r = rows(&t, &s, width);
            for spot in spots(&t, &r, &s, width) {
                let (row, x) = (r.row_of(spot), r.x(&t, spot, width));
                let down = r.rows_from(&t, spot, 1, x, width);
                if row + 1 == r.len() {
                    prop_assert_eq!(down.pos, s.chars().count());
                    continue;
                }
                prop_assert_eq!(r.row_of(down), row + 1);
                let up = r.rows_from(&t, down, -1, x, width);
                prop_assert_eq!(r.row_of(up), row);
                let back = r.x(&t, up, width);
                prop_assert!((back - x).abs() < 0.6, "{spot:?} at {x}, back at {back}");
            }
        }

        #[test]
        fn an_arrow_held_down_reaches_the_last_row(
            s in mixed_text(), width in 20.0..200.0f32, rtl in any::<bool>(),
        ) {
            let t = Text::default();
            t.set_rtl(rtl);
            let r = rows(&t, &s, width);
            // Paragraphs of both directions turn an arrow around between them.
            if r.rows.iter().any(|x| x.rtl != r.rows[0].rtl) {
                return Ok(());
            }
            let forward = !r.rows[0].rtl;
            for (right, last) in [(forward, r.len() - 1), (!forward, 0)] {
                let mut at = match right == forward {
                    true => r.row_edge(&t, Spot::default(), false),
                    false => r.end(r.len() - 1),
                };
                let mut seen = vec![at];
                loop {
                    let next = r.step(&t, at, right);
                    if next == at {
                        break;
                    }
                    prop_assert!(!seen.contains(&next), "{next:?} again after {seen:?}");
                    seen.push(next);
                    at = next;
                }
                prop_assert_eq!(r.row_of(at), last, "stuck after {:?}", seen);
            }
        }
    }

    #[test]
    fn up_and_down_keep_the_column() {
        let t = Text::default();
        let r = rows(&t, "mmmm\nm\nmmmm", 200.0);
        let from = Spot {
            pos: 3,
            lead: false,
        };
        let x = r.x(&t, from, 200.0);
        let short = r.rows_from(&t, from, 1, x, 200.0);
        assert_eq!(short.pos, 6, "the end of the short row");
        assert_eq!(r.rows_from(&t, short, 1, x, 200.0).pos, 10);
        assert_eq!(r.rows_from(&t, from, -1, x, 200.0).pos, 0);
        assert_eq!(r.rows_from(&t, short, 5, x, 200.0).pos, 11);
        // End stays in a row that wraps, before the space it wraps at.
        let width = t.char_boxes("one two", Font::DEFAULT, 20.0).1 + CARET + 0.5;
        let r = rows(&t, "one two one", width);
        let end = r.row_edge(&t, Spot::default(), true);
        assert_eq!((end.pos, r.row_of(end)), (7, 0));
        assert_eq!(
            r.row_edge(
                &t,
                Spot {
                    pos: 9,
                    lead: false
                },
                false
            )
            .pos,
            8
        );
    }
}
