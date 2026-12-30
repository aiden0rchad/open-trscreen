//! Ten animated screens that come with the program, each with live readings in the right places.
//! `tools/make_samples.py` draws them. Their labels are part of the picture; only the values are texts.
use trscreen_core::{
    live::{Align, LiveKind},
    look::{Content, Edge, TextItem},
};

/// Comes with the program, so that the samples look the same everywhere.
pub const FONT: &str = "Chakra Petch";
pub const FONT_FILES: [&[u8]; 2] = [include_bytes!("../assets/ChakraPetch-Bold.ttf"), include_bytes!("../assets/ChakraPetch-SemiBold.ttf")];

/// What it shows, which side of the text x is, x, y, size, colour.
type Place = (LiveKind, Align, f32, f32, f32, [u8; 3]);

pub struct Screen {
    pub name: &'static str,
    pub file: &'static [u8],
    pub thumb: &'static [u8],
    texts: &'static [Place],
}

impl Screen {
    pub fn texts(&self) -> Vec<TextItem> {
        let item = |(i, &(kind, align, x, y, size, color)): (usize, &Place)| TextItem {
            id: i as u64 + 1,
            content: Content::Live(kind),
            font: FONT.into(),
            edge: Edge::Shadow,
            edge_size: 2.0,
            align,
            x,
            y,
            size,
            color,
            ..TextItem::default()
        };
        self.texts.iter().enumerate().map(item).collect()
    }
}

macro_rules! sample {
    ($name:literal, $($text:expr),+) => {
        Screen {
            name: $name,
            file: include_bytes!(concat!("../assets/samples/", $name, ".webp")),
            thumb: include_bytes!(concat!("../assets/samples/", $name, ".jpg")),
            texts: &[$($text),+],
        }
    };
}

use Align::{Center, Left, Right};
use LiveKind::{Clock24, CpuLoad, DateShort, GpuLoad, GpuTemp, MemoryLoad};
const WHITE: [u8; 3] = [255; 3];

pub static SAMPLES: [Screen; 10] = [
    sample!(
        "Reactor",
        (CpuLoad, Center, 160.0, 121.0, 42.0, WHITE),
        (GpuTemp, Left, 13.0, 38.0, 25.0, WHITE),
        (MemoryLoad, Right, 307.0, 38.0, 25.0, WHITE)
    ),
    sample!("Circuit", (CpuLoad, Center, 160.0, 131.0, 34.0, WHITE)),
    sample!(
        "Monitor",
        (CpuLoad, Left, 24.0, 48.0, 41.0, WHITE),
        (GpuTemp, Left, 24.0, 125.0, 41.0, WHITE),
        (MemoryLoad, Left, 24.0, 202.0, 41.0, WHITE)
    ),
    sample!(
        "Data core",
        (CpuLoad, Center, 56.0, 221.0, 27.0, WHITE),
        (GpuTemp, Center, 160.0, 221.0, 27.0, WHITE),
        (MemoryLoad, Center, 264.0, 221.0, 27.0, WHITE)
    ),
    sample!(
        "Radar",
        (CpuLoad, Left, 236.0, 53.0, 28.0, WHITE),
        (GpuTemp, Left, 236.0, 128.0, 28.0, WHITE),
        (MemoryLoad, Left, 236.0, 203.0, 28.0, WHITE)
    ),
    sample!(
        "Spectrum",
        (CpuLoad, Left, 15.0, 41.0, 29.0, WHITE),
        (Clock24, Center, 160.0, 32.0, 36.0, WHITE),
        (GpuLoad, Right, 304.0, 41.0, 29.0, WHITE)
    ),
    sample!("Memory", (Clock24, Center, 160.0, 108.0, 64.0, WHITE), (DateShort, Center, 160.0, 143.5, 19.0, [168, 180, 255])),
    sample!("Wafer", (Clock24, Center, 160.0, 111.0, 66.0, WHITE), (DateShort, Center, 160.0, 150.0, 21.0, [198, 208, 222])),
    sample!("Hex grid", (Clock24, Center, 160.0, 110.0, 58.0, [255, 244, 228]), (DateShort, Center, 160.0, 147.0, 20.0, [255, 190, 120])),
    sample!("Tunnel", (Clock24, Center, 112.0, 201.0, 44.0, WHITE), (DateShort, Center, 219.5, 201.0, 18.0, [170, 230, 255])),
];
