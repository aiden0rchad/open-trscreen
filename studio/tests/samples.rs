//! The screens that come with the program: they load, loop, and their readings stay in their places.
//! Also writes what they look like to target/shots, for the documentation and the small pictures in the program.
mod common;
use common::*;
use trscreen::samples::{FONT_FILES, SAMPLES};
use trscreen_core::{clip::Clip, live::Sample, look::Look, render};

fn example() -> Sample {
    Sample { year: 2026, month: 12, day: 30, weekday: 3, hour: 20, minute: 48, ..Default::default() }
}

#[test]
fn samples_are_complete() {
    let folder = Folder::new("samples");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    let fonts = render::Fonts::with(&FONT_FILES);
    let shots = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&shots).unwrap();
    assert!(fonts.families().iter().any(|f| f == trscreen::samples::FONT));
    for (i, sample) in SAMPLES.iter().enumerate() {
        if i == 0 {
            click(&mut h, "Add sample Reactor");
        } else {
            h.state_mut().actions.push(trscreen::app::Action::AddSample(i));
        }
        until(&mut h, sample.name, |s| s.cards.len() == i + 1 && s.at_rest());
        let doc = h.state().doc.as_ref().unwrap();
        assert_eq!((doc.look.name.as_str(), &doc.look.texts), (sample.name, &sample.texts()));
        assert!(doc.clip.duration >= 5.0 && doc.look.picture.fps == 20, "{}", sample.name);
        let (look, clip): (Look, &Clip) = (doc.look.clone(), &doc.clip);
        let n = look.picture.frame_count(clip.duration);
        // The widest values must fit too.
        for (name, now) in [
            (
                "",
                Sample {
                    year: 2026,
                    month: 12,
                    day: 30,
                    weekday: 3,
                    hour: 20,
                    minute: 48,
                    cpu: Some(37),
                    memory: Some(52),
                    gpu: Some(64),
                    gpu_temp: Some(61),
                    ..Default::default()
                },
            ),
            (
                "-wide",
                Sample {
                    year: 2026,
                    month: 5,
                    day: 28,
                    weekday: 3,
                    hour: 20,
                    minute: 48,
                    cpu: Some(100),
                    memory: Some(100),
                    gpu: Some(100),
                    gpu_temp: Some(100),
                    ..Default::default()
                },
            ),
        ] {
            render::render(&look, clip, n * 37 / 100, &fonts, &now)
                .unwrap()
                .save(shots.join(format!("sample-{}{name}.png", sample.name)))
                .unwrap();
        }
        if std::env::var_os("SAVE_THUMBS").is_some() {
            let shot = image::open(shots.join(format!("sample-{}.png", sample.name))).unwrap();
            let small = shot.resize_exact(160, 120, image::imageops::FilterType::Lanczos3).into_rgb8();
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/samples/{}.jpg", sample.name));
            let out = std::io::BufWriter::new(std::fs::File::create(file).unwrap());
            image::codecs::jpeg::JpegEncoder::new_with_quality(out, 88).encode_image(&small).unwrap();
            // Sixty moments of every loop, for the moving picture in the documentation.
            for k in 0..60 {
                let now = Sample { cpu: Some(37), memory: Some(52), gpu: Some(64), gpu_temp: Some(61), ..example() };
                let shot = render::render(&look, clip, k * n / 60, &fonts, &now).unwrap();
                shot.save(shots.join(format!("moving-{i}-{k:02}.png"))).unwrap();
            }
        }
        // The last picture leads back into the first one as smoothly as any two others.
        let at = |i| render::render(&Look { texts: vec![], ..look.clone() }, clip, i, &fonts, &Sample::default()).unwrap();
        let change = |a: u32, b: u32| at(a).as_raw().iter().zip(at(b).as_raw()).map(|(x, y)| u64::from(x.abs_diff(*y))).sum::<u64>();
        assert!(change(n - 1, 0) <= 2 * change(0, 1).max(change(n / 2, n / 2 + 1)), "{} jumps", sample.name);
    }
}
