//! The panel behind Windows: finding it, sending pictures, and carrying on after sleep, unplugging and new reels.
//! Panel commands as documented by https://github.com/Lexonight1/thermalright-trcc-linux
mod telemetry;
use crate::{
    show::Show,
    timing::{self, Decision},
};
use std::{
    ffi::OsString,
    fs::OpenOptions,
    io::Write,
    mem::{size_of, zeroed},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use trscreen_core::reel::Reel;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Storage::FileSystem::*,
    System::{IO::DeviceIoControl, Memory::OpenFileMappingW, SystemInformation::*, Threading::*},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
const CHUNK: usize = 0xe100;
/// How often to look at the reel, at TRCC and at what fills the screen.
const LOOK: Duration = Duration::from_secs(1);
/// The time per picture while holding still, short enough for a clock with seconds.
const HOLD: Duration = Duration::from_millis(500);
fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}
struct Handle(HANDLE);
impl Handle {
    fn valid(&self) -> bool {
        !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        if self.valid() {
            // SAFETY: This wrapper owns the handle, and closes it once.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
struct Log {
    path: PathBuf,
    last: String,
}
impl Log {
    fn new(path: Option<&Path>) -> Self {
        Self {
            path: path.map(Path::to_owned).unwrap_or_else(|| std::env::current_exe().unwrap_or_default().with_file_name("trscreen.log")),
            last: String::new(),
        }
    }
    fn state(&mut self, message: &str) {
        if self.last == message {
            return;
        }
        self.last.clear();
        self.last.push_str(message);
        if std::fs::metadata(&self.path).is_ok_and(|m| m.len() > 100_000)
            && let Ok(all) = std::fs::read(&self.path)
        {
            // Keep the newest part: the editor reads from it how the panel is doing.
            let tail = &all[all.len().saturating_sub(20_000)..];
            let whole = tail.iter().position(|&b| b == b'\n').map_or(0, |n| n + 1);
            let _ = std::fs::write(&self.path, &tail[whole..]);
        }
        let mut time = SYSTEMTIME::default();
        // SAFETY: GetLocalTime writes one initialized, correctly sized SYSTEMTIME.
        unsafe {
            GetLocalTime(&mut time);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = writeln!(
                f,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {message}",
                time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
            );
        }
    }
}
pub fn log_check(path: Option<&Path>, message: &str) {
    Log::new(path).state(message);
}
#[repr(C)]
struct PassThrough {
    length: u16,
    status: u8,
    path: u8,
    target: u8,
    lun: u8,
    cdb_length: u8,
    sense_length: u8,
    data_in: u8,
    data_length: u32,
    timeout: u32,
    data: *mut u8,
    sense_offset: u32,
    cdb: [u8; 16],
    sense: [u8; 36],
}
struct Panel {
    disk: Handle,
    media: Handle,
}
fn open(path: &[u16], access: u32) -> Handle {
    // SAFETY: path is terminated UTF-16; no borrowed pointers survive the call.
    Handle(unsafe { CreateFileW(path.as_ptr(), access, 3, null(), OPEN_EXISTING, 0, null_mut()) })
}
fn is_panel(h: &Handle) -> bool {
    let q = [0u8; 12];
    let mut d = [0u8; 1024];
    let mut n = 0;
    // SAFETY: All buffers and their byte lengths match; this is a read-only identity query.
    if unsafe { DeviceIoControl(h.0, 0x2d1400, q.as_ptr().cast(), 12, d.as_mut_ptr().cast(), 1024, &mut n, null_mut()) } == 0
        || !(36..=1024).contains(&n)
    {
        return false;
    }
    let number = |at| u32::from_le_bytes(d[at..at + 4].try_into().expect("fixed descriptor"));
    let field = |at| {
        let offset = number(at) as usize;
        if offset == 0 || offset >= n as usize {
            return &d[0..0];
        }
        let b = &d[offset..n as usize];
        b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].trim_ascii()
    };
    number(28) == 7 && field(12) == b"USBLCD" && field(16) == b"USB PRC System"
}
impl Panel {
    fn read(&self, cmd: u32, into: &mut [u8]) -> Result<(), u32> {
        // SAFETY: The buffer is ours to write to until the call returns.
        unsafe { self.command(cmd, into.as_mut_ptr(), into.len(), true) }
    }
    fn write(&self, cmd: u32, data: &[u8]) -> Result<(), u32> {
        // SAFETY: The direction is out, so the driver only reads from the buffer.
        unsafe { self.command(cmd, data.as_ptr().cast_mut(), data.len(), false) }
    }
    /// `data` must be valid for `len` bytes during the call, and writable if `read`.
    unsafe fn command(&self, cmd: u32, data: *mut u8, len: usize, read: bool) -> Result<(), u32> {
        // SAFETY: All-zero is valid for this C request structure.
        let mut p: PassThrough = unsafe { zeroed() };
        p.length = 56;
        p.cdb_length = 16;
        p.sense_length = 32;
        p.data_in = u8::from(read);
        p.data_length = len as u32;
        p.timeout = 5;
        p.data = data;
        p.sense_offset = 56;
        p.cdb[..4].copy_from_slice(&cmd.to_le_bytes());
        p.cdb[12..].copy_from_slice(&(len as u32).to_le_bytes());
        let mut n = 0;
        let ptr = (&mut p as *mut PassThrough).cast();
        // SAFETY: PassThrough includes the sense buffer at offset 56 and stays alive for synchronous IO.
        let ok = unsafe {
            DeviceIoControl(
                self.disk.0,
                0x4d014,
                ptr,
                size_of::<PassThrough>() as u32,
                ptr,
                size_of::<PassThrough>() as u32,
                &mut n,
                null_mut(),
            )
        };
        if ok == 0 {
            // SAFETY: GetLastError is read immediately after the failed Windows call.
            Err(unsafe { GetLastError() })
        } else if p.status != 0 {
            Err(u32::from(p.status))
        } else {
            Ok(())
        }
    }
    fn connect(scratch: &mut [u8], log: &mut Log) -> Option<Self> {
        let mut found = None;
        for i in 0..32 {
            let name = format!(r"\\.\PhysicalDrive{i}");
            let path = wide(std::ffi::OsStr::new(&name));
            let h = open(&path, 0);
            if h.valid() && is_panel(&h) {
                found = Some((path, h, name));
                break;
            }
        }
        let Some((path, media, name)) = found else {
            log.state("panel not found");
            return None;
        };
        let disk = open(&path, 0xc0000000);
        if !disk.valid() {
            log.state(&format!("cannot open the panel, error {}", std::io::Error::last_os_error()));
            return None;
        }
        if !is_panel(&disk) {
            log.state("drive numbers changed, trying again");
            return None;
        }
        let panel = Self { disk, media };
        let on = 1u8;
        let mut n = 0;
        // SAFETY: The verified panel owns this media lock; the one-byte input disables polling until handle close.
        unsafe {
            DeviceIoControl(panel.media.0, 0x2d0944, (&on as *const u8).cast(), 1, null_mut(), 0, &mut n, null_mut());
        }
        scratch.fill(0);
        if let Err(e) = panel.read(0xf5, scratch)
            && e != 121
        {
            log.state(&format!("no answer from the panel, error {e}"));
            return None;
        }
        if scratch[4..8] == [0xa1, 0xa2, 0xa3, 0xa4] {
            log.state("panel is still starting");
            return None;
        }
        if scratch[0] != 50 {
            log.state(&format!("unexpected panel type {}", scratch[0]));
            return None;
        }
        thread::sleep(Duration::from_secs(1));
        scratch.fill(0);
        if let Err(e) = panel.write(0x1f5, scratch) {
            log.state(&format!("panel did not start, error {e}"));
            return None;
        }
        thread::sleep(Duration::from_millis(100));
        log.state(&format!("playing on {name}"));
        Some(panel)
    }
    fn frame(&self, bytes: &[u8]) -> Result<(), u32> {
        for (k, b) in bytes.chunks(CHUNK).enumerate() {
            // The panel sometimes answers "general failure" once; the maker's program also tries three times.
            let mut tries = 3;
            while let Err(e) = self.write(0x101f5 | (k as u32) << 24, b) {
                tries -= 1;
                if e != ERROR_GEN_FAILURE || tries == 0 {
                    return Err(e);
                }
            }
        }
        Ok(())
    }
}
fn trcc(name: &[u16]) -> bool {
    // SAFETY: name is terminated; the returned mapping is owned by the wrapper.
    Handle(unsafe { OpenFileMappingW(4, 0, name.as_ptr()) }).valid()
}
/// Whether a game or a video fills the screen the user is working on. Only asks Windows about the front window's
/// place and style; the program behind it is never touched, so that anti-cheat programs have nothing to object to.
fn screen_is_filled() -> bool {
    // SAFETY: The window may close at any moment, and then these calls fail. Outputs have the documented layouts.
    unsafe {
        let window = GetForegroundWindow();
        let (mut place, mut screen) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        // A maximized window has a title bar, and can cover the whole screen when the taskbar hides itself.
        if window.is_null()
            || GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION
            || GetWindowRect(window, &mut place) == 0
            || GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen) == 0
        {
            return false;
        }
        let all = screen.rcMonitor;
        if place.left > all.left || place.top > all.top || place.right < all.right || place.bottom < all.bottom {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        // The desktop, and the full-screen parts of Windows itself such as Start and Alt+Tab.
        !["Progman", "WorkerW", "Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow"].contains(&class.as_str())
    }
}
fn efficiency() {
    // SAFETY: Calls operate on this process. Optional policy failures are harmless.
    unsafe {
        let process = GetCurrentProcess();
        SetPriorityClass(process, BELOW_NORMAL_PRIORITY_CLASS);
        let policy = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1, StateMask: 1 };
        SetProcessInformation(
            process,
            ProcessPowerThrottling,
            (&policy as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        let mut len = 0;
        GetSystemCpuSetInformation(null_mut(), 0, &mut len, process, 0);
        if len == 0 || len > 1024 * 1024 {
            return;
        }
        // u64 backing supplies the alignment required by SYSTEM_CPU_SET_INFORMATION.
        let mut data = vec![0u64; (len as usize).div_ceil(8)];
        if GetSystemCpuSetInformation(data.as_mut_ptr().cast(), len, &mut len, process, 0) == 0 {
            return;
        }
        let mut sets = Vec::new();
        let mut at = 0usize;
        while at + 8 <= len as usize {
            let p = data.as_ptr().cast::<u8>().add(at).cast::<SYSTEM_CPU_SET_INFORMATION>();
            let size = std::ptr::read_unaligned(p.cast::<u32>()) as usize;
            if size < 8 || at.checked_add(size).is_none_or(|end| end > len as usize) {
                break;
            }
            if size >= size_of::<SYSTEM_CPU_SET_INFORMATION>() {
                let info = std::ptr::read_unaligned(p);
                if info.Type == CpuSetInformation {
                    let cpu = info.Anonymous.CpuSet;
                    sets.push((cpu.Id, cpu.EfficiencyClass));
                }
            }
            at += size;
        }
        if let (Some(min), Some(max)) = (sets.iter().map(|s| s.1).min(), sets.iter().map(|s| s.1).max())
            && min != max
        {
            let ids: Vec<_> = sets.iter().filter(|s| s.1 == min).map(|s| s.0).collect();
            SetProcessDefaultCpuSets(process, ids.as_ptr(), ids.len() as u32);
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    time: u64,
    len: u64,
}
fn stamp(path: &[u16]) -> Option<Stamp> {
    let mut info = WIN32_FILE_ATTRIBUTE_DATA::default();
    // SAFETY: path is terminated and info has the documented layout and size.
    if unsafe { GetFileAttributesExW(path.as_ptr(), 0, (&mut info as *mut WIN32_FILE_ATTRIBUTE_DATA).cast()) } == 0 {
        return None;
    }
    Some(Stamp {
        time: (u64::from(info.ftLastWriteTime.dwHighDateTime) << 32) | u64::from(info.ftLastWriteTime.dwLowDateTime),
        len: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
    })
}
struct Playback {
    reel: Reel,
    live: Option<telemetry::Readings>,
    texts: Vec<String>,
}
impl Playback {
    fn open(path: &Path) -> std::io::Result<Self> {
        let mut reel = Reel::open(path)?;
        reel.load()?;
        let live = (!reel.items.is_empty()).then(|| telemetry::Readings::new(&reel.items));
        let texts = reel.items.iter().map(|_| String::with_capacity(256)).collect();
        Ok(Self { reel, live, texts })
    }
}
pub fn run(args: &[OsString]) -> i32 {
    let mut log = Log::new(args.get(1).map(Path::new));
    let mutex_name = wide(std::ffi::OsStr::new(r"Global\TRscreen"));
    // SAFETY: The mutex name is terminated and default security is requested.
    let single = Handle(unsafe { CreateMutexW(null(), 1, mutex_name.as_ptr()) });
    // SAFETY: Read immediately after CreateMutexW, before other OS calls.
    let error = unsafe { GetLastError() };
    if !single.valid() {
        log.state("stopped: cannot create the single-instance mutex");
        return 3;
    }
    if error == ERROR_ALREADY_EXISTS {
        return 1;
    }
    if args.is_empty() || args.len() > 2 {
        log.state("usage: trscreen-player REEL [LOGFILE]");
        return 2;
    }
    efficiency();
    let path = Path::new(&args[0]);
    let path_wide = wide(path.as_os_str());
    let trcc_name = wide(std::ffi::OsStr::new("shareMemory_Image"));
    let mut playback = None;
    let mut seen = None;
    let mut poll: Option<Instant> = None;
    let mut show = Show::new();
    let mut scratch = vec![0; CHUNK];
    let mut panel = None;
    let mut frame = 0;
    let mut filled = false;
    let mut hold = false;
    let mut due = Duration::ZERO;
    let mut origin = Instant::now();
    // SAFETY: Only changes how this thread sees the sizes of windows and screens: in real pixels.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    loop {
        if poll.is_none_or(|t| t.elapsed() >= LOOK) {
            poll = Some(Instant::now());
            let new = stamp(&path_wide);
            if playback.is_none() || new != seen {
                match Playback::open(path) {
                    Ok(p) => {
                        seen = new;
                        playback = Some(p);
                        show.forget();
                        frame = 0;
                        log.state("reel loaded");
                    }
                    Err(e) => {
                        // A damaged file stays damaged until it is written again; anything else may pass by itself.
                        if e.kind() == std::io::ErrorKind::InvalidData {
                            seen = new;
                        }
                        log.state(&format!(
                            "cannot open reel; {}: {e}",
                            if playback.is_some() { "keeping the old reel" } else { "waiting for it" }
                        ));
                    }
                }
            }
            if trcc(&trcc_name) {
                panel = None;
                log.state("TRCC is open, waiting");
            }
            // Twice in a row: Windows fills the screen for a moment now and then.
            let before = std::mem::replace(&mut filled, screen_is_filled());
            hold = filled && (before || hold) && playback.as_ref().is_some_and(|p| !p.reel.in_games);
            // One picture that stands still does not need the whole reel in memory. A game may.
            if let Some(p) = &mut playback
                && p.reel.in_memory(0).is_some() == hold
            {
                if hold {
                    p.reel.unload();
                    show.forget();
                } else {
                    let _ = p.reel.load(); // If it cannot be read, showing the next picture says so.
                }
            }
        }
        let Some(p) = &mut playback else {
            thread::sleep(LOOK);
            continue;
        };
        if panel.is_none() {
            if trcc(&trcc_name) {
                thread::sleep(Duration::from_secs(2));
                continue;
            }
            panel = Panel::connect(&mut scratch, &mut log);
            if panel.is_none() {
                thread::sleep(Duration::from_secs(4));
                continue;
            }
            show.forget();
            origin = Instant::now();
            due = Duration::ZERO;
        }
        let gpu_every = Duration::from_secs(if hold { 5 } else { 2 });
        let changed = p.live.as_mut().is_some_and(|l| l.update(&p.reel.items, &mut p.texts, gpu_every));
        match show.picture(&p.reel, frame, &p.texts, changed, origin.elapsed()) {
            Ok(None) => {}
            Ok(Some(picture)) => {
                if let Err(e) = panel.as_ref().expect("connected panel").frame(picture) {
                    log.state(&format!("picture not accepted, error {e}"));
                    panel = None;
                    thread::sleep(Duration::from_secs(4));
                    continue;
                }
            }
            Err(e) => {
                log.state(&format!("cannot read reel: {e}"));
                playback = None;
                panel = None;
                continue;
            }
        }
        let mut period = Duration::from_micros(u64::from(p.reel.frame_us));
        if hold {
            period = period.max(HOLD);
        } else {
            frame = (frame + 1) % p.reel.frames;
        }
        match timing::after_frame(origin.elapsed(), due, period) {
            Decision::Reconnect => {
                log.state("PC was asleep, reconnecting");
                panel = None;
            }
            Decision::Wait { sleep, next_due } => {
                due = next_due;
                thread::sleep(sleep);
            }
        }
    }
}
