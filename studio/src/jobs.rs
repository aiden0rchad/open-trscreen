//! Everything slow happens here, away from the window.
use crate::{
    library::{Current, Library, look_hash},
    samples::Screen,
    system::{self, Status},
};
use eframe::egui::{ColorImage, Context};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::{Receiver, channel},
    },
    thread,
};
use trscreen_core::{
    FRAME_BYTES, HEIGHT, WIDTH,
    clip::{self, Clip, ImportError, ImportOptions},
    live::Sample,
    look::{Look, LoopStyle, Picture, TextItem},
    render::{self, Fonts},
};

/// Videos longer than this are asked about: a small looping screen never needs more.
pub const LONG: f64 = 60.0;

/// The computer's fonts, read once by whoever needs them first.
#[derive(Clone, Default)]
pub struct SharedFonts(Arc<OnceLock<Fonts>>);
impl SharedFonts {
    pub fn get(&self) -> &Fonts {
        self.0.get_or_init(|| Fonts::with(&crate::samples::FONT_FILES))
    }
    pub fn ready(&self) -> Option<&Fonts> {
        self.0.get()
    }
}

struct Slot<Q> {
    next: Option<Q>,
    stop: bool,
}

/// A thread that always works on the newest question; older ones that were not started are forgotten.
pub struct Worker<Q, A> {
    slot: Arc<(Mutex<Slot<Q>>, Condvar)>,
    answers: Receiver<A>,
}

impl<Q: Send + 'static, A: Send + 'static> Worker<Q, A> {
    pub fn new(ctx: &Context, mut work: impl FnMut(Q) -> Option<A> + Send + 'static) -> Self {
        let slot = Arc::new((Mutex::new(Slot { next: None, stop: false }), Condvar::new()));
        let (send, answers) = channel();
        let (shared, ctx) = (slot.clone(), ctx.clone());
        thread::spawn(move || {
            loop {
                let (lock, wake) = &*shared;
                let mut s = wake.wait_while(lock.lock().unwrap(), |s: &mut Slot<Q>| s.next.is_none() && !s.stop).unwrap();
                let Some(q) = s.next.take().filter(|_| !s.stop) else { return };
                drop(s);
                if let Some(a) = work(q) {
                    if send.send(a).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
        });
        Self { slot, answers }
    }

    pub fn ask(&self, q: Q) {
        self.slot.0.lock().unwrap().next = Some(q);
        self.slot.1.notify_one();
    }
    /// The newest answer, if there is one that was not seen yet.
    pub fn latest(&self) -> Option<A> {
        self.answers.try_iter().last()
    }
}

impl<Q, A> Drop for Worker<Q, A> {
    fn drop(&mut self) {
        if let Ok(mut s) = self.slot.0.lock() {
            s.stop = true;
        }
        self.slot.1.notify_one();
    }
}

/// One long piece of work with progress and a way to stop it.
pub struct Job<T> {
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    result: Receiver<T>,
}

impl<T: Send + 'static> Job<T> {
    pub fn start(ctx: &Context, work: impl FnOnce(&dyn Fn(f32) -> bool) -> T + Send + 'static) -> Self {
        let (progress, cancel) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (send, result) = channel();
        let (p, c, ctx) = (progress.clone(), cancel.clone(), ctx.clone());
        thread::spawn(move || {
            let report = |x: f32| {
                let percent = (x.clamp(0.0, 1.0) * 100.0) as u32;
                if p.swap(percent, Relaxed) != percent {
                    ctx.request_repaint();
                }
                !c.load(Relaxed)
            };
            let _ = send.send(work(&report));
            ctx.request_repaint();
        });
        Self { progress, cancel, result }
    }
    pub fn percent(&self) -> u32 {
        self.progress.load(Relaxed)
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }
    pub fn done(&self) -> Option<T> {
        self.result.try_recv().ok()
    }
}

// ---- preview -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At {
    /// A picture of the finished loop.
    Loop(u32),
    /// A moment of the clip, while cutting it.
    Moment(f64),
}

#[derive(Clone, PartialEq)]
pub struct View {
    pub doc: u64,
    pub look: Look,
    pub at: At,
    pub sample: Sample,
}

pub struct Shown {
    pub doc: u64,
    pub image: ColorImage,
    /// Id, position and outline of each visible text in this picture.
    pub texts: Vec<(u64, [f32; 2], [f32; 4])>,
}

fn to_image(img: &image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img)
}

/// A look that starts at one moment of the clip.
fn frozen(p: &Picture, at: f64) -> Picture {
    Picture { start: at, end: 0.0, loop_style: LoopStyle::Restart, ..p.clone() }
}

pub fn preview(ctx: &Context, fonts: SharedFonts) -> Worker<(View, Arc<Clip>), Shown> {
    let mut panel = vec![0; FRAME_BYTES];
    Worker::new(ctx, move |(mut v, clip): (View, Arc<Clip>)| {
        let fonts = fonts.get();
        let frame = match v.at {
            At::Loop(f) => f,
            At::Moment(t) => {
                v.look.picture = frozen(&v.look.picture, t);
                0
            }
        };
        let img = render::render(&v.look, &clip, frame, fonts, &v.sample).ok()?;
        // Through the panel's own colours, so that the preview hides nothing.
        render::to_panel(&img, &mut panel);
        let texts = v.look.texts.iter().filter(|t| t.visible);
        Some(Shown {
            doc: v.doc,
            image: to_image(&render::from_panel(&panel)),
            texts: texts.map(|t| (t.id, [t.x, t.y], render::text_bounds(t, fonts, &v.sample))).collect(),
        })
    })
}

// ---- film strip ----------------------------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
pub struct StripView {
    pub doc: u64,
    pub count: usize,
    pub turn: u8,
    pub mirror: bool,
}

pub fn strip(ctx: &Context) -> Worker<(StripView, Arc<Clip>), (u64, ColorImage)> {
    const TILE: u32 = 96;
    Worker::new(ctx, |(v, clip): (StripView, Arc<Clip>)| {
        let mut all = image::RgbaImage::new(TILE * v.count as u32, TILE);
        for i in 0..v.count {
            let at = clip.duration * (i as f64 + 0.5) / v.count as f64;
            let p = Picture { start: at, turn: v.turn, mirror: v.mirror, ..Picture::default() };
            let img = render::picture(&p, &clip, 0).ok()?;
            // Square tiles from the middle, so that many fit without squeezing anything.
            let middle = image::imageops::crop_imm(&img, 40, 0, 240, 240).to_image();
            image::imageops::replace(&mut all, &image::imageops::thumbnail(&middle, TILE, TILE), i64::from(TILE) * i as i64, 0);
        }
        Some((v.doc, to_image(&all)))
    })
}

// ---- importing -----------------------------------------------------------------------------------------------

pub enum Imported {
    Done(String),
    /// Too long to take whole: ask which part.
    Long(PathBuf, f64),
    Failed(PathBuf, ImportError),
}

pub const PICTURES: [&str; 8] = ["gif", "webp", "png", "apng", "jpg", "jpeg", "bmp", "zt"];
pub const VIDEOS: [&str; 11] = ["mp4", "mov", "mkv", "webm", "avi", "m4v", "wmv", "mpg", "mpeg", "ts", "flv"];

fn name_of(source: &Path) -> String {
    let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().trim().to_string()).filter(|s| !s.is_empty());
    let theme = source.extension().is_some_and(|e| e.eq_ignore_ascii_case("zt"));
    // The maker's themes are all called Theme.zt; their folder has the name.
    let name = if theme { source.parent().and_then(stem) } else { stem(source) };
    name.unwrap_or_else(|| "New look".into()).chars().take(60).collect()
}

pub fn start_import(ctx: &Context, lib: Library, fonts: SharedFonts, source: PathBuf, part: Option<(f64, f64)>) -> Job<Imported> {
    Job::start(ctx, move |progress| match import(&lib, &fonts, &source, part, vec![], progress) {
        Ok(done) => done,
        Err(e) => Imported::Failed(source, e),
    })
}

/// Add one of the screens that come with the program.
pub fn start_sample(ctx: &Context, lib: Library, fonts: SharedFonts, sample: &'static Screen) -> Job<Imported> {
    Job::start(ctx, move |progress| {
        let folder = lib.incoming(&format!("{}-sample", Library::new_id()));
        let file = folder.join(format!("{}.webp", sample.name));
        let made = fs::create_dir_all(&folder)
            .and_then(|()| fs::write(&file, sample.file))
            .map_err(ImportError::from)
            .and_then(|()| import(&lib, &fonts, &file, None, sample.texts(), progress));
        let _ = fs::remove_dir_all(&folder);
        made.unwrap_or_else(|e| Imported::Failed(file, e))
    })
}

fn import(
    lib: &Library,
    fonts: &SharedFonts,
    source: &Path,
    part: Option<(f64, f64)>,
    texts: Vec<TextItem>,
    progress: &dyn Fn(f32) -> bool,
) -> Result<Imported, ImportError> {
    let kind = source.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let ffmpeg = clip::find_ffmpeg();
    if part.is_none()
        && !PICTURES.contains(&kind.as_str())
        && let Ok(p) = clip::probe(source, ffmpeg.as_deref())
        && let Some(s) = p.seconds.filter(|s| p.is_video && *s > LONG + 1.0)
    {
        return Ok(Imported::Long(source.into(), s));
    }
    let (start, max_seconds) = part.unwrap_or((0.0, LONG + 1.0));
    let id = Library::new_id();
    let folder = lib.incoming(&id);
    fs::create_dir_all(&folder)?;
    let file = folder.join("clip.bin");
    let made = clip::import(source, &file, ImportOptions { start, max_seconds }, ffmpeg.as_deref(), progress).and_then(|info| {
        let mut look = Look { name: name_of(source), texts, ..Look::default() };
        // Fast sources get 20 pictures a second, which looks smooth on this panel; the slider goes further.
        let rate = if info.seconds > 0.0 { info.frames as f64 / info.seconds } else { 0.0 };
        look.picture.fps = if rate > 17.0 { 20 } else { 15 };
        save_thumb(&folder, &look, &Clip::open(&file)?, fonts);
        lib.adopt(&id, &look)?;
        Ok(())
    });
    if made.is_err() {
        // Only the unfinished copy this import made itself.
        let _ = fs::remove_dir_all(&folder);
    }
    made.map(|()| Imported::Done(id))
}

fn save_thumb(folder: &Path, look: &Look, clip: &Clip, fonts: &SharedFonts) {
    let frame = look.picture.frame_count(clip.duration) / 3;
    if let Ok(img) = render::render(look, clip, frame, fonts.get(), &system::example()) {
        let small = image::imageops::thumbnail(&img, WIDTH as u32 / 2, HEIGHT as u32 / 2);
        let _ = small.save(folder.join("thumb.png"));
    }
}

/// Saves the small picture of a look after changes, and hands it back for the list.
pub fn thumbs(ctx: &Context, lib: Library, fonts: SharedFonts) -> Worker<(String, Look, Arc<Clip>), String> {
    Worker::new(ctx, move |(id, look, clip): (String, Look, Arc<Clip>)| {
        save_thumb(&lib.folder(&id), &look, &clip, &fonts);
        Some(id)
    })
}

/// A picture that is part of the program.
pub fn picture(file: &[u8]) -> Option<ColorImage> {
    Some(to_image(&image::load_from_memory(file).ok()?.into_rgba8()))
}

pub fn load_thumb(lib: &Library, id: &str) -> Option<ColorImage> {
    Some(to_image(&image::open(lib.folder(id).join("thumb.png")).ok()?.into_rgba8()))
}

/// One picture from a long video, for choosing the part.
pub fn peek(ctx: &Context, lib: &Library) -> Worker<(PathBuf, f64), ColorImage> {
    let folder = lib.incoming(&format!("{}-peek", Library::new_id()));
    Worker::new(ctx, move |(source, start): (PathBuf, f64)| {
        fs::create_dir_all(&folder).ok()?;
        let file = folder.join("clip.bin");
        let made = clip::import(&source, &file, ImportOptions { start, max_seconds: 0.1 }, clip::find_ffmpeg().as_deref(), &|_| true);
        let img = made.ok().and_then(|_| render::picture(&Picture::default(), &Clip::open(&file).ok()?, 0).ok());
        let _ = fs::remove_dir_all(&folder);
        img.map(|i| to_image(&i))
    })
}

// ---- sending to the cooler -----------------------------------------------------------------------------------

/// The reel and the note about which look it is belong together, so nobody else may send in between.
fn send(
    lib: &Library,
    fonts: &SharedFonts,
    id: String,
    look: &Look,
    clip: &Clip,
    progress: &dyn Fn(f32) -> bool,
) -> Result<(Current, u32), String> {
    let _sending = loop {
        if let Some(lock) = lib.sending().map_err(|e| e.to_string())? {
            break lock;
        }
        if !progress(0.0) {
            return Err("Cancelled".into());
        }
        thread::sleep(std::time::Duration::from_millis(50));
    };
    let n = render::bake(look, clip, fonts.get(), &lib.reel(), progress)?;
    let current = Current { look: id, hash: look_hash(look) };
    lib.set_current(&current).map_err(|e| e.to_string())?;
    Ok((current, n))
}

pub fn bake(ctx: &Context, lib: Library, fonts: SharedFonts, id: String, look: Look, clip: Arc<Clip>) -> Job<Result<Current, String>> {
    Job::start(ctx, move |progress| send(&lib, &fonts, id, &look, &clip, progress).map(|(c, _)| c))
}

/// Files from other starts of the program, looked for while the window is open.
pub fn inbox(ctx: &Context, lib: Library) -> Receiver<Vec<PathBuf>> {
    let (send, files) = channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        loop {
            if let Some(f) = lib.handed_over() {
                if send.send(f).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            thread::sleep(std::time::Duration::from_millis(500));
        }
    });
    files
}

/// Without a window: add a file to the looks and show it on the cooler.
pub fn send_file(root: PathBuf, file: &Path) -> Result<String, String> {
    let lib = Library::open(root).map_err(|e| e.to_string())?;
    let fonts = SharedFonts::default();
    let explain = |e: ImportError| format!("{}: {}", e.message, e.detail.trim());
    let mut done = import(&lib, &fonts, file, None, vec![], &|_| true).map_err(explain)?;
    if let Imported::Long(..) = done {
        done = import(&lib, &fonts, file, Some((0.0, 30.0)), vec![], &|_| true).map_err(explain)?;
    }
    let Imported::Done(id) = done else { return Err("This file could not be added".into()) };
    let (look, clip) = lib.load(&id).map_err(|e| e.to_string())?;
    let (_, n) = send(&lib, &fonts, id, &look, &clip, &|_| true)?;
    Ok(format!("{}: {n} pictures at {} a second", look.name, look.picture.fps))
}

pub fn status(ctx: &Context) -> Worker<(), Status> {
    Worker::new(ctx, |()| Some(system::status()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn only_the_newest_question_is_answered() {
        let (started, wait) = channel();
        let (go, gate) = channel::<()>();
        let w = Worker::new(&Context::default(), move |n: u32| {
            started.send(n).unwrap();
            gate.recv().ok()?;
            Some(n)
        });
        w.ask(1);
        assert_eq!(wait.recv().unwrap(), 1);
        for n in 2..=50 {
            w.ask(n);
        }
        go.send(()).unwrap();
        assert_eq!(wait.recv().unwrap(), 50);
        go.send(()).unwrap();
        let end = std::time::Instant::now() + Duration::from_secs(5);
        let mut last = None;
        while last != Some(50) && std::time::Instant::now() < end {
            last = w.latest().or(last);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(last, Some(50));
        assert!(wait.try_recv().is_err());
    }

    #[test]
    fn names() {
        assert_eq!(name_of(Path::new("/a/My clip.v2.mp4")), "My clip.v2");
        assert_eq!(name_of(Path::new("/a/City/Theme.zt")), "City");
    }
}
