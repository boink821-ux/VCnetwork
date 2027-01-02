# VC Network: The Vice City Phone Overhaul

![VC Network](docs/images/cover.jpg)

A phone network for GTA VI story mode on PC, for the unofficial ports VODKA and LarpMoreBetter. Open your phone, pick **VC Network**, and run half the city from it.

> **This is a modified version of [PandaMart v7](https://github.com/Leering/PandaMart) by Leering.** It is not the original. Please don't report its problems to the original authors.

**Status:** in development. The code here is version 2.0.0, and some of it hasn't been fully tested in the game yet. Back up your saves. See [CHANGELOG.md](CHANGELOG.md) for what changed.

**One download for both ports.** Made on VODKA. On LarpMoreBetter it is tested by players (0.9.1), so please report any problems. See [Install](#install).

## Chapter 1 Forever

This source also holds **Chapter 1 Forever** 1.2 (`apps/chapter1forever`), a separate mod that opens later features on a Chapter 1 save. It needs [ViceHook](https://github.com/0x000NULL/vicehook) 0.31.0 or newer.

## Leonida Law

This source also holds **Leonida Law** 1.0.0 (`apps/leonidalaw`), a separate police mod: traffic stops with tickets, the Highway Patrol with rolling speed traps, tougher chases, and a jail you can break out of. It works on its own or with VC Network 2.0.0 or newer. It needs [ViceHook](https://github.com/0x000NULL/vicehook) 0.31.0. Build it with `-p leonidalaw` in place of `-p phonemod`.

## New in 2.0.0

- **Ranks and respect**, Prospect to Kingpin. Higher ranks pay better.
- **Brian's big jobs:** the Coast Guard station, the Mile Zero air base and the Hamlet police station.
- **The IAA Agent**, who pays you to survive 5 stars.
- **Silk Alley, redesigned**, with a backpack for your goods, cooks for hire and sellers at the labs.
- **La Casita** has a stock crate and guards, and there is a buyer in Port Gellhorn.
- Your Bank of Hialeah money shows on the screen.
- **The police are out of this mod.** They moved to a mod of their own, Leonida Law. Without it you get the game's normal police.

## New in 1.9.0

- **Harder police** and the Leonida Highway Patrol, with speed traps and backup.
- **Hurricanes, rebuilt:** flooded streets, a power cut, panic and an alert on the phone.
- **Getting drunk**, with falls, drunk lines and a slow way back to sober.
- **VC Network on Jason's computer**, with the Master Terminal for your whole empire.
- A **Settings** app, so you can change the mod in the game.
- Waning Sands House, a better Leonida Keys Trailer, and homes you can sell.
- Blackjack with real card looks and side bets.
- 71 more vehicles, a speedometer, calmer steering, and driving with the app open.

## New in 1.8.0

- **La Casita**, a trap house: cook crack by hand, let Tyrone sell it, or sell it yourself.
- **Drug flights** from Southpoint Airfield to buyers in the north. Bigger loads are riskier.
- **Silk Alley** has a new market look, and you pick how each drug is sold.
- Cook meth by hand, and sell lab stock wholesale in Key Lento.
- Thorpe Adventures, daily texts from the Accountant, and the Y Hotel suite for rent.
- Real time: the game clock follows your computer.
- Friends follow and fight like the game's own companions.
- The Westline Warehouse and the Northwood Sawmill are gone. Owners get their money back.

## New in 1.7.1

- Moving money from the Bank of Hialeah to BuckMe works again when BuckMe is almost empty. It said "Could not verify your bank account", for example with the save that comes with GTA: The World Is Yours. No money was lost: it is still in the Bank of Hialeah, so move it again after you update.

## New in 1.7.0

- Works with LarpMoreBetter 0.9: the app opens, businesses are on, and the controller works.
- Armed targets fight back, and a bar shows when they notice your gun.
- One Hold Y at the buyer sells every stash bag you carry.
- Refuel your boat from the Garage app, better sell prices, and higher bets in the High Roller room.
- The cruise ship is gone. Buyers get their money back.
- The Pegassi Penthouse needs the mod "GTA: The World Is Yours" now.

## New in 1.6.1

- The Submersible is out of the Market, because the game has no model of it. Buyers get their money back.

## New in 1.6.0

- Cars you park at Jason's house stay there, also after a load.
- Six more boats in the Market.
- Brian's runs are reworked: spread out bales, one day, and rivals every time.

## New in 1.5.0

- The Assassination Market in Underworld: pick a target by photo and hunt them down.
- Vice Millions, casino slots with three growing jackpots.
- The casino is built in. `casino.dll` is no longer needed.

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
- **Work for Brian:** run drugs through the swamp at night, or take his big jobs.
- **Take jobs in the Assassination Market:** pick a target by photo, find them and get paid.
- **Own drug businesses:** a trap house and two labs. Sell on Silk Alley, to the buyers in Key Lento and Port Gellhorn, or by plane up north.
- **Control the weather**, including hurricanes that flood the streets.
- **Buy, rent out and sell property** on Shillow.
- **Buy cars, boats and aircraft**, bid on military vehicles, and call what you own from the Garage app.
- **Gamble** in the casino: slots with growing jackpots, roulette, cards and horses.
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
- VODKA or LarpMoreBetter. LarpMoreBetter 0.9 needs VC Network 1.7.0 or newer.
- You **don't** need VISE or ViceHook.

The only thing you install is the `mods` folder. The `Credits and source` folder is just licences and source code. Nothing in the zip replaces your game or port files.

### VODKA

1. Close the game and back up your saves.
2. If you have an older PandaMart or phonemod file in your `mods` folder, take it out.
3. Copy the `mods` folder from the zip into the folder that has `vodka.exe` in it. Let Windows merge the folders if it asks.
4. Open the VODKA launcher and turn on native mods. In the Mods tab, turn on `phonemod-v7.dll`.
5. Start the game and load your story save.
6. Open your phone and pick **VC Network**.

### LarpMoreBetter

1. Close the game and back up your saves.
2. If you have an older PandaMart or phonemod file in your `mods` folder, take it out.
3. Copy the `mods` folder from the zip into the folder that has `larp-launcher.exe` in it. Don't put it in the `bin` folder.
4. Press Play. Mods load by themselves.
5. Load your story save, open your phone and pick **VC Network**.

### Updating

Delete `casino.dll` from `mods` (the casino is inside `phonemod-v7.dll` now), then copy the new files over the old ones. Skip `pandamart.ini` if you want to keep your own prices and settings.

### VC Network not showing up?

- Make sure `phonemod-v7.dll` is right inside `mods`, not in `mods\mods`.
- Keep only one phonemod file in there.
- Check that your game build is 1.0.2.1.
- On LarpMoreBetter 0.9 you need VC Network 1.7.0 or newer.
- Still nothing? Send `phonemod.log` with your report and say which port you use. It's in your `mods` folder or your port's data folder.

### Settings

Most settings are in the Settings app. All prices and switches are in `mods/pandamart.ini`. Close the game before you edit it.

### Uninstall

Take `phonemod-v7.dll`, `pandamart.ini` and the `catalog` folder out of `mods`.

## Build

You need the Rust version named in `rust-toolchain.toml`, its Rust source (`rust-src`), and a MinGW-w64 toolchain for the Windows target.

Run the tests (Linux):

```sh
cd pengvin
cargo test --workspace
```

Build the Windows DLL, from the top folder:

```sh
export RUSTC_BOOTSTRAP=1
cargo build --release -Zbuild-std=std,panic_unwind --target x86_64-pc-windows-gnu -p phonemod
```

Copy `phonemod.dll` out of `target/x86_64-pc-windows-gnu/release/` as `phonemod-v7.dll`. The default settings file is `apps/larp/pandamart.ini`. The catalog photos are not in this repository.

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

Based on PandaMart by Leering and VODKA by skuza. Everyone else is in [NOTICE.txt](NOTICE.txt).

Licensed under [GPL-3.0-or-later](LICENSE). PandaMart's own files are MIT ([LICENSE-PandaMart-MIT.txt](LICENSE-PandaMart-MIT.txt)).

Not connected with or approved by Rockstar Games or Take-Two. No game files are included.
