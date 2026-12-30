//! The cooler screen in the middle: drag, zoom and place things directly on it.
use super::Hold;
use crate::{
    Studio,
    app::Action,
    doc::{drag_picture, snap, zoom_at},
    jobs,
    theme::{self, Kind},
};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Frame, Margin, Pos2, Rect, Role, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};
use egui_phosphor::regular as icon;
use trscreen_core::{
    live::Align,
    look::{Content, Picture},
};

const W: f32 = 320.0;
const H: f32 = 240.0;
/// How close, in window points, something has to be to be grabbed or to snap.
const NEAR: f32 = 7.0;

impl Studio {
    pub(super) fn stage(&mut self, ui: &mut Ui) {
        let room = ui.available_rect_before_wrap();
        if self.doc.is_none() {
            if self.import.is_none() && self.part.is_none() && self.problem.is_none() {
                self.empty(ui, room);
            }
        } else {
            self.screen(ui, room);
        }
        // One card at a time, over the screen.
        if self.closing {
            self.leaving(ui, room);
        } else if self.part.is_some() {
            self.which_part(ui, room);
        } else if self.import.is_some() {
            self.importing(ui, room);
        } else if self.problem.is_some() {
            self.problem_card(ui, room);
        }
    }

    fn empty(&mut self, ui: &mut Ui, room: Rect) {
        let size = room.size().min(vec2(640.0, 440.0));
        let rect = Rect::from_center_size(room.center(), size);
        let r = ui.interact(rect, ui.scope_id().with("empty"), Sense::click());
        ui.painter().rect_filled(rect, 16, if r.hovered() { theme::RAISED } else { theme::PANEL });
        theme::dashed(ui, rect.shrink(14.0), if r.hovered() { theme::ACCENT } else { theme::HOVER });
        let c = rect.center();
        let p = ui.painter();
        p.text(c - vec2(0.0, 92.0), Align2::CENTER_CENTER, icon::FILM_STRIP, theme::icons(44.0), theme::ACCENT);
        p.text(c - vec2(0.0, 40.0), Align2::CENTER_CENTER, "Drop a video, GIF or picture here", theme::semibold(20.0), theme::TEXT);
        p.text(c + vec2(0.0, 72.0), Align2::CENTER_CENTER, "MP4, MOV, MKV, WebM, GIF, WebP, PNG, JPG", theme::regular(12.5), theme::QUIET);
        p.text(c + vec2(0.0, 100.0), Align2::CENTER_CENTER, "Or start with a sample on the left", theme::medium(13.0), theme::ACCENT);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(c + vec2(0.0, 18.0), vec2(160.0, 34.0))));
        if theme::big_button(&mut inner, "", "Choose a file", Kind::Primary, None, 160.0).clicked() || r.clicked() {
            self.actions.push(Action::Choose);
        }
    }

    fn screen(&mut self, ui: &mut Ui, room: Rect) {
        let room = Rect::from_min_max(room.min, room.max - vec2(0.0, 22.0));
        let bezel = 12.0;
        let s = ((room.width() - 2.0 * bezel) / W).min((room.height() - 2.0 * bezel) / H).clamp(0.5, 3.0);
        let rect = Rect::from_center_size(room.center(), vec2(W * s, H * s));
        let p = ui.painter();
        p.rect_filled(rect.expand(bezel), 16, Color32::from_rgb(0x08, 0x09, 0x0B));
        p.rect_stroke(rect.expand(bezel), 16, Stroke::new(1.0, theme::LINE), StrokeKind::Outside);
        if let Some(t) = &self.screen {
            egui::Image::new((t.id(), rect.size())).corner_radius(5).paint_at(ui, rect);
        }
        let r = ui.interact(rect, egui::Id::unique("stage"), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Cooler screen"));
        self.touch(ui, &r, rect, s);
        let hint = "Drag to move, scroll to zoom, double click to centre";
        let below = pos2(room.center().x, (rect.bottom() + bezel + 16.0).min(room.bottom() + 12.0));
        ui.painter().text(below, Align2::CENTER_CENTER, hint, theme::regular(12.0), theme::QUIET.gamma_multiply(0.8));
    }

    fn touch(&mut self, ui: &mut Ui, r: &egui::Response, rect: Rect, s: f32) {
        let Some(d) = &mut self.doc else { return };
        let size = (d.clip.width, d.clip.height);
        let to_screen = |p: Pos2| [(p.x - rect.left()) / s, (p.y - rect.top()) / s];
        let to_window = |b: [f32; 4]| Rect::from_min_max(rect.min + vec2(b[0], b[1]) * s, rect.min + vec2(b[2], b[3]) * s);
        // The outlines belong to the last finished picture; follow the text to where it is now.
        let boxes: Vec<(u64, [f32; 4])> = self
            .outlines
            .iter()
            .filter_map(|(id, [x, y], b)| {
                let t = d.look.texts.iter().find(|t| t.id == *id && t.visible)?;
                let (dx, dy) = (t.x - x, t.y - y);
                Some((*id, [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy]))
            })
            .collect();
        let bounds = |id: u64| boxes.iter().find(|b| b.0 == id).map(|b| b.1);
        let under = |p: Pos2| boxes.iter().rev().find(|(_, b)| to_window(*b).expand(4.0).contains(p)).map(|b| b.0);
        let handle = d.selected.and_then(bounds).map(|b| to_window(b).expand(5.0).right_bottom());
        let on_handle = |p: Pos2| handle.is_some_and(|h| h.distance(p) <= NEAR + 3.0);
        let hover = r.hover_pos();

        if r.drag_started()
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            let [x, y] = to_screen(at);
            self.hold = if let Some(t) = d.text().filter(|_| on_handle(at)) {
                Hold::Size(t.id, t.size, (x - t.x).hypot(y - t.y).max(4.0))
            } else if let Some(id) = under(at) {
                d.selected = Some(id);
                d.text().map_or(Hold::None, |t| Hold::Text(id, [t.x - x, t.y - y]))
            } else {
                Hold::Picture
            };
        }
        let mut guides = [None, None];
        if r.dragged()
            && let Some(at) = r.interact_pointer_pos()
        {
            let [x, y] = to_screen(at);
            match self.hold {
                Hold::Picture => {
                    let by = r.drag_delta() / s;
                    drag_picture(&mut d.look.picture, size, by.x, by.y);
                }
                Hold::Text(id, off) => {
                    let free = ui.input(|i| i.modifiers.alt);
                    if let (Some(b), Some(t)) = (bounds(id), d.text_mut()) {
                        let (nx, ny) = (x + off[0], y + off[1]);
                        let (mx, my) = (nx - t.x, ny - t.y);
                        // Line up the text's own middle, not that of the digits it happens to show now.
                        let half = [(b[2] - b[0]) / 2.0, (b[3] - b[1]) / 2.0];
                        let (lo, hi) = if t.align == Align::Center { (t.x - half[0], t.x + half[0]) } else { (b[0], b[2]) };
                        let moved = [lo + mx, t.y - half[1] + my, hi + mx, t.y + half[1] + my];
                        let ([sx, sy], lines) = if free { Default::default() } else { snap(moved, NEAR / s) };
                        (t.x, t.y) = ((nx + sx).clamp(0.0, W), (ny + sy).clamp(0.0, H));
                        guides = lines;
                    }
                }
                Hold::Size(_, start, from) => {
                    if let Some(t) = d.text_mut() {
                        t.size = (start * (x - t.x).hypot(y - t.y) / from).clamp(8.0, 200.0).round();
                    }
                }
                _ => {}
            }
        }
        if r.drag_stopped() {
            self.hold = Hold::None;
        }
        if r.clicked() {
            d.selected = r.interact_pointer_pos().and_then(under);
        }
        if r.double_clicked() {
            match r.interact_pointer_pos().and_then(under) {
                Some(id) => {
                    d.selected = Some(id);
                    self.focus_words = matches!(d.text().map(|t| &t.content), Some(Content::Text(_)));
                }
                None => {
                    let old = Picture::default();
                    let p = &mut d.look.picture;
                    (p.zoom, p.pan_x, p.pan_y) = (old.zoom, old.pan_x, old.pan_y);
                }
            }
        }
        if let Some(at) = hover {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let factor = (scroll / 300.0).exp() * pinch;
            if factor != 1.0 {
                zoom_at(&mut d.look.picture, size, to_screen(at), factor);
                self.zoomed_at = ui.input(|i| i.time);
            }
            let cursor = match (self.hold, on_handle(at), under(at)) {
                (Hold::Size(..), ..) | (Hold::None, true, _) => CursorIcon::ResizeNwSe,
                (Hold::Text(..), ..) | (Hold::None, _, Some(_)) => CursorIcon::Move,
                (Hold::Picture, ..) => CursorIcon::Grabbing,
                _ => CursorIcon::Grab,
            };
            ui.ctx().set_cursor_icon(cursor);
        }

        let p = ui.painter();
        if let Some(b) = hover.and_then(under).filter(|id| Some(*id) != d.selected).and_then(bounds) {
            p.rect_stroke(to_window(b).expand(5.0), 4, Stroke::new(1.0, Color32::from_white_alpha(130)), StrokeKind::Middle);
        }
        if let Some(b) = d.selected.and_then(bounds) {
            let b = to_window(b).expand(5.0);
            p.rect_stroke(b, 4, Stroke::new(3.0, Color32::from_black_alpha(90)), StrokeKind::Middle);
            p.rect_stroke(b, 4, Stroke::new(1.5, theme::ACCENT), StrokeKind::Middle);
            p.circle(b.right_bottom(), 6.0, Color32::WHITE, Stroke::new(2.0, theme::ACCENT));
        }
        let line = Stroke::new(1.0, theme::ACCENT);
        if let Some(x) = guides[0] {
            p.vline(rect.left() + x * s, rect.y_range(), line);
        }
        if let Some(y) = guides[1] {
            p.hline(rect.x_range(), rect.top() + y * s, line);
        }
    }

    /// A calm card in the middle of the stage, with the rest dimmed.
    fn over(ui: &mut Ui, room: Rect, width: f32, add: impl FnOnce(&mut Ui)) {
        ui.painter().rect_filled(room.expand(24.0), 0, theme::WINDOW.gamma_multiply(0.75));
        // Nothing below can be touched meanwhile.
        ui.interact(room, ui.scope_id().with("over"), Sense::click_and_drag());
        // As high as its content was last time.
        let id = ui.scope_id().with(("card", width as i32));
        let height = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(140.0);
        let rect = Rect::from_center_size(room.center(), vec2(width, height + 44.0).min(room.size()));
        ui.painter().add(Shape::rect_filled(rect, 14, theme::PANEL));
        ui.painter().rect_stroke(rect, 14, Stroke::new(1.0, theme::HOVER), StrokeKind::Inside);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect.shrink(22.0)).layout(egui::Layout::top_down(egui::Align::Center)));
        add(&mut inner);
        let now = inner.min_rect().height();
        if (now - height).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, now));
            ui.ctx().request_repaint();
        }
    }

    fn progress(ui: &mut Ui, percent: u32) {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
        ui.painter().rect_filled(rect, 3, theme::RAISED);
        let done = rect.width() * percent as f32 / 100.0;
        ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(done.max(6.0), 6.0)), 3, theme::ACCENT);
        ui.add_space(6.0);
    }

    /// The window was closed in the middle of something.
    fn leaving(&mut self, ui: &mut Ui, room: Rect) {
        let import = self.import.as_ref().map(jobs::Job::percent);
        let percent = import.or(self.bake.as_ref().map(jobs::Job::percent)).unwrap_or(100);
        let mut stop = false;
        Self::over(ui, room, 360.0, |ui| {
            theme::title(ui, if import.is_some() { "Adding your file, then closing" } else { "Updating the cooler, then closing" });
            Self::progress(ui, percent);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 250.0) / 2.0);
                if theme::big_button(ui, "", "Keep open", Kind::Plain, None, 120.0).clicked() {
                    self.closing = false;
                }
                stop = theme::big_button(ui, "", "Close now", Kind::Plain, None, 120.0).clicked();
            });
        });
        if stop {
            self.stop_work();
        }
    }

    fn importing(&mut self, ui: &mut Ui, room: Rect) {
        let Some(job) = &self.import else { return };
        Self::over(ui, room, 320.0, |ui| {
            theme::title(ui, "Adding your file");
            Self::progress(ui, job.percent());
            if theme::chip(ui, "", "Cancel").clicked() {
                job.cancel();
            }
        });
    }

    fn problem_card(&mut self, ui: &mut Ui, room: Rect) {
        let Some((text, detail)) = self.problem.clone() else { return };
        Self::over(ui, room, 420.0, |ui| {
            ui.label(egui::RichText::new(icon::WARNING).font(theme::icons(26.0)).color(theme::WARN));
            ui.label(egui::RichText::new(&text).font(theme::medium(15.0)));
            if !detail.is_empty() {
                egui::CollapsingHeader::new("Details").show(ui, |ui| {
                    Frame::new().fill(theme::WINDOW).corner_radius(8).inner_margin(Margin::same(8)).show(ui, |ui| {
                        ScrollArea::vertical().max_height(60.0).auto_shrink([false, true]).show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(detail.trim()).monospace().size(11.0)).selectable(true));
                        });
                    });
                });
            }
            if theme::chip(ui, "", "OK").clicked() {
                self.problem = None;
            }
        });
    }

    fn which_part(&mut self, ui: &mut Ui, room: Rect) {
        let Some(p) = &mut self.part else { return };
        let mut act = None;
        Self::over(ui, room, 430.0, |ui| {
            theme::title(ui, "Which part?");
            let name = p.path.file_name().unwrap_or_default().to_string_lossy();
            ui.add(egui::Label::new(egui::RichText::new(&*name).color(theme::QUIET)).truncate()).on_hover_text(&*name);
            theme::quiet(ui, format!("{} long. A short part loops best.", theme::time(p.seconds)));
            // The buttons always fit; the picture takes what is left.
            let high = (room.height() - 260.0).clamp(90.0, 192.0);
            let (rect, _) = ui.allocate_exact_size(vec2(high * 4.0 / 3.0, high), Sense::hover());
            ui.painter().rect_filled(rect, 8, theme::WINDOW);
            if let Some(t) = &p.picture {
                egui::Image::new((t.id(), rect.size())).corner_radius(8).paint_at(ui, rect);
            }
            let last = (p.seconds - 1.0).max(1.0);
            let range = theme::Range { range: 0.0..=last, default: 0.0, scale: 1.0, decimals: 0, unit: "", log: false, clock: true };
            theme::slider(ui, "Starts at", &mut p.start, &range);
            theme::segmented(ui, &mut p.length, &[(10.0, "10 seconds"), (30.0, "30 seconds"), (60.0, "60 seconds")]);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 270.0) / 2.0);
                if theme::big_button(ui, "", "Cancel", Kind::Plain, None, 110.0).clicked() {
                    act = Some(false);
                }
                if theme::big_button(ui, "", "Add this part", Kind::Primary, None, 150.0).clicked() {
                    act = Some(true);
                }
            });
        });
        match act {
            Some(true) => self.actions.push(Action::AddPart),
            Some(false) => self.part = None,
            None => {}
        }
    }
}
