# Design rules

A study: which design rules can be stated as a number and checked against
dfui, what three design systems and WCAG say about each, and where dfui's
defaults fall short. dfui's look descends from Material through Flutter; this
puts Material next to Fluent (Windows) and Apple's Human Interface Guidelines
to separate what is common ground from what is one house style.

Every dfui value below is measured or read from the source, not estimated,
and describes dfui when the study was written (`7aee112`); what has been
fixed since is ticked in `TODO.md`.
Sizes come from laying out each control at its defaults:

```sh
cargo test -p dfui audit -- --nocapture
```

(`src/runtime/audit.rs`). A control's hit area is its layout box: dfui adds
no hit slop, so the box is the touch target.

## Sources

| Source | Read from | Notes |
| --- | --- | --- |
| Material 2 | [Material Components Web](https://github.com/material-components/material-components-web) source: `mdc-touch-target`, `mdc-button`, `mdc-typography`, `mdc-ripple`, `mdc-theme`, `mdc-animation` | m2.material.io renders only with JavaScript, so its spec pages couldn't be read. Values are the reference implementation's, not the spec text |
| Fluent (Windows) | [Targeting](https://learn.microsoft.com/en-us/windows/apps/design/input/guidelines-for-targeting), [alignment, margin, padding](https://learn.microsoft.com/en-us/windows/apps/design/layout/alignment-margin-padding), [spacing](https://learn.microsoft.com/en-us/windows/apps/design/style/spacing), [typography](https://learn.microsoft.com/en-us/windows/apps/design/style/typography), [timing and easing](https://learn.microsoft.com/en-us/windows/apps/design/motion/timing-and-easing), [geometry](https://learn.microsoft.com/en-us/windows/apps/design/style/rounded-corner), [accessible text](https://learn.microsoft.com/en-us/windows/apps/design/accessibility/accessible-text-requirements), [buttons](https://learn.microsoft.com/en-us/windows/apps/design/controls/buttons) | |
| Apple HIG | [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility), [typography](https://developer.apple.com/design/human-interface-guidelines/typography), [buttons](https://developer.apple.com/design/human-interface-guidelines/buttons), [dark mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode) | Read through the pages' JSON, as the HTML needs JavaScript |
| WCAG 2.2 | [Contrast (1.4.3)](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html), [non-text contrast (1.4.11)](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html), [resize text (1.4.4)](https://www.w3.org/WAI/WCAG22/Understanding/resize-text.html), [target size (2.5.8)](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html), [focus appearance (2.4.13)](https://www.w3.org/WAI/WCAG22/Understanding/focus-appearance.html), [animation from interactions (2.3.3)](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html) | What the three design systems defer to for contrast; thresholds from the standard |

Pages read 2026-12-14.

## 1. Touch targets

| Source | Recommended | Minimum |
| --- | --- | --- |
| Material | 48 × 48 (`mdc-touch-target`) | — |
| Fluent | 40 × 40 (7.5 mm) | — |
| HIG iOS / Android-like | 44 × 44 pt | 28 × 28 pt |
| HIG macOS | 28 × 28 pt | 20 × 20 pt |
| WCAG 2.5.8 (AA) | — | 24 × 24, or 24 px spacing |

Material pads small controls out to 48 with an invisible margin, so a 36 px
button still has a 48 px target. dfui has no such margin.

| Control | Target (w × h) | Smallest side | Meets |
| --- | --- | --- | --- |
| `icon_button` | 44 × 44 | 44 | HIG iOS, Fluent |
| `tabs` | 127 × 42 | 42 | Fluent |
| `button`, `text_input`, `dropdown` | 72 × 39, 184 × 39, 82 × 39 | 39 | HIG iOS minimum, macOS |
| `segmented` | 76 × 37 | 37 | HIG iOS minimum, macOS |
| `radio` | 63 × 32 | 32 | HIG iOS minimum, macOS |
| `slider` | 160 × 32 | 32 | HIG iOS minimum, macOS |
| `toggle` | 48 × 28 | 28 | HIG iOS minimum (exactly), macOS |
| `choice_chip` | 43 × 24 | 24 | WCAG minimum only |
| `checkbox` | 20 × 20 | 20 | HIG macOS minimum only; below WCAG's 24 |

Findings:

- **No control reaches Material's 48**, though Material is dfui's model and
  Android its main touch platform. Only `icon_button` reaches HIG's 44.
- **`checkbox` (20) fails WCAG 2.5.8** unless the app spaces it out; it is a
  20 px box with no padding. `choice_chip` sits on the minimum.
- **One size for every platform.** The sources split by input: 48/44/40 for
  touch, 28 for macOS pointers. dfui ships the same box on Android and
  desktop, too small for one and arguably large for the other. Material and
  Fluent solve this with a density setting, Material with a separate touch
  target margin.
- Tabs with short labels are narrow: three one-letter tabs measure 63 wide,
  21 px each.

## 2. Contrast

Text: WCAG 1.4.3 asks 4.5:1 (3:1 at 24 px, or 18.67 px bold), which Fluent
and HIG repeat; HIG's dark-mode page asks 7:1 for small custom-colored text.
Non-text: WCAG 1.4.11 asks 3:1 for the parts needed to see a control and its
state. Decorative lines are exempt.

| Pair (default theme) | Ratio | Rule | Verdict |
| --- | --- | --- | --- |
| `ink` / `background` | 16.13 | text 4.5 | pass |
| `muted` / `background` | 4.94 | text 4.5 | pass, below HIG's 7 for small text |
| `on_accent` / `accent` | 4.63 | text 4.5 | pass, little margin |
| `on_inverse` / `inverse` | 12.82 | text 4.5 | pass |
| `accent` / `background` (focus ring, filled controls) | 4.63 | non-text 3 | pass |
| `accent` / `track` (slider fill against its track) | 3.25 | non-text 3 | pass |
| **`outline` / `background`** (unchecked checkbox, radio, toggle; input border) | **2.64** | non-text 3 | **fail** |
| `track` / `background` (empty slider track, progress track, slider thumb border) | 1.43 | non-text 3 | **fail** for the slider thumb, a white disc whose only edge is a 1 px `track` border and a soft shadow |
| `selected` / `background` (chosen menu row) | 1.16 | — | color alone would fail; the row is also bold |
| `divider` / `background` | 1.31 | — | decorative, exempt |

Findings:

- **`outline` fails non-text contrast.** It is the only thing that draws an
  unchecked checkbox, an unselected radio, an off toggle and a text field's
  border, so those controls are hard to see. Darkening it to about `0x8a8f9f`
  (3.23:1) would pass. A test like the existing text-contrast one should cover the
  non-text pairs.
- `on_accent` on `accent` passes by 0.13: an app that lightens the accent
  slightly drops below AA with no warning. `Theme` could check its own pairs
  in debug builds.
- The focus ring is drawn in the app theme's `accent`, not the local one, and
  is checked against nothing: on an accent-colored panel it disappears.

## 3. Type

| Source | Sizes (px or pt) |
| --- | --- |
| Material (`mdc-typography`) | 12, 14, 16, 20, 24, 34, 48, 60, 96 |
| Fluent | 12, 14, 18, 20, 28, 40, 68; minimum 12 regular, 14 semibold |
| HIG iOS (default size) | 11, 12, 13, 15, 16, 17, 20, 22, 28, 34; default 17, minimum 11 |

Each source defines a ramp: named styles with a size, line height and
weight, and components take a style, not a size.

dfui has no ramp. Components set literal sizes: 11 (`chip` mark),
13 (`chip`, `tooltip`), 14 (`table`, `snackbar`, dialog body), 15
(`segmented`), 16 (default `text`, `text_input`, `tree`), 20 (dialog title),
22 (`page` title). Seven sizes, none with a line height, and the set matches
no source: 11, 13, 15 and 22 are HIG sizes, 14 and 16 Material's.

Findings:

- **Sizes can't be themed or scaled as a set**, because there is no ramp to
  change. `docs/theming.md` lists fonts as omitted.
- **11 px** (`chip` mark) is below Fluent's and Material's minimum of 12.
- **13, 14, 15 and 16 are 1 px apart**, too close to read as distinct levels;
  Fluent and Material step at least 2 px. HIG does have 1 pt steps, but pairs
  them with weight.
- Line height comes from font metrics (16 px text gives an 18.625 px line), not
  a ramp: that is what puts control heights off the grid (next section).

## 4. Spacing, grid and control height

Fluent: "all dimensions, margins, and padding should be in increments of
4 epx", with 8 between buttons, 12 between a control and its label, and
gutters of 12 below 640 px wide and 24 above. Material's 4/8 dp grid comes
from its spec pages, which couldn't be read; its components (36 px buttons,
16 px padding) sit on it.

dfui values off the 4 px grid: `button` vertical padding 10, `text_input` 10,
`icon_button` padding 10, `radio` padding 6 and gap 10, `segmented` padding 3
and tab padding 5, `chip` overhang 6, slider thumb 22, focus ring gap 3 and
width 2.5.

Measured control heights:

| Control | Height |
| --- | --- |
| `button`, `text_input`, `dropdown` | 39 |
| `number_input` | 38 or 39 |
| `segmented` | 37 or 38 |
| `tabs` | 41 or 42 |

Findings:

- **Controls that share a row have different heights.** A form row of a
  `text_input`, a `dropdown`, a `segmented` and a `button` misaligns by up to
  5 px. This is the layout unease made measurable: the rule "controls of one
  size class share a height" fails, and so does "heights are multiples of 4".
- **Heights depend on position.** Text lines are 18.625 px, so a control is
  38.625 px, and rounding to the pixel grid gives 38 or 39 depending on its
  y. The same control in two places can differ by a pixel.
- A fixed control height (Fluent uses 32, Material 36 for buttons) with the
  text centered in it fixes both.

## 5. Shape

| Source | Radii |
| --- | --- |
| Fluent | 4 in-page (buttons, list rows, bars, tooltips), 8 top-level (windows, flyouts, dialogs), 0 at straight edges |
| Material | per-component "small/medium/large" shape tokens (the px values weren't in the files read) |

dfui uses 6 (`tooltip`, menu rows), 8 (`button`, menu, `snackbar`, chip mark),
12 (`chip`), 16 (`dialog`) and 24 in examples; none is a theme value.

Finding:

- **Nested corners aren't concentric.** The dropdown menu has radius 8 and
  padding 4, so a row inside it needs radius 8 − 4 = 4 to follow the curve;
  the rows use 6. The rule "inner radius = outer radius − inset" is checkable
  for any container with rounded children.

## 6. Motion

| Source | Durations | Enter easing |
| --- | --- | --- |
| Fluent | 83, 167, 250 ms (three tokens) | cubic-bezier(0, 0, 0, 1) |
| Material (`mdc-ripple`, `mdc-animation`) | ripple 75 / 150 / 225 ms | decelerate cubic-bezier(0, 0, 0.2, 1) |
| WCAG 2.3.3 (AAA), HIG | Motion from interaction can be turned off (Reduce Motion) | |

dfui's durations: 90 (icon press), 120 (button fade, checkbox, slider),
140 (radio), 150 (scroll glide), 160 (toggle, label morph), 180 (focus ring),
200 and 220 (segmented), 250 (overlays, progress), 420 (icon release),
450 (list). Easing is mostly `out_cubic`, a deceleration like the others'.

Findings:

- **Eleven durations where Fluent uses three.** With no tokens, the speeds
  can't be tuned together or turned off.
- **List motion (450 ms) is longer than every token** in both systems; the
  TODO already notes rows sliding in on every load.
- **No reduced motion.** Android's "remove animations" and the platforms'
  Reduce Motion settings are ignored. With a duration token this is one
  switch.

## 7. States

| State | Material (`mdc-ripple`, `mdc-theme`) | dfui |
| --- | --- | --- |
| Hover | 4 % dark ink, 8 % light ink | 10 % of the content color |
| Pressed | 12 % dark (16 % legacy), 24 % light | 20 % |
| Focus | 12 % / 24 % overlay | a ring, no overlay (like Fluent and HIG) |
| Disabled | 38 % | 40 % alpha on the fill |

dfui's hover is heavier than Material's on purpose: at 4 % a hover on a dark
sidebar was invisible (see the gui-bench findings in `TODO.md`). Pressed and
disabled match Material. The focus ring (2.5 px, 3 px gap, `accent` at
4.63:1) meets WCAG 2.4.13's 2 px and 3:1.

## 8. Adapting to the platform

| Rule | Sources | dfui |
| --- | --- | --- |
| Text scales to 200 % | WCAG 1.4.4, HIG (200 %), Fluent (text scale up to 225 %) | `App::zoom` scales the whole UI; the system font scale isn't read |
| Dark theme | Material, Fluent, HIG | no preset, no system setting (already in `TODO.md`) |
| Density by input | Material density, HIG macOS vs iOS sizes | one size everywhere (section 1) |
| Minimum button width | Fluent 120 px | none: an "OK" button is 56 wide |

## What rules can find, and what they can't

The layout and component doubts reduce to rules that are checkable:

| Rule | Checkable from | Fails today |
| --- | --- | --- |
| Interactive boxes ≥ 24 (WCAG) / ≥ 44–48 (touch) | layout | `checkbox`; all but `icon_button` for touch |
| Controls of one size class share a height | layout | 37–42 px across form controls |
| Sizes and paddings on a 4 px grid | layout, source | heights and several paddings |
| Inner radius = outer radius − inset | widget tree | dropdown menu rows |
| Non-text contrast ≥ 3:1 | theme | `outline`, `track` |
| Type from one ramp with a minimum | source | 7 literal sizes, 11 px |
| Durations from a few tokens; reducible | source | 11 durations, no reduce motion |

What rules don't capture: whether the hierarchy reads, whether a screen is
balanced, whether a component is the right one for the job. Those need
review of real screens; the rules only clear the measurable floor.

## Next steps

Each finding is in `TODO.md`. The cheapest wins: darken `outline`, give
`checkbox` a 24 px+ box, and fix control heights. The larger ones are
tokens: a type ramp, motion durations with a reduce-motion switch, and a
density setting that sets target sizes per platform. The audit can become an
asserting test once the rules it should enforce are decided.
