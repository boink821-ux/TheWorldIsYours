//! What the mod goes by, without the game: hashes, settings, when the story
//! rests, which of its steps are ended, and what to do about the tower.

/// The game's name hash (Jenkins one-at-a-time, lower case).
pub const fn hash(name: &str) -> u32 {
    end(mix(0, name))
}

const fn mix(mut h: u32, text: &str) -> u32 {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        h = h.wrapping_add(b[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h
}

const fn end(mut h: u32) -> u32 {
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The hash of a name with `more` behind it, from the name's own hash: the last
/// three steps of the hash can be undone.
pub const fn longer(name: u32, more: &str) -> u32 {
    // The inverses of 0x8001 and 9 modulo 2^32.
    let h = name.wrapping_mul(0x3fff_8001);
    let h = h ^ (h >> 11) ^ (h >> 22);
    end(mix(h.wrapping_mul(0x38e3_8e39), more))
}

/// Set once Honest Abe (bil_law) is done. What is left is Protective Custody, and
/// The End of the Road starts by itself after that: this is the last free point.
pub const ABE_DONE: u32 = 0x887a_fa04;
/// Set once Protective Custody (bil_preci) is done: the finale runs.
pub const NO_RETURN: u32 = 0x8de8_0995;
/// Set by the second part of The End of the Road, one for each of its two endings.
pub const LATE: [u32; 2] = [0x1438_f539, 0x944e_b491];
/// What is still to come then, by the GUID of its content: while one of these is on the
/// finale is not over. (FlowChapter5Complete is given at the very end by the story's
/// steps, but two saves made after the end don't have it.)
pub const LAST_PARTS: [&str; 3] = ["fc93548b1ae042459232d70d8c2f519a", "cf48b46d20ffa74ca7534c3a68dba56b", "01c22b3928e99540b7a8714c92dd080c"];

/// The way into the finale, by the GUID of its content. Nobody gets to The End of the
/// Road without it.
pub const MISSIONS: [(&str, &str); 1] = [("11bcfca1f13f0e4d98619ca3eb8e8a46", "Protective Custody")];
/// "Unfinished Business", the task of the very end of the story (step 94173328): both
/// leads' icon and no clock. The mod opens it and gives it other words.
pub const WORLD_TASK: u32 = 0x71c3_a686;
/// The picture beside it in the list (J+L), and the one picked for it.
pub const WORLD_ICON: &str = "blip_mission_partner";
pub const WORLD_PICTURE: &str = "blip_activity_golf";

/// "Save for the Future", the task about putting money in Family Savings (step 7BC01458).
/// BuckMe's savings and what they unlock do not go by it: 0F05E27A only closes it.
pub const SAVINGS: u32 = 0x01c5_d832;
/// For the log.
pub const SAVINGS_NAME: &str = "Save for the Future";
/// All tasks of the story, to log which are on the page.
pub const TASKS: [u32; 56] = [
    0x3c11_dce2, 0x01c5_d832, 0xf598_ec9e, 0x11ce_1ee2, 0xebf2_e1f5, 0x9b94_10e0, 0x52ad_03b1,
    0x79e4_4764, 0x57b4_d816, 0x0255_e860, 0x9d73_bcef, 0xc70c_4630, 0xacaa_21ee, 0xd583_6920,
    0x3b15_6235, 0x71c3_a686, 0x1bb5_3970, 0xae3b_b950, 0xd087_3ca0, 0xa551_3078, 0xe61a_5e22,
    0xde1e_b4e1, 0xdb0e_98c4, 0xd701_2b57, 0x1b31_baae, 0x8f5d_7f92, 0x2867_b0b8, 0x0b30_7d56,
    0x7acc_7a65, 0x2503_266b, 0xc638_c4cf, 0x29c3_fe9e, 0x3ca9_eeee, 0xb83f_a23d, 0x78bb_bfa1,
    0x174e_9b2c, 0x47dc_640a, 0x4f21_75c7, 0xc43a_45c3, 0x8c12_68e0, 0x2622_95fb, 0xe9ce_d5a4,
    0x014c_7c10, 0x1484_b47b, 0x5b0f_b82f, 0x2de8_911e, 0x39fa_9c60, 0x47eb_76ae, 0x82fb_8c18,
    0xba09_494d, 0xf632_a876, 0xe8a0_32bb, 0xf618_ee38, 0x8c5e_4b4b, 0xc1ce_346a, 0xf603_1c9d,
];

pub const TITLE: &str = "The World Is Yours";
pub const ABOUT: &str = "Live your life in Leonida, stress free. No rush, no end. The city is yours.";

/// The story's calls from Giorgio Gallo and Abe Gonzales after Honest Abe, as its
/// steps. Each call has a step for Jason and one for Lucia; who calls is in the
/// step itself: joaat("giorgio"), joaat("abe_gonzales").
pub const STEPS: [(u32, &str); 32] = [
    (0x6ec5_53f7, "Giorgio's call"),
    (0x7e59_76fb, "Giorgio's call"),
    (0x500e_95e5, "Giorgio's call"),
    (0x7d26_2ac4, "Giorgio's call"),
    (0x1d47_c96c, "Giorgio's call"),
    (0xf095_437b, "Giorgio's call"),
    (0xe73d_4dbc, "Abe's call"),
    (0x8034_55dc, "Abe's call"),
    (0x899a_871f, "Abe's call"),
    (0x5e5a_cfa2, "Abe's call"),
    (0xa54d_acc7, "Abe's call"),
    (0xf736_87b0, "Abe's call"),
    // The leads to each other: joaat("player_lucia"), joaat("player_jason").
    (0xbc9a_cc39, "Lucia's call"),
    (0x74db_7856, "Lucia's call"),
    (0x58a1_f518, "Jason's call to Lucia"),
    (0x04fd_be3a, "Jason's call to Lucia"),
    (0x4df4_70ee, "Cal's call"),
    // What the two say about the calls above: without a name in the step, but each
    // comes after one of them.
    (0xf4bc_5930, "the talk after Giorgio's call"),
    (0x5fba_bcdd, "the talk after Abe's call"),
    (0xccf6_0929, "the talk after Abe's call"),
    (0x2ade_d868, "the talk after Cal's call"),
    (0xe8f1_4b55, "the leads' talk"),
    (0x0ef9_ede4, "the leads' talk"),
    (0xa063_ebf4, "the leads' talk"),
    (0x93ea_b961, "the leads' talk"),
    // Comes about a minute after a picture from an unknown number: joaat("andrea").
    (0x8be2_8736, "Andrea's call"),
    (0x659e_d205, "Andrea's call"),
    (0xf40e_2609, "the talk after Andrea's call"),
    (0x7aaf_abc5, "the talk about the picture"),
    (0x85bd_64c1, "the talk about the picture"),
    (0x57d9_0dc1, "the talk after an unknown number's text"),
    (0xfcb9_2571, "the talk after an unknown number's text"),
];

/// The unknown number's texts and the waits between them, which lead to Andrea's call.
/// Each is ended with an output it has no line from, so that nothing follows: only
/// this chain hangs on them, down to a post of the Real Dimez. (`received` on a text
/// would start the next wait.)
pub const QUIET: [(u32, &str, &str); 7] = [
    (0xe2c7_f5ac, "the wait before an unknown number's text", "received"),
    (0x4bf5_dd3b, "an unknown number's text", "continue"),
    (0xa76d_8a5f, "the wait before an unknown number's picture", "received"),
    (0x9c85_35aa, "the wait before Andrea's call", "received"),
    (0x40de_dde9, "the wait before an unknown number's text", "received"),
    (0xd3b7_b460, "an unknown number's text", "continue"),
    (0xe9f7_8c1a, "the wait after an unknown number's text", "received"),
];

/// The story's texts after Honest Abe that wait to be sent, as its steps. (Read in a
/// save: they are open, and not among the texts that came.)
pub const TEXTS: [(u32, &str); 3] = [(0xaf4f_3242, "Abe's text"), (0xb549_3418, "a story text"), (0xb1d4_505f, "a story text")];

/// Holds Kenton's work back (type cb860fb0, value 8b6ed2fa), from the end of
/// Chapter 1 (Discharge Time) until Kenton's text to Jason has come.
pub const KENTON_HELD: u32 = 0xe152_01c0;
/// That text: a step that waits for it to be delivered.
pub const KENTON_TEXT: u32 = 0xc22d_e347;

/// The mark step 0AD22187 (type dd87b432) holds while it is open.
pub const SCUBA: u32 = 0x8ebf_a702;

/// ViceHook's flow command for "the text has come", as the step itself says it:
/// kind 1, so the step stays open and the text can still come.
pub fn text_came(step: u32) -> String {
    format!("post {step:08X} 0x{:08X} 1", hash("received"))
}

/// Ends a step of `TEXTS` as if the text was read, before it is sent.
pub fn text_done(step: u32) -> String {
    format!("post {step:08X} 0x{:08X} 0", hash("received"))
}

/// ViceHook's flow command that ends a call's step as if the call was heard: what
/// follows it still comes, so nothing is lost without this mod. The output needs its
/// 0x: only step ids are read as hex without it.
pub fn heard(step: u32) -> String {
    format!("post {step:08X} 0x{:08X} 0", hash("continue"))
}

/// Every step to end, what it is, and the command that ends it.
pub fn endings() -> impl Iterator<Item = (u32, &'static str, String)> {
    let calls = STEPS.iter().map(|&(step, what)| (step, what, heard(step)));
    let texts = TEXTS.iter().map(|&(step, what)| (step, what, text_done(step)));
    let quiet = QUIET.iter().map(|&(step, what, output)| (step, what, format!("post {step:08X} 0x{:08X} 0", hash(output))));
    calls.chain(texts).chain(quiet)
}
/// How many `endings` gives.
pub const ENDINGS: usize = STEPS.len() + TEXTS.len() + QUIET.len();

/// A GUID's 32 digits as the two numbers the game's calls take.
pub fn guid(t: &str) -> [u64; 2] {
    let half = |t: &str| u64::from_str_radix(t, 16).map(u64::swap_bytes).unwrap_or(0);
    [half(&t[..16]), half(&t[16..])]
}

/// Whether the story rests: after Honest Abe, and again once the finale is over. Never
/// in Chapter 1 (Chapter 1 Forever gives such a save tags of later chapters), nor while
/// the finale runs. `last_part`: one of `LAST_PARTS` is on.
pub fn rests(has: &dyn Fn(u32) -> bool, last_part: &dyn Fn() -> bool) -> bool {
    has(ABE_DONE)
        && has(hash("FlowChapter1Complete"))
        && (!has(hash("FlowChapter1")) || has(hash(HOUSE_CHAPTER)))
        && (!has(NO_RETURN) || has(hash("FlowChapter5Complete")) || LATE.into_iter().any(has) && !last_part())
}

/// The mod's own marks in a save. The first says that the story's tower was taken
/// once; its name is from when the mod was called Chapter 5 Forever.
pub const TAKEN: &str = "Chapter5ForeverTowerTaken";
/// The story's award was asked for again after the tower was bought.
pub const AWARDED: &str = "TheWorldIsYoursTowerAwarded";
/// It brought a deed of its own beside the bought one.
pub const TWO_DEEDS: &str = "TheWorldIsYoursTowerTwoDeeds";
/// The deed there is only lent, while he rents the tower in VC Network, which goes by
/// this mark: such a deed is not owned and can't be sold.
pub const LENT: &str = "TheWorldIsYoursTowerLent";
/// That deed came as a bought one does, without the story's award, which is still to be
/// asked for.
pub const BARE: &str = "TheWorldIsYoursTowerLentBare";
/// The award for Jason's house was asked for again: its unlock went when it burned.
pub const HOUSE_AWARDED: &str = "TheWorldIsYoursHouseAwarded";
/// The mark FlowChapter1 in this save is the mod's (house.rs), not the story's.
pub const HOUSE_CHAPTER: &str = "TheWorldIsYoursHouseChapter";
/// "They live in the penthouse".
pub const LIVES_THERE: &str = "FlowSafehousePenthouse";

/// What is seen of the tower, with Jason played: the deed is among his things.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tower {
    pub taken: bool,
    pub awarded: bool,
    pub two: bool,
    /// The game's home entry is on, its unlock is there, its mark is there.
    pub home: bool,
    pub unlocked: bool,
    pub mark: bool,
    pub deeds: usize,
    /// Cars in its garages.
    pub cars: usize,
    /// He is not in or near it.
    pub away: bool,
    /// The deed is the mod's, for the time he rents it.
    pub lent: bool,
    /// It came without the award.
    pub bare: bool,
    /// Whether he rents it. None: VC Network doesn't tell, or doesn't know lent deeds.
    pub rented: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Rest,
    /// Cars stand in its garage: they would go with it.
    Cars,
    /// The story's gift goes: home entry off and the deeds taken.
    Take,
    /// Nothing of it is there any more, and the save has no mark of that yet.
    Note,
    /// It is locked: what is still on of the home goes off.
    Shut,
    /// It is bought: the home entry on again.
    Open,
    /// The unlock went with the story's deed; its award brings it back.
    Award,
    /// The award brought a second deed.
    Two,
    /// The bought deed was sold: the award's goes too.
    Sold,
    /// The mark the game has with a home of theirs.
    Mark,
    /// It is rented: a deed for him, which is lent.
    Lend,
    /// Then, with the home entry on, the award for its unlock, as for a bought one. All
    /// in one go the game put him before Jason's house (2026-12-30).
    LentAward,
    /// The award brought another deed: that goes.
    Spare,
    /// It was bought while it was rented: the lent deed is the award's second one now.
    Paid,
    /// The rent is over: entry off and the lent deed taken.
    Back,
    /// And that deed is gone.
    Ended,
}

/// The one next thing to do. The story's own tower is taken once a save. Whatever deed
/// is there after that was paid for, and gets everything back the story gave with it.
pub fn tower(t: Tower) -> Act {
    match t {
        Tower { taken: false, home: true, deeds: 1.., .. } => match t {
            Tower { away: false, .. } => Act::Rest,
            Tower { cars: 1.., .. } => Act::Cars,
            _ => Act::Take,
        },
        Tower { taken: false, home: true, .. } => if t.away { Act::Shut } else { Act::Rest },
        // Taken, or bought in a save where the mark was lost: first the mark.
        Tower { taken: false, .. } => Act::Note,
        // (VC Network sells a renter the lent one: two are never a bought one's sign.)
        Tower { lent: true, deeds: 2.., rented: Some(true), .. } => Act::Spare,
        // One of two is the award's, also if VC Network took the mark off at the sale.
        Tower { lent: true, deeds: 2.., .. } | Tower { awarded: false, deeds: 2.., .. } => Act::Paid,
        // Not known if he still rents it: nothing changes, and it is not a bought one.
        Tower { lent: true, rented: None, .. } => Act::Rest,
        Tower { lent: true, rented: Some(false), deeds: 0, .. } => Act::Ended,
        Tower { lent: true, rented: Some(false), .. } => match t {
            Tower { away: false, .. } => Act::Rest,
            Tower { cars: 1.., .. } => Act::Cars,
            _ => Act::Back,
        },
        Tower { rented: Some(true), deeds: 0, .. } => Act::Lend,
        Tower { lent: true, .. } => if !t.home { Act::Open } else if t.bare { Act::LentAward } else if !t.mark { Act::Mark } else { Act::Rest },
        Tower { deeds: 0, .. } => if t.home || t.mark || t.awarded || t.two { if t.away { Act::Shut } else { Act::Rest } } else { Act::Rest },
        Tower { two: true, deeds: 1, .. } => match t {
            Tower { away: false, .. } => Act::Rest,
            Tower { cars: 1.., .. } => Act::Cars,
            _ => Act::Sold,
        },
        Tower { home: false, .. } => Act::Open,
        Tower { unlocked: false, awarded: false, .. } => Act::Award,
        Tower { awarded: true, two: false, deeds: 2.., .. } => Act::Two,
        Tower { mark: false, .. } => Act::Mark,
        _ => Act::Rest,
    }
}

/// The living floors, the gym and the pool terrace of the penthouse: lowest and highest
/// corner (as VC Network's shoptower.rs has them).
const LOW: [f32; 2] = [-38.0, -980.0];
const HIGH: [f32; 3] = [22.0, -898.0, 200.0];
/// Out on the street in front of it, and which way to look. He stood there in a save
/// (Chapter 4 Forever's log).
pub const STREET: ([f32; 3], f32) = ([-31.4, -939.8, 9.7], 4.7);

/// The two lifts: the lobby's, and the one between the garage and the top. Their cars
/// are on the way up from this height on (the lobby's floor is at 9.7).
const LIFTS: [[f32; 2]; 2] = [[-18.8, -949.4], [-5.2, -949.6]];
const LIFT_ROUND: f32 = 3.0;
const LIFT_OFF: f32 = 12.5;
/// From here on up nobody is on foot inside the tower's outline but in it.
const INSIDE: f32 = 40.0;

/// On the way up in the tower, or up there already.
pub fn up_there(p: [f32; 3]) -> bool {
    let in_lift = LIFTS.iter().any(|l| (p[0] - l[0]).hypot(p[1] - l[1]) < LIFT_ROUND);
    (0..2).all(|i| (LOW[i]..=HIGH[i]).contains(&p[i])) && (if in_lift { LIFT_OFF } else { INSIDE }..=HIGH[2]).contains(&p[2])
}

pub const LOCKED: (&str, &str) = ("Pegassi Residences", "The penthouse is locked. Buy or rent it in VC Network, under Homes.");
pub const CARS: (&str, &str) = ("Pegassi Residences", "Move your cars out of the tower's garage. Then the penthouse is locked until you buy or rent it.");
pub const YOURS: (&str, &str) = ("Pegassi Residences", "The penthouse is yours. If a door or the elevator doesn't work yet, drive a few blocks away and come back.");

pub const SAVE_ADDED: (&str, &str) = ("The World Is Yours", "A save to start with is ready: \"The World Is Yours\". Open the pause menu and load it. You start in the trailer in Key Lento.");
pub const NO_SLOT: (&str, &str) = ("The World Is Yours", "There is no empty save slot for the save that comes with this mod. Delete a save you don't need, then start the game again.");

/// In a save that was made as Lucia the wheel still opens, for this one switch.
pub const TO_JASON: (&str, &str) = ("The World Is Yours", "This mod is for Jason only. Switch to Jason to go on: you can't switch back.");

/// What VC Network finds for the ready save in the slot (its `phonemod-saves\state-..txt`):
/// Donnie's trailer is his, Jason's house is for sale (`twiy start`, VC Network dev323),
/// and he last slept in the trailer's bed, so that a load starts him by it. He stood
/// there in a game of the owner's (2026-12-30); he looks into the room.
pub fn start_state(save: &str) -> String {
    format!("larp-mod-state 3\ncontainer {save} version 1\nfrom -\ncash -\nh 3bbf01dd\ntrailer seen\ntwiy start\nslept 3bbf01dd -2679.320 -6052.010 4.090 1.344 then 0\n")
}

pub const ALL: u32 = 1;
pub const HIDE_STORY: u32 = 1 << 1;
pub const LOCK_TOWER: u32 = 1 << 2;
pub const SHOW_MISSION: u32 = 1 << 3;
pub const BLOCK_CALLS: u32 = 1 << 4;
pub const HIDE_SAVINGS: u32 = 1 << 5;
pub const JASONS_HOUSE: u32 = 1 << 6;
pub const KENTON_BACK: u32 = 1 << 7;
pub const LIVE_THERE: u32 = 1 << 8;
pub const HOUSE_OLD_WAY: u32 = 1 << 9;
pub const ONLY_JASON: u32 = 1 << 10;
pub const MANDY_PAGE: u32 = 1 << 11;
pub const READY_SAVE: u32 = 1 << 12;
/// Off unless the file says 1.
const OFF_AT_FIRST: u32 = HOUSE_OLD_WAY;

const SETTINGS: [(&str, &str); 13] = [
    ("on", "The whole mod. 0 turns everything below off."),
    ("hide_story", "Protective Custody, and with it The End of the Road, stays off the map. Turned off, it is back after the next load."),
    ("lock_tower", "The penthouse in the Pegassi tower is locked until you buy or rent it in VC Network."),
    ("the_world_is_yours", "The made-up mission in the Index."),
    ("block_calls", "Nobody calls or texts about the story any more: Giorgio, Abe, Lucia, Cal, Andrea."),
    ("hide_savings", "Save for the Future (BuckMe) is not on the Story page. BuckMe and your money stay as they are."),
    ("jasons_house", "Keys Beach House (Jason's house in Key Lento) is as it was in Chapter 1 while you are near it. In a new game you buy it in VC Network, under Homes."),
    ("kenton_back", "Kenton's work goes on, as it does once Kenton's text to Jason has come, and Kenton's scuba gear is in Jason's boat. A save made after that keeps both."),
    ("jasons_house_home", "Jason lives in his house again once it is his: it is on the map, and the bed, wardrobe and fridge work."),
    ("jasons_house_old_way", "Only if the bed, wardrobe or fridge don't work: right at the house the game is also told that it is Chapter 1. Lucia may then stand there in Chapter 1 clothes."),
    ("only_jason", "You play as Jason only: the wheel to switch, meet up or check in doesn't open, and Lucia is kept out of sight."),
    ("mandy_on_page", "The pause menu's first page shows Jason and Mandy instead of Jason and Lucia. Only that page, and only with only_jason on."),
    ("ready_save", "On the first start the save that comes with the mod is put in an empty slot, once. Your own saves are never touched."),
];

pub fn default_file() -> String {
    let mut t = String::from("# GTA: The World Is Yours. 1 is on, 0 is off. Changes count while the game runs.\r\n# It starts once Honest Abe is done, and needs VC Network.\r\n");
    for (name, about) in SETTINGS {
        t += &line(name, about);
    }
    t
}

fn line(name: &str, about: &str) -> String {
    let first = SETTINGS.iter().position(|s| s.0 == name).is_some_and(|i| OFF_AT_FIRST >> i & 1 == 0);
    format!("\r\n# {about}\r\n{name} = {}\r\n", u32::from(first))
}

/// What a file of an older version has no line for, to be put at its end.
pub fn new_lines(text: &str) -> String {
    let there = |name: &str| text.lines().filter_map(|l| l.split('#').next()?.split_once('=')).any(|(k, _)| k.trim() == name);
    SETTINGS.iter().filter(|s| !there(s.0)).map(|s| line(s.0, s.1)).collect()
}

/// The settings that are on, as bits; one the file leaves out is as at first.
pub fn read(text: &str) -> u32 {
    let bits = SETTINGS.iter().enumerate().fold(0, |b, (i, s)| {
        let says = |to: &str| text.lines().filter_map(|l| l.split('#').next()?.split_once('=')).any(|(k, v)| k.trim() == s.0 && v.trim() == to);
        let on = if OFF_AT_FIRST >> i & 1 != 0 { says("1") } else { !says("0") };
        b | u32::from(on) << i
    });
    if bits & ALL == 0 { 0 } else { bits }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_longer_name_is_hashed_from_the_shorter_ones_hash() {
        assert_eq!(hash("bil_law"), 0xb556_19a6);
        assert_eq!(longer(hash("bil_law"), "_pm"), 0x2638_9e55);
        for n in ["bil_law", "com_kbos_neighb", "x", "FlowChapter5"] {
            for m in ["_pm", "_desc", "_pm_desc"] {
                assert_eq!(longer(hash(n), m), hash(&format!("{n}{m}")));
            }
        }
        // As the game's log had it ("The hard drive deal is being finalized...").
        assert_eq!(longer(0x71c3_a686, "_desc"), 0x3b86_a19a);
        assert_eq!((WORLD_TASK, hash(WORLD_PICTURE)), (0x71c3_a686, 0x2466_d4d8));
        assert!([WORLD_TASK, SAVINGS].iter().all(|t| TASKS.contains(t)));
        // As the research on the story has them.
        assert_eq!(longer(0xc851_3199, "_pm"), 0xbc09_a269);
        assert_eq!(hash("FlowChapter5"), 0x9817_5b29);
    }

    #[test]
    fn the_guids_are_as_the_story_has_them() {
        for (g, _) in MISSIONS {
            assert_eq!(g.len(), 32);
            let n = guid(g);
            let back: String = n[0].to_le_bytes().iter().chain(&n[1].to_le_bytes()).map(|b| format!("{b:02x}")).collect();
            assert_eq!(back, g);
        }
    }

    #[test]
    fn the_story_rests_after_honest_abe_and_after_the_end() {
        let on = |tags: &[u32], last: bool| rests(&|t| tags.contains(&t), &|| last);
        let (one, five) = (hash("FlowChapter1Complete"), hash("FlowChapter5"));
        assert!(!on(&[], false) && !on(&[one, five], false));
        assert!(!on(&[one, five, 0x0c5a_17bb], false), "after Savage Glory Honest Abe is still to be played");
        assert!(on(&[one, five, ABE_DONE], false));
        // Chapter 1 Forever's saves; Chapter 4 Forever ends with Sunset: never both.
        assert!(!on(&[hash("FlowChapter1"), one, ABE_DONE], false));
        // The mod's own at Jason's house.
        assert!(on(&[hash("FlowChapter1"), hash(HOUSE_CHAPTER), one, ABE_DONE], false));
        // The finale, part by part, then a save made after it.
        assert!(!on(&[one, five, ABE_DONE, NO_RETURN], false));
        assert!(!on(&[one, five, ABE_DONE, NO_RETURN, 0x1b2a_8436], false));
        for late in LATE {
            assert!(!on(&[one, five, ABE_DONE, NO_RETURN, late], true));
            assert!(on(&[one, five, ABE_DONE, NO_RETURN, late], false));
        }
        for g in LAST_PARTS {
            assert_eq!(g.len(), 32);
        }
    }

    #[test]
    fn each_step_is_ended_in_one_way() {
        let all: Vec<_> = endings().collect();
        assert_eq!(all.len(), ENDINGS);
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| b.0 != a.0), "{:08X}", a.0);
        }
        let of = |step| all.iter().find(|e| e.0 == step).unwrap().2.as_str();
        assert_eq!(of(0x8be2_8736), "post 8BE28736 0x304D4EDD 0");
        // Not with the output that would start the next wait.
        assert_eq!(of(0x4bf5_dd3b), "post 4BF5DD3B 0x304D4EDD 0");
        assert_eq!(of(0xa76d_8a5f), "post A76D8A5F 0xAA19692E 0");
    }

    #[test]
    fn a_call_ends_as_if_it_was_heard() {
        assert_eq!(heard(0x1d47_c96c), "post 1D47C96C 0x304D4EDD 0");
        assert_eq!(text_came(KENTON_TEXT), "post C22DE347 0xAA19692E 1");
        assert_eq!((hash("giorgio"), hash("abe_gonzales")), (0x0f45_0ed3, 0xbaf5_c37e));
        for (i, c) in STEPS.iter().enumerate() {
            assert!(STEPS[..i].iter().all(|b| b.0 != c.0));
            assert!(TEXTS.iter().all(|t| t.0 != c.0));
        }
    }

    /// The game as the tower's calls change it. `second`: the award brings a deed.
    fn after(mut t: Tower, a: Act, second: bool) -> Tower {
        match a {
            Act::Rest | Act::Cars => {}
            Act::Take => (t.home, t.mark, t.unlocked, t.deeds, t.taken) = (false, false, false, 0, true),
            Act::Note => t.taken = true,
            Act::Shut => (t.home, t.mark, t.awarded, t.two) = (false, false, false, false),
            Act::Open => t.home = true,
            Act::Award => (t.awarded, t.unlocked, t.deeds) = (true, true, t.deeds + usize::from(second)),
            Act::Two => t.two = true,
            Act::Sold => (t.home, t.mark, t.unlocked, t.deeds, t.awarded, t.two) = (false, false, false, 0, false, false),
            Act::Mark => t.mark = true,
            Act::Lend => (t.lent, t.bare, t.deeds) = (true, true, 1),
            Act::LentAward => (t.bare, t.unlocked, t.deeds) = (false, true, t.deeds + usize::from(second)),
            Act::Spare => t.deeds = 1,
            Act::Paid => (t.lent, t.bare, t.awarded, t.two) = (false, false, true, true),
            Act::Back => (t.home, t.mark, t.unlocked, t.deeds) = (false, false, false, 0),
            Act::Ended => (t.lent, t.bare) = (false, false),
        }
        t
    }
    fn settle(mut t: Tower, second: bool) -> Tower {
        for _ in 0..12 {
            let a = tower(t);
            if a == Act::Rest || a == Act::Cars {
                return t;
            }
            t = after(t, a, second);
        }
        panic!("it never rests: {t:?}");
    }
    /// As every save after Savage Glory has it.
    const STORY: Tower = Tower { taken: false, awarded: false, two: false, home: true, unlocked: true, mark: true, deeds: 1, cars: 0, away: true, lent: false, bare: false, rented: None };

    #[test]
    fn the_tower_is_taken_once_and_all_of_it_comes_back_when_bought() {
        for deeds in [1, 2] {
            for second in [false, true] {
                let locked = settle(Tower { deeds, ..STORY }, second);
                assert_eq!(locked, Tower { taken: true, away: true, ..Tower::default() });
                let mine = settle(Tower { deeds: 1, away: false, ..locked }, second);
                assert!(mine.home && mine.unlocked && mine.mark && mine.deeds >= 1, "{mine:?}");
                // Later loads, near or far, with cars: nothing more happens.
                for away in [true, false] {
                    assert_eq!(tower(Tower { away, cars: 3, ..mine }), Act::Rest);
                }
                // Sold: locked again, and it can be bought again.
                let sold = settle(Tower { deeds: mine.deeds - 1, unlocked: mine.deeds > 1, away: true, ..mine }, second);
                assert_eq!(sold, locked);
                assert!(settle(Tower { deeds: 1, ..sold }, second).home);
            }
        }
    }

    #[test]
    fn a_rented_tower_is_lent_and_goes_with_the_rent() {
        let locked = settle(STORY, true);
        // A VC Network that doesn't know lent deeds: nothing is lent.
        assert_eq!(tower(Tower { rented: None, ..locked }), Act::Rest);
        let home = settle(Tower { rented: Some(true), ..locked }, true);
        assert!(home.lent && home.home && home.mark && home.deeds == 1 && !home.awarded, "{home:?}");
        // One thing at a time, in the order of a bought one: deed, entry, award.
        let mut t = Tower { rented: Some(true), ..locked };
        let mut order = Vec::new();
        while tower(t) != Act::Rest {
            order.push(tower(t));
            t = after(t, tower(t), true);
        }
        assert_eq!(order, [Act::Lend, Act::Open, Act::LentAward, Act::Spare, Act::Mark]);
        assert!(!home.bare);
        // One lent by an older version has had its award.
        assert_eq!(tower(Tower { mark: true, bare: false, ..home }), Act::Rest);
        // Not told for a while: as it is.
        assert_eq!(tower(Tower { rented: None, ..home }), Act::Rest);
        // The rent ends: only once he and his cars are out.
        let over = Tower { rented: Some(false), ..home };
        assert_eq!(tower(Tower { away: false, ..over }), Act::Rest);
        assert_eq!(tower(Tower { cars: 1, ..over }), Act::Cars);
        assert_eq!(settle(over, true), Tower { rented: Some(false), ..locked });
        // Bought while rented, then sold in VC Network, which takes one deed.
        let mine = settle(Tower { rented: Some(false), deeds: 2, ..home }, true);
        assert!(!mine.lent && mine.home && mine.mark && mine.two && mine.deeds == 2, "{mine:?}");
        assert_eq!(settle(Tower { deeds: 1, ..mine }, true), Tower { rented: Some(false), ..locked });
        // VC Network (dev232) sells him the lent deed itself and takes the mark off; for
        // some seconds it still says he rents it.
        for rented in [None, Some(true), Some(false)] {
            for deeds in [1, 2] {
                let sold = Tower { lent: false, rented, deeds, ..home };
                assert!(![Act::Take, Act::Sold, Act::Back, Act::Shut].contains(&tower(sold)), "{sold:?}");
                for second in [false, true] {
                    let mine = settle(sold, second);
                    assert!(mine.home && mine.mark && !mine.lent && mine.deeds <= 2, "{mine:?}");
                    assert_eq!(mine.two, mine.deeds == 2);
                }
            }
        }
        // One he bought stays his, whatever is said of a rent.
        let bought = settle(Tower { deeds: 1, ..locked }, true);
        assert_eq!(tower(Tower { rented: Some(true), ..bought }), Act::Rest);
    }

    #[test]
    fn nothing_is_taken_with_him_or_a_car_in_it() {
        assert_eq!(tower(Tower { away: false, ..STORY }), Act::Rest);
        assert_eq!(tower(Tower { cars: 2, ..STORY }), Act::Cars);
    }

    #[test]
    fn a_bought_tower_is_never_taken() {
        // The mark was lost with the entry still off; the award that brings no unlock.
        assert_eq!(tower(Tower { home: false, ..STORY }), Act::Note);
        for n in 0..256usize {
            let b = |i: usize| n >> i & 1 != 0;
            let t = Tower { taken: b(0), awarded: b(1), two: b(2), home: b(3), unlocked: b(4), mark: b(5), deeds: 1 + (n >> 6 & 1), cars: 0, away: b(7), lent: false, bare: false, rented: None };
            let a = tower(t);
            assert_eq!(a == Act::Take, !t.taken && t.home && t.away, "{t:?}");
            assert_eq!(a == Act::Sold, t.taken && t.two && t.deeds == 1 && t.away, "{t:?}");
            assert!(a != Act::Shut, "{t:?}");
            assert!(a != Act::Award || !t.awarded, "asked for once only");
        }
    }

    #[test]
    fn the_street_is_not_up_there() {
        // The living room, the terrace and the gym; the street, the lobby, the garage.
        for p in [[-17.68, -950.14, 184.38], [-5.0, -910.0, 184.0], [-8.0, -948.0, 193.3],
            // The lobby's lift as the log of 1.2.0 has it, and both just after they start.
            [-18.8, -949.4, 181.7], [-18.8, -949.4, 13.0], [-5.0, -949.6, 14.0]] {
            assert!(up_there(p), "{p:?}");
        }
        for p in [STREET.0, [-18.0, -949.6, 9.7], [-2.88, -1002.5, 5.33], [-18.8, -949.4, 10.2], [-31.2, -939.8, 14.0], [-5.0, -949.6, 5.3], [f32::NAN, -948.0, 184.0]] {
            assert!(!up_there(p), "{p:?}");
        }
    }

    #[test]
    fn settings_are_on_unless_turned_off() {
        assert_eq!(read(&default_file()), 0b1_1101_1111_1111);
        assert_eq!(read(""), 0b1_1101_1111_1111);
        assert_eq!(read("lock_tower = 0"), 0b1_1101_1111_1011);
        assert_eq!(read("hide_story = 0 # show it\nblock_calls=1"), 0b1_1101_1111_1101);
        // A line of a setting that is gone (1.0.4 and before) changes nothing.
        assert_eq!(read("save_spot = 0"), read(""));
        assert_eq!(read("on = 0"), 0);
        assert_eq!(read("jasons_house_old_way = 1") & HOUSE_OLD_WAY, HOUSE_OLD_WAY);
        // A file of 1.0.0 gets the four new lines, and only once.
        let old = default_file().split("\r\n# Jason lives").next().unwrap().to_owned();
        let new = new_lines(&old);
        assert!(new.contains("jasons_house_home = 1") && new.contains("jasons_house_old_way = 0") && new.contains("only_jason = 1") && new.contains("mandy_on_page = 1") && new.contains("ready_save = 1") && new.matches(" = ").count() == 5, "{new}");
        assert_eq!(new_lines(&(old + &new)), "");
    }
}
