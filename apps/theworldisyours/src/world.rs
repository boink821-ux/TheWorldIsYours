//! "The World Is Yours" on the Story page of the Index. It is the
//! task of the story's very end, with no script and no marker, opened by the mod (host.rs). It is given other words through
//! ViceHook's labels; nothing of it is saved.

use crate::host::{Text, log};
use crate::rules::{ABOUT, TITLE, WORLD_TASK, longer};

#[derive(Default)]
pub struct World {
    on: bool,
    tries: u32,
}

impl World {
    pub fn words(&mut self, t: &Text, on: bool) {
        if on == self.on || on && self.tries >= 20 {
            return;
        }
        let words = [(WORLD_TASK, TITLE), (longer(WORLD_TASK, "_desc"), ABOUT)];
        if !on {
            (self.on, self.tries) = (false, 0);
            words.iter().for_each(|w| t.clear(w.0));
            log("WORLD the game's own words again");
            return;
        }
        // The game's words may come a moment after the save.
        self.tries += 1;
        if self.tries < 20 && t.get(WORLD_TASK).is_none_or(|w| w.is_empty()) {
            return;
        }
        for (label, new) in words {
            let old = t.get(label).unwrap_or_default();
            log(&format!("WORLD {label:08x} {old:?}: now {new:?}, {}", t.set(label, new)));
        }
        (self.on, self.tries) = (true, 0);
    }
}

/// The names on the pause menu's first page, with Mandy there.
#[derive(Default)]
pub struct Names {
    on: bool,
    tries: u32,
}

/// The page's own three texts and no others: its title, the big name, and the full name on
/// Lucia's own part of it. (Their names in the game: PLYRM_TAB_CHAR, _L, _LC.)
const NAMES: [(u32, &str, &str); 3] =
    [(0x38b2_332c, "jason & lucia", "Jason & Mandy"), (0x1aa2_d84d, "lucia", "Mandy"), (0x2562_d88f, "lucia caminos", "Mandy")];

#[cfg(test)]
mod tests {
    use crate::rules::hash;

    #[test]
    fn the_names_are_the_pages() {
        assert_eq!(super::NAMES.map(|n| n.0), [hash("PLYRM_TAB_CHAR"), hash("PLYRM_TAB_CHAR_L"), hash("PLYRM_TAB_CHAR_LC")]);
    }
}

impl Names {
    pub fn words(&mut self, t: &Text, on: bool) {
        if on == self.on || on && self.tries >= 20 {
            return;
        }
        if !on {
            (self.on, self.tries) = (false, 0);
            NAMES.iter().for_each(|n| t.clear(n.0));
            log("MANDY Lucia's name again");
            return;
        }
        self.tries += 1;
        let old = NAMES.map(|n| t.get(n.0).unwrap_or_default());
        if self.tries < 20 && old.iter().any(String::is_empty) {
            return;
        }
        for (n, old) in NAMES.iter().zip(&old) {
            // Another language, or another text there: left alone.
            let done = old.to_lowercase() == n.1 && t.set(n.0, n.2);
            log(&format!("MANDY {:08x} {old:?}: now {:?}, {done}", n.0, n.2));
        }
        (self.on, self.tries) = (true, 0);
    }
}

/// Jason's house on the game's own map page by its name in VC Network, "Keys Beach
/// House" (the owner, 2026-12-31). Which label the page takes isn't known: those that can
/// be it are looked at, and only the one that has the words is given others.
#[derive(Default)]
pub struct HouseName {
    looks: u32,
    done: [bool; 2],
}

const HOUSE: [(&str, &str); 2] = [
    ("jason's house", "Keys Beach House"),
    ("small house on loan from brian in return for helping with his business.", "Small house on the water in Key Lento, with a dock out back."),
];

fn house_labels() -> Vec<u32> {
    let names = ["property_jason_safehouse", "jason_safehouse", "jasonsafehouse", "jasons_safehouse", "keys_safehouse", "keys_safehouse_new", "safehouse_keys", "jasons_house", "jason_house", "blip_safehouse_jason", "blip_jason_safehouse", "blip_safehouse_keys", "blip_keys_safehouse", "blip_jasons_house", "safehouse_jason", "estate_jason_safehouse", "world_blip_jason_safehouse"];
    let ends = ["", "_desc", "_description", "_name", "_label", "_title", "_body", "_subtitle"];
    let bases = names.iter().map(|n| crate::rules::hash(n)).chain([crate::house::ESTATE, 0x504d_4811]);
    bases.flat_map(|b| ends.map(|e| if e.is_empty() { b } else { longer(b, e) })).collect()
}

impl HouseName {
    /// Twice a second; looks every ten seconds until both are found, for ten minutes of
    /// play at most.
    pub fn words(&mut self, t: &Text) {
        self.looks += 1;
        if self.done == [true; 2] || self.looks % 20 != 1 || self.looks > 1200 {
            return;
        }
        for label in house_labels() {
            let Some(old) = t.get(label) else { continue };
            let plain = old.replace('\u{2019}', "'").to_lowercase();
            if let Some(i) = HOUSE.iter().position(|w| w.0 == plain.trim()) {
                self.done[i] = true;
                log(&format!("HOUSE {label:08x} {old:?}: now {:?}, {}", HOUSE[i].1, t.set(label, HOUSE[i].1)));
            } else if self.looks == 1 && !old.is_empty() {
                log(&format!("HOUSE {label:08x} is {old:?}, left alone"));
            }
        }
    }
}
