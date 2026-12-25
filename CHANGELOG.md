# Changelog

## 1.4.1

### Fixed
- **LarpMoreBetter.** VC Network turned itself off there, so no apps showed up. LarpMoreBetter hooks `PLAYER_PED_ID` before it loads mods, and VC Network refused a function that already had a hook. Now it runs in front of the other hook (`crates/phonemod-loader`). Not tested in the game yet.
- Chapter 1 Forever: in a brand-new game, ATMs and RydeMe could stay switched off.

### Changed
- A longer install guide. The licences and source are in a folder of their own in the zip.

## 1.4

### New
- **Garage app.** Everything you own in one place, sorted by cars, bikes, trucks, military, aircraft and boats. Call it, or sell it. It shows how many garage spots you have free, and where the police have a vehicle they impounded.
- **Surplus State Vehicle Auctions** in the Market. Bid on military and state vehicles or buy them now. The APC and Ridgway are new. They're too big for a garage, so VC Network keeps them and a driver brings them to you for a fee.
- **Silk Alley.** Order from Juan Gomez and sell to strangers in person. Some of them are cops, and some will rob you.
- **The Cottonmouth Meth Lab**, which you run yourself.
- **The acid lab** in Key Lento. Buy it or rent it from Brian. Cops and thieves can come for it.
- **DWNPLY** is a new friend you can text.
- A Help app that explains every app.
- Save and quit from the phone.
- Bayside Apartment and the Pegassi Penthouse can be rented as well as bought (both are off until you turn them on in `pandamart.ini`).
- Works with Chapter 1 Forever, a separate mod in `apps/chapter1forever`. While that mod keeps your save in Chapter 1, Donnie's trailer isn't for sale.

### Changed
- Fewer apps: 11 in all. Dock Tease is part of Garage, My Business is part of ZitBuySell, Silk Alley is in Underworld and Wait is in Weather & Time.
- The airfield is now Southpoint Airfield, sold with the garages. Your aircraft comes out on the runway.
- Brian gives the bale jobs now, not Pete.
- Contact pictures are read from your own copy of the game.
- The Sunrise RV Park trailer pays more, and its supplies cost more.

### Fixed
- Friends kept pulling out and putting away their guns, ran around, or disappeared and came back.
- Vehicles, aircraft and boats the mod brings you count as yours, and any police tracker comes off.
- A vehicle that cost $1 couldn't be sold.

### Removed
- The Radio app, Merryweather, and Lucia's texts. She no longer comes after you.

## 1.3 beta

### New
- **The Market has a new look.** Dark purple with a pink and orange glow, big photos on each car's page, and smaller rows so about eight cars fit on screen. Homes and businesses match it.
- **Everything you buy in VC Network is paid from the Bank of Hialeah:** vehicles, homes, businesses, upgrades, Merryweather and Dock Tease fees. The pages show your bank balance, and refunds go back to the bank. Put cash in with Deposit in the Bank app. The casino still uses your cash.
- **One buyer for your loot.** The garage at Key Lento buys everything in the stash bag you're wearing, including the game's own loot like jewelry and marked bills, and takes the bag too. It's always on your map.
- Businesses for sale have their own map icon.
- Your lawyer has a name now: Grifter & Grifts.

### Changed
- Business takings go straight into your bank. You don't have to drive over and collect them any more.
- Dynamic weather rains less. Wet spells are shorter and hurricanes are rare.

### Fixed
- **Selling to a buyer didn't work in 1.2 ("Not sold").**
- Holding a weather could cost a lot of frame time. It checks far less often now.
- Small stutters while the mod looked for beds.
- Friends stop running away from trouble while they're with you.
- The screen flash when using Wait.

### Removed
- Night safe. If you bought any, the money goes back to your bank when you load your save.
- Pets, "Clear the road" and the furniture editor (it was off by default).

### Updating from 1.2
- Deposit some cash in the Bank app before you go shopping, since purchases no longer use the cash on you.
- You can delete the `mods/catalog/pets` folder. Nothing uses it any more.

## 1.2 beta

### New
- The Empire page in Underworld has a new full-screen design. Flip between your places with LB and RB.
- Buying a drug business makes it yours right away, and the gang there leaves you and your guards alone while you're at it. During story missions the gang acts as normal.
- Drug businesses have their own map icon, right at the goods. The GPS route goes there too.
- At Westline and Northwood you can load more goods while already carrying some, up to 99.
- Buyers stay on the map for 30 minutes after you put your drugs in the car.

### Changed
- Three drug businesses are for sale now: Sunrise RV Park Trailer, Westline Warehouse and Northwood Sawmill.
- Northern Weed Grow, June Warehouse, Farm Fix Lab and Palmer Fishing Dock are gone. If you owned one, your money goes back to your bank when you load your save.
- The Leonida Highway Patrol car is gone. If you bought it, $32,000 goes back to your bank.
- You can't sell goods at the business itself any more. Take them to a buyer.
- Merryweather teams have new military looks.
- Guards sprint to catch up when you leave them behind.
- Prompts at businesses sit low, by the goods or the door.

### Fixed
- Selling the drugs on you could also take drugs you had put away.
- A pill you picked up came back while another one vanished, and the whole pile blinked when your Stash Bag came or went.
- The trailer's pills were in the middle of the road. They are in the shed now.
- Merryweather guards who ignored fights now join in.
- Being thrown onto a roof when a guard was brought back to you.
- A guard who gets stuck far from you is replaced.
- The phone stuttered while a VC Network page was open.

### For bug reports
- `phonemod.log` now records each freeze, how long it lasted and whether the mod's scripts caused it.

## 1.1 beta
- Dunk and Vicki as contacts, Merryweather security teams, a copy of Lucia who comes after you, bigger jobs from Pete, and boats you can move or store in Dock Tease.

## 1.0
- First release.
