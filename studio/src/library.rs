//! The user's looks on disk. One folder per look; every write is write-then-rename, and nothing broken is ever deleted.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use trscreen_core::{
    clip::Clip,
    look::Look,
    reel::{DRAFT, Draft, rename},
};

const DELETED: &str = "deleted";
const DAY: Duration = Duration::from_secs(24 * 3600);

#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub id: String,
    pub name: String,
}

/// Which look the cooler shows, and how it looked when it was sent.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Current {
    pub look: String,
    pub hash: u64,
}

#[derive(Clone)]
pub struct Library {
    pub root: PathBuf,
}

pub fn data_folder() -> PathBuf {
    if let Some(p) = std::env::var_os("TRSCREEN_DATA") {
        return p.into();
    }
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
    if cfg!(windows) {
        var("LOCALAPPDATA").unwrap_or_default().join("TRscreen")
    } else if cfg!(target_os = "macos") {
        var("HOME").unwrap_or_default().join("Library/Application Support/TRscreen")
    } else {
        var("HOME").unwrap_or_default().join(".local/share/trscreen")
    }
}

/// Changes when anything visible changes. The name does not count.
pub fn look_hash(look: &Look) -> u64 {
    let look = Look { name: String::new(), ..look.clone() };
    let text = serde_json::to_string(&look).unwrap_or_default();
    // FNV-1a: tiny, and the same in every version of the program.
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut d = Draft::create(path)?;
    d.write_all(bytes)?;
    d.finish()
}

impl Library {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        let lib = Self { root };
        for d in ["Looks", "Incoming", "Open"] {
            fs::create_dir_all(lib.root.join(d))?;
        }
        // `deleted` hides a look; its age is how long ago that was.
        lib.sweep("Looks", |p| p.join(DELETED), 30 * DAY);
        lib.sweep("Incoming", Path::to_path_buf, DAY);
        // What an earlier run could not finish, unless somebody is sending right now.
        if let Ok(Some(_sending)) = lib.sending() {
            for e in fs::read_dir(&lib.root)?.flatten() {
                if e.file_name().to_string_lossy().ends_with(DRAFT) {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
        Ok(lib)
    }

    fn sweep(&self, folder: &str, clock: impl Fn(&Path) -> PathBuf, age: Duration) {
        for e in fs::read_dir(self.root.join(folder)).into_iter().flatten().flatten() {
            let old =
                fs::metadata(clock(&e.path())).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > age);
            if old && e.path().is_dir() {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }

    /// `None` when somebody has it. The lock lasts as long as the file is open, also when the program crashes.
    fn locked(&self, name: &str) -> io::Result<Option<File>> {
        fs::create_dir_all(&self.root)?;
        // Windows does not lock a file that is open for appending only.
        let f = File::options().create(true).read(true).append(true).open(self.root.join(name))?;
        match f.try_lock() {
            Ok(()) => Ok(Some(f)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    /// Only one may change what the cooler shows at a time.
    pub fn sending(&self) -> io::Result<Option<File>> {
        self.locked("sending.lock")
    }

    /// Two windows on the same looks would undo each other's changes.
    pub fn claim(&self) -> io::Result<Option<File>> {
        self.locked("window.lock")
    }

    /// Ask the window that is open already to come forward and add these files.
    pub fn hand_over(&self, files: &[PathBuf]) -> io::Result<()> {
        let files: Vec<_> = files.iter().map(|f| std::path::absolute(f).unwrap_or_else(|_| f.clone())).collect();
        fs::create_dir_all(self.root.join("Open"))?;
        write(&self.root.join("Open").join(format!("{}.json", Self::new_id())), &serde_json::to_vec(&files)?)
    }

    /// What other starts of the program handed over.
    pub fn handed_over(&self) -> Option<Vec<PathBuf>> {
        let mut all: Vec<_> = fs::read_dir(self.root.join("Open"))
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        all.sort();
        let files = all.iter().flat_map(|p| {
            let files = fs::read(p).ok().and_then(|b| serde_json::from_slice::<Vec<PathBuf>>(&b).ok());
            let _ = fs::remove_file(p);
            files.unwrap_or_default()
        });
        let files = files.collect();
        (!all.is_empty()).then_some(files)
    }

    /// Changes when looks come or go.
    pub fn changed(&self) -> Option<SystemTime> {
        fs::metadata(self.root.join("Looks")).and_then(|m| m.modified()).ok()
    }

    /// Ids sort by age.
    pub fn new_id() -> String {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        let last = LAST.try_update(Ordering::SeqCst, Ordering::SeqCst, |l| Some(now.max(l + 1))).unwrap_or(0);
        format!("{:013}", now.max(last + 1))
    }

    pub fn folder(&self, id: &str) -> PathBuf {
        self.root.join("Looks").join(id)
    }
    pub fn incoming(&self, id: &str) -> PathBuf {
        self.root.join("Incoming").join(id)
    }
    pub fn reel(&self) -> PathBuf {
        self.root.join("current.reel")
    }

    /// Newest first. Folders that cannot be read are left alone and left out.
    pub fn list(&self) -> Vec<Card> {
        let mut all: Vec<Card> = fs::read_dir(self.root.join("Looks"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let id = e.file_name().into_string().ok()?;
                let name = self.look(&id).ok()?.name;
                let there = self.folder(&id).join("clip.bin").is_file() && !self.folder(&id).join(DELETED).exists();
                there.then_some(Card { id, name })
            })
            .collect();
        all.sort_by(|a, b| b.id.cmp(&a.id));
        all
    }

    pub fn look(&self, id: &str) -> io::Result<Look> {
        Ok(Look::parse(&fs::read_to_string(self.folder(id).join("look.json"))?)?)
    }

    pub fn load(&self, id: &str) -> io::Result<(Look, Clip)> {
        Ok((self.look(id)?, Clip::open(self.folder(id).join("clip.bin"))?))
    }

    pub fn save(&self, id: &str, look: &Look) -> io::Result<()> {
        write(&self.folder(id).join("look.json"), &serde_json::to_vec_pretty(look)?)
    }

    /// Move a finished import into the library in one step.
    pub fn adopt(&self, id: &str, look: &Look) -> io::Result<()> {
        write(&self.incoming(id).join("look.json"), &serde_json::to_vec_pretty(look)?)?;
        rename(&self.incoming(id), &self.folder(id), 40)
    }

    pub fn duplicate(&self, id: &str) -> io::Result<String> {
        let mut look = self.look(id)?;
        look.name = format!("{} copy", look.name).chars().take(60).collect();
        let new = Self::new_id();
        fs::create_dir_all(self.incoming(&new))?;
        for f in ["clip.bin", "thumb.png"] {
            let copied = fs::copy(self.folder(id).join(f), self.incoming(&new).join(f));
            if f == "clip.bin" {
                copied?;
            }
        }
        self.adopt(&new, &look)?;
        Ok(new)
    }

    /// Only hides the look: it can come back for 30 days. (Windows also cannot move a folder while a file in it is open.)
    pub fn delete(&self, id: &str) -> io::Result<()> {
        fs::write(self.folder(id).join(DELETED), "")
    }

    pub fn restore(&self, id: &str) -> io::Result<()> {
        fs::remove_file(self.folder(id).join(DELETED))
    }

    pub fn current(&self) -> Current {
        if !self.reel().is_file() {
            return Current::default();
        }
        fs::read(self.root.join("current.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Width, height and whether the window filled the screen.
    pub fn window(&self) -> Option<(f32, f32, bool)> {
        serde_json::from_slice(&fs::read(self.root.join("window.json")).ok()?).ok()
    }
    pub fn set_window(&self, size: (f32, f32, bool)) -> io::Result<()> {
        write(&self.root.join("window.json"), &serde_json::to_vec(&size)?)
    }

    pub fn set_current(&self, c: &Current) -> io::Result<()> {
        write(&self.root.join("current.json"), &serde_json::to_vec(c)?)
    }
}

/// Themes that came with the maker's program, by folder name.
pub fn trcc_themes() -> Vec<(String, PathBuf)> {
    let mut all: Vec<_> = fs::read_dir(r"C:\Program Files (x86)\TRCCCAPEN\Data\USBLCD\Theme240320")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().join("Theme.zt")))
        .filter(|(_, p)| p.is_file())
        .collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> Library {
        let root = std::env::temp_dir().join(format!("trscreen-{name}-{}", Library::new_id()));
        Library::open(root).unwrap()
    }

    fn add(lib: &Library, name: &str) -> String {
        let id = Library::new_id();
        fs::create_dir_all(lib.incoming(&id)).unwrap();
        fs::write(lib.incoming(&id).join("clip.bin"), "x").unwrap();
        lib.adopt(&id, &Look { name: name.into(), ..Look::default() }).unwrap();
        id
    }

    #[test]
    fn round_trip_with_a_broken_folder() {
        let lib = temp("lib");
        let a = add(&lib, "First");
        let b = add(&lib, "Second");
        fs::create_dir_all(lib.folder("broken")).unwrap();
        fs::write(lib.folder("broken").join("look.json"), "{nonsense").unwrap();
        let names = |l: &Library| l.list().into_iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names(&lib), ["Second", "First"]);
        assert!(lib.folder("broken").exists());

        lib.delete(&a).unwrap();
        assert_eq!(names(&lib), ["Second"]);
        lib.restore(&a).unwrap();
        assert_eq!(names(&lib), ["Second", "First"]);

        lib.duplicate(&b).unwrap();
        assert_eq!(names(&lib), ["Second copy", "Second", "First"]);
        fs::remove_dir_all(lib.root).unwrap();
    }

    #[test]
    fn one_window_and_one_sender_at_a_time() {
        let lib = temp("locks");
        let window = lib.claim().unwrap();
        assert!(window.is_some());
        assert!(lib.claim().unwrap().is_none());
        assert_eq!(lib.handed_over(), None);
        lib.hand_over(&["/a/b.gif".into()]).unwrap();
        lib.hand_over(&[]).unwrap();
        assert_eq!(lib.handed_over(), Some(vec!["/a/b.gif".into()]));
        assert_eq!(lib.handed_over(), None);
        drop(window);
        assert!(lib.claim().unwrap().is_some());

        // An unfinished file is cleaned away, but not from under somebody who is writing it.
        let left = lib.root.join("current.reel.1-1.new");
        fs::write(&left, "half").unwrap();
        let sending = lib.sending().unwrap();
        assert!(sending.is_some() && lib.sending().unwrap().is_none());
        Library::open(lib.root.clone()).unwrap();
        assert!(left.exists());
        drop(sending);
        Library::open(lib.root.clone()).unwrap();
        assert!(!left.exists());
        fs::remove_dir_all(lib.root).unwrap();
    }

    #[test]
    fn the_cooler_is_up_to_date_until_something_visible_changes() {
        let mut look = Look { name: "A".into(), ..Look::default() };
        let sent = look_hash(&look);
        look.name = "B".into();
        assert_eq!(look_hash(&look), sent);
        look.picture.zoom = 1.5;
        assert_ne!(look_hash(&look), sent);

        let lib = temp("cur");
        assert_eq!(lib.current(), Current::default());
        let c = Current { look: "7".into(), hash: u64::MAX };
        lib.set_current(&c).unwrap();
        assert_eq!(lib.current(), Current::default(), "nothing was sent");
        fs::write(lib.reel(), "x").unwrap();
        assert_eq!(lib.current(), c);
        fs::remove_dir_all(lib.root).unwrap();
    }
}
