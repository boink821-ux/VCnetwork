# VC Network: The Vice City Phone Overhaul

![VC Network](docs/images/cover.jpg)

A phone network for GTA VI story mode on PC, for the unofficial [VODKA](https://github.com/skuza-oss/vodka) port. Open your phone, pick **VC Network**, and run half the city from it.

> **This is a modified version of [PandaMart v7](https://github.com/Leering/PandaMart) by Leering.** It is not the original. Please don't report its problems to the original authors.

**Status:** in development. The code here is version 1.4.1, and some of it hasn't been fully tested in the game yet. Back up your saves. See [CHANGELOG.md](CHANGELOG.md) for what changed.

**Made and tested on VODKA.** Support for LarpMoreBetter is new in 1.4.1, so please report any problems. See [Install](#install).

## Chapter 1 Forever

This source also holds **Chapter 1 Forever** 1.2 (`apps/chapter1forever`), a separate mod that opens later features on a Chapter 1 save. It needs [ViceHook](https://github.com/0x000NULL/vicehook) 0.31.0 or newer.

## New in 1.4.1

- Works with LarpMoreBetter's mod loader. VC Network used to turn itself off there, so no apps showed up.
- A better install guide.

## New in 1.4

- A Garage app with everything you own, boats and aircraft included.
- Auctions for military and state vehicles.
- Silk Alley and Juan Gomez, a meth lab, an acid lab, a Help app, and save and quit from the phone.
- Fewer apps: 11 in all.

## New in 1.3 beta

- A new look for the Market, homes and businesses, with more on each screen.
- Everything you buy is paid from the Bank of Hialeah.
- One buyer at Key Lento takes everything in your stash bag, the game's own loot included.
- Business takings land in your bank by themselves.
- Selling works again. It was broken in 1.2.

The full list is in [CHANGELOG.md](CHANGELOG.md).

## What you can do

- **Text people.** Mandy, Cal, Dunk, Vicki and DWNPLY talk back, come hang out and fight beside you.
- **Run drugs** for Brian through the swamp at night, with cops and airboats after you.
- **Own drug businesses:** buy the place, keep it supplied and sell the goods at the Key Lento garage.
- **Control the weather**, including hurricanes that flood the streets.
- **Buy, rent out and sell property** on Shillow.
- **Buy cars, boats and aircraft**, bid on military vehicles, and call what you own from the Garage app.
- **Gamble** in the casino: slots, roulette, cards and horses.
- **Bank** at the Bank of Hialeah, where your earnings land and your purchases are paid from.

| | |
|---|---|
| ![Hurricane](docs/images/hurricane.jpg) | ![Crew](docs/images/crew.jpg) |
| ![Run drugs](docs/images/run-drugs.jpg) | ![Market](docs/images/market.jpg) |
| ![Property](docs/images/property.jpg) | ![Casino](docs/images/casino.jpg) |

## Install

This repository is the source code. To play, download the mod's zip.

### What you need

- Your own copy of the game, build 1.0.2.1 (1794606036). Offline story mode only.
- [VODKA](https://github.com/skuza-oss/vodka) or [LarpMoreBetter](https://github.com/larp-more-better/larp-more-better). LarpMoreBetter needs VC Network 1.4.1 or newer.
- You **don't** need VISE or ViceHook.

The only thing you install is the `mods` folder. The `Credits and source` folder is just licences and source code. Nothing in the zip replaces your game or port files.

### VODKA

1. Close the game and back up your saves.
2. If you have an older PandaMart or phonemod file in your `mods` folder, take it out.
3. Copy the `mods` folder from the zip into the folder that has `vodka.exe` in it. Let Windows merge the folders if it asks.
4. Open the VODKA launcher and turn on native mods. In the Mods tab, turn on `phonemod-v7.dll` and `casino.dll`.
5. Start the game and load your story save.
6. Open your phone and pick **VC Network**.

### LarpMoreBetter

1. Close the game and back up your saves.
2. If you have an older PandaMart or phonemod file in your `mods` folder, take it out.
3. Copy the `mods` folder from the zip into the folder that has `larp-launcher.exe` in it. Don't put it in the `bin` folder.
4. Press Play. Mods load by themselves.
5. Load your story save, open your phone and pick **VC Network**.

### Updating

Copy the new files over the old ones. Skip `pandamart.ini` if you want to keep your own prices and settings.

### VC Network not showing up?

- Make sure `phonemod-v7.dll` is right inside `mods`, not in `mods\mods`.
- Keep only one phonemod file in there.
- Check that your game build is 1.0.2.1.
- On LarpMoreBetter you need VC Network 1.4.1 or newer.
- Still nothing? Send `phonemod.log` with your report and say which port you use. It's in your `mods` folder or your port's data folder.

### Settings

Prices and switches are in `mods/pandamart.ini`. Close the game before you edit it.

### Uninstall

Take `phonemod-v7.dll`, `casino.dll`, `pandamart.ini` and the `catalog` folder out of `mods`.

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
