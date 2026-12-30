//! The few things that need the operating system: local time, and how the player is doing.
use trscreen_core::live::Sample;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Connected,
    NotFound,
    Trcc,
    Starting,
    NotRunning,
    NotInstalled,
    /// Not a Windows computer.
    PreviewOnly,
}

/// Now, with believable readings: the editor shows what they will look like, not what they are.
pub fn example() -> Sample {
    Sample { cpu: Some(37), memory: Some(52), gpu: Some(64), gpu_temp: Some(61), ..now() }
}

/// What the last line of the player's log says about the panel.
#[cfg_attr(not(windows), allow(dead_code))]
fn from_log(log: &str) -> Status {
    // Newest line that is about the panel; the ones about the reel file say nothing here.
    log.lines()
        .rev()
        .find_map(|l| {
            let says = |s: &str| l.contains(s);
            if says("playing on") {
                Some(Status::Connected)
            } else if says("TRCC is open") {
                Some(Status::Trcc)
            } else if says("panel not found") || says("cannot open the panel") || says("unexpected panel") || says("no answer") {
                Some(Status::NotFound)
            } else if ["asleep", "still starting", "did not start", "not accepted", "drive numbers"].iter().any(|s| says(s)) {
                Some(Status::Starting)
            } else {
                None
            }
        })
        .unwrap_or(Status::Starting)
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, SYSTEMTIME},
        System::{SystemInformation::GetLocalTime, Threading::OpenMutexW},
    };
    const FOLDER: &str = r"C:\Program Files\TRscreen";
    const SYNCHRONIZE: u32 = 0x0010_0000;

    pub fn now() -> Sample {
        let mut t = SYSTEMTIME::default();
        // SAFETY: writes one SYSTEMTIME.
        unsafe { GetLocalTime(&mut t) };
        Sample {
            year: t.wYear,
            month: t.wMonth as u8,
            day: t.wDay as u8,
            weekday: t.wDayOfWeek as u8,
            hour: t.wHour as u8,
            minute: t.wMinute as u8,
            second: t.wSecond as u8,
            ..Sample::default()
        }
    }

    fn player_runs() -> bool {
        let name: Vec<u16> = r"Global\TRscreen".encode_utf16().chain([0]).collect();
        // SAFETY: the name is terminated; a handle that was opened is closed once.
        unsafe {
            let h = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
            if h.is_null() {
                // The player runs as administrator, so not being let in also means that it is there.
                return GetLastError() == ERROR_ACCESS_DENIED;
            }
            CloseHandle(h);
        }
        true
    }

    pub fn status() -> Status {
        let folder = std::path::Path::new(FOLDER);
        if player_runs() {
            let log = std::fs::read(folder.join("trscreen.log")).unwrap_or_default();
            from_log(&String::from_utf8_lossy(&log))
        } else if folder.join("trscreen-player.exe").is_file() {
            Status::NotRunning
        } else {
            Status::NotInstalled
        }
    }

    /// Start the player the way Windows does at sign-in. It needs administrator rights, which the task has.
    pub fn start_player() -> bool {
        let mut c = std::process::Command::new("schtasks.exe");
        c.args(["/run", "/tn", "TRscreen"]).creation_flags(0x0800_0000);
        c.status().is_ok_and(|s| s.success())
    }
}

#[cfg(unix)]
mod os {
    use super::*;

    pub fn now() -> Sample {
        // SAFETY: localtime_r fills the struct it is given; all-zero is a valid `tm`.
        let t = unsafe {
            let mut t: libc::tm = std::mem::zeroed();
            let secs = libc::time(std::ptr::null_mut());
            libc::localtime_r(&secs, &mut t);
            t
        };
        Sample {
            year: (t.tm_year + 1900) as u16,
            month: t.tm_mon as u8 + 1,
            day: t.tm_mday as u8,
            weekday: t.tm_wday as u8,
            hour: t.tm_hour as u8,
            minute: t.tm_min as u8,
            second: t.tm_sec as u8,
            ..Sample::default()
        }
    }
    pub fn status() -> Status {
        Status::PreviewOnly
    }
    pub fn start_player() -> bool {
        false
    }
}
pub use os::{now, start_player, status};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_lines() {
        let line = |s: &str| format!("2026-12-25 21:00:00 {s}\n");
        let log = line("reel loaded")
            + &line(r"playing on \\.\PhysicalDrive3")
            + &line("reel loaded")
            + &line("cannot open reel; keeping the old reel: x");
        assert_eq!(from_log(&log), Status::Connected);
        assert_eq!(from_log(&(log.clone() + &line("TRCC is open, waiting"))), Status::Trcc);
        assert_eq!(from_log(&(log.clone() + &line("panel not found"))), Status::NotFound);
        assert_eq!(from_log(&(log + &line("PC was asleep, reconnecting"))), Status::Starting);
        assert_eq!(from_log(""), Status::Starting);
    }

    #[test]
    fn the_clock_works() {
        let s = now();
        assert!(s.year >= 2026 && (1..=12).contains(&s.month) && (1..=31).contains(&s.day) && s.hour < 24);
    }
}
