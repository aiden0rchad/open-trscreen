use crate::{
    Studio,
    app::Action,
    system::Status,
    theme::{self, Kind},
};
use eframe::egui::{self, Align, Key, Layout, RichText, Sense, TextEdit, Ui, vec2};
use egui_phosphor::regular as icon;

impl Studio {
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let tip = if self.library_open { "Hide my looks" } else { "Show my looks" };
            if theme::icon_button(ui, icon::SIDEBAR_SIMPLE, tip, true, false).clicked() {
                self.library_open = !self.library_open;
            }
            ui.add_space(4.0);
            self.name(ui);
            if let Some(d) = &self.doc {
                let key = if cfg!(target_os = "macos") { "⌘Z" } else { "Ctrl+Z" };
                if theme::icon_button(ui, icon::ARROW_U_UP_LEFT, "Undo", d.can_undo(), false).on_hover_text(key).clicked() {
                    self.actions.push(Action::Undo);
                }
                if theme::icon_button(ui, icon::ARROW_U_UP_RIGHT, "Redo", d.can_redo(), false).clicked() {
                    self.actions.push(Action::Redo);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.primary(ui);
                ui.add_space(8.0);
                self.status_text(ui);
            });
        });
    }

    fn name(&mut self, ui: &mut Ui) {
        let Some(d) = &mut self.doc else {
            ui.label(RichText::new("Open TRscreen").font(theme::semibold(15.0)));
            return;
        };
        let font = theme::semibold(15.0);
        let width = ui.painter().layout_no_wrap(d.look.name.clone(), font.clone(), theme::TEXT).size().x;
        let edit = TextEdit::singleline(&mut d.look.name)
            .id(egui::Id::unique(("look name", &d.id)))
            .font(font)
            .char_limit(60)
            .hint_text("Name")
            .margin(egui::Margin::symmetric(8, 5))
            .frame(egui::Frame::new())
            .align(egui::Align2::LEFT_CENTER)
            .desired_width((width + 8.0).clamp(60.0, 260.0));
        let r = ui.add(edit).accessible_name("Look name").on_hover_text("Click to rename");
        if r.hovered() || r.has_focus() {
            ui.painter().rect_stroke(r.rect, 8, egui::Stroke::new(1.0, theme::HOVER), egui::StrokeKind::Outside);
        }
        if std::mem::take(&mut self.focus_name) {
            r.request_focus();
        }
        if r.lost_focus() && d.look.name.trim().is_empty() {
            d.look.name = "New look".into();
        }
        if r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) {
            r.surrender_focus();
        }
    }

    fn primary(&mut self, ui: &mut Ui) {
        if self.doc.is_none() {
            return;
        }
        let width = 156.0;
        if let Some(job) = &self.bake {
            if theme::icon_button(ui, icon::X, "Cancel", true, false).clicked() {
                job.cancel();
            }
            theme::big_button(ui, "", &format!("Preparing {} %", job.percent()), Kind::Plain, Some(job.percent() as f32 / 100.0), width);
            return;
        }
        let (ico, text, kind) = match self.is_current() {
            (_, true) => (icon::CHECK, "On the cooler", Kind::Done),
            (true, false) => ("", "Update cooler", Kind::Primary),
            _ => ("", "Show on cooler", Kind::Primary),
        };
        let key = if cfg!(target_os = "macos") { "⌘Enter" } else { "Ctrl+Enter" };
        let tip = if kind == Kind::Done { "Send it once more" } else { key };
        if theme::big_button(ui, ico, text, kind, None, width).on_hover_text(tip).clicked() {
            self.actions.push(Action::Send);
        }
    }

    fn status_text(&mut self, ui: &mut Ui) {
        let (text, color) = match self.status {
            Status::Connected => ("Cooler connected", theme::GOOD),
            Status::NotFound => ("Cooler screen not found", theme::DANGER),
            Status::Trcc => ("TRCC is open and using the screen", theme::WARN),
            Status::Starting => ("Looking for the cooler", theme::QUIET),
            Status::NotRunning => ("Player is not running", theme::WARN),
            Status::NotInstalled => ("Player is not installed", theme::WARN),
            Status::PreviewOnly => ("Preview only on this computer", theme::QUIET),
        };
        if self.status == Status::NotRunning && theme::chip(ui, icon::PLAY, "Start").clicked() {
            self.actions.push(Action::StartPlayer);
        }
        theme::quiet(ui, text);
        let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, color);
    }
}
