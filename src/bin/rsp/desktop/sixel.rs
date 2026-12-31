//! Optional VT graphics layer. The normal cell buffer stays usable without SIXEL.
use image::{
    imageops::{resize, FilterType},
    RgbImage,
};
use ratatui::prelude::*;
use std::{
    io::{self, Read, Write},
    time::{Duration, Instant},
};

fn capabilities(reply: &str) -> Option<(usize, usize)> {
    let mut enabled = false;
    let mut size = None;
    for part in reply.split("\x1b[") {
        if let Some((attributes, _)) = part.strip_prefix('?').and_then(|v| v.split_once('c')) {
            enabled = attributes.split(';').skip(1).any(|v| v == "4");
        }
        if let Some((dims, _)) = part.strip_prefix("6;").and_then(|v| v.split_once('t')) {
            let (rows, cols) = dims.split_once(';')?;
            let (w, h) = (cols.parse().ok()?, rows.parse().ok()?);
            if (2..=80).contains(&w) && (4..=160).contains(&h) {
                size = Some((w, h))
            }
        }
    }
    size.filter(|_| enabled)
}
// Run once after entering raw mode, before Crossterm starts reading input.
pub fn probe() -> Option<(usize, usize)> {
    let mut out = io::stdout();
    out.write_all(b"\x1b[16t\x1b[c").ok()?;
    out.flush().ok()?;
    let end = Instant::now() + Duration::from_millis(250);
    let mut fd = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    let mut buf = [0; 256];
    let mut n = 0;
    while n < buf.len() && Instant::now() < end {
        let ms = end.saturating_duration_since(Instant::now()).as_millis() as i32;
        if unsafe { libc::poll(&mut fd, 1, ms) } <= 0 {
            break;
        }
        let read = io::stdin().read(&mut buf[n..]).ok()?;
        if read == 0 {
            break;
        }
        n += read;
        if let Some(size) = capabilities(&String::from_utf8_lossy(&buf[..n])) {
            return Some(size);
        }
    }
    None
}

pub struct Picture {
    cell: (usize, usize),
    width: usize,
    pixels: Vec<u8>,
    palette: Vec<[u8; 3]>,
    visible: Vec<bool>,
}
impl Picture {
    pub fn new(img: &RgbImage, area: Rect, cell: (usize, usize), q: u8) -> Option<Self> {
        let (w, h) = (area.width as usize * cell.0, area.height as usize * cell.1);
        if w == 0 || h == 0 || w > 4096 || h > 2400 {
            return None;
        }
        let (max_w, max_h) = match q {
            8 => (854, 480),
            9 => (1024, 576),
            _ => (1280, 720),
        };
        let (iw, ih) = img.dimensions();
        let cw = iw.min((ih * w as u32 / h as u32).max(1));
        let ch = ih.min((iw * h as u32 / w as u32).max(1));
        let crop = image::imageops::crop_imm(img, (iw - cw) / 2, (ih - ch) / 2, cw, ch);
        let small = resize(
            &crop.to_image(),
            max_w.min(w as u32),
            max_h.min(h as u32),
            FilterType::Lanczos3,
        );
        let (palette, indices) = quantize(&small);
        let mut pixels = Vec::with_capacity(w * h);
        for y in 0..h {
            let row = y * small.height() as usize / h * small.width() as usize;
            for x in 0..w {
                pixels.push(indices[row + x * small.width() as usize / w])
            }
        }
        Some(Self {
            cell,
            width: w,
            pixels,
            palette,
            visible: vec![false; area.width as usize * area.height as usize],
        })
    }
    // Repaint only spans newly uncovered by moving windows or icons.
    pub fn present(
        &mut self,
        frame: &Buffer,
        wall: &Buffer,
        out: &mut impl Write,
    ) -> io::Result<()> {
        if frame.area != wall.area {
            return Ok(());
        }
        let cols = frame.area.width as usize;
        let mut rects: Vec<(usize, usize, usize, usize)> = vec![];
        for (y, row) in frame.content.chunks(cols).enumerate() {
            let mut start = None;
            for x in 0..=cols {
                let mut changed = false;
                if x < cols {
                    let i = y * cols + x;
                    let visible = row[x] == wall.content[i]
                        && (y + 1) * self.cell.1 + 5 <= self.pixels.len() / self.width;
                    changed = visible && !self.visible[i];
                    self.visible[i] = visible;
                }
                if changed {
                    start.get_or_insert(x);
                } else if let Some(left) = start.take() {
                    if let Some(prev) = rects
                        .iter_mut()
                        .rev()
                        .find(|r| r.0 == left && r.2 == x && r.3 == y)
                    {
                        prev.3 += 1
                    } else {
                        rects.push((left, y, x, y + 1))
                    }
                }
            }
        }
        if rects.is_empty() {
            return Ok(());
        }
        let mut buf = io::BufWriter::with_capacity(32768, out);
        buf.write_all(b"\x1b7")?;
        for (x, y, right, bottom) in rects {
            let (cw, ch) = self.cell;
            let (w, h) = ((right - x) * cw, (bottom - y) * ch);
            write!(buf, "\x1b[{};{}H\x1bP0;1;0q\"1;1;{w};{h}", y + 1, x + 1)?;
            let mut defined = [false; 256];
            let mut planes = vec![Vec::<(usize, u8)>::new(); self.palette.len()];
            for dy in (0..h).step_by(6) {
                if dy > 0 {
                    buf.write_all(b"-")?
                }
                for dx in 0..w {
                    for bit in 0..6.min(h - dy) {
                        let idx =
                            self.pixels[(y * ch + dy + bit) * self.width + x * cw + dx] as usize;
                        let plane = &mut planes[idx];
                        if let Some(last) = plane.last_mut().filter(|last| last.0 == dx) {
                            last.1 |= 1 << bit
                        } else {
                            plane.push((dx, 1 << bit))
                        }
                    }
                }
                for (idx, plane) in planes.iter_mut().enumerate().filter(|(_, v)| !v.is_empty()) {
                    write!(buf, "$#{idx}")?;
                    if !defined[idx] {
                        let [r, g, b] = self.palette[idx].map(|c| (c as u16 * 100 + 127) / 255);
                        write!(buf, ";2;{r};{g};{b}")?;
                        defined[idx] = true
                    }
                    let mut pos = 0;
                    let mut iter = plane.drain(..).peekable();
                    while let Some((x, bits)) = iter.next() {
                        run(&mut buf, x - pos, b'?')?;
                        pos = x + 1;
                        while iter.peek() == Some(&(pos, bits)) {
                            iter.next();
                            pos += 1
                        }
                        run(&mut buf, pos - x, 63 + bits)?;
                    }
                }
            }
            buf.write_all(b"\x1b\\")?;
        }
        buf.write_all(b"\x1b8")?;
        buf.flush()
    }
}
fn run(out: &mut impl Write, n: usize, b: u8) -> io::Result<()> {
    if n >= 4 {
        write!(out, "!{n}{}", b as char)
    } else {
        out.write_all(&[b; 3][..n])
    }
}

// Median cut over a compact RGB555 histogram. Only the indexed raster survives.
fn quantize(img: &RgbImage) -> (Vec<[u8; 3]>, Vec<u8>) {
    let code = |[r, g, b]: [u8; 3]| {
        ((r as usize >> 3) << 10) | ((g as usize >> 3) << 5) | (b as usize >> 3)
    };
    let mut hist = vec![[0u32; 4]; 32768];
    for pixel in img.pixels() {
        let h = &mut hist[code(pixel.0)];
        h[3] += 1;
        for c in 0..3 {
            h[c] += pixel[c] as u32
        }
    }
    let mut bins = vec![hist
        .iter()
        .enumerate()
        .filter_map(|(i, v)| (v[3] > 0).then_some(i))
        .collect::<Vec<_>>()];
    for _ in 0..8 {
        let mut next = vec![];
        for mut bin in bins {
            if bin.len() > 1 {
                let channel = (0..3)
                    .max_by_key(|c| {
                        let vals = bin.iter().map(|&i| hist[i][*c] / hist[i][3]);
                        vals.clone().max().unwrap() - vals.min().unwrap()
                    })
                    .unwrap();
                bin.sort_unstable_by_key(|&i| hist[i][channel] / hist[i][3]);
                next.push(bin.split_off(bin.len() / 2));
            }
            next.push(bin)
        }
        bins = next
    }
    let mut table = vec![0u8; 32768];
    let mut palette = vec![];
    for bin in bins {
        let mut sum = [0; 4];
        for i in bin {
            table[i] = palette.len() as u8;
            for c in 0..4 {
                sum[c] += hist[i][c]
            }
        }
        palette.push(std::array::from_fn(|c| (sum[c] / sum[3]) as u8))
    }
    (palette, img.pixels().map(|p| table[code(p.0)]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capability_and_occlusion() {
        assert_eq!(capabilities("\x1b[6;19;9t\x1b[?61;4;22c"), Some((9, 19)));
        assert_eq!(capabilities("\x1b[6;19;9t\x1b[?61;14c"), None);
        let a = Rect::new(0, 0, 4, 3);
        let mut p = Picture::new(&RgbImage::new(8, 12), a, (2, 6), 10).unwrap();
        let wall = Buffer::empty(a);
        let mut frame = wall.clone();
        frame[(0, 0)].set_symbol("x");
        let mut data = vec![];
        p.present(&frame, &wall, &mut data).unwrap();
        assert!(data.starts_with(b"\x1b7\x1b[1;2H"));
        data.clear();
        p.present(&frame, &wall, &mut data).unwrap();
        assert!(data.is_empty());
        p.present(&wall, &wall, &mut data).unwrap();
        assert!(data.starts_with(b"\x1b7\x1b[1;1H"));
    }
}
