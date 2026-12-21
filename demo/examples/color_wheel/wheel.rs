//! Colors as points on a wheel: the angle runs around the saturated colors,
//! equal angles for equal changes of color, and the tone runs from white (0)
//! through that ring to black (1).

use std::sync::LazyLock;

use dfui::{Color, Theme};

/// Tone of the fully saturated ring.
pub const RING: f32 = 0.5;
const HUES: usize = 3600;

type Lab = [f32; 3];

/// The saturated colors from red at equal Oklab distances, so the wheel
/// doesn't rush through hues whose lightness changes fast, as azure to blue.
static CUSPS: LazyLock<[Lab; HUES]> = LazyLock::new(|| {
    const SAMPLES: usize = 36000;
    let ring: Vec<Lab> = (0..=SAMPLES)
        .map(|i| to_lab(pure(6.0 * i as f32 / SAMPLES as f32)))
        .collect();
    let mut lengths = vec![0.0];
    for w in ring.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + distance(w[0], w[1]));
    }
    std::array::from_fn(|i| {
        let want = lengths[SAMPLES] * i as f32 / HUES as f32;
        ring[lengths.partition_point(|&l| l < want)]
    })
});

fn distance(a: Lab, b: Lab) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// The edge of the sRGB cube from red (0) through green (2) and blue (4).
fn pure(h: f32) -> Color {
    let c = |n: f32| (((h + n) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    Color {
        r: c(0.0),
        g: c(4.0),
        b: c(2.0),
        a: 1.0,
    }
}

fn to_lab(c: Color) -> Lab {
    let lin = |v: f32| match v <= 0.04045 {
        true => v / 12.92,
        false => ((v + 0.055) / 1.055).powf(2.4),
    };
    let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// The nearest color per channel where `lab` falls outside sRGB.
fn from_lab([l, a, b]: Lab) -> Color {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let gamma = |v: f32| {
        match v <= 0.003_130_8 {
            true => v * 12.92,
            false => 1.055 * v.powf(1.0 / 2.4) - 0.055,
        }
        .clamp(0.0, 1.0)
    };
    Color {
        r: gamma(4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z),
        g: gamma(-1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z),
        b: gamma(-0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z),
        a: 1.0,
    }
}

fn mix(a: Lab, b: Lab, t: f32) -> Lab {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The color at `hue`, the wheel's angle in degrees, and `tone`; `saturation` below 1 goes under the
/// wheel's surface, towards the grays.
pub fn color(hue: f32, tone: f32, saturation: f32) -> Color {
    let at = hue.rem_euclid(360.0) / 360.0 * HUES as f32;
    let i = at as usize;
    let cusp = mix(CUSPS[i % HUES], CUSPS[(i + 1) % HUES], at - i as f32);
    let [l, a, b] = match tone < RING {
        true => mix([1.0, 0.0, 0.0], cusp, tone / RING),
        false => mix(cusp, [0.0; 3], (tone - RING) / (1.0 - RING)),
    };
    from_lab([l, a * saturation, b * saturation])
}

/// A path from white to black that crosses the ring at `hue` and turns
/// `twist` degrees on the way; without twist it is a straight radius.
#[derive(Clone, Copy)]
pub struct Curve {
    pub hue: f32,
    pub twist: f32,
    pub saturation: f32,
    pub black_center: bool,
}

/// A color on a curve and its tone there.
#[derive(Clone, Copy)]
pub struct Stop {
    pub tone: f32,
    pub color: Color,
}

impl Curve {
    pub fn hue_at(&self, tone: f32) -> f32 {
        self.hue + self.twist * (tone - RING)
    }

    /// Where `tone` lies on a wheel of radius 1, y up.
    pub fn point(&self, tone: f32) -> [f32; 2] {
        let d = if self.black_center { 1.0 - tone } else { tone };
        let (sin, cos) = self.hue_at(tone).to_radians().sin_cos();
        [d * cos, d * sin]
    }

    /// Stops from white, or from black when `dark`, a `steps`th of the curve's
    /// length apart, or further where that falls short of `min` contrast with
    /// the stop before. Contrast to the start grows `min` times a stop, so stops
    /// `n` apart contrast by at least `min^n`; the far pole ends the list. A
    /// `min` of 1 leaves equal lengths alone.
    pub fn stops(&self, steps: usize, min: f32, dark: bool) -> Vec<Stop> {
        const SAMPLES: usize = 1000;
        let samples: Vec<Stop> = (0..=SAMPLES)
            .map(|i| {
                let t = i as f32 / SAMPLES as f32;
                let tone = if dark { 1.0 - t } else { t };
                Stop {
                    tone,
                    color: color(self.hue_at(tone), tone, self.saturation),
                }
            })
            .collect();
        let mut at = vec![0.0];
        for w in samples.windows(2) {
            let (a, b) = (self.point(w[0].tone), self.point(w[1].tone));
            at.push(at[at.len() - 1] + (b[0] - a[0]).hypot(b[1] - a[1]));
        }
        let piece = at[SAMPLES] / steps as f32;

        let reach = |s: &Stop| s.color.contrast(samples[0].color);
        let mut stops = vec![samples[0]];
        let mut target = piece;
        for (s, &pos) in samples[1..SAMPLES].iter().zip(&at[1..]) {
            let last = stops[stops.len() - 1];
            if pos >= target && (min <= 1.0 || reach(s) >= reach(&last) * min) {
                stops.push(*s);
                // On schedule, the next target stays on the grid; late, it moves.
                target = if pos - target < piece / 2.0 {
                    target
                } else {
                    pos
                } + piece;
            }
        }
        // The far pole contrasts most with the start; it replaces a stop too
        // close to it.
        let end = samples[SAMPLES];
        if stops.len() > 1 && reach(&end) < reach(&stops[stops.len() - 1]) * min {
            stops.pop();
        }
        stops.push(end);
        stops
    }
}

/// The lowest contrast between neighbouring stops.
pub fn min_contrast(stops: &[Stop]) -> f32 {
    stops
        .windows(2)
        .map(|w| w[0].color.contrast(w[1].color))
        .fold(f32::INFINITY, f32::min)
}

/// Stop `i`, or the last before it within `max` contrast of the first: the far
/// pole then keeps at least 21 / `max` on it, however long the steps are.
fn near(stops: &[Stop], i: usize, max: f32) -> Stop {
    let within = |s: &&Stop| s.color.contrast(stops[0].color) <= max;
    *stops[..=i].iter().rev().find(within).unwrap_or(&stops[0])
}

/// The stops that contrast with each color by its ratio, nearest to the start
/// first; the last stop, a pole, if none does.
fn reaching(stops: &[Stop], on: &[(Color, f32)]) -> Vec<Stop> {
    let reaches = |s: &&Stop| on.iter().all(|&(c, min)| s.color.contrast(c) >= min);
    let found: Vec<Stop> = stops.iter().filter(reaches).copied().collect();
    match found.is_empty() {
        true => stops[stops.len() - 1..].to_vec(),
        false => found,
    }
}

/// How one curve colors widgets.
#[derive(Clone, Copy)]
pub struct Tone {
    /// A fill as saturated as contrast with the window allows.
    pub strong: Stop,
    pub on_strong: Color,
    /// A fill close to the window's color.
    pub soft: Stop,
    pub on_soft: Stop,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Scheme {
    pub hue: f32,
    pub twist: f32,
    /// Curves, evenly spaced around the wheel.
    pub count: usize,
    /// Pieces of equal length each curve is cut into, where contrast allows.
    pub steps: usize,
    /// Contrast between neighbouring stops.
    pub min_step: f32,
    /// Saturation of the neutral colors, which follow the first curve.
    pub tint: f32,
    pub dark: bool,
    pub black_center: bool,
}

impl Scheme {
    pub fn curve(&self, i: usize) -> Curve {
        Curve {
            hue: self.hue + 360.0 * i as f32 / self.count as f32,
            twist: self.twist,
            saturation: 1.0,
            black_center: self.black_center,
        }
    }

    pub fn neutral(&self) -> Curve {
        Curve {
            saturation: self.tint,
            ..self.curve(0)
        }
    }

    /// The theme, and one tone per curve; the first is the theme's accent.
    pub fn apply(&self) -> (Theme, Vec<Tone>) {
        let n = self.neutral().stops(self.steps, self.min_step, self.dark);
        // Dark surfaces are raised by being lighter than the window.
        let (surface, base) = if self.dark { (2, 2) } else { (0, 1) };
        let (background, surface) = (near(&n, 1, 3.0).color, near(&n, surface, 3.0).color);
        // Text in the far pole's half of the curve stays readable on the track.
        let track = near(&n, base + 2, 4.5).color;

        let tones: Vec<Tone> = (0..self.count)
            .map(|i| {
                let c = self.curve(i).stops(self.steps, self.min_step, self.dark);
                let soft = near(&c, base + 1, 3.0);
                let window = [(background, 4.5), (surface, 4.5), (track, 3.0)];
                let off_ring = |s: &Stop| (s.tone - RING).abs();
                Tone {
                    strong: reaching(&c, &window)
                        .into_iter()
                        .min_by(|a, b| off_ring(a).total_cmp(&off_ring(b)))
                        .unwrap_or(soft),
                    on_strong: n[0].color,
                    soft,
                    on_soft: reaching(&c, &[(soft.color, 4.5)])[0],
                }
            })
            .collect();

        // Chips, dropdowns, table headers and segments put text on the track.
        let first = |min: f32| {
            let on = [(background, min), (surface, min), (track, min.min(4.5))];
            reaching(&n, &on)[0].color
        };
        let selected = tones[0].soft.color;
        // Coarse steps can stop short of 10.
        let on = [
            (background, 10.0),
            (surface, 10.0),
            (selected, 4.5),
            (track, 4.5),
        ];
        let ink = reaching(&n, &on)[0].color;
        let theme = Theme {
            background,
            surface,
            ink,
            muted: first(4.5),
            accent: tones[0].strong.color,
            on_accent: tones[0].on_strong,
            selected,
            track,
            outline: first(3.0),
            divider: near(&n, base + 1, 7.0).color,
            inverse: ink,
            on_inverse: background,
            ..Theme::from_colors(background, surface, ink, tones[0].strong.color)
        };
        (theme, tones)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_is_saturated_and_the_poles_are_white_and_black() {
        for h in 0..360 {
            let h = h as f32;
            let c = color(h, RING, 1.0);
            assert!(c.r.max(c.g).max(c.b) > 0.98, "{h}: {c:?}");
            assert!(c.r.min(c.g).min(c.b) < 0.05, "{h}: {c:?}");
            assert!(color(h, 0.0, 1.0).contrast(Color::BLACK) > 20.9);
            assert!(color(h, 1.0, 1.0).contrast(Color::WHITE) > 20.9);
        }
    }

    #[test]
    fn equal_angles_change_the_color_equally() {
        // Fine samples, so a degree's length follows the ring around its corners.
        let ring: Vec<Lab> = (0..=3600)
            .map(|h| to_lab(color(h as f32 / 10.0, RING, 1.0)))
            .collect();
        let fine: Vec<f32> = ring.windows(2).map(|w| distance(w[0], w[1])).collect();
        let steps: Vec<f32> = fine.chunks(10).map(|c| c.iter().sum()).collect();
        let mean = steps.iter().sum::<f32>() / 360.0;
        for (h, d) in steps.iter().enumerate() {
            assert!((d / mean - 1.0).abs() < 0.1, "{h}°: {d} of {mean}");
        }
    }

    #[test]
    fn without_a_minimum_steps_have_equal_lengths() {
        for i in 0..4 {
            let curve = Curve {
                hue: 30.0,
                twist: [0.0, 240.0][i % 2],
                saturation: 1.0,
                black_center: i / 2 == 1,
            };
            let stops = curve.stops(20, 1.0, false);
            assert_eq!((stops[0].tone, stops[20].tone), (0.0, 1.0));
            let lengths: Vec<f32> = stops
                .windows(2)
                .map(|w| {
                    let at = |k: usize| {
                        let t = w[0].tone + (w[1].tone - w[0].tone) * k as f32 / 50.0;
                        curve.point(t)
                    };
                    (0..50)
                        .map(|k| (at(k), at(k + 1)))
                        .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
                        .sum()
                })
                .collect();
            let mean = lengths.iter().sum::<f32>() / 20.0;
            for l in lengths {
                assert!((l / mean - 1.0).abs() < 0.05, "{i}: {l} of {mean}");
            }
        }
    }

    #[test]
    fn every_scheme_keeps_its_contrast() {
        for i in 0..36 * 5 * 3 * 2 * 2 * 2 {
            let s = Scheme {
                hue: (i % 36) as f32 * 10.0,
                twist: (i / 36 % 5) as f32 * 120.0 - 240.0,
                count: 4,
                steps: [12, 20, 40][i / 180 % 3],
                min_step: [1.1, 1.3, 1.1][i / 180 % 3],
                dark: i / 540 % 2 == 1,
                tint: [0.0, 1.0][i / 1080 % 2],
                black_center: i / 2160 == 1,
            };
            let at = (s.hue, s.twist, s.steps, s.dark, s.tint, s.black_center);
            for i in 0..s.count {
                let stops = s.curve(i).stops(s.steps, s.min_step, s.dark);
                let low = min_contrast(&stops);
                assert!(low >= s.min_step * 0.999, "{at:?}: step {low}");
                let ends = (stops[0].tone, stops[stops.len() - 1].tone);
                assert_eq!(ends, if s.dark { (1.0, 0.0) } else { (0.0, 1.0) });
            }
            let (t, tones) = s.apply();
            let mut pairs = vec![
                ("ink/background", t.ink, t.background, 7.0),
                ("ink/surface", t.ink, t.surface, 7.0),
                ("ink/selected", t.ink, t.selected, 4.5),
                ("ink/track", t.ink, t.track, 4.5),
                ("muted/track", t.muted, t.track, 4.5),
                ("muted/background", t.muted, t.background, 4.5),
                ("muted/surface", t.muted, t.surface, 4.5),
                ("outline/background", t.outline, t.background, 3.0),
                ("outline/surface", t.outline, t.surface, 3.0),
                ("on_inverse/inverse", t.on_inverse, t.inverse, 4.5),
            ];
            for t2 in tones {
                let strong = t2.strong.color;
                pairs.push(("strong/background", strong, t.background, 4.5));
                pairs.push(("strong/surface", strong, t.surface, 4.5));
                pairs.push(("strong/track", strong, t.track, 3.0));
                pairs.push(("on_strong/strong", t2.on_strong, strong, 4.5));
                pairs.push(("on_soft/soft", t2.on_soft.color, t2.soft.color, 4.5));
            }
            for (name, a, b, min) in pairs {
                assert!(a.contrast(b) >= min, "{at:?}: {name} {}", a.contrast(b));
            }
        }
    }
}
