//! What the user edits: how the clip is shown and what is written on top. Saved as JSON.
//! Every field has a default, so looks from older versions keep opening.
use crate::live::{Align, LiveKind};
use serde::{Deserialize, Serialize};

pub const MAX_FRAMES: u32 = 3600;
pub const MAX_LIVE: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Fit {
    #[default]
    Fill,
    Fit,
    Stretch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum LoopStyle {
    #[default]
    Restart,
    BackAndForth,
    Blend,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Edge {
    None,
    Outline,
    #[default]
    Shadow,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Content {
    Text(String),
    Live(LiveKind),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub fit: Fit,
    pub zoom: f32,  // 1-8
    pub pan_x: f32, // -1 to 1; 0 is centred, 1 has the picture's edge on the screen's edge
    pub pan_y: f32,
    pub turn: u8, // quarter turns clockwise
    pub mirror: bool,
    pub brightness: f32, // these four: -1 to 1, 0 leaves the picture alone
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub background: [u8; 3],
    pub start: f64,
    pub end: f64, // 0 = to the end
    pub speed: f64,
    pub fps: u32,
    pub loop_style: LoopStyle,
    pub in_games: bool, // keep playing while a game fills the screen
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            fit: Fit::Fill,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            turn: 0,
            mirror: false,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            warmth: 0.0,
            background: [0; 3],
            start: 0.0,
            end: 0.0,
            speed: 1.0,
            fps: 15,
            loop_style: LoopStyle::Restart,
            in_games: false,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TextItem {
    pub id: u64,
    pub content: Content,
    pub prefix: String,
    pub x: f32, // left, middle or right of the text, by `align`
    pub y: f32, // middle of the capital letters
    pub align: Align,
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    pub size: f32,
    pub color: [u8; 3],
    pub opacity: f32,
    pub edge: Edge,
    pub edge_color: [u8; 3],
    pub edge_size: f32,
    pub visible: bool,
}

impl Default for TextItem {
    fn default() -> Self {
        Self {
            id: 0,
            content: Content::Text("Text".into()),
            prefix: String::new(),
            x: 160.0,
            y: 120.0,
            align: Align::Center,
            font: String::new(),
            bold: true,
            italic: false,
            size: 48.0,
            color: [255; 3],
            opacity: 1.0,
            edge: Edge::Shadow,
            edge_color: [0; 3],
            edge_size: 3.0,
            visible: true,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub name: String,
    pub picture: Picture,
    pub texts: Vec<TextItem>,
}

/// The clip moment(s) one picture of the loop is made from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Moment {
    pub time: f64,
    /// A second moment laid over the first, and how strongly (0-1).
    pub over: Option<(f64, f32)>,
}

impl Picture {
    /// Start and end inside a clip of `duration` seconds, always at least a twentieth of a second apart.
    pub fn range(&self, duration: f64) -> (f64, f64) {
        let least = duration.min(0.05);
        let end = if self.end <= 0.0 { duration } else { self.end.min(duration) }.max(least);
        (self.start.clamp(0.0, end - least), end)
    }

    /// One pass through the chosen part, in seconds on the screen.
    fn pass(&self, duration: f64) -> f64 {
        let (a, b) = self.range(duration);
        (b - a) / self.speed
    }

    fn blend_seconds(&self, duration: f64) -> f64 {
        (self.pass(duration) / 3.0).min(0.5)
    }

    pub fn frame_count(&self, duration: f64) -> u32 {
        if duration <= 0.0 {
            return 1;
        }
        let count = |s: f64| ((s * self.fps as f64).round() as u32).clamp(1, MAX_FRAMES);
        match self.loop_style {
            LoopStyle::Restart => count(self.pass(duration)),
            LoopStyle::BackAndForth => (count(self.pass(duration)).min(MAX_FRAMES / 2 + 1) * 2).saturating_sub(2).max(1),
            LoopStyle::Blend => count(self.pass(duration) - self.blend_seconds(duration)),
        }
    }

    pub fn loop_seconds(&self, duration: f64) -> f64 {
        self.frame_count(duration) as f64 / self.fps as f64
    }

    /// When, in seconds of the finished loop, this time of the clip is shown: the way back from `moment`.
    pub fn position_of(&self, time: f64, duration: f64) -> f64 {
        let (a, b) = self.range(duration);
        let into = (time.clamp(a, b) - a) / self.speed;
        // A blended loop only shows its first moments through the last ones, so it begins after them.
        let skipped = if self.loop_style == LoopStyle::Blend { self.blend_seconds(duration) } else { 0.0 };
        (into - skipped).clamp(0.0, (self.loop_seconds(duration) - 0.5 / self.fps as f64).max(0.0))
    }

    pub fn moment(&self, frame: u32, duration: f64) -> Moment {
        if duration <= 0.0 {
            return Moment { time: 0.0, over: None };
        }
        let n = self.frame_count(duration);
        let i = frame % n;
        let (a, b) = self.range(duration);
        let at = |screen: f64| (a + screen * self.speed).clamp(a, b);
        let t = i as f64 / self.fps as f64;
        match self.loop_style {
            LoopStyle::Restart => Moment { time: at(t), over: None },
            LoopStyle::BackAndForth => Moment { time: at(i.min(n - i) as f64 / self.fps as f64), over: None },
            LoopStyle::Blend => {
                // Skip the first moments, then fade them in over the last ones: the end runs into the start.
                let x = self.blend_seconds(duration);
                let into = t - (self.pass(duration) - 2.0 * x);
                let over = (into > 0.0 && x > 0.0).then(|| (at(into), (into / x).min(1.0) as f32));
                Moment { time: at(t + x), over }
            }
        }
    }
}

impl Look {
    /// Bring every value into its range, for files written by hand or by other versions.
    pub fn sanitize(&mut self) {
        fn fix(v: &mut f32, min: f32, max: f32, default: f32) {
            *v = if v.is_finite() { v.clamp(min, max) } else { default };
        }
        let p = &mut self.picture;
        fix(&mut p.zoom, 1.0, 8.0, 1.0);
        for v in [&mut p.pan_x, &mut p.pan_y, &mut p.brightness, &mut p.contrast, &mut p.saturation, &mut p.warmth] {
            fix(v, -1.0, 1.0, 0.0);
        }
        p.turn %= 4;
        for v in [&mut p.start, &mut p.end] {
            *v = if v.is_finite() { v.max(0.0) } else { 0.0 };
        }
        p.speed = if p.speed.is_finite() { p.speed.clamp(0.25, 4.0) } else { 1.0 };
        p.fps = [10, 15, 20, 30].into_iter().min_by_key(|f| p.fps.abs_diff(*f)).unwrap();
        self.name = self.name.chars().take(60).collect();
        self.texts.truncate(50);
        let mut live = 0;
        let mut ids = std::collections::HashSet::new();
        for t in &mut self.texts {
            while !ids.insert(t.id) {
                t.id = t.id.wrapping_add(1);
            }
            fix(&mut t.x, 0.0, 320.0, 160.0);
            fix(&mut t.y, 0.0, 240.0, 120.0);
            fix(&mut t.size, 8.0, 200.0, 48.0);
            fix(&mut t.opacity, 0.0, 1.0, 1.0);
            fix(&mut t.edge_size, 0.0, 8.0, 3.0);
            t.prefix = t.prefix.chars().filter(|c| !c.is_control()).take(32).collect();
            if let Content::Text(s) = &mut t.content
                && s.chars().count() > 200
            {
                *s = s.chars().take(200).collect();
            }
            if matches!(t.content, Content::Live(_)) && t.visible {
                live += 1;
                t.visible = live <= MAX_LIVE;
            }
        }
    }

    pub fn parse(json: &str) -> serde_json::Result<Self> {
        let mut look: Self = serde_json::from_str(json)?;
        look.sanitize();
        Ok(look)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(p: &Picture, d: f64) -> Vec<f64> {
        (0..p.frame_count(d)).map(|i| (p.moment(i, d).time * 1000.0).round() / 1000.0).collect()
    }

    #[test]
    fn loops() {
        let mut p = Picture { fps: 10, ..Default::default() };
        assert_eq!(times(&p, 0.5), [0.0, 0.1, 0.2, 0.3, 0.4]);
        p.speed = 2.0;
        assert_eq!(times(&p, 0.8), [0.0, 0.2, 0.4, 0.6]);
        (p.speed, p.start, p.end) = (1.0, 0.2, 0.6);
        assert_eq!(times(&p, 9.0), [0.2, 0.3, 0.4, 0.5]);
        p.loop_style = LoopStyle::BackAndForth;
        assert_eq!(times(&p, 9.0), [0.2, 0.3, 0.4, 0.5, 0.4, 0.3]);
        assert_eq!(p.frame_count(0.0), 1);
    }

    #[test]
    fn blend_runs_into_its_own_start() {
        let p = Picture { fps: 30, loop_style: LoopStyle::Blend, ..Default::default() };
        let n = p.frame_count(3.0);
        assert_eq!(n, 75);
        assert_eq!(p.moment(0, 3.0), Moment { time: 0.5, over: None });
        let (t, k) = p.moment(n - 1, 3.0).over.unwrap();
        // One step before the first picture's moment, and nearly opaque.
        assert!((t - (0.5 - 1.0 / 30.0)).abs() < 1e-6 && k > 0.9);
        assert!(p.moment(n - 16, 3.0).over.is_none());
    }

    #[test]
    fn a_time_of_the_clip_is_found_in_the_loop() {
        for loop_style in [LoopStyle::Restart, LoopStyle::BackAndForth, LoopStyle::Blend] {
            for speed in [0.5, 1.0, 2.0] {
                let p = Picture { fps: 30, loop_style, speed, start: 0.4, ..Default::default() };
                for time in [1.6, 2.0, 2.9] {
                    let frame = (p.position_of(time, 3.0) * 30.0) as u32;
                    let there = p.moment(frame, 3.0).time;
                    assert!((there - time).abs() < 0.08, "{loop_style:?} {speed}x: {time} became {there}");
                }
                assert_eq!(p.position_of(-5.0, 3.0), 0.0);
                assert!(p.position_of(99.0, 3.0) < p.loop_seconds(3.0));
            }
        }
    }

    #[test]
    fn saved_looks_come_back_exactly() {
        let mut look = Look::default();
        for i in 1..2000 {
            (look.picture.start, look.picture.speed) = (i as f64 * 0.037_123_7, 0.25 + i as f64 / 1777.0);
            look.picture.zoom = 1.0 + i as f32 / 333.3;
            assert_eq!(Look::parse(&serde_json::to_string(&look).unwrap()).unwrap(), look);
        }
    }

    #[test]
    fn bad_values_are_brought_in() {
        let l = Look::parse(
            r#"{"later_field":1,"picture":{"zoom":99,"fps":25,"turn":7,"start":-3,"end":1e300,"speed":0},"texts":[{"size":1e9},{"content":{"Live":"Clock24"},"x":-5}]}"#,
        )
        .unwrap();
        assert_eq!((l.picture.zoom, l.picture.turn, l.picture.start, l.picture.speed), (8.0, 3, 0.0, 0.25));
        assert!([20, 30].contains(&l.picture.fps));
        assert_eq!((l.texts[0].size, l.texts[1].x), (200.0, 0.0));
        assert_ne!(l.texts[0].id, l.texts[1].id);
        assert!(l.picture.frame_count(1e9) <= MAX_FRAMES);
        assert_eq!(l.picture.range(2.0), (0.0, 2.0));
        assert_eq!(Look::parse("{}").unwrap(), Look::default());
    }
}
