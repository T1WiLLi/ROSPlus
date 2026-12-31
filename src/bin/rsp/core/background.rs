use image::{
    imageops::{resize, FilterType},
    ImageReader, RgbImage,
};
use ratatui::prelude::*;
use std::{
    fs,
    io::{Cursor, Read},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    time::Duration,
};
type Error = &'static str;
pub const MAX_QUALITY: u8 = 10;
fn path() -> Result<PathBuf, Error> {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".rosplus-wall.rgb"))
        .ok_or("HOME")
}
fn decode(data: Vec<u8>) -> Result<RgbImage, Error> {
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|_| "Format")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|_| "PNG / JPEG / WebP · max 8192 px, 64 MiB")?;
    Ok(decoded.thumbnail(1280, 720).to_rgb8())
}
pub fn download(url: String) -> Result<(), Error> {
    const LIMIT: u64 = 8 << 20;
    if !url.starts_with("https://") {
        return Err("HTTPS");
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(18))
        .https_only(true)
        .redirects(3)
        .build();
    let mut data = vec![];
    agent
        .get(&url)
        .call()
        .map_err(|_| "URL / HTTPS")?
        .into_reader()
        .take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|_| "HTTPS")?;
    if data.len() as u64 > LIMIT {
        return Err("Max 8 MiB");
    }
    let img = decode(data)?;
    let p = path()?;
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|_| "Cache")?;
    use std::io::Write;
    let result = file
        .write_all(&img.width().to_le_bytes())
        .and_then(|_| file.write_all(&img.height().to_le_bytes()))
        .and_then(|_| file.write_all(img.as_raw()))
        .and_then(|_| fs::rename(&tmp, p));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(|_| "Cache")
}
pub fn cached() -> bool {
    path().is_ok_and(|p| p.symlink_metadata().is_ok_and(|m| m.is_file()))
}
pub fn load() -> Option<RgbImage> {
    let mut file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path().ok()?)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut header = [0; 8];
    file.read_exact(&mut header).ok()?;
    let w = u32::from_le_bytes(header[..4].try_into().ok()?);
    let h = u32::from_le_bytes(header[4..].try_into().ok()?);
    if w == 0 || h == 0 || w > 1280 || h > 720 {
        return None;
    }
    let mut data = vec![0; (w * h * 3) as usize];
    file.read_exact(&mut data).ok()?;
    RgbImage::from_raw(w, h, data)
}
// Each terminal cell can show two colors. Choose the block shape whose two
// group averages best reproduce the four samples in reading order.
fn block(pixels: [[u8; 3]; 4], quality: u8) -> (&'static str, Color, Color) {
    const SHAPES: [(u8, &str); 7] = [
        (3, "▀"),
        (5, "▌"),
        (1, "▘"),
        (2, "▝"),
        (4, "▖"),
        (7, "▛"),
        (6, "▞"),
    ];
    let mut best = ("▀", Color::Reset, Color::Reset);
    let mut min_error = u32::MAX;
    let count = if quality == 6 { 2 } else { SHAPES.len() };
    for &(mask, symbol) in &SHAPES[..count] {
        let group = |i: usize| usize::from((mask >> i) & 1);
        let mut sums = [[0u16; 3]; 2];
        let mut sizes = [0u16; 2];
        for (i, rgb) in pixels.iter().enumerate() {
            let g = group(i);
            sizes[g] += 1;
            for c in 0..3 {
                sums[g][c] += u16::from(rgb[c]);
            }
        }
        let mean = |g: usize| sums[g].map(|v| ((v + sizes[g] / 2) / sizes[g]) as u8);
        let colors = [mean(0), mean(1)];
        let mut error = 0;
        for (i, rgb) in pixels.iter().enumerate() {
            for c in 0..3 {
                error += u32::from(rgb[c].abs_diff(colors[group(i)][c])).pow(2);
            }
        }
        if error < min_error {
            let [bg, fg] = colors.map(|[r, g, b]| Color::Rgb(r, g, b));
            best = (symbol, fg, bg);
            min_error = error;
            if error == 0 {
                break;
            }
        }
    }
    best
}

pub fn paint(area: Rect, img: &RgbImage, quality: u8) -> Buffer {
    let (w, h) = (area.width as u32, area.height as u32 * 2);
    let (iw, ih) = img.dimensions();
    let cw = iw.min((ih * w / h).max(1));
    let ch = ih.min((iw * h / w).max(1));
    let crop = image::imageops::crop_imm(img, (iw - cw) / 2, (ih - ch) / 2, cw, ch);
    let mut buf = Buffer::empty(area);
    if quality >= 6 {
        let image = resize(&crop.to_image(), w * 2, h, FilterType::Lanczos3);
        for y in 0..area.height {
            for x in 0..area.width {
                let pixels = std::array::from_fn(|i| {
                    image
                        .get_pixel(
                            2 * u32::from(x) + i as u32 % 2,
                            2 * u32::from(y) + i as u32 / 2,
                        )
                        .0
                });
                let (symbol, fg, bg) = block(pixels, quality);
                buf[(x, y)].set_symbol(symbol).set_fg(fg).set_bg(bg);
            }
        }
        return buf;
    }
    let step = 6 - quality.clamp(1, 5) as u32;
    let out = resize(
        &crop.to_image(),
        w.div_ceil(step),
        h.div_ceil(step),
        FilterType::Triangle,
    );
    for y in 0..area.height {
        for x in 0..area.width {
            let sample = |dy: u32| {
                let [r, g, b] = out.get_pixel(x as u32 / step, (2 * y as u32 + dy) / step).0;
                Color::Rgb(r, g, b)
            };
            buf[(x, y)]
                .set_symbol("▀")
                .set_fg(sample(0))
                .set_bg(sample(1));
        }
    }
    buf
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fine_modes_preserve_vertical_edges_and_corners() {
        let (light, dark) = ([255; 3], [0; 3]);
        assert_eq!(block([light, dark, light, dark], 6).0, "▌");
        assert_eq!(block([light, light, dark, dark], 6).0, "▀");
        let corner = [light, dark, dark, dark];
        assert_ne!(block(corner, 6).0, "▘");
        assert_eq!(block(corner, 7).0, "▘");
        let img = RgbImage::from_fn(8, 4, |x, _| {
            image::Rgb(if x % 2 == 0 { light } else { dark })
        });
        let area = Rect::new(0, 0, 4, 2);
        for q in 6..=MAX_QUALITY {
            assert_eq!(paint(area, &img, q)[(0, 0)].symbol(), "▌");
        }
    }
    #[test]
    fn quality_range() {
        let mut data = Cursor::new(vec![]);
        let img = RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8 * 5, y as u8 * 7, 8]));
        img.write_to(&mut data, image::ImageFormat::Png).unwrap();
        let img = decode(data.into_inner()).unwrap();
        let r = Rect::new(0, 0, 17, 9);
        let low = paint(r, &img, 1);
        let high = paint(r, &img, 5);
        assert_eq!(low[(0, 0)], low[(1, 0)]);
        assert_ne!(high[(0, 0)], high[(1, 0)]);
        assert!(decode(vec![0; 10]).is_err());
    }
}
