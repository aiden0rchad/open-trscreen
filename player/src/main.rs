//! Plays a finished reel on the cooler screen and does nothing else: no decoding, no drawing beyond a few letters.
//!
//!   trscreen-player REEL [LOGFILE]     needs administrator rights (raw USB commands)
//!   trscreen-player --check REEL
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(any(windows, test))]
mod show;
#[cfg(any(windows, test))]
mod timing;
#[cfg(windows)]
mod windows;
use trscreen_core::{FRAME_BYTES, reel::Reel};

fn check(path: &std::path::Path) -> std::io::Result<String> {
    let reel = Reel::open(path)?;
    let mut frame = vec![0; FRAME_BYTES];
    for i in 0..reel.frames {
        reel.read_frame(i, &mut frame)?;
    }
    Ok(format!("{} frames, {} us/frame, {} live items", reel.frames, reel.frame_us, reel.items.len()))
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|s| s == "--check") {
        let result = if args.len() == 2 || args.len() == 3 {
            check(std::path::Path::new(&args[1]))
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "usage: trscreen-player --check REEL [LOGFILE]"))
        };
        let (code, message) = match result {
            Ok(s) => (0, s),
            Err(e) => (2, e.to_string()),
        };
        println!("{message}");
        #[cfg(windows)]
        windows::log_check(args.get(2).map(std::path::Path::new), &message);
        #[cfg(not(windows))]
        if let Some(path) = args.get(2) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(f, "{message}");
            }
        }
        std::process::exit(code);
    }
    #[cfg(windows)]
    std::process::exit(windows::run(&args));
    #[cfg(not(windows))]
    println!("TRscreen playback requires Windows; use --check REEL to validate a reel.");
}
