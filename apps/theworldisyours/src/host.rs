//! In the game: finds the calls the mod needs, runs on ViceHook's script fiber
//! twice a second, and keeps the story at rest.

use std::ffi::c_void;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use modsig::resolve::{Entry, How, Kind};
use windows_sys::Win32::Foundation::HINSTANCE;
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW, GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::core::{s, w};

use crate::rules::{self, Act};

/// The one game build whose handlers spot.rs and tower.rs name by their place.
pub const BUILD: u32 = 0x6af7_83d4;

/// What a native handler is given.
#[repr(C)]
struct Context {
    args: *mut u64,
    results: *mut u64,
    argc: i32,
    reserved: u32,
}

/// Listened to: for the load-in (spot.rs).
const CALLS: [(&str, u64); 5] = [
    ("SET_ENTITY_COORDS_NO_OFFSET", 0x53e2_5c7a_dc65_ccae),
    ("SET_ENTITY_COORDS", 0xf9f5_fd94_f97b_c258),
    ("ATTACH_ENTITY_TO_ENTITY", 0x54f8_6920_9464_42c7),
    ("RENDER_SCRIPT_CAMS", 0x1b6b_d1b0_ccd7_ee98),
    ("SET_ENTITY_VISIBLE", 0x37b2_7ed0_e86b_4b03),
];
const ATTACH: usize = 2;
const CAMS: usize = 3;
const VISIBLE: usize = 4;
static ORIGINAL: [AtomicUsize; CALLS.len()] = [const { AtomicUsize::new(0) }; CALLS.len()];

/// Called by the mod itself, never changed.
const OWN: [(&str, u64); 15] = [
    ("HAS_TAG", 0xd0d3_fdb7_0a5f_ee95),
    ("CONTENT_IS_ON", 0x4ef4_2d50_2828_5f5f),
    ("CONTENT_SET", 0x7467_dc6e_f5a1_6c74),
    // What a task step of the story calls when it opens (1) and when it is over (0).
    ("TASK_OPEN", 0x4800_14e5_4cd3_3903),
    // Whether it is open.
    ("TASK_IS_OPEN", 0xabb2_fee2_751f_2952),
    // The list of homes: whether one is on, and off (hashes*, count, 1).
    ("HOME_IS_ON", 0x8e1a_2837_a380_68d9),
    ("HOME_OFF", 0x95b2_fc8b_4221_753b),
    ("COORDS", 0x6c66_0bb2_5792_a0f9),
    // A place of the map: order it (who, place, way, weight, 1, 0, 0, 0), take
    // the order back (who, place, 1), ask how it is.
    ("PLACE_ORDER", 0xeb25_9a73_6994_46f5),
    ("PLACE_LEAVE", 0xe52e_a7d1_124f_58af),
    ("PLACE_IS", 0xd27a_19dc_d53d_a5db),
    // A mark taken.
    ("MARK_OFF", 0x622c_67ff_3c2b_db16),
    // A mark given: a pointer to the mark, then zeros.
    ("MARK_ON", 0xdb93_7510_9c26_4048),
    ("RIDING", 0xe2da_35f4_6685_4298),
    // A home on (as HOME_OFF).
    ("HOME_ON", 0x3a5f_f206_11e0_852e),
];
const HAS_TAG: usize = 0;
const CONTENT_IS_ON: usize = 1;
const CONTENT_SET: usize = 2;
const TASK_OPEN: usize = 3;
const TASK_IS_OPEN: usize = 4;
const HOME_IS_ON: usize = 5;
const HOME_OFF: usize = 6;
const COORDS: usize = 7;
const PLACE_ORDER: usize = 8;
const PLACE_LEAVE: usize = 9;
const PLACE_IS: usize = 10;
const MARK_OFF: usize = 11;
const MARK_ON: usize = 12;
const RIDING: usize = 13;
const HOME_ON: usize = 14;
static AT: [AtomicUsize; OWN.len()] = [const { AtomicUsize::new(0) }; OWN.len()];

/// The game's image, once its calls were found in it.
static BASE: AtomicUsize = AtomicUsize::new(0);
/// The settings that are on (rules.rs).
static ON: AtomicU32 = AtomicU32::new(0);
static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);
static STARTED: OnceLock<Instant> = OnceLock::new();

fn on(bit: u32) -> bool {
    ON.load(Ordering::Relaxed) & bit != 0
}

pub fn log(line: &str) {
    let s = STARTED.get_or_init(Instant::now).elapsed().as_secs_f32();
    if let Ok(mut l) = LOG.try_lock()
        && let Some(f) = l.as_mut()
    {
        let _ = writeln!(f, "[{s:9.1}] {line}\r");
    }
}

fn original(i: usize, context: *mut Context) {
    // SAFETY: the handler as it was (the detour's trampoline), set before the
    // hook can be reached.
    let f: extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(ORIGINAL[i].load(Ordering::Acquire)) };
    f(context);
}

extern "win64" fn moved<const I: usize>(context: *mut Context) {
    // SAFETY: the title's own call context, live for this call.
    let (args, argc) = unsafe { ((*context).args, (*context).argc) };
    // SAFETY: as above.
    let own = unsafe { crate::spot::moves(CALLS[I].0, I != ATTACH, args, argc) };
    original(I, context);
    if let Some(c) = own {
        // SAFETY: the script's own cells, as it had them.
        unsafe {
            *args.add(2) = c[0];
            *args.add(3) = c[1];
        }
    }
}

/// Calls on with `value` in cell `n`, which the script then has back.
fn with_cell(i: usize, context: *mut Context, n: usize, value: u64) {
    // SAFETY: the title's own call context, live for this call; `n` was checked against argc.
    unsafe {
        let at = (*context).args.add(n);
        let was = *at;
        *at = value;
        original(i, context);
        *at = was;
    }
}

extern "win64" fn cams(context: *mut Context) {
    // SAFETY: as above.
    let stop = unsafe { !(*context).args.is_null() && (*context).argc > 0 && crate::spot::cameras(*(*context).args & 0xff != 0) };
    if stop { with_cell(CAMS, context, 0, 0) } else { original(CAMS, context) }
}

extern "win64" fn visible(context: *mut Context) {
    // SAFETY: as above.
    let show = unsafe {
        let a = (*context).args;
        !a.is_null() && (*context).argc > 2 && crate::spot::hides([*a, *a.add(1)], *a.add(2) & 0xff != 0)
    };
    if show { with_cell(VISIBLE, context, 2, 1) } else { original(VISIBLE, context) }
}

/// Once a second: where he is.
#[derive(Default)]
struct Look {
    at: Option<[f32; 3]>,
    /// The player's character, as the game's calls take it.
    me: [u64; 2],
}

impl Look {
    fn afresh(&mut self) {
        self.at = None;
    }

    fn step(&mut self, v: &Vice) {
        // SAFETY: on ViceHook's script fiber, in the build install() checked.
        let Some(p) = (unsafe { player(&v.natives) }) else { return };
        self.me = p;
        // SAFETY: a native that only answers, with its own arguments.
        let c = unsafe { answers(AT[COORDS].load(Ordering::Acquire), &[p[0], p[1], 0]) };
        self.at = Some([f32::from_bits(c[0] as u32), f32::from_bits((c[0] >> 32) as u32), f32::from_bits(c[1] as u32)]);
    }
}

static HOMES: [u32; 2] = [crate::house::ESTATE, 0];

/// Whether his house is on in the game's list of homes.
fn home() -> bool {
    [HOME_IS_ON, HOME_OFF].iter().all(|i| AT[*i].load(Ordering::Acquire) != 0) && own(HOME_IS_ON, &[u64::from(crate::house::ESTATE), 1]) & 0xff != 0
}

/// The marks of the home, and with `old` those that it is Chapter 1. Only called while
/// the story rests, so a Chapter 1 mark is the mod's own (rules.rs `rests`).
fn home_marks(lives: bool, old: bool) {
    let (chapter, ours) = (rules::hash(crate::house::CHAPTER), rules::hash(rules::HOUSE_CHAPTER));
    let set = |mark: u32, to: bool| {
        if has(mark) != to {
            if to { mark_on(mark); } else { mark_off(mark); }
        }
    };
    set(rules::hash(crate::house::LIVES), lives);
    if lives && old {
        // The mod's own first: without it the save would count as one in Chapter 1.
        if has(ours) || mark_on(ours) {
            set(chapter, true);
        }
    } else {
        set(chapter, false);
        if !has(chapter) {
            set(ours, false);
        }
    }
}

#[derive(Default)]
struct House {
    near: bool,
    /// Seconds in which where he is wasn't told: a mission, or all stands still.
    unsure: u32,
    /// What is ordered: (place, way).
    ordered: Vec<(u32, u32)>,
    /// Seconds since he came near.
    since: u32,
    boat: crate::boat::Boat,
    /// How Kenton's places were last seen.
    kenton: Option<[u32; crate::house::KENTON.len()]>,
    /// Close enough to live there, and whether the old way was on with it.
    lives: Option<bool>,
    /// How often the home was switched on since the load.
    homes: u32,
    /// What was last written to the log of it.
    told: Option<(bool, bool, bool, bool)>,
}

/// Who the mod's orders come from.
const WHO: &str = "theworldisyours";
/// Heavier than any the game had for the house (10,003).
const WEIGHT: u64 = 20_000;

impl House {
    /// A load: what was ordered may be gone with the world it was for.
    fn afresh(&mut self) {
        self.ordered.clear();
        self.kenton = None;
        (self.near, self.since, self.unsure) = (false, 0, 0);
        self.boat = Default::default();
        (self.lives, self.homes, self.told) = (None, 0, None);
    }

    /// Another save, one the mod leaves alone: no order of the mod's stays.
    /// But the home and the mark may be that save's own (it is his in Chapter 1):
    /// they are taken back only if it is the mod that was switched off.
    fn none(&mut self, switched_off: bool) {
        if !switched_off {
            self.afresh();
        } else if rules::rests(&has, &|| false) {
            self.live(None, false, 0, [0; 2]);
        }
        if AT[PLACE_LEAVE].load(Ordering::Acquire) != 0 {
            self.ordered = crate::house::PARTS.iter().filter(|p| p.want.is_some()).map(|p| (p.id(), 0)).collect();
            self.leave();
        }
    }

    fn leave(&mut self) {
        for (place, _) in self.ordered.drain(..) {
            own(PLACE_LEAVE, &[u64::from(rules::hash(WHO)), u64::from(place), 1]);
        }
        (self.near, self.since, self.unsure) = (false, 0, 0);
        self.boat = Default::default();
    }

    fn order(place: u32, way: u32) {
        own(PLACE_ORDER, &[u64::from(rules::hash(WHO)), u64::from(place), u64::from(way), WEIGHT, 1, 0, 0, 0]);
    }

    /// Asks for the boat with Kenton's gear, once a visit (boat.rs).
    fn boat(&mut self, base: usize, me: [u64; 2], at: [f32; 2]) {
        let Some(&(place, way)) = self.ordered.iter().find(|o| o.0 == crate::house::VEHICLES) else { return };
        // In a vehicle, and a boat or jet ski right where he is.
        let by = |v: &(u64, [f32; 2])| crate::boat::is_ride(v.0) && (v.1[0] - at[0]).hypot(v.1[1] - at[1]) < 8.0;
        let riding = || vehicles(base).iter().flatten().any(by) && (AT[RIDING].load(Ordering::Acquire) == 0 || own(RIDING, &[me[0], me[1], 0, 0, 0]) & 0xff != 0);
        if self.boat.step(riding) {
            log(&format!("BOAT the place is {:08x}, ordered {way:08x}", own(PLACE_IS, &[u64::from(place)]) as u32));
            Self::order(place, way);
        }
    }

    /// How Kenton's places are, for the log. The story orders them itself.
    fn kentons(&mut self) {
        if AT[PLACE_IS].load(Ordering::Acquire) == 0 {
            return;
        }
        let places = &crate::house::KENTON;
        let now = places.map(|p| own(PLACE_IS, &[u64::from(p.1)]) as u32);
        if self.kenton.replace(now) != Some(now) {
            let all: Vec<String> = places.iter().zip(now).map(|((name, id), is)| format!("{name} ({id:08x}) is {is:08x}")).collect();
            log(&format!("KENTON {}", all.join(", ")));
        }
    }

    /// His home: on the map wherever he is, its marks only close to it. Looked at once
    /// a second outside missions; `at` none: the home is not wanted.
    fn live(&mut self, at: Option<[f32; 2]>, old: bool, image: usize, me: [u64; 2]) {
        if [HAS_TAG, HOME_IS_ON, HOME_OFF, HOME_ON, MARK_ON, MARK_OFF, PLACE_ORDER, PLACE_LEAVE].iter().any(|i| AT[*i].load(Ordering::Acquire) == 0) {
            return;
        }
        let Some(p) = at else {
            if home() {
                own(HOME_OFF, &[HOMES.as_ptr() as u64, 1, 1]);
            }
            self.close(None);
            return self.tell();
        };
        // The story switches it off once, as he moves out; not fought for ever.
        if !home() && self.homes < 10 {
            self.homes += 1;
            own(HOME_ON, &[HOMES.as_ptr() as u64, 1, 1]);
        }
        let awarded = rules::hash(rules::HOUSE_AWARDED);
        // Once a save, as each time could bring another deed: noted first.
        if !has(awarded) && home() && mark_on(awarded) {
            // SAFETY: on the script fiber, and `image` is only set for that build.
            match unsafe { crate::tower::award_jason(image, me, crate::house::AWARD) } {
                Some(request) => log(&format!("HOUSE the story's award for the home asked for again: request {request:#x}")),
                None => mark_off(awarded),
            }
        }
        self.close(crate::house::at_home(p, self.lives.is_some()).then_some(old));
        self.tell();
    }

    /// `lives`: he is close to the house, and whether the old way is wanted.
    fn close(&mut self, lives: Option<bool>) {
        // A save made there keeps the mod's mark, and maybe its order.
        let was = std::mem::replace(&mut self.lives, lives) == Some(true) || lives != Some(true) && has(rules::hash(rules::HOUSE_CHAPTER));
        home_marks(lives.is_some(), lives == Some(true));
        if was != (lives == Some(true)) {
            let (place, way) = crate::house::HOME_OF_CHAPTER;
            if lives == Some(true) {
                Self::order(place, way);
            } else {
                own(PLACE_LEAVE, &[u64::from(rules::hash(WHO)), u64::from(place), 1]);
            }
        }
    }

    fn tell(&mut self) {
        let now = (home(), has(rules::hash(crate::house::LIVES)), has(rules::hash(crate::house::CHAPTER)), self.lives.is_some());
        if self.told.replace(now) != Some(now) {
            log(&format!("HOUSE his home is on {}, \"lives there\" {}, \"Chapter 1\" {}, close to it {}", now.0, now.1, now.2, now.3));
        }
    }

    fn step(&mut self, at: Option<[f32; 2]>) {
        if [PLACE_ORDER, PLACE_LEAVE, PLACE_IS].iter().any(|i| AT[*i].load(Ordering::Acquire) == 0) {
            return;
        }
        // Asleep in his bed, say: the house doesn't change around him.
        if at.is_none() && self.near && on(rules::JASONS_HOUSE) && self.unsure < 20 {
            self.unsure += 1;
            return;
        }
        if at.is_some() {
            self.unsure = 0;
        }
        if !at.is_some_and(|p| crate::house::near(p, self.near)) {
            if self.near {
                self.leave();
                log("HOUSE he is away from Jason's house, or it isn't wanted: the orders are taken back");
            }
            return;
        }
        let is = |place: u32| own(PLACE_IS, &[u64::from(place)]) as u32;
        if !std::mem::replace(&mut self.near, true) {
            for p in &crate::house::PARTS {
                let id = p.id();
                let Some(way) = p.way(on(rules::KENTON_BACK) && has(rules::SCUBA)) else {
                    log(&format!("HOUSE {} ({id:08x}) is {:08x}, left alone", p.name, is(id)));
                    continue;
                };
                // The boat's place gets its way later (House::boat).
                let first = if id == crate::house::VEHICLES { crate::house::before(way) } else { way };
                log(&format!("HOUSE {} ({id:08x}) is {:08x}, ordered {first:08x}", p.name, is(id)));
                Self::order(id, first);
                self.ordered.push((id, way));
            }
        }
        self.since += 1;
        if self.since == 8 {
            for (place, way) in self.ordered.iter().filter(|o| o.0 != crate::house::VEHICLES) {
                let now = is(*place);
                log(&format!("HOUSE {place:08x} is {now:08x} now: {}", if now == *way { "as in Chapter 1" } else { "NOT as ordered" }));
            }
        }
    }
}

/// Where the game keeps its vehicles (this build only; the way VC Network reads it).
const VEHICLE_POOL: usize = 0xabb_e8c8;

/// Reads the game's memory; none, not a crash, where it can't be read.
pub fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x40_0000 {
        return None;
    }
    let (mut to, mut got) = (vec![0u8; len], 0usize);
    // SAFETY: at most `len` bytes into `to`; it fails, not faults, on other memory.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const c_void, to.as_mut_ptr().cast(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

/// The vehicles round Jason's house: (model, where). None if they can't be read.
fn vehicles(base: usize) -> Option<Vec<(u64, [f32; 2])>> {
    let u4 = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let u8 = |b: &[u8], i: usize| u64::from(u4(b, i)) | u64::from(u4(b, i + 4)) << 32;
    let pool = read(u8(&read(base + VEHICLE_POOL, 8)?, 0) as usize, 0x38)?;
    let (first, step, room, flags, mask) = (u8(&pool, 0) as usize, u4(&pool, 8) as usize, u4(&pool, 12) as usize, u8(&pool, 0x28) as usize, u4(&pool, 0x30));
    if !(0x90..=0x4000).contains(&step) || !(4..=4000).contains(&room) || mask == 0 || mask & mask.wrapping_add(1) != 0 {
        return None;
    }
    let used = read(flags, room * 4)?;
    let mut all = Vec::new();
    for i in (0..room).filter(|i| u4(&used, i * 4) & mask == mask) {
        let Some(b) = read(first + i * step, 0x90) else { continue };
        let along = |at: usize, tile: usize| f32::from_bits(u4(&b, at)) + f32::from(i16::from_le_bytes([b[tile], b[tile + 1]])) * 32.0;
        let at = [along(0x70, 0x7c), along(0x74, 0x7e)];
        let far = (at[0] - crate::house::PLACE[0]).hypot(at[1] - crate::house::PLACE[1]);
        if far < crate::boat::ROUND {
            let model = read(u8(&b, 0x20) as usize + 0x60, 8).map_or(0, |m| u8(&m, 0));
            all.push((model, at));
        }
    }
    Some(all)
}

/// Calls a native handler of the game's.
///
/// # Safety
/// On a script thread; `at` is a handler and `args` are its own.
pub unsafe fn answers(at: usize, args: &[u64]) -> [u64; 4] {
    if at == 0 {
        return [0; 4];
    }
    let mut cells = [0u64; 32];
    cells[..args.len()].copy_from_slice(args);
    let mut results = [0u64; 4];
    let mut c = Context { args: cells.as_mut_ptr(), results: results.as_mut_ptr(), argc: args.len() as i32, reserved: 0 };
    // SAFETY: by contract.
    let f: extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(at) };
    f(&mut c);
    results
}

/// One of `OWN`. Only called on ViceHook's script fibers.
fn own(i: usize, args: &[u64]) -> u64 {
    // SAFETY: on a script fiber, each with its own arguments.
    unsafe { answers(AT[i].load(Ordering::Acquire), args)[0] }
}

pub fn has(tag: u32) -> bool {
    own(HAS_TAG, &[u64::from(tag)]) & 0xff != 0
}

/// Puts a mark in the save, as a new game's steps do it. Whether it is there.
pub fn mark_on(mark: u32) -> bool {
    #[repr(align(16))]
    struct Block([u64; 8]);
    let mut block = Block([0; 8]);
    block.0[0] = u64::from(mark);
    own(MARK_ON, &[block.0.as_mut_ptr() as u64]);
    has(mark)
}

pub fn mark_off(mark: u32) {
    if has(mark) {
        own(MARK_OFF, &[u64::from(mark)]);
    }
}

/// Kenton's scuba gear lies in Jason's boat while this mark is on: the story puts it
/// on with Kenton's text after Island Dreams and takes it off at the end of Chapter 1.
fn scuba() {
    if [HAS_TAG, MARK_ON].iter().any(|i| AT[*i].load(Ordering::Acquire) == 0) || has(rules::SCUBA) {
        return;
    }
    mark_on(rules::SCUBA);
    log(&format!("KENTON the scuba gear's mark ({:08x}) is given: {}", rules::SCUBA, has(rules::SCUBA)));
}

fn rests() -> bool {
    BASE.load(Ordering::Acquire) != 0 && on(rules::ALL) && rules::rests(&has, &|| {
        rules::LAST_PARTS.iter().any(|g| own(CONTENT_IS_ON, &rules::guid(g)) & 0xff != 0)
    })
}

/// ViceHook's calls to natives.
#[derive(Clone, Copy)]
pub struct Natives {
    init: unsafe extern "C" fn(u64),
    call: unsafe extern "C" fn() -> *mut u64,
    push: Option<unsafe extern "C" fn(u64)>,
}

impl Natives {
    /// What native `id` answers to these cells. None: this ViceHook can't pass any.
    ///
    /// # Safety
    /// On ViceHook's script fiber, with the cells that native takes.
    pub unsafe fn ask(&self, id: u64, cells: &[u64]) -> Option<[u64; 2]> {
        let push = self.push?;
        // SAFETY: by contract; the answer has room for four cells.
        unsafe {
            (self.init)(id);
            cells.iter().for_each(|c| push(*c));
            let r = (self.call)();
            (!r.is_null()).then(|| [*r, *r.add(1)])
        }
    }
}

/// The player's character, by the handle the game's calls take.
///
/// # Safety
/// On ViceHook's script fiber.
pub unsafe fn player(natives: &Natives) -> Option<[u64; 2]> {
    const PLAYER_PED: u64 = 0x6471_F11F_F69D_8A77;
    // SAFETY: a native that only answers; by contract.
    let ped = unsafe {
        (natives.init)(PLAYER_PED);
        let p = (natives.call)();
        if p.is_null() {
            return None;
        }
        [*p, *p.add(1)]
    };
    (ped != [0, 0]).then_some(ped)
}

/// ViceHook's text labels: the words the game shows. Any thread.
#[derive(Clone, Copy)]
pub struct Text {
    set: unsafe extern "C" fn(u32, *const u8) -> i32,
    clear: unsafe extern "C" fn(u32),
    get: unsafe extern "C" fn(u32, *mut u8, i32) -> i32,
}

impl Text {
    pub fn set(&self, label: u32, words: &str) -> bool {
        let Ok(w) = std::ffi::CString::new(words) else { return false };
        // SAFETY: words that end in NUL, copied by ViceHook.
        unsafe { (self.set)(label, w.as_ptr().cast()) != 0 }
    }
    pub fn clear(&self, label: u32) {
        // SAFETY: a plain number.
        unsafe { (self.clear)(label) }
    }
    pub fn get(&self, label: u32) -> Option<String> {
        let mut b = [0u8; 512];
        // SAFETY: our buffer with its length.
        let n = unsafe { (self.get)(label, b.as_mut_ptr(), b.len() as i32) };
        let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        (n > 0).then(|| String::from_utf8_lossy(&b[..end]).into_owned())
    }
}

/// ViceHook's VhFlow.
#[repr(C)]
#[derive(Default)]
struct VhFlow {
    running: i32,
    ticking: i32,
    busy: i32,
    active_nodes: i32,
}

struct Vice {
    wait: unsafe extern "C" fn(u32),
    state: unsafe extern "C" fn(*mut VhFlow) -> i32,
    active: Option<unsafe extern "C" fn(*mut u32, i32) -> i32>,
    run: Option<unsafe extern "C" fn(*const u8, *mut u8, i32) -> i32>,
    natives: Natives,
    text: Option<Text>,
    hint: Option<unsafe extern "C" fn(*const u8, *const u8, f32) -> i32>,
    pictures: Option<Pictures>,
}

/// ViceHook's swap of one of the game's map pictures for another.
struct Pictures {
    load: unsafe extern "C" fn(*const u8) -> i32,
    swap: unsafe extern "C" fn(u32, *const u8, *const u8) -> i32,
    restore: unsafe extern "C" fn(u32),
}
static VICE: OnceLock<Vice> = OnceLock::new();

impl Vice {
    fn flow(&self) -> Option<VhFlow> {
        let mut f = VhFlow::default();
        // SAFETY: on the script fiber; the struct is ViceHook's.
        (unsafe { (self.state)(&mut f) } != 0).then_some(f)
    }
    /// A hint of the game's own.
    fn hint(&self, title: &str, body: &str) -> bool {
        let (Some(hint), Ok(t), Ok(b)) = (self.hint, std::ffi::CString::new(title), std::ffi::CString::new(body)) else { return false };
        // SAFETY: on the script fiber; both end in NUL.
        unsafe { hint(t.as_ptr().cast(), b.as_ptr().cast(), 10.0) != 0 }
    }
}

/// Has ViceHook call `script` on a script fiber.
fn join_vicehook(module: usize) -> Result<(), &'static str> {
    // SAFETY: names end in NUL; the functions have the types ViceHook's
    // header gives them, and ViceHook stays loaded.
    unsafe {
        let vh = GetModuleHandleW(w!("ViceHook.dll"));
        if vh.is_null() {
            return Err("ViceHook.dll is not there");
        }
        let (Some(register), Some(wait), Some(state), Some(init), Some(call)) = (
            GetProcAddress(vh, s!("scriptRegister")),
            GetProcAddress(vh, s!("scriptWait")),
            GetProcAddress(vh, s!("getFlowState")),
            GetProcAddress(vh, s!("nativeInit")),
            GetProcAddress(vh, s!("nativeCall")),
        ) else {
            return Err("this ViceHook is too old");
        };
        let text = match (GetProcAddress(vh, s!("textLabelSet")), GetProcAddress(vh, s!("textLabelClear")), GetProcAddress(vh, s!("textLabelGet"))) {
            (Some(set), Some(clear), Some(get)) => Some(Text {
                set: std::mem::transmute::<_, unsafe extern "C" fn(u32, *const u8) -> i32>(set),
                clear: std::mem::transmute::<_, unsafe extern "C" fn(u32)>(clear),
                get: std::mem::transmute::<_, unsafe extern "C" fn(u32, *mut u8, i32) -> i32>(get),
            }),
            _ => None,
        };
        let pictures = match (GetProcAddress(vh, s!("pictureDictionaryLoad")), GetProcAddress(vh, s!("mapSpriteSwap")), GetProcAddress(vh, s!("mapSpriteRestore"))) {
            (Some(load), Some(swap), Some(restore)) => Some(Pictures {
                load: std::mem::transmute::<_, unsafe extern "C" fn(*const u8) -> i32>(load),
                swap: std::mem::transmute::<_, unsafe extern "C" fn(u32, *const u8, *const u8) -> i32>(swap),
                restore: std::mem::transmute::<_, unsafe extern "C" fn(u32)>(restore),
            }),
            _ => None,
        };
        let _ = VICE.set(Vice {
            wait: std::mem::transmute::<_, unsafe extern "C" fn(u32)>(wait),
            state: std::mem::transmute::<_, unsafe extern "C" fn(*mut VhFlow) -> i32>(state),
            active: GetProcAddress(vh, s!("getFlowActiveNodes")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(*mut u32, i32) -> i32>(f)),
            run: GetProcAddress(vh, s!("flowRun")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(*const u8, *mut u8, i32) -> i32>(f)),
            natives: Natives {
                init: std::mem::transmute::<_, unsafe extern "C" fn(u64)>(init),
                call: std::mem::transmute::<_, unsafe extern "C" fn() -> *mut u64>(call),
                push: GetProcAddress(vh, s!("nativePush64")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(u64)>(f)),
            },
            text,
            hint: GetProcAddress(vh, s!("hudHint")).map(|f| std::mem::transmute::<_, unsafe extern "C" fn(*const u8, *const u8, f32) -> i32>(f)),
            pictures,
        });
        let register: unsafe extern "C" fn(*mut c_void, extern "C" fn()) = std::mem::transmute(register);
        register(module as *mut c_void, script);
        // A fiber of its own, beside the first: it looks each frame while a save loads.
        register(module as *mut c_void, spot_script);
        register(module as *mut c_void, solo_script);
    }
    Ok(())
}

/// Only Jason is played, and Lucia is nowhere (see solo.rs).
extern "C" fn solo_script() {
    let Some(v) = VICE.get() else { return };
    crate::solo::script(
        &v.natives,
        // SAFETY: on the script fiber, as ViceHook asks.
        &|ms| unsafe { (v.wait)(ms) },
        &|| on(rules::ONLY_JASON) && rests(),
        // The story stands still in a mission.
        &|| v.flow().is_some_and(|f| f.busy == 0 && f.active_nodes > 0),
        &|| on(rules::MANDY_PAGE),
        &|title, body| v.hint(title, body),
    )
}

/// Puts the player where the save was made (see spot.rs).
extern "C" fn spot_script() {
    let Some(v) = VICE.get() else { return };
    crate::spot::script(
        &v.natives,
        &|| BASE.load(Ordering::Acquire),
        // SAFETY: on the script fiber, as ViceHook asks.
        &|ms| unsafe { (v.wait)(ms) },
        &|| on(rules::SAVE_SPOT),
        // The story stands still in a mission.
        &|| v.flow().is_some_and(|f| f.running == 1 && f.ticking != 0),
        &|| v.flow().is_some_and(|f| f.busy == 0 && f.active_nodes > 0),
        &rests,
        &|| has(rules::hash("FlowChapter1Complete")),
    )
}

/// The story's missions, off the map. How often each was put off since the load.
struct Story {
    list: Vec<([u64; 2], &'static str, u32)>,
}

impl Story {
    fn on(g: &[u64; 2]) -> bool {
        own(CONTENT_IS_ON, g) & 0xff != 0
    }
    /// Their steps stay open in the story, so without this mod the next load
    /// has them on the map again.
    fn rest(&mut self) {
        for (g, name, times) in &mut self.list {
            // One that comes back each time is not fought for ever.
            if *times >= 60 || !Story::on(g) {
                continue;
            }
            *times += 1;
            // The call the story itself makes when a mission is over.
            own(CONTENT_SET, &[g[0], g[1], 0]);
            if *times <= 3 || *times == 60 {
                log(&format!("STORY {name} was on: put off (time {times}), on now {}", Story::on(g)));
            }
        }
    }
}

/// The Story page: which entries are on it, and the icon of the mod's own.
#[derive(Default)]
struct Page {
    /// The entries called as the savings one is (one for each goal of it), and
    /// how often each was closed; found once a load.
    savings: Vec<(u32, u32)>,
    listed: bool,
    /// The mod's own entry is on the page.
    shown: bool,
    /// How often each entry was opened or closed since the load.
    times: [u32; 1],
    icon: bool,
    icon_tries: u32,
}

impl Page {
    fn afresh(&mut self) {
        (self.shown, self.listed, self.times) = (false, false, [0; 1]);
        self.savings.clear();
    }

    /// Opens or closes entry `task`, if it is not so yet.
    fn entry(&mut self, i: usize, task: u32, open: bool, what: &str) {
        let is = own(TASK_IS_OPEN, &[u64::from(task)]) & 0xff != 0;
        // One that comes back each time is not fought for ever.
        if is == open || self.times[i] >= 20 {
            return;
        }
        self.times[i] += 1;
        own(TASK_OPEN, &[u64::from(task), u64::from(open)]);
        if self.times[i] <= 3 {
            let now = own(TASK_IS_OPEN, &[u64::from(task)]) & 0xff != 0;
            log(&format!("PAGE {what} ({task:08x}) {} (time {}), open now {now}", if open { "opened" } else { "closed" }, self.times[i]));
        }
    }

    fn step(&mut self, v: &Vice, show: bool, hide_savings: bool) {
        if show {
            self.entry(0, rules::WORLD_TASK, true, rules::TITLE);
            self.shown = true;
        } else {
            self.story_back();
        }
        self.picture(v, show);
        if !hide_savings {
            return self.savings_back();
        }
        let name = |t: u32| v.text.as_ref().and_then(|l| l.get(t)).filter(|n| !n.is_empty());
        if self.savings.is_empty() {
            // Its words may come a moment after the save.
            let Some(called) = name(rules::SAVINGS) else { return };
            self.savings = rules::TASKS.into_iter().filter(|t| name(*t).as_ref() == Some(&called)).map(|t| (t, 0)).collect();
        }
        for (task, times) in &mut self.savings {
            // One that comes back each time is not fought for ever.
            if *times < 20 && own(TASK_IS_OPEN, &[u64::from(*task)]) & 0xff != 0 {
                *times += 1;
                own(TASK_OPEN, &[u64::from(*task), 0]);
                if *times <= 3 {
                    log(&format!("PAGE {called:?} ({task:08x}) closed (time {times}), open now {}", own(TASK_IS_OPEN, &[u64::from(*task)]) & 0xff != 0, called = rules::SAVINGS_NAME));
                }
            }
        }
        if !std::mem::replace(&mut self.listed, true) {
            for t in rules::TASKS.into_iter().filter(|t| own(TASK_IS_OPEN, &[u64::from(*t)]) & 0xff != 0) {
                log(&format!("PAGE still on it: {t:08x} {:?}", v.text.as_ref().and_then(|l| l.get(t)).unwrap_or_default()));
            }
        }
    }

    fn story_back(&mut self) {
        if !std::mem::take(&mut self.shown) {
            return;
        }
        // The story has it open itself until the finale.
        if has(rules::NO_RETURN) {
            own(TASK_OPEN, &[u64::from(rules::WORLD_TASK), 0]);
        }
        log("PAGE the story's own entry is back");
    }

    fn savings_back(&mut self) {
        for (task, _) in std::mem::take(&mut self.savings).into_iter().filter(|t| t.1 > 0) {
            own(TASK_OPEN, &[u64::from(task), 1]);
            log(&format!("PAGE {} ({task:08x}) is back", rules::SAVINGS_NAME));
        }
    }

    /// The icon in the list is the game's for both leads; its picture is swapped.
    fn picture(&mut self, v: &Vice, on: bool) {
        let Some(p) = &v.pictures else { return };
        if on == self.icon || on && self.icon_tries >= 20 {
            return;
        }
        let icon = rules::hash(rules::WORLD_ICON);
        if !on {
            // SAFETY: a plain number, on the script fiber.
            unsafe { (p.restore)(icon) };
            (self.icon, self.icon_tries) = (false, 0);
            return;
        }
        self.icon_tries += 1;
        let picture = std::ffi::CString::new(rules::WORLD_PICTURE).unwrap_or_default();
        // SAFETY: on the script fiber; the names end in NUL.
        let done = unsafe { (p.load)(c"blips".as_ptr().cast()) == 1 && (p.swap)(icon, c"blips".as_ptr().cast(), picture.as_ptr().cast()) != 0 };
        self.icon = done;
        if done || self.icon_tries == 20 {
            log(&format!("PAGE icon {} for {}: {done}", rules::WORLD_PICTURE, rules::WORLD_ICON));
        }
    }

    /// The story does not rest any more, or the mod was turned off.
    fn leave(&mut self, v: &Vice, off: bool) {
        self.picture(v, false);
        // Only in the same save: another one has its own entries.
        if off {
            self.story_back();
            self.savings_back();
        }
    }
}

/// Runs one of ViceHook's flow commands; the last line of its answer. Only on the
/// script fiber.
fn flow(run: unsafe extern "C" fn(*const u8, *mut u8, i32) -> i32, line: &str) -> (bool, String) {
    let line = std::ffi::CString::new(line).unwrap_or_default();
    let mut out = [0u8; 2048];
    // SAFETY: on the script fiber; the line ends in NUL and the buffer has the length given.
    let ok = unsafe { run(line.as_ptr().cast(), out.as_mut_ptr(), out.len() as i32) } != 0;
    (ok, String::from_utf8_lossy(out.split(|b| *b == 0).next().unwrap_or(&[])).lines().last().unwrap_or("").to_string())
}

/// The story's calls and texts, looked for once a second outside missions and
/// ended: a call before the phone is answered.
struct Calls {
    nodes: Vec<u32>,
    /// How often each was ended since the load.
    times: [u32; rules::STEPS.len() + rules::TEXTS.len()],
    told: bool,
    /// How often Kenton's text was said to have come since the load.
    texts: u32,
    /// Whether Kenton's work was held back, when last looked at.
    held: Option<bool>,
}

impl Calls {
    fn afresh(&mut self) {
        (self.times, self.texts, self.held) = ([0; rules::STEPS.len() + rules::TEXTS.len()], 0, None);
    }

    fn step(&mut self, v: &Vice, block: bool, kenton: bool) {
        let (Some(active), Some(run)) = (v.active, v.run) else {
            if !std::mem::replace(&mut self.told, true) {
                log("CALLS this ViceHook can't end them");
            }
            return;
        };
        // SAFETY: on the script fiber, with our buffer's length.
        let n = unsafe { active(self.nodes.as_mut_ptr(), self.nodes.len() as i32) }.clamp(0, self.nodes.len() as i32) as usize;
        let held = self.nodes[..n].contains(&rules::KENTON_HELD);
        if self.held.replace(held) != Some(held) {
            log(&format!("KENTON the story holds Kenton's work back: {held}"));
        }
        // Only while the story itself waits for that text.
        if kenton && held && self.texts < 3 && self.nodes[..n].contains(&rules::KENTON_TEXT) {
            self.texts += 1;
            let (ok, said) = flow(run, &rules::text_came(rules::KENTON_TEXT));
            log(&format!("KENTON the text counts as come (time {}): {ok}, {said}", self.texts));
            return;
        }
        if !block {
            return;
        }
        let steps = rules::STEPS.map(|c| (c, false)).into_iter().chain(rules::TEXTS.map(|t| (t, true)));
        for (times, ((step, what), text)) in self.times.iter_mut().zip(steps) {
            // One that comes back each time is not fought for ever.
            if *times >= 10 || !self.nodes[..n].contains(&step) {
                continue;
            }
            *times += 1;
            let (ok, said) = flow(run, &if text { rules::text_done(step) } else { rules::heard(step) });
            log(&format!("CALLS {what} ({step:08X}) ended (time {times}): {ok}, {said}"));
            // One at a time: ending one can end its twin for the other lead.
            return;
        }
    }
}

/// The tower: looked at every four seconds outside missions.
#[derive(Default)]
struct Keeper {
    said: Option<rules::Tower>,
    /// The same thing was to be done so many looks in a row.
    due: Option<(Act, u32)>,
    cars_told: bool,
    /// How often each kind of thing was done since the load.
    done: u32,
    /// Looks to wait for the game to do what it was asked.
    wait: u32,
    /// The deeds were asked away so often, and were not yet seen gone.
    asked: u32,
    put_out: u32,
    /// Where he was at the last look of `guard`.
    before: Option<[f32; 3]>,
    /// How often a deed was lent since the load.
    lends: u32,
}

impl Keeper {
    fn step(&mut self, v: &Vice, image: usize) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        // SAFETY: on the script fiber.
        let Some(ped) = (unsafe { player(&v.natives) }) else { return };
        // SAFETY: on the script fiber, and `image` is only set for that build.
        let Some(look) = (unsafe { crate::tower::look(image, ped, self.asked > 0, vc(s!("vcn_knows_lent"), 0).and_then(|knows| if knows == 1 { rents() } else { None })) }) else { return };
        if self.said != Some(look.seen) {
            log(&format!("TOWER {:?}", look.seen));
            self.said = Some(look.seen);
        }
        if look.seen.deeds == 0 {
            self.asked = 0;
        } else if self.asked > 0 {
            // Not one that was paid for: nobody buys it in these few seconds.
            if self.asked < 5 {
                self.asked += 1;
                self.wait = 2;
                look.take();
                log(&format!("TOWER its deed is still there: asked away again ({} found)", look.found()));
            }
            return;
        }
        let act = rules::tower(look.seen);
        let times = match self.due {
            Some((a, n)) if a == act => n + 1,
            _ => 1,
        };
        self.due = Some((act, times));
        // Seen the same twice: his things may still be on their way after a load. And
        // one that comes back each time is not fought for ever.
        if act == Act::Rest || times < 2 || self.done >= 40 {
            return;
        }
        if act == Act::Cars {
            if !std::mem::replace(&mut self.cars_told, true) {
                log("TOWER cars stand in its garage: it is left until they are out");
                v.hint(rules::CARS.0, rules::CARS.1);
            }
            return;
        }
        self.done += 1;
        self.due = None;
        let lent = rules::hash(rules::LENT);
        let (taken, awarded, two) = (rules::hash(rules::TAKEN), rules::hash(rules::AWARDED), rules::hash(rules::TWO_DEEDS));
        match act {
            Act::Rest | Act::Cars => {}
            Act::Note => log(&format!("TOWER it is noted in the save that the story's was taken: {}", mark_on(taken))),
            Act::Take => {
                if look.found() == 0 {
                    log(&format!("TOWER {} deeds are counted, none was found: left alone", look.seen.deeds));
                    self.done = 40;
                    return;
                }
                // The mark first: if it does not take, nothing is taken.
                if !mark_on(taken) {
                    log("TOWER the save takes no mark: left alone");
                    self.done = 40;
                    return;
                }
                let off = look.shut();
                look.take();
                (self.wait, self.asked) = (2, 1);
                log(&format!("TOWER the story's is taken: home entry off {off}, {} deeds asked away", look.found()));
                v.hint(rules::LOCKED.0, rules::LOCKED.1);
            }
            Act::Sold => {
                let off = look.shut();
                look.take();
                [awarded, two].into_iter().for_each(mark_off);
                (self.wait, self.asked) = (2, 1);
                log(&format!("TOWER it was sold: home entry off {off}, the other deed asked away"));
                v.hint(rules::LOCKED.0, rules::LOCKED.1);
            }
            Act::Shut => {
                let off = look.shut();
                [awarded, two, rules::hash(rules::LIVES_THERE)].into_iter().for_each(mark_off);
                log(&format!("TOWER no deed: home entry off {off}"));
            }
            Act::Open => {
                log(&format!("TOWER it is bought: home entry on {}", look.open()));
                v.hint(rules::YOURS.0, rules::YOURS.1);
            }
            Act::Award => {
                // Once only: each time could bring another deed.
                if mark_on(awarded) {
                    self.wait = 2;
                    log(&format!("TOWER the story's award for it asked for again, for its unlock: request {:#x}", look.award()));
                }
            }
            Act::Two => log(&format!("TOWER the award brought a deed of its own, noted: {}", mark_on(two))),
            Act::Lend => {
                // The mark first: without it VC Network would take the deed for a bought one.
                if self.lends < 3 && mark_on(lent) {
                    self.lends += 1;
                    self.wait = 3;
                    log(&format!("TOWER it is rented: home entry on {}, the story's award asked for, its deed is only lent: request {:#x}", look.open(), look.award()));
                    if self.lends == 1 {
                        v.hint(rules::YOURS.0, rules::YOURS.1);
                    }
                }
            }
            Act::Paid => {
                let noted = mark_on(awarded) && mark_on(two);
                if noted {
                    mark_off(lent);
                }
                log(&format!("TOWER it was bought while it was rented: {noted}, lent now {}", has(lent)));
            }
            Act::Back => {
                let off = look.shut();
                mark_off(rules::hash(rules::LIVES_THERE));
                look.take();
                (self.wait, self.asked) = (2, 1);
                log(&format!("TOWER the rent is over: home entry off {off}, the lent deed asked away ({} found)", look.found()));
                v.hint(rules::LOCKED.0, rules::LOCKED.1);
            }
            Act::Ended => {
                let off = look.shut();
                [rules::hash(rules::LIVES_THERE), lent].into_iter().for_each(mark_off);
                log(&format!("TOWER the lent deed is gone: home entry off {off}"));
            }
            Act::Mark => log(&format!("TOWER {} given: {}", rules::LIVES_THERE, mark_on(rules::hash(rules::LIVES_THERE)))),
        }
    }

    /// Nobody walks round the penthouse while it is locked, however he got up. Only with
    /// a VC Network that tells that he doesn't rent it.
    fn guard(&mut self, v: &Vice, image: usize, me: [u64; 2], at: [f32; 3]) {
        let before = self.before.replace(at);
        if !rules::up_there(at) {
            self.put_out = 0;
            return;
        }
        // Put there by the game, as at a switch to him: never moved while that still runs.
        if crate::solo::switching(&v.natives) || before.is_none_or(|b| crate::spot::far(b, at) > 40.0) {
            return;
        }
        // (Not for ever, should it not get him down.)
        if self.put_out >= 20 {
            return;
        }
        if !locked(image, me) {
            return;
        }
        self.put_out += 1;
        // SAFETY: as above.
        unsafe { crate::spot::send(&v.natives, image, &|ms| (v.wait)(ms), rules::STREET) };
        log(&format!("TOWER it is locked: he was on the way up or up there at {at:.0?} and stands on the street now"));
        v.hint(rules::LOCKED.0, rules::LOCKED.1);
    }
}

/// The penthouse is locked: the story's was taken, and he neither owns nor rents it. On
/// the script fiber, with the `image` of the build this mod is for.
fn locked(image: usize, me: [u64; 2]) -> bool {
    // SAFETY: by contract.
    has(rules::hash(rules::TAKEN)) && unsafe { crate::tower::is_locked(image, me) } && rents() == Some(false)
}

/// Whether he rents the penthouse, by VC Network. None: this VC Network doesn't tell,
/// or not yet.
fn rents() -> Option<bool> {
    match vc(s!("vcn_lives_in"), crate::tower::DEED)? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// What one of VC Network's functions for other mods answers. None: it has none such.
fn vc(name: windows_sys::core::PCSTR, key: u32) -> Option<i32> {
    // SAFETY: functions of VC Network's with this signature (one that takes nothing leaves
    // the register alone); it stays loaded.
    unsafe {
        let vc = GetModuleHandleW(w!("phonemod-v7.dll"));
        if vc.is_null() {
            return None;
        }
        let f: unsafe extern "C" fn(u32) -> i32 = std::mem::transmute(GetProcAddress(vc, name)?);
        Some(f(key))
    }
}

extern "C" fn script() {
    let Some(v) = VICE.get() else { return };
    let mut story = Story { list: rules::MISSIONS.iter().map(|m| (rules::guid(m.0), m.1, 0)).collect() };
    let mut world = crate::world::World::default();
    let mut calls = Calls { nodes: vec![0; 8192], times: [0; rules::STEPS.len() + rules::TEXTS.len()], told: false, texts: 0, held: None };
    let (mut was, mut ticks, mut free_for, mut away) = (None::<bool>, 0u32, 0u32, 0u32);
    let mut seconds = 0u32;
    let mut page = Page::default();
    let mut look = Look::default();
    let mut house = House::default();
    let mut keeper = Keeper::default();
    let mut names = crate::world::Names::default();
    loop {
        // SAFETY: on the script fiber, as ViceHook asks.
        unsafe { (v.wait)(500) };
        let image = BASE.load(Ordering::Acquire);
        let Some(f) = v.flow().filter(|f| f.busy == 0 && f.active_nodes > 0 && image != 0) else {
            // No story for two seconds: a load. Counted afresh.
            away += 1;
            free_for = 0;
            if away == 4 {
                crate::names::rests(false);
                story.list.iter_mut().for_each(|s| s.2 = 0);
                calls.afresh();
                page.afresh();
                look.afresh();
                house.afresh();
                keeper = Keeper::default();
            }
            continue;
        };
        away = 0;
        let now = rests();
        crate::names::rests(now);
        if was != Some(now) {
            log(if now { "REST the story rests: Honest Abe is done in this save, or the whole story" } else { "REST not in this save" });
            was = Some(now);
            if !now {
                page.leave(v, !on(rules::ALL) && free_for > 0);
                house.none(!on(rules::ALL));
            }
            // A load, or the end of Honest Abe: all of it afresh.
            for s in &mut story.list {
                s.2 = 0;
            }
            calls.afresh();
            page.afresh();
            look.afresh();
            (ticks, free_for, keeper) = (0, 0, Keeper::default());
        }
        if let Some(t) = &v.text {
            world.words(t, now && on(rules::SHOW_MISSION));
            names.words(t, now && on(rules::ONLY_JASON) && on(rules::MANDY_PAGE) && crate::watch::ready());
        }
        if f.running == 1
            && f.ticking != 0
            && let Ok(mut a) = ABOUT_SAVE.try_lock()
            && a.is_some_and(|(title, body)| v.hint(title, body))
        {
            *a = None;
        }
        // Never in a mission.
        if !now || f.running != 1 || f.ticking == 0 {
            free_for = 0;
            seconds = seconds.wrapping_add(1);
            if seconds % 2 == 0 {
                look.step(v);
                house.step(None);
            }
            continue;
        }
        (ticks, free_for) = (ticks.wrapping_add(1), free_for + 1);
        if on(rules::HIDE_STORY) {
            story.rest();
        }
        if ticks % 40 == 1
            && let Some(w) = v.text.as_ref().and_then(|t| t.get(crate::names::AUTOSAVE))
        {
            crate::names::autosave(&w);
        }
        // Before Jason's boat is ordered, and looked at again only now and then.
        if on(rules::KENTON_BACK) && ticks % 20 == 1 {
            scuba();
        }
        if ticks % 2 == 1 {
            house.kentons();
        }
        if ticks % 2 == 0 {
            look.step(v);
            house.step(look.at.map(|p| [p[0], p[1]]).filter(|_| on(rules::JASONS_HOUSE) && free_for > 10));
            if let Some(at) = look.at.map(|p| [p[0], p[1]]).filter(|_| house.near && free_for > 20) {
                house.boat(image, look.me, at);
            }
            if let Some(at) = look.at.filter(|_| free_for > 10) {
                let wanted = on(rules::JASONS_HOUSE) && on(rules::LIVE_THERE);
                house.live(wanted.then_some([at[0], at[1]]), on(rules::HOUSE_OLD_WAY), image, look.me);
            }
            // The text gets a minute to come by itself.
            let kenton = on(rules::KENTON_BACK) && free_for > 60;
            if kenton || on(rules::BLOCK_CALLS) {
                calls.step(v, on(rules::BLOCK_CALLS), kenton);
            }
        }
        let show = on(rules::SHOW_MISSION);
        if ticks % 2 == 1 && free_for > 4 {
            page.step(v, show, on(rules::HIDE_SAVINGS));
        }
        // (The load-in is over by then, black screen and all.)
        if free_for > 50 && on(rules::LOCK_TOWER) {
            if ticks % 8 == 0 {
                keeper.step(v, image);
            }
            // Twice a second only near its lifts and top: the ride is cut short as it starts.
            let tower = look.at.is_some_and(|p| (p[0] - rules::STREET.0[0]).hypot(p[1] - rules::STREET.0[1]) < 90.0);
            if tower && ticks % 2 == 1 {
                look.step(v);
            }
            if (tower || ticks % 2 == 0) && let Some(at) = look.at {
                keeper.guard(v, image, look.me, at);
            }
        }
    }
}

fn module_path(module: usize) -> Option<PathBuf> {
    let mut b = [0u16; 1024];
    // SAFETY: our buffer and its length.
    let n = unsafe { GetModuleFileNameW(module as *mut c_void, b.as_mut_ptr(), b.len() as u32) } as usize;
    (n > 0 && n < b.len()).then(|| PathBuf::from(String::from_utf16_lossy(&b[..n])))
}

fn install(base: usize) -> Result<(), String> {
    // SAFETY: the title's mapped image.
    let mapped = unsafe { modsig::Image::from_mapped(base as *const u8) }.map_err(|e| e.to_string())?;
    if mapped.timestamp != BUILD {
        return Err(format!("this game build ({:#x}) is another one than the mod was made for", mapped.timestamp));
    }
    // The file has the code as it was before any mod changed it.
    let bytes = module_path(base).and_then(|p| std::fs::read(p).ok());
    let file = bytes.as_deref().and_then(|b| modsig::Image::from_file(b).ok()).filter(|i| i.timestamp == mapped.timestamp && i.size_of_image == mapped.size_of_image);
    let image = file.as_ref().unwrap_or(&mapped);
    let entries: Vec<Entry> = CALLS.iter().chain(&OWN).enumerate().map(|(i, c)| Entry { name: c.0, legacy: i as u32, group: "", kind: Kind::Native, how: How::Native(c.1) }).collect();
    let report = modsig::resolve(image, &entries);
    let (listen, ask) = report.entries.split_at(CALLS.len());
    for (r, at) in ask.iter().zip(&AT) {
        match &r.result {
            Ok(rva) => at.store(base + *rva as usize, Ordering::Release),
            // Without this one the Story page is only opened, not looked at.
            Err(m) if r.entry.name == "TASK_IS_OPEN" || r.entry.name.starts_with("HOME_") || r.entry.name.starts_with("PLACE_") || r.entry.name.starts_with("MARK_") || matches!(r.entry.name, "RIDING") => log(&format!("{}: {m}", r.entry.name)),
            Err(m) => return Err(format!("{}: {m}", r.entry.name)),
        }
    }
    let hooks: [extern "win64" fn(*mut Context); CALLS.len()] = [moved::<0>, moved::<1>, moved::<ATTACH>, cams, visible];
    for (i, r) in listen.iter().enumerate() {
        let said = match &r.result {
            Ok(rva) => {
                let at = base + *rva as usize;
                // SAFETY: a native handler's start; the hook has its signature. Behind
                // Chapter 1 Forever's or VC Network's own hook, each calls on.
                unsafe { larp_loader::detour_found(at, at + 0x60, hooks[i] as usize, &ORIGINAL[i]) }.map_or_else(|e| format!("not listened to: {e:?}"), |()| format!("listening at game+{rva:#x}"))
            }
            Err(m) => m.to_string(),
        };
        log(&format!("{}: {said}", CALLS[i].0));
    }
    crate::watch::install(base);
    BASE.store(base, Ordering::Release);
    Ok(())
}

/// The settings file, made if it is not there; true when they changed.
fn settings(ini: &Path) -> bool {
    let text = std::fs::read_to_string(ini).unwrap_or_else(|_| {
        let t = rules::default_file();
        let _ = std::fs::write(ini, &t);
        t
    });
    let new = rules::new_lines(&text);
    if !new.is_empty() {
        let _ = std::fs::write(ini, text.trim_end().to_owned() + "\r\n" + &new);
    }
    let bits = rules::read(&text);
    ON.swap(bits, Ordering::Relaxed) != bits
}

/// What to tell about the ready save, once he is in the world.
static ABOUT_SAVE: Mutex<Option<(&str, &str)>> = Mutex::new(None);

/// Puts the save that comes with the mod among the player's (addsave.rs). Before the game
/// is there, so before it asks which saves there are. On the very first start of the game
/// itself the folder is made only as the game opens its saves, which can take minutes: it
/// is looked for that long, and `looked` told after the first seconds, so that the rest of
/// the mod doesn't wait for it.
fn ready_save(dll: &Path, looked: std::sync::mpsc::Sender<()>) {
    let Ok(file) = std::fs::read(dll.with_extension("save")) else {
        log("SAVE no TheWorldIsYours.save beside the mod: none to add");
        return;
    };
    let Some(pack) = crate::addsave::Pack::read(&file) else {
        log("SAVE TheWorldIsYours.save isn't whole: not used");
        return;
    };
    let Some(data) = data_folder() else {
        log("SAVE the folder of the saves isn't known: not added");
        return;
    };
    let mut progress = vec![data.join("phonemod-saves"), data.join("7952987A").join("larp-mod")];
    progress.extend(dll.parent().map(|p| p.join("phonemod-saves")));
    let mut looked = Some(looked);
    let done = loop {
        let done = crate::addsave::add(&data, &progress, &pack);
        let since = STARTED.get_or_init(Instant::now).elapsed();
        if done != crate::addsave::Done::NoFolder || since > Duration::from_secs(3600) {
            break done;
        }
        if since > Duration::from_secs(15) && looked.take().is_some() {
            log("SAVE there is no folder of saves yet: looked for until the game makes it");
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    log(&format!("SAVE in {}: {done:?}", data.display()));
    let tell = match done {
        // (Later the list of places is in use. This save does without: the game starts him
        // close to its place by itself.)
        crate::addsave::Done::Added(..) if looked.is_none() => rules::SAVE_ADDED,
        crate::addsave::Done::Added(_, spot) => {
            let at = dll.with_file_name("TheWorldIsYours.spots.txt");
            let old = std::fs::read_to_string(&at).unwrap_or_default();
            let _ = std::fs::write(at, old + &spot);
            rules::SAVE_ADDED
        }
        crate::addsave::Done::Full => rules::NO_SLOT,
        _ => return,
    };
    if let Ok(mut a) = ABOUT_SAVE.lock() {
        *a = Some(tell);
    }
}

/// Where the port keeps its data.
fn data_folder() -> Option<PathBuf> {
    let program = std::env::current_exe().ok();
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    crate::addsave::data(var("LARP_DATA_DIR"), program.as_deref().and_then(Path::parent), var("LOCALAPPDATA"))
}

fn run(module: usize) {
    let dll = module_path(module).unwrap_or_else(|| PathBuf::from("TheWorldIsYours.dll"));
    if let Ok(mut l) = LOG.lock() {
        // The last five runs' logs are kept beside the new one.
        let older = |n: u32| dll.with_extension(format!("last{n}.log"));
        for n in (2..5).rev() {
            let _ = std::fs::rename(older(n), older(n + 1));
        }
        let _ = std::fs::rename(dll.with_extension("last.log"), older(2));
        let _ = std::fs::rename(dll.with_extension("log"), dll.with_extension("last.log"));
        *l = std::fs::File::create(dll.with_extension("log")).ok();
    }
    log(&format!("GTA: The World Is Yours {}", env!("CARGO_PKG_VERSION")));
    let ini = dll.with_extension("ini");
    settings(&ini);
    log(&format!("settings {:09b}", ON.load(Ordering::Relaxed)));
    let adding = (on(rules::ALL) && on(rules::READY_SAVE)).then(|| {
        let dll = dll.clone();
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || ready_save(&dll, tell));
        told
    });
    let base = loop {
        if let Some(b) = crate::title::find() {
            break b;
        }
        if STARTED.get_or_init(Instant::now).elapsed() > Duration::from_secs(600) {
            log("the game did not show up: off");
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if on(rules::ALL)
        && let Some(d) = data_folder()
    {
        crate::names::open(&d);
    }
    // No code is patched for this one, and it has to be there before the first load.
    if let Err(e) = crate::saves::install(base) {
        log(&format!("SPOT which save is loaded is told by the clock only: {e}"));
    }
    // A patch stops the game's other threads for a moment. VC Network patches in
    // the first seconds and as the world begins, Chapter 1 Forever at 12 seconds,
    // Chapter 4 Forever at 28:
    // two mods stopping each other's threads would both stand still.
    std::thread::sleep(Duration::from_secs(20));
    // This mod's old name. Both at once would take the tower twice.
    // SAFETY: only asks whether a module of that name is loaded.
    if !unsafe { GetModuleHandleW(w!("Chapter5Forever.dll")) }.is_null() {
        log("off: Chapter5Forever.dll, the old name of this mod, is in the mods folder too. Take it out");
        return;
    }
    // The homes and jobs of the free roam are VC Network's. On a slow PC it and
    // ViceHook may still be on their way.
    // SAFETY: only asks whether a module of that name is loaded.
    let missing = || unsafe {
        if GetModuleHandleW(w!("phonemod-v7.dll")).is_null() {
            Some("VC Network (phonemod-v7.dll)")
        } else if GetModuleHandleW(w!("ViceHook.dll")).is_null() {
            Some("ViceHook (ViceHook.dll)")
        } else {
            None
        }
    };
    if let Some(m) = missing() {
        log(&format!("waiting for {m}: this mod needs it"));
        let from = Instant::now();
        while let Some(m) = missing() {
            if from.elapsed() > Duration::from_secs(300) {
                log(&format!("off: {m} is not there. Put it with the mods and start the game again"));
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    if let Err(e) = install(base) {
        log(&format!("off: {e}"));
        return;
    }
    // It writes a line in the list of places that is read here.
    if let Some(told) = adding {
        // Nothing is sent: it ends as the other side is let go.
        let _ = told.recv();
    }
    crate::spot::follow(&dll);
    if let Err(e) = join_vicehook(module) {
        log(&format!("off: {e}"));
        return;
    }
    log("ready");
    loop {
        std::thread::sleep(Duration::from_secs(3));
        if settings(&ini) {
            log(&format!("settings changed: {:09b}", ON.load(Ordering::Relaxed)));
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module handle.
        unsafe { DisableThreadLibraryCalls(module) };
        let module = module as usize;
        let _ = std::thread::Builder::new().name("theworldisyours".into()).spawn(move || run(module));
    }
    1
}
