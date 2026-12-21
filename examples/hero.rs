use dfui::taffy::{AlignItems, JustifyContent};
use dfui::widgets::{Styled, button, column, image, overlay, overlays, row, text};
use dfui::{Bitmap, Color, Element, Role};

/// Gradients, standing in for decoded photos.
fn photo(hue: u8) -> Bitmap {
    let size = 64u32;
    let rgba = (0..size * size)
        .flat_map(|i| [(i % size * 4) as u8, (i / size * 4) as u8, hue, 255])
        .collect();
    Bitmap::from_rgba8(size, size, rgba)
}

thread_local! {
    static PHOTOS: [Bitmap; 3] = [40, 140, 240].map(photo);
}

fn view() -> Element {
    let photos = PHOTOS.with(Clone::clone);
    overlays(move |ov| {
        let thumbs = photos.clone().into_iter().enumerate().map(|(i, p)| {
            // The same tag on both: the photo flies between them.
            let thumb = image(p.clone()).width(72.0).radius(8.0).hero(i);
            button(thumb)
                .flat()
                .padding(4.0)
                .on_click(move |cx| {
                    let p = p.clone();
                    ov.show(cx, move |me| {
                        let card = column([
                            image(p.clone()).width(200.0).radius(12.0).hero(i).into(),
                            text(format!("Photo {}", i + 1)).size(20.0).into(),
                        ])
                        .gap(12.0)
                        .padding(16.0)
                        .radius(16.0)
                        .bg(Role::Surface);
                        overlay(card)
                            .modal(Color::BLACK.alpha(0.5))
                            .fade_in()
                            .on_dismiss(move |cx| me.close(cx))
                            .align(AlignItems::CENTER)
                            .justify(JustifyContent::CENTER)
                    })
                })
                .into()
        });
        row(thumbs).gap(8.0).padding(16.0)
    })
    .fill()
    .into()
}

fn main() {
    dfui::run(view);
}
