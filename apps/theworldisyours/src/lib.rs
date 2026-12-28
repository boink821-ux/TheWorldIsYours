//! GTA: The World Is Yours, a mod of its own beside VC Network. Once Honest Abe is done
//! the story rests: Protective Custody, and with it the finale, is kept off the map,
//! and the only mission left is "The World Is Yours", which has no end. The penthouse in
//! the Pegassi tower is locked until it is bought in VC Network, Jason's house in Key
//! Lento is whole, and after a load the player stands where that save was made.

#![cfg_attr(not(windows), allow(dead_code))]

mod addsave;
mod boat;
#[cfg(windows)]
mod host;
mod house;
mod names;
mod rules;
#[cfg(windows)]
mod saves;
mod solo;
mod spot;
#[cfg(windows)]
#[path = "../../../crates/phonemod-hle/src/title.rs"]
#[allow(dead_code)]
mod title;
mod watch;
#[cfg(windows)]
mod world;
#[cfg(windows)]
mod tower;
