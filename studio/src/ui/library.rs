use crate::{
    Studio,
    app::Action,
    jobs,
    samples::{SAMPLES, Screen},
    theme,
};
use eframe::egui::{self, Align2, Rect, Role, ScrollArea, Sense, TextureOptions, Ui, WidgetInfo, pos2, vec2};
use egui_phosphor::regular as icon;

const WIDE: f32 = 184.0;

impl Studio {
    pub(super) fn library(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        theme::title(ui, "My looks");
        ui.add_space(2.0);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(WIDE);
            self.add_card(ui);
            ui.add_space(4.0);
            for i in 0..self.cards.len() {
                self.card(ui, i);
            }
            self.sample_list(ui);
            if !self.trcc.is_empty() {
                self.trcc_list(ui);
            }
            ui.add_space(16.0);
        });
    }

    fn add_card(&mut self, ui: &mut Ui) {
        let (rect, r) = ui.allocate_exact_size(vec2(WIDE, 64.0), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Add video, GIF or picture"));
        let hot = r.hovered() || r.has_focus();
        if hot {
            ui.painter().rect_filled(rect, 4, theme::RAISED);
        }
        theme::dashed(ui, rect, if hot { theme::ACCENT } else { theme::HOVER });
        let ink = if hot { theme::TEXT } else { theme::QUIET };
        ui.painter().text(rect.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, icon::PLUS, theme::icons(18.0), theme::ACCENT);
        ui.painter().text(rect.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, "Video, GIF or picture", theme::regular(12.5), ink);
        if r.on_hover_text(if cfg!(target_os = "macos") { "⌘O" } else { "Ctrl+O" }).clicked() {
            self.actions.push(Action::Choose);
        }
    }

    fn thumb(&mut self, ui: &Ui, id: &str) -> Option<egui::TextureId> {
        if !self.thumbs.contains_key(id) {
            let t = jobs::load_thumb(&self.lib, id).map(|i| ui.ctx().load_texture(format!("thumb {id}"), i, TextureOptions::LINEAR));
            self.thumbs.insert(id.into(), t);
        }
        self.thumbs[id].as_ref().map(|t| t.id())
    }

    fn card(&mut self, ui: &mut Ui, i: usize) {
        let card = self.cards[i].clone();
        let open = self.doc.as_ref().is_some_and(|d| d.id == card.id);
        // The open look's name is the one being typed.
        let name = self.doc.as_ref().filter(|_| open).map_or(card.name, |d| d.look.name.clone());
        let (rect, r) = ui.allocate_exact_size(vec2(WIDE, WIDE * 0.75 + 30.0), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, open, format!("Open {name}")));
        let picture = Rect::from_min_size(rect.min, vec2(WIDE, WIDE * 0.75)).shrink(3.0);
        if !ui.is_rect_visible(rect) {
            return;
        }
        ui.painter().rect_filled(picture, 8, theme::RAISED);
        if let Some(t) = self.thumb(ui, &card.id) {
            egui::Image::new((t, picture.size())).corner_radius(8).paint_at(ui, picture);
        }
        let hot = r.contains_pointer() || r.has_focus();
        if open || hot {
            let color = if open { theme::ACCENT } else { theme::HOVER };
            ui.painter().rect_stroke(picture, 8, egui::Stroke::new(2.0, color), egui::StrokeKind::Outside);
        }
        if card.id == self.current.look {
            let words = ui.painter().layout_no_wrap("On cooler".into(), theme::medium(11.0), theme::ON_ACCENT);
            let tag = Rect::from_min_size(picture.min + vec2(7.0, 7.0), words.size() + vec2(12.0, 6.0));
            ui.painter().rect_filled(tag, 6, theme::ACCENT);
            ui.painter().galley(tag.min + vec2(6.0, 3.0), words, theme::ON_ACCENT);
        }
        let more = Rect::from_min_size(pos2(picture.right() - 26.0, picture.bottom() + 3.0), vec2(26.0, 26.0));
        let label =
            Rect::from_min_max(pos2(picture.left() + 1.0, picture.bottom() + 3.0), pos2(more.left() - 4.0, picture.bottom() + 29.0));
        let mut words =
            egui::text::LayoutJob::simple_singleline(name.clone(), theme::medium(13.0), if open { theme::TEXT } else { theme::QUIET });
        words.wrap = egui::text::TextWrapping::truncate_at_width(label.width());
        let words = ui.painter().layout_job(words);
        ui.painter().galley(pos2(label.left(), label.center().y - words.size().y / 2.0), words, theme::TEXT);

        let dots = ui.interact(more, r.id.with("more"), Sense::click());
        dots.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("More for {name}")));
        if hot || dots.hovered() || dots.has_focus() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&dots)) {
            if dots.hovered() {
                ui.painter().rect_filled(more, 6, theme::HOVER);
            }
            ui.painter().text(more.center(), Align2::CENTER_CENTER, icon::DOTS_THREE, theme::icons(18.0), theme::TEXT);
        }
        let mut chosen = None;
        let menu = |ui: &mut Ui| {
            ui.set_width(150.0);
            for (ico, text, a) in [
                (icon::PENCIL_SIMPLE, "Rename", Action::Rename(card.id.clone())),
                (icon::COPY, "Duplicate", Action::Duplicate(card.id.clone())),
                (icon::TRASH, "Delete", Action::Delete(card.id.clone())),
            ] {
                if theme::menu_item(ui, ico, text).clicked() {
                    chosen = Some(a);
                }
            }
        };
        if egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&dots)) || dots.clicked() {
            egui::Popup::menu(&dots).show(menu);
        } else {
            egui::Popup::context_menu(&r).show(menu);
        }
        if r.clicked() {
            chosen = Some(Action::Open(card.id));
        }
        self.actions.extend(chosen);
    }

    /// The screens that come with the program, open from the start while there is nothing else to see.
    fn sample_list(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        let open = self.samples_open || self.cards.is_empty();
        let arrow = if open { icon::CARET_DOWN } else { icon::CARET_RIGHT };
        if theme::menu_item(ui, arrow, "Samples").clicked() {
            self.samples_open = !open;
        }
        if !open {
            return;
        }
        if self.sample_thumbs.is_empty() {
            let load = |s: &Screen| ui.ctx().load_texture(s.name, jobs::picture(s.thumb).unwrap_or_default(), TextureOptions::LINEAR);
            self.sample_thumbs = SAMPLES.iter().map(load).collect();
        }
        ui.add_space(2.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        for (row, pair) in SAMPLES.chunks(2).enumerate() {
            ui.horizontal(|ui| {
                for (i, sample) in pair.iter().enumerate() {
                    let wide = (WIDE - 8.0) / 2.0;
                    let (rect, r) = ui.allocate_exact_size(vec2(wide, wide * 0.75 + 18.0), Sense::click());
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Add sample {}", sample.name)));
                    let picture = Rect::from_min_size(rect.min, vec2(wide, wide * 0.75)).shrink(2.0);
                    let hot = r.hovered() || r.has_focus();
                    egui::Image::new((self.sample_thumbs[row * 2 + i].id(), picture.size())).corner_radius(6).paint_at(ui, picture);
                    if hot {
                        ui.painter().rect_stroke(picture, 6, egui::Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Outside);
                    }
                    let ink = if hot { theme::TEXT } else { theme::QUIET };
                    ui.painter().text(rect.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_CENTER, sample.name, theme::regular(12.0), ink);
                    if r.on_hover_text("Add to my looks").clicked() {
                        self.actions.push(Action::AddSample(row * 2 + i));
                    }
                }
            });
        }
    }

    fn trcc_list(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        let arrow = if self.trcc_open { icon::CARET_DOWN } else { icon::CARET_RIGHT };
        if theme::menu_item(ui, arrow, "From TRCC").clicked() {
            self.trcc_open = !self.trcc_open;
        }
        if self.trcc_open {
            for (name, path) in &self.trcc {
                if theme::menu_item(ui, "", name).on_hover_text("Add a copy to my looks").clicked() {
                    self.actions.push(Action::Add(path.clone()));
                }
            }
        }
    }
}
