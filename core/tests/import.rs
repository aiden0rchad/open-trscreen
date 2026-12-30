#![cfg(feature = "edit")]
use image::codecs::gif::GifEncoder;
use image::{Delay, Frame, Rgba, RgbaImage};
use std::path::{Path, PathBuf};
use std::time::Duration;
use trscreen_core::clip::{self, Clip, ImportOptions, import};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cs-import-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(src: &Path) -> Clip {
    let dest = src.with_extension("clip");
    import(src, &dest, ImportOptions { start: 0.0, max_seconds: 30.0 }, None, &|_| true).unwrap();
    Clip::open(&dest).unwrap()
}

fn near(p: &Rgba<u8>, want: [u8; 3]) -> bool {
    (0..3).all(|i| p[i].abs_diff(want[i]) < 12)
}

#[test]
fn gif_keeps_its_own_pace() {
    let src = dir("gif").join("wrong-name.mp4"); // found by content, not by name
    let mut e = GifEncoder::new(std::fs::File::create(&src).unwrap());
    for (c, ms) in [([255, 0, 0, 255], 100), ([0, 255, 0, 255], 400), ([0, 0, 255, 255], 0)] {
        let img = RgbaImage::from_pixel(100, 60, Rgba(c));
        e.encode_frame(Frame::from_parts(img, 0, 0, Delay::from_saturating_duration(Duration::from_millis(ms)))).unwrap();
    }
    drop(e);
    let c = run(&src);
    assert_eq!((c.frame_count(), c.width, c.height), (3, 100, 60));
    assert!((c.duration - 0.6).abs() < 1e-6, "{}", c.duration);
    assert_eq!([0.05, 0.1, 0.45, 0.55, 9.0].map(|t| c.frame_at(t)), [0, 1, 1, 2, 2]);
    assert!(near(c.decode(1).unwrap().get_pixel(50, 30), [0, 255, 0]));
}

#[test]
fn see_through_picture_is_black_behind() {
    let src = dir("png").join("a.png");
    RgbaImage::from_fn(2000, 1000, |x, _| Rgba([200, 100, 50, if x < 1000 { 0 } else { 255 }])).save(&src).unwrap();
    let c = run(&src);
    assert_eq!((c.duration, c.width, c.height), (0.0, 1280, 640));
    let i = c.decode(0).unwrap();
    assert!(near(i.get_pixel(100, 300), [0, 0, 0]) && near(i.get_pixel(1200, 300), [200, 100, 50]));
}

#[test]
fn trcc_theme() {
    let src = dir("zt").join("Theme.zt");
    let mut jpeg = vec![];
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .encode_image(&image::RgbImage::from_pixel(320, 240, image::Rgb([9, 99, 199])))
        .unwrap();
    let mut b = vec![0xDC];
    b.extend(3u32.to_le_bytes());
    for t in [0u32, 66, 132] {
        b.extend(t.to_le_bytes());
    }
    for _ in 0..3 {
        b.extend((jpeg.len() as u32).to_le_bytes());
        b.extend(&jpeg);
    }
    std::fs::write(&src, b).unwrap();
    let c = run(&src);
    assert_eq!((c.frame_count(), c.width), (3, 320));
    assert!((c.duration - 0.198).abs() < 1e-6);
}

fn video(name: &str, args: &[&str]) -> Option<PathBuf> {
    let src = dir(name).join("v.mp4");
    let ok =
        std::process::Command::new(clip::find_ffmpeg()?).args(["-loglevel", "error", "-y"]).args(args).arg(&src).status().ok()?.success();
    ok.then_some(src)
}

#[test]
fn film_at_24_stays_24() {
    let Some(src) = video("mp4", &["-f", "lavfi", "-i", "testsrc=size=1280x720:rate=24:duration=2", "-pix_fmt", "yuv420p"]) else { return };
    let p = clip::probe(&src, None).unwrap();
    assert_eq!((p.width, p.height, p.is_video, p.seconds), (1280, 720, true, Some(2.0)));
    let c = run(&src);
    assert_eq!((c.frame_count(), c.height), (48, 640));
    assert!((c.duration - 2.0).abs() < 1e-6);
    let part = src.with_extension("part");
    import(&src, &part, ImportOptions { start: 1.0, max_seconds: 0.5 }, None, &|_| true).unwrap();
    assert_eq!(Clip::open(&part).unwrap().frame_count(), 12);
}

#[test]
fn cancel_and_errors_leave_nothing() {
    let d = dir("bad");
    let junk = d.join("junk.mp4");
    std::fs::write(&junk, "this is no video").unwrap();
    let dest = d.join("out.clip");
    let opts = ImportOptions { start: 0.0, max_seconds: 30.0 };
    let e = import(&junk, &dest, opts, None, &|_| true).unwrap_err();
    assert!(!e.message.is_empty() && !e.cancelled);
    if let Some(v) = video("cancel", &["-f", "lavfi", "-i", "testsrc=size=1280x720:rate=30:duration=20", "-preset", "ultrafast"]) {
        let t = std::time::Instant::now();
        assert!(import(&v, &dest, opts, None, &|p| p < 0.02).unwrap_err().cancelled);
        assert!(t.elapsed().as_secs() < 5);
    }
    if let Some(v) = video("sound", &["-f", "lavfi", "-i", "sine=duration=1"]) {
        assert_eq!(import(&v, &dest, opts, None, &|_| true).unwrap_err().message, "This file has no video in it");
    }
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "only the junk itself is left");
}

#[test]
fn a_film_may_be_larger_than_two_gigabytes() {
    let args = ["-f", "lavfi", "-i", "testsrc=size=320x240:rate=20:duration=1", "-pix_fmt", "yuv420p"];
    let Some(src) = video("huge", &args) else { return };
    // A `free` box of 3 GB at the end; it takes no room on the disk.
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(&src).unwrap();
    f.write_all(&(3u32 << 30).to_be_bytes()).unwrap();
    f.write_all(b"free").unwrap();
    let len = f.metadata().unwrap().len();
    f.set_len(len - 8 + (3 << 30)).unwrap();
    assert_eq!(run(&src).frame_count(), 20);
    std::fs::remove_file(src).unwrap();
}

#[test]
fn large_photos_come_in_the_right_way_up() {
    let src = dir("photo").join("a.jpg");
    // 9000x3000: wider and more pixels than any video. Red on the left.
    let img = image::RgbImage::from_fn(9000, 3000, |x, _| image::Rgb(if x < 4500 { [220, 20, 20] } else { [20, 20, 220] }));
    let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(std::fs::File::create(&src).unwrap(), 80);
    // "Turn a quarter clockwise to see it", as a phone writes it.
    let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0".to_vec();
    exif.extend([0; 4]);
    image::ImageEncoder::set_exif_metadata(&mut e, exif).unwrap();
    e.encode_image(&img).unwrap();
    let c = run(&src);
    assert_eq!((c.width, c.height, c.frame_count()), (640, 1920, 1));
    let i = c.decode(0).unwrap();
    assert!(near(i.get_pixel(320, 100), [220, 20, 20]) && near(i.get_pixel(320, 1800), [20, 20, 220]));
}

#[test]
fn a_picture_that_is_far_too_large_says_so() {
    let src = dir("giant").join("a.bmp");
    let mut b = b"BM\0\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0".to_vec();
    b.extend(40_000i32.to_le_bytes());
    b.extend(40_000i32.to_le_bytes());
    b.extend([1, 0, 24, 0]);
    b.extend([0; 24]);
    std::fs::write(&src, b).unwrap();
    let e = import(&src, &src.with_extension("clip"), ImportOptions::default(), None, &|_| true).unwrap_err();
    assert_eq!(e.message, "This picture is too large");
}
