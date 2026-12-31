//! The home in the Pegassi tower. The story gives it: the game's own list of homes has
//! its entry switched on, its deed lies among the player's things, and the award with
//! the deed opens its unlock. The mod takes that away once a save, which is what VC
//! Network finds in a save that never had it: it sells the tower. For a bought one the
//! same comes back (rules.rs `tower` says when).
//!
//! What the saves show (decoded 2026-12-28): with the story's deed gone the unlock and
//! the mark FlowSafehousePenthouse are gone too (0.2.0's autosave). An award had before
//! can be asked for again and brings the unlock back (Jason's house in Chapter 4
//! Forever 0.6.2: entry 940e954d has it in the saves after it, not in those before).
//! (The calls and the shapes of their arguments are VC Network's: shop.rs,
//! shopmoney.rs, shopentry.rs, shopestate.rs.)

use crate::host::{answers, has};
use crate::rules::{Tower, hash};

/// The deed, and the game's entry "home Pegassi".
pub const DEED: u32 = 0x01c6_75fb;
const HOME: u32 = 0xe8e1_9f36;
/// Between the street door and the lift; nearer than this he is in or at it.
const PLACE: [f32; 2] = [-8.0, -950.0];
const NEAR: f32 = 90.0;

const INVENTORY_OF: usize = 0x3e8_a2d0;
const COUNT: usize = 0x3e8_a820;
const GUID_OF: usize = 0x3e8_a200;
const CHILD: usize = 0x3e8_a3f0;
const REMOVE: usize = 0x3e8_b8b0;
const IS_ON: usize = 0x4c1_3ac0;
const SWITCH_OFF: usize = 0x4c1_77b0;
const SWITCH_ON: usize = 0x4c1_7750;
const UNLOCKED: usize = 0x44c_b870;
/// The story's award for it, and the call that gives one.
const AWARD: u32 = 0xb6ab_90d7;
const GRANT: usize = 0x3e8_9b20;
const COORDS: usize = 0x3c0_9d00;
/// Which of the two is played.
const WHO: usize = 0x450_0a90;
const JASON: u32 = 0x072b_3ff4;
const TOP: (u32, u32) = (0x48c5_8e62, 0xa121_2100);
const GARAGES: [u32; 3] = [0xb614_395b, 0x87d5_5cde, 0xfb90_4456];
/// "Removed", as against sold.
const REMOVED: u32 = 0x2580_f5bb;

#[derive(Clone, Copy)]
struct Item {
    guid: [u32; 4],
    id: u32,
    slot: u32,
    count: i64,
}

/// On ViceHook's script fiber, on the one build whose handlers these are.
pub struct Look {
    image: usize,
    inventory: u32,
    deeds: Vec<Item>,
    pub seen: Tower,
}

fn call(image: usize, at: usize, args: &[u64]) -> [u64; 4] {
    // SAFETY: by the contract of `look`; each call gets its own arguments.
    unsafe { answers(image + at, args) }
}

fn children(image: usize, inventory: u32, guid: [u32; 4]) -> Vec<Item> {
    let mut all = Vec::new();
    for index in 0..1024u64 {
        let mut key = [0u32; 16];
        key[..4].copy_from_slice(&guid);
        let mut o = [0u32; 64];
        let ok = call(image, CHILD, &[u64::from(inventory), key.as_mut_ptr() as u64, index, o.as_mut_ptr() as u64]);
        if ok[0] & 0xff == 0 || o[0] != 0x8000_0000 {
            break;
        }
        all.push(Item { guid: [o[0], o[1], o[2], o[3]], id: o[4], slot: o[9], count: i64::from(o[12]) | i64::from(o[13]) << 32 });
    }
    all
}

fn find(image: usize, inventory: u32, guid: [u32; 4], depth: usize, found: &mut Vec<Item>) {
    for c in children(image, inventory, guid) {
        if c.id == DEED {
            found.push(c);
        } else if depth > 0 && !GARAGES.contains(&c.id) {
            find(image, inventory, c.guid, depth - 1, found);
        }
    }
}

/// What there is of the tower now. None: the player's things are not loaded, or it is
/// Lucia who is played: the deed is among Jason's things.
///
/// `find_all`: the deeds are looked up whatever is to be done.
///
/// # Safety
/// On ViceHook's script fiber; `image` is the build of `host::BUILD`.
pub unsafe fn look(image: usize, ped: [u64; 2], find_all: bool, rented: Option<bool>) -> Option<Look> {
    if call(image, WHO, &[0])[0] as u32 != JASON {
        return None;
    }
    let inventory = call(image, INVENTORY_OF, &ped)[0] as u32;
    if inventory & 0xffff_fff0 != 0xc000_0000 || inventory < 0xc000_0002 {
        return None;
    }
    let (mut none, mut o) = ([0u32; 16], [0u32; 64]);
    let ok = call(image, GUID_OF, &[u64::from(inventory), none.as_mut_ptr() as u64, u64::from(TOP.0), u64::from(TOP.1), o.as_mut_ptr() as u64]);
    if ok[0] & 0xff == 0 || o[0] != 0x8000_0000 {
        return None;
    }
    let mark = |m: &str| has(crate::rules::hash(m));
    let mut seen = Tower {
        taken: mark(crate::rules::TAKEN),
        awarded: mark(crate::rules::AWARDED),
        two: mark(crate::rules::TWO_DEEDS),
        home: is_home(image),
        unlocked: call(image, UNLOCKED, &[u64::from(HOME), 0])[0] & 0xff != 0,
        mark: mark(crate::rules::LIVES_THERE),
        deeds: (call(image, COUNT, &[u64::from(inventory), u64::from(DEED), 0])[0] as i64).clamp(0, 9) as usize,
        cars: 0,
        away: false,
        lent: mark(crate::rules::LENT),
        bare: mark(crate::rules::BARE),
        rented,
    };
    let r = call(image, COORDS, &[ped[0], ped[1], 0]);
    let at = [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32)];
    seen.away = (at[0] - PLACE[0]).hypot(at[1] - PLACE[1]) > NEAR && at != [0.0, 0.0];
    let mut deeds = Vec::new();
    // The whole list of his things is only walked for the few times it matters.
    if find_all || matches!(crate::rules::tower(seen), crate::rules::Act::Take | crate::rules::Act::Sold | crate::rules::Act::Back | crate::rules::Act::Spare) {
        find(image, inventory, [o[0], o[1], o[2], o[3]], 6, &mut deeds);
        let slots = [0x2255_fa35, 0x1142_580e, hash("slotid_vehicle_2")];
        for d in &deeds {
            for holder in children(image, inventory, d.guid) {
                for garage in children(image, inventory, holder.guid) {
                    seen.cars += children(image, inventory, garage.guid).iter().filter(|c| slots.contains(&c.slot)).count();
                }
            }
        }
    }
    Some(Look { image, inventory, deeds, seen })
}

fn is_home(image: usize) -> bool {
    call(image, IS_ON, &[u64::from(HOME), 1])[0] & 0xff != 0
}

/// Whether neither the game's home entry nor a deed is there. With Lucia played only the
/// entry tells.
///
/// # Safety
/// As `look`.
pub unsafe fn is_locked(image: usize, ped: [u64; 2]) -> bool {
    if is_home(image) {
        return false;
    }
    let inventory = call(image, INVENTORY_OF, &ped)[0];
    call(image, COUNT, &[inventory & 0xffff_ffff, u64::from(DEED), 0])[0] as i64 <= 0
}

/// Asks for an award of the story's, as the story does it.
fn award(image: usize, inventory: u32, award: u32) -> u64 {
    // The game reads them after the call too: they are left to it.
    let class: &'static [u64; 4] = Box::leak(Box::new([0, 0, 0xc2c5_7075_9322_ba5b, 0]));
    // An empty list: count, and 12 bytes an element.
    let list: &'static [u64; 6] = Box::leak(Box::new([0, 0, 12, 0, 0, 0]));
    let ask: &'static [u64; 8] = Box::leak(Box::new([class.as_ptr() as u64, 0x43b7_248b, u64::from(award) << 32, list.as_ptr() as u64, 0, 0, 0, 0]));
    call(image, GRANT, &[u64::from(inventory), ask.as_ptr() as u64])[0] & 0xffff_ffff
}

/// The same for a home of Jason's, whatever else is there. None: his things are not
/// loaded, or it is Lucia who is played.
///
/// # Safety
/// As `look`.
pub unsafe fn award_jason(image: usize, ped: [u64; 2], which: u32) -> Option<u64> {
    if call(image, WHO, &[0])[0] as u32 != JASON {
        return None;
    }
    let inventory = call(image, INVENTORY_OF, &ped)[0] as u32;
    (inventory & 0xffff_fff0 == 0xc000_0000 && inventory >= 0xc000_0002).then(|| award(image, inventory, which))
}

impl Look {
    /// The game's entry off. Whether it is.
    pub fn shut(&self) -> bool {
        self.switch(SWITCH_OFF);
        !is_home(self.image)
    }

    /// The game's entry on. Whether it is.
    pub fn open(&self) -> bool {
        self.switch(SWITCH_ON);
        is_home(self.image)
    }

    fn switch(&self, way: usize) {
        static LIST: [u32; 2] = [HOME, 0];
        call(self.image, way, &[LIST.as_ptr() as u64, 1, 1]);
    }

    /// How many deeds were found.
    pub fn found(&self) -> usize {
        self.deeds.len()
    }

    /// Asks for the story's award for the tower, as the story does it.
    pub fn award(&self) -> u64 {
        award(self.image, self.inventory, AWARD)
    }

    /// Asks for the deeds seen to be taken; the game does it a moment later.
    pub fn take(&self) {
        self.take_some(usize::MAX);
    }

    /// The same for so many of them.
    pub fn take_some(&self, most: usize) {
        for d in self.deeds.iter().take(most) {
            // The game reads both after this call: they are left to it.
            let block: &'static mut [u64; 4] = Box::leak(Box::new([0; 4]));
            block[2] = 0x5c1d_1191_fbc3_6cf7;
            let pair = |a: u32, b: u32| u64::from(a) | u64::from(b) << 32;
            let s: &'static [u64; 8] = Box::leak(Box::new([
                block.as_ptr() as u64,
                u64::from(REMOVED),
                u64::from(d.id) << 32,
                pair(d.guid[0], d.guid[1]),
                pair(d.guid[2], d.guid[3]),
                d.count.max(1) as u64,
                0,
                0,
            ]));
            call(self.image, REMOVE, &[u64::from(self.inventory), s.as_ptr() as u64]);
        }
    }
}
