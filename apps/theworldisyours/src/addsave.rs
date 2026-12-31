//! The ready save that comes with the mod, put among the player's saves on the first start,
//! so that nobody has to look for folders or run an installer. Once only:
//! deleted by the player, it stays away. Only in a slot with nothing in it, and nothing of
//! the player's is opened, changed or moved.
//!
//! The port looks in the folder anew each time the game asks for its saves (`report` and
//! `summaries` in larp's xgamesave.rs), and mods are loaded before the game is.
//! A slot's number is in what is signed, so the file has the save once and, for each slot,
//! the few bytes that are its own (made by tools/make-save-file.py).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MAGIC: &[u8; 8] = b"TWIYSAV1";
const TITLE: &str = "7952987A";
/// Beside the folder of the saves, never in it: a folder in there is taken for a save.
const NOTE: &str = "TheWorldIsYours save.txt";
const STAGE: &str = "TheWorldIsYours new save";
/// The time in the save's header, 2026-12-01: the player's own newest save stays the newest.
const WHEN: u64 = 1_796_083_200;

pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

/// The save for one slot: its files as the port keeps them.
#[derive(Debug, PartialEq)]
pub struct Ready {
    pub slot: u32,
    pub files: [(&'static str, Vec<u8>); 4],
}

/// The file beside the mod: the save's two parts, and what differs in each slot.
pub struct Pack {
    parts: [Vec<u8>; 2],
    slots: Vec<(u32, [Vec<(u32, u8)>; 2], [u64; 2])>,
}

struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn long(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }
}

impl Pack {
    /// None for a file that isn't whole.
    pub fn read(file: &[u8]) -> Option<Pack> {
        let (body, sum) = file.split_at_checked(file.len().checked_sub(8)?)?;
        if fnv(body) != u64::from_le_bytes(sum.try_into().ok()?) {
            return None;
        }
        let mut b = Bytes(body);
        if b.take(8)? != MAGIC {
            return None;
        }
        // Where he stands in it: not used any more.
        b.long()?;
        let parts = [b.long()?.to_vec(), b.long()?.to_vec()];
        let mut slots = Vec::new();
        for _ in 0..b.u32()? {
            let slot = b.u32()?;
            let mut own = [Vec::new(), Vec::new()];
            for (o, part) in own.iter_mut().zip(&parts) {
                for _ in 0..b.u32()? {
                    let (at, byte) = (b.u32()?, b.take(1)?[0]);
                    if at as usize >= part.len() {
                        return None;
                    }
                    o.push((at, byte));
                }
            }
            slots.push((slot, own, [b.u64()?, b.u64()?]));
        }
        b.0.is_empty().then_some(Pack { parts, slots })
    }

    pub fn slots(&self) -> Vec<u32> {
        self.slots.iter().map(|s| s.0).collect()
    }

    /// Whether this slot holds the save as it was made, not played over.
    fn is_in(&self, root: &Path, slot: u32) -> bool {
        let Some(sum) = self.slots.iter().find(|s| s.0 == slot).map(|s| s.2[0]) else { return false };
        let versions = std::fs::read_dir(root.join(folder(slot))).into_iter().flatten().flatten();
        versions.map(|v| v.path().join("0")).any(|p| {
            std::fs::metadata(&p).is_ok_and(|m| m.len() == self.parts[0].len() as u64) && std::fs::read(&p).is_ok_and(|b| fnv(&b) == sum)
        })
    }

    /// The save as it is in this slot; none if a byte of it isn't as it was made.
    pub fn ready(&self, slot: u32) -> Option<Ready> {
        let (_, own, sums) = self.slots.iter().find(|s| s.0 == slot)?;
        let mut parts = self.parts.clone();
        for ((part, own), sum) in parts.iter_mut().zip(own).zip(sums) {
            own.iter().for_each(|(at, b)| part[*at as usize] = *b);
            if fnv(part) != *sum {
                return None;
            }
        }
        let [a, b] = parts;
        let name = name(slot);
        let manifest = [&name, &name, "Save Game Data", "Save Game Header"].iter().flat_map(|t| [&(t.len() as u32).to_le_bytes()[..], t.as_bytes()].concat()).collect();
        Some(Ready { slot, files: [("0", a), ("1", b), ("blobs", vec![2, 0, 0, 0]), ("manifest", manifest)] })
    }
}

fn name(slot: u32) -> String {
    format!("SARC{slot:04}")
}

fn folder(slot: u32) -> String {
    let n = name(slot);
    format!("{n}~{:016x}", fnv(n.as_bytes()))
}

#[derive(Debug, PartialEq)]
pub enum Done {
    /// It was put in this slot now; the words for where he stands in it.
    Added(u32),
    /// It was put there on an earlier start.
    Before,
    /// Every slot has something in it.
    Full,
    /// No folder of saves yet: a player who never started the game.
    NoFolder,
    /// Not sure where, or it couldn't be written. Nothing was changed.
    Not(String),
}

fn names(dir: &Path) -> std::io::Result<Vec<String>> {
    std::fs::read_dir(dir)?.map(|e| Ok(e?.file_name().to_string_lossy().to_ascii_uppercase())).collect()
}

/// The one folder that holds the player's saves: `saves\<player>\<game>`.
fn place(data: &Path) -> Result<Option<PathBuf>, String> {
    let dirs = |p: &Path| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
        v.sort();
        v
    };
    let mut all: Vec<PathBuf> = dirs(&data.join(TITLE).join("saves")).iter().flat_map(|p| dirs(p)).collect();
    if all.len() > 1 {
        all.retain(|p| names(p).is_ok_and(|n| n.iter().any(|n| n.starts_with("SARC"))));
        if all.len() != 1 {
            return Err("there are saves of more than one player, so it isn't sure where it belongs".into());
        }
    }
    Ok(all.pop())
}

/// Puts the save among the player's, once. `progress`: the folders where VC Network keeps
/// its own for each save; a slot that still has some would start with somebody's money.
pub fn add(data: &Path, progress: &[PathBuf], pack: &Pack) -> Done {
    match try_add(data, progress, pack) {
        Ok(d) => d,
        Err(e) => Done::Not(e),
    }
}

fn try_add(data: &Path, progress: &[PathBuf], pack: &Pack) -> Result<Done, String> {
    let home = data.join(TITLE);
    let note = home.join(NOTE);
    let noted = match std::fs::read_to_string(&note) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("its note can't be read: {e}")),
    };
    // "adding NN": the game or the PC stopped in the middle. The save is there whole, or not.
    let half = noted.as_deref().and_then(|t| t.strip_prefix("adding ")).and_then(|t| t.split_whitespace().next()?.parse::<u32>().ok());
    if noted.is_some() && half.is_none() {
        return Ok(Done::Before);
    }
    let Some(root) = place(data)? else { return Ok(Done::NoFolder) };
    let done = |slot: u32| std::fs::write(&note, format!("The World Is Yours put its save in slot {slot}. Without this file it does so again.\r\n"));
    if let Some(slot) = half
        && root.join(folder(slot)).is_dir()
    {
        done(slot).map_err(|e| format!("its note can't be written: {e}"))?;
        return Ok(Done::Before);
    }
    // A folder that can't be read is not an empty one.
    let mut taken = names(&root).map_err(|e| format!("the saves can't be looked at: {e}"))?;
    for p in progress {
        match names(p) {
            Ok(n) => taken.extend(n.into_iter().filter(|n| !n.starts_with("OLD-"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{} can't be looked at: {e}", p.display())),
        }
    }
    // The note went, or the saves were copied to another folder without it: still only once.
    if let Some(slot) = pack.slots().into_iter().find(|s| pack.is_in(&root, *s)) {
        done(slot).map_err(|e| format!("its note can't be written: {e}"))?;
        return Ok(Done::Before);
    }
    let mut slots = pack.slots();
    slots.sort_unstable_by(|a, b| b.cmp(a));
    let Some(slot) = slots.into_iter().find(|s| !taken.iter().any(|t| t.contains(&name(*s)))) else { return Ok(Done::Full) };
    let ready = pack.ready(slot).ok_or("the save that came with the mod isn't whole")?;

    // Written whole beside the saves, read again, and only then moved in, in one step.
    let stage = home.join(STAGE);
    let failed = |e: std::io::Error| {
        let _ = std::fs::remove_dir_all(&stage);
        format!("it couldn't be written: {e}")
    };
    if stage.exists() {
        std::fs::remove_dir_all(&stage).map_err(failed)?;
    }
    write(&stage.join("v1"), &ready).map_err(failed)?;
    std::fs::write(&note, format!("adding {slot}\r\n")).map_err(failed)?;
    let moved = move_new(&stage, &root.join(folder(slot)));
    if let Err(e) = moved {
        let _ = std::fs::remove_file(&note);
        return Err(failed(e));
    }
    // If only this fails the next start sees the save there, and writes it then.
    let _ = done(slot);
    // How he starts, for VC Network. Without it he starts as before 1.0.7: in front of
    // Jason's house, which is his. The slot has nothing of its yet (`taken`).
    if let Some(dir) = progress.iter().find(|p| p.is_dir()).or(progress.first()) {
        let _ = state(dir, slot);
    }
    Ok(Done::Added(slot))
}

fn state(dir: &Path, slot: u32) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let name = name(slot);
    std::fs::File::create_new(dir.join(format!("state-{name}.txt")))?.write_all(crate::rules::start_state(&name).as_bytes())
}

fn write(dir: &Path, ready: &Ready) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    for (n, data) in &ready.files {
        let path = dir.join(n);
        let mut f = std::fs::File::create_new(&path)?;
        f.write_all(data)?;
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(WHEN))?;
        f.sync_all()?;
        drop(f);
        if std::fs::read(&path)? != *data {
            return Err(std::io::Error::other("what was written reads back differently"));
        }
    }
    Ok(())
}

/// Moves a folder to a name that nothing has; fails if something does.
#[cfg(windows)]
fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let (from, to) = (wide(from), wide(to));
    // SAFETY: two names that end in 0. Without a flag it never replaces anything.
    if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(not(windows))]
fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(from, to)
}

/// Where the port keeps what it writes, as it finds it itself (larp's config.rs): the
/// launcher's word for it, else `data` beside the program, else the user's own folder.
pub fn data(told: Option<PathBuf>, program: Option<&Path>, local: Option<PathBuf>) -> Option<PathBuf> {
    told.filter(|p| !p.as_os_str().is_empty())
        .or_else(|| program.map(|p| p.join("data")).filter(|p| p.is_dir()))
        .or_else(|| local.filter(|p| !p.as_os_str().is_empty()).map(|p| p.join("larp").join("data")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> Pack {
        // Two parts, three slots, each with a byte of its own in both.
        let parts = [vec![1u8; 40], vec![2u8; 9]];
        let mut f = MAGIC.to_vec();
        let long = |f: &mut Vec<u8>, b: &[u8]| {
            f.extend((b.len() as u32).to_le_bytes());
            f.extend(b);
        };
        long(&mut f, b"6882874 1 -2340.679 -5530.033 2.975 4.1371");
        parts.iter().for_each(|p| long(&mut f, p));
        f.extend(3u32.to_le_bytes());
        for slot in 0..3u32 {
            f.extend(slot.to_le_bytes());
            let mut own = parts.clone();
            for (p, at) in own.iter_mut().zip([7u32, 8]) {
                p[at as usize] = 100 + slot as u8;
                f.extend(1u32.to_le_bytes());
                f.extend(at.to_le_bytes());
                f.push(100 + slot as u8);
            }
            own.iter().for_each(|p| f.extend(fnv(p).to_le_bytes()));
        }
        let sum = fnv(&f);
        f.extend(sum.to_le_bytes());
        for cut in [0, 5, 60, f.len() - 1] {
            assert!(Pack::read(&f[..cut]).is_none());
        }
        let mut bad = f.clone();
        bad[30] ^= 1;
        assert!(Pack::read(&bad).is_none());
        Pack::read(&f).unwrap()
    }

    struct Home(PathBuf);
    impl Home {
        fn new(name: &str) -> Home {
            let p = std::env::temp_dir().join(format!("twiy-save-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Home(p)
        }
        fn root(&self) -> PathBuf {
            let r = self.0.join("7952987A/saves/0009/user");
            std::fs::create_dir_all(&r).unwrap();
            r
        }
        /// Every file under it with what is in it.
        fn all(&self) -> Vec<(PathBuf, Vec<u8>)> {
            fn go(p: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
                for e in std::fs::read_dir(p).unwrap().flatten() {
                    if e.path().is_dir() { go(&e.path(), out) } else { out.push((e.path(), std::fs::read(e.path()).unwrap())) }
                }
            }
            let mut v = Vec::new();
            go(&self.0, &mut v);
            v.sort();
            v
        }
        fn add(&self) -> Done {
            add(&self.0, &[self.0.join("phonemod-saves")], &pack())
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn put(p: PathBuf) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "his").unwrap();
    }

    #[test]
    fn once_and_only_in_an_empty_slot() {
        let h = Home::new("once");
        let r = h.root();
        put(r.join("SARC0002~aa/v7/0"));
        put(r.join("SARC0015~aa/v7/0"));
        let before = h.all();
        assert_eq!(h.add(), Done::Added(1));
        let state = std::fs::read_to_string(h.0.join("phonemod-saves/state-SARC0001.txt")).unwrap();
        assert!(state.starts_with("larp-mod-state 3\ncontainer SARC0001 version 1\n") && state.contains("\ntwiy start\n"));
        assert!(before.iter().all(|f| h.all().contains(f)));
        let v1 = r.join(folder(1)).join("v1");
        assert_eq!(std::fs::read(v1.join("0")).unwrap()[7], 101);
        assert_eq!(std::fs::metadata(v1.join("0")).unwrap().modified().unwrap(), SystemTime::UNIX_EPOCH + Duration::from_secs(WHEN));
        assert_eq!(h.add(), Done::Before);
        // The player deletes it: it stays away.
        std::fs::remove_dir_all(r.join(folder(1))).unwrap();
        let now = h.all();
        assert_eq!(h.add(), Done::Before);
        assert_eq!(h.all(), now);
        assert!(!h.0.join("7952987A").join(STAGE).exists());
    }

    #[test]
    fn never_a_second_one() {
        let h = Home::new("second");
        let r = h.root();
        assert!(matches!(h.add(), Done::Added(2)));
        // Many starts, and saves of the player's own over it.
        put(r.join(folder(2)).join("v2/0"));
        for _ in 0..20 {
            assert_eq!(h.add(), Done::Before);
        }
        // The note goes, or the saves came here without it: the save is known by itself.
        std::fs::remove_file(h.0.join("7952987A").join(NOTE)).unwrap();
        assert_eq!(h.add(), Done::Before);
        assert!(h.0.join("7952987A").join(NOTE).exists());
        assert_eq!(names(&r).unwrap().len(), 1);
    }

    #[test]
    fn full_none_and_unsure_change_nothing() {
        let h = Home::new("full");
        assert_eq!(h.add(), Done::NoFolder);
        let r = h.root();
        put(r.join("SARC0000~aa/v1/0"));
        put(r.join("SARC0001/old"));
        put(h.0.join("phonemod-saves/state-SARC0002.txt"));
        let before = h.all();
        assert_eq!(h.add(), Done::Full);
        assert_eq!(h.all(), before);
        // A slot of his gets free: then it goes in.
        std::fs::remove_dir_all(r.join("SARC0001")).unwrap();
        put(h.0.join("7952987A/saves/0010/user/SARC0003~aa/v1/0"));
        assert!(matches!(h.add(), Done::Not(_)));
        std::fs::remove_dir_all(h.0.join("7952987A/saves/0010")).unwrap();
        assert!(matches!(h.add(), Done::Added(1)));
    }

    #[test]
    fn stopped_in_the_middle() {
        let h = Home::new("half");
        let r = h.root();
        let note = h.0.join("7952987A").join(NOTE);
        // Before the move: a stage that isn't whole, and the note.
        put(h.0.join("7952987A").join(STAGE).join("v1/0"));
        std::fs::write(&note, "adding 2\r\n").unwrap();
        assert!(matches!(h.add(), Done::Added(2)));
        // After it: the save is there, the note isn't done.
        std::fs::write(&note, "adding 2\r\n").unwrap();
        let v1 = r.join(folder(2)).join("v1/0");
        std::fs::write(&v1, "played on").unwrap();
        assert_eq!(h.add(), Done::Before);
        assert_eq!(std::fs::read(&v1).unwrap(), b"played on");
        assert_eq!(h.add(), Done::Before);
    }

    #[test]
    fn the_real_file_is_the_real_save() {
        // Made by tools/make-save-file.py: TWIY_SAVE is the file, TWIY_SLOTS what it is from.
        let (Some(f), Some(s)) = (std::env::var_os("TWIY_SAVE"), std::env::var_os("TWIY_SLOTS")) else { return };
        let p = Pack::read(&std::fs::read(f).unwrap()).unwrap();
        assert_eq!(p.slots(), (0..11).collect::<Vec<_>>());
        for slot in p.slots() {
            for (n, data) in p.ready(slot).unwrap().files {
                assert!(std::fs::read(Path::new(&s).join(folder(slot)).join("v1").join(n)).unwrap() == data, "{slot} {n}");
            }
        }
    }

    #[test]
    fn where_the_port_writes() {
        let h = Home::new("where");
        let local = Some(PathBuf::from("/l"));
        assert_eq!(data(Some("/a".into()), Some(&h.0), local.clone()), Some("/a".into()));
        assert_eq!(data(Some("".into()), Some(&h.0), local.clone()), Some("/l/larp/data".into()));
        std::fs::create_dir(h.0.join("data")).unwrap();
        assert_eq!(data(None, Some(&h.0), local), Some(h.0.join("data")));
        assert_eq!(data(None, None, None), None);
    }
}
