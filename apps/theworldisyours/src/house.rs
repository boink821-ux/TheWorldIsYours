//! Jason's house in Key Lento, which burns at the end of Chapter 1.
//!
//! The game has places of its own for it (map states), each in one of several
//! ways. Whoever orders the heaviest gets it: the story, a rule of the place
//! itself, or a mod. While the player is near, the mod orders Chapter 1's way;
//! away from it the orders are taken back, so nothing of it is in the save.
//! The story's tags are not touched: 0.5.0 changed what scripts were told of
//! them there, and the phone and the weapon wheel went away.
//!
//! That he lives there (map icon, bed, wardrobe, fridge) is what the story does as he
//! moves in: the home on in the game's list, its award, which opens the home's unlock,
//! and the mark "he lives there". VC Network does these three for Bayside Apartment, in
//! any chapter, and they work. The home is on wherever he is, for the icon; the mark
//! only close to the house.
//!
//! Chapter 4 Forever 0.6.2 and 0.6.3 also said "it is Chapter 1" there (a mark and a
//! place). Once Lucia then stood there in her Chapter 1 clothes, and the save kept them
//! (seen in play). So those two only come with a setting that is off at first.

/// "He lives in the house".
pub const LIVES: &str = "FlowSafehouseKeys";
/// "It is Chapter 1", and the place that says which home the story is at.
pub const CHAPTER: &str = "FlowChapter1";
pub const HOME_OF_CHAPTER: (u32, u32) = (UNNAMED, 0x195d_7cad);
/// What the story gives with the home (step EF329398).
pub const AWARD: u32 = 0xf4a0_b45a;
/// "Jason's Keys House" in the game's list of homes. The story has it off.
pub const ESTATE: u32 = 0x4fdf_20e8;

pub const PLACE: [f32; 2] = [-2350.01, -5536.57];
/// Metres. The way between is so that nothing flickers at the edge.
/// Kenton's shop begins 300 m away: nothing of the mod's reaches it.
const NEAR: f32 = 250.0;
const FAR: f32 = 290.0;
/// The same for the marks.
const HOME_NEAR: f32 = 150.0;
const HOME_FAR: f32 = 220.0;

fn away(p: [f32; 2]) -> f32 {
    (p[0] - PLACE[0]).hypot(p[1] - PLACE[1])
}

pub fn near(p: [f32; 2], was: bool) -> bool {
    away(p) < if was { FAR } else { NEAR }
}

/// Close enough to live there.
pub fn at_home(p: [f32; 2], was: bool) -> bool {
    away(p) < if was { HOME_FAR } else { HOME_NEAR }
}

pub struct Part {
    pub name: &'static str,
    /// What the mod orders. Not every way's name is known.
    pub want: Option<u32>,
}

const fn part(name: &'static str, want: Option<u32>) -> Part {
    Part { name, want }
}

/// The house's places. The ways ordered are the ones the game's own data
/// starts a place with, before the story orders any (read on 2026-12-26);
/// in a Chapter 4 save the story has them at others.
pub const PARTS: [Part; 9] = [
    // Name not known. The story: 305187f8.
    part("jasonsafehousekeys", Some(0xe453_d511)),
    // "base". The story: f7316f97. Others: "luciamovedin", "houseattack".
    part("jasonsafehousekeysambient", Some(0x44e2_1c90)),
    // "default". The story: "posthouseattack". Others: "broken", "fixed".
    part("jasonsafehouseroof", Some(0xe4df_46d5)),
    // "enabled": the boat and the jet ski, seen in play. It starts "disabled".
    part("jasonsafehousekeysvehicles", Some(0x5b12_990f)),
    // "disabled". The story: 868471a3.
    part("jasonsafehouseflowers", Some(0x994e_dfe1)),
    // Its own name is not known. Which home the story is at: "chapter4_safehouse",
    // the hotel. 0.6.0 to 0.6.3 ordered "chapter1_safehouse"; it is the story's.
    part("", None),
    // Only looked at: these are as a new game has them.
    part("jasonsafehousedoors", None),
    part("jasonsafehousecrib", None),
    part("jasonsafehousepolice", None),
];
/// "jasonsafehousekeysvehicles" with Kenton's scuba gear in the boat (name not known):
/// its data goes to this way by itself while the mark `rules::SCUBA` is on, but an order
/// weighs more, so it is what must be ordered (read on 2026-12-26).
const WITH_SCUBA: u32 = 0x0e03_31bc;
/// Places of Kenton's, only looked at: the story orders the first two after Island
/// Dreams ("unlocked", "enable"), but not while it holds Kenton's work back.
pub const KENTON: [(&str, u32); 4] = [("kentonsboat", 0x51e8_ddec), ("", 0xb3bb_ca70), ("", 0x35a8_e7a0), ("", 0x28ac_1200)];
/// The place his boat and the jet ski come with.
pub const VEHICLES: u32 = 0x2bec_0e95;
/// Its ways "enabled" and "disabled".
const PLAIN: u32 = 0x5b12_990f;
const EMPTY: u32 = 0x994e_dfe1;
/// What it is ordered to be before `way`: a boat only comes with a change.
pub fn before(way: u32) -> u32 {
    if way == PLAIN { EMPTY } else { PLAIN }
}
const UNNAMED: u32 = 0xe43c_2a4e;

impl Part {
    pub fn id(&self) -> u32 {
        if self.name.is_empty() { UNNAMED } else { crate::rules::hash(self.name) }
    }

    /// The way to order; `scuba` is whether Kenton's gear is to be in the boat.
    pub fn way(&self, scuba: bool) -> Option<u32> {
        if scuba && self.name == "jasonsafehousekeysvehicles" { Some(WITH_SCUBA) } else { self.want }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kentons_boat_is_the_storys_place() {
        assert_eq!(KENTON[0].1, crate::rules::hash(KENTON[0].0));
    }

    #[test]
    fn the_gear_changes_the_boats_only() {
        let other: Vec<u32> = PARTS.iter().filter(|p| p.way(true) != p.way(false)).map(Part::id).collect();
        assert_eq!(other, [0x2bec_0e95]);
        assert_eq!(PARTS[3].way(true), Some(0x0e03_31bc));
        assert_eq!((PARTS[3].id(), PARTS[3].want), (VEHICLES, Some(PLAIN)));
        assert_eq!((before(WITH_SCUBA), before(PLAIN)), (PLAIN, EMPTY));
    }

    #[test]
    fn near_has_two_edges() {
        let at = |far: f32| [PLACE[0] + far, PLACE[1]];
        assert!(near(at(240.0), false) && near(at(280.0), true));
        assert!(!near(at(280.0), false) && !near(at(300.0), true));
        assert!(at_home(at(140.0), false) && at_home(at(200.0), true));
        assert!(!at_home(at(200.0), false) && !at_home(at(230.0), true));
    }

    #[test]
    fn nothing_of_it_reaches_kentons_shop() {
        // Where the player stood there, from the log of 0.6.2.
        for shop in [[-2004.8, -5722.7], [-2048.95, -5544.1], [-2006.9, -5595.4]] {
            assert!(!near(shop, true) && !at_home(shop, true));
        }
    }

    #[test]
    fn the_places_are_those_of_the_games_log() {
        let ids: Vec<u32> = PARTS.iter().map(Part::id).collect();
        assert_eq!(ids, [0x09d2_26ce, 0xdfe7_daa1, 0xd81b_af44, 0x2bec_0e95, 0x9243_ab6e, UNNAMED, 0x63ac_8d61, 0xc689_5e57, 0xf5f8_8f9e]);
        let ways: Vec<Option<u32>> = ["base", "default", "enabled", "disabled"].iter().map(|w| Some(crate::rules::hash(w))).collect();
        assert_eq!(PARTS[1..5].iter().map(|p| p.want).collect::<Vec<_>>(), ways);
        assert_eq!(crate::rules::hash(LIVES), 0xb580_be59);
        assert_eq!(crate::rules::hash(CHAPTER), 0x0161_2dbb);
        assert_eq!(HOME_OF_CHAPTER.1, crate::rules::hash("chapter1_safehouse"));
    }
}
