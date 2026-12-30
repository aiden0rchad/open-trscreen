use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use trscreen_core::live::{self, Item, LiveKind, Sample};
use windows_sys::{
    Wdk::Graphics::Direct3D::*,
    Win32::{
        Foundation::*,
        System::{SystemInformation::*, Threading::GetSystemTimes},
    },
};
/// The graphics card as Windows itself sees it, of any maker. The makers' own libraries give the same numbers,
/// but NVIDIA's takes 23 MB of memory as soon as it is started.
struct Gpu {
    adapter: u32,
    id: LUID,
    /// How long the 3D engine had worked in all, and when that was asked.
    worked: Option<(i64, Instant)>,
}
fn ask<T>(adapter: u32, what: KMTQUERYADAPTERINFOTYPE, answer: &mut T) -> bool {
    let mut q = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: what,
        pPrivateDriverData: (answer as *mut T).cast(),
        PrivateDriverDataSize: size_of::<T>() as u32,
    };
    // SAFETY: The callers pair each question with the plain structure that Windows documents for it; its size is given.
    unsafe { D3DKMTQueryAdapterInfo(&mut q) == 0 }
}
fn close(adapter: u32) {
    // SAFETY: Each adapter that was opened is closed once.
    unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: adapter }) };
}
impl Gpu {
    /// The card with the most memory of its own, which is the one that games use.
    fn open() -> Option<Self> {
        let mut list = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut all = D3DKMT_ENUMADAPTERS2 { NumAdapters: list.len() as u32, pAdapters: list.as_mut_ptr() };
        // SAFETY: The list has room for as many adapters as it says.
        if unsafe { D3DKMTEnumAdapters2(&mut all) } != 0 {
            return None;
        }
        let list = &list[..list.len().min(all.NumAdapters as usize)];
        let own_memory = |a: &&D3DKMT_ADAPTERINFO| {
            let mut m = D3DKMT_SEGMENTSIZEINFO::default();
            if ask(a.hAdapter, KMTQAITYPE_GETSEGMENTSIZE, &mut m) { m.DedicatedVideoMemorySize } else { 0 }
        };
        let best = list.iter().max_by_key(own_memory);
        for a in list {
            if best.is_some_and(|b| b.hAdapter != a.hAdapter) {
                close(a.hAdapter);
            }
        }
        best.map(|a| Self { adapter: a.hAdapter, id: a.AdapterLuid, worked: None })
    }
    fn sample(&mut self, want_load: bool, want_temp: bool) -> (Option<u8>, Option<u8>) {
        let mut temperature = None;
        if want_temp {
            let mut p = D3DKMT_ADAPTER_PERFDATA::default();
            // In tenths of a degree. A driver that does not know it says 0.
            if ask(self.adapter, KMTQAITYPE_ADAPTERPERFDATA, &mut p) && p.Temperature > 0 {
                temperature = Some(((p.Temperature + 5) / 10).min(255) as u8);
            }
        }
        let mut load = None;
        if want_load {
            // The first engine is the 3D one. Each engine costs a third of a millisecond, so the others are left alone.
            let mut q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_NODE, AdapterLuid: self.id, ..Default::default() };
            q.Anonymous.QueryNode = D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: 0 };
            // SAFETY: Windows writes the answer into the same structure, which is ours and may be written.
            if unsafe { D3DKMTQueryStatistics((&raw mut q).cast_const()) } == 0 {
                // SAFETY: This is the answer to the question about a node; it consists of plain numbers.
                let worked = unsafe { q.QueryResult.NodeInformation.GlobalInformation.RunningTime };
                let now = Instant::now();
                if let Some((before, then)) = self.worked.replace((worked, now)) {
                    let passed = (now - then).as_nanos() as f64 / 100.;
                    load = Some((100. * worked.saturating_sub(before) as f64 / passed.max(1.)).clamp(0., 100.).round() as u8);
                }
            }
        }
        (load, temperature)
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        close(self.adapter);
    }
}
pub struct Readings {
    clock: bool,
    cpu: bool,
    memory: bool,
    gpu: bool,
    temp: bool,
    card: Option<Gpu>,
    /// Readings in a row without an answer, and when to look for the card again.
    misses: u8,
    reload: Instant,
    old_cpu: Option<(u64, u64)>,
    last: Sample,
    initialized: bool,
    new: String,
    next: Instant,
    next_gpu: Instant,
}
fn needs(items: &[Item], kind: LiveKind) -> bool {
    items.iter().any(|i| i.kind == kind)
}
impl Readings {
    pub fn new(items: &[Item]) -> Self {
        use LiveKind::*;
        let gpu = needs(items, GpuLoad);
        let temp = needs(items, GpuTemp) || needs(items, GpuTempF);
        Self {
            clock: items.iter().any(|i| (i.kind as u16) <= DateNumeric as u16),
            cpu: needs(items, CpuLoad),
            memory: needs(items, MemoryLoad),
            gpu,
            temp,
            card: None,
            misses: 0,
            reload: Instant::now(),
            old_cpu: None,
            last: Sample::default(),
            initialized: false,
            new: String::with_capacity(256),
            next: Instant::now(),
            next_gpu: Instant::now(),
        }
    }
    /// Bring the texts up to date, and tell whether one of them changed. `gpu_every` is the time between two looks
    /// at the graphics card.
    pub fn update(&mut self, items: &[Item], texts: &mut [String], gpu_every: Duration) -> bool {
        let now = Instant::now();
        let mut sample = self.last;
        // SAFETY: Each OS call writes to a correctly sized output, and no pointer escapes.
        unsafe {
            if self.clock {
                // Looked at for every picture, so that a clock with seconds never skips one.
                let mut t = SYSTEMTIME::default();
                GetLocalTime(&mut t);
                sample.year = t.wYear;
                sample.month = t.wMonth as u8;
                sample.day = t.wDay as u8;
                sample.weekday = t.wDayOfWeek as u8;
                sample.hour = t.wHour as u8;
                sample.minute = t.wMinute as u8;
                sample.second = t.wSecond as u8;
            }
            let due = now >= self.next;
            if due {
                self.next = now + Duration::from_secs(1);
            }
            if due && self.cpu {
                let mut idle = FILETIME::default();
                let mut kernel = FILETIME::default();
                let mut user = FILETIME::default();
                let value = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
                sample.cpu = None;
                if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
                    let idle = value(idle);
                    let total = value(kernel).saturating_add(value(user));
                    if let Some((old_idle, old_total)) = self.old_cpu {
                        let elapsed = total.saturating_sub(old_total);
                        if elapsed > 0 {
                            sample.cpu =
                                Some((100. * (1. - idle.saturating_sub(old_idle) as f64 / elapsed as f64)).clamp(0., 100.).round() as u8);
                        }
                    }
                    self.old_cpu = Some((idle, total));
                }
            }
            if due && self.memory {
                let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
                sample.memory = if GlobalMemoryStatusEx(&mut m) != 0 { Some(m.dwMemoryLoad.min(100) as u8) } else { None };
            }
        }
        if (self.gpu || self.temp) && now >= self.next_gpu {
            self.next_gpu = now + gpu_every;
            // The driver is not there yet right after sign-in, and goes away for a moment when it is updated.
            if self.card.is_none() && now >= self.reload {
                self.reload = now + Duration::from_secs(30);
                self.card = Gpu::open();
            }
            (sample.gpu, sample.gpu_temp) = self.card.as_mut().map_or((None, None), |c| c.sample(self.gpu, self.temp));
            self.misses = if sample.gpu.is_none() && sample.gpu_temp.is_none() { self.misses.saturating_add(1) } else { 0 };
            if self.misses >= 5 {
                (self.card, self.misses) = (None, 0);
            }
        }
        let mut changed = false;
        if !self.initialized || self.last != sample {
            for (item, text) in items.iter().zip(texts) {
                live::text(item.kind, &sample, &mut self.new);
                if *text != self.new {
                    std::mem::swap(text, &mut self.new);
                    changed = true;
                }
            }
        }
        self.last = sample;
        self.initialized = true;
        changed
    }
}
