use criterion::{Criterion, criterion_group, criterion_main};
use dfui::{Fit, GpuBench, Rect};

mod common;
use common::{Cards, Covers, Slant, Slanted, TextWall};

/// Phone-like target: 1080x2400 physical px at 2.625 scale.
const SIZE: (u32, u32) = (1080, 2400);
const SCALE: f32 = 2.625;

/// Reports GPU time per frame (timestamp queries), not CPU wall time.
fn gpu_time(c: &mut Criterion, name: &str, mut g: GpuBench, damage: Option<Rect>) {
    c.bench_function(name, |b| {
        b.iter_custom(|iters| (0..iters).map(|_| g.draw(damage)).sum())
    });
}

fn frames(c: &mut Criterion) {
    gpu_time(
        c,
        "gpu/cards_10",
        GpuBench::new(Cards::new(10), SIZE, SCALE),
        None,
    );
    gpu_time(
        c,
        "gpu/text_wall",
        GpuBench::new(TextWall, SIZE, SCALE),
        None,
    );
    gpu_time(
        c,
        "gpu/covers",
        GpuBench::new(Covers::new(Fit::Fill), SIZE, SCALE),
        None,
    );
    gpu_time(
        c,
        "gpu/covers_cover",
        GpuBench::new(Covers::new(Fit::Cover), SIZE, SCALE),
        None,
    );
    for (name, how) in [
        ("gpu/slanted_level", Slant::Level),
        ("gpu/slanted_along_20", Slant::Along(20.0)),
        ("gpu/slanted_along_45", Slant::Along(45.0)),
        ("gpu/slanted_wavy", Slant::Wavy),
        ("gpu/slanted_shapes_20", Slant::Shapes(20.0)),
        ("gpu/slanted_shapes_45", Slant::Shapes(45.0)),
    ] {
        gpu_time(c, name, GpuBench::new(Slanted(how), SIZE, SCALE), None);
    }
    // The FPS meter's area on the Bench screen: what a partial frame redraws.
    let meter = Rect::new(16.0, 16.0, 140.0, 28.0);
    gpu_time(
        c,
        "gpu/text_wall_partial",
        GpuBench::new(TextWall, SIZE, SCALE),
        Some(meter),
    );
    // Next to nothing redrawn: the pass from the canvas to the screen.
    gpu_time(
        c,
        "gpu/present",
        GpuBench::new(TextWall, SIZE, SCALE),
        Some(Rect::new(0.0, 0.0, 1.0, 1.0)),
    );
}

criterion_group!(benches, frames);
criterion_main!(benches);
