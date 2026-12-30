//! Turns a look into pictures. The editor's preview and the finished reel come from the same code,
//! so what you see is what the cooler shows.
use crate::clip::Clip;
use crate::live::{self, Canvas, Glyph, Item, LiveKind, Sample};
use crate::look::{Content, Edge, Fit, Look, Picture, TextItem};
use crate::reel::ReelWriter;
use crate::{FRAME_BYTES, HEIGHT, WIDTH};
use ab_glyph::{Font, FontArc, FontVec, ScaleFont};
use image::{Rgba, RgbaImage, imageops};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

// ---- picture -------------------------------------------------------------------------------------------------

/// How much of which source lines goes into one screen line, plus how much of it the picture covers at all.
struct Taps {
    first: usize,
    weights: Vec<f32>,
    cover: f32,
}

/// A triangle filter as wide as the shrinking: smooth when enlarging, no shimmer when shrinking.
fn taps(screen: usize, source: usize, left: f32, shown: f32) -> Vec<Taps> {
    let step = source as f32 / shown;
    let radius = step.max(1.0);
    (0..screen)
        .map(|i| {
            let cover = ((i as f32 + 1.0).min(left + shown) - (i as f32).max(left)).clamp(0.0, 1.0);
            let center = (i as f32 + 0.5 - left) * step - 0.5;
            let last = source as i32 - 1;
            let a = ((center - radius).ceil() as i32).clamp(0, last);
            let b = ((center + radius).floor() as i32).clamp(a, last);
            let mut weights: Vec<f32> = (a..=b).map(|s| (1.0 - (s as f32 - center).abs() / radius).max(0.0)).collect();
            let sum: f32 = weights.iter().sum();
            if sum > 1e-6 {
                weights.iter_mut().for_each(|w| *w /= sum);
            } else {
                weights = vec![1.0];
            }
            Taps { first: a as usize, weights, cover }
        })
        .collect()
}

/// Where the picture lies on the screen: left, top, width, height. `w`, `h` = clip size.
pub fn placement(p: &Picture, w: u32, h: u32) -> [f32; 4] {
    let (w, h) = if p.turn % 2 == 1 { (h as f32, w as f32) } else { (w as f32, h as f32) };
    let (sx, sy) = (WIDTH as f32 / w, HEIGHT as f32 / h);
    let (sx, sy) = match p.fit {
        Fit::Fill => (sx.max(sy), sx.max(sy)),
        Fit::Fit => (sx.min(sy), sx.min(sy)),
        Fit::Stretch => (sx, sy),
    };
    let (dw, dh) = (w * sx * p.zoom, h * sy * p.zoom);
    let (gx, gy) = ((WIDTH as f32 - dw) / 2.0, (HEIGHT as f32 - dh) / 2.0);
    [gx + p.pan_x * gx.abs(), gy + p.pan_y * gy.abs(), dw, dh]
}

fn colors(p: &Picture, img: &mut RgbaImage) {
    if [p.brightness, p.contrast, p.saturation, p.warmth] == [0.0; 4] {
        return;
    }
    let k = if p.contrast < 0.0 { 1.0 + p.contrast * 0.8 } else { 1.0 + p.contrast * 1.5 };
    let curve = |gain: f32| -> [f32; 256] {
        std::array::from_fn(|v| {
            let v = v as f32 / 255.0 * gain;
            ((v - 0.5) * k + 0.5 + p.brightness * 0.5) * 255.0
        })
    };
    let lut = [curve(1.0 + p.warmth * 0.25), curve(1.0), curve(1.0 - p.warmth * 0.25)];
    let s = if p.saturation < 0.0 { 1.0 + p.saturation } else { 1.0 + p.saturation * 1.5 };
    for px in img.pixels_mut() {
        let c = [0, 1, 2].map(|i| lut[i][px[i] as usize]);
        let gray = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
        for i in 0..3 {
            px[i] = (gray + (c[i] - gray) * s).round() as u8; // `as` stops at 0 and 255
        }
    }
}

/// Place one source picture on the 320x240 screen, with colours adjusted.
pub fn compose(p: &Picture, mut src: RgbaImage) -> RgbaImage {
    if p.mirror {
        imageops::flip_horizontal_in_place(&mut src);
    }
    src = match p.turn % 4 {
        1 => imageops::rotate90(&src),
        2 => imageops::rotate180(&src),
        3 => imageops::rotate270(&src),
        _ => src,
    };
    // The picture is already turned, so ask for the place of an unturned one.
    let [left, top, dw, dh] = placement(&Picture { turn: 0, ..p.clone() }, src.width(), src.height());
    let xs = taps(WIDTH, src.width() as usize, left, dw);
    let ys = taps(HEIGHT, src.height() as usize, top, dh);
    let stride = src.width() as usize * 4;
    let raw = src.as_raw();
    // Across first, only for the lines that are needed.
    let (y0, y1) = (ys[0].first, ys.last().map(|t| t.first + t.weights.len()).unwrap());
    let mut mid = vec![[0f32; 3]; WIDTH * (y1 - y0)];
    for (row, out) in mid.chunks_exact_mut(WIDTH).enumerate() {
        let line = &raw[(y0 + row) * stride..][..stride];
        for (t, o) in xs.iter().zip(out) {
            for (w, s) in t.weights.iter().zip(line[t.first * 4..].chunks_exact(4)) {
                for c in 0..3 {
                    o[c] += w * s[c] as f32;
                }
            }
        }
    }
    let mut img = RgbaImage::new(WIDTH as u32, HEIGHT as u32);
    for (t, out) in ys.iter().zip(img.chunks_exact_mut(WIDTH * 4)) {
        let mut sum = [[0f32; 3]; WIDTH];
        for (n, w) in t.weights.iter().enumerate() {
            for (s, m) in sum.iter_mut().zip(&mid[(t.first - y0 + n) * WIDTH..][..WIDTH]) {
                for c in 0..3 {
                    s[c] += w * m[c];
                }
            }
        }
        for (s, o) in sum.iter().zip(out.chunks_exact_mut(4)) {
            for c in 0..3 {
                o[c] = s[c].round() as u8;
            }
            o[3] = 255;
        }
    }
    colors(p, &mut img);
    if xs.iter().chain(&ys).any(|t| t.cover < 1.0) {
        for (x, y, px) in img.enumerate_pixels_mut() {
            let k = xs[x as usize].cover * ys[y as usize].cover;
            for c in 0..3 {
                px[c] = (px[c] as f32 * k + p.background[c] as f32 * (1.0 - k)).round() as u8;
            }
        }
    }
    img
}

/// The picture without any text.
pub fn picture(p: &Picture, clip: &Clip, frame: u32) -> image::ImageResult<RgbaImage> {
    let m = p.moment(frame, clip.duration);
    let mut a = compose(p, clip.decode(clip.frame_at(m.time))?);
    if let Some((time, k)) = m.over {
        let b = compose(p, clip.decode(clip.frame_at(time))?);
        for (a, b) in a.iter_mut().zip(b.iter()) {
            *a = (*a as f32 + (*b as f32 - *a as f32) * k).round() as u8;
        }
    }
    Ok(a)
}

// ---- text ----------------------------------------------------------------------------------------------------

struct Rgb<'a>(&'a mut RgbaImage);

impl Canvas for Rgb<'_> {
    fn blend(&mut self, x: usize, y: usize, c: [u8; 3], alpha: u8) {
        let px = self.0.get_pixel_mut(x as u32, y as u32);
        for i in 0..3 {
            px[i] = ((px[i] as u32 * (255 - alpha as u32) + c[i] as u32 * alpha as u32 + 127) / 255) as u8;
        }
    }
}

type Face = (String, bool, bool);
type GlyphKey = (Face, u32, Edge2, char);
type Edge2 = (u8, u32);

pub struct Fonts {
    db: fontdb::Database,
    faces: Mutex<HashMap<Face, FontArc>>,
    glyphs: Mutex<HashMap<GlyphKey, Glyph>>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::with(&[])
    }
}

impl Fonts {
    /// The fonts of this computer and some that come with the program.
    pub fn with(own: &[&[u8]]) -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        for font in own {
            db.load_font_data(font.to_vec());
        }
        Self { db, faces: Default::default(), glyphs: Default::default() }
    }
}

// Used when a look names no font or one that is not installed, and for signs a font does not have.
const FALLBACK: [&str; 12] = [
    "Segoe UI",
    "Helvetica Neue",
    "Arial",
    "DejaVu Sans",
    "Liberation Sans",
    "Segoe UI Symbol",
    "Segoe UI Emoji",
    "Apple Symbols",
    "Arial Unicode MS",
    "Microsoft YaHei",
    "Malgun Gothic",
    "Yu Gothic",
];

impl Fonts {
    pub fn families(&self) -> Vec<String> {
        // Names that start with a dot are the system's private fonts.
        let mut all: Vec<String> =
            self.db.faces().filter_map(|f| f.families.first()).map(|f| f.0.clone()).filter(|n| !n.starts_with('.')).collect();
        all.sort_by_key(|n| n.to_lowercase());
        all.dedup();
        all
    }

    fn load(&self, face: &Face) -> Option<FontArc> {
        if let Some(f) = self.faces.lock().unwrap().get(face) {
            return Some(f.clone());
        }
        let id = self.db.query(&fontdb::Query {
            families: &[fontdb::Family::Name(&face.0)],
            weight: if face.1 { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL },
            style: if face.2 { fontdb::Style::Italic } else { fontdb::Style::Normal },
            ..Default::default()
        })?;
        let font = self.db.with_face_data(id, |d, i| FontVec::try_from_vec_and_index(d.to_vec(), i).ok())??;
        let font = FontArc::new(font);
        self.faces.lock().unwrap().insert(face.clone(), font.clone());
        Some(font)
    }

    /// The font for `t`, or the nearest thing this computer has.
    fn font(&self, t: &TextItem) -> Option<FontArc> {
        std::iter::once(t.font.as_str())
            .chain(FALLBACK)
            .find_map(|n| self.load(&(n.to_owned(), t.bold, t.italic)))
            .or_else(|| self.families().iter().find_map(|n| self.load(&(n.clone(), t.bold, t.italic))))
    }

    fn glyph(&self, t: &TextItem, font: &FontArc, ch: char) -> Glyph {
        let edge = if t.edge_size <= 0.0 { Edge::None } else { t.edge };
        let key = ((t.font.clone(), t.bold, t.italic), t.size.to_bits(), (edge as u8, t.edge_size.to_bits()), ch);
        if let Some(g) = self.glyphs.lock().unwrap().get(&key) {
            return g.clone();
        }
        let other = (font.glyph_id(ch).0 == 0 && !ch.is_whitespace())
            .then(|| FALLBACK.iter().filter_map(|n| self.load(&(n.to_string(), t.bold, t.italic))).find(|f| f.glyph_id(ch).0 != 0));
        let g = draw_glyph(other.flatten().as_ref().unwrap_or(font), ch, t.size, edge, t.edge_size);
        let mut cache = self.glyphs.lock().unwrap();
        if cache.len() > 2000 {
            cache.clear();
        }
        cache.insert(key, g.clone());
        g
    }
}

fn draw_glyph(font: &FontArc, ch: char, size: f32, edge: Edge, edge_size: f32) -> Glyph {
    let id = font.glyph_id(ch);
    let advance = font.as_scaled(size).h_advance(id);
    let empty = Glyph { ch, advance, x: 0, y: 0, w: 0, h: 0, fill: vec![], edge: vec![] };
    let Some(outline) = font.outline_glyph(id.with_scale(size)) else { return empty };
    let b = outline.px_bounds();
    // Room for the edge on every side; a shadow also falls down and to the right.
    let shift = if edge == Edge::Shadow { edge_size * 0.6 } else { 0.0 };
    let pad = if edge == Edge::None { 0 } else { (edge_size + shift).ceil() as i32 + 1 };
    let (gw, gh) = (b.width() as i32, b.height() as i32);
    let (w, h) = (gw + 2 * pad, gh + 2 * pad);
    if w <= 0 || h <= 0 || w > 1000 || h > 1000 {
        return empty;
    }
    let mut fill = vec![0u8; (w * h) as usize];
    outline.draw(|x, y, c| {
        let (x, y) = (x as i32 + pad, y as i32 + pad);
        if x < w && y < h {
            fill[(y * w + x) as usize] = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    });
    let edge = match edge {
        Edge::None => vec![],
        Edge::Outline => spread(&fill, w, h, edge_size, 0.0),
        Edge::Shadow => blur(&spread(&fill, w, h, 0.5, shift), w, h, (edge_size / 2.0).round() as i32),
    };
    Glyph { ch, advance, x: (b.min.x as i32 - pad) as i16, y: (b.min.y as i32 - pad) as i16, w: w as u16, h: h as u16, fill, edge }
}

/// Grow a shape by `radius` with a soft rim, moved down and right by `shift`.
fn spread(fill: &[u8], w: i32, h: i32, radius: f32, shift: f32) -> Vec<u8> {
    let reach = (radius + shift).ceil() as i32 + 1;
    let mut dots = vec![];
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let k = radius + 0.5 - (dx as f32 - shift).hypot(dy as f32 - shift);
            if k > 0.0 {
                dots.push((dx, dy, (k.min(1.0) * 256.0) as u32));
            }
        }
    }
    let mut out = vec![0u8; fill.len()];
    for y in 0..h {
        for x in 0..w {
            let v = fill[(y * w + x) as usize] as u32;
            if v == 0 {
                continue;
            }
            for &(dx, dy, k) in &dots {
                let (x, y) = (x + dx, y + dy);
                if (0..w).contains(&x) && (0..h).contains(&y) {
                    let o = &mut out[(y * w + x) as usize];
                    *o = (*o).max(((v * k) >> 8) as u8);
                }
            }
        }
    }
    out
}

fn blur(map: &[u8], w: i32, h: i32, radius: i32) -> Vec<u8> {
    let pass = |src: &[u8], along: i32, len: i32, across: i32, lines: i32| {
        let mut out = vec![0u8; src.len()];
        for l in 0..lines {
            for i in 0..len {
                let sum: u32 = (-radius..=radius)
                    .filter(|d| (0..len).contains(&(i + d)))
                    .map(|d| src[(l * across + (i + d) * along) as usize] as u32)
                    .sum();
                out[(l * across + i * along) as usize] = (sum / (2 * radius as u32 + 1)) as u8;
            }
        }
        out
    };
    pass(&pass(map, 1, w, w, h), w, h, 1, w)
}

/// The letters and place of one text. `None` when this computer has no usable font.
pub fn item(t: &TextItem, fonts: &Fonts) -> Option<Item> {
    let font = fonts.font(t)?;
    let scaled = font.as_scaled(t.size);
    let (kind, letters, lines) = match &t.content {
        Content::Text(s) => (LiveKind::Clock24, s.clone(), s.split('\n').count()),
        Content::Live(k) => (*k, live::charset(*k), 1),
    };
    let mut letters: Vec<char> = letters.chars().chain(t.prefix.chars()).filter(|c| !c.is_control()).collect();
    letters.sort_unstable();
    letters.dedup();
    let mut glyphs: Vec<Glyph> = letters.into_iter().map(|c| fonts.glyph(t, &font, c)).collect();
    if matches!(t.content, Content::Live(_)) {
        // Same width for every digit, so that a running clock does not wobble.
        let wide = glyphs.iter().filter(|g| g.ch.is_ascii_digit()).map(|g| g.advance).fold(0.0, f32::max);
        for g in glyphs.iter_mut().filter(|g| g.ch.is_ascii_digit()) {
            g.x += ((wide - g.advance) / 2.0).round() as i16;
            g.advance = wide;
        }
    }
    let line = scaled.height() + scaled.line_gap();
    let capital = font.outline_glyph(font.glyph_id('H').with_scale(t.size)).map_or(t.size * 0.7, |g| -g.px_bounds().min.y);
    Some(Item {
        kind,
        align: t.align,
        x: t.x,
        y: t.y + capital / 2.0 - (lines as f32 - 1.0) * line / 2.0,
        line,
        color: t.color,
        edge_color: t.edge_color,
        opacity: (t.opacity * 255.0).round() as u8,
        prefix: t.prefix.clone(),
        glyphs,
    })
}

fn words(t: &TextItem, sample: &Sample) -> String {
    let mut s = String::new();
    match &t.content {
        Content::Text(w) => s.push_str(w),
        Content::Live(k) => live::text(*k, sample, &mut s),
    }
    s
}

/// Left, top, right, bottom of a text on the screen, for clicking and dragging.
pub fn text_bounds(t: &TextItem, fonts: &Fonts, sample: &Sample) -> [f32; 4] {
    item(t, fonts).and_then(|i| i.bounds(&words(t, sample))).unwrap_or([t.x - 12.0, t.y - 12.0, t.x + 12.0, t.y + 12.0])
}

/// Fixed words become part of the picture; the player writes the live ones on top of that. Same order here.
fn draw_texts(look: &Look, fonts: &Fonts, sample: Option<&Sample>, img: &mut RgbaImage) {
    for live in [false, true] {
        for t in look.texts.iter().filter(|t| t.visible && matches!(t.content, Content::Live(_)) == live) {
            if (sample.is_some() || !live)
                && let Some(i) = item(t, fonts)
            {
                i.draw(&words(t, sample.unwrap_or(&Sample::default())), &mut Rgb(img));
            }
        }
    }
}

/// Everything, exactly as the cooler will show it at the moment `sample`.
pub fn render(look: &Look, clip: &Clip, frame: u32, fonts: &Fonts, sample: &Sample) -> image::ImageResult<RgbaImage> {
    let mut img = picture(&look.picture, clip, frame)?;
    draw_texts(look, fonts, Some(sample), &mut img);
    Ok(img)
}

// ---- finished pictures ---------------------------------------------------------------------------------------

/// Turn a picture for the sideways panel and bring it to 16 bit. The fixed dot pattern hides the colour steps
/// in gradients, and does not flicker because it is the same in every picture.
pub fn to_panel(img: &RgbaImage, out: &mut [u8]) {
    const DOTS: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    for (x, y, Rgba([r, g, b, _])) in img.enumerate_pixels() {
        let dot = DOTS[y as usize % 4][x as usize % 4] * 255 + 127;
        let level = |v: u8, top: u32| (v as u32 * top * 16 + dot) / (255 * 16);
        let v = (level(*r, 31) << 11 | level(*g, 63) << 5 | level(*b, 31)) as u16;
        let at = live::panel_offset(x as usize, y as usize);
        out[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
}

/// Back from a finished picture, for thumbnails and tests.
pub fn from_panel(frame: &[u8]) -> RgbaImage {
    RgbaImage::from_fn(WIDTH as u32, HEIGHT as u32, |x, y| {
        let at = live::panel_offset(x as usize, y as usize);
        let v = u16::from_le_bytes([frame[at], frame[at + 1]]) as u32;
        Rgba([((v >> 11) * 255 / 31) as u8, ((v >> 5 & 63) * 255 / 63) as u8, ((v & 31) * 255 / 31) as u8, 255])
    })
}

/// Make the reel. `progress` gets 0-1 and returns false to stop, which leaves the old reel in place.
pub fn bake(look: &Look, clip: &Clip, fonts: &Fonts, dest: &Path, progress: &dyn Fn(f32) -> bool) -> Result<u32, String> {
    let items: Vec<Item> =
        look.texts.iter().filter(|t| t.visible && matches!(t.content, Content::Live(_))).filter_map(|t| item(t, fonts)).collect();
    let still = clip.duration <= 0.0;
    let count = look.picture.frame_count(clip.duration);
    // Screens like this one fall back to their own logo when nothing arrives for 2-3 seconds.
    let frame_us = if still { 500_000 } else { (1_000_000 + look.picture.fps / 2) / look.picture.fps };
    let mut w = ReelWriter::create(dest, frame_us.max(33_334), count, &items, look.picture.in_games).map_err(|e| e.to_string())?;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16) as u32;
    let mut done = 0;
    while done < count {
        if !progress(done as f32 / count as f32) {
            return Err("Cancelled".into());
        }
        let batch = (count - done).min(threads);
        let ready: Vec<Result<Vec<u8>, String>> = std::thread::scope(|s| {
            let jobs: Vec<_> = (done..done + batch)
                .map(|i| {
                    s.spawn(move || {
                        let mut img = picture(&look.picture, clip, i).map_err(|e| e.to_string())?;
                        draw_texts(look, fonts, None, &mut img);
                        let mut out = vec![0; FRAME_BYTES];
                        to_panel(&img, &mut out);
                        Ok(out)
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("A picture could not be made".into()))).collect()
        });
        for frame in ready {
            w.push(&frame?).map_err(|e| e.to_string())?;
        }
        done += batch;
    }
    w.finish().map_err(|e| e.to_string())?;
    progress(1.0);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn halves() -> RgbaImage {
        RgbaImage::from_fn(640, 240, |x, _| if x < 320 { Rgba([255, 0, 0, 255]) } else { Rgba([0, 0, 255, 255]) })
    }

    #[test]
    fn fits_and_pans() {
        let px = |p: &Picture, x, y| compose(p, halves()).get_pixel(x, y).0;
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let mut p = Picture::default();
        assert_eq!((px(&p, 10, 100), px(&p, 310, 100)), (red, blue));
        p.pan_x = 1.0; // moved right: only the left half is left
        assert_eq!((px(&p, 0, 0), px(&p, 319, 239)), (red, red));
        p.mirror = true;
        assert_eq!(px(&p, 200, 100), blue);
        p = Picture { fit: Fit::Fit, background: [1, 2, 3], ..Default::default() };
        assert_eq!((px(&p, 5, 5), px(&p, 5, 120)), ([1, 2, 3, 255], red));
        p.pan_y = -1.0;
        assert_eq!(px(&p, 5, 0), red);
        p = Picture { fit: Fit::Stretch, turn: 1, ..Default::default() }; // clockwise: the left half goes up
        assert_eq!((px(&p, 160, 10), px(&p, 160, 230)), (red, blue));
    }

    #[test]
    fn flat_colours_stay_flat() {
        for v in [[0, 0, 0], [255, 255, 255]] {
            let img = RgbaImage::from_pixel(320, 240, Rgba([v[0], v[1], v[2], 255]));
            let mut out = vec![9; FRAME_BYTES];
            to_panel(&img, &mut out);
            assert!(out.iter().all(|b| *b == v[0]));
            assert_eq!(from_panel(&out), img);
        }
    }

    #[test]
    fn quarter_turn() {
        let mut img = RgbaImage::new(320, 240);
        img.put_pixel(319, 0, Rgba([255, 255, 255, 255]));
        let mut out = vec![0; FRAME_BYTES];
        to_panel(&img, &mut out);
        // The visible top right corner is the last pixel of the upright panel picture.
        assert_eq!(out[FRAME_BYTES - 2..], [255, 255]);
        assert_eq!(out.iter().filter(|b| **b > 0).count(), 2);
    }

    #[test]
    fn text_sits_on_its_anchor() {
        let fonts = Fonts::default();
        if fonts.families().is_empty() {
            return;
        }
        let mut t = TextItem { content: Content::Text("HHH".into()), edge: Edge::None, ..Default::default() };
        let b = text_bounds(&t, &fonts, &Sample::default());
        assert!(((b[0] + b[2]) / 2.0 - 160.0).abs() < 2.5 && ((b[1] + b[3]) / 2.0 - 120.0).abs() < 1.5, "{b:?}");
        t.content = Content::Live(LiveKind::Clock24);
        let at = |h, m| text_bounds(&t, &fonts, &Sample { hour: h, minute: m, ..Default::default() });
        assert!((at(11, 11)[2] - at(20, 48)[2]).abs() < 8.0);
        t.font = "No such font".into();
        assert!(item(&t, &fonts).is_some());
    }
}
