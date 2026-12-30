//! Things that went wrong once, tried in the real window.
mod common;
use common::*;
use eframe::egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Role, TouchPhase, ViewportCommand, ViewportEvent, vec2};
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;
use trscreen::{
    app::Part,
    library::{Current, Library},
};
use trscreen_core::look::{Content, LoopStyle, TextItem};

fn doc(h: &mut App) -> &mut trscreen::doc::Doc {
    h.state_mut().doc.as_mut().unwrap()
}

fn words(h: &mut App) -> Vec<String> {
    let texts = &doc(h).look.texts;
    texts.iter().filter_map(|t| if let Content::Text(s) = &t.content { Some(s.clone()) } else { None }).collect()
}

fn still(folder: &Folder, h: &mut App, name: &str) {
    let p = folder.0.join(format!("{name}.png"));
    scene(320, 240, 0.5).save(&p).unwrap();
    add(h, &p);
}

fn press(h: &mut App, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    h.step();
    h.step();
}

fn write(h: &mut App, text: &str) {
    h.event(Event::Text(text.into()));
    h.step();
    h.step();
}

#[test]
fn a_new_text_is_ready_to_write_and_undo_stays_inside_it() {
    let folder = Folder::new("words");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    still(&folder, &mut h, "One");
    // Also when a live text is selected, whose panel has no words.
    click(&mut h, "Clock");
    press(&mut h, "Text");
    h.step();
    write(&mut h, "Hello");
    assert_eq!(words(&mut h), ["Hello"]);
    press(&mut h, "Text");
    h.step();
    write(&mut h, "World");
    assert_eq!(words(&mut h), ["Hello", "World"]);

    // Ctrl+Z while writing in the second never brings the first one's words into it.
    for _ in 0..4 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.step();
        h.step();
        let now = words(&mut h);
        assert!(now[0] == "Hello" && now.get(1).is_none_or(|w| w != "Hello"), "{now:?}");
    }

    // Nor those of one that was deleted.
    doc(&mut h).look.texts.clear();
    press(&mut h, "Text");
    h.step();
    write(&mut h, "Secret");
    for _ in 0..80 {
        h.step();
    }
    click(&mut h, "Delete text");
    press(&mut h, "Text");
    h.step();
    write(&mut h, "New");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.step();
    h.step();
    assert_ne!(words(&mut h), ["Secret"]);
}

#[test]
fn dragging_a_row_of_the_list_moves_it_once() {
    let folder = Folder::new("rows");
    let mut h = app(&folder, [1180.0, 900.0], 1.0);
    still(&folder, &mut h, "One");
    for w in ["A", "B", "C"] {
        doc(&mut h).add(TextItem { content: Content::Text(w.into()), ..TextItem::default() }).unwrap();
    }
    doc(&mut h).selected = None;
    settle(&mut h);
    // On top is the last one. Take it down by one row and a bit, slowly.
    let from = h.get_by_label("Select C").rect().center();
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    let mut seen = Vec::new();
    for i in 0..=36 {
        h.hover_at(from + vec2(0.0, i as f32));
        h.step();
        let now = words(&mut h).concat();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    h.drop_at(from + vec2(0.0, 36.0));
    h.step();
    assert_eq!(seen, ["ABC", "ACB"]);
}

#[test]
fn a_turn_of_the_wheel_is_one_step_back() {
    let folder = Folder::new("wheel");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    still(&folder, &mut h, "One");
    let at = on_screen(&h, 100.0, 100.0);
    h.hover_at(at);
    h.step();
    for _ in 0..3 {
        let (delta, modifiers) = (vec2(0.0, 1.0), Modifiers::NONE);
        h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta,
            modifiers,
            source: MouseWheelSource::Wheel,
            phase: TouchPhase::Move,
        });
        for _ in 0..8 {
            h.step();
        }
    }
    for _ in 0..40 {
        h.step();
    }
    assert!(doc(&mut h).look.picture.zoom > 1.1);
    click(&mut h, "Undo");
    assert_eq!(doc(&mut h).look.picture.zoom, 1.0);
    assert!(!doc(&mut h).can_undo());
}

#[test]
fn the_film_strip_shows_what_is_under_the_pointer() {
    let folder = Folder::new("blend");
    let file = folder.0.join("Loop.gif");
    gif(&file, 60);
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    add(&mut h, &file);
    h.state_mut().playing = false;
    for (loop_style, speed) in [(LoopStyle::Restart, 1.0), (LoopStyle::Blend, 1.0), (LoopStyle::Blend, 2.0)] {
        let p = &mut doc(&mut h).look.picture;
        (p.loop_style, p.speed) = (loop_style, speed);
        settle(&mut h);
        let strip = h.get_by_label("Position").rect();
        let at = strip.left_center() + vec2(strip.width() * 0.6, 0.0);
        h.hover_at(at);
        h.step();
        h.drag_at(at);
        h.step();
        h.drop_at(at);
        h.step();
        let frame = h.state().frame_index();
        let d = doc(&mut h);
        let time = d.look.picture.moment(frame, d.clip.duration).time;
        assert!((time - 1.8).abs() < 0.12, "{loop_style:?} {speed}x shows {time}");
    }
}

#[test]
fn a_long_file_name_leaves_the_buttons_in_reach() {
    let folder = Folder::new("long");
    let file = folder.0.join("Loop.gif");
    gif(&file, 10);
    let mut h = app(&folder, [940.0, 620.0], 1.0);
    add(&mut h, &file);
    let question = || Part {
        path: PathBuf::from(format!("{}.mkv", "A very long name ".repeat(14))),
        seconds: 5025.0,
        start: 1200.0,
        length: 30.0,
        asked: Some(1200.0),
        picture: None,
    };
    h.state_mut().part = Some(question());
    settle(&mut h);
    let time_line = h.get_by_label("Position").rect();
    assert!(h.get_by_label("Add this part").rect().bottom() < time_line.top() - 24.0);
    click(&mut h, "Cancel");
    assert!(h.state().part.is_none());
    h.state_mut().part = Some(question());
    h.step();
    h.key_press(Key::Escape);
    h.step();
    h.step();
    assert!(h.state().part.is_none());
}

/// The window's answer to a click on its X: closed, or not.
fn close(h: &mut App) -> bool {
    let id = h.ctx.viewport_id();
    h.input_mut().viewports.entry(id).or_default().events.push(ViewportEvent::Close);
    h.step();
    let kept = h.output().viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::CancelClose));
    h.input_mut().viewports.entry(id).or_default().events.clear();
    !kept
}

#[test]
fn changes_that_cannot_be_saved_are_not_dropped_silently() {
    let folder = Folder::new("nosave");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    still(&folder, &mut h, "One");
    still(&folder, &mut h, "Two");
    let id = doc(&mut h).id.clone();
    let file = h.state().lib.folder(&id).join("look.json");
    // A folder in the file's place: writing it fails.
    let away = file.with_extension("away");
    std::fs::rename(&file, &away).unwrap();
    std::fs::create_dir_all(file.join("x")).unwrap();
    doc(&mut h).look.picture.mirror = true;
    click(&mut h, "Open One");
    assert_eq!(doc(&mut h).look.name, "Two");
    assert_eq!(h.state().problem.as_ref().unwrap().0, "Your changes could not be saved");
    click(&mut h, "OK");
    // The user can always leave: the second time goes ahead.
    assert!(close(&mut h));

    // When it works again, nothing is lost.
    std::fs::remove_dir_all(&file).unwrap();
    std::fs::rename(&away, &file).unwrap();
    until(&mut h, "saving", |s| s.at_rest());
    assert!(h.state().lib.look(&id).unwrap().picture.mirror);
}

#[test]
fn an_error_stays_while_the_next_file_comes_in() {
    let folder = Folder::new("mixed");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    let (bad, good) = (folder.0.join("bad.gif"), folder.0.join("Good.png"));
    std::fs::write(&bad, "not a gif").unwrap();
    scene(320, 240, 0.5).save(&good).unwrap();
    h.state_mut().add_files(vec![bad, good]);
    until(&mut h, "both", |s| s.doc.is_some() && s.at_rest());
    let (_, detail) = h.state().problem.clone().expect("the error is still there");
    assert!(detail.contains("bad.gif"), "{detail}");
}

#[test]
fn closing_waits_for_the_cooler() {
    let folder = Folder::new("close");
    let file = folder.0.join("Loop.gif");
    gif(&file, 60);
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    add(&mut h, &file);
    doc(&mut h).look.picture.speed = 0.25;
    until(&mut h, "saving", |s| s.at_rest());
    // Held up, so that it is surely still running.
    let hold = h.state().lib.sending().unwrap().unwrap();
    click(&mut h, "Show on cooler");
    assert!(!close(&mut h));
    h.step();
    assert!(h.state().closing && h.query_by_label("Close now").is_some());
    drop(hold);
    assert!(closes(&mut h));
    assert!(h.state().is_current().1);
    assert!(close(&mut h));
}

/// Whether the window closes by itself within some seconds.
fn closes(h: &mut App) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while std::time::Instant::now() < end {
        h.step();
        if h.output().viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::Close)) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    false
}

#[test]
fn close_now_never_waits() {
    let folder = Folder::new("now");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    still(&folder, &mut h, "One");
    // Somebody else is sending and does not get done.
    let _hold = h.state().lib.sending().unwrap().unwrap();
    click(&mut h, "Show on cooler");
    // It can be cancelled ...
    click(&mut h, "Cancel");
    until(&mut h, "the end of it", |s| s.bake.is_none());
    // ... and left.
    click(&mut h, "Show on cooler");
    assert!(!close(&mut h));
    settle(&mut h); // the card finds its size
    h.get_by_label("Close now").click();
    assert!(closes(&mut h));
    assert!(close(&mut h));
}

#[test]
fn closing_does_not_lose_a_question() {
    let folder = Folder::new("question");
    let Some(ffmpeg) = trscreen_core::clip::find_ffmpeg() else { return };
    let long = folder.0.join("Long.mp4");
    let args = ["-loglevel", "error", "-f", "lavfi", "-i", "color=size=64x48:rate=5:duration=90", "-pix_fmt", "yuv420p"];
    assert!(std::process::Command::new(ffmpeg).args(args).arg(&long).status().unwrap().success());
    let (first, last) = (folder.0.join("First.gif"), folder.0.join("Last.gif"));
    gif(&first, 5);
    gif(&last, 5);
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    h.state_mut().add_files(vec![first, long, last]);
    h.step();
    h.step();
    assert!(!close(&mut h));
    until(&mut h, "the question", |s| s.part.is_some());
    h.step();
    assert!(!h.state().closing && h.query_by_label("Add this part").is_some());
    click(&mut h, "Cancel");
    until(&mut h, "the last file", |s| s.cards.len() == 2 && s.at_rest());
}

/// What eframe does with a minimized window on Windows: `logic` alone. Gives back what the window was told.
fn hidden(h: &mut App, close: bool) -> Vec<ViewportCommand> {
    let mut raw = eframe::egui::RawInput::default();
    let v = raw.viewports.entry(raw.viewport_id).or_default();
    v.minimized = Some(true);
    v.events.extend(close.then_some(ViewportEvent::Close));
    let mut frame = eframe::Frame::_new_kittest();
    let out = h.ctx.clone().run_logic(&raw, |ctx| eframe::App::logic(h.state_mut(), ctx, &mut frame));
    out.viewport_commands.into_values().flatten().collect()
}

fn wait_for(h: &mut App, wanted: ViewportCommand) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while !hidden(h, false).contains(&wanted) {
        assert!(std::time::Instant::now() < end, "never came: {wanted:?}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn a_minimized_window_still_answers() {
    let folder = Folder::new("hidden");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    still(&folder, &mut h, "One");
    // Started again from the Start menu: the window comes forward.
    h.state().lib.hand_over(&[]).unwrap();
    wait_for(&mut h, ViewportCommand::Minimized(false));

    // Closed from the task bar while the cooler is being updated: finishes, then closes.
    let hold = h.state().lib.sending().unwrap().unwrap();
    click(&mut h, "Show on cooler");
    assert!(hidden(&mut h, true).contains(&ViewportCommand::CancelClose));
    drop(hold);
    wait_for(&mut h, ViewportCommand::Close);
    assert!(h.state().is_current().1);
}

#[test]
fn the_menu_of_a_look_is_no_wider_than_its_words_need() {
    let folder = Folder::new("menu");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    still(&folder, &mut h, "One");
    press(&mut h, "More for One");
    h.step();
    let row = h.get_by_role_and_label(Role::Button, "Duplicate").rect();
    assert!((100.0..200.0).contains(&row.width()), "{row:?}");
}

#[test]
fn the_window_goes_back_to_its_old_size() {
    let folder = Folder::new("size");
    let lib = Library::open(folder.0.clone()).unwrap();
    lib.set_window((1200.0, 800.0, true)).unwrap();
    let mut h = app(&folder, [2560.0, 1369.0], 1.0);
    let id = h.ctx.viewport_id();
    let v = h.input_mut().viewports.entry(id).or_default();
    v.maximized = Some(true);
    v.inner_rect = Some(eframe::egui::Rect::from_min_size(Default::default(), vec2(2560.0, 1369.0)));
    h.step();
    h.step();
    eframe::App::on_exit(h.state_mut(), None);
    assert_eq!(lib.window(), Some((1200.0, 800.0, true)));
}

#[test]
fn what_others_send_and_hand_over_shows_up() {
    let folder = Folder::new("others");
    let mut h = app(&folder, [1180.0, 760.0], 1.0);
    still(&folder, &mut h, "One");
    let id = doc(&mut h).id.clone();
    let file = folder.0.join("Sent.png");
    scene(320, 240, 0.2).save(&file).unwrap();

    // Another start of the program with a file.
    let lib = Library { root: folder.0.clone() };
    lib.hand_over(std::slice::from_ref(&file)).unwrap();
    until(&mut h, "the file", |s| s.cards.len() == 2 && s.at_rest());

    // `--send` in the meantime: the list and the mark follow.
    trscreen::jobs::send_file(folder.0.clone(), &file).unwrap();
    until(&mut h, "the list", |s| s.cards.len() == 3);
    let newest = h.state().cards[0].id.clone();
    until(&mut h, "the mark", |s| s.current.look == newest);
    assert_ne!(newest, id);
    assert_ne!(h.state().current, Current::default());
}
