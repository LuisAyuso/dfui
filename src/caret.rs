//! Where a caret goes on a line of typed text, whose parts may read either way.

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

/// One unwrapped line, laid out as [`Text::layout`] draws it.
pub(crate) struct CaretLine {
    /// In reading order.
    cells: Vec<Cell>,
    /// The cells left to right, and each cell's place in that.
    seen: Vec<usize>,
    place: Vec<usize>,
    width: f32,
    rtl: bool,
}

impl CaretLine {
    pub(crate) fn new(text: &Text, s: &str, font: Font, size: f32) -> CaretLine {
        let (boxes, width) = text.char_boxes(s, font, size);
        let mut at = 0;
        let (mut cells, mut order) = (Vec::new(), Vec::new());
        for g in s.graphemes(true) {
            let chars = at..at + g.chars().count();
            at = chars.end;
            let all = &boxes[chars.clone()];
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
            width,
            rtl: text.direction() == Direction::Rtl,
        }
    }

    /// The cell a caret at `s` touches, and whether on its right side.
    fn touched(&self, s: Spot) -> Option<(usize, bool)> {
        let next = self.cells.partition_point(|c| c.chars.start < s.pos);
        let lead = next == 0 || (s.lead && next < self.cells.len());
        let i = if lead { next } else { next - 1 };
        Some((i, self.cells.get(i)?.rtl == lead))
    }

    pub(crate) fn x(&self, s: Spot) -> f32 {
        match self.touched(s) {
            Some((i, true)) => self.cells[i].right,
            Some((i, false)) => self.cells[i].left,
            None => 0.0,
        }
    }

    /// One grapheme to the right of `s` as seen, or to the left; `s` at the end.
    pub(crate) fn step(&self, s: Spot, right: bool) -> Spot {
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
    pub(crate) fn at(&self, x: f32) -> Spot {
        let i = self.seen.iter().rposition(|&i| self.cells[i].left <= x);
        let Some(&i) = self.seen.get(i.unwrap_or(0)) else {
            return Spot::default();
        };
        let c = &self.cells[i];
        c.edge(x > (c.left + c.right) / 2.0)
    }

    /// The end of `chars` that is further right as seen, or further left.
    pub(crate) fn side(&self, chars: &Range<usize>, right: bool) -> Spot {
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
    pub(crate) fn shift(&self, s: Spot, width: f32) -> f32 {
        // Room for the caret itself.
        let over = |x: f32| x + 2.0 - width;
        match self.rtl {
            true => over(self.width).min(self.x(s)),
            false => over(self.x(s)).max(0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: &str) -> CaretLine {
        CaretLine::new(&Text::default(), s, Font::DEFAULT, 20.0)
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
                let l = CaretLine::new(&t, s, Font::DEFAULT, 20.0);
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
        let l = CaretLine::new(&t, &long, Font::DEFAULT, 20.0);
        let spot = |pos| Spot { pos, lead: false };
        for pos in 0..=long.chars().count() {
            let x = l.x(spot(pos)) - l.shift(spot(pos), 100.0);
            assert!((0.0..=98.0).contains(&x), "{pos} at {x}");
        }
        let short = CaretLine::new(&t, "אב", Font::DEFAULT, 20.0);
        assert_eq!(short.x(spot(0)) - short.shift(spot(0), 100.0), 98.0);
    }
}
