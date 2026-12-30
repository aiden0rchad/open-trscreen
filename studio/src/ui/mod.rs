//! What is on the window. Each area is one file.
mod inspector;
mod library;
mod stage;
mod timeline;
mod top;

use crate::{Studio, app::Action, theme};
use eframe::egui::{self, Align2, Area, Color32, Frame, Id, LayerId, Margin, Order, Panel, Stroke, Ui, vec2};

/// What the pointer is holding on the stage or the timeline.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Hold {
    #[default]
    None,
    Picture,
    /// Text, and from the pointer to the text's own place.
    Text(u64, [f32; 2]),
    /// Text, its size and the pointer's distance when the drag began.
    Size(u64, f32, f32),
    Start,
    End,
    Playhead,
}

impl Studio {
    pub(crate) fn draw(&mut self, ui: &mut Ui) {
        let plain = |fill: Color32, m: Margin| Frame::new().fill(fill).inner_margin(m);
        Panel::top("top")
            .exact_size(56.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(plain(theme::PANEL, Margin::symmetric(16, 0)))
            .show(ui, |ui| self.top_bar(ui));
        if self.library_open {
            Panel::left("library")
                .exact_size(216.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(plain(theme::PANEL, Margin { left: 16, right: 4, top: 4, bottom: 0 }))
                .show(ui, |ui| self.library(ui));
        }
        if self.doc.is_some() {
            Panel::right("inspector")
                .exact_size(300.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(plain(theme::PANEL, Margin { left: 16, right: 4, top: 4, bottom: 0 }))
                .show(ui, |ui| self.inspector(ui));
            if self.doc.as_ref().is_some_and(|d| !d.is_still()) {
                Panel::bottom("timeline")
                    .exact_size(92.0)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(plain(theme::WINDOW, Margin { left: 24, right: 24, top: 0, bottom: 18 }))
                    .show(ui, |ui| self.timeline(ui));
            }
        }
        egui::CentralPanel::no_frame().frame(plain(theme::WINDOW, Margin::same(24))).show(ui, |ui| self.stage(ui));
        self.toast_box(ui);
        self.drop_overlay(ui);
    }

    fn toast_box(&mut self, ui: &mut Ui) {
        let Some(t) = &self.toast else { return };
        Area::new(Id::unique("toast")).order(Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0)).show(ui.ctx(), |ui| {
            let frame = Frame::new().fill(theme::HOVER).corner_radius(10).inner_margin(Margin::symmetric(16, 8));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(&t.text);
                    if let Some(id) = &t.undo
                        && ui.add(egui::Button::new(egui::RichText::new("Undo").color(theme::ACCENT)).frame(false)).clicked()
                    {
                        self.actions.push(Action::Restore(id.clone()));
                    }
                });
            });
        });
    }

    fn drop_overlay(&self, ui: &Ui) {
        if ui.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let all = ui.ctx().content_rect();
        let p = ui.ctx().layer_painter(LayerId::new(Order::Foreground, Id::unique("drop")));
        p.rect_filled(all, 0, theme::WINDOW.gamma_multiply(0.95));
        p.rect_stroke(all.shrink(20.0), 16, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Inside);
        p.text(
            all.center() - vec2(0.0, 26.0),
            Align2::CENTER_CENTER,
            egui_phosphor::regular::UPLOAD_SIMPLE,
            theme::regular(40.0),
            theme::ACCENT,
        );
        p.text(all.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, "Drop to add", theme::semibold(20.0), theme::TEXT);
    }
}
