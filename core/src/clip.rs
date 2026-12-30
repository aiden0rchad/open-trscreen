//! A clip the editor can jump around in: one JPEG per picture, with the time each one starts.
//! `import` makes it from almost any file, so a look keeps working when the original is moved or deleted.
//!
//! CSCLIP01: magic[8], width:u32, height:u32, duration:f64 (0 = still),
//! count:u32, reserved:u32, index_offset:u64; JPEG bytes; index entries
//! (start:f64, offset:u64, length:u32). Limits: 2 GiB, 108000 frames,
//! 16 MiB/JPEG, 16 million decoded pixels. Positioned reads allow shared decoding.
use crate::reel::{Draft, MAX_FILE, read_at};
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, RgbaImage};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

fn bad() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "damaged file")
}
const MAX_JPEG: usize = 16 * 1024 * 1024;
const MAX_FRAMES: usize = 108_000;
const MAX_PIXELS: u64 = 16 * 1024 * 1024;
/// One picture may be as large as the largest phone cameras make them.
const MAX_STILL: u64 = 210_000_000;
/// Pictures are kept at 640 on the short side: enough to zoom in on a screen of 320x240.
const SHORT: f64 = 640.;
const LONG: f64 = 8192.;

#[derive(Debug)]
pub struct ImportError {
    pub message: String,
    pub detail: String,
    pub cancelled: bool,
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ImportError {}

impl From<io::Error> for ImportError {
    fn from(e: io::Error) -> Self {
        Self { message: "This file could not be read".into(), detail: e.to_string(), cancelled: false }
    }
}

impl From<image::ImageError> for ImportError {
    fn from(e: image::ImageError) -> Self {
        Self { message: "This picture could not be read".into(), detail: e.to_string(), cancelled: false }
    }
}

fn cancel() -> ImportError {
    ImportError { message: "Cancelled".into(), detail: String::new(), cancelled: true }
}

fn failure(message: &str, detail: impl Into<String>) -> ImportError {
    ImportError { message: message.into(), detail: detail.into(), cancelled: false }
}

#[derive(Clone, Copy, Debug)]
pub struct ImportOptions {
    pub start: f64,
    pub max_seconds: f64,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self { start: 0., max_seconds: 30. }
    }
}

#[derive(Clone, Debug)]
pub struct ImportInfo {
    pub width: u32,
    pub height: u32,
    pub seconds: f64,
    pub frames: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub seconds: Option<f64>,
    pub width: u32,
    pub height: u32,
    pub is_video: bool,
    pub fps: Option<f64>,
}

#[derive(Clone, Copy)]
struct Entry {
    start: f64,
    offset: u64,
    len: u32,
}

pub struct Clip {
    file: File,
    entries: Vec<Entry>,
    pub width: u32,
    pub height: u32,
    pub duration: f64,
}

impl Clip {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        if !(40..=MAX_FILE).contains(&len) {
            return Err(bad());
        }
        let mut h = [0; 40];
        file.read_exact(&mut h)?;
        if &h[..8] != b"CSCLIP01" {
            return Err(bad());
        }
        let u32at = |n| u32::from_le_bytes(h[n..n + 4].try_into().expect("fixed header"));
        let width = u32at(8);
        let height = u32at(12);
        dimensions(width, height)?;
        let duration = f64::from_le_bytes(h[16..24].try_into().map_err(|_| bad())?);
        let count = u32at(24) as usize;
        let offset = u64::from_le_bytes(h[32..40].try_into().map_err(|_| bad())?);
        if count == 0
            || count > MAX_FRAMES
            || !duration.is_finite()
            || !(0. ..=86400.).contains(&duration)
            || offset < 40
            || offset.checked_add((count as u64).checked_mul(20).ok_or_else(bad)?) != Some(len)
        {
            return Err(bad());
        }
        file.seek(SeekFrom::Start(offset))?;
        let mut entries = Vec::with_capacity(count);
        let mut end = 40;
        let mut last = -1.;
        for _ in 0..count {
            let mut b = [0; 20];
            file.read_exact(&mut b)?;
            let start = f64::from_le_bytes(b[..8].try_into().map_err(|_| bad())?);
            let at = u64::from_le_bytes(b[8..16].try_into().map_err(|_| bad())?);
            let size = u32::from_le_bytes(b[16..].try_into().map_err(|_| bad())?);
            if !start.is_finite()
                || start < 0.
                || start <= last
                || (duration > 0. && start >= duration)
                || at != end
                || size == 0
                || size as usize > MAX_JPEG
            {
                return Err(bad());
            }
            end = at.checked_add(u64::from(size)).filter(|&n| n <= offset).ok_or_else(bad)?;
            entries.push(Entry { start, offset: at, len: size });
            last = start;
        }
        if end != offset || entries[0].start != 0. || (duration == 0. && count != 1) {
            return Err(bad());
        }
        Ok(Self { file, entries, width, height, duration })
    }
    pub fn frame_count(&self) -> usize {
        self.entries.len()
    }
    pub fn frame_at(&self, seconds: f64) -> usize {
        self.entries.partition_point(|e| e.start <= seconds.max(0.)).saturating_sub(1)
    }
    pub fn decode(&self, index: usize) -> image::ImageResult<RgbaImage> {
        let e = self.entries.get(index).ok_or_else(bad)?;
        let mut b = vec![0; e.len as usize];
        read_at(&self.file, &mut b, e.offset)?;
        let img = decode_image(&b, ImageFormat::Jpeg)?.to_rgba8();
        if img.dimensions() != (self.width, self.height) {
            return Err(bad().into());
        }
        Ok(img)
    }
}

fn dimensions(w: u32, h: u32) -> io::Result<()> {
    if w == 0 || h == 0 || w > 8192 || h > 8192 || u64::from(w).checked_mul(u64::from(h)).is_none_or(|n| n > MAX_PIXELS) {
        Err(bad())
    } else {
        Ok(())
    }
}

fn limits() -> image::Limits {
    let mut l = image::Limits::default();
    l.max_image_width = Some(8192);
    l.max_image_height = Some(8192);
    l.max_alloc = Some(128 * 1024 * 1024);
    l
}

fn decode_image(b: &[u8], format: ImageFormat) -> image::ImageResult<image::DynamicImage> {
    let mut r = image::ImageReader::with_format(io::Cursor::new(b), format);
    r.limits(limits());
    let decoder = r.into_decoder()?;
    let (w, h) = decoder.dimensions();
    dimensions(w, h)?;
    image::DynamicImage::from_decoder(decoder)
}

/// A single picture, made small before anything else because it may be huge.
fn still(mut d: impl ImageDecoder) -> Result<RgbaImage, ImportError> {
    let (w, h) = d.dimensions();
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_STILL {
        return Err(failure("This picture is too large", format!("{w}x{h}; up to 210 million pixels are possible")));
    }
    let mut l = image::Limits::no_limits();
    l.max_alloc = Some(1 << 30);
    d.set_limits(l)?;
    let turned = d.orientation()?;
    let img = DynamicImage::from_decoder(d)?;
    let mut img = if img.color().has_alpha() {
        let mut img = img.into_rgba8();
        on_black(&mut img);
        shrink(DynamicImage::ImageRgba8(img))
    } else {
        shrink(img)
    };
    // Phones store every photo the same way up and note how they were held.
    img.apply_orientation(turned);
    Ok(img.into_rgba8())
}

fn on_black(img: &mut RgbaImage) {
    for p in img.pixels_mut().filter(|p| p[3] != 255) {
        for c in 0..3 {
            p[c] = ((u16::from(p[c]) * u16::from(p[3]) + 127) / 255) as u8;
        }
        p[3] = 255;
    }
}

fn shrink(img: DynamicImage) -> DynamicImage {
    let (w, h) = scaled_size(img.width(), img.height());
    if (w, h) == (img.width(), img.height()) { img } else { img.resize_exact(w, h, image::imageops::FilterType::Triangle) }
}

struct Writer {
    file: Draft,
    entries: Vec<Entry>,
    width: u32,
    height: u32,
}

impl Writer {
    fn new(path: &Path) -> io::Result<Self> {
        let mut file = Draft::create(path)?;
        file.write_all(&[0; 40])?;
        Ok(Self { file, entries: Vec::new(), width: 0, height: 0 })
    }
    fn push(&mut self, start: f64, jpeg: &[u8]) -> Result<(), ImportError> {
        if jpeg.len() > MAX_JPEG || self.entries.len() >= MAX_FRAMES {
            return Err(bad().into());
        }
        let decoder = image::codecs::jpeg::JpegDecoder::new(io::Cursor::new(jpeg))?;
        let (w, h) = decoder.dimensions();
        dimensions(w, h)?;
        if self.entries.is_empty() {
            self.width = w;
            self.height = h;
        } else if (w, h) != (self.width, self.height) {
            return Err(failure("The pictures have different sizes", "Inconsistent frame dimensions"));
        }
        let f = &mut self.file;
        let offset = f.stream_position()?;
        if offset
            .checked_add(jpeg.len() as u64)
            .and_then(|n| n.checked_add((self.entries.len() as u64 + 1) * 20))
            .is_none_or(|n| n > MAX_FILE)
        {
            return Err(bad().into());
        }
        f.write_all(jpeg)?;
        self.entries.push(Entry { start, offset, len: jpeg.len() as u32 });
        Ok(())
    }
    fn image(&mut self, start: f64, mut img: RgbaImage) -> Result<(), ImportError> {
        on_black(&mut img);
        let img = shrink(DynamicImage::ImageRgba8(img));
        let mut b = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 92).encode_image(&img)?;
        self.push(start, &b)
    }
    fn finish(mut self, duration: f64) -> Result<ImportInfo, ImportError> {
        if self.entries.is_empty() {
            return Err(failure("This file has no video in it", "No frames were decoded"));
        }
        let f = &mut self.file;
        let at = f.stream_position()?;
        for e in &self.entries {
            f.write_all(&e.start.to_le_bytes())?;
            f.write_all(&e.offset.to_le_bytes())?;
            f.write_all(&e.len.to_le_bytes())?;
        }
        f.seek(SeekFrom::Start(0))?;
        f.write_all(b"CSCLIP01")?;
        f.write_all(&self.width.to_le_bytes())?;
        f.write_all(&self.height.to_le_bytes())?;
        f.write_all(&duration.to_le_bytes())?;
        f.write_all(&(self.entries.len() as u32).to_le_bytes())?;
        f.write_all(&0u32.to_le_bytes())?;
        f.write_all(&at.to_le_bytes())?;
        self.file.finish()?;
        Ok(ImportInfo { width: self.width, height: self.height, seconds: duration, frames: self.entries.len() })
    }
}

fn scaled_size(w: u32, h: u32) -> (u32, u32) {
    let s = (SHORT / w.min(h) as f64).min(LONG / w.max(h) as f64).min(1.);
    (((w as f64 * s) as u32 / 2 * 2).max(1), ((h as f64 * s) as u32 / 2 * 2).max(1))
}

fn animation<'a>(
    frames: image::Frames<'a>,
    writer: &mut Writer,
    opts: ImportOptions,
    progress: &dyn Fn(f32) -> bool,
) -> Result<f64, ImportError> {
    let mut time = 0.;
    let mut out = 0.;
    for frame in frames {
        if !progress((out / opts.max_seconds) as f32) {
            return Err(cancel());
        }
        let frame = frame?;
        let (num, den) = frame.delay().numer_denom_ms();
        let mut delay = f64::from(num) / f64::from(den) / 1000.;
        if delay <= 0.010_001 {
            delay = 0.1;
        }
        let next = time + delay;
        if next > opts.start && time < opts.start + opts.max_seconds {
            let end = next.min(opts.start + opts.max_seconds) - opts.start;
            writer.image(out, frame.into_buffer())?;
            out = end;
        }
        time = next;
        if time >= opts.start + opts.max_seconds {
            break;
        }
    }
    // One picture is a still, however it was packed.
    Ok(if writer.entries.len() == 1 { 0. } else { out })
}

pub fn import(
    source: &Path,
    dest: &Path,
    opts: ImportOptions,
    ffmpeg: Option<&Path>,
    progress: &dyn Fn(f32) -> bool,
) -> Result<ImportInfo, ImportError> {
    if !opts.start.is_finite() || opts.start < 0. || !opts.max_seconds.is_finite() || !(0.001..=3600.).contains(&opts.max_seconds) {
        return Err(failure("Choose a valid time range", "start >= 0; max_seconds 0.001..3600"));
    }
    if !progress(0.) {
        return Err(cancel());
    }
    let mut f = File::open(source)?;
    let len = f.metadata()?.len();
    let mut head = [0; 32];
    let n = f.read(&mut head)?;
    let format = image::guess_format(&head[..n]).ok();
    f.seek(SeekFrom::Start(0))?;
    let ours = matches!(format, Some(ImageFormat::Gif | ImageFormat::WebP | ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Bmp));
    // ffmpeg reads films of any size piece by piece.
    if len > MAX_FILE && (ours || head[0] == 0xdc) {
        return Err(failure("This picture is too large", format!("{len} bytes; up to 2 GB are possible")));
    }
    let mut writer = Writer::new(dest)?;
    let duration = if head[0] == 0xdc {
        import_zt(&mut f, &mut writer, opts, progress)?
    } else if let Some(format) = format {
        let reader = BufReader::new(f);
        match format {
            ImageFormat::Gif => {
                let mut d = image::codecs::gif::GifDecoder::new(reader)?;
                dimensions(d.dimensions().0, d.dimensions().1)?;
                d.set_limits(limits())?;
                animation(d.into_frames(), &mut writer, opts, progress)?
            }
            ImageFormat::WebP => {
                let mut d = image::codecs::webp::WebPDecoder::new(reader)?;
                if d.has_animation() {
                    dimensions(d.dimensions().0, d.dimensions().1)?;
                    d.set_limits(limits())?;
                    animation(d.into_frames(), &mut writer, opts, progress)?
                } else {
                    writer.image(0., still(d)?)?;
                    0.
                }
            }
            ImageFormat::Png => {
                let mut d = image::codecs::png::PngDecoder::with_limits(reader, image::Limits::no_limits())?;
                if d.is_apng()? {
                    dimensions(d.dimensions().0, d.dimensions().1)?;
                    d.set_limits(limits())?;
                    animation(d.apng()?.into_frames(), &mut writer, opts, progress)?
                } else {
                    writer.image(0., still(d)?)?;
                    0.
                }
            }
            ImageFormat::Jpeg | ImageFormat::Bmp => {
                let mut r = image::ImageReader::with_format(reader, format);
                r.no_limits();
                let d = r.into_decoder()?;
                writer.image(0., still(d)?)?;
                0.
            }
            // A picture format we do not read ourselves (AVIF, TIFF, ...): ffmpeg may.
            _ => import_video(source, &mut writer, opts, ffmpeg, progress)?,
        }
    } else {
        import_video(source, &mut writer, opts, ffmpeg, progress)?
    };
    if !progress(1.) {
        return Err(cancel());
    }
    writer.finish(duration)
}

fn import_zt(f: &mut File, w: &mut Writer, opts: ImportOptions, progress: &dyn Fn(f32) -> bool) -> Result<f64, ImportError> {
    let mut h = [0; 5];
    f.read_exact(&mut h)?;
    let count = u32::from_le_bytes(h[1..].try_into().map_err(|_| bad())?) as usize;
    if count == 0 || count > MAX_FRAMES {
        return Err(bad().into());
    }
    let mut times = Vec::with_capacity(count);
    for _ in 0..count {
        let mut b = [0; 4];
        f.read_exact(&mut b)?;
        let t = u32::from_le_bytes(b);
        if times.last().is_some_and(|&v| v >= t) {
            return Err(bad().into());
        }
        times.push(t);
    }
    let base = times[0];
    let mut duration = 0.;
    for i in 0..count {
        if !progress(i as f32 / count as f32) {
            return Err(cancel());
        }
        let mut b = [0; 4];
        f.read_exact(&mut b)?;
        let len = u32::from_le_bytes(b) as usize;
        if len == 0 || len > MAX_JPEG {
            return Err(bad().into());
        }
        let mut jpeg = vec![0; len];
        f.read_exact(&mut jpeg)?;
        let t = f64::from(times[i] - base) / 1000.;
        let delay = if i + 1 < count {
            f64::from(times[i + 1] - times[i]) / 1000.
        } else if i > 0 {
            f64::from(times[i] - times[i - 1]) / 1000.
        } else {
            0.1
        };
        if t + delay > opts.start && t < opts.start + opts.max_seconds {
            w.push(duration, &jpeg)?;
            duration = (t + delay - opts.start).min(opts.max_seconds);
        }
    }
    Ok(if count == 1 { 0. } else { duration })
}

fn command(exe: &Path) -> Command {
    let c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = c;
        c.creation_flags(0x08000000);
        c
    }
    #[cfg(not(windows))]
    c
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut candidates = Vec::new();
    if let Ok(p) = std::env::current_exe()
        && let Some(p) = p.parent()
    {
        candidates.push(p.join(name));
    }
    candidates.push(PathBuf::from(r"C:\Program Files (x86)\TRCCCAPEN\ffmpeg.exe"));
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|p| p.join(name)));
    }
    if cfg!(target_os = "macos") {
        candidates.extend(["/opt/homebrew/bin/ffmpeg".into(), "/usr/local/bin/ffmpeg".into()]);
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn probe(source: &Path, ffmpeg: Option<&Path>) -> Result<Probe, ImportError> {
    let owned = find_ffmpeg();
    let exe = ffmpeg.or(owned.as_deref()).ok_or_else(|| {
        failure(
            "Videos need ffmpeg, which was not found on this PC",
            "Install it with: winget install Gyan.FFmpeg. Then start Open TRscreen again.",
        )
    })?;
    let output = command(exe).args(["-hide_banner", "-i"]).arg(source).output()?;
    let detail = String::from_utf8_lossy(&output.stderr);
    let mut p = Probe::default();
    for line in detail.lines() {
        if let Some(v) = line.split("Duration: ").nth(1).and_then(|s| s.split(',').next()) {
            let v: Vec<_> = v.split(':').filter_map(|s| s.trim().parse::<f64>().ok()).collect();
            if v.len() == 3 {
                let n = v[0] * 3600. + v[1] * 60. + v[2];
                if n.is_finite() && n >= 0. {
                    p.seconds = Some(n);
                }
            }
        }
        if line.contains("Video:") {
            p.is_video = true;
            for token in line.split(|c: char| c.is_whitespace() || c == ',') {
                if let Some((a, b)) = token.split_once('x')
                    && let (Ok(w), Ok(h)) = (a.parse::<u32>(), b.parse::<u32>())
                {
                    p.width = w;
                    p.height = h;
                    break;
                }
            }
            p.fps = line.split(',').find_map(|s| s.trim().strip_suffix(" fps")?.parse().ok()).filter(|f| *f > 0.);
        }
    }
    if !p.is_video && !detail.contains("Audio:") {
        return Err(failure("This video could not be read", detail.into_owned()));
    }
    Ok(p)
}
/// Reads JPEG segments and entropy escapes, so embedded thumbnails cannot end a frame.
fn jpeg(r: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut b = [0; 2];
    match r.read_exact(&mut b) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    if b != [255, 216] {
        return Err(bad());
    }
    let mut out = b.to_vec();
    let mut entropy = false;
    loop {
        let marker = if entropy {
            loop {
                let mut x = [0];
                r.read_exact(&mut x)?;
                out.push(x[0]);
                if out.len() > MAX_JPEG {
                    return Err(bad());
                }
                if x[0] != 255 {
                    continue;
                }
                loop {
                    r.read_exact(&mut x)?;
                    out.push(x[0]);
                    if x[0] != 255 {
                        break;
                    }
                }
                if x[0] == 0 || (0xd0..=0xd7).contains(&x[0]) {
                    continue;
                }
                break x[0];
            }
        } else {
            r.read_exact(&mut b)?;
            out.extend(b);
            if b[0] != 255 {
                return Err(bad());
            }
            let mut m = b[1];
            while m == 255 {
                let mut x = [0];
                r.read_exact(&mut x)?;
                out.push(x[0]);
                m = x[0];
            }
            m
        };
        if marker == 0xd9 {
            return Ok(Some(out));
        }
        if marker == 0xd8 || marker == 0 || (0xd0..=0xd7).contains(&marker) {
            return Err(bad());
        }
        r.read_exact(&mut b)?;
        out.extend(b);
        let len = u16::from_be_bytes(b) as usize;
        if len < 2 || out.len().checked_add(len - 2).is_none_or(|n| n > MAX_JPEG) {
            return Err(bad());
        }
        let at = out.len();
        out.resize(at + len - 2, 0);
        r.read_exact(&mut out[at..])?;
        entropy = marker == 0xda;
    }
}

fn import_video(
    source: &Path,
    w: &mut Writer,
    opts: ImportOptions,
    ffmpeg: Option<&Path>,
    progress: &dyn Fn(f32) -> bool,
) -> Result<f64, ImportError> {
    let owned = find_ffmpeg();
    let exe = ffmpeg.or(owned.as_deref()).ok_or_else(|| {
        failure(
            "Videos need ffmpeg, which was not found on this PC",
            "Install it with: winget install Gyan.FFmpeg. Then start Open TRscreen again.",
        )
    })?;
    let p = probe(source, Some(exe))?;
    if !p.is_video {
        return Err(failure("This file has no video in it", "No video stream"));
    }
    // The video's own rate, so that a 24 fps film is not padded unevenly to 30.
    let rate = p.fps.unwrap_or(30.).clamp(1., 30.);
    let filter = format!("scale=w='max(2,trunc(iw*min(1,640/min(iw,ih))/2)*2)':h='max(2,trunc(ih*min(1,640/min(iw,ih))/2)*2)',fps={rate}");
    let mut child = command(exe)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-ss"])
        .arg(opts.start.to_string())
        .arg("-i")
        .arg(source)
        .arg("-t")
        .arg(opts.max_seconds.to_string())
        .args(["-an", "-vf", &filter, "-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "3", "-threads", "1", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().ok_or_else(bad)?;
    let stderr = child.stderr.take().ok_or_else(bad)?;
    let (tx, rx) = mpsc::sync_channel(2);
    let reader = std::thread::spawn(move || {
        let mut r = BufReader::new(stdout);
        loop {
            let next = jpeg(&mut r);
            let done = !matches!(next, Ok(Some(_)));
            if tx.send(next).is_err() || done {
                break;
            }
        }
    });
    let errors = std::thread::spawn(move || {
        let mut r = BufReader::new(stderr);
        let mut detail = Vec::new();
        let mut b = [0; 4096];
        while let Ok(n) = r.read(&mut b) {
            if n == 0 {
                break;
            }
            if detail.len() + n > 65536 {
                detail.drain(..(detail.len() + n - 65536).min(detail.len()));
            }
            detail.extend(&b[..n]);
        }
        String::from_utf8_lossy(&detail).into_owned()
    });
    let result = (|| {
        loop {
            if !progress((w.entries.len() as f64 / rate / opts.max_seconds).min(0.99) as f32) {
                return Err(cancel());
            }
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(Ok(Some(b))) => w.push(w.entries.len() as f64 / rate, &b)?,
                Ok(Ok(None)) => break,
                Ok(Err(e)) => return Err(e.into()),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err(bad().into()),
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    drop(rx);
    let status = child.wait();
    let _ = reader.join();
    let detail = errors.join().unwrap_or_default();
    if let Err(e) = result {
        if e.cancelled {
            return Err(e);
        }
        return Err(failure("This video could not be read", format!("{}; {detail}", e.detail)));
    }
    if !status?.success() {
        return Err(failure("This video could not be read", detail));
    }
    if w.entries.is_empty() {
        return Err(failure("This file has no video in it", detail));
    }
    Ok(if w.entries.len() == 1 { 0. } else { w.entries.len() as f64 / rate })
}
