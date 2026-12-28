//! (From Chapter 1 Forever; here it acts while the story rests, for Jason and
//! Lucia alike.) After a load he stands where he was when that save was made. Each time the game writes a save this mod notes the clock of the
//! game and the place. At a load the clock says which save it is. The move is
//! made with the screen black, so nothing of it is seen.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How far the clocks of a save and of a load may differ (seconds of the
/// game's time; ten of them are a third of a second).
const SAME_CLOCK: u64 = 300;
/// A load comes about ten seconds of the game's time after its save.
const CLOSE_CLOCK: u64 = 60;
const NEAR: f32 = 30.0;
/// Nearer than that to his saved place he is left where the game starts him. It starts him
/// in a little scene of its own (leaning on a railing), which ends by itself once the player
/// moves. After a load at which he was taken out of it for a few metres his phone didn't come
/// (that this was the cause is likely, not proven).
pub fn stays(off: f32) -> bool {
    off <= NEAR
}
/// Not a step taken: the game itself shifts him by half a metre.
const STILL: f32 = 3.0;
/// How long after a failed move it is tried again, each once.
const AGAIN: [u64; 2] = [5, 20];
const KEEP: usize = 300;
/// Where the saves are not found, a place is noted every ten seconds instead.
const KEEP_TRAIL: usize = 6000;
const TRAIL_SECS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub clock: u64,
    /// He may be put there. Not when a mission ran, or his place was not known.
    pub go: bool,
    pub at: [f32; 3],
    /// Radians, as the game has it.
    pub heading: f32,
    /// The save it was noted for and when that was written (ms since 1970):
    /// which save it is, whatever the game's clock says after a night's sleep.
    pub slot: u32,
    pub written: u64,
}

/// Not known which save.
pub const NO_SLOT: u32 = u32::MAX;

/// `SARC0015` or `SARC0015~f3ad` -> 15.
pub fn slot_of(name: &str) -> u32 {
    let digits: String = name.strip_prefix("SARC").unwrap_or("").chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(NO_SLOT)
}

pub fn write(list: &[Spot]) -> String {
    list.iter().map(|s| format!("{} {} {:.3} {:.3} {:.3} {:.4} {} {}\n", s.clock, u8::from(s.go), s.at[0], s.at[1], s.at[2], s.heading, s.slot as i32, s.written)).collect()
}

pub fn read(text: &str) -> Vec<Spot> {
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split_whitespace().collect();
            let f = |i: usize| p.get(i)?.parse::<f32>().ok().filter(|v| v.is_finite());
            Some(Spot { clock: p.first()?.parse().ok()?, go: *p.get(1)? == "1", at: [f(2)?, f(3)?, f(4)?], heading: f(5)?,
                // Older lists end here.
                slot: p.get(6).and_then(|v| v.parse::<i32>().ok()).map_or(NO_SLOT, |v| v as u32),
                written: p.get(7).and_then(|v| v.parse().ok()).unwrap_or(0),
            })
        })
        .collect()
}

pub fn add(list: &mut Vec<Spot>, s: Spot, keep: usize) {
    list.push(s);
    if list.len() > keep {
        list.drain(..list.len() - keep);
    }
}

/// The save a clock belongs to. Every new game begins on the same day, so an
/// earlier playthrough can have a place for the same hour: the newest one that is
/// close in time goes first, else the nearest.
pub fn find(list: &[Spot], clock: u64) -> Option<Spot> {
    if let Some(s) = list.iter().rev().find(|s| s.clock.abs_diff(clock) <= CLOSE_CLOCK) {
        return Some(*s);
    }
    list.iter().rev().filter(|s| s.clock.abs_diff(clock) <= SAME_CLOCK).min_by_key(|s| s.clock.abs_diff(clock)).copied()
}

/// What to note after a move that failed: as long as he stands where the game
/// left him (`home`), a save keeps the place he should have had.
pub fn keep(s: Spot, missed: Option<(Spot, [f32; 3])>) -> Spot {
    match missed {
        Some((t, home)) if far(s.at, home) < STILL => Spot { clock: s.clock, slot: s.slot, written: s.written, ..t },
        _ => s,
    }
}

/// The place noted for exactly this file of this save.
pub fn exact(list: &[Spot], slot: u32, written: u64) -> Option<Spot> {
    list.iter().rev().find(|s| slot != NO_SLOT && written != 0 && s.slot == slot && s.written == written).copied()
}

pub fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// One look at him: when, his place, whether outdoors and outside missions.
#[derive(Clone, Copy)]
pub struct Look {
    pub when: SystemTime,
    pub spot: Spot,
    pub outside: bool,
}

/// Where to put him for a save made indoors: two metres back from the last place
/// he had outdoors, on his own way in. At the door itself he would stand in it.
pub fn doorstep(outs: &[Spot]) -> Option<Spot> {
    let door = *outs.last()?;
    let back = outs.iter().rev().map(|s| (s, far(s.at, door.at))).find(|(_, d)| *d >= 2.0);
    Some(back.filter(|(_, d)| *d < 15.0).map_or(door, |(s, _)| *s))
}

/// The height to put him at. His place is his middle, a metre over the ground; in a
/// car it was noted lower, and he would stand in the road to his knees.
pub fn height(at: f32, ground: Option<f32>) -> f32 {
    ground.map_or(at, |g| at.max(g + 1.0)) + 0.05
}

/// What to note for a save written at `when`. Indoors it is the last place he
/// had outdoors: a shop may be shut, and a home's rooms not there yet.
pub fn note(looks: &[Look], last_out: Option<Spot>, when: SystemTime) -> Option<Spot> {
    let then = when.checked_sub(Duration::from_millis(500))?;
    let l = looks.iter().rev().find(|l| l.when <= then).or(looks.first())?;
    let s = l.spot;
    if !s.go || l.outside {
        return Some(s);
    }
    Some(match last_out {
        Some(o) => Spot { clock: s.clock, go: true, ..o },
        None => Spot { go: false, ..s },
    })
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
    all.dedup();
    all
}

/// Further from him than this the picture is not of him at all (the game's start
/// showed one 7334 m off, 2026-12-25 23:53).
const LOST: f32 = 300.0;
/// A script that turned its cameras on this lately (ms) is still at it.
const AT_IT: u64 = 2000;

/// Whether the scripts' cameras are kept off now: `off` is when that began or
/// when one was last kept off (0: never), so it lasts as long as a script goes on trying.
pub fn kept_off(off: u64, now: u64) -> bool {
    off != 0 && now.saturating_sub(off) < AT_IT
}

#[derive(Debug, PartialEq)]
pub enum Act {
    Nothing,
    /// The picture is far off: back to him. The first time since it was with him or not.
    Fetch(bool),
    /// It is with him again, after so many ms.
    Back(u64),
    /// It stayed with him long enough.
    Done,
    /// Nothing helps.
    GiveUp,
}

/// The picture after the light: looked at until it stayed with him for half a minute.
pub struct Picture {
    /// Since when it is with him.
    good: u64,
    /// Since when it is not, when it was last fetched, how often.
    lost: Option<(u64, u64, u32)>,
}

impl Picture {
    pub fn new(now: u64) -> Self {
        Picture { good: now, lost: None }
    }
    /// One look. `switching`: the game itself flies from one player to the other.
    pub fn look(&mut self, now: u64, off: f32, switching: bool, kept: bool) -> Act {
        if switching {
            (self.good, self.lost) = (now, None);
            return Act::Nothing;
        }
        if off <= LOST {
            if let Some((since, ..)) = self.lost.take() {
                self.good = now;
                return Act::Back(now.saturating_sub(since));
            }
            return if !kept && now.saturating_sub(self.good) > 30_000 { Act::Done } else { Act::Nothing };
        }
        let Some((since, asked, times)) = self.lost else {
            self.lost = Some((now, now, 1));
            return Act::Fetch(true);
        };
        if now.saturating_sub(asked) < 500 {
            return Act::Nothing;
        }
        if times >= 40 {
            return Act::GiveUp;
        }
        self.lost = Some((since, now, times + 1));
        Act::Fetch(false)
    }
}

#[cfg(windows)]
pub use game::{cameras, follow, hides, moves, script, send};

#[cfg(windows)]
mod game {
    use super::*;
    use crate::host::{Natives, answers, log, player};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
    use std::time::Instant;

    const COORDS: usize = 0x3c0_9d00;
    const HEADING: usize = 0x3c0_9ed0;
    const SET_HEADING: usize = 0x3c1_3b80;
    const SET_COORDS: usize = 0x3c1_36d0;
    /// The one VC Network moves the player with (nine cells).
    const SET_COORDS_9: usize = 0x3c1_3760;
    const FREEZE: usize = 0x3c0_8a00;
    const CLEAR_TASKS: usize = 0x44b_d5c0;
    const INTERIOR: usize = 0x3e8_5e00;
    const CLOCK: usize = 0x3cd_3220;
    const FADE_OUT: usize = 0x3cd_38f0;
    const FADE_REVOKE: usize = 0x3cd_6350;
    const FADED_OUT: usize = 0x3cd_4910;
    const COLLISION_AT: usize = 0x446_9e80;
    const SCENE: usize = 0x446_0840;
    const SCENE_LOADED: usize = 0x445_fa60;
    const SCENE_STOP: usize = 0x446_08b0;
    const ATTACHED: usize = 0x3c0_dc90;
    const DETACH: usize = 0x3c0_71e0;
    const NO_COLLISION: usize = 0x3c0_9ca0;
    const COLLISION: usize = 0x3c1_34d0;
    const VISIBLE: usize = 0x3c1_4f80;
    const CAMERA: usize = 0x3cd_0020;
    const RENDER_CAMS: usize = 0x3cd_5ee0;
    const VIEW: usize = 0x3cd_2f10;
    /// The view is with him when it is nearer than this.
    const WITH_HIM: f32 = 15.0;
    const POSE: usize = 0x445_fc30;
    /// Black for at least so long once he is there: the game says the place is
    /// loaded before its fine textures are (2026-12-25, lit after 2.5 s: ugly).
    const SHARP: Duration = Duration::from_secs(5);
    const SHARP_MOST: Duration = Duration::from_secs(12);
    const IN_VEHICLE: usize = 0x4bf_5e90;
    const SWITCHING: usize = 0x445_fe00;
    /// VI_GET_PLAYER_CHARACTER_HASH (0): player_lucia, or Jason's 072b3ff4.
    const WHO: usize = 0x450_0a90;
    const FOCUS: usize = 0x446_a220;
    const FOCUS_END: usize = 0x445_c750;
    const GROUND: usize = 0x3e8_5910;
    const FADE: &str = "theworldisyours_spot";

    static SPOTS: Mutex<(Option<PathBuf>, Vec<Spot>)> = Mutex::new((None, Vec::new()));
    /// What the thread needs to note a save by itself: in bed and in menus the
    /// script may stand still, and 2026-12-25 two saves went unnoted that way.
    struct Book {
        looks: Vec<Look>,
        last_out: Option<Spot>,
        missed: Option<(Spot, [f32; 3])>,
    }
    static BOOK: Mutex<Book> = Mutex::new(Book { looks: Vec::new(), last_out: None, missed: None });
    static ROOTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    /// A place looked at longer ago than this is not trusted.
    const OLD: Duration = Duration::from_secs(300);

    /// A script turns its cameras on: not while he is at his saved place and the
    /// game's start still shows its own. True: to be turned off instead.
    pub fn cameras(on: bool) -> bool {
        if OURS.load(Ordering::Relaxed) || !on {
            return false;
        }
        // The picture was fetched back to him: not taken away again by the script
        // that goes on turning its cameras on.
        if CAMS_OFF.load(Ordering::Relaxed) != 0 {
            let now = ms(SystemTime::now());
            if kept_off(CAMS_OFF.load(Ordering::Relaxed), now) {
                CAMS_OFF.store(now, Ordering::Relaxed);
                CAMS_KEPT.fetch_add(1, Ordering::Relaxed);
                return true;
            }
        }
        if !WATCH.load(Ordering::Relaxed) {
            let now = ms(SystemTime::now());
            if now.saturating_sub(EARLY[1].swap(now, Ordering::Relaxed)) > 5000 {
                EARLY[0].store(now, Ordering::Relaxed);
                EARLY[2].store(0, Ordering::Relaxed);
            }
            EARLY[2].fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let stop = placed();
        tell(2, || format!("SPOT a script turns the scripts' cameras on{}", if stop { ": kept off" } else { "" }));
        stop
    }

    /// A script hides an entity. True: it is him, at his saved place: he is shown.
    pub fn hides(ped: [u64; 2], on: bool) -> bool {
        if on || !WATCH.load(Ordering::Relaxed) || ped == [0, 0] || ped != [PED[0].load(Ordering::Relaxed), PED[1].load(Ordering::Relaxed)] {
            return false;
        }
        let stop = placed();
        tell(3, || format!("SPOT the game hides him{}", if stop { ": kept in sight" } else { "" }));
        stop
    }

    /// The file of the save the game read last, by its number and time.
    fn read_last(before: u32) -> Option<(u32, u64)> {
        let (n, slot) = crate::saves::last();
        if n == before || slot == NO_SLOT {
            return None;
        }
        let roots = ROOTS.lock().ok()?.clone();
        written(&roots).into_iter().find(|w| w.0 == slot).map(|w| (slot, ms(w.1)))
    }

    fn note_save(slot: u32, when: SystemTime) {
        let Ok(b) = BOOK.lock() else { return };
        let Some(s) = note(&b.looks, b.last_out, when) else {
            log(&format!("SPOT save {slot} was written, but he was not seen before it"));
            return;
        };
        let mut s = keep(s, b.missed);
        let age = b.looks.last().and_then(|l| when.duration_since(l.when).ok()).unwrap_or_default();
        drop(b);
        s.go &= age < OLD;
        (s.slot, s.written) = (slot, ms(when));
        if let Ok(mut m) = SPOTS.lock() {
            let keep = m.1.len().max(KEEP);
            add(&mut m.1, s, keep);
            let done = m.0.as_ref().is_some_and(|f| std::fs::write(f, write(&m.1)).is_ok());
            log(&format!("SPOT save {slot} was written: {s:?}, seen {:.1} s before, noted {done}", age.as_secs_f32()));
        }
    }
    /// The folder of the saves is known (a player may have put it anywhere).
    static FOLDER: AtomicBool = AtomicBool::new(false);

    /// A load is being watched: the game's own moves of him are looked at.
    static WATCH: AtomicBool = AtomicBool::new(false);
    /// This mod is making the move itself.
    static OURS: AtomicBool = AtomicBool::new(false);
    /// How often each of the game's calls was seen in this load: only the first are told.
    static TOLD: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
    /// When the game's start script last did something with him (ms since 1970).
    static HELD_AT: AtomicU64 = AtomicU64::new(0);
    /// The scripts' cameras turned on before a load was noticed: first, last, how often.
    static EARLY: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    /// Since when the scripts' cameras are kept off, or when one last was (`kept_off`),
    /// and how often one was in this load.
    static CAMS_OFF: AtomicU64 = AtomicU64::new(0);
    static CAMS_KEPT: AtomicU32 = AtomicU32::new(0);
    fn tell(kind: usize, line: impl FnOnce() -> String) {
        if TOLD[kind].fetch_add(1, Ordering::Relaxed) < 3 {
            log(&line());
        }
    }
    /// The game's start script still has him: it holds him each frame until the
    /// player moves (seen 2026-12-25 22:54).
    fn held_now() -> bool {
        ms(SystemTime::now()).saturating_sub(HELD_AT.load(Ordering::Relaxed)) < 2000
    }
    /// Only the start script's own moves count for it, so no later scene's
    /// camera is ever kept off.
    fn placed() -> bool {
        held_now() && SWAP.try_lock().is_ok_and(|s| s.is_some())
    }
    static PED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    /// Where the game put him, and where he belongs, while a load is watched.
    static SWAP: Mutex<Option<([f32; 3], [f32; 3])>> = Mutex::new(None);

    /// A script's call that moves or attaches an entity, before the game gets it. While
    /// a load is watched, a move of the player to the game's own place is given
    /// the saved place. Outside a load it costs one look at a flag.
    ///
    /// # Safety
    /// `args` are the call's own cells, `argc` of them.
    pub unsafe fn moves(name: &str, places: bool, args: *mut u64, argc: i32) -> Option<[u64; 2]> {
        if !WATCH.load(Ordering::Relaxed) || OURS.load(Ordering::Relaxed) || args.is_null() || argc < 4 {
            return None;
        }
        // SAFETY: by contract.
        let c = unsafe { [*args, *args.add(1), *args.add(2), *args.add(3)] };
        if c[0] == 0 && c[1] == 0 || c[0] != PED[0].load(Ordering::Relaxed) || c[1] != PED[1].load(Ordering::Relaxed) {
            return None;
        }
        let to = [f32::from_bits(c[2] as u32), f32::from_bits((c[2] >> 32) as u32), f32::from_bits(c[3] as u32)];
        let swap = if places { SWAP.try_lock().ok().and_then(|s| *s).filter(|(home, _)| far(to, *home) < 5.0) } else { None };
        if places {
            tell(0, || format!("SPOT the game calls {name} on him, to {to:.1?}{}", if swap.is_some() { ": sent to the saved place" } else { "" }));
        } else {
            tell(1, || format!("SPOT the game calls {name} on him"));
        }
        if swap.is_some() {
            HELD_AT.store(ms(SystemTime::now()), Ordering::Relaxed);
        }
        let p = cell(swap?.1);
        // SAFETY: as above; put back by the caller after the call.
        unsafe {
            *args.add(2) = p[0];
            *args.add(3) = p[1];
        }
        Some([c[2], c[3]])
    }

    /// Watches the save folder on a thread of its own (the game is not held up).
    pub fn follow(dll: &Path) {
        let file = dll.with_file_name("TheWorldIsYours.spots.txt");
        if let Ok(mut s) = SPOTS.lock() {
            let list = std::fs::read_to_string(&file).map(|t| read(&t)).unwrap_or_default();
            let list = list[list.len().saturating_sub(KEEP_TRAIL)..].to_vec();
            if !list.is_empty() {
                let _ = std::fs::write(&file, write(&list));
            }
            *s = (Some(file), list);
        }
        let roots = roots(dll);
        if let Ok(mut r) = ROOTS.lock() {
            r.clone_from(&roots);
        }
        std::thread::spawn(move || {
            let mut last = written(&roots);
            FOLDER.store(!last.is_empty(), Ordering::Release);
            log(&format!("SPOT the saves are {}", if last.is_empty() { "not found yet" } else { "found" }));
            // Saves just written, and how often to look at each for its name in the menu.
            let mut fresh: Vec<(u32, u32)> = Vec::new();
            loop {
                std::thread::sleep(Duration::from_millis(500));
                fresh.retain_mut(|f| {
                    f.1 -= 1;
                    !crate::names::written(&roots, f.0) && f.1 > 0
                });
                let now = written(&roots);
                for &(slot, when) in &now {
                    if last.iter().any(|l| l.0 == slot && l.1 >= when) {
                        continue;
                    }
                    FOLDER.store(true, Ordering::Release);
                    note_save(slot, when);
                    fresh.push((slot, 6));
                }
                // A folder that can't be read for a moment is not a new save after it.
                if !now.is_empty() {
                    last = now;
                }
            }
        });
    }

    fn cell(v: [f32; 3]) -> [u64; 2] {
        [u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32, u64::from(v[2].to_bits())]
    }

    struct Him {
        image: usize,
        ped: [u64; 2],
    }

    // SAFETY (all of these): on ViceHook's script fiber, on the one game build
    // whose handlers these are, each with its own arguments.
    impl Him {
        fn call(&self, at: usize, args: &[u64]) -> [u64; 4] {
            unsafe { answers(self.image + at, args) }
        }
        fn place(&self) -> [f32; 3] {
            let r = self.call(COORDS, &[self.ped[0], self.ped[1], 0]);
            [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
        }
        fn yes(&self, at: usize, args: &[u64]) -> bool {
            self.call(at, args)[0] & 0xff != 0
        }
        /// Never while he is frozen, and not each frame: 2026-12-25 neither held.
        fn put(&self, at: [f32; 3], heading: f32, way: u32) {
            let p = cell(at);
            OURS.store(true, Ordering::Relaxed);
            self.freeze(false);
            // Something may hold him, as a scene he wakes up in.
            if self.yes(ATTACHED, &self.ped) {
                self.call(DETACH, &[self.ped[0], self.ped[1], 1, 1]);
            }
            if way >= 2 {
                self.call(CLEAR_TASKS, &[self.ped[0], self.ped[1], 0, 0]);
            }
            self.call(COLLISION_AT, &p);
            if way % 2 == 0 {
                self.call(SET_COORDS_9, &[self.ped[0], self.ped[1], p[0], p[1], 0, 0, 0, 0, 0]);
            } else {
                self.call(SET_COORDS, &[self.ped[0], self.ped[1], p[0], p[1], 0, 0, 0, 0]);
            }
            self.call(SET_HEADING, &[self.ped[0], self.ped[1], u64::from(heading.to_bits())]);
            OURS.store(false, Ordering::Relaxed);
        }
        /// The game has ground loaded under `at`.
        fn ground(&self, at: [f32; 3]) -> Option<f32> {
            let p = cell([at[0], at[1], at[2] + 1.0]);
            let (mut z, mut normal) = ([0u64; 4], [0u64; 4]);
            let found = self.yes(GROUND, &[p[0], p[1], z.as_mut_ptr() as u64, normal.as_mut_ptr() as u64]);
            // Written by the game through the pointer.
            let z = f32::from_bits(unsafe { std::ptr::read_volatile(z.as_ptr()) } as u32);
            (found && (at[2] - z).abs() < 3.0).then_some(z)
        }
        /// Where the picture is taken from.
        fn view(&self) -> [f32; 3] {
            let r = self.call(VIEW, &[]);
            [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
        }
        /// Back to the game's own camera behind him, and kept there.
        fn own_view(&self) {
            CAMS_OFF.store(ms(SystemTime::now()), Ordering::Relaxed);
            OURS.store(true, Ordering::Relaxed);
            self.call(RENDER_CAMS, &[0, 0, 0, 1, 0, 0]);
            OURS.store(false, Ordering::Relaxed);
            self.call(CAMERA, &[0, u64::from((-10f32).to_bits())]);
        }
        /// What may hold him, for the log.
        fn state(&self) -> String {
            let e = self.ped;
            format!(
                "attached {}, in a vehicle {}, no collision {}, switching {}",
                self.yes(ATTACHED, &e),
                self.yes(IN_VEHICLE, &[e[0], e[1], 0, 0, 0]),
                self.yes(NO_COLLISION, &e),
                self.yes(SWITCHING, &[])
            )
        }
        fn freeze(&self, on: bool) {
            self.call(FREEZE, &[self.ped[0], self.ped[1], u64::from(on)]);
        }
        fn dark(&self) {
            self.call(FADE_OUT, &[u64::from(crate::rules::hash(FADE)), 0, 0, 0, 0, 0, 0, 0]);
        }
        fn light(&self) {
            self.call(FADE_REVOKE, &[u64::from(crate::rules::hash(FADE)), 1000, 0]);
        }
    }

    /// Puts him at `to` in the open, with the screen black meanwhile. Not for a load.
    ///
    /// # Safety
    /// On ViceHook's script fiber; `image` is the build of `host::BUILD`.
    pub unsafe fn send(natives: &Natives, image: usize, wait: &dyn Fn(u32), to: ([f32; 3], f32)) {
        // SAFETY: by contract.
        let Some(ped) = (unsafe { player(natives) }) else { return };
        let mut him = Him { image, ped };
        // On foot only: a helicopter would fall from under him.
        if him.yes(IN_VEHICLE, &[ped[0], ped[1], 0, 0, 0]) {
            return;
        }
        him.dark();
        let began = Instant::now();
        while !him.yes(FADED_OUT, &[]) && began.elapsed() < Duration::from_millis(2500) {
            wait(0);
        }
        for way in 0..8 {
            // SAFETY: by contract.
            if let Some(ped) = unsafe { player(natives) } {
                him.ped = ped;
            }
            if far(him.place(), to.0) > STILL {
                him.put(to.0, to.1, way);
            }
            wait(400);
            if him.ground(to.0).is_some() && far(him.place(), to.0) <= STILL {
                break;
            }
        }
        him.light();
    }

    /// The move itself. `up` says whether the story and its scripts stand,
    /// `most` how long to try. Whether he stands there in the end.
    fn go(natives: &Natives, him: &mut Him, wait: &dyn Fn(u32), up: &dyn Fn() -> bool, s: &Spot, most: u64) -> bool {
        let began = Instant::now();
        let shown = !him.yes(FADED_OUT, &[]);
        him.dark();
        // Nothing of it is to be seen.
        while !him.yes(FADED_OUT, &[]) && began.elapsed() < Duration::from_millis(2500) {
            wait(0);
        }
        // SAFETY: on the script fiber.
        if let Some(ped) = unsafe { player(natives) } {
            him.ped = ped;
        }
        let from = him.place();
        if let Ok(mut w) = SWAP.lock() {
            *w = Some((from, s.at));
        }
        log(&format!("SPOT before the move: {}", him.state()));
        // The world is loaded around the saved place while he is still at the other.
        let p = cell(s.at);
        him.call(COLLISION_AT, &p);
        him.call(FOCUS, &[p[0], p[1], 0, 0]);
        let scene = him.yes(SCENE, &[p[0], p[1], u64::from(50f32.to_bits()), 0]);
        let (mut tries, mut last) = (0u32, None::<Instant>);
        let (mut loaded, mut ground, mut frozen) = (false, false, false);
        let mut there: Option<Instant> = None;
        let mut ok = false;
        while began.elapsed() < Duration::from_secs(25) {
            wait(0);
            // SAFETY: on the script fiber.
            let Some(ped) = (unsafe { player(natives) }) else { continue };
            him.ped = ped;
            PED[0].store(ped[0], Ordering::Relaxed);
            PED[1].store(ped[1], Ordering::Relaxed);
            loaded |= scene && him.yes(SCENE_LOADED, &[]);
            ground = ground || him.ground(s.at).is_some();
            let now = him.place();
            if far(now, s.at) > STILL {
                if there.take().is_some() {
                    log(&format!("SPOT {:.1} s: taken away again, to {now:.1?}", began.elapsed().as_secs_f32()));
                }
                frozen = false;
                if began.elapsed() > Duration::from_secs(most) {
                    break;
                }
                // One move, then the game has half a second to do what it does.
                if last.is_none_or(|l| l.elapsed() > Duration::from_millis(500)) {
                    last = Some(Instant::now());
                    him.put(s.at, s.heading, tries);
                    tries += 1;
                    if tries <= 40 {
                        log(&format!(
                            "SPOT {:.1} s: he was at {now:.1?}, move {tries} puts him at {:.1?} (story up {}, ground {ground}, {})",
                            began.elapsed().as_secs_f32(),
                            him.place(),
                            up(),
                            him.state()
                        ));
                    }
                }
                continue;
            }
            let since = *there.get_or_insert_with(Instant::now);
            // Held there while the ground is not loaded, once the game leaves him there.
            if !ground && !frozen && since.elapsed() > Duration::from_millis(300) {
                him.freeze(true);
                frozen = true;
            }
            let enough = ground && (loaded || !scene) || began.elapsed() > Duration::from_secs(12);
            if enough && up() && since.elapsed() > Duration::from_millis(1500) {
                ok = true;
                break;
            }
        }
        him.call(FOCUS_END, &[]);
        let mut again = scene;
        let mut now = him.place();
        // On time running out he may be there and frozen: the same last look at the ground.
        if ok || far(now, s.at) <= STILL {
            if scene {
                him.call(SCENE_STOP, &[]);
            }
            let stand = [s.at[0], s.at[1], height(s.at[2], him.ground(s.at))];
            if let Ok(mut w) = SWAP.lock() {
                *w = Some((from, stand));
            }
            // The game starts him in a pose of its own (sitting, leaning) that lasts
            // until the player moves: out of it now. The call without the
            // offset: the other one sets him a metre higher.
            him.put(stand, s.heading, 3);
            him.call(COLLISION, &[him.ped[0], him.ped[1], 1, 1, 0]);
            // He was not to be seen until the player moved.
            him.call(VISIBLE, &[him.ped[0], him.ped[1], 1]);
            // The game's start shows its own place until the player moves:
            // the picture has to be with him before the light.
            log(&format!("SPOT the picture is {:.0} m from him", far(him.view(), him.place())));
            him.own_view();
            let (mut with, mut asked) = (None::<Instant>, Instant::now());
            // The place once more, now with him and the camera there.
            again = him.yes(SCENE, &[p[0], p[1], u64::from(50f32.to_bits()), 0]);
            let there = Instant::now();
            let mut puts = 0;
            loop {
                wait(0);
                // SAFETY: on the script fiber.
                if let Some(ped) = unsafe { player(natives) } {
                    him.ped = ped;
                }
                let full = !again || him.yes(SCENE_LOADED, &[]);
                if far(him.view(), him.place()) < WITH_HIM {
                    with.get_or_insert_with(Instant::now);
                } else {
                    with = None;
                    if asked.elapsed() > Duration::from_millis(500) {
                        asked = Instant::now();
                        him.own_view();
                    }
                }
                // The fine textures come only once the picture is there.
                if there.elapsed() > SHARP_MOST || with.is_some_and(|w| w.elapsed() > SHARP) && full {
                    break;
                }
                // Taken away, or through the ground: once more, a few times.
                if far(him.place(), s.at) > STILL && puts < 3 && there.elapsed() > Duration::from_millis(700 * (puts + 1)) {
                    puts += 1;
                    log(&format!("SPOT {:.1} s: not there any more, at {:.1?}, put again", began.elapsed().as_secs_f32(), him.place()));
                    him.put(stand, s.heading, 3);
                }
            }
            now = him.place();
            ok = s.at[2] - now[2] <= STILL && far(now, s.at) <= 25.0;
        }
        if !ok {
            CAMS_OFF.store(0, Ordering::Relaxed);
            if let Ok(mut w) = SWAP.lock() {
                *w = None;
            }
            him.put(from, s.heading, 1);
            wait(500);
        }
        if again {
            him.call(SCENE_STOP, &[]);
        }
        log(&format!("SPOT before the light: the picture is {:.0} m from him, in a pose {}, {}", far(him.view(), him.place()), him.yes(POSE, &him.ped), him.state()));
        him.light();
        log(&format!(
            "SPOT from {from:.0?} to {:.1?}: {} (screen {} before, place loaded {loaded}, ground {ground}, put {tries} times, black for {:.1} s, stood at {now:.1?})",
            s.at,
            if ok { "he is where he was" } else { "it did not hold, left at the game's place" },
            if shown { "lit" } else { "black" },
            began.elapsed().as_secs_f32()
        ));
        ok
    }

    /// One run of ViceHook's fiber, never left. `wanted` is the setting,
    /// `free` no mission, `up` the story runs, `chapter` the story at rest, `there` any
    /// save past Chapter 1 (gone for a moment while another one loads).
    #[expect(clippy::too_many_arguments)]
    pub fn script(natives: &Natives, image: &dyn Fn() -> usize, wait: &dyn Fn(u32), wanted: &dyn Fn() -> bool, free: &dyn Fn() -> bool, up: &dyn Fn() -> bool, chapter: &dyn Fn() -> bool, there: &dyn Fn() -> bool) {
        let mut lead = 0;
        let mut him = Him { image: 0, ped: [0; 2] };
        let mut looks: Vec<Look> = Vec::new();
        let mut last_out: Option<Spot> = None;
        // The last ten seconds he had outdoors.
        let mut outs: Vec<Spot> = Vec::new();
        let mut looked = Instant::now();
        let mut loading = Instant::now();
        let publish = |looks: &[Look], last_out: Option<Spot>, missed: Option<(Spot, [f32; 3])>| {
            if let Ok(mut b) = BOOK.lock() {
                *b = Book { looks: looks.to_vec(), last_out, missed };
            }
        };
        // How many saves the game had read at the last load, and the file of this one.
        let mut reads = 0;
        let mut file: Option<(u32, u64)> = None;
        let mut turn = Instant::now();
        // When the light came back, and how often the picture was looked at since.
        let mut lit: Option<(Instant, usize)> = None;
        // The picture after a move that held, and where he stood when it was last fetched.
        let mut picture: Option<(Picture, [f32; 3])> = None;
        // The load: since when it is watched, how often he was moved, the last clock.
        let mut load: Option<Instant> = Some(Instant::now());
        let (mut fresh, mut moved, mut clock, mut gone) = (true, 0, 0u64, None::<Instant>);
        let mut target: Option<Spot> = None;
        let mut left = false;
        let mut early: Option<Instant> = None;
        // A move that failed: the place he should have, where he stands instead, since when, tries.
        let mut missed: Option<(Spot, [f32; 3], Instant, usize)> = None;
        let mut trail = Instant::now();
        // Where he was a frame ago: only a jump is the game's doing, he may drive off at once.
        let mut before: Option<[f32; 3]> = None;
        // Whether scripts' cameras are kept off, as last told.
        let mut holding = false;
        loop {
            wait(if load.is_some() { 0 } else { 100 });
            him.image = image();
            if him.image == 0 {
                continue;
            }
            let inside = chapter();
            left |= !there();
            // A save from before the story rests: when that begins later on, nothing is loaded.
            if inside || !up() {
                early = None;
            } else if early.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(5) {
                (left, fresh, reads) = (false, false, crate::saves::last().0);
            }
            let stood = turn.elapsed();
            turn = Instant::now();
            if stood > Duration::from_secs(5) {
                log(&format!("SPOT the scripts stood still for {:.0} s", stood.as_secs_f32()));
            }
            // SAFETY: on the script fiber.
            let ped = unsafe { player(natives) };
            let Some(ped) = ped else {
                gone = Some(Instant::now());
                CAMS_OFF.store(0, Ordering::Relaxed);
                continue;
            };
            let changed = ped != him.ped;
            him.ped = ped;
            PED[0].store(ped[0], Ordering::Relaxed);
            PED[1].store(ped[1], Ordering::Relaxed);
            if changed {
                gone = Some(Instant::now());
            }
            let (now, at) = (him.call(CLOCK, &[])[0] & 0xffff_ffff, him.place());
            if at[0] == 0.0 && at[1] == 0.0 {
                continue;
            }
            // Another save: the story's marks went and came back with it, or the
            // clock went back and he was gone for a moment.
            if inside && (fresh || left || now + 30 < clock && gone.is_some_and(|g| g.elapsed() < Duration::from_secs(20))) {
                (fresh, load, moved, target, before) = (false, Some(Instant::now()), 0, None, None);
                looks.clear();
                missed = None;
                if let Ok(mut w) = SWAP.lock() {
                    *w = None;
                }
                for t in &TOLD {
                    t.store(0, Ordering::Relaxed);
                }
                let first = ms(SystemTime::now()).saturating_sub(EARLY[0].load(Ordering::Relaxed));
                if first < 60_000 {
                    log(&format!("SPOT the scripts' cameras were on before the load was seen: {} times, first {:.1} s before", EARLY[2].load(Ordering::Relaxed), first as f32 / 1000.0));
                }
                WATCH.store(wanted() && inside, Ordering::Relaxed);
                left = false;
                loading = Instant::now();
                last_out = None;
                outs.clear();
                (lit, picture) = (None, None);
                CAMS_OFF.store(0, Ordering::Relaxed);
                CAMS_KEPT.store(0, Ordering::Relaxed);
                publish(&looks, None, None);
                file = read_last(reads);
                reads = crate::saves::last().0;
                log(&format!("SPOT a save was loaded: clock {now}, file {file:?}, he is at {at:.0?}"));
            }
            clock = now;
            let holds = CAMS_OFF.load(Ordering::Relaxed) != 0 && kept_off(CAMS_OFF.load(Ordering::Relaxed), ms(SystemTime::now()));
            if holds != std::mem::replace(&mut holding, holds) {
                log(if holds { "SPOT scripts' cameras are kept off from now" } else { "SPOT scripts' cameras are not kept off any more" });
            }
            if let Some((when, n)) = lit {
                match [1u64, 4, 10].get(n) {
                    Some(a) if when.elapsed() > Duration::from_secs(*a) => {
                        log(&format!("SPOT {a} s after the light: the picture is {:.0} m from him, he is at {at:.1?}", far(him.view(), at)));
                        lit = Some((when, n + 1));
                    }
                    Some(_) => {}
                    None => lit = None,
                }
            }
            // The switch has cameras of its own.
            if picture.is_some() && load.is_none() && him.yes(SWITCHING, &[]) {
                CAMS_OFF.store(0, Ordering::Relaxed);
                (picture, lit) = (None, None);
            }
            if let Some((p, stood)) = &mut picture {
                // He is on his way: a scene he comes to has its own cameras.
                if far(at, *stood) > 10.0 {
                    CAMS_OFF.store(0, Ordering::Relaxed);
                }
                let t = ms(SystemTime::now());
                let off = far(him.view(), at);
                let kept = kept_off(CAMS_OFF.load(Ordering::Relaxed), t);
                let times = CAMS_KEPT.load(Ordering::Relaxed);
                match p.look(t, off, him.yes(SWITCHING, &[]), kept) {
                    Act::Nothing => {}
                    Act::Fetch(first) => {
                        *stood = at;
                        him.own_view();
                        if first {
                            log(&format!("SPOT the picture went {off:.0} m from him: fetched back (scripts' cameras kept off {times} times so far)"));
                        }
                    }
                    Act::Back(after) => log(&format!("SPOT the picture is with him again, after {:.1} s", after as f32 / 1000.0)),
                    Act::Done => {
                        log(&format!("SPOT the picture stayed with him (scripts' cameras kept off {times} times)"));
                        picture = None;
                    }
                    Act::GiveUp => {
                        log(&format!("SPOT the picture is still {off:.0} m from him and can't be fetched back"));
                        CAMS_OFF.store(0, Ordering::Relaxed);
                        picture = None;
                    }
                }
            }
            if let Some(mut since) = load {
                // Counted from when the story runs: before that the game still loads.
                if !up() && loading.elapsed() < Duration::from_secs(120) {
                    since = Instant::now();
                    load = Some(since);
                }
                // He was put there, and the player changes to the other lead: that one
                // stands elsewhere and is not to be fetched to this one's place.
                if moved > 0 && him.yes(SWITCHING, &[]) {
                    log("SPOT the player changes to the other lead: the load is over");
                    (load, target, missed) = (None, None, None);
                    WATCH.store(false, Ordering::Relaxed);
                    if let Ok(mut w) = SWAP.lock() {
                        *w = None;
                    }
                    publish(&looks, last_out, None);
                    continue;
                }
                let mut jumped = changed || before.replace(at).is_none_or(|b| far(b, at) > 20.0);
                if since.elapsed() > Duration::from_secs(12) && !held_now() {
                    load = None;
                    WATCH.store(false, Ordering::Relaxed);
                    if target.is_none() {
                        log(&format!("SPOT left where the game put him: this save (clock {now}) was not made with this setting"));
                    }
                } else if wanted() && chapter() {
                    if target.is_none() {
                        target = SPOTS.lock().ok().and_then(|s| file.and_then(|(slot, w)| exact(&s.1, slot, w)).or_else(|| find(&s.1, now)));
                        if let Some(t) = target {
                            jumped = true;
                            let off = far(at, t.at);
                            log(&format!("SPOT this save is known: {t:?}, he is {off:.0} m off{}", if stays(off) { ": near enough, he stays where the game starts him" } else { "" }));
                        }
                    }
                    if let Some(t) = target.filter(|t| jumped && t.go && moved < 3 && !stays(far(at, t.at))) {
                        moved += 1;
                        let ok = go(natives, &mut him, wait, up, &t, 15);
                        let home = him.place();
                        missed = (!ok).then(|| (t, home, Instant::now(), 0));
                        publish(&looks, last_out, missed.map(|m| (m.0, m.1)));
                        turn = Instant::now();
                        lit = Some((turn, 0));
                        picture = ok.then(|| (Picture::new(ms(SystemTime::now())), home));
                        (load, before) = (Some(Instant::now()), Some(home));
                        continue;
                    }
                }
            }
            if let Some((t, home, since, tried)) = missed {
                if far(at, home) > STILL || !wanted() || !inside {
                    // He went his own way: he is not pulled back from it.
                    missed = None;
                } else if AGAIN.get(tried).is_some_and(|a| since.elapsed() > Duration::from_secs(*a)) && free() && up() {
                    log(&format!("SPOT he has not moved: try {} after the load", tried + 1));
                    let ok = go(natives, &mut him, wait, up, &t, 4);
                    missed = (!ok).then(|| (t, him.place(), since, tried + 1));
                    before = Some(him.place());
                    picture = ok.then(|| (Picture::new(ms(SystemTime::now())), him.place()));
                    publish(&looks, last_out, missed.map(|m| (m.0, m.1)));
                    turn = Instant::now();
                    continue;
                }
            }
            if load.is_none() && inside {
                let who = him.call(WHO, &[0])[0] as u32;
                if who != std::mem::replace(&mut lead, who) {
                    // The other one's places are not this one's way in.
                    outs.clear();
                    last_out = None;
                }
            }
            if looked.elapsed() < Duration::from_millis(250) {
                continue;
            }
            looked = Instant::now();
            if !inside {
                continue;
            }
            let heading = f32::from_bits(him.call(HEADING, &[him.ped[0], him.ped[1]])[0] as u32);
            let spot = Spot { clock: now, go: free(), at, heading, slot: NO_SLOT, written: 0 };
            let outside = him.call(INTERIOR, &[him.ped[0], him.ped[1]])[0] as u32 == 0;
            if outside && spot.go {
                outs.push(spot);
                if outs.len() > 40 {
                    outs.remove(0);
                }
                last_out = doorstep(&outs);
            }
            if !FOLDER.load(Ordering::Acquire) && trail.elapsed() > Duration::from_secs(TRAIL_SECS) {
                trail = Instant::now();
                let s = if spot.go && !outside { last_out.map_or(Spot { go: false, ..spot }, |o| Spot { clock: now, ..o }) } else { spot };
                if let Ok(mut m) = SPOTS.lock() {
                    add(&mut m.1, s, KEEP_TRAIL);
                    let line = write(&[s]);
                    let _ = m.0.as_ref().map(|f| {
                        use std::io::Write;
                        std::fs::OpenOptions::new().create(true).append(true).open(f).and_then(|mut o| o.write_all(line.as_bytes()))
                    });
                }
            }
            looks.push(Look { when: SystemTime::now(), spot, outside });
            if looks.len() > 80 {
                looks.remove(0);
            }
            publish(&looks, last_out, missed.map(|m| (m.0, m.1)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(clock: u64, x: f32, go: bool) -> Spot {
        Spot { clock, go, at: [x, 2.0, 3.5], heading: 1.25, slot: NO_SLOT, written: 0 }
    }

    #[test]
    fn a_load_finds_its_own_save() {
        let mut l = vec![spot(1000, 1.0, true), spot(5000, 2.0, true), spot(5000, 3.0, false), spot(9000, 4.0, true)];
        assert_eq!(read(&write(&l)), l);
        assert!(read("rubbish\n1 1 2\n5 1 NaN 1 1 1\n").is_empty());
        assert_eq!(find(&l, 5010).unwrap().at[0], 3.0);
        assert_eq!(find(&l, 8800).unwrap().at[0], 4.0);
        assert_eq!(find(&l, 7000), None);
        // A playthrough before this one had been elsewhere at that hour.
        let two = [spot(5012, 7.0, true), spot(5000, 8.0, true)];
        assert_eq!(find(&two, 5012).unwrap().at[0], 8.0);
        for i in 0..400 {
            add(&mut l, spot(i, 0.0, true), KEEP);
        }
        assert_eq!((l.len(), l.last().unwrap().clock), (KEEP, 399));
    }

    #[test]
    fn near_his_place_he_is_left_in_the_games_scene() {
        // The three loads of 2026-12-28, 04:03 to 04:08 UTC, and the one far off before.
        let him = |x, y, z| [x, y, z];
        assert!(stays(far(him(-2352.4, -5522.3, 7.0), him(-2340.7, -5530.0, 3.0))));
        assert!(stays(far(him(-2353.7, -5515.7, 3.0), him(-2340.7, -5530.0, 3.0))));
        assert!(stays(far(him(-2357.0, -5518.1, 6.0), him(-2347.7, -5538.2, 7.0))));
        assert!(!stays(far(him(302.0, 1248.6, 2.6), him(198.1, 1415.9, 0.2))));
    }

    #[test]
    fn the_picture_is_fetched_back_until_it_stays() {
        let mut p = Picture::new(1000);
        assert_eq!(p.look(1100, 3.0, false, false), Act::Nothing);
        assert_eq!(p.look(2000, 7334.0, false, false), Act::Fetch(true));
        assert_eq!(p.look(2100, 7334.0, false, true), Act::Nothing);
        assert_eq!(p.look(2600, 7334.0, false, true), Act::Fetch(false));
        assert_eq!(p.look(2700, 3.0, false, true), Act::Back(700));
        // As long as a script goes on trying it is looked at.
        assert_eq!(p.look(60_000, 3.0, false, true), Act::Nothing);
        assert_eq!(p.look(60_100, 3.0, false, false), Act::Done);
        // The game flies to the other player: left alone.
        let mut p = Picture::new(0);
        assert_eq!(p.look(100, 5000.0, true, false), Act::Nothing);
        // Nothing helps: it ends.
        let ends = (0..1000u64).map(|i| p.look(1000 + i * 100, 7334.0, false, true)).position(|a| a == Act::GiveUp);
        assert_eq!(ends, Some(200));
    }

    #[test]
    fn the_cameras_are_kept_off_while_a_script_goes_on() {
        assert!(!kept_off(0, 500));
        assert!(kept_off(1000, 2900));
        assert!(!kept_off(1000, 3000));
    }

    #[test]
    fn a_failed_move_does_not_lose_the_place() {
        let (lost, home) = (spot(5000, 900.0, true), [10.0, 2.0, 3.5]);
        let there = spot(5600, 10.5, true);
        assert_eq!(keep(there, Some((lost, home))), Spot { clock: 5600, ..lost });
        // He walked off: that is his place now.
        assert_eq!(keep(spot(5600, 14.0, true), Some((lost, home))).at[0], 14.0);
        assert_eq!(keep(there, None), there);
    }

    #[test]
    fn a_save_is_known_by_its_file_after_a_sleep() {
        let a = Spot { slot: 0, written: 1_798_256_098_230, ..spot(1000, 1.0, true) };
        let b = Spot { slot: 15, written: 1_798_256_094_154, ..spot(1000, 2.0, true) };
        let l = read(&write(&[a, b, spot(1000, 3.0, true)]));
        assert_eq!(l, [a, b, spot(1000, 3.0, true)]);
        assert_eq!(exact(&l, 0, a.written), Some(a));
        assert_eq!(exact(&l, 15, b.written), Some(b));
        assert_eq!(exact(&l, 15, a.written), None);
        assert_eq!(exact(&l, NO_SLOT, 0), None);
        // A list of the version before.
        assert_eq!(read("1000 1 3.000 2.000 3.500 1.2500\n"), [spot(1000, 3.0, true)]);
        assert_eq!((slot_of("SARC0015~f3ad"), slot_of("SARC0000"), slot_of("Player~33")), (15, 0, NO_SLOT));
    }

    #[test]
    fn he_stands_before_the_door_not_in_it_and_not_in_the_road() {
        let walk: Vec<Spot> = (0..10).map(|i| spot(i, i as f32 * 0.5, true)).collect();
        assert_eq!(doorstep(&walk).unwrap().at[0], 2.5);
        // He stood there all along, or came from far off at once: the door it is.
        assert_eq!(doorstep(&walk[9..]).unwrap().at[0], 4.5);
        assert_eq!(doorstep(&[spot(1, 500.0, true), spot(2, 4.5, true)]).unwrap().at[0], 4.5);
        assert!(doorstep(&[]).is_none());
        assert!((height(1.6, Some(1.0)) - 2.05).abs() < 0.001);
        assert!((height(2.3, Some(1.0)) - 2.35).abs() < 0.001);
        assert!((height(2.3, None) - 2.35).abs() < 0.001);
    }

    #[test]
    fn a_save_indoors_keeps_the_way_in() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let look = |s: u64, spot, outside| Look { when: SystemTime::UNIX_EPOCH + Duration::from_secs(s), spot, outside };
        let looks = [look(97, spot(1, 1.0, true), true), look(99, spot(2, 2.0, true), true), look(101, spot(3, 3.0, true), true)];
        assert_eq!(note(&looks, None, t).unwrap(), spot(2, 2.0, true));
        let inside = [look(99, spot(7, 9.0, true), false)];
        assert_eq!(note(&inside, Some(spot(2, 2.0, true)), t).unwrap(), spot(7, 2.0, true));
        assert!(!note(&inside, None, t).unwrap().go);
        let mission = [look(99, spot(7, 9.0, false), false)];
        assert!(!note(&mission, Some(spot(2, 2.0, true)), t).unwrap().go);
        assert!(note(&[], None, t).is_none());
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
