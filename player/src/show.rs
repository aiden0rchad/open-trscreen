//! Which pictures the panel needs. Every picture is USB traffic, so one that it already shows is only
//! repeated to keep it from going back to its own logo, which it does after 2-3 seconds without any.
use std::{io, mem::swap, time::Duration};
use trscreen_core::{FRAME_BYTES, live::Stencil, reel::Reel};
const REPEAT: Duration = Duration::from_millis(950);
pub struct Show {
    now: Vec<u8>,
    next: Vec<u8>,
    letters: Stencil,
    /// The picture of the reel that is on the panel, and when it was sent.
    shown: Option<u32>,
    sent: Duration,
}
impl Show {
    pub fn new() -> Self {
        Self { now: vec![0; FRAME_BYTES], next: vec![0; FRAME_BYTES], letters: Stencil::default(), shown: None, sent: Duration::ZERO }
    }
    /// The panel shows nothing of ours: a new connection or a new reel.
    pub fn forget(&mut self) {
        self.shown = None;
    }
    /// What to send at `time` so that the panel shows this picture with these texts, if anything.
    /// The texts of a new reel count as changed.
    pub fn picture<'a>(
        &'a mut self,
        reel: &'a Reel,
        frame: u32,
        texts: &[String],
        texts_changed: bool,
        time: Duration,
    ) -> io::Result<Option<&'a [u8]>> {
        let before = self.shown;
        let ready = reel.in_memory(frame);
        let same = |i| i == frame || ready.is_some() && reel.in_memory(i) == ready;
        let ready = ready.filter(|_| reel.items.is_empty());
        if texts_changed {
            self.letters.set(reel.items.iter().zip(texts));
        }
        let new = if !texts_changed && before.is_some_and(same) {
            false
        } else if ready.is_some() {
            true
        } else {
            reel.read_frame(frame, &mut self.next)?;
            self.letters.put(&mut self.next);
            swap(&mut self.now, &mut self.next);
            before.is_none() || self.now != self.next
        };
        self.shown = Some(frame);
        if !new && time.saturating_sub(self.sent) < REPEAT {
            return Ok(None);
        }
        self.sent = time;
        Ok(Some(ready.unwrap_or(&self.now)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use trscreen_core::{
        live::{Align, Glyph, Item, LiveKind},
        reel::ReelWriter,
    };
    fn reel(name: &str, pictures: &[u8], items: &[Item], load: bool) -> Reel {
        let dir = std::env::temp_dir().join(format!("trscreen-show-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let mut w = ReelWriter::create(&path, 100_000, pictures.len() as u32, items, false).unwrap();
        for p in pictures {
            w.push(&vec![*p; FRAME_BYTES]).unwrap();
        }
        w.finish().unwrap();
        let mut r = Reel::open(&path).unwrap();
        if load {
            r.load().unwrap();
        }
        r
    }
    #[test]
    fn only_new_pictures_and_one_a_second() {
        for load in [true, false] {
            let r = reel(if load { "a" } else { "b" }, &[1, 1, 2, 1], &[], load);
            let mut s = Show::new();
            let at = |s: &mut Show, frame, ms| {
                s.picture(&r, frame, &[], false, Duration::from_millis(ms)).unwrap().map(|p| {
                    assert!(p.len() == FRAME_BYTES && p.iter().all(|b| *b == p[0]));
                    p[0]
                })
            };
            // The second picture is the same as the first, and so is the fourth as the first of the next round.
            let sent: Vec<_> = (0..8).map(|i| at(&mut s, i % 4, 100 * u64::from(i))).collect();
            assert_eq!(sent, [Some(1), None, Some(2), Some(1), None, None, Some(2), Some(1)]);
            // Held still: repeated in time for the panel.
            let sent: Vec<_> = (1..=4).map(|i| at(&mut s, 3, 700 + 500 * i)).collect();
            assert_eq!(sent, [None, Some(1), None, Some(1)]);
            s.forget();
            assert_eq!(at(&mut s, 3, 2701), Some(1));
        }
    }
    #[test]
    fn the_same_picture_without_the_memory() {
        let mut r = reel("e", &[1, 2, 3], &[], true);
        let mut s = Show::new();
        let first = |p: io::Result<Option<&[u8]>>| p.unwrap().map(|p| (p.len(), p[0]));
        assert_eq!(first(s.picture(&r, 1, &[], false, Duration::ZERO)), Some((FRAME_BYTES, 2)));
        r.unload();
        s.forget();
        for ms in [500, 1500, 2500] {
            assert_eq!(first(s.picture(&r, 1, &[], false, Duration::from_millis(ms))), Some((FRAME_BYTES, 2)));
        }
        r.load().unwrap();
        assert_eq!(first(s.picture(&r, 2, &[], false, Duration::from_millis(2600))), Some((FRAME_BYTES, 3)));
    }
    #[test]
    fn a_text_is_drawn_when_it_changes() {
        let glyph = |ch, fill| Glyph { ch, advance: 4.0, x: 0, y: 0, w: 4, h: 4, fill: vec![fill; 16], edge: Vec::new() };
        let item = Item {
            kind: LiveKind::CpuLoad,
            align: Align::Left,
            x: 50.0,
            y: 50.0,
            line: 10.0,
            color: [255; 3],
            edge_color: [0; 3],
            opacity: 255,
            prefix: String::new(),
            glyphs: vec![glyph('a', 255), glyph('b', 0)],
        };
        for load in [true, false] {
            let r = reel(if load { "c" } else { "d" }, &[0], std::slice::from_ref(&item), load);
            let mut s = Show::new();
            let mut at = |text: &str, changed, ms| {
                let p = s.picture(&r, 0, &[text.to_owned()], changed, Duration::from_millis(ms)).unwrap();
                p.map(|p| p.iter().any(|b| *b != 0))
            };
            assert_eq!(at("a", true, 0), Some(true));
            assert_eq!(at("a", false, 500), None);
            assert_eq!(at("a", false, 1000), Some(true));
            // The old letters must not stay under the new ones.
            assert_eq!(at("b", true, 1500), Some(false));
        }
    }
}
