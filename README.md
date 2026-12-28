# GTA: THE WORLD IS YOURS

**First you get the money. Then you get the penthouse. Then you get the city.**

Vice City. Heat, neon, and money that never sleeps. Jason Duval has a small house in the Keys, $20,000 in his pocket, and eyes for something a lot bigger.

Up at the top of Pegassi Tower there's a penthouse. The doors are locked. Nobody up there knows his name.

They will.

Start at the bottom. Move the product. Run the boats. Do the jobs nobody else has the guts for. Buy the businesses, buy the cars, and spend it all in the High Roller room like it's nothing. Then walk into that tower like you own it, because now you do.

No boss. No missions. No story calls. In this town you've got two things: your word, and how far you'll go.

**The world is yours. Go take it.**

## THE EMPIRE
- **THE TOWER:** the Pegassi penthouse is locked until you buy or rent it in VC Network. After that, the elevator, balcony, bed, shower and closet are all yours.
- **THE HUSTLE:** VC Network 1.7.0 is included. Businesses, drug deals, contracts, casino, cars and homes, all from your phone.
- **THE HIDEOUT:** Jason's Key Lento house is back, with his bed, closet, fridge and boat.
- **THE FREEDOM:** the story stops after Honest Abe. No more story missions or story calls. Side calls still come in.
- **THE GIRL:** Mandy is by your side on the pause page.
- **THE COME-UP:** a ready save called "The World Is Yours" starts you with about $20,000. Your own saves aren't touched.

This is one man's rise. You play as Jason only, with no switching to Lucia.

*A free roam mod for GTA VI story mode on PC, on the unofficial [VODKA](https://github.com/skuza-oss/vodka) port. You need your own copy of the game, build 1.0.2.1. No game files are included.*

## GET IN THE GAME (VODKA)
Get the zip from [Releases](../../releases). It has the mod, the save, [VC Network](https://github.com/boink821-ux/VCnetwork) 1.7.0 (the mod needs it) and ViceHook 0.31.0. The save is only in the zip, not in this repository.

1. Close the game and unzip.
2. Drag the `mods` folder into your VODKA folder, the one with `vodka.exe` in it.
3. In the launcher's Mods tab, turn on native mods and all three DLLs.
4. Start the game and load "The World Is Yours".

Already use VC Network? Skip `pandamart.ini` to keep your settings. Save your own game in a normal slot first, because the game overwrites its autosave.

**Your own saves after Honest Abe work too.** The penthouse the story gave you is locked there as well, until you buy or rent it.

**Updating:** drag the new `mods` folder over the old one. Never delete `data`, because your saves are in there.

*Story mode only. Game 1.0.2.1. Not tested on LarpMoreBetter. Beta, so back up your saves.*

## Settings
`TheWorldIsYours.ini` appears in `mods` after the first start. Each line says what it does, and changes count while the game runs. The log is `TheWorldIsYours.log`, in the same folder. Please add it when you report a problem.

## Build
Rust 1.97.0 with `rust-src` and the `x86_64-pc-windows-gnu` target, and MinGW-w64:

    RUSTC_BOOTSTRAP=1 cargo +1.97.0 build --release --locked -Zbuild-std=std,panic_unwind --target x86_64-pc-windows-gnu -p theworldisyours

The result, `target/x86_64-pc-windows-gnu/release/theworldisyours.dll`, is `TheWorldIsYours.dll`. Tests: `cargo test -p theworldisyours`. `tools/make-save-file.py` makes `TheWorldIsYours.save`, which goes beside the DLL.

## CREDITS
- Mandy on the pause page is adapted from [Mandy's ReLove](https://github.com/Chaneklaus/Mandys-ReLove) by Chaneklaus, with credit to KLVS and Z-ROX, Sweet-Victory, Cosatal and Modmee.
- Parts are from [PandaMart v7](https://github.com/Leering/PandaMart) by Leering.
- [ViceHook](https://github.com/0x000NULL/vicehook) by Ethan Aldrich, [VODKA](https://github.com/skuza-oss/vodka) by skuza.

Please don't report problems with this mod to them. What comes from where is in [NOTICE.txt](NOTICE.txt).

## Licence
GPL-3.0-or-later, see [LICENSE](LICENSE). You may share and change it under the same licence, with the source code. A fan-made tribute, not connected with the film, Rockstar Games or Take-Two.
