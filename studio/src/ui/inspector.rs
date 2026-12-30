//! Everything about what is selected, on the right.
use crate::{
    Studio,
    app::Action,
    doc::{live, place},
    system,
    theme::{self, Range, segmented, slider, slider32},
};
use eframe::egui::{
    self, Align, Align2, Color32, ComboBox, Layout, Popup, PopupCloseBehavior, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
    WidgetInfo, vec2,
};
use egui_phosphor::regular as icon;
use trscreen_core::{
    live::{self as words, LiveKind},
    look::{Content, Edge, Fit, LoopStyle, Picture, TextItem},
};

const PERCENT: Range = Range { range: -1.0..=1.0, default: 0.0, scale: 100.0, decimals: 0, unit: "", log: false, clock: false };
const COLORS: [[u8; 3]; 8] =
    [[255, 255, 255], [16, 18, 22], [255, 94, 91], [255, 173, 66], [255, 226, 94], [88, 214, 141], [91, 157, 255], [196, 132, 252]];

fn icon_of(c: &Content) -> &'static str {
    match c {
        Content::Text(_) => icon::TEXT_T,
        Content::Live(k) => match k {
            LiveKind::Clock24 | LiveKind::Clock24Seconds | LiveKind::Clock12 | LiveKind::Clock12Seconds => icon::CLOCK,
            LiveKind::DateShort | LiveKind::DateLong | LiveKind::DateNumeric => icon::CALENDAR_BLANK,
            LiveKind::CpuLoad => icon::CPU,
            LiveKind::MemoryLoad => icon::MEMORY,
            LiveKind::GpuLoad | LiveKind::GpuTemp | LiveKind::GpuTempF => icon::GRAPHICS_CARD,
        },
    }
}

fn example(k: LiveKind) -> String {
    let mut s = String::new();
    words::text(k, &system::example(), &mut s);
    s
}

/// The kinds that show the same thing in another way.
fn relatives(k: LiveKind) -> Vec<LiveKind> {
    let same = icon_of(&Content::Live(k));
    LiveKind::ALL.into_iter().filter(|o| icon_of(&Content::Live(*o)) == same).collect()
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(text).font(theme::medium(12.5)).color(theme::QUIET));
}

fn swatches(ui: &mut Ui, color: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, c) in COLORS.into_iter().enumerate() {
            let (rect, r) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
            let names = ["White", "Black", "Red", "Orange", "Yellow", "Green", "Blue", "Purple"];
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, *color == c, names[i]));
            ui.painter().circle_filled(rect.center(), 9.0, Color32::from_rgb(c[0], c[1], c[2]));
            let ring = if *color == c { theme::ACCENT } else { theme::HOVER };
            ui.painter().circle_stroke(rect.center(), 10.5, Stroke::new(if *color == c { 2.0 } else { 1.0 }, ring));
            if r.clicked() {
                *color = c;
            }
        }
        ui.spacing_mut().interact_size = vec2(26.0, 22.0);
        ui.color_edit_button_srgb(color).on_hover_text("Any colour");
    });
}

impl Studio {
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(268.0);
            ui.add_space(8.0);
            self.add_row(ui);
            ui.add_space(6.0);
            let line = ui.available_rect_before_wrap();
            ui.painter().hline(line.left()..=line.left() + 268.0, line.top(), Stroke::new(1.0, theme::LINE));
            ui.add_space(8.0);
            if self.doc.as_ref().is_some_and(|d| d.text().is_some()) {
                self.text_panel(ui);
            } else {
                self.picture_panel(ui);
            }
            self.text_list(ui);
            ui.add_space(20.0);
        });
    }

    fn add_row(&mut self, ui: &mut Ui) {
        theme::title(ui, "Add");
        ui.horizontal_wrapped(|ui| {
            for (name, t) in [
                ("Text", TextItem::default()),
                ("Clock", live(LiveKind::Clock24)),
                ("Date", live(LiveKind::DateShort)),
                ("CPU", live(LiveKind::CpuLoad)),
                ("Memory", live(LiveKind::MemoryLoad)),
                ("Graphics", live(LiveKind::GpuTemp)),
            ] {
                if theme::chip(ui, icon_of(&t.content), name).clicked() {
                    self.actions.push(Action::Put(t));
                }
            }
        });
        section(ui, "Ready-made");
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Big clock", "Clock and date", "Stats"].into_iter().enumerate() {
                if theme::chip(ui, "", name).clicked() {
                    self.actions.push(Action::PutSet(i));
                }
            }
        });
    }

    fn picture_panel(&mut self, ui: &mut Ui) {
        let Some(d) = &mut self.doc else { return };
        let still = d.is_still();
        let p = &mut d.look.picture;
        theme::title(ui, "Picture");
        segmented(ui, &mut p.fit, &[(Fit::Fill, "Fill"), (Fit::Fit, "Fit"), (Fit::Stretch, "Stretch")]);
        slider32(
            ui,
            "Zoom",
            &mut p.zoom,
            &Range { range: 1.0..=8.0, default: 1.0, scale: 100.0, decimals: 0, unit: " %", log: true, clock: false },
        );
        ui.horizontal(|ui| {
            if theme::chip(ui, icon::ARROW_CLOCKWISE, "Turn").clicked() {
                p.turn = (p.turn + 1) % 4;
            }
            if theme::chip(ui, icon::FLIP_HORIZONTAL, "Mirror").clicked() {
                p.mirror = !p.mirror;
            }
        });
        if p.fit == Fit::Fit {
            section(ui, "Background");
            swatches(ui, &mut p.background);
        }
        section(ui, "Colour");
        for (name, v) in
            [("Brightness", &mut p.brightness), ("Contrast", &mut p.contrast), ("Saturation", &mut p.saturation), ("Warmth", &mut p.warmth)]
        {
            slider32(ui, name, v, &PERCENT);
        }
        if !still {
            section(ui, "Motion");
            slider(
                ui,
                "Speed",
                &mut p.speed,
                &Range { range: 0.25..=4.0, default: 1.0, scale: 1.0, decimals: 2, unit: "x", log: true, clock: false },
            );
            theme::quiet(ui, "When it ends");
            let choices = [(LoopStyle::Restart, "Restart"), (LoopStyle::BackAndForth, "Go back"), (LoopStyle::Blend, "Blend")];
            segmented(ui, &mut p.loop_style, &choices);
            theme::quiet(ui, "Pictures per second");
            segmented(ui, &mut p.fps, &[(10, "10"), (15, "15"), (20, "20"), (30, "30")]);
            theme::quiet(ui, "20 suits most videos. Higher is smoother and does a little more work.");
            theme::quiet(ui, "While a game or video fills the screen");
            segmented(ui, &mut p.in_games, &[(false, "Hold still"), (true, "Keep playing")]);
        }
        // Keeps the cut, the frame rate and what happens in games: those are not about the picture.
        let clean = Picture { start: p.start, end: p.end, fps: p.fps, in_games: p.in_games, ..Picture::default() };
        if *p != clean {
            ui.add_space(4.0);
            if theme::chip(ui, icon::ARROW_U_UP_LEFT, "Reset picture").clicked() {
                *p = clean;
            }
        }
    }

    fn text_panel(&mut self, ui: &mut Ui) {
        let focus = std::mem::take(&mut self.focus_words);
        let look = self.serial;
        let Some(t) = self.doc.as_mut().and_then(|d| d.text_mut()) else { return };
        let mut act = None;
        ui.horizontal(|ui| {
            theme::title(ui, if matches!(t.content, Content::Text(_)) { "Text" } else { "Live text" });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::icon_button(ui, icon::TRASH, "Delete text", true, false).clicked() {
                    act = Some(Action::DeleteText);
                }
                if theme::icon_button(ui, icon::COPY, "Duplicate text", true, false).clicked() {
                    act = Some(Action::DuplicateText);
                }
            });
        });
        // Every text has a field of its own, so that Ctrl+Z in one never brings back the words of another.
        let field = egui::Id::unique(("words", look, t.id));
        match &mut t.content {
            Content::Text(s) => {
                let edit =
                    TextEdit::multiline(s).id(field).desired_rows(1).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 8));
                let r = ui.add(edit.char_limit(200).hint_text("Write something")).accessible_name("Words");
                if focus {
                    r.request_focus();
                    let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(s.chars().count()));
                    let mut state = TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
                    state.cursor.set_char_range(Some(all));
                    TextEdit::store_state(ui.ctx(), r.id, state);
                }
            }
            Content::Live(k) => {
                let same = relatives(*k);
                if same.len() > 1 {
                    ComboBox::from_id_salt("format").width(268.0).selected_text(example(*k)).show_ui(ui, |ui| {
                        for o in same {
                            ui.selectable_value(k, o, example(o));
                        }
                    });
                }
                if k.needs_gpu() {
                    theme::quiet(ui, "Reads the graphics card every 2 seconds.");
                }
                let edit =
                    TextEdit::singleline(&mut t.prefix).id(field).char_limit(32).hint_text("Label before it").desired_width(f32::INFINITY);
                ui.add(edit.margin(egui::Margin::symmetric(10, 7))).accessible_name("Label");
            }
        }
        section(ui, "Letters");
        ui.horizontal(|ui| {
            font_button(ui, &mut t.font, &self.families, &mut self.font_search);
            if theme::icon_button(ui, icon::TEXT_B, "Bold", true, t.bold).clicked() {
                t.bold = !t.bold;
            }
            if theme::icon_button(ui, icon::TEXT_ITALIC, "Italic", true, t.italic).clicked() {
                t.italic = !t.italic;
            }
        });
        slider32(
            ui,
            "Size",
            &mut t.size,
            &Range { range: 8.0..=200.0, default: 48.0, scale: 1.0, decimals: 0, unit: "", log: true, clock: false },
        );
        swatches(ui, &mut t.color);
        slider32(
            ui,
            "Opacity",
            &mut t.opacity,
            &Range { range: 0.0..=1.0, default: 1.0, scale: 100.0, decimals: 0, unit: " %", log: false, clock: false },
        );
        section(ui, "Edge");
        segmented(ui, &mut t.edge, &[(Edge::None, "None"), (Edge::Outline, "Outline"), (Edge::Shadow, "Shadow")]);
        if t.edge != Edge::None {
            slider32(
                ui,
                "Edge size",
                &mut t.edge_size,
                &Range { range: 0.5..=8.0, default: 3.0, scale: 1.0, decimals: 1, unit: "", log: false, clock: false },
            );
            ui.push_id("edge", |ui| swatches(ui, &mut t.edge_color));
        }
        section(ui, "Place");
        place_grid(ui, t);
        self.actions.extend(act);
    }

    fn text_list(&mut self, ui: &mut Ui) {
        let Some(d) = &mut self.doc else { return };
        if d.look.texts.is_empty() {
            return;
        }
        ui.add_space(8.0);
        theme::title(ui, "Texts");
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut swap = None;
        // Last drawn is on top, so it is first in the list.
        for i in (0..d.look.texts.len()).rev() {
            let t = &mut d.look.texts[i];
            let words = match &t.content {
                Content::Text(s) => s.replace('\n', " "),
                Content::Live(k) => format!("{}{}", t.prefix, example(*k)),
            };
            let on = d.selected == Some(t.id);
            // Known by its text and not by its place, so that a drag keeps hold of it when the rows trade places.
            let (rect, _) = ui.allocate_exact_size(vec2(268.0, theme::ROW), Sense::hover());
            let r = ui.interact(rect, egui::Id::unique(("text row", t.id)), Sense::click_and_drag());
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, format!("Select {words}")));
            let eye = egui::Rect::from_min_size(rect.right_top() - vec2(theme::ROW, 0.0), vec2(theme::ROW, theme::ROW));
            if on || r.contains_pointer() {
                ui.painter().rect_filled(rect, 8, if on { theme::ACCENT.gamma_multiply(0.22) } else { theme::RAISED });
            }
            let ink = if t.visible { theme::TEXT } else { theme::QUIET.gamma_multiply(0.6) };
            ui.painter().text(rect.left_center() + vec2(16.0, 0.0), Align2::CENTER_CENTER, icon_of(&t.content), theme::icons(15.0), ink);
            let mut job = egui::text::LayoutJob::simple_singleline(words, theme::regular(13.0), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(eye.left() - rect.left() - 36.0);
            let words = ui.painter().layout_job(job);
            ui.painter().galley(rect.left_center() + vec2(32.0, -words.size().y / 2.0), words, ink);
            let mut small = ui.new_child(egui::UiBuilder::new().max_rect(eye).id_salt(("eye", t.id)));
            let (ico, name) = if t.visible { (icon::EYE, "Hide") } else { (icon::EYE_SLASH, "Show") };
            if theme::icon_button(&mut small, ico, name, true, false).clicked() {
                t.visible = !t.visible;
            }
            if r.clicked() {
                d.selected = if on { None } else { Some(t.id) };
            }
            if r.dragged()
                && let Some(p) = ui.input(|i| i.pointer.interact_pos())
            {
                if p.y < rect.top() - 4.0 {
                    swap = Some((i, i + 1));
                } else if p.y > rect.bottom() + 4.0 && i > 0 {
                    swap = Some((i, i - 1));
                }
            }
        }
        if let Some((a, b)) = swap.filter(|(_, b)| *b < d.look.texts.len()) {
            d.look.texts.swap(a, b);
            ui.ctx().request_repaint();
        }
    }
}

fn font_button(ui: &mut Ui, font: &mut String, families: &[String], search: &mut String) {
    let shown = if font.is_empty() { "Standard font" } else { font.as_str() };
    let mut job = egui::text::LayoutJob::simple_singleline(shown.into(), theme::regular(theme::BODY), theme::TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width(140.0);
    let r = ui.add_sized(vec2(268.0 - 2.0 * (theme::ROW + 8.0), theme::ROW), egui::Button::new(job)).accessible_name("Font");
    if r.clicked() {
        search.clear();
    }
    Popup::menu(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(230.0);
        let edit = ui.add(TextEdit::singleline(search).hint_text("Find a font").desired_width(f32::INFINITY));
        if r.clicked() {
            edit.request_focus();
        }
        let want = search.to_lowercase();
        let found: Vec<&String> = families.iter().filter(|f| f.to_lowercase().contains(&want)).collect();
        let mut chosen = None;
        ScrollArea::vertical().max_height(260.0).show_rows(ui, theme::ROW, found.len() + 1, |ui, rows| {
            for i in rows {
                let name = if i == 0 { "Standard font" } else { found[i - 1].as_str() };
                if theme::menu_item(ui, "", name).clicked() {
                    chosen = Some(if i == 0 { String::new() } else { name.to_owned() });
                }
            }
        });
        if let Some(c) = chosen {
            *font = c;
            ui.close();
        }
    });
}

fn place_grid(ui: &mut Ui, t: &mut TextItem) {
    let names = [["Top left", "Top", "Top right"], ["Left", "Middle", "Right"], ["Bottom left", "Bottom", "Bottom right"]];
    let (rect, _) = ui.allocate_exact_size(vec2(108.0, 81.0), Sense::hover());
    ui.painter().rect_filled(rect, 8, theme::WINDOW);
    ui.painter().rect_stroke(rect, 8, Stroke::new(1.0, theme::HOVER), StrokeKind::Inside);
    for (row, names) in names.into_iter().enumerate() {
        for (col, name) in names.into_iter().enumerate() {
            let cell = egui::Rect::from_min_size(rect.min + vec2(36.0 * col as f32, 27.0 * row as f32), vec2(36.0, 27.0));
            let r = ui.interact(cell, ui.scope_id().with(("place", row, col)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            let mut there = t.clone();
            place(&mut there, col, row);
            let on = there == *t;
            let color = if on || r.hovered() || r.has_focus() { theme::ACCENT } else { theme::QUIET.gamma_multiply(0.7) };
            ui.painter().rect_filled(egui::Rect::from_center_size(cell.center(), vec2(if on { 16.0 } else { 10.0 }, 4.0)), 2, color);
            if r.on_hover_text(name).clicked() {
                *t = there;
            }
        }
    }
}
