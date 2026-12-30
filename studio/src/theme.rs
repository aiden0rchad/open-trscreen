//! Every colour and size, and the few controls egui does not have the way this program wants them.
use eframe::egui::{
    self, Align2, Color32, Context, CornerRadius, CursorIcon, DragValue, FontData, FontDefinitions, FontFamily, FontId, Key, Rect,
    Response, Role, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::ops::RangeInclusive;

pub const WINDOW: Color32 = Color32::from_rgb(0x14, 0x16, 0x1A);
pub const PANEL: Color32 = Color32::from_rgb(0x1B, 0x1E, 0x24);
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x2A, 0x32);
pub const HOVER: Color32 = Color32::from_rgb(0x2F, 0x34, 0x3E);
pub const LINE: Color32 = Color32::from_rgb(0x2A, 0x2E, 0x37);
pub const TEXT: Color32 = Color32::from_rgb(0xE8, 0xEA, 0xEE);
pub const QUIET: Color32 = Color32::from_rgb(0x9A, 0xA1, 0xAD);
pub const ACCENT: Color32 = Color32::from_rgb(0x5B, 0x9D, 0xFF);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x0B, 0x16, 0x2A);
pub const GOOD: Color32 = Color32::from_rgb(0x4C, 0xC3, 0x8A);
pub const WARN: Color32 = Color32::from_rgb(0xE5, 0xA5, 0x4B);
pub const DANGER: Color32 = Color32::from_rgb(0xE5, 0x67, 0x4C);

pub const BODY: f32 = 13.5;
pub const SMALL: f32 = 12.0;
pub const ROW: f32 = 30.0;

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Inter has signs of its own at some of the icons' codes, so icons are written in their own font.
pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    for (name, bytes) in [
        ("inter", &include_bytes!("../assets/Inter-Regular.ttf")[..]),
        ("inter-medium", include_bytes!("../assets/Inter-Medium.ttf")),
        ("inter-semibold", include_bytes!("../assets/Inter-SemiBold.ttf")),
    ] {
        fonts.font_data.insert(name.into(), FontData::from_static(bytes).into());
    }
    let rest = fonts.families[&FontFamily::Proportional].clone();
    for (family, first) in [
        (FontFamily::Proportional, "inter"),
        (FontFamily::Name("medium".into()), "inter-medium"),
        (FontFamily::Name("semibold".into()), "inter-semibold"),
    ] {
        let list = [first, "phosphor"].map(String::from).into_iter().chain(rest.iter().filter(|f| *f != "phosphor").cloned());
        fonts.families.insert(family, list.collect());
    }
    fonts.families.insert(FontFamily::Name("icons".into()), vec!["phosphor".into()]);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Body, regular(BODY)),
            (TextStyle::Button, regular(BODY)),
            (TextStyle::Small, regular(SMALL)),
            (TextStyle::Heading, semibold(15.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(10.0, 6.0);
        s.spacing.interact_size = vec2(32.0, ROW);
        s.spacing.menu_margin = 6.into();
        s.spacing.combo_width = 0.0;
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.4;
        let v = &mut s.visuals;
        v.dark_mode = true;
        v.panel_fill = PANEL;
        v.window_fill = RAISED;
        v.window_stroke = Stroke::new(1.0, HOVER);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = WINDOW;
        v.text_edit_bg_color = Some(WINDOW);
        v.override_text_color = None;
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
        let w = &mut v.widgets;
        for (state, fill, text) in [
            (&mut w.noninteractive, PANEL, TEXT),
            (&mut w.inactive, RAISED, TEXT),
            (&mut w.hovered, HOVER, Color32::WHITE),
            (&mut w.active, HOVER, Color32::WHITE),
            (&mut w.open, HOVER, Color32::WHITE),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::NONE;
            state.fg_stroke = Stroke::new(1.0, text);
            state.corner_radius = CornerRadius::same(8);
            state.expansion = 0.0;
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    });
}

pub fn quiet(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text).size(SMALL).color(QUIET))
}

pub fn title(ui: &mut Ui, text: &str) -> Response {
    ui.label(egui::RichText::new(text).font(semibold(15.0)).color(TEXT))
}

fn info(r: &Response, kind: Role, name: &str, selected: Option<bool>) {
    let (enabled, name) = (r.enabled(), name.to_owned());
    r.widget_info(move || match selected {
        Some(on) => WidgetInfo::selected(kind, enabled, on, name.clone()),
        None => WidgetInfo::labeled(kind, enabled, name.clone()),
    });
}

/// The ring that shows where the keyboard is.
fn focus_ring(ui: &Ui, r: &Response, radius: u8) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(1.5), radius + 1, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
    }
}

/// A square button with only an icon. `name` is for screen readers and the tooltip.
pub fn icon_button(ui: &mut Ui, icon: &str, name: &str, enabled: bool, on: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(ROW), sense);
    info(&r, Role::Button, name, on.then_some(true));
    let hot = enabled && (r.hovered() || r.has_focus());
    let (fill, ink) = match (enabled, on, hot) {
        (false, ..) => (Color32::TRANSPARENT, QUIET.gamma_multiply(0.45)),
        (_, true, _) => (ACCENT.gamma_multiply(0.22), ACCENT),
        (_, _, true) => (HOVER, Color32::WHITE),
        _ => (Color32::TRANSPARENT, TEXT),
    };
    ui.painter().rect_filled(rect, 8, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, icons(17.0), ink);
    focus_ring(ui, &r, 8);
    r.on_hover_text(name)
}

/// Icon and word on a raised, rounded button.
pub fn chip(ui: &mut Ui, icon: &str, text: &str) -> Response {
    let font = medium(BODY - 0.5);
    let words = ui.painter().layout_no_wrap(text.into(), font, TEXT);
    let lead = if icon.is_empty() { 0.0 } else { 22.0 };
    let (rect, r) = ui.allocate_exact_size(vec2(words.size().x + 20.0 + lead, ROW), Sense::click());
    info(&r, Role::Button, text, None);
    let hot = r.hovered() || r.has_focus();
    ui.painter().rect_filled(rect, 8, if hot { HOVER } else { RAISED });
    let ink = if hot { Color32::WHITE } else { TEXT };
    if !icon.is_empty() {
        ui.painter().text(rect.left_center() + vec2(18.0, 0.0), Align2::CENTER_CENTER, icon, icons(15.5), if hot { ACCENT } else { QUIET });
    }
    ui.painter().galley(pos2(rect.left() + 10.0 + lead, rect.center().y - words.size().y / 2.0), words, ink);
    focus_ring(ui, &r, 8);
    r
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Plain,
    /// Nothing left to do: shown, but not a button any more.
    Done,
}

/// The one big button. `progress` fills it from the left.
pub fn big_button(ui: &mut Ui, icon: &str, text: &str, kind: Kind, progress: Option<f32>, width: f32) -> Response {
    let sense = if kind == Kind::Done || progress.is_some() { Sense::hover() } else { Sense::click() };
    let (rect, r) = ui.allocate_exact_size(vec2(width, 34.0), sense);
    info(&r, Role::Button, text, None);
    let hot = r.hovered() || r.has_focus();
    let (fill, ink) = match (kind, progress) {
        (_, Some(_)) => (RAISED, TEXT),
        (Kind::Done, _) => (RAISED, GOOD),
        (Kind::Primary, _) if hot => (ACCENT.lerp_to_gamma(Color32::WHITE, 0.15), ON_ACCENT),
        (Kind::Primary, _) => (ACCENT, ON_ACCENT),
        (Kind::Plain, _) => (if hot { HOVER } else { RAISED }, TEXT),
    };
    ui.painter().rect_filled(rect, 8, fill);
    if let Some(p) = progress {
        let done = Rect::from_min_size(rect.min, vec2(rect.width() * p.clamp(0.0, 1.0), rect.height()));
        ui.painter().with_clip_rect(done).rect_filled(rect, 8, ACCENT.gamma_multiply(0.4));
    }
    let words = ui.painter().layout_no_wrap(text.into(), semibold(BODY), ink);
    let lead = if icon.is_empty() { 0.0 } else { 22.0 };
    let left = rect.center().x - (words.size().x + lead) / 2.0;
    if !icon.is_empty() {
        ui.painter().text(pos2(left + 7.0, rect.center().y), Align2::CENTER_CENTER, icon, icons(15.0), ink);
    }
    ui.painter().galley(pos2(left + lead, rect.center().y - words.size().y / 2.0), words, ink);
    focus_ring(ui, &r, 8);
    r
}

/// A few choices side by side, all visible at once.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, choices: &[(T, &str)]) -> bool {
    let before = *value;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    ui.painter().rect_filled(rect, 8, WINDOW);
    let w = (rect.width() - 4.0) / choices.len() as f32;
    for (i, (v, name)) in choices.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + vec2(2.0 + w * i as f32, 2.0), vec2(w, rect.height() - 4.0));
        let r = ui.interact(cell, ui.scope_id().with(("segment", rect.min.y as i32, i)), Sense::click());
        let on = *value == *v;
        info(&r, Role::RadioButton, name, Some(on));
        if on {
            ui.painter().rect_filled(cell, 6, HOVER);
        }
        let ink = if on || r.hovered() { TEXT } else { QUIET };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, name, if on { medium(12.5) } else { regular(12.5) }, ink);
        focus_ring(ui, &r, 6);
        if r.clicked() {
            *value = *v;
        }
    }
    *value != before
}

/// How a slider's number is shown: `shown = value * scale`.
#[derive(Clone)]
pub struct Range {
    pub range: RangeInclusive<f64>,
    pub default: f64,
    pub scale: f64,
    pub decimals: usize,
    pub unit: &'static str,
    /// Low numbers get as much room as high ones (for speed and zoom).
    pub log: bool,
    /// Seconds, shown like 1:35.
    pub clock: bool,
}

/// 95 -> 1:35
pub fn time(seconds: f64) -> String {
    let s = seconds.round() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn from_time(text: &str) -> Option<f64> {
    text.trim().split(':').try_fold(0.0, |sum, part| Some(sum * 60.0 + part.trim().parse::<f64>().ok()?))
}

/// Name on the left, number on the right, a wide slider below. A double click goes back to the default.
pub fn slider(ui: &mut Ui, name: &str, value: &mut f64, s: &Range) -> bool {
    let before = *value;
    let (lo, hi) = (*s.range.start(), *s.range.end());
    let to_x = |v: f64| if s.log { (v / lo).ln() / (hi / lo).ln() } else { (v - lo) / (hi - lo) } as f32;
    let to_v = |x: f32| if s.log { lo * (hi / lo).powf(x as f64) } else { lo + (hi - lo) * x as f64 };
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 22.0;
            let label = ui.add(egui::Label::new(egui::RichText::new(name).size(13.0)).sense(Sense::click()));
            if label.double_clicked() {
                *value = s.default;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().button_padding = vec2(6.0, 2.0);
                let w = &mut ui.visuals_mut().widgets;
                (w.inactive.weak_bg_fill, w.inactive.fg_stroke.color) = (Color32::TRANSPARENT, QUIET);
                let shown = DragValue::from_get_set(|new| {
                    if let Some(n) = new {
                        *value = (n / s.scale).clamp(lo, hi);
                    }
                    *value * s.scale
                })
                .speed((hi - lo) * s.scale / 300.0)
                .fixed_decimals(s.decimals)
                .suffix(s.unit);
                let shown = if s.clock { shown.custom_formatter(|n, _| time(n)).custom_parser(from_time) } else { shown };
                ui.add(shown).on_hover_cursor(CursorIcon::ResizeHorizontal);
            });
        });
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click_and_drag());
        let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 14.0, 4.0));
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged() || r.clicked()) {
            let x = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            // The default is easy to hit again.
            let near = (x - to_x(s.default)).abs() * track.width() < 4.0;
            *value = if near { s.default } else { to_v(x) };
        }
        if r.double_clicked() {
            *value = s.default;
        }
        if r.has_focus() {
            let steps = ui.input(|i| {
                i.num_presses(Key::ArrowRight) as f32 + i.num_presses(Key::ArrowUp) as f32
                    - i.num_presses(Key::ArrowLeft) as f32
                    - i.num_presses(Key::ArrowDown) as f32
            });
            if steps != 0.0 {
                *value = to_v((to_x(*value) + steps / 50.0).clamp(0.0, 1.0));
            }
        }
        let (enabled, n, shown) = (r.enabled(), name.to_owned(), *value * s.scale);
        r.widget_info(move || WidgetInfo::slider(enabled, shown, n.clone()));
        // Settings that go both ways fill from their middle, the others from the left.
        let from = if lo < 0.0 || (s.log && lo < 1.0) { s.default } else { lo };
        let at = |v: f64| track.left() + track.width() * to_x(v).clamp(0.0, 1.0);
        let (x, zero) = (at(*value), at(from));
        ui.painter().rect_filled(track, 2, WINDOW);
        ui.painter().rect_filled(Rect::from_x_y_ranges(x.min(zero)..=x.max(zero), track.y_range()), 2, ACCENT);
        let hot = r.hovered() || r.dragged() || r.has_focus();
        ui.painter().circle_filled(pos2(x, track.center().y), if hot { 8.0 } else { 7.0 }, if hot { Color32::WHITE } else { TEXT });
        focus_ring(ui, &r, 8);
    });
    *value != before
}

/// `slider` for the f32 values looks are made of.
pub fn slider32(ui: &mut Ui, name: &str, value: &mut f32, s: &Range) {
    let mut v = f64::from(*value);
    if slider(ui, name, &mut v, s) {
        *value = v as f32;
    }
}

/// Dashed outline of a place to drop something.
pub fn dashed(ui: &Ui, rect: Rect, color: Color32) {
    let r = rect.shrink(1.0);
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    ui.painter().extend(egui::Shape::dashed_line(&corners, Stroke::new(1.5, color), 6.0, 5.0));
}

/// A line in a menu.
pub fn menu_item(ui: &mut Ui, icon: &str, text: &str) -> Response {
    let lead = if icon.is_empty() { 0.0 } else { 26.0 };
    let words = ui.painter().layout_no_wrap(text.into(), regular(BODY), TEXT);
    let width = ui.available_width().max(words.size().x + 20.0 + lead);
    let (rect, r) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
    info(&r, Role::Button, text, None);
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 6, HOVER.lerp_to_gamma(Color32::WHITE, 0.06));
    }
    if !icon.is_empty() {
        ui.painter().text(rect.left_center() + vec2(18.0, 0.0), Align2::CENTER_CENTER, icon, icons(15.5), QUIET);
    }
    let clip = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    clip.galley(pos2(rect.left() + 10.0 + lead, rect.center().y - words.size().y / 2.0), words, TEXT);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        for (n, s) in [(5.0, "0:05"), (95.0, "1:35"), (5025.0, "1:23:45")] {
            assert_eq!((time(n).as_str(), from_time(s)), (s, Some(n)));
        }
        assert_eq!(from_time("40"), Some(40.0));
        assert_eq!(from_time("x"), None);
    }
}
