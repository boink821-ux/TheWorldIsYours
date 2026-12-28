//! Only Jason is played, and there is no switching. Lucia is not deleted: the story's scripts ask for
//! her all the time, also while Jason is played. The wheel that switches (and offers
//! "Meet up" and "Check in") is kept shut, and she is kept where the game itself puts
//! the lead who isn't played: out of sight, far off the map.

pub const JASON: u32 = 0x072b_3ff4;
/// Where the game had her while Jason was played (seen 2026-12-28).
pub const PARKED: [f32; 3] = [4000.0, 4000.0, 2500.0];
/// So near to him she would be met.
const NEAR: f32 = 400.0;
/// So often since the last load she is put away; one who comes back each time belongs
/// to something of the game's.
const MOST: u32 = 20;

/// The wheel's own button (right on the d-pad), and the one that switches once it is open
/// (RB). Names from the game's list of actions.
pub const WHEEL: u32 = 0xf72f_6de8; // INPUT_SHOW_SWITCH_CHARACTER
pub const SWITCH: u32 = 0x970e_ed9e; // INPUT_SWITCH_CHARACTER

/// Whether she is put away now.
pub fn away(him: [f32; 3], her: [f32; 3], seen: bool, times: u32) -> bool {
    let d = (0..3).map(|i| (him[i] - her[i]).powi(2)).sum::<f32>().sqrt();
    seen && d < NEAR && times < MOST
}

#[cfg(windows)]
pub use game::{script, switching};

#[cfg(windows)]
mod game {
    use super::*;
    use crate::host::{Natives, log, player};
    use std::time::{Duration, Instant};

    const DISABLE: u64 = 0xf863_0943_0166_4992;
    const WHO: u64 = 0x6bb6_83fc_651c_ce47;
    const SWITCHING: u64 = 0xad68_86e2_12df_34e0;
    /// The lead who isn't played.
    const OTHER: u64 = 0xda47_d31e_9be2_9968;
    const FADED_OUT: u64 = 0x20d0_07b8_0ab8_d37f;
    const EXISTS: u64 = 0xd1f0_e988_2bd4_2914;
    const COORDS: u64 = 0x6c66_0bb2_5792_a0f9;
    const IS_VISIBLE: u64 = 0x805b_fb35_0036_9134;
    const SET_VISIBLE: u64 = 0x37b2_7ed0_e86b_4b03;
    const FREEZE: u64 = 0x294e_68ab_8261_0485;
    const PUT: u64 = 0x53e2_5c7a_dc65_ccae;

    fn ask(n: &Natives, id: u64, cells: &[u64]) -> [u64; 2] {
        // SAFETY: only called on a script fiber, with the cells of ViceHook's list.
        unsafe { n.ask(id, cells) }.unwrap_or_default()
    }

    /// The game flies from one lead to the other. On a script fiber.
    pub fn switching(n: &Natives) -> bool {
        ask(n, SWITCHING, &[])[0] & 0xff != 0
    }

    fn place(n: &Natives, e: [u64; 2]) -> [f32; 3] {
        let r = ask(n, COORDS, &[e[0], e[1], 0]);
        [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
    }

    /// One run of ViceHook's fiber, never left. `wanted`: the setting is on and the story
    /// rests; `free`: no mission.
    pub fn script(n: &Natives, wait: &dyn Fn(u32), wanted: &dyn Fn() -> bool, free: &dyn Fn() -> bool, mandy_on: &dyn Fn() -> bool, hint: &dyn Fn(&str, &str) -> bool) {
        let (mut on, mut jason, mut none) = (false, false, true);
        let mut mandy = crate::watch::Mandy::default();
        let (mut looked, mut told, mut times) = (Instant::now(), None::<Instant>, 0u32);
        loop {
            wait(0);
            // The buttons are taken anew each frame; the rest twice a second is enough. Only
            // these actions (the last cell): right on the d-pad also sets off explosives and
            // is a car's turn signal.
            if on && jason {
                ask(n, DISABLE, &[0, u64::from(WHEEL), 0]);
                if none {
                    ask(n, DISABLE, &[0, u64::from(SWITCH), 0]);
                }
            }
            if looked.elapsed() < Duration::from_millis(500) {
                continue;
            }
            looked = Instant::now();
            // Until the turn below, in the same frame, sets it again.
            mandy.off();
            let was = (on, jason);
            on = wanted();
            if !on {
                times = 0;
                if was.0 {
                    log("SOLO off: the wheel opens again");
                }
                continue;
            }
            none = free();
            let who = ask(n, WHO, &[0])[0] as u32;
            // (While the game switches it is neither yet.)
            jason = who == JASON && !switching(n);
            if was != (on, jason) {
                log(&format!("SOLO {who:08x} is played, the wheel is {}", if jason { "kept shut" } else { "left open" }));
            }
            if !none {
                continue;
            }
            if who != JASON {
                if told.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) && !switching(n) && hint(crate::rules::TO_JASON.0, crate::rules::TO_JASON.1) {
                    told = Some(Instant::now());
                }
                continue;
            }
            if !jason {
                continue;
            }
            // SAFETY: on the script fiber.
            let Some(me) = (unsafe { player(n) }) else { continue };
            let her = ask(n, OTHER, &[]);
            let here = her != [0, 0] && her != me && ask(n, EXISTS, &her)[0] & 0xff != 0;
            // (Without a turn, as in a load, it lapses by itself.)
            mandy.turn(mandy_on(), here && ask(n, FADED_OUT, &[])[0] & 0xff == 0);
            if !here {
                continue;
            }
            let at = place(n, her);
            if away(place(n, me), at, ask(n, IS_VISIBLE, &her)[0] & 0xff != 0, times) {
                times += 1;
                ask(n, SET_VISIBLE, &[her[0], her[1], 0]);
                let to = [u64::from(PARKED[0].to_bits()) | u64::from(PARKED[1].to_bits()) << 32, u64::from(PARKED[2].to_bits())];
                ask(n, PUT, &[her[0], her[1], to[0], to[1], 0, 0, 0, u64::from((-1f32).to_bits())]);
                ask(n, FREEZE, &[her[0], her[1], 1]);
                log(&format!("SOLO Lucia was at {at:.0?}: out of sight now, at {:.0?} (time {times})", place(n, her)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_is_put_away_only_where_he_would_meet_her() {
        let him = [-2355.4, -5530.1, 7.0];
        assert!(!away(him, PARKED, false, 0));
        assert!(!away(him, PARKED, true, 0));
        assert!(away(him, [-2350.0, -5533.0, 7.0], true, 0));
        assert!(!away(him, [-2350.0, -5533.0, 7.0], false, 0));
        assert!(!away(him, [-2350.0, -5533.0, 7.0], true, MOST));
    }

    #[test]
    fn the_buttons_are_the_games() {
        assert_eq!(WHEEL, crate::rules::hash("INPUT_SHOW_SWITCH_CHARACTER"));
        assert_eq!(SWITCH, crate::rules::hash("INPUT_SWITCH_CHARACTER"));
        assert_eq!(JASON, 0x072b_3ff4);
    }
}
