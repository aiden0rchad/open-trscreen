//! The reel: finished pictures in one file, written by the editor and played by the player.
//!
//! All numbers little-endian.
//! ```text
//! 0   8  "CSREEL01"
//! 8   4  number of pictures (at least 1)
//! 12  4  time per picture in microseconds
//! 16  4  number of live items
//! 20  4  1 to keep playing while a game fills the screen, otherwise 0
//! 24  8  where the first picture starts
//! 32  .. live items
//! ..  .. pictures, FRAME_BYTES each, to the end of the file
//! ```
//! The player runs as administrator and any program of the user can write this file, so the reader trusts nothing in it.
use crate::FRAME_BYTES;
use crate::live::{Align, Glyph, Item, LiveKind};
use std::fs::{self, File};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const MAGIC: &[u8; 8] = b"CSREEL01";
const MAX_HEAD: u64 = 8 << 20;
pub(crate) const MAX_FILE: u64 = 2 << 30;
const MAX_ITEMS: u32 = 8;
/// Reels up to this size are played from memory: reading the file was over a quarter of the player's work.
const IN_MEMORY: u64 = 32 << 20;
const FRAME_TIME: std::ops::RangeInclusive<u32> = 33_333..=1_000_000;

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// A file on its way: written under a name of its own, and in the old one's place only when it is complete.
/// Dropping it before that leaves everything as it was.
pub struct Draft {
    file: Option<File>,
    tmp: PathBuf,
    path: PathBuf,
}

/// What unfinished drafts end in, should the computer stop in the middle of one.
pub const DRAFT: &str = ".new";

/// Rename a finished file or folder. On Windows a virus scanner that is still reading it stands in the way,
/// so try for as many twentieths of a second.
pub fn rename(from: &Path, to: &Path, mut tries: u32) -> io::Result<()> {
    loop {
        tries -= 1;
        match fs::rename(from, to) {
            Err(e) if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied && tries > 0 => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            r => return r,
        }
    }
}

impl Draft {
    pub fn create(path: &Path) -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(format!(".{}-{}{DRAFT}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let tmp = PathBuf::from(tmp);
        Ok(Self { file: Some(File::create_new(&tmp)?), tmp, path: path.into() })
    }

    /// The player may still have the old file open: Rust opens files so that they can be replaced while in use,
    /// and its rename does that on Windows 10 and later.
    pub fn finish(mut self) -> io::Result<()> {
        let file = self.file.take().expect("open until here");
        let done = file.sync_all();
        drop(file);
        let done = done.and_then(|()| rename(&self.tmp, &self.path, 10));
        if done.is_err() {
            let _ = fs::remove_file(&self.tmp);
        }
        done
    }

    fn file(&mut self) -> &mut File {
        self.file.as_mut().expect("open until finished")
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        if self.file.take().is_some() {
            let _ = fs::remove_file(&self.tmp);
        }
    }
}

impl Write for Draft {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.file().write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file().flush()
    }
}

impl Seek for Draft {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file().seek(to)
    }
}

pub struct ReelWriter {
    out: BufWriter<Draft>,
    left: u32,
}

impl ReelWriter {
    pub fn create(path: &Path, frame_us: u32, frames: u32, items: &[Item], in_games: bool) -> io::Result<Self> {
        let mut head = Vec::new();
        for it in items {
            put_item(&mut head, it)?;
        }
        let first = 32 + head.len() as u64;
        if frames == 0
            || !FRAME_TIME.contains(&frame_us)
            || items.len() > MAX_ITEMS as usize
            || first > MAX_HEAD
            || first + frames as u64 * FRAME_BYTES as u64 > MAX_FILE
        {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "too much for the cooler screen"));
        }
        let mut out = BufWriter::with_capacity(1 << 20, Draft::create(path)?);
        out.write_all(MAGIC)?;
        for n in [frames, frame_us, items.len() as u32, in_games as u32] {
            out.write_all(&n.to_le_bytes())?;
        }
        out.write_all(&first.to_le_bytes())?;
        out.write_all(&head)?;
        Ok(Self { out, left: frames })
    }

    pub fn push(&mut self, frame: &[u8]) -> io::Result<()> {
        if frame.len() != FRAME_BYTES || self.left == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "wrong picture size or count"));
        }
        self.left -= 1;
        self.out.write_all(frame)
    }

    /// Put the finished file in place.
    pub fn finish(self) -> io::Result<()> {
        if self.left != 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "pictures missing"));
        }
        self.out.into_inner()?.finish()
    }
}

pub struct Reel {
    file: File,
    first: u64,
    pub frames: u32,
    pub frame_us: u32,
    pub items: Vec<Item>,
    /// Keep playing while a game fills the screen.
    pub in_games: bool,
    memory: Vec<u8>,
}

impl Reel {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut h = [0u8; 32];
        read_at(&file, &mut h, 0)?;
        let u32_at = |at: usize| u32::from_le_bytes(h[at..at + 4].try_into().unwrap());
        let (frames, frame_us, count) = (u32_at(8), u32_at(12), u32_at(16));
        let first = u64::from_le_bytes(h[24..32].try_into().unwrap());
        if &h[..8] != MAGIC {
            return Err(bad("not a reel"));
        }
        if len > MAX_FILE
            || frames == 0
            || !FRAME_TIME.contains(&frame_us)
            || count > MAX_ITEMS
            || !(32..=MAX_HEAD).contains(&first)
            || (frames as u64).checked_mul(FRAME_BYTES as u64).and_then(|n| n.checked_add(first)) != Some(len)
        {
            return Err(bad("damaged reel"));
        }
        let mut head = vec![0u8; first as usize - 32];
        read_at(&file, &mut head, 32)?;
        let mut r = Reader(&head);
        let items = (0..count).map(|_| get_item(&mut r)).collect::<Option<Vec<_>>>().ok_or_else(|| bad("damaged live text"))?;
        Ok(Self { file, first, frames, frame_us, items, in_games: u32_at(20) == 1, memory: Vec::new() })
    }

    /// Bring a short reel into memory. A long one stays in its file.
    pub fn load(&mut self) -> io::Result<()> {
        let size = self.frames as u64 * FRAME_BYTES as u64;
        if size <= IN_MEMORY {
            let mut all = vec![0; size as usize];
            read_at(&self.file, &mut all, self.first)?;
            self.memory = all;
        }
        Ok(())
    }

    /// Give the memory back. The pictures then come from the file again.
    pub fn unload(&mut self) {
        self.memory = Vec::new();
    }

    /// A picture of a reel that is in memory.
    pub fn in_memory(&self, i: u32) -> Option<&[u8]> {
        self.memory.chunks_exact(FRAME_BYTES).nth(i as usize)
    }

    pub fn read_frame(&self, i: u32, into: &mut [u8]) -> io::Result<()> {
        if i >= self.frames || into.len() != FRAME_BYTES {
            return Err(bad("no such picture"));
        }
        if let Some(picture) = self.in_memory(i) {
            into.copy_from_slice(picture);
            return Ok(());
        }
        read_at(&self.file, into, self.first + i as u64 * FRAME_BYTES as u64)
    }
}

// Plain reads, not a memory map: if someone cuts the file short, a read gives an error where a map would crash us.
pub(crate) fn read_at(f: &File, mut buf: &mut [u8], mut at: u64) -> io::Result<()> {
    while !buf.is_empty() {
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(f, buf, at)?;
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::read_at(f, buf, at)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf = &mut buf[n..];
        at += n as u64;
    }
    Ok(())
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }
    fn f32(&mut self) -> Option<f32> {
        // Keeps later sums finite and well inside i32.
        self.array().map(f32::from_le_bytes).filter(|v| v.is_finite() && v.abs() <= 100_000.0)
    }
}

fn put_item(o: &mut Vec<u8>, it: &Item) -> io::Result<()> {
    let small = |n: usize| u16::try_from(n).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "text too large"));
    o.extend((it.kind as u16).to_le_bytes());
    o.extend([it.align as u8, it.opacity]);
    o.extend(it.color);
    o.extend(it.edge_color);
    for v in [it.x, it.y, it.line] {
        o.extend(v.to_le_bytes());
    }
    o.extend(small(it.prefix.len())?.to_le_bytes());
    o.extend(it.prefix.as_bytes());
    o.extend(small(it.glyphs.len())?.to_le_bytes());
    for g in &it.glyphs {
        o.extend((g.ch as u32).to_le_bytes());
        o.extend(g.advance.to_le_bytes());
        o.extend(g.x.to_le_bytes());
        o.extend(g.y.to_le_bytes());
        o.extend(g.w.to_le_bytes());
        o.extend(g.h.to_le_bytes());
        o.push(!g.edge.is_empty() as u8);
        o.extend(&g.fill);
        o.extend(&g.edge);
    }
    Ok(())
}

fn get_item(r: &mut Reader) -> Option<Item> {
    let kind = LiveKind::from_number(r.u16()?)?;
    let [align, opacity] = r.array()?;
    let align = [Align::Left, Align::Center, Align::Right].into_iter().find(|a| *a as u8 == align)?;
    let (color, edge_color) = (r.array()?, r.array()?);
    let (x, y, line) = (r.f32()?, r.f32()?, r.f32()?);
    let n = r.u16()?;
    let prefix = std::str::from_utf8(r.take(n.into())?).ok()?.to_owned();
    if prefix.chars().count() > 32 {
        return None;
    }
    let n = r.u16()?;
    if n > 512 {
        return None;
    }
    let mut glyphs = Vec::new();
    for _ in 0..n {
        let ch = char::from_u32(u32::from_le_bytes(r.array()?))?;
        let advance = r.f32()?;
        let (x, y) = (i16::from_le_bytes(r.array()?), i16::from_le_bytes(r.array()?));
        let (w, h) = (r.u16()?, r.u16()?);
        let [edge] = r.array()?;
        let size = w as usize * h as usize;
        let fill = r.take(size)?.to_vec();
        let edge = if edge != 0 { r.take(size)?.to_vec() } else { Vec::new() };
        glyphs.push(Glyph { ch, advance, x, y, w, h, fill, edge });
    }
    Some(Item { kind, align, x, y, line, color, edge_color, opacity, prefix, glyphs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::tests::item;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cs-reel-{}-{name}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d.join("a.reel")
    }

    fn files(p: &Path) -> usize {
        fs::read_dir(p.parent().unwrap()).unwrap().count()
    }

    fn write(p: &Path, items: &[Item]) {
        let mut w = ReelWriter::create(p, 66_667, 3, items, true).unwrap();
        for i in 0..3 {
            w.push(&vec![i; FRAME_BYTES]).unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn round_trip_and_replace_while_open() {
        let p = temp("round");
        let mut it = item(LiveKind::Clock24);
        it.glyphs[0].edge = vec![7; 40];
        write(&p, std::slice::from_ref(&it));
        let mut r = Reel::open(&p).unwrap();
        r.load().unwrap();
        assert!(r.in_games);
        assert_eq!((r.frames, r.frame_us, r.items.as_slice()), (3, 66_667, [it].as_slice()));
        write(&p, &[]);
        let mut f = vec![0; FRAME_BYTES];
        r.read_frame(2, &mut f).unwrap();
        assert!(f.iter().all(|b| *b == 2));
        assert!(r.in_memory(2) == Some(&f[..]) && r.in_memory(3).is_none());
        assert!(r.read_frame(3, &mut f).is_err());
        assert!(Reel::open(&p).unwrap().items.is_empty());
        assert_eq!(files(&p), 1);
    }

    #[test]
    fn two_writers_at_once_do_not_mix() {
        let p = temp("both");
        let mut a = ReelWriter::create(&p, 66_667, 2, &[], false).unwrap();
        let mut b = ReelWriter::create(&p, 66_667, 3, &[], false).unwrap();
        for _ in 0..2 {
            a.push(&vec![1; FRAME_BYTES]).unwrap();
            b.push(&vec![2; FRAME_BYTES]).unwrap();
        }
        a.finish().unwrap();
        assert_eq!(Reel::open(&p).unwrap().frames, 2);
        b.push(&vec![2; FRAME_BYTES]).unwrap();
        b.finish().unwrap();
        let r = Reel::open(&p).unwrap();
        let mut f = vec![0; FRAME_BYTES];
        r.read_frame(0, &mut f).unwrap();
        assert!(r.frames == 3 && f.iter().all(|b| *b == 2));
        assert_eq!(files(&p), 1);
    }

    #[test]
    fn unfinished_leaves_nothing() {
        let p = temp("drop");
        ReelWriter::create(&p, 66_667, 3, &[], false).unwrap().push(&vec![0; FRAME_BYTES]).unwrap();
        assert_eq!(files(&p), 0);
        assert!(ReelWriter::create(&p, 66_667, 0, &[], false).is_err());
        assert!(ReelWriter::create(&p, 66_667, u32::MAX, &[], false).is_err());
    }

    /// Damage every byte of the head, and cut the file at many places: errors are fine, panics are not.
    #[test]
    fn hostile_files() {
        let p = temp("hostile");
        let mut it = item(LiveKind::CpuLoad);
        it.glyphs.truncate(3);
        write(&p, &[it]);
        let good = fs::read(&p).unwrap();
        let head = good.len() - 3 * FRAME_BYTES;
        let q = p.with_file_name("b.reel");
        let mut frame = vec![0; FRAME_BYTES];
        for at in 0..head {
            for v in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut b = good.clone();
                b[at] = v;
                fs::write(&q, &b).unwrap();
                if let Ok(r) = Reel::open(&q) {
                    let _ = r.read_frame(0, &mut frame);
                    for it in &r.items {
                        it.draw("37%", &mut crate::live::Panel(&mut frame));
                    }
                }
            }
        }
        for cut in (0..head + 9).chain([good.len() - 1]) {
            fs::write(&q, &good[..cut]).unwrap();
            assert!(Reel::open(&q).is_err());
        }
    }
}
