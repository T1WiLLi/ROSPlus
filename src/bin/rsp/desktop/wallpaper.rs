use super::*;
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
