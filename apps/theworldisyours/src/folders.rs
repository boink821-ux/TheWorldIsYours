//! The folders the PC ports keep the saves in, watched for a save just written: names.rs
//! notes which ones were made with the mod. Nothing in them is changed here.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Not known which save.
pub const NO_SLOT: u32 = u32::MAX;

/// `SARC0015` or `SARC0015~f3ad` -> 15.
pub fn slot_of(name: &str) -> u32 {
    let digits: String = name.strip_prefix("SARC").unwrap_or("").chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(NO_SLOT)
}

/// Each save under the folders the PC ports keep them in, and when it was written.
pub fn written(roots: &[PathBuf]) -> Vec<(u32, SystemTime)> {
    fn dirs(p: &Path) -> impl Iterator<Item = PathBuf> + use<> {
        std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path())
    }
    let mut all: Vec<(u32, SystemTime)> = Vec::new();
    for s in roots.iter().flat_map(|r| dirs(&r.join("7952987A").join("saves"))).flat_map(|a| dirs(&a).collect::<Vec<_>>()).flat_map(|b| dirs(&b).collect::<Vec<_>>()) {
        let slot = slot_of(&s.file_name().unwrap_or_default().to_string_lossy());
        if slot == NO_SLOT {
            continue;
        }
        if let Some(t) = dirs(&s).filter_map(|v| std::fs::metadata(v.join("0")).ok()?.modified().ok()).max() {
            match all.iter_mut().find(|a| a.0 == slot) {
                Some(a) => a.1 = a.1.max(t),
                None => all.push((slot, t)),
            }
        }
    }
    all
}

pub fn ms(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn roots(dll: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::env::var_os("LARP_DATA_DIR").map(PathBuf::from).into_iter().collect();
    // `vodka\mods\TheWorldIsYours.dll` has its saves in `vodka\data`.
    all.extend(dll.ancestors().skip(2).take(2).map(|p| p.join("data")));
    if let Some(l) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        all.extend(["vodka", "larp", "victory", "darner"].map(|n| l.join(n).join("data")));
    }
    let mut seen = Vec::new();
    // The same folder by two names is looked through once.
    all.retain(|p| {
        let real = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        !seen.contains(&real) && { seen.push(real); true }
    });
    all
}

/// Watches the save folders on a thread of its own (the game is not held up).
#[cfg(windows)]
pub fn follow(dll: &Path) {
    let roots = roots(dll);
    std::thread::spawn(move || {
        let mut last = written(&roots);
        crate::host::log(&format!("SAVE the folder of the saves is {}", if last.is_empty() { "not found yet" } else { "found" }));
        // Saves just written, and how often to look at each for its name in the menu.
        let mut fresh: Vec<(u32, u32)> = Vec::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            fresh.retain_mut(|f| {
                f.1 -= 1;
                !crate::names::written(&roots, f.0) && f.1 > 0
            });
            let now = written(&roots);
            fresh.extend(now.iter().filter(|n| !last.iter().any(|l| l.0 == n.0 && l.1 >= n.1)).map(|n| (n.0, 6)));
            // A folder that can't be read for a moment is not a new save after it.
            if !now.is_empty() {
                last = now;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_tells_its_slot() {
        assert_eq!((slot_of("SARC0015~f3ad"), slot_of("SARC0000"), slot_of("Player~33")), (15, 0, NO_SLOT));
    }

    #[test]
    fn the_saves_are_found_in_their_folders() {
        let root = std::env::temp_dir().join("c5f-spot-test");
        let v = root.join("7952987A/saves/0009/user/SARC0015~aa/v3");
        std::fs::create_dir_all(&v).unwrap();
        std::fs::write(v.join("0"), "x").unwrap();
        let found = written(&[root.clone()]);
        assert_eq!((found.len(), found[0].0), (1, 15));
        assert!(written(&[root.join("none")]).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
