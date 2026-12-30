#![allow(dead_code)]
//! Drives the real window with a data folder of its own.
use eframe::egui::{Pos2, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use image::{Rgba, RgbaImage};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use trscreen::Studio;

pub type App = Harness<'static, Studio>;

pub struct Folder(pub PathBuf);
impl Folder {
    pub fn new(name: &str) -> Self {
        let id = trscreen::library::Library::new_id();
        let p = std::env::temp_dir().join(format!("trscreen-test-{name}-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A colourful loop: a dusk sky, hills, a moon on its way across.
pub fn scene(w: u32, h: u32, t: f32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let mix = |a: [f32; 3], b: [f32; 3], k: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0));
        let mut c = mix([28.0, 22.0, 70.0], [244.0, 120.0, 92.0], v * 1.25);
        let (mx, my) = (0.15 + 0.7 * t, 0.42 - 0.22 * (t * std::f32::consts::PI).sin());
        let d = ((u - mx) * w as f32 / h as f32).hypot(v - my);
        c = mix(c, [255.0, 236.0, 200.0], (0.09 - d) * 60.0);
        for (i, (base, height, tone)) in [(0.70, 0.07, [94.0, 48.0, 104.0]), (0.82, 0.06, [44.0, 26.0, 66.0])].into_iter().enumerate() {
            let hill = base + height * (u * (7.0 + 5.0 * i as f32) + i as f32 * 2.0 + t * 0.6 * (i + 1) as f32).sin();
            c = mix(c, tone, (v - hill) * 200.0);
        }
        Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255])
    })
}

pub fn gif(path: &Path, frames: u32) {
    let f = std::fs::File::create(path).unwrap();
    let mut e = image::codecs::gif::GifEncoder::new_with_speed(f, 10);
    e.set_repeat(image::codecs::gif::Repeat::Infinite).unwrap();
    for i in 0..frames {
        let pic = scene(480, 270, i as f32 / frames as f32);
        e.encode_frame(image::Frame::from_parts(pic, 0, 0, image::Delay::from_numer_denom_ms(50, 1))).unwrap();
    }
}

pub fn app(folder: &Folder, size: [f32; 2], pixels: f32) -> App {
    let root = folder.0.clone();
    Harness::builder()
        .with_size(vec2(size[0], size[1]))
        .with_pixels_per_point(pixels)
        .with_step_dt(0.02)
        .wgpu()
        .build_eframe(move |cc| Studio::new(&cc.egui_ctx, root).unwrap())
}

/// Let the workers finish what `done` waits for.
pub fn until(h: &mut App, what: &str, done: impl Fn(&Studio) -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(h.state()) {
        assert!(Instant::now() < end, "waited too long for {what}: {:?}", h.state().problem);
        h.step();
        std::thread::sleep(Duration::from_millis(2));
    }
    h.step();
}

pub fn add(h: &mut App, file: &Path) {
    let before = h.state().serial;
    h.state_mut().add_files(vec![file.into()]);
    until(h, "the import", |s| s.serial > before && s.at_rest());
    settle(h);
}

/// Pause, and wait until the picture on the stage is the one asked for.
pub fn settle(h: &mut App) {
    for _ in 0..30 {
        h.step();
        std::thread::sleep(Duration::from_millis(4));
    }
}

pub fn click(h: &mut App, name: &str) {
    h.get_by_label(name).click();
    h.step();
    h.step();
}

/// A point of the cooler screen (320x240) in window coordinates.
pub fn on_screen(h: &App, x: f32, y: f32) -> Pos2 {
    let r = h.get_by_label("Cooler screen").rect();
    pos2(r.left() + r.width() * x / 320.0, r.top() + r.height() * y / 240.0)
}

pub fn drag(h: &mut App, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for i in 1..=8 {
        h.hover_at(from + (to - from) * (i as f32 / 8.0));
        h.step();
    }
    h.drop_at(to);
    h.step();
    h.step();
}
