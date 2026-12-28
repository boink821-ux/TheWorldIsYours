//! When Jason's boat gets Kenton's scuba gear: once a visit, after the area is
//! loaded, and then never again. The game makes the boat when its place changes to
//! its way while the area is loaded, and puts the gear in one it makes afresh, with
//! the player some way off (seen in play). 0.6.12 also looked whether the
//! boat was there and could ask again, but it went by other people's boats; asking
//! again takes the boat away, so that is out.

/// The game's 64 bit names of the Squalo, the Sea Enchantress and the jet ski: what
/// he may be riding by the house.
const RIDES: [u64; 3] = [0x1894_b0c6_83e7_e218, 0x1d60_7a69_053f_1e1d, 0x22e9_ae3c_d4dc_5eff];

/// Metres round the house in which vehicles are looked at.
pub const ROUND: f32 = 400.0;
/// Seconds near the house, all being loaded, before the boat is asked for.
const FIRST: u32 = 12;

pub fn is_ride(model: u64) -> bool {
    RIDES.contains(&model)
}

/// One visit to the house.
#[derive(Default)]
pub struct Boat {
    waited: u32,
    asked: bool,
}

impl Boat {
    /// Once a second: whether to order the boat with the gear now. `riding`: he is on
    /// a boat or jet ski, which an order could take away; asked only when it is time.
    pub fn step(&mut self, riding: impl FnOnce() -> bool) -> bool {
        if self.asked {
            return false;
        }
        self.waited = self.waited.saturating_add(1);
        self.asked = self.waited >= FIRST && !riding();
        self.asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_for_once_all_is_loaded_and_never_again() {
        let mut b = Boat::default();
        assert!((1..FIRST).all(|_| !b.step(|| panic!("nothing is read before it is time"))));
        assert!(b.step(|| false));
        assert!((0..900).all(|_| !b.step(|| panic!("nor after"))));
    }

    #[test]
    fn not_while_he_is_on_the_water() {
        let mut b = Boat::default();
        assert!((0..900).all(|_| !b.step(|| true)));
        assert!(b.step(|| false));
    }
}
