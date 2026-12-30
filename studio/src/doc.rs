//! The open look: changes, undo, and the arithmetic of dragging things on the screen.
use std::sync::Arc;
use trscreen_core::{
    HEIGHT, WIDTH,
    clip::Clip,
    live::{Align, LiveKind},
    look::{Content, Look, MAX_LIVE, Picture, TextItem},
    render,
};

const STEPS: usize = 100;
const SW: f32 = WIDTH as f32;
const SH: f32 = HEIGHT as f32;
/// Distance to the edge of the screen that texts snap to.
pub const MARGIN: f32 = 8.0;
/// The shortest part that can be cut out, in seconds.
pub const SHORTEST: f64 = 0.2;

pub struct Doc {
    pub id: String,
    pub clip: Arc<Clip>,
    pub look: Look,
    pub selected: Option<u64>,
    /// Never given twice, also not after a text is gone: the window remembers things by it.
    next_id: u64,
    settled: Look,
    undo: Vec<Look>,
    redo: Vec<Look>,
}

impl Doc {
    pub fn new(id: String, look: Look, clip: Clip) -> Self {
        let next_id = look.texts.iter().map(|t| t.id).max().map_or(1, |m| m.wrapping_add(1));
        Self { id, clip: Arc::new(clip), next_id, settled: look.clone(), look, selected: None, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn is_still(&self) -> bool {
        self.clip.duration <= 0.0
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.look != self.settled
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Call every frame. While `busy` (a drag, typing) the changes keep adding up to one undo step.
    /// Returns true when a step was finished.
    pub fn settle(&mut self, busy: bool) -> bool {
        if busy || self.look == self.settled {
            return false;
        }
        self.undo.push(std::mem::replace(&mut self.settled, self.look.clone()));
        if self.undo.len() > STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
        true
    }

    pub fn undo(&mut self) {
        self.settle(false);
        if let Some(l) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.look, l));
            self.after_travel();
        }
    }
    pub fn redo(&mut self) {
        self.settle(false);
        if let Some(l) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.look, l));
            self.after_travel();
        }
    }
    fn after_travel(&mut self) {
        self.settled = self.look.clone();
        if self.text().is_none() {
            self.selected = None;
        }
    }

    pub fn text(&self) -> Option<&TextItem> {
        self.look.texts.iter().find(|t| Some(t.id) == self.selected)
    }
    pub fn text_mut(&mut self) -> Option<&mut TextItem> {
        self.look.texts.iter_mut().find(|t| Some(t.id) == self.selected)
    }

    /// Add a text where it does not cover another one.
    pub fn put(&mut self, mut t: TextItem) -> Result<(), &'static str> {
        free_place(&self.look.texts, &mut t);
        self.add(t)
    }

    /// Add a ready-made set. It takes the place of one that was tried before and not changed since.
    pub fn put_set(&mut self, which: usize) -> Result<(), &'static str> {
        let same = |a: &TextItem, b: &TextItem| TextItem { id: b.id, ..a.clone() } == *b;
        let sets: Vec<TextItem> = (0..3).flat_map(ready_made).collect();
        self.look.texts.retain(|t| !sets.iter().any(|s| same(s, t)));
        ready_made(which).into_iter().try_for_each(|t| self.add(t))
    }

    /// Put a text on top and select it. Says why when it does not fit any more.
    pub fn add(&mut self, mut t: TextItem) -> Result<(), &'static str> {
        let live = self.look.texts.iter().filter(|t| matches!(t.content, Content::Live(_))).count();
        if matches!(t.content, Content::Live(_)) && live >= MAX_LIVE {
            return Err("Up to 8 live texts fit on one look");
        }
        if self.look.texts.len() >= 50 {
            return Err("Up to 50 texts fit on one look");
        }
        t.id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.selected = Some(t.id);
        self.look.texts.push(t);
        Ok(())
    }

    pub fn duplicate_text(&mut self) -> Result<(), &'static str> {
        let Some(mut t) = self.text().cloned() else { return Ok(()) };
        t.x = (t.x + 12.0).min(SW);
        t.y = (t.y + 12.0).min(SH);
        self.add(t)
    }
    pub fn delete_text(&mut self) {
        let id = self.selected.take();
        self.look.texts.retain(|t| Some(t.id) != id);
    }
}

pub fn live(kind: LiveKind) -> TextItem {
    let size = match kind {
        LiveKind::Clock24 | LiveKind::Clock24Seconds | LiveKind::Clock12 | LiveKind::Clock12Seconds => 64.0,
        _ => 32.0,
    };
    let prefix = match kind {
        LiveKind::CpuLoad => "CPU ",
        LiveKind::MemoryLoad => "RAM ",
        LiveKind::GpuLoad | LiveKind::GpuTemp | LiveKind::GpuTempF => "GPU ",
        _ => "",
    };
    TextItem { content: Content::Live(kind), size, prefix: prefix.into(), ..TextItem::default() }
}

/// Move a new text to the first empty height below, then above, or else to the emptiest one.
fn free_place(there: &[TextItem], t: &mut TextItem) {
    let half = t.size * 0.5;
    let gap = |y: f32| {
        let gaps = there.iter().filter(|o| o.visible).map(|o| (o.y - y).abs() - (o.size + t.size) * 0.5);
        gaps.fold(f32::INFINITY, f32::min).min(0.0)
    };
    let steps = (0..60).chain((-60..0).rev()).map(|i| t.y + 4.0 * i as f32);
    let inside = steps.filter(|y| (half..=SH - half).contains(y));
    if let Some(y) = inside.reduce(|best, y| if gap(y) > gap(best) { y } else { best }) {
        t.y = y;
    }
}

/// The ready-made sets of texts.
pub fn ready_made(which: usize) -> Vec<TextItem> {
    let at = |t: TextItem, size: f32, y: f32| TextItem { size, y, ..t };
    match which {
        0 => vec![at(live(LiveKind::Clock24), 118.0, 120.0)],
        1 => vec![at(live(LiveKind::Clock24), 92.0, 98.0), at(live(LiveKind::DateShort), 32.0, 170.0)],
        _ => {
            let row = |k, align, x| TextItem { align, x, y: 214.0, size: 26.0, ..live(k) };
            vec![
                row(LiveKind::CpuLoad, Align::Left, 16.0),
                row(LiveKind::GpuTemp, Align::Right, SW - 16.0),
                TextItem { y: 26.0, size: 26.0, ..live(LiveKind::Clock24) },
            ]
        }
    }
}

/// One of the nine neat places. Columns and rows are 0-2.
pub fn place(t: &mut TextItem, col: usize, row: usize) {
    let (edge, half) = (16.0, t.size * 0.36);
    (t.align, t.x) = [(Align::Left, edge), (Align::Center, SW / 2.0), (Align::Right, SW - edge)][col];
    t.y = [edge + half, SH / 2.0, SH - edge - half][row].clamp(0.0, SH);
}

/// How far to move a text with these bounds so that it lines up, and which guide lines to show (x, y).
pub fn snap(b: [f32; 4], reach: f32) -> ([f32; 2], [Option<f32>; 2]) {
    let axis = |lo: f32, hi: f32, size: f32| {
        [((lo + hi) / 2.0, size / 2.0), (lo, MARGIN), (hi, size - MARGIN)]
            .into_iter()
            .map(|(have, want)| (want - have, want))
            .filter(|(d, _)| d.abs() <= reach)
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
            .map_or((0.0, None), |(d, line)| (d, Some(line)))
    };
    let (dx, gx) = axis(b[0], b[2], SW);
    let (dy, gy) = axis(b[1], b[3], SH);
    ([dx, dy], [gx, gy])
}

fn pan_to(p: &mut Picture, (w, h): (u32, u32), left: f32, top: f32) {
    // `placement` gives gap + pan * |gap|, so the gap is what is left of it without a pan.
    let [gx, gy, ..] = render::placement(&Picture { pan_x: 0.0, pan_y: 0.0, ..p.clone() }, w, h);
    let pan = |to: f32, gap: f32| if gap.abs() < 0.01 { 0.0 } else { ((to - gap) / gap.abs()).clamp(-1.0, 1.0) };
    p.pan_x = pan(left, gx);
    p.pan_y = pan(top, gy);
}

/// Move the picture by screen pixels.
pub fn drag_picture(p: &mut Picture, clip: (u32, u32), dx: f32, dy: f32) {
    let [x, y, ..] = render::placement(p, clip.0, clip.1);
    pan_to(p, clip, x + dx, y + dy);
}

/// Zoom so that the point under the pointer stays there.
pub fn zoom_at(p: &mut Picture, clip: (u32, u32), at: [f32; 2], factor: f32) {
    let old = render::placement(p, clip.0, clip.1);
    p.zoom = (p.zoom * factor).clamp(1.0, 8.0);
    let new = render::placement(p, clip.0, clip.1);
    let to = |i: usize| at[i] - (at[i] - old[i]) * new[i + 2] / old[i + 2];
    pan_to(p, clip, to(0), to(1));
}

/// Move the start or the end of the part that plays.
pub fn trim(p: &mut Picture, duration: f64, start: Option<f64>, end: Option<f64>) {
    let least = SHORTEST.min(duration);
    let (a, b) = p.range(duration);
    if let Some(s) = start {
        p.start = s.clamp(0.0, (b - least).max(0.0));
    }
    if let Some(e) = end {
        let e = e.clamp((a + least).min(duration), duration);
        // 0 means "to the end", whatever the clip's length is.
        p.end = if e >= duration - 1e-6 { 0.0 } else { e };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Doc {
        let dir = std::env::temp_dir().join(format!("trscreen-doc-{}", crate::library::Library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("a.png");
        image::RgbaImage::from_pixel(64, 48, image::Rgba([9, 9, 9, 255])).save(&png).unwrap();
        trscreen_core::clip::import(&png, &dir.join("clip.bin"), Default::default(), None, &|_| true).unwrap();
        let d = Doc::new("1".into(), Look::default(), Clip::open(dir.join("clip.bin")).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
        d
    }

    #[test]
    fn one_drag_is_one_undo_step() {
        let mut d = doc();
        for i in 1..=5 {
            d.look.picture.brightness = i as f32 / 10.0;
            assert!(!d.settle(true));
        }
        assert!(d.settle(false));
        assert!(!d.settle(false));
        d.look.picture.contrast = 0.3;
        d.settle(false);
        d.undo();
        assert_eq!((d.look.picture.contrast, d.look.picture.brightness), (0.0, 0.5));
        d.undo();
        assert_eq!(d.look.picture.brightness, 0.0);
        assert!(!d.can_undo());
        d.redo();
        d.redo();
        assert_eq!((d.look.picture.contrast, d.look.picture.brightness), (0.3, 0.5));
        d.undo();
        d.look.picture.warmth = 0.1;
        d.settle(false);
        assert!(!d.can_redo());
        for i in 0..300 {
            d.look.picture.zoom = 1.0 + i as f32 / 100.0;
            d.settle(false);
        }
        assert_eq!(d.undo.len(), STEPS);
    }

    #[test]
    fn undo_in_the_middle_of_a_change_takes_it_back() {
        let mut d = doc();
        d.look.picture.zoom = 2.0;
        assert!(d.can_undo());
        d.undo();
        assert_eq!(d.look.picture.zoom, 1.0);
    }

    #[test]
    fn texts() {
        let mut d = doc();
        for _ in 0..MAX_LIVE {
            d.add(live(LiveKind::Clock24)).unwrap();
        }
        assert!(d.add(live(LiveKind::Clock24)).is_err());
        d.add(TextItem::default()).unwrap();
        let mut ids: Vec<_> = d.look.texts.iter().map(|t| t.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), MAX_LIVE + 1);
        d.settle(false);
        d.duplicate_text().unwrap();
        d.undo();
        assert_eq!(d.selected, None);
        d.selected = Some(1);
        d.delete_text();
        assert_eq!(d.look.texts.len(), MAX_LIVE);
    }

    #[test]
    fn new_texts_do_not_cover_each_other() {
        let mut d = doc();
        for k in [LiveKind::CpuLoad, LiveKind::MemoryLoad, LiveKind::GpuTemp] {
            d.put(live(k)).unwrap();
        }
        let y: Vec<_> = d.look.texts.iter().map(|t| t.y).collect();
        assert_eq!(y[0], 120.0);
        assert!((y[0] - y[1]).abs() > 26.0 && (y[0] - y[2]).abs() > 26.0 && (y[1] - y[2]).abs() > 26.0, "{y:?}");
        // A full screen still takes more, inside its edges.
        for _ in 0..5 {
            d.put(live(LiveKind::Clock24)).unwrap();
        }
        assert!(d.look.texts.iter().all(|t| (0.0..=240.0).contains(&t.y)));
    }

    #[test]
    fn trying_ready_made_sets_does_not_pile_them_up() {
        let mut d = doc();
        d.put(TextItem { content: Content::Text("Mine".into()), ..TextItem::default() }).unwrap();
        d.put_set(0).unwrap();
        d.put_set(1).unwrap();
        assert_eq!(d.look.texts.len(), 3);
        d.look.texts[1].color = [1, 2, 3];
        d.put_set(2).unwrap();
        assert_eq!(d.look.texts.len(), 5, "what was changed stays");
    }

    #[test]
    fn snapping() {
        // 3 off the middle both ways
        assert_eq!(snap([143.0, 103.0, 183.0, 143.0], 5.0), ([-3.0, -3.0], [Some(160.0), Some(120.0)]));
        // near the left margin, nowhere near anything vertically
        assert_eq!(snap([10.0, 40.0, 60.0, 80.0], 5.0), ([-2.0, 0.0], [Some(8.0), None]));
        assert_eq!(snap([200.0, 40.0, 309.0, 80.0], 5.0).0[0], 3.0);
        assert_eq!(snap([20.0, 40.0, 60.0, 80.0], 5.0), ([0.0, 0.0], [None, None]));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let clip = (1920, 1080);
        let mut p = Picture { zoom: 1.5, pan_x: 0.2, pan_y: -0.3, ..Picture::default() };
        let at = [100.0, 90.0];
        let under = |p: &Picture| {
            let [x, y, w, h] = render::placement(p, clip.0, clip.1);
            [(at[0] - x) / w, (at[1] - y) / h]
        };
        let before = under(&p);
        zoom_at(&mut p, clip, at, 1.4);
        let after = under(&p);
        assert!((p.zoom - 2.1).abs() < 1e-4);
        assert!((before[0] - after[0]).abs() < 1e-3 && (before[1] - after[1]).abs() < 1e-3, "{before:?} {after:?}");
        // All the way out there is no freedom left, and nothing breaks.
        zoom_at(&mut p, clip, at, 0.0001);
        assert_eq!(p.zoom, 1.0);
        assert_eq!(p.pan_y, 0.0);
    }

    #[test]
    fn dragging_stops_at_the_edge() {
        let mut p = Picture { zoom: 2.0, ..Picture::default() };
        drag_picture(&mut p, (320, 240), 40.0, -10.0);
        let [x, y, ..] = render::placement(&p, 320, 240);
        assert!((x + 120.0).abs() < 0.01 && (y + 130.0).abs() < 0.01);
        drag_picture(&mut p, (320, 240), 4000.0, 0.0);
        assert_eq!(render::placement(&p, 320, 240)[0], 0.0);
    }

    #[test]
    fn trimming_keeps_a_little_and_never_crosses() {
        let mut p = Picture::default();
        trim(&mut p, 10.0, Some(4.0), None);
        trim(&mut p, 10.0, None, Some(1.0));
        assert_eq!(p.range(10.0), (4.0, 4.2));
        trim(&mut p, 10.0, None, Some(99.0));
        assert_eq!(p.end, 0.0);
        trim(&mut p, 10.0, Some(99.0), None);
        assert!((p.range(10.0).0 - 9.8).abs() < 1e-9);
        trim(&mut p, 0.1, Some(0.05), Some(0.02));
        assert_eq!(p.range(0.1), (0.0, 0.1));
    }
}
