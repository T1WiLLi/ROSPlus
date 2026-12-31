use super::*;
use image::{
    imageops::{resize, FilterType},
    RgbImage,
};

// Fit the whole wordmark near the bottom, below the default rows of icons.
// Continue the night sky into unused space on tall or narrow terminals.
fn fitted(img: &RgbImage, w: u32, h: u32) -> RgbImage {
    let bw = w.min(h * img.width() / img.height()).max(1);
    let bh = (bw * img.height() / img.width()).max(1).min(h);
    let small = resize(img, bw, bh, FilterType::Triangle);
    let left = (w - bw) / 2;
    RgbImage::from_fn(w, h, |x, y| {
        let u = x.saturating_sub(left).min(bw - 1);
        let v = y.saturating_sub(h - bh);
        *small.get_pixel(u, v)
    })
}
pub(super) fn banner(
    area: Rect,
    quality: u8,
    cell: Option<(usize, usize)>,
    picture: &mut Option<sixel::Picture>,
) -> Buffer {
    let data = include_bytes!(concat!(env!("OUT_DIR"), "/banner.jpg"));
    let Ok(image) = image::load_from_memory_with_format(data, image::ImageFormat::Jpeg) else {
        return wallpaper(area);
    };
    let img = image.into_rgb8();
    let w = u32::from(area.width);
    let h = u32::from(area.height);
    if let Some((cw, ch)) = cell.filter(|_| quality >= 8) {
        let ratio = w as f64 * cw as f64 / (h as f64 * ch as f64);
        let width = (720.0 * ratio).clamp(1., 1280.) as u32;
        let height = (1280.0 / ratio).clamp(1., 720.) as u32;
        let pixels = fitted(&img, width, height);
        *picture = sixel::Picture::new(&pixels, area, (cw, ch), quality);
    }
    let pixels = fitted(&img, w * 2, h * 4);
    crate::core::background::paint(area, &pixels, quality.min(7))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_banner_fits_wide_and_tall_displays() {
        let image = RgbImage::from_fn(30, 10, |x, y| image::Rgb([x as u8, y as u8, 0]));
        for (w, h) in [(30, 10), (30, 40), (90, 10)] {
            let result = fitted(&image, w, h);
            let x = (w - 30) / 2;
            assert_eq!(result.get_pixel(x, h - 10), image.get_pixel(0, 0));
            assert_eq!(result.get_pixel(x + 29, h - 1), image.get_pixel(29, 9));
        }
    }
}
pub(super) fn wallpaper(area: Rect) -> Buffer {
    let mut b = Buffer::empty(area);
    let w = area.width.max(1);
    let h = area.height.max(1);
    for y in 0..h {
        for x in 0..w {
            let u = x as f64 / w as f64;
            let v = y as f64 / h as f64;
            let glow = (1. - ((u - 0.78) * 1.8).abs()).max(0.) * v;
            let sky = Color::Rgb(
                19 + (glow * 82.) as u8,
                20 + (glow * 37.) as u8,
                38 + (glow * 77.) as u8,
            );
            let seed = (x as u32 * 131 + y as u32 * 271) ^ ((x as u32 + 13) * (y as u32 + 73));
            let cell = &mut b[(x, y)];
            cell.set_bg(sky);
            if seed % 107 == 1 {
                cell.set_symbol(if seed % 3 == 0 { "✦" } else { "·" })
                    .set_fg(DIM);
            }
            let radius = (h as f64 * 0.12).clamp(1.5, 6.);
            let dx = (x as f64 - 0.79 * w as f64) / 2.;
            let dy = y as f64 - 0.64 * h as f64;
            if dx * dx + dy * dy < radius * radius {
                cell.set_bg(Color::Rgb(255, 191, 169)).set_symbol(" ");
            }
            for (i, c) in [
                Color::Rgb(91, 78, 130),
                Color::Rgb(61, 57, 99),
                Color::Rgb(38, 39, 70),
                Color::Rgb(23, 25, 46),
            ]
            .iter()
            .enumerate()
            {
                let k = i as f64;
                let ridge = 0.69
                    + k * 0.072
                    + 0.056 * (u * 10. + k * 1.8).sin()
                    + 0.033 * (u * 23. + 1.7 * k).cos()
                    + 0.014 * (u * 55. + k).sin();
                if v >= ridge {
                    cell.set_bg(*c).set_symbol(" ");
                } else if v + 0.5 / h as f64 >= ridge {
                    cell.set_symbol("▄").set_fg(*c);
                }
            }
        }
    }
    b
}
