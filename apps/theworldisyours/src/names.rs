//! What the load menu calls a save made with this mod on: "The World Is Yours" instead
//! of the last mission's name and a percent. Nothing in a save's files is changed. For
//! its list the game reads each save's small second part (296 bytes: its name, the last
//! mission's number, when it was made); that copy in memory is given other words here, as
//! the save that comes with the mod has them. A load reads both parts in another way
//! (saves.rs, read_async) and gets them as they are.
//!
//! Which saves are ours is kept in a list beside the saves. A save is known by the
//! checksum of its content and its time, so a slot written over without the mod, or an
//! older save, keeps its own name.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::rules::TITLE;
use crate::folders::slot_of;

const LIST: &str = "TheWorldIsYours names.txt";
/// The second part's length and the kind it says it is.
pub const PART: usize = 0x128;
const KIND: u32 = 6;
const CONTENT: usize = 8;
const SUM: usize = 0xc;
const MADE: usize = 0x10;
const MISSION: usize = 0x18;
const NAME: std::ops::Range<usize> = 0x24..0x124;
/// The game's word for the autosave's row, "(Autosave) ".
pub const AUTOSAVE: u32 = 0x54f1_8f9a;
const AUTOSAVE_SLOT: u32 = 15;
/// Kept of each slot: older ones are gone, but for a copy the player put back.
const KEEP: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Made {
    slot: u32,
    content: u32,
    when: u32,
}

#[derive(Debug, Default, PartialEq)]
struct Book {
    file: Option<PathBuf>,
    autosave: String,
    made: Vec<Made>,
}

#[cfg(windows)]
use crate::host::log;
#[cfg(not(windows))]
fn log(_: &str) {}

static BOOK: Mutex<Book> = Mutex::new(Book { file: None, autosave: String::new(), made: Vec::new() });
/// Since when the story rests in the save that is played (seconds since 1970), 0: it doesn't.
static SINCE: AtomicU64 = AtomicU64::new(0);
static TOLD: AtomicU32 = AtomicU32::new(0);

fn at(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map_or(0, |v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}

/// The game's checksum (it takes each byte as a signed one).
fn sum(bytes: &[u8], seed: u32) -> u32 {
    let mut h = seed;
    for b in bytes {
        h = h.wrapping_add(*b as i8 as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

fn part_sum(b: &[u8]) -> u32 {
    [0x10..0x18, NAME, 0x18..0x1c, 0x1c..0x20, 0x20..0x24, 0x8..0xc].into_iter().fold(0, |h, r| sum(&b[r], h))
}

/// It is a save's second part, whole, as the game checks it.
fn whole(b: &[u8]) -> bool {
    b.len() == PART && at(b, 0) == KIND && at(b, SUM) == part_sum(b)
}

/// No mission's number: then the menu shows the save's own name, and no percent.
fn rename(b: &mut [u8], name: &str) {
    b[MISSION + 1] = 0;
    b[NAME].fill(0);
    // One is left for the end.
    for (to, c) in b[NAME].chunks_exact_mut(2).take(127).zip(name.encode_utf16()) {
        to.copy_from_slice(&c.to_le_bytes());
    }
    let s = part_sum(b);
    b[SUM..SUM + 4].copy_from_slice(&s.to_le_bytes());
}

fn read(text: &str) -> (String, Vec<Made>) {
    let mut autosave = String::new();
    let mut made = Vec::new();
    for l in text.lines() {
        if let Some(w) = l.strip_prefix("autosave ") {
            autosave = w.trim().to_owned();
        } else if let [slot, content, when] = l.split_whitespace().collect::<Vec<_>>()[..]
            && let (Ok(slot), Ok(content), Ok(when)) = (slot.parse(), u32::from_str_radix(content, 16), when.parse())
        {
            made.push(Made { slot, content, when });
        }
    }
    (autosave, made)
}

impl Book {
    fn write(&self) -> bool {
        let Some(f) = &self.file else { return false };
        let mut t = String::new();
        if !self.autosave.is_empty() {
            t = format!("autosave {}\n", self.autosave);
        }
        self.made.iter().for_each(|m| t += &format!("{} {:08x} {}\n", m.slot, m.content, m.when));
        // Whole or not at all: the PC may stop in the middle.
        let new = f.with_extension("new");
        std::fs::write(&new, t).is_ok() && std::fs::rename(&new, f).is_ok()
    }

    /// One of ours: known, or made while the story rested. `since` 0: it doesn't.
    fn ours(&mut self, slot: u32, b: &[u8], since: u64) -> (bool, bool) {
        let m = Made { slot, content: at(b, CONTENT), when: at(b, MADE) };
        if self.made.iter().any(|o| (o.content, o.when) == (m.content, m.when)) {
            return (true, false);
        }
        if since == 0 || u64::from(m.when) < since {
            return (false, false);
        }
        self.made.push(m);
        if self.made.iter().filter(|o| o.slot == slot).count() > KEEP
            && let Some(i) = self.made.iter().position(|o| o.slot == slot)
        {
            self.made.remove(i);
        }
        (true, true)
    }

    fn name(&self, slot: u32) -> String {
        if slot == AUTOSAVE_SLOT && !self.autosave.is_empty() { format!("({}) {TITLE}", self.autosave) } else { TITLE.to_owned() }
    }
}

/// The list is read, before the game first asks for its saves. `data`: the port's folder.
pub fn open(data: &Path) {
    let file = data.join("7952987A").join(LIST);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    if let Ok(mut b) = BOOK.lock() {
        (b.autosave, b.made) = read(&text);
        b.file = Some(file);
    }
}

/// The story rests in the save that is played, or no longer.
pub fn rests(now: bool) {
    if now != (SINCE.load(Ordering::Acquire) != 0) {
        SINCE.store(if now { crate::folders::ms(std::time::SystemTime::now()) / 1000 } else { 0 }, Ordering::Release);
    }
}

/// The game's own word for an autosave, in the player's language.
pub fn autosave(word: &str) {
    if let Ok(mut b) = BOOK.lock()
        && b.file.is_some()
        && !word.is_empty()
        && b.autosave != word
    {
        word.clone_into(&mut b.autosave);
        b.write();
    }
}

/// A save's second part as the game is about to read it for its list. Left as it is
/// unless it is whole and one of ours.
pub fn shown(slot: u32, part: &mut [u8]) {
    if slot > AUTOSAVE_SLOT || !whole(part) {
        return;
    }
    let Ok(mut b) = BOOK.lock() else { return };
    let (ours, new) = b.ours(slot, part, SINCE.load(Ordering::Acquire));
    if !ours {
        return;
    }
    if new {
        b.write();
    }
    let name = b.name(slot);
    drop(b);
    rename(part, &name);
    if TOLD.fetch_add(1, Ordering::Relaxed) < 4 {
        log(&format!("NAMES save {slot} is shown as {name:?}"));
    }
}

/// The files of slot `slot` changed: noted if it was made with the story at rest.
/// False: no whole second part is there yet, look again.
pub fn written(roots: &[PathBuf], slot: u32) -> bool {
    let since = SINCE.load(Ordering::Acquire);
    if since == 0 {
        return true;
    }
    fn dirs(p: &Path) -> impl Iterator<Item = PathBuf> + use<> {
        std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path())
    }
    let mut found = false;
    let saves = roots.iter().flat_map(|r| dirs(&r.join("7952987A").join("saves"))).flat_map(|a| dirs(&a).collect::<Vec<_>>()).flat_map(|b| dirs(&b).collect::<Vec<_>>());
    for s in saves.filter(|s| slot_of(&s.file_name().unwrap_or_default().to_string_lossy()) == slot) {
        for part in dirs(&s).filter_map(|v| std::fs::read(v.join("1")).ok()).filter(|p| whole(p)) {
            if u64::from(at(&part, MADE)) < since {
                continue;
            }
            found = true;
            let Ok(mut b) = BOOK.lock() else { continue };
            if b.ours(slot, &part, since).1 {
                let done = b.write();
                drop(b);
                static SAID: AtomicU32 = AtomicU32::new(0);
                if !done || SAID.fetch_add(1, Ordering::Relaxed) < 3 {
                    log(&format!("NAMES save {slot} was made with the mod: noted {done}"));
                }
            }
        }
    }
    found
}

/// A save's second part, whole, for the tests.
#[cfg(test)]
pub fn made_like(name: &str, word: u32, content: u32, when: u32) -> Vec<u8> {
    let mut b = vec![0u8; PART];
    for (i, v) in [(0, KIND), (4, 459_936), (CONTENT, content), (MADE, when), (MISSION, word), (0x1c, 7), (0x20, 9)] {
        b[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }
    rename(&mut b, name);
    b[MISSION..MISSION + 4].copy_from_slice(&word.to_le_bytes());
    let s = part_sum(&b);
    b[SUM..SUM + 4].copy_from_slice(&s.to_le_bytes());
    b
}

#[cfg(test)]
mod tests {
    use super::{made_like as part, *};

    fn name(b: &[u8]) -> String {
        let u: Vec<u16> = b[NAME].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        String::from_utf16(&u).unwrap()
    }

    #[test]
    fn only_the_menus_words_change() {
        let old = part("Honest Abe", 0x85ec_6400, 0x8d81_fa58, 1000);
        let mut b = old.clone();
        rename(&mut b, "The World Is Yours");
        assert!(whole(&b));
        assert_eq!((name(&b).as_str(), at(&b, MISSION)), ("The World Is Yours", 0x85ec_0000));
        for r in [0..SUM, MADE..MISSION, 0x1c..0x24, 0x124..PART] {
            assert_eq!(old[r.clone()], b[r]);
        }
        rename(&mut b, &"é".repeat(400));
        assert!(whole(&b) && name(&b).chars().count() == 127);
    }

    #[test]
    fn a_broken_one_is_left_alone() {
        let mut b = part("Honest Abe", 0x85ec_6400, 1, u32::MAX);
        b[0x30] ^= 1;
        let old = b.clone();
        shown(3, &mut b);
        assert_eq!(old, b);
        shown(3, &mut b[..20]);
        assert!(!whole(&[]));
    }

    #[test]
    fn whose_a_save_is() {
        let mut b = Book::default();
        let before = part("Honest Abe", 1, 10, 999);
        let made = part("Honest Abe", 1, 11, 1000);
        // Before the mod, made with it, and the same slot written over without it.
        assert_eq!(b.ours(2, &before, 1000), (false, false));
        assert_eq!(b.ours(2, &made, 0), (false, false));
        assert_eq!(b.ours(2, &made, 1000), (true, true));
        assert_eq!(b.ours(2, &made, 0), (true, false));
        assert_eq!(b.ours(2, &part("Sunset", 1, 12, 2000), 0), (false, false));
        assert_eq!(b.ours(2, &before, 0), (false, false));
        // Many autosaves don't push a save of another slot out.
        for i in 0..100 {
            assert!(b.ours(15, &part("Honest Abe", 1, 100 + i, 3000 + i), 1000).1);
        }
        assert_eq!(b.ours(2, &made, 0), (true, false));
        assert_eq!(b.made.len(), 1 + KEEP);
        assert_eq!(b.made.last().unwrap().content, 199);
    }

    #[test]
    fn the_list_comes_back() {
        let d = std::env::temp_dir().join(format!("twiy-names-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut b = Book { file: Some(d.join(LIST)), autosave: "Guardado automático".into(), made: Vec::new() };
        b.ours(4, &part("x", 1, 0xfedc_ba98, 5), 1);
        assert!(b.write() && b.write());
        let t = std::fs::read_to_string(d.join(LIST)).unwrap();
        assert_eq!(read(&t), (b.autosave.clone(), b.made.clone()));
        assert_eq!((b.name(15).as_str(), b.name(4).as_str()), ("(Guardado automático) The World Is Yours", "The World Is Yours"));
        assert_eq!(read("junk\n1 zz 3\nautosave \n\n").1, vec![]);
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Real saves, when a folder of them is given.
    #[test]
    fn real_ones_check_out() {
        let Some(d) = std::env::var_os("TWIY_SLOTS") else { return };
        let mut n = 0;
        for s in std::fs::read_dir(d).unwrap().flatten() {
            for v in std::fs::read_dir(s.path()).unwrap().flatten() {
                let mut p = std::fs::read(v.path().join("1")).unwrap();
                assert!(whole(&p), "{:?}", v.path());
                let old = p.clone();
                rename(&mut p, "The World Is Yours");
                // The save that comes with the mod was made by another tool: the same bytes.
                if name(&old) == "The World Is Yours" {
                    assert_eq!(old, p);
                }
                n += 1;
            }
        }
        assert!(n > 0);
    }
}
