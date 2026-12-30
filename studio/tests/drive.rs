//! The whole way through, with the real window: add a GIF, change things, undo, send it to the cooler.
mod common;
use common::*;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use trscreen_core::{FRAME_BYTES, live::LiveKind, look::Content, reel::Reel, render};

#[test]
fn from_a_gif_to_the_cooler() {
    let folder = Folder::new("drive");
    let file = folder.0.join("Dusk hills.gif");
    gif(&file, 24);
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    h.step();
    assert!(h.query_by_label("Choose a file").is_some());
    add(&mut h, &file);
    let look = |h: &App| h.state().doc.as_ref().unwrap().look.clone();
    assert_eq!(look(&h).name, "Dusk hills");
    assert_eq!(h.state().cards.len(), 1);
    assert_eq!(look(&h).picture.fps, 20);

    // A clock, dragged to near the middle of the bottom: it snaps to the centre line.
    click(&mut h, "Clock");
    settle(&mut h);
    let from = on_screen(&h, 160.0, 120.0);
    let to = on_screen(&h, 162.0, 190.0);
    drag(&mut h, from, to);
    let t = look(&h).texts[0].clone();
    assert_eq!(t.content, Content::Live(LiveKind::Clock24));
    assert_eq!((t.x, (t.y - 190.0).abs() < 1.5), (160.0, true), "{t:?}");

    // One undo takes back the whole drag, the next the clock.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.step();
    h.step();
    assert_eq!(look(&h).texts[0].y, 120.0);
    click(&mut h, "Undo");
    assert!(look(&h).texts.is_empty());
    click(&mut h, "Redo");
    click(&mut h, "Redo");
    assert_eq!(look(&h).texts[0], t);

    // Zoom around a point, move the picture, turn it, change a colour.
    settle(&mut h);
    let corner = on_screen(&h, 20.0, 20.0);
    h.hover_at(corner);
    h.step();
    h.event(eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: eframe::egui::vec2(0.0, 120.0),
        modifiers: Modifiers::NONE,
        source: eframe::egui::MouseWheelSource::Wheel,
        phase: eframe::egui::TouchPhase::Move,
    });
    settle(&mut h);
    assert!(look(&h).picture.zoom > 1.2, "{}", look(&h).picture.zoom);
    let before = look(&h).picture.pan_x;
    let to = on_screen(&h, 60.0, 20.0);
    drag(&mut h, corner, to);
    assert!(look(&h).picture.pan_x > before);
    h.key_press(Key::Escape);
    h.step();
    h.step();
    let slider = h.get_all_by_label("Brightness").last().unwrap().rect();
    drag(&mut h, slider.center(), slider.center() + eframe::egui::vec2(60.0, 0.0));
    let b = look(&h).picture.brightness;
    assert!(b > 0.2 && b < 0.9, "{b}");

    // Everything is on disk without a save button.
    until(&mut h, "saving", |s| s.at_rest());
    assert_eq!(h.state().lib.look(&h.state().cards[0].id).unwrap(), look(&h));

    // Send it, and check what the player will read.
    click(&mut h, "Show on cooler");
    until(&mut h, "baking", |s| s.is_current().1);
    assert!(h.query_by_label_contains("On the cooler").is_some());
    let reel = Reel::open(&h.state().lib.reel()).unwrap();
    assert_eq!((reel.frames, reel.items.len()), (24, 1));
    let mut frame = vec![0; FRAME_BYTES];
    reel.read_frame(5, &mut frame).unwrap();
    let d = h.state().doc.as_ref().unwrap();
    let mut wanted = vec![0; FRAME_BYTES];
    render::to_panel(&render::picture(&d.look.picture, &d.clip, 5).unwrap(), &mut wanted);
    assert!(frame == wanted, "the cooler shows something else than the editor");

    // A new name changes nothing on the cooler; a new look does.
    h.state_mut().doc.as_mut().unwrap().look.name = "Evening".into();
    h.step();
    assert!(h.state().is_current().1);
    h.state_mut().doc.as_mut().unwrap().look.picture.mirror = true;
    h.step();
    h.step();
    assert!(h.query_by_label("Update cooler").is_some());
}

#[test]
fn looks_come_and_go() {
    let folder = Folder::new("cards");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    for name in ["One.png", "Two.png"] {
        let p = folder.0.join(name);
        scene(320, 240, 0.5).save(&p).unwrap();
        add(&mut h, &p);
    }
    let names = |h: &App| h.state().cards.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&h), ["Two", "One"]);
    // Stills have no time line.
    assert!(h.query_by_label("Pause").is_none());

    click(&mut h, "Open One");
    assert_eq!(h.state().doc.as_ref().unwrap().look.name, "One");
    click(&mut h, "More for One");
    settle(&mut h);
    h.get_by_label_contains("Delete").click();
    settle(&mut h);
    assert_eq!(names(&h), ["Two"]);
    assert_eq!(h.state().doc.as_ref().unwrap().look.name, "Two");
    h.get_all_by_label("Undo").last().unwrap().click();
    settle(&mut h);
    assert_eq!(names(&h), ["Two", "One"]);
    assert_eq!(h.state().doc.as_ref().unwrap().look.name, "One");

    // A file that is not a picture says so, and nothing is left behind.
    let bad = folder.0.join("bad.gif");
    std::fs::write(&bad, "not a gif").unwrap();
    h.state_mut().add_files(vec![bad]);
    until(&mut h, "the error", |s| s.problem.is_some());
    assert_eq!(std::fs::read_dir(folder.0.join("Incoming")).unwrap().count(), 0);
    click(&mut h, "OK");
    assert!(h.state().problem.is_none());
}

#[test]
fn an_idle_window_does_nothing() {
    let folder = Folder::new("idle");
    let p = folder.0.join("Still.png");
    scene(320, 240, 0.5).save(&p).unwrap();
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    add(&mut h, &p);
    until(&mut h, "rest", |s| s.at_rest() && !s.families.is_empty());
    settle(&mut h);
    let wait = h.output().viewport_output.values().map(|v| v.repaint_delay).min().unwrap();
    let why = h.ctx.repaint_causes();
    assert!(wait > std::time::Duration::from_secs(60), "asks for a new frame after {wait:?}: {why:?}");
}
