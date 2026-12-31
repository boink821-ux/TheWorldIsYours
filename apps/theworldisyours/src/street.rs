//! Puts the player out on the street, when he got up to the penthouse while it is locked.

use crate::host::{Natives, answers, player};
use std::time::{Duration, Instant};

const COORDS: usize = 0x3c0_9d00;
const SET_HEADING: usize = 0x3c1_3b80;
const SET_COORDS: usize = 0x3c1_36d0;
const SET_COORDS_9: usize = 0x3c1_3760;
const FREEZE: usize = 0x3c0_8a00;
const CLEAR_TASKS: usize = 0x44b_d5c0;
const FADE_OUT: usize = 0x3cd_38f0;
const FADE_REVOKE: usize = 0x3cd_6350;
const FADED_OUT: usize = 0x3cd_4910;
const COLLISION_AT: usize = 0x446_9e80;
const ATTACHED: usize = 0x3c0_dc90;
const DETACH: usize = 0x3c0_71e0;
const IN_VEHICLE: usize = 0x4bf_5e90;
const GROUND: usize = 0x3e8_5910;
const FADE: &str = "theworldisyours_street";
/// Not a step taken: the game itself shifts him by half a metre.
const STILL: f32 = 3.0;

pub fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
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

/// Puts him at `to` in the open, with the screen black meanwhile.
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
