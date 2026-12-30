//! Text that changes while the player runs (clock, date, load, temperature).
//! The editor prepares every letter as a small bitmap, so the player needs no font code at all.
use crate::{HEIGHT, WIDTH};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "edit", derive(serde::Serialize, serde::Deserialize))]
#[repr(u16)]
pub enum LiveKind {
    Clock24 = 1,
    Clock24Seconds = 2,
    Clock12 = 3,
    Clock12Seconds = 4,
    DateShort = 5,
    DateLong = 6,
    DateNumeric = 7,
    CpuLoad = 8,
    MemoryLoad = 9,
    GpuLoad = 10,
    GpuTemp = 11,
    GpuTempF = 12,
}

impl LiveKind {
    pub const ALL: [LiveKind; 12] = [
        Self::Clock24,
        Self::Clock24Seconds,
        Self::Clock12,
        Self::Clock12Seconds,
        Self::DateShort,
        Self::DateLong,
        Self::DateNumeric,
        Self::CpuLoad,
        Self::MemoryLoad,
        Self::GpuLoad,
        Self::GpuTemp,
        Self::GpuTempF,
    ];
    pub fn from_number(n: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|k| *k as u16 == n)
    }
    pub fn needs_gpu(self) -> bool {
        matches!(self, Self::GpuLoad | Self::GpuTemp | Self::GpuTempF)
    }
}

/// What the clock and the sensors say right now. `None` = no reading, shown as `--`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sample {
    pub year: u16,
    pub month: u8,   // 1-12
    pub day: u8,     // 1-31
    pub weekday: u8, // 0 = Sunday
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub cpu: Option<u8>,
    pub memory: Option<u8>,
    pub gpu: Option<u8>,
    pub gpu_temp: Option<u8>, // Celsius
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Write the words for `kind` into `out`, reusing its memory.
pub fn text(kind: LiveKind, s: &Sample, out: &mut String) {
    out.clear();
    let day = DAYS[s.weekday as usize % 7];
    let month = MONTHS[(s.month.max(1) as usize - 1) % 12];
    let (h12, half) = ((s.hour + 11) % 12 + 1, if s.hour < 12 { "AM" } else { "PM" });
    let reading = |out: &mut String, v: Option<u32>, unit: &str| match v {
        Some(v) => write!(out, "{v}{unit}"),
        None => write!(out, "--{unit}"),
    };
    // Writing into a String cannot fail.
    let _ = match kind {
        LiveKind::Clock24 => write!(out, "{:02}:{:02}", s.hour, s.minute),
        LiveKind::Clock24Seconds => write!(out, "{:02}:{:02}:{:02}", s.hour, s.minute, s.second),
        LiveKind::Clock12 => write!(out, "{h12}:{:02} {half}", s.minute),
        LiveKind::Clock12Seconds => write!(out, "{h12}:{:02}:{:02} {half}", s.minute, s.second),
        LiveKind::DateShort => write!(out, "{} {} {}", &day[..3], s.day, &month[..3]),
        LiveKind::DateLong => write!(out, "{day} {} {month}", s.day),
        LiveKind::DateNumeric => write!(out, "{:04}-{:02}-{:02}", s.year, s.month, s.day),
        LiveKind::CpuLoad => reading(out, s.cpu.map(u32::from), "%"),
        LiveKind::MemoryLoad => reading(out, s.memory.map(u32::from), "%"),
        LiveKind::GpuLoad => reading(out, s.gpu.map(u32::from), "%"),
        LiveKind::GpuTemp => reading(out, s.gpu_temp.map(u32::from), "°C"),
        LiveKind::GpuTempF => reading(out, s.gpu_temp.map(|c| (c as u32 * 9 + 2) / 5 + 32), "°F"),
    };
}

/// Every letter this kind can ever need.
pub fn charset(kind: LiveKind) -> String {
    let words = match kind {
        LiveKind::Clock24 | LiveKind::Clock24Seconds => ":".into(),
        LiveKind::Clock12 | LiveKind::Clock12Seconds => ": AMP".into(),
        LiveKind::DateShort | LiveKind::DateLong => format!(" {}{}", DAYS.concat(), MONTHS.concat()),
        LiveKind::DateNumeric => "-".into(),
        LiveKind::CpuLoad | LiveKind::MemoryLoad | LiveKind::GpuLoad => "-%".into(),
        LiveKind::GpuTemp => "-°C".into(),
        LiveKind::GpuTempF => "-°F".into(),
    };
    let mut all: Vec<char> = "0123456789".chars().chain(words.chars()).collect();
    all.sort_unstable();
    all.dedup();
    all.into_iter().collect()
}

/// One letter. `fill` and `edge` are coverage (0-255), `w` x `h`; `edge` is drawn first and may be empty.
#[derive(Clone, PartialEq, Debug)]
pub struct Glyph {
    pub ch: char,
    pub advance: f32,
    pub x: i16, // from the pen to the left side of the bitmap
    pub y: i16, // from the baseline to its top
    pub w: u16,
    pub h: u16,
    pub fill: Vec<u8>,
    pub edge: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "edit", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum Align {
    Left = 0,
    #[default]
    Center = 1,
    Right = 2,
}

/// A run of ready-made letters with a place and colours. The editor uses the same type for fixed text,
/// so both kinds look exactly alike.
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub kind: LiveKind, // ignored for fixed text
    pub align: Align,
    pub x: f32, // anchor, in 320x240
    pub y: f32, // baseline of the first line
    pub line: f32,
    pub color: [u8; 3],
    pub edge_color: [u8; 3],
    pub opacity: u8,
    pub prefix: String,
    pub glyphs: Vec<Glyph>,
}

/// Something that can take a coloured dot. `x`, `y` are always as people see the screen, inside 320x240.
pub trait Canvas {
    fn blend(&mut self, x: usize, y: usize, color: [u8; 3], alpha: u8);
}

/// A finished panel picture: a quarter turn clockwise and 16 bit.
pub struct Panel<'a>(pub &'a mut [u8]);

/// Where the visible point (x, y) sits in a finished picture, in bytes.
pub fn panel_offset(x: usize, y: usize) -> usize {
    (x * HEIGHT + (HEIGHT - 1 - y)) * 2
}

#[inline]
fn mix(old: u16, c: [u8; 3], alpha: u8) -> u16 {
    let c = c.map(i32::from);
    if alpha == 255 {
        return (c[0] >> 3 << 11 | c[1] >> 2 << 5 | c[2] >> 3) as u16;
    }
    let (old, a) = (old as i32, alpha as i32);
    let mix = |old: i32, new: i32| old + ((new - old) * a + if new >= old { 127 } else { -127 }) / 255;
    (mix(old >> 11, c[0] >> 3) << 11 | mix(old >> 5 & 63, c[1] >> 2) << 5 | mix(old & 31, c[2] >> 3)) as u16
}

impl Canvas for Panel<'_> {
    fn blend(&mut self, x: usize, y: usize, c: [u8; 3], alpha: u8) {
        let at = panel_offset(x, y);
        let old = u16::from_le_bytes([self.0[at], self.0[at + 1]]);
        self.0[at..at + 2].copy_from_slice(&mix(old, c, alpha).to_le_bytes());
    }
}

struct Dot {
    at: u32, // place in the finished picture, in bytes
    color: [u8; 3],
    alpha: u8,
}

/// Letters worked out once and then put on many pictures, which is much less work than drawing them each time.
#[derive(Default)]
pub struct Stencil(Vec<Dot>);

impl Canvas for Stencil {
    fn blend(&mut self, x: usize, y: usize, color: [u8; 3], alpha: u8) {
        self.0.push(Dot { at: panel_offset(x, y) as u32, color, alpha });
    }
}

impl Stencil {
    pub fn set<'a>(&mut self, texts: impl Iterator<Item = (&'a Item, &'a String)>) {
        self.0.clear();
        for (item, text) in texts {
            item.draw(text, self);
        }
        // In the order of the picture, and without dots that end up under a solid one.
        self.0.sort_by_key(|d| d.at);
        let mut solid = u32::MAX;
        self.0.reverse();
        self.0.retain(|d| {
            let seen = d.at != solid;
            if seen && d.alpha == 255 {
                solid = d.at;
            }
            seen
        });
        self.0.reverse();
    }

    pub fn put(&self, frame: &mut [u8]) {
        for d in &self.0 {
            let at = d.at as usize;
            let dot: &mut [u8; 2] = (&mut frame[at..at + 2]).try_into().unwrap();
            let old = if d.alpha == 255 { 0 } else { u16::from_le_bytes(*dot) };
            *dot = mix(old, d.color, d.alpha).to_le_bytes();
        }
    }
}

impl Item {
    fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs.iter().find(|g| g.ch == c)
    }

    fn width(&self, line: &mut dyn Iterator<Item = char>) -> f32 {
        line.filter_map(|c| self.glyph(c)).map(|g| g.advance).sum()
    }

    /// Call `f` with every letter and the place of its bitmap.
    fn layout(&self, words: &str, mut f: impl FnMut(&Glyph, i32, i32)) {
        // The label belongs to the first line only.
        let mut prefix = self.prefix.as_str();
        for (n, line) in words.split('\n').enumerate() {
            let width = self.width(&mut prefix.chars().chain(line.chars()));
            let mut pen = self.x
                - match self.align {
                    Align::Left => 0.0,
                    Align::Center => width / 2.0,
                    Align::Right => width,
                };
            let base = (self.y + n as f32 * self.line).round() as i32;
            for g in prefix.chars().chain(line.chars()).filter_map(|c| self.glyph(c)) {
                f(g, pen.round() as i32 + g.x as i32, base + g.y as i32);
                pen += g.advance;
            }
            prefix = "";
        }
    }

    pub fn draw(&self, words: &str, canvas: &mut impl Canvas) {
        // All edges first, so that an outline never covers the letter beside it.
        for edge in [true, false] {
            let color = if edge { self.edge_color } else { self.color };
            self.layout(words, |g, left, top| {
                let map = if edge { &g.edge } else { &g.fill };
                for (row, line) in map.chunks_exact(g.w.max(1) as usize).enumerate() {
                    let y = top + row as i32;
                    if !(0..HEIGHT as i32).contains(&y) {
                        continue;
                    }
                    for (col, &cover) in line.iter().enumerate() {
                        let x = left + col as i32;
                        if cover > 0 && (0..WIDTH as i32).contains(&x) {
                            let a = (cover as u32 * self.opacity as u32 + 127) / 255;
                            canvas.blend(x as usize, y as usize, color, a as u8);
                        }
                    }
                }
            });
        }
    }

    /// Left, top, right, bottom of the drawn letters.
    pub fn bounds(&self, words: &str) -> Option<[f32; 4]> {
        let mut b: Option<[f32; 4]> = None;
        self.layout(words, |g, x, y| {
            if g.w == 0 || g.h == 0 {
                return;
            }
            let r = [x as f32, y as f32, (x + g.w as i32) as f32, (y + g.h as i32) as f32];
            b = Some(match b {
                None => r,
                Some(o) => [o[0].min(r[0]), o[1].min(r[1]), o[2].max(r[2]), o[3].max(r[3])],
            });
        });
        b
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn item(kind: LiveKind) -> Item {
        let glyphs = charset(kind)
            .chars()
            .chain("CPU ".chars())
            .map(|ch| Glyph { ch, advance: 6.0, x: 0, y: -8, w: 5, h: 8, fill: vec![255; 40], edge: vec![] })
            .collect();
        Item {
            kind,
            align: Align::Center,
            x: 160.0,
            y: 120.0,
            line: 10.0,
            color: [255, 0, 0],
            edge_color: [0; 3],
            opacity: 255,
            prefix: "CPU ".into(),
            glyphs,
        }
    }

    #[test]
    fn words() {
        let s = Sample {
            year: 2026,
            month: 12,
            day: 25,
            weekday: 5,
            hour: 21,
            minute: 7,
            second: 3,
            cpu: Some(37),
            gpu_temp: Some(61),
            ..Default::default()
        };
        let mut t = String::new();
        let want = [
            "21:07",
            "21:07:03",
            "9:07 PM",
            "9:07:03 PM",
            "Fri 25 Dec",
            "Friday 25 December",
            "2026-12-25",
            "37%",
            "--%",
            "--%",
            "61°C",
            "142°F",
        ];
        for (k, w) in LiveKind::ALL.into_iter().zip(want) {
            text(k, &s, &mut t);
            assert_eq!(t, w);
        }
        text(LiveKind::Clock12, &Sample::default(), &mut t);
        assert_eq!(t, "12:00 AM");
    }

    #[test]
    fn charset_covers_every_moment() {
        let mut t = String::new();
        for k in LiveKind::ALL {
            let set = charset(k);
            for n in 0..=255u16 {
                let v = Some(n as u8);
                let s = Sample {
                    year: 2000 + n,
                    month: (n % 12 + 1) as u8,
                    day: (n % 31 + 1) as u8,
                    weekday: (n % 7) as u8,
                    hour: (n % 24) as u8,
                    minute: (n % 60) as u8,
                    second: (n % 60) as u8,
                    cpu: v,
                    memory: v,
                    gpu: None,
                    gpu_temp: v,
                };
                text(k, &s, &mut t);
                assert!(t.chars().all(|c| set.contains(c)), "{k:?} {t}");
            }
        }
    }

    #[test]
    fn drawing_is_clipped_and_turned() {
        let mut it = item(LiveKind::CpuLoad);
        let mut frame = vec![0u8; crate::FRAME_BYTES];
        for (x, y) in [(-40.0, -40.0), (319.0, 239.0), (0.0, 0.0), (1e9, -1e9)] {
            (it.x, it.y) = (x, y);
            it.draw("37%", &mut Panel(&mut frame));
        }
        frame.fill(0);
        (it.x, it.y, it.align) = (10.0, 28.0, Align::Left);
        it.prefix.clear();
        it.draw("1", &mut Panel(&mut frame));
        // Visible (10, 20) is column 239-20, row 10 of the upright panel picture.
        assert_eq!(&frame[(10 * 240 + 219) * 2..][..2], &0xF800u16.to_le_bytes());
        assert_eq!(frame.iter().filter(|b| **b != 0).count(), 40);
        assert_eq!(it.bounds("1"), Some([10.0, 20.0, 15.0, 28.0]));
    }

    /// Two overlapping texts with outlines, half transparent and solid: the same dots either way.
    #[test]
    fn a_stencil_looks_like_drawing() {
        let mut a = item(LiveKind::CpuLoad);
        for (i, g) in a.glyphs.iter_mut().enumerate() {
            g.fill = (0..40).map(|n| if n % 3 == 0 { 255 } else { (n * 6 + i) as u8 }).collect();
            g.edge = (0..40).map(|n| if n % 4 == 0 { 255 } else { (n * 5) as u8 }).collect();
        }
        let b = Item { x: 163.0, y: 117.0, color: [9, 200, 77], opacity: 140, ..a.clone() };
        let c = Item { x: 170.0, y: 121.0, edge_color: [250, 1, 128], ..a.clone() };
        let (items, texts) = ([a, b, c], ["37%", "8%", "--%"].map(String::from));
        let mut drawn: Vec<u8> = (0..crate::FRAME_BYTES).map(|i| (i * 7 / 3) as u8).collect();
        let mut stamped = drawn.clone();
        let mut stencil = Stencil::default();
        stencil.set(items.iter().zip(&texts));
        stencil.put(&mut stamped);
        for (i, t) in items.iter().zip(&texts) {
            i.draw(t, &mut Panel(&mut drawn));
        }
        assert!(drawn == stamped);
        stencil.set([].into_iter());
        stencil.put(&mut stamped);
        assert!(drawn == stamped);
    }
}
