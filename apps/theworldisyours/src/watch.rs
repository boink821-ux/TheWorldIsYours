//! Mandy in Lucia's place on the pause menu's first page, and only there.
//! The game builds two new characters for that page each time the menu opens, through the
//! same routine as all others (recorded in 1.6.1). Lucia's copy is built from Mandy's model
//! instead, in Mandy's own look. Lucia herself, whom the save keeps, is never touched, and
//! Mandy's model isn't told to be Lucia: that is what would put Mandy in the saves.
//!
//! Adapted from src/wears.rs of Mandy's ReLove (GPL-3.0-or-later,
//! github.com/Chaneklaus/Mandys-ReLove; credits in NOTICE.txt): the method, the addresses
//! BUILD, DRESS, MODELS, MODEL_EACH, MODEL_USED, MAP_COUNT, MAP, PLAYER, DEFAULT_LOOK and
//! JUST_BUILT, the first bytes of BUILD and DRESS, the offsets KEY, FILED, MODEL, BUCKET and those in
//! `lookup`, NO_MODEL, and the functions `record` and `lookup`, which follow its `record_of`
//! and `lookup`. Changed 2026-12-28: only copies made for that page are swapped, and the files
//! are asked for without waiting (ASK, ASKER, ASKER_DONE, IS_IN, CAME_TO are not from there).

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

#[cfg(windows)]
use crate::host::{log, read};
#[cfg(not(windows))]
fn log(_: &str) {}
#[cfg(not(windows))]
fn read(_: usize, _: usize) -> Option<Vec<u8>> {
    None
}

/// Builds a character: its model's number, then its looks.
const BUILD: usize = 0x00dc_3fb0;
const BUILD_STARTS: [u8; 14] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x60];
/// Dresses one that is there: the character, then its looks.
const DRESS: usize = 0x0277_8520;
const DRESS_STARTS: [u8; 19] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xec, 0x08, 0x01, 0, 0];

const MODELS: usize = 0x076d_5c98;
const MODEL_EACH: usize = 0x076d_5ca0;
const MODEL_USED: usize = 0x076d_5cc0;
/// In a model's record.
const KEY: usize = 0x60;
/// What its looks are filed under.
const FILED: usize = 0x21c;
/// In a character.
const MODEL: usize = 0x20;

const NO_MODEL: u32 = 0x3f_ffff;
/// The models by their keys: how many buckets, and the buckets.
const MAP_COUNT: usize = 0x076d_5cd4;
const MAP: usize = 0x076d_5cd8;
const BUCKET: usize = 0x58;
const PLAYER: usize = 0x0ab5_6e38;
/// Writes a model's look of a number: (16 bytes, the model's number, which).
const DEFAULT_LOOK: usize = 0x05b5_6080;
/// Where the dress of a character just built returns to.
const JUST_BUILT: usize = 0x006e_853a;
/// The game's request for a model in a look, taken apart. The whole of it (5bafa20, which
/// Mandy's ReLove calls) then WAITS for the files in a loop of its own (1c82b20), whatever
/// else is loading. From our script during a load that ran into the loader's "in use" check
/// (int3 at 9d9c1f) and left the loader switched to waiting for good: the black screen of
/// 1.7.0. We only ask, and look twice a second whether they are in. (All read in the running
/// game's code: 2026-12-28.)
const ASK: usize = 0x007a_0f90;
const ASK_STARTS: [u8; 12] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53];
/// Who asks, noted for the files asked for meanwhile, and that note's end.
const ASKER: usize = 0x0596_3500;
const ASKER_DONE: usize = 0x0596_3510;
/// Whether what was asked for is in, and the look it came to.
const IS_IN: usize = 0x051e_7ff0;
const CAME_TO: usize = 0x05ba_fb50;

const LUCIA: u64 = 0x6b13_b6b4_3f95_9856;
const MANDY: u64 = 0x9546_0bfd_b390_7738;

static BASE: AtomicUsize = AtomicUsize::new(0);
static BUILD_ON: AtomicUsize = AtomicUsize::new(0);
static DRESS_ON: AtomicUsize = AtomicUsize::new(0);
/// Mandy's model (its number, 0: not ready), its record, and our copy of Mandy's look.
static NUMBER: AtomicUsize = AtomicUsize::new(0);
static MANDYS: AtomicUsize = AtomicUsize::new(0);
static LOOK: AtomicUsize = AtomicUsize::new(0);
/// Lucia herself was seen in the world: until then a Lucia being built is a copy.
static HERE_UNTIL: AtomicU64 = AtomicU64::new(0);
/// The player's character then.
static HIM: AtomicU64 = AtomicU64::new(0);
static SWAPS: AtomicUsize = AtomicUsize::new(0);
static COPIES: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
static NEXT: AtomicUsize = AtomicUsize::new(0);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

fn now() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn u32_at(at: usize) -> Option<u32> {
    read(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn u64_at(at: usize) -> Option<u64> {
    read(at, 8).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes)
}

fn record(number: u32) -> Option<usize> {
    let base = BASE.load(Ordering::Acquire);
    let used = u64_at(base + MODEL_USED)? as usize;
    if read(used + (number >> 3) as usize, 1)?[0] >> (number & 7) & 1 == 0 {
        return None;
    }
    let at = u64_at(base + MODELS)? as usize + number as usize * u32_at(base + MODEL_EACH)? as usize;
    u64_at(at).map(|r| r as usize).filter(|r| *r > 0x1_0000)
}

/// The player's character, as the game has it.
fn him() -> u64 {
    u64_at(BASE.load(Ordering::Acquire) + PLAYER).unwrap_or(0)
}

/// The number of the model with this key.
fn lookup(key: u64) -> Option<u32> {
    let base = BASE.load(Ordering::Acquire);
    let count = u64::from(u32_at(base + MAP_COUNT)?);
    if count == 0 {
        return None;
    }
    let bucket = base + MAP + (key % count) as usize * BUCKET;
    let entries = (u32_at(bucket + 4)? as usize).min(1 << 16);
    let keys = read(u64_at(bucket + 8)? as usize, entries * 8)?;
    let i = keys.chunks_exact(8).position(|k| k == key.to_le_bytes())?;
    u32_at(u64_at(bucket + 0x18)? as usize + i * 4).map(|n| n & NO_MODEL).filter(|n| *n != 0 && *n != NO_MODEL)
}

/// What the script does for it, twice a second while Jason is played outside a mission.
#[cfg(windows)]
#[derive(Default)]
pub struct Mandy {
    /// Since when the screen is lit, in play.
    quiet: Option<Instant>,
    last: Option<Instant>,
    /// What the game notes for our request; for good, as it may be written to later.
    asked: Option<&'static mut [u64; 8]>,
    times: u32,
    waited: u32,
    swaps: usize,
}

/// So long after the screen is lit the files are asked for.
#[cfg(windows)]
const QUIET: std::time::Duration = std::time::Duration::from_millis(400);

#[cfg(windows)]
impl Mandy {
    /// Until the next turn no copy is swapped.
    pub fn off(&self) {
        HERE_UNTIL.store(0, Ordering::Release);
    }

    /// `here`: Lucia herself is there, and the screen is lit.
    pub fn turn(&mut self, on: bool, here: bool) {
        let both = BUILD_ON.load(Ordering::Acquire) != 0 && DRESS_ON.load(Ordering::Acquire) != 0;
        if !on || !here || !both {
            HERE_UNTIL.store(0, Ordering::Release);
            // (A load is dark for seconds while the scripts run. The menu isn't: they stand
            // still in it, so it doesn't start the wait again.)
            self.quiet = None;
            return;
        }
        // A gap: the menu was open, or a load. After a load what was asked for may be gone, or
        // its place in the game's list may be another's: then all of it anew.
        if self.last.is_none_or(|l| l.elapsed().as_secs() >= 4) && !self.still_ours() {
            NUMBER.store(0, Ordering::Release);
            self.asked = None;
        }
        self.last = Some(Instant::now());
        if self.quiet.get_or_insert_with(Instant::now).elapsed() < QUIET {
            return;
        }
        if self.files() {
            HIM.store(him(), Ordering::Relaxed);
            HERE_UNTIL.store(now() + 1500, Ordering::Release);
        }
        let swaps = SWAPS.load(Ordering::Relaxed);
        if swaps != self.swaps {
            self.swaps = swaps;
            log(&format!("MANDY took Lucia's place in a copy, {swaps} times so far"));
        }
    }

    /// Whether our request, once done, still stands for the same look, with its files in.
    fn still_ours(&mut self) -> bool {
        let look = LOOK.load(Ordering::Acquire);
        let Some(out) = &mut self.asked else { return false };
        if NUMBER.load(Ordering::Acquire) == 0 || look == 0 {
            return false;
        }
        let p: *mut u8 = out.as_mut_ptr().cast();
        is_in(p) && read(look, 8).is_some_and(|l| l == came_to(p).0[..8])
    }

    /// Whether Mandy's model and look are in; asks for them once a load.
    fn files(&mut self) -> bool {
        let base = BASE.load(Ordering::Acquire);
        let Some(out) = &mut self.asked else {
            if self.times < MOST {
                self.times += 1;
                self.waited = 0;
                self.asked = ask(base, self.times);
                if self.asked.is_none() {
                    self.times = MOST;
                }
            }
            return false;
        };
        let p: *mut u8 = out.as_mut_ptr().cast();
        if !is_in(p) {
            if NUMBER.swap(0, Ordering::AcqRel) != 0 {
                log("MANDY the files went again: Lucia is back on the page");
            }
            self.waited += 1;
            if self.waited == 60 {
                log("MANDY the files haven't come in 30 s: Lucia stays on the page for now");
            }
            return false;
        }
        if NUMBER.load(Ordering::Acquire) == 0 {
            let number = (out[0] >> 32) as u32;
            let Some(r) = record(number) else { return false };
            let look = Box::leak(Box::new(came_to(p)));
            let came = look.0;
            if came[..4] == [0; 4] || came[8] & 0xf == 0 {
                // The game made none of it: the look that was asked for.
                look.0[..8].copy_from_slice(&out[1].to_le_bytes());
                look.0[8..12].copy_from_slice(&(out[2] as u32).to_le_bytes());
            }
            log(&format!("MANDY ready for the page after {} s: look {:02x?} (came to {came:02x?})", self.waited / 2, look.0));
            LOOK.store(look.0.as_ptr() as usize, Ordering::Release);
            MANDYS.store(r, Ordering::Release);
            NUMBER.store(number as usize, Ordering::Release);
        }
        true
    }
}

/// Whether the files of a request are in. The game's number for it is in its first 14 bits.
#[cfg(windows)]
fn is_in(request: *mut u8) -> bool {
    // SAFETY: a request of ours, which the game filled; the game's own check of it.
    unsafe {
        let f: extern "win64" fn(*mut u8) -> u8 = std::mem::transmute(BASE.load(Ordering::Acquire) + IS_IN);
        *request.cast::<u16>() & 0x3fff != 0 && f(request) != 0
    }
}

/// The look a request came to.
#[cfg(windows)]
fn came_to(request: *mut u8) -> Look {
    let mut look = Look([0; 16]);
    // SAFETY: as above, with a place for its 16 bytes.
    unsafe {
        let f: extern "win64" fn(*mut u8, *mut u8) = std::mem::transmute(BASE.load(Ordering::Acquire) + CAME_TO);
        f(request, look.0.as_mut_ptr());
    }
    look
}

/// So often it is asked for in one run of the game.
#[cfg(windows)]
const MOST: u32 = 30;

/// Mandy is there for the page's next figure: the names go with it.
#[cfg(windows)]
pub fn ready() -> bool {
    NUMBER.load(Ordering::Acquire) != 0
}

/// Asks the game for Mandy's model in Mandy's own look, and doesn't wait. Back: what the
/// game notes for it.
#[cfg(windows)]
fn ask(base: usize, times: u32) -> Option<&'static mut [u64; 8]> {
    let Some((number, r)) = lookup(MANDY).and_then(|n| Some((n, record(n)?))).filter(|f| u64_at(f.1 + KEY) == Some(MANDY)) else {
        log("MANDY the game has no such model: Lucia stays on the page");
        return None;
    };
    let mut look = Look([0; 16]);
    // SAFETY: the game's own routine, with a place for its 16 bytes; the build was checked by
    // the first bytes of the two routines looked on at.
    unsafe {
        let f: extern "win64" fn(*mut u8, u32, u32) = std::mem::transmute(base + DEFAULT_LOOK);
        f(look.0.as_mut_ptr(), number, 0);
    }
    let filed = u32::from_le_bytes([look.0[4], look.0[5], look.0[6], look.0[7]]);
    if filed == 0 || u32_at(r + FILED) != Some(filed) || read(base + ASK, ASK_STARTS.len()).as_deref() != Some(&ASK_STARTS[..]) {
        log(&format!("MANDY model {number}: no look of its own ({:02x?}), or other code: Lucia stays on the page", look.0));
        return None;
    }
    log(&format!("MANDY model {number}, look {:02x?}: asking (time {times})", look.0));
    let out: &'static mut [u64; 8] = Box::leak(Box::new(request(number, look.0)));
    let (from, none, nothing) = (number, 0u32, Look([0; 16]));
    // SAFETY: the calls the game's own routine makes here, with the same arguments, without
    // the wait after them; all of ours lasts through them, `out` for good.
    unsafe {
        let asker: extern "win64" fn(u16) = std::mem::transmute(base + ASKER);
        let done: extern "win64" fn() = std::mem::transmute(base + ASKER_DONE);
        let f: extern "win64" fn(*mut u8, *const u32, *const u8, *const u32, u8, u8, u8, *const u8) = std::mem::transmute(base + ASK);
        let p: *mut u8 = out.as_mut_ptr().cast();
        asker(0x1f);
        f(p, &from, p.add(8), &none, 1, 1, 1, nothing.0.as_ptr());
        done();
    }
    log(&format!("MANDY asked: {:04x}", out[0] & 0xffff));
    Some(out)
}

/// A request as the game's routine (5bafa20) fills it: no number of its own yet, the model's
/// number at 4, the look at 8 with its byte 10 set to 1, and 1 at 0x15.
fn request(number: u32, look: [u8; 16]) -> [u64; 8] {
    let mut b = [0u8; 64];
    b[4..8].copy_from_slice(&number.to_le_bytes());
    b[8..20].copy_from_slice(&look[..12]);
    b[0x12] = 1;
    b[0x15] = 1;
    let mut out = [0u64; 8];
    for (to, from) in out.iter_mut().zip(b.chunks_exact(8)) {
        *to = u64::from_le_bytes(from.try_into().unwrap_or_default());
    }
    out
}

extern "win64" fn built(cells: *mut u64) {
    // SAFETY: what the entry below saved: rcx, rdx, r8, r9, and then the stack as it was.
    let (model, looks) = unsafe { (*cells as u32 & NO_MODEL, *cells.add(1) as usize) };
    let Some(r) = record(model) else { return };
    let copy = is_copy(now(), HERE_UNTIL.load(Ordering::Acquire), HIM.load(Ordering::Relaxed), him());
    if !copy || u64_at(r + KEY) != Some(LUCIA) {
        return;
    }
    // Copies come in the clothes she wears now, put together (kind 3); she herself is first
    // built in a look of her model's (kind 4). Seen so in every log.
    if read(looks + 8, 1).is_none_or(|k| k[0] & 0xf != 3) {
        return;
    }
    let (number, look) = (NUMBER.load(Ordering::Acquire), LOOK.load(Ordering::Acquire));
    if number == 0 || look == 0 || record(number as u32) != Some(MANDYS.load(Ordering::Relaxed)) {
        return;
    }
    // SAFETY: as above; the routine takes its model's number and looks from there. The look is
    // ours and stays for good.
    unsafe {
        *cells = *cells & !u64::from(NO_MODEL) | number as u64;
        *cells.add(1) = look as u64;
    }
    SWAPS.fetch_add(1, Ordering::Relaxed);
}

#[repr(align(16))]
struct Look([u8; 16]);

/// Whether a Lucia built now is a copy: she herself is there already, beside the same player.
pub fn is_copy(now: u64, here_until: u64, him_then: u64, him_now: u64) -> bool {
    now < here_until && him_then != 0 && him_then == him_now
}

/// Whether a dress of one of our copies is Lucia's and gives way to Mandy's look.
pub fn hers(of: u32, look: u32) -> bool {
    of != 0 && look != 0 && of != look
}

extern "win64" fn dressed(cells: *mut u64) {
    // SAFETY: as above.
    let (person, looks) = unsafe { (*cells, *cells.add(1) as usize) };
    if person > 0x1_0000
        && let Some(r) = u64_at(person as usize + MODEL).filter(|r| *r > 0x1_0000)
    {
        let look = LOOK.load(Ordering::Acquire);
        if look == 0 || r as usize != MANDYS.load(Ordering::Relaxed) {
            return;
        }
        // SAFETY: the stack's first word: where the call returns to.
        let fresh = unsafe { *stack(cells) } == (BASE.load(Ordering::Relaxed) + JUST_BUILT) as u64;
        if fresh {
            // One just built: ours, or another at an address that one of ours had.
            let ours = read(looks, 12).is_some_and(|l| read(look, 12) == Some(l));
            let known = COPIES.iter().position(|c| c.load(Ordering::Relaxed) == person);
            if ours && known.is_none() {
                COPIES[NEXT.fetch_add(1, Ordering::Relaxed) % COPIES.len()].store(person, Ordering::Relaxed);
            } else if !ours && let Some(i) = known {
                COPIES[i].store(0, Ordering::Relaxed);
            }
        } else if COPIES.iter().any(|c| c.load(Ordering::Relaxed) == person)
            && hers(u32_at(looks + 4).unwrap_or(0), u32_at(look + 4).unwrap_or(0))
        {
            // SAFETY: as in `built`.
            unsafe { *cells.add(1) = look as u64 };
        }
    }
}

/// Where the game's stack starts, over the words the entry saved.
fn stack(cells: *mut u64) -> *const u64 {
    cells.wrapping_add(SAVED)
}
/// rcx, rdx, r8, r9, rax, r10, r11, flags.
const SAVED: usize = 8;

macro_rules! entry {
    ($name:ident, $see:ident, $on:ident) => {
        /// Taken in place of the routine's first bytes: keeps all that a call hands over,
        /// lets us look, and goes on in the routine.
        #[unsafe(naked)]
        extern "win64" fn $name() {
            core::arch::naked_asm!(
                "pushfq",
                "push r11",
                "push r10",
                "push rax",
                "push r9",
                "push r8",
                "push rdx",
                "push rcx",
                "mov rcx, rsp",
                "push rbp",
                "mov rbp, rsp",
                "sub rsp, 0x80",
                "and rsp, -16",
                "movups [rsp + 0x20], xmm0",
                "movups [rsp + 0x30], xmm1",
                "movups [rsp + 0x40], xmm2",
                "movups [rsp + 0x50], xmm3",
                "movups [rsp + 0x60], xmm4",
                "movups [rsp + 0x70], xmm5",
                "call {see}",
                "movups xmm0, [rsp + 0x20]",
                "movups xmm1, [rsp + 0x30]",
                "movups xmm2, [rsp + 0x40]",
                "movups xmm3, [rsp + 0x50]",
                "movups xmm4, [rsp + 0x60]",
                "movups xmm5, [rsp + 0x70]",
                "mov rsp, rbp",
                "pop rbp",
                "pop rcx",
                "pop rdx",
                "pop r8",
                "pop r9",
                "pop rax",
                "pop r10",
                "pop r11",
                "popfq",
                "jmp qword ptr [rip + {original}]",
                see = sym $see,
                original = sym $on,
            )
        }
    };
}

entry!(build_entry, built, BUILD_ON);
entry!(dress_entry, dressed, DRESS_ON);

#[cfg(windows)]
/// Starts to look on; only in the build this was read in.
pub fn install(base: usize) {
    BASE.store(base, Ordering::Release);
    let all: [(&str, usize, &[u8], extern "win64" fn(), &AtomicUsize); 2] =
        [("build", BUILD, &BUILD_STARTS, build_entry, &BUILD_ON), ("dress", DRESS, &DRESS_STARTS, dress_entry, &DRESS_ON)];
    for (what, at, starts, entry, on) in all {
        if read(base + at, starts.len()).as_deref() != Some(starts) {
            log(&format!("MANDY {what}: the game's code is another one there: Lucia stays on the page"));
            continue;
        }
        // SAFETY: the start of a routine of the mapped game, its bytes checked; the entry
        // keeps every register and goes on in the routine.
        let done = unsafe { larp_loader::detour_found(base + at, base + at + 0x60, entry as usize, on) };
        if let Err(e) = done {
            log(&format!("MANDY {what}: not hooked ({e:?}): Lucia stays on the page"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "win64" fn sees(cells: *mut u64) {
        // SAFETY: the entry's own words.
        unsafe {
            SEEN.store(*cells + *cells.add(1) * 10, Ordering::Relaxed);
            if *cells == 100 {
                *cells = 200;
                *cells.add(1) = 300;
            }
            std::hint::black_box([1.5f64; 8]);
        }
    }
    static SEEN: AtomicU64 = AtomicU64::new(0);
    static TO: AtomicUsize = AtomicUsize::new(0);
    entry!(test_entry, sees, TO);

    extern "win64" fn real(a: u64, b: u64, x: f64, d: u64, e: u64, f: u64) -> u64 {
        a + b * 2 + x as u64 * 3 + d * 4 + e * 5 + f * 6
    }

    #[test]
    fn the_entry_hands_all_of_a_call_on() {
        TO.store(real as *const () as usize, Ordering::Relaxed);
        // SAFETY: the entry goes on in `real`, whose signature this is.
        let f: extern "win64" fn(u64, u64, f64, u64, u64, u64) -> u64 = unsafe { std::mem::transmute(test_entry as *const ()) };
        assert_eq!(f(1, 2, 7.0, 4, 5, 6), real(1, 2, 7.0, 4, 5, 6));
        assert_eq!(SEEN.load(Ordering::Relaxed), 21);
        assert_eq!(f(100, 2, 7.0, 4, 5, 6), real(200, 300, 7.0, 4, 5, 6));
    }

    #[test]
    fn only_a_copy_of_her_is_swapped() {
        assert!(is_copy(1000, 2000, 7, 7));
        assert!(!is_copy(2000, 2000, 7, 7), "she wasn't seen lately: a load, it may be herself");
        assert!(!is_copy(1000, 2000, 7, 8) && !is_copy(1000, 2000, 0, 0));
        assert!(hers(1, 2) && !hers(2, 2) && !hers(0, 2));
    }

    #[test]
    fn a_request_is_as_the_game_fills_it() {
        let mut look = [0u8; 16];
        look[..12].copy_from_slice(&[0x6b, 0x50, 0xe7, 0xef, 0xff, 0xcd, 0xc0, 0xd7, 4, 4, 3, 0xff]);
        let r = request(3853, look);
        assert_eq!(r[0], 3853 << 32);
        assert_eq!(r[1], 0xd7c0_cdff_efe7_506b);
        assert_eq!(r[2], 0x0000_0100_ff01_0404);
        assert_eq!(r[3..], [0; 5]);
    }
}
