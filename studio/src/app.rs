//! Puts the pieces together: what is open, what is running, and what happens on every frame.
use crate::{
    doc::Doc,
    jobs::{self, At, Imported, Job, SharedFonts, Shown, StripView, View, Worker},
    library::{self, Card, Current, Library, look_hash},
    samples::SAMPLES,
    system::{self, Status},
    theme, ui,
};
use eframe::egui::{
    self, ColorImage, Context, Key, KeyboardShortcut, Modifiers, TextureHandle, TextureOptions, Vec2, ViewportCommand, vec2,
};
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant, SystemTime},
};
use trscreen_core::{
    clip::Clip,
    live::{LiveKind, Sample},
    look::{Content, Look, TextItem},
};

const SAVE_AFTER: f64 = 0.5;
/// The smallest window everything fits in.
pub const SMALLEST: Vec2 = vec2(940.0, 620.0);

/// Things the user asked for, done after the window is drawn.
#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Choose,
    Add(PathBuf),
    /// One of the screens that come with the program.
    AddSample(usize),
    AddPart,
    Open(String),
    Rename(String),
    Duplicate(String),
    Delete(String),
    Restore(String),
    Put(TextItem),
    PutSet(usize),
    DuplicateText,
    DeleteText,
    Undo,
    Redo,
    Send,
    StartPlayer,
    Say(String),
}

pub struct Toast {
    pub text: String,
    pub until: f64,
    /// A deleted look that can still come back.
    pub undo: Option<String>,
}

/// The "Which part?" question for a long video.
pub struct Part {
    pub path: PathBuf,
    pub seconds: f64,
    pub start: f64,
    pub length: f64,
    pub asked: Option<f64>,
    pub picture: Option<TextureHandle>,
}

pub struct Studio {
    pub lib: Library,
    pub cards: Vec<Card>,
    pub thumbs: HashMap<String, Option<TextureHandle>>,
    pub trcc: Vec<(String, PathBuf)>,
    pub doc: Option<Doc>,
    /// Goes up with every opened look, so that late pictures of the one before are not shown.
    pub serial: u64,

    pub fonts: SharedFonts,
    pub families: Vec<String>,
    preview: Worker<(View, Arc<Clip>), Shown>,
    asked: Option<View>,
    pub screen: Option<TextureHandle>,
    pub outlines: Vec<(u64, [f32; 2], [f32; 4])>,
    strip: Worker<(StripView, Arc<Clip>), (u64, ColorImage)>,
    strip_asked: Option<StripView>,
    pub film: Option<TextureHandle>,
    /// How many pictures the film strip has room for.
    pub tiles: usize,
    peek: Worker<(PathBuf, f64), ColorImage>,
    thumbs_job: Worker<(String, Look, Arc<Clip>), String>,

    pub import: Option<Job<Imported>>,
    queue: VecDeque<PathBuf>,
    pub part: Option<Part>,
    pub problem: Option<(String, String)>,
    pub bake: Option<Job<Result<Current, String>>>,
    pub current: Current,
    pub status: Status,
    status_job: Worker<(), Status>,
    status_at: f64,

    pub playing: bool,
    /// Seconds into the finished loop.
    pub position: f64,
    last_time: f64,
    /// The exact moment of the clip to show while a trim handle is held.
    pub moment: Option<f64>,
    pub hold: ui::Hold,
    pub toast: Option<Toast>,
    saved: Option<Look>,
    changed_at: f64,
    seen: Option<Look>,
    pub library_open: bool,
    pub trcc_open: bool,
    pub samples_open: bool,
    pub sample_thumbs: Vec<TextureHandle>,
    pub font_search: String,
    pub focus_name: bool,
    pub focus_words: bool,
    /// When the picture was last zoomed with the wheel; one turn of it is many small steps.
    pub zoomed_at: f64,
    inbox: Receiver<Vec<PathBuf>>,
    /// The state of the looks folder the list was made from.
    listed: Option<SystemTime>,
    /// The last try to save went wrong and the user knows; the next open or close goes ahead without it.
    unsaved: bool,
    told: Option<std::io::ErrorKind>,
    /// The window was asked to close and waits for running work.
    pub closing: bool,
    closing_since: Instant,
    /// ... and no longer: unfinished work is only drafts, which the next start cleans up.
    stopped: bool,
    fitted: bool,
    pub actions: Vec<Action>,
    window: Option<(f32, f32, bool)>,
}

fn texture(ctx: &Context, slot: &mut Option<TextureHandle>, name: &str, image: ColorImage, smooth: bool) {
    let o = if smooth { TextureOptions::LINEAR } else { TextureOptions::NEAREST };
    match slot {
        Some(t) => t.set(image, o),
        None => *slot = Some(ctx.load_texture(name, image, o)),
    }
}

/// A smaller size when a window would not fit on its monitor with the title bar and the task bar.
fn fitting(window: Vec2, monitor: Vec2) -> Option<Vec2> {
    let room = monitor - vec2(16.0, 88.0);
    (window.x > room.x || window.y > room.y).then(|| window.min(room))
}

impl Studio {
    pub fn new(ctx: &Context, root: PathBuf) -> std::io::Result<Self> {
        theme::install(ctx);
        let lib = Library::open(root)?;
        let fonts = SharedFonts::default();
        let (warm, wake) = (fonts.clone(), ctx.clone());
        std::thread::spawn(move || {
            warm.get();
            wake.request_repaint();
        });
        let mut s = Self {
            cards: Vec::new(),
            thumbs: HashMap::new(),
            trcc: library::trcc_themes(),
            doc: None,
            serial: 0,
            families: Vec::new(),
            preview: jobs::preview(ctx, fonts.clone()),
            asked: None,
            screen: None,
            outlines: Vec::new(),
            strip: jobs::strip(ctx),
            strip_asked: None,
            film: None,
            tiles: 12,
            peek: jobs::peek(ctx, &lib),
            thumbs_job: jobs::thumbs(ctx, lib.clone(), fonts.clone()),
            import: None,
            queue: VecDeque::new(),
            part: None,
            problem: None,
            bake: None,
            current: lib.current(),
            status: Status::Starting,
            status_job: jobs::status(ctx),
            status_at: f64::NEG_INFINITY,
            playing: true,
            position: 0.0,
            last_time: 0.0,
            moment: None,
            hold: ui::Hold::None,
            toast: None,
            saved: None,
            changed_at: 0.0,
            seen: None,
            library_open: true,
            trcc_open: false,
            samples_open: false,
            sample_thumbs: Vec::new(),
            font_search: String::new(),
            focus_name: false,
            focus_words: false,
            zoomed_at: f64::NEG_INFINITY,
            inbox: jobs::inbox(ctx, lib.clone()),
            listed: None,
            unsaved: false,
            told: None,
            closing: false,
            closing_since: Instant::now(),
            stopped: false,
            fitted: false,
            actions: Vec::new(),
            window: lib.window(),
            fonts,
            lib,
        };
        s.refresh();
        // Start where the cooler is, or with the newest look.
        let first = s.cards.iter().find(|c| c.id == s.current.look).or(s.cards.first()).map(|c| c.id.clone());
        if let Some(id) = first {
            s.open(&id);
        }
        Ok(s)
    }

    pub fn refresh(&mut self) {
        self.listed = self.lib.changed();
        self.cards = self.lib.list();
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>) {
        self.queue.extend(files);
    }

    /// Something went wrong. Stays until the user has seen it, together with what goes wrong until then.
    fn trouble(&mut self, text: impl Into<String>, detail: impl Into<String>) {
        let (text, detail) = (text.into(), detail.into().trim().to_owned());
        match &mut self.problem {
            None => self.problem = Some((text, detail)),
            Some(p) if p.0 == text && p.1.contains(&detail) => {}
            Some(p) if p.0 == text => p.1 += &format!("\n{detail}"),
            Some(p) => p.1 += &format!("\n{text}: {detail}"),
        }
    }

    pub fn open(&mut self, id: &str) {
        if !self.save_now() {
            return;
        }
        match self.lib.load(id) {
            Ok((look, clip)) => {
                self.serial += 1;
                (self.saved, self.seen) = (Some(look.clone()), Some(look.clone()));
                self.doc = Some(Doc::new(id.into(), look, clip));
                (self.position, self.playing, self.moment, self.hold) = (0.0, true, None, ui::Hold::None);
                (self.film, self.strip_asked) = (None, None);
                self.outlines.clear();
            }
            Err(e) => self.trouble("This look could not be opened", e.to_string()),
        }
    }

    fn close_look(&mut self) {
        self.serial += 1;
        self.doc = None;
        (self.screen, self.film, self.asked, self.strip_asked, self.saved, self.seen) = (None, None, None, None, None, None);
    }

    /// Write the open look if it changed.
    fn try_save(&mut self) -> std::io::Result<()> {
        if let Some(d) = &self.doc
            && self.saved.as_ref() != Some(&d.look)
        {
            self.lib.save(&d.id, &d.look)?;
            self.saved = Some(d.look.clone());
            self.thumbs_job.ask((d.id.clone(), d.look.clone(), d.clip.clone()));
            if let Some(c) = self.cards.iter_mut().find(|c| c.id == d.id) {
                c.name.clone_from(&d.look.name);
            }
        }
        self.unsaved = false;
        Ok(())
    }

    /// Before leaving the open look. False when its changes would be lost; asked again, the user means it.
    fn save_now(&mut self) -> bool {
        let Err(e) = self.try_save() else { return true };
        if std::mem::replace(&mut self.unsaved, true) {
            return true;
        }
        self.trouble("Your changes could not be saved", format!("{e}\nDo it once more to go on without them."));
        false
    }

    pub fn is_current(&self) -> (bool, bool) {
        let same = self.doc.as_ref().is_some_and(|d| d.id == self.current.look);
        (same, same && self.doc.as_ref().is_some_and(|d| look_hash(&d.look) == self.current.hash))
    }

    pub fn frame_index(&self) -> u32 {
        let Some(d) = &self.doc else { return 0 };
        let (p, n) = (&d.look.picture, d.look.picture.frame_count(d.clip.duration));
        ((self.position * p.fps as f64) as u32).min(n - 1)
    }

    fn say(&mut self, now: f64, text: impl Into<String>, undo: Option<String>) {
        let seconds = if undo.is_some() { 8.0 } else { 4.0 };
        self.toast = Some(Toast { text: text.into(), until: now + seconds, undo });
    }

    fn collect(&mut self, ctx: &Context, now: f64) {
        if let Some(s) = self.preview.latest()
            && s.doc == self.serial
            && self.doc.is_some()
        {
            texture(ctx, &mut self.screen, "screen", s.image, true);
            self.outlines = s.texts;
        }
        if let Some((doc, image)) = self.strip.latest()
            && doc == self.serial
        {
            texture(ctx, &mut self.film, "film", image, true);
        }
        if let (Some(image), Some(p)) = (self.peek.latest(), &mut self.part) {
            texture(ctx, &mut p.picture, "peek", image, true);
        }
        if let Some(id) = self.thumbs_job.latest() {
            self.thumbs.remove(&id);
        }
        if let Some(s) = self.status_job.latest() {
            self.status = s;
            // `--send` works beside an open window.
            if self.bake.is_none() {
                self.current = self.lib.current();
            }
            if self.lib.changed() != self.listed {
                self.refresh();
            }
        }
        if let Some(files) = self.inbox.try_iter().reduce(|a, b| [a, b].concat()) {
            self.add_files(files);
            Self::come_forward(ctx);
        }
        if self.families.is_empty()
            && let Some(f) = self.fonts.ready()
        {
            self.families = f.families();
        }
        if let Some(done) = self.import.as_ref().and_then(Job::done) {
            self.import = None;
            match done {
                Imported::Done(id) => {
                    self.refresh();
                    self.open(&id);
                }
                Imported::Long(path, seconds) => {
                    self.part = Some(Part { path, seconds, start: 0.0, length: 30.0, asked: None, picture: None });
                }
                Imported::Failed(_, e) if e.cancelled => {}
                Imported::Failed(path, e) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.trouble(e.message, format!("{name}: {}", e.detail.trim()));
                }
            }
        }
        if self.import.is_none()
            && self.part.is_none()
            && let Some(path) = self.queue.pop_front()
        {
            self.import = Some(jobs::start_import(ctx, self.lib.clone(), self.fonts.clone(), path, None));
        }
        if let Some(done) = self.bake.as_ref().and_then(Job::done) {
            self.bake = None;
            match done {
                Ok(c) => {
                    self.current = c;
                    match self.status {
                        Status::NotRunning => self.say(now, "Saved. It will appear when the player runs.", None),
                        Status::NotInstalled => self.say(now, "Saved, but the player is not installed on this PC.", None),
                        _ => {}
                    }
                }
                Err(e) if e == "Cancelled" => {}
                Err(e) => self.trouble("The cooler could not be updated", e),
            }
        }
        if self.toast.as_ref().is_some_and(|t| t.until <= now) {
            self.toast = None;
        }
    }

    fn keys(&mut self, ctx: &Context) {
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        const CMD: Modifiers = Modifiers::COMMAND;
        // A card over the screen comes first, and nothing under it reacts.
        if self.closing || self.part.is_some() || self.import.is_some() || self.problem.is_some() {
            if hit(Modifiers::NONE, Key::Escape) {
                if self.closing {
                    self.closing = false;
                } else if self.part.is_some() {
                    self.part = None;
                } else if let Some(job) = &self.import {
                    job.cancel();
                } else {
                    self.problem = None;
                }
            }
            return;
        }
        if hit(CMD, Key::O) {
            self.actions.push(Action::Choose);
        }
        if hit(CMD, Key::Enter) {
            self.actions.push(Action::Send);
        }
        // Everything below also means something while writing.
        if ctx.text_edit_focused() {
            return;
        }
        if hit(CMD | Modifiers::SHIFT, Key::Z) || hit(CMD, Key::Y) {
            self.actions.push(Action::Redo);
        } else if hit(CMD, Key::Z) {
            self.actions.push(Action::Undo);
        }
        if hit(CMD, Key::D) {
            self.actions.push(Action::DuplicateText);
        }
        // Space presses the focused button, if there is one.
        if ctx.memory(|m| m.focused()).is_none() && hit(Modifiers::NONE, Key::Space) {
            self.playing = !self.playing;
        }
        let Some(d) = &mut self.doc else { return };
        if d.selected.is_none() || ctx.memory(|m| m.focused()).is_some() {
            return;
        }
        if hit(Modifiers::NONE, Key::Escape) {
            d.selected = None;
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.actions.push(Action::DeleteText);
        }
        for (key, dx, dy) in
            [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)]
        {
            let by = if hit(Modifiers::SHIFT, key) {
                10.0
            } else if hit(Modifiers::NONE, key) {
                1.0
            } else {
                continue;
            };
            if let Some(t) = d.text_mut() {
                t.x = (t.x + dx * by).clamp(0.0, 320.0);
                t.y = (t.y + dy * by).clamp(0.0, 240.0);
            }
        }
    }

    fn act(&mut self, ctx: &Context, a: Action, now: f64) {
        match a {
            Action::Choose => self.choose(ctx),
            Action::Add(path) => self.add_files(vec![path]),
            Action::AddSample(i) => {
                if self.import.is_none() && self.part.is_none() {
                    self.import = Some(jobs::start_sample(ctx, self.lib.clone(), self.fonts.clone(), &SAMPLES[i]));
                }
            }
            Action::AddPart => {
                if let Some(p) = self.part.take() {
                    let part = Some((p.start, p.length.min(p.seconds - p.start).max(0.5)));
                    self.import = Some(jobs::start_import(ctx, self.lib.clone(), self.fonts.clone(), p.path, part));
                }
            }
            Action::Open(id) => {
                if self.doc.as_ref().is_none_or(|d| d.id != id) {
                    self.open(&id);
                }
            }
            Action::Rename(id) => {
                self.act(ctx, Action::Open(id), now);
                self.focus_name = true;
            }
            Action::Duplicate(id) => {
                if !self.save_now() {
                    return;
                }
                match self.lib.duplicate(&id) {
                    Ok(new) => {
                        self.refresh();
                        self.open(&new);
                    }
                    Err(e) => self.trouble("This look could not be copied", e.to_string()),
                }
            }
            Action::Delete(id) => {
                let open = self.doc.as_ref().is_some_and(|d| d.id == id);
                // It can come back, so its last changes count; if they cannot be saved, it still can go.
                if open {
                    let _ = self.try_save();
                }
                if let Err(e) = self.lib.delete(&id) {
                    self.trouble("This look could not be deleted", e.to_string());
                    return;
                }
                if open {
                    self.close_look();
                }
                self.say(now, "Look deleted", Some(id));
                self.refresh();
                if open && let Some(id) = self.cards.first().map(|c| c.id.clone()) {
                    self.open(&id);
                }
            }
            Action::Restore(id) => {
                self.toast = None;
                match self.lib.restore(&id) {
                    Ok(()) => {
                        self.refresh();
                        self.open(&id);
                    }
                    Err(e) => self.trouble("This look could not be brought back", e.to_string()),
                }
            }
            Action::Put(t) => {
                let words = matches!(t.content, Content::Text(_));
                match self.doc.as_mut().map(|d| d.put(t)) {
                    Some(Err(e)) => self.say(now, e, None),
                    // The new text is the selected one from now on, so its words are ready to be written over.
                    _ => self.focus_words = words,
                }
            }
            Action::PutSet(which) => {
                if let Some(Err(e)) = self.doc.as_mut().map(|d| d.put_set(which)) {
                    self.say(now, e, None);
                }
            }
            Action::DuplicateText => {
                if let Some(Err(e)) = self.doc.as_mut().map(Doc::duplicate_text) {
                    self.say(now, e, None);
                }
            }
            Action::DeleteText => {
                if let Some(d) = &mut self.doc {
                    d.delete_text();
                }
            }
            Action::Undo => {
                if let Some(d) = &mut self.doc {
                    d.undo();
                }
            }
            Action::Redo => {
                if let Some(d) = &mut self.doc {
                    d.redo();
                }
            }
            Action::Send => {
                if let Some(d) = &self.doc
                    && self.bake.is_none()
                {
                    let (id, look, clip) = (d.id.clone(), d.look.clone(), d.clip.clone());
                    self.bake = Some(jobs::bake(ctx, self.lib.clone(), self.fonts.clone(), id, look, clip));
                }
            }
            Action::StartPlayer => {
                let text = if system::start_player() { "Starting the player" } else { "The player could not be started" };
                self.say(now, text, None);
                self.status_at = f64::NEG_INFINITY;
            }
            Action::Say(text) => self.say(now, text, None),
        }
    }

    fn choose(&mut self, _ctx: &Context) {
        let all: Vec<&str> = jobs::PICTURES.into_iter().chain(jobs::VIDEOS).collect();
        let picked = rfd::FileDialog::new()
            .set_title("Add videos, GIFs or pictures")
            .add_filter("Videos, GIFs and pictures", &all)
            .add_filter("All files", &["*"])
            .pick_files();
        self.add_files(picked.unwrap_or_default());
    }

    fn sample(&self) -> Sample {
        let shows = |f: &dyn Fn(LiveKind) -> bool| {
            self.doc.iter().flat_map(|d| &d.look.texts).any(|t| t.visible && matches!(t.content, Content::Live(k) if f(k)))
        };
        let mut s = system::example();
        // Only as fresh as what is on the screen, so that an idle window stays idle.
        if !shows(&|k| matches!(k, LiveKind::Clock24Seconds | LiveKind::Clock12Seconds)) {
            s.second = 0;
        }
        if !shows(&|_| true) {
            (s.minute, s.hour) = (0, 0);
        }
        s
    }

    /// Ask for the picture that should be on the screen now, and wake up when the next one is due.
    fn drive(&mut self, ctx: &Context, now: f64) {
        let focused = ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        let dt = (now - self.last_time).clamp(0.0, 0.25);
        self.last_time = now;
        if focused && now - self.status_at >= 2.0 {
            self.status_at = now;
            self.status_job.ask(());
        }
        if focused && self.status != Status::PreviewOnly {
            ctx.request_repaint_after(Duration::from_secs(2));
        }
        if let Some(t) = &self.toast {
            ctx.request_repaint_after(Duration::from_secs_f64((t.until - now).max(0.02)));
        }
        if let Some(p) = &mut self.part
            && p.asked != Some(p.start)
        {
            p.asked = Some(p.start);
            self.peek.ask((p.path.clone(), p.start));
        }
        let sample = self.sample();
        let Some(d) = &self.doc else { return };
        let (p, duration) = (&d.look.picture, d.clip.duration);
        let held = self.moment.is_some() || self.hold == ui::Hold::Playhead;
        if self.playing && focused && !d.is_still() && !held {
            self.position = (self.position + dt) % p.loop_seconds(duration);
            let next = 1.0 / p.fps as f64;
            let wait = next - self.position % next;
            ctx.request_repaint_after(Duration::from_secs_f64(wait.max(0.004)));
        } else if focused && d.look.texts.iter().any(|t| matches!(t.content, Content::Live(_))) {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        self.position = self.position.min(p.loop_seconds(duration));
        let at = self.moment.map_or_else(|| At::Loop(self.frame_index()), At::Moment);
        let view = View { doc: self.serial, look: d.look.clone(), at, sample };
        if self.asked.as_ref() != Some(&view) {
            self.preview.ask((view.clone(), d.clip.clone()));
            self.asked = Some(view);
        }
        if !d.is_still() {
            let v = StripView { doc: self.serial, count: self.tiles, turn: p.turn, mirror: p.mirror };
            if self.strip_asked.as_ref() != Some(&v) {
                self.strip.ask((v.clone(), d.clip.clone()));
                self.strip_asked = Some(v);
            }
        }
    }

    fn autosave(&mut self, ctx: &Context, now: f64) {
        let Some(d) = &self.doc else { return };
        if self.seen.as_ref() != Some(&d.look) {
            self.seen = Some(d.look.clone());
            self.changed_at = now;
        }
        if self.saved.as_ref() != Some(&d.look) {
            if now - self.changed_at >= SAVE_AFTER
                && let Err(e) = self.try_save()
            {
                // Keeps trying, but says so only once.
                self.changed_at = now + 5.0;
                if self.told != Some(e.kind()) {
                    self.told = Some(e.kind());
                    self.trouble("Your changes could not be saved yet", e.to_string());
                }
            }
            ctx.request_repaint_after(Duration::from_secs_f64((SAVE_AFTER + self.changed_at - now).max(0.02)));
        } else {
            self.told = None;
        }
    }

    fn come_forward(ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    /// Close only when nothing is lost: running work is finished first, or stopped when asked twice.
    fn leave(&mut self, ctx: &Context) {
        let busy = !self.stopped && (self.import.is_some() || self.bake.is_some());
        if ctx.input(|i| i.viewport().close_requested()) {
            if busy {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                Self::come_forward(ctx);
                if !std::mem::replace(&mut self.closing, true) {
                    self.closing_since = Instant::now();
                } else if self.closing_since.elapsed() > Duration::from_millis(300) {
                    // Asked once more, and not just the same click seen twice.
                    self.stop_work();
                }
                ctx.request_repaint();
            } else if !self.save_now() {
                (self.closing, self.stopped) = (false, false);
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                Self::come_forward(ctx);
            }
        } else if self.closing && !busy {
            self.closing = false;
            // Something went wrong or needs an answer: that has to be seen.
            let done = self.stopped || self.problem.is_none() && self.part.is_none() && self.queue.is_empty();
            if done && self.save_now() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                self.stopped = false;
                Self::come_forward(ctx);
            }
        }
    }

    /// Close without waiting.
    pub fn stop_work(&mut self) {
        self.stopped = true;
        self.queue.clear();
        self.import.iter().for_each(Job::cancel);
        self.bake.iter().for_each(Job::cancel);
    }

    /// Once, when the monitor is known: the title bar and the time line have to be on it.
    fn fit(&mut self, ctx: &Context) {
        let (window, monitor, full) =
            ctx.input(|i| (i.viewport().inner_rect, i.viewport().monitor_size, i.viewport().maximized.unwrap_or(false)));
        let (Some(window), Some(monitor)) = (window, monitor) else { return };
        if std::mem::replace(&mut self.fitted, true) || full {
            return;
        }
        if let Some(size) = fitting(window.size(), monitor) {
            if size.x < SMALLEST.x || size.y < SMALLEST.y {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            } else {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(((monitor - size) / 2.0 - vec2(8.0, 40.0)).max(Vec2::ZERO).to_pos2()));
            }
        }
    }

    /// Nothing is running or waiting to be saved; for tests.
    pub fn at_rest(&self) -> bool {
        self.import.is_none() && self.queue.is_empty() && self.bake.is_none() && self.saved == self.doc.as_ref().map(|d| d.look.clone())
    }
}

impl eframe::App for Studio {
    /// Runs before every `ui`, and without it while the window is minimized: work goes on, and closing is still safe.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        self.collect(ctx, now);
        self.leave(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.keys(&ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        self.add_files(dropped);
        self.draw(ui);
        for a in std::mem::take(&mut self.actions) {
            self.act(&ctx, a, now);
        }
        let zooming = 0.4 - (now - self.zoomed_at);
        if zooming > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(zooming));
        }
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.text_edit_focused() || zooming > 0.0;
        if let Some(d) = &mut self.doc {
            d.settle(busy);
        }
        self.autosave(&ctx, now);
        self.drive(&ctx, now);
        self.fit(&ctx);
        ctx.input(|i| {
            let v = i.viewport();
            let big = v.maximized.unwrap_or(false);
            if let Some(r) = v.inner_rect.filter(|_| !v.minimized.unwrap_or(false)) {
                // A filled screen keeps the size the window goes back to.
                let old = self.window.filter(|_| big).unwrap_or((r.width(), r.height(), big));
                self.window = Some((old.0, old.1, big));
            }
        });
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let _ = self.try_save();
        if let Some(w) = self.window {
            let _ = self.lib.set_window(w);
        }
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        theme::WINDOW.to_normalized_gamma_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_fits_on_its_monitor() {
        let usual = vec2(1180.0, 760.0);
        assert_eq!(fitting(usual, vec2(2560.0, 1440.0)), None);
        // 1080p at 150 %
        let small = fitting(usual, vec2(1280.0, 720.0)).unwrap();
        assert!(small.x == 1180.0 && small.y <= 640.0 && small.y >= SMALLEST.y, "{small:?}");
    }
}
