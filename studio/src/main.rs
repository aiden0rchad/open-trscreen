//!   trscreen [FILE...]        the window; files are added to the looks
//!   trscreen --send FILE      no window: add the file and show it on the cooler
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use eframe::egui;
use trscreen::{Studio, jobs, library};

fn main() -> eframe::Result {
    let root = library::data_folder();
    let args: Vec<std::path::PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
    if let [flag, file] = &args[..]
        && flag.as_os_str() == "--send"
    {
        match jobs::send_file(root, file) {
            Ok(s) => println!("{s}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // Kept until the end: a second start hands its files to this window instead.
    let lib = library::Library { root: root.clone() };
    let _window = match lib.claim() {
        Ok(None) if lib.hand_over(&args).is_ok() => return Ok(()),
        // Without locks on this disk the window still works; only a second one would not be noticed.
        lock => lock.ok().flatten(),
    };
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let (w, h, big) = lib.window().filter(|w| w.0 >= 940.0 && w.1 >= 620.0).unwrap_or((1180.0, 760.0, false));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Open TRscreen")
            .with_inner_size([w, h])
            .with_min_inner_size([940.0, 620.0])
            .with_maximized(big)
            .with_icon(icon)
            .with_drag_and_drop(true),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "TRscreen",
        options,
        Box::new(move |cc| {
            let mut app = Studio::new(&cc.egui_ctx, root)?;
            app.add_files(args);
            Ok(Box::new(app))
        }),
    )
}
