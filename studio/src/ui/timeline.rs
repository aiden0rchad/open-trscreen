//! The film strip under the stage: which part of the clip plays.
use super::Hold;
use crate::{Studio, doc::trim, theme};
use eframe::egui::{Align2, Color32, CursorIcon, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use egui_phosphor::regular as icon;
use trscreen_core::look::LoopStyle;

const HANDLE: f32 = 12.0;

impl Studio {
    pub(super) fn timeline(&mut self, ui: &mut Ui) {
        let full = ui.available_rect_before_wrap();
        let button = Rect::from_min_size(pos2(full.left(), full.top() + 9.0), vec2(theme::ROW, theme::ROW));
        let mut left = ui.new_child(eframe::egui::UiBuilder::new().max_rect(button));
        let (ico, name) = if self.playing { (icon::PAUSE, "Pause") } else { (icon::PLAY, "Play") };
        if theme::icon_button(&mut left, ico, name, true, false).clicked() {
            self.playing = !self.playing;
        }
        let playhead = self.frame_index();
        let Some(d) = &mut self.doc else { return };
        let duration = d.clip.duration;
        let track = Rect::from_min_max(pos2(button.right() + 10.0 + HANDLE, full.top()), pos2(full.right() - HANDLE, full.top() + 48.0));
        self.tiles = ((track.width() / track.height()).round() as usize).clamp(4, 40);
        let x_of = |t: f64| track.left() + track.width() * (t / duration) as f32;
        let t_of = |x: f32| ((x - track.left()) / track.width()) as f64 * duration;

        let p = &mut d.look.picture;
        let (a, b) = p.range(duration);
        let ends = [(Hold::Start, x_of(a) - HANDLE, "Start"), (Hold::End, x_of(b), "End")]
            .map(|(h, x, n)| (h, Rect::from_min_size(pos2(x, track.top()), vec2(HANDLE, track.height())), n));

        // The strip first, so that the handles lie on top of it.
        let strip = ui.interact(track, ui.scope_id().with("strip"), Sense::click_and_drag());
        strip.widget_info(|| WidgetInfo::labeled(Role::Slider, true, "Position"));
        if (strip.dragged() || strip.clicked())
            && let Some(at) = strip.interact_pointer_pos()
        {
            self.hold = Hold::Playhead;
            self.position = p.position_of(t_of(at.x), duration);
        }
        if (strip.drag_stopped() || strip.clicked()) && self.hold == Hold::Playhead {
            self.hold = Hold::None;
        }
        self.moment = None;
        for (hold, rect, name) in ends {
            let r = ui
                .interact(rect.expand2(vec2(4.0, 2.0)), ui.scope_id().with(name), Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::ResizeHorizontal);
            let at = if hold == Hold::Start { a } else { b };
            r.widget_info(|| WidgetInfo::slider(true, at, name));
            if r.drag_started() {
                self.hold = hold;
            }
            if self.hold == hold {
                if let Some(pointer) = r.interact_pointer_pos().filter(|_| r.dragged()) {
                    let t = t_of(pointer.x);
                    if hold == Hold::Start {
                        trim(p, duration, Some(t), None);
                        self.moment = Some(p.range(duration).0);
                    } else {
                        trim(p, duration, None, Some(t));
                        self.moment = Some((p.range(duration).1 - 0.02).max(0.0));
                    }
                }
                if r.drag_stopped() {
                    self.hold = Hold::None;
                    self.position = 0.0;
                }
            }
        }

        let (a, b) = p.range(duration);
        let paint = ui.painter();
        paint.rect_filled(track, 4, theme::RAISED);
        if let Some(t) = &self.film {
            eframe::egui::Image::new((t.id(), track.size())).corner_radius(4).paint_at(ui, track);
        }
        let shade = Color32::from_rgba_unmultiplied(0x14, 0x16, 0x1A, 200);
        paint.rect_filled(Rect::from_min_max(track.min, pos2(x_of(a), track.bottom())), 0, shade);
        paint.rect_filled(Rect::from_min_max(pos2(x_of(b), track.top()), track.max), 0, shade);
        let cut = a > 0.0 || b < duration;
        let color = if cut { theme::ACCENT } else { theme::HOVER };
        let kept = Rect::from_min_max(pos2(x_of(a), track.top()), pos2(x_of(b), track.bottom()));
        for y in [kept.top() + 1.0, kept.bottom() - 1.0] {
            paint.hline(kept.x_range(), y, (2.0, color));
        }
        let grip = if cut { theme::ON_ACCENT } else { theme::QUIET };
        for (rect, left) in [(Rect::from_min_size(pos2(kept.left() - HANDLE, track.top()), ends[0].1.size()), true), (ends[1].1, false)] {
            let rect = if left { rect } else { rect.translate(vec2(kept.right() - rect.left(), 0.0)) };
            let round = if left {
                eframe::egui::CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 }
            } else {
                eframe::egui::CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 }
            };
            paint.rect_filled(rect, round, color);
            paint.vline(rect.center().x, rect.center().y - 7.0..=rect.center().y + 7.0, (2.0, grip));
        }
        let now = self.moment.unwrap_or_else(|| p.moment(playhead, duration).time);
        let x = x_of(now).clamp(kept.left() + 1.0, kept.right() - 1.0);
        paint.vline(x, track.top() - 3.0..=track.bottom() + 3.0, (2.0, Color32::WHITE));

        let kind = match p.loop_style {
            LoopStyle::Restart => "",
            LoopStyle::BackAndForth => ", back and forth",
            LoopStyle::Blend => ", ends blended",
        };
        let text = format!("{:.1} s loop{kind}", p.loop_seconds(duration));
        paint.text(pos2(track.left() - HANDLE, track.bottom() + 17.0), Align2::LEFT_CENTER, text, theme::regular(12.0), theme::QUIET);
        if cut {
            let place = Rect::from_min_size(pos2(track.right() - 60.0 + HANDLE, track.bottom() + 6.0), vec2(60.0, 22.0));
            let r = ui.interact(place, ui.scope_id().with("whole"), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Use all"));
            let ink = if r.hovered() { Color32::WHITE } else { theme::ACCENT };
            ui.painter().text(place.right_center(), Align2::RIGHT_CENTER, "Use all", theme::regular(12.0), ink);
            if r.clicked() {
                (p.start, p.end) = (0.0, 0.0);
            }
        }
    }
}
