# VC Network: The Vice City Phone Overhaul

![VC Network](docs/images/cover.jpg)

A phone network for GTA VI story mode on PC, for the unofficial [VODKA](https://github.com/skuza-oss/vodka) port. Open your phone, pick **VC Network**, and run half the city from it.

> **This is a modified version of [PandaMart v7](https://github.com/Leering/PandaMart) by Leering.** It is not the original. Please don't report its problems to the original authors.

**Status:** in development. The code here is version 1.4 beta, and some of it hasn't been fully tested in the game yet. Back up your saves. See [CHANGELOG.md](CHANGELOG.md) for what changed.

**Made for VODKA only.** It hasn't been tested on LARP or other builds, where the phone pages may look different or not show up.

## Chapter 1 Forever

[![Chapter 1 Forever](docs/images/chapter1forever/banner.png)](apps/chapter1forever/README.md)

A second mod in this repository, 1.0 beta. Stay in Chapter 1 at Jason's house with Lucia still in jail, and use banks, garages and phone apps the story normally keeps for later. It changes your save for good, so use a spare one. **[Read about it here](apps/chapter1forever/README.md).**

## New in 1.4 beta

- Silk Alley and Juan Gomez, a meth lab, a Help app, and save and quit from the phone.
- Lucia no longer texts you or comes after you.

## New in 1.3 beta

- A new look for the Market, homes and businesses, with more on each screen.
- Everything you buy is paid from the Bank of Hialeah.
- One buyer at Key Lento takes everything in your stash bag, the game's own loot included.
- Business takings land in your bank by themselves.
- Selling works again. It was broken in 1.2.

The full list is in [CHANGELOG.md](CHANGELOG.md).

## What you can do

- **Text people.** Mandy, Cal, Dunk and Vicki talk back, come hang out and fight beside you.
- **Run drugs** for Pete through the swamp at night, with cops and airboats after you.
- **Own drug businesses:** buy the place, keep it supplied and sell the goods at the Key Lento garage.
- **Hire Merryweather**, from one watchman to a black ops team.
- **Control the weather**, including hurricanes that flood the streets.
- **Buy, rent out and sell property** on Shillow.
- **Buy cars and boats**, and have your boats put in the water near you.
- **Gamble** in the casino: slots, roulette, cards and horses.
- **Bank** at the Bank of Hialeah, where your earnings land and your purchases are paid from.

| | |
|---|---|
| ![Hurricane](docs/images/hurricane.jpg) | ![Crew](docs/images/crew.jpg) |
| ![Run drugs](docs/images/run-drugs.jpg) | ![Market](docs/images/market.jpg) |
| ![Property](docs/images/property.jpg) | ![Casino](docs/images/casino.jpg) |

## Install

This repository is the source code. To play, you need the built mod (`phonemod-v7.dll`, `casino.dll`, `pandamart.ini` and the `catalog` folder).

1. Close the game and back up your saves.
2. Turn on native mods in VODKA.
3. Take any other PandaMart DLL out of the `mods` folder.
4. Copy the mod's `mods` folder into the folder that holds `vodka.exe`.
5. Enable `phonemod-v7.dll` and `casino.dll` in VODKA's Mods tab.
6. Start story mode, open the phone and choose **VC Network**.

Offline story mode only. Made for game build 1794606036. You need your own copy of the game.

Prices and switches are in `mods/pandamart.ini`.

## Build

You need the Rust version named in `rust-toolchain.toml`, its Rust source (`rust-src`), and a MinGW-w64 toolchain for the Windows target.

Run the tests (Linux):

```sh
cd pengvin
cargo test --workspace
```

Build the two Windows DLLs, from the top folder:

```sh
export RUSTC_BOOTSTRAP=1
cargo build --release -Zbuild-std=std,panic_unwind --target x86_64-pc-windows-gnu -p phonemod
cargo build --release -Zbuild-std=std,panic_unwind --target x86_64-pc-windows-gnu -p casino
```

Copy them out of `target/x86_64-pc-windows-gnu/release/` as `phonemod-v7.dll` and `casino.dll`. The default settings file is `apps/larp/pandamart.ini`. The catalog photos are not in this repository.

## Where things are

| Path | What |
|---|---|
| `apps/larp/src/shop*.rs` | What each app does in the game |
| `crates/larp-hle/src/settings/` | The phone app's pages |
| `crates/larp-gpu/src/phonescreen/` | How the pages are drawn, and the icons |
| `apps/casino/` | The casino |
| `apps/phonemod/` | The mod's DLL |
| `crates/modsig/` | Finding the game's functions |
| `pengvin/` | The tests |

The rest is VODKA's code, which the mod is built on. Its own README is in [docs/VODKA-README.md](docs/VODKA-README.md).

## Contributing

It's open source and contributions are welcome. Open an issue with what happened, what you expected and the part of `data/phonemod.log` from that moment, or send a pull request.

I spent hours building and debugging this with vibe coding.

## Credits and license

- [PandaMart](https://github.com/Leering/PandaMart) by Leering
- [VODKA](https://github.com/skuza-oss/vodka) by skuza
- [VISE](https://github.com/letilav0/VISE) by letilav0 and [Kerosene](https://github.com/ACDevkit/Kerosene) by ACDevkit
- Merge Da Bags by NaveeleaL, for how stash bags work
- "Open GTA 6 Map" by fbritoferreira (CC BY 4.0), for the coast places

Licensed under [GPL-3.0-or-later](LICENSE). PandaMart's own files are MIT ([LICENSE-PandaMart-MIT.txt](LICENSE-PandaMart-MIT.txt)). Full credits are in [NOTICE.txt](NOTICE.txt).

Not connected with or approved by Rockstar Games or Take-Two. No game files are included.
