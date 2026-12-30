//! Pictures of the real window, for looking at: target/shots/*.png
mod common;
use common::*;
use eframe::egui::{HoveredFile, vec2};
use egui_kittest::kittest::Queryable;
use trscreen::app::Part;

fn shot(h: &mut App, name: &str) {
    settle(h);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&dir).unwrap();
    h.render().unwrap().save(dir.join(format!("{name}.png"))).unwrap();
}

#[test]
fn shots() {
    let folder = Folder::new("shots");
    let mut h = app(&folder, [1180.0, 760.0], 1.5);
    shot(&mut h, "empty");
    click(&mut h, "Add sample Radar");
    until(&mut h, "the sample", |s| s.cards.len() == 1 && s.at_rest());
    for i in [2, 0] {
        let n = h.state().cards.len();
        h.state_mut().actions.push(trscreen::app::Action::AddSample(i));
        until(&mut h, "the sample", |s| s.cards.len() > n && s.at_rest());
    }
    h.state_mut().playing = false;
    h.state_mut().position = 2.2;
    settle(&mut h);
    shot(&mut h, "sample-open");
    while let Some(id) = h.state().cards.first().map(|c| c.id.clone()) {
        h.state_mut().actions.push(trscreen::app::Action::Delete(id.clone()));
        until(&mut h, "deleting", |s| s.cards.iter().all(|c| c.id != id));
    }
    for (name, frames) in [("City rain", 8), ("Night drive", 10), ("Dusk hills", 40)] {
        let file = folder.0.join(format!("{name}.gif"));
        gif(&file, frames);
        add(&mut h, &file);
    }
    h.state_mut().playing = false;
    h.state_mut().position = 0.7;
    shot(&mut h, "picture");
    click(&mut h, "Show on cooler");
    until(&mut h, "baking", |s| s.is_current().1);
    click(&mut h, "Clock and date");
    shot(&mut h, "text-selected");
    let gone = on_screen(&h, 4.0, 4.0);
    h.hover_at(gone);
    let id = h.state().doc.as_ref().unwrap().look.texts[0].id;
    h.state_mut().doc.as_mut().unwrap().selected = Some(id);
    settle(&mut h);
    let (a, b) = (on_screen(&h, 160.0, 98.0), on_screen(&h, 163.0, 80.0));
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    h.hover_at(b);
    shot(&mut h, "dragging");
    h.drop_at(b);
    h.step();
    h.state_mut().doc.as_mut().unwrap().selected = None;
    h.state_mut().doc.as_mut().unwrap().look.picture.start = 0.4;
    h.state_mut().doc.as_mut().unwrap().look.picture.end = 1.5;
    shot(&mut h, "trimmed");

    h.input_mut().hovered_files.push(HoveredFile::default());
    shot(&mut h, "drop-over");
    h.input_mut().hovered_files.clear();
    h.state_mut().part = Some(Part {
        path: "Long film.mkv".into(),
        seconds: 5025.0,
        start: 1200.0,
        length: 30.0,
        asked: Some(1200.0),
        picture: h.state().screen.clone(),
    });
    shot(&mut h, "long-video");
    h.state_mut().part = None;
    h.state_mut().problem = Some(("This file could not be read as a video".into(), "moov atom not found".into()));
    shot(&mut h, "error");
    h.state_mut().problem = None;
    h.state_mut().closing = true;
    let hold = h.state().lib.sending().unwrap().unwrap();
    h.state_mut().doc.as_mut().unwrap().look.picture.mirror = true;
    h.state_mut().actions.push(trscreen::app::Action::Send);
    shot(&mut h, "closing");
    h.state_mut().closing = false;
    drop(hold);
    until(&mut h, "baking", |s| s.bake.is_none());
    h.state_mut().doc.as_mut().unwrap().look.texts.clear();
    for name in ["CPU", "Memory", "Graphics"] {
        click(&mut h, name);
    }
    shot(&mut h, "three-readings");
    h.set_size(vec2(940.0, 620.0));
    shot(&mut h, "small-window");
    assert!(h.query_by_label("Cooler screen").is_some());
}
