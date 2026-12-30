//! bake SOURCE OUT.reel [look.json]: convert without the editor, and write OUT.png with six pictures from the result.
use std::path::PathBuf;
use trscreen_core::clip::{Clip, ImportOptions, import};
use trscreen_core::live::{self, Panel, Sample};
use trscreen_core::look::Look;
use trscreen_core::reel::Reel;
use trscreen_core::render::{Fonts, bake, from_panel};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [source, out, look @ ..] = &args[..] else { return Err("usage: bake SOURCE OUT.reel [look.json]".into()) };
    let look = look.first().map_or(Ok(Look::default()), |p| Look::parse(&std::fs::read_to_string(p).unwrap()))?;
    let tmp = out.with_extension("clip");
    let t = std::time::Instant::now();
    let info = import(source, &tmp, ImportOptions { start: 0.0, max_seconds: 60.0 }, None, &|_| true)?;
    println!("import {info:?} in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let n = bake(&look, &Clip::open(&tmp)?, &Fonts::default(), out, &|_| true)?;
    println!("{n} pictures in {:?}", t.elapsed());
    let reel = Reel::open(out)?;
    let mut sheet = image::RgbaImage::new(960, 480);
    let mut frame = vec![0; trscreen_core::FRAME_BYTES];
    let now =
        Sample { year: 2026, month: 12, day: 25, weekday: 5, hour: 21, minute: 7, cpu: Some(37), gpu_temp: Some(61), ..Default::default() };
    let mut words = String::new();
    for i in 0..6 {
        reel.read_frame(i * (n - 1) / 5, &mut frame)?;
        for item in &reel.items {
            live::text(item.kind, &now, &mut words);
            item.draw(&words, &mut Panel(&mut frame));
        }
        image::imageops::replace(&mut sheet, &from_panel(&frame), (i % 3 * 320) as i64, (i / 3 * 240) as i64);
    }
    sheet.save(out.with_extension("png"))?;
    std::fs::remove_file(tmp)?;
    Ok(())
}
