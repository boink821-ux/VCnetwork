# Changelog

## 2.0.0

### New
- **Ranks and respect.** Eight ranks, Prospect to Kingpin. Higher ranks get better prices, bigger deals and fewer robberies. A bar at the top left shows it, and "Your rank" in Underworld explains it. Off with `ranks = 0`.
- **Brian's big jobs**, from Soldier on: the Vice Dale Coast Guard station, the Mile Zero air base and, once only, the Hamlet police station. The first two change each time. Skeeter pays more than the game's own fences.
- **The IAA Agent**, after all three big jobs: get to 5 stars, then get away. Up to $5,000,000 and a bonus the first time.
- **The backpack.** Job goods and lab goods go in it. Put it in a trunk, take it out again, and find it on the map.
- **Cooks for hire** at the three labs, for 25% of what they made.
- **Jim Bob** sells for the meth lab and **Jeff** for the acid lab.
- **A buyer in Port Gellhorn** who takes the whole bag, like the one in Key Lento.
- **La Casita:** a crate with the stock, and a security upgrade with three guards.
- **Bank of Hialeah money on the screen**, under the game's own money lines. Off with `bank_money = 0`.
- **Jail bond** in Grifter & Grifts, only with the mod Leonida Law.

### Changed
- **The police are out.** Traffic stars, Highway Patrol, speed traps, longer chases, busted fines and the speedometer moved to a mod of their own, Leonida Law. Without it the game's normal police are back.
- **Silk Alley** is redesigned, with your labs, your bag and your orders in one app. The Empire app is part of it.
- La Casita's dealer is called Raymond. The game's own Tyrone keeps his name.
- Wholesale bags are gone. The whole backpack sells at once in Key Lento or Port Gellhorn. Old bags go back into stock.
- Juan sells supplies only. What he sold you before can still be sold.
- Waning Sands House costs $350,000, was $140,000.
- Prompts stay at the thing they are for, and "Hold Y" fills up while you hold it.
- The next buyer at La Casita comes right after the last one.

### Fixed
- Arrow keys and controllers on VODKA's Native renderer.
- A friend who stood around in a fight instead of helping.
- The stash value lay over the bank money.

### Removed
- Street pickups, from the 1.9.1 beta.

## 1.9.1 beta (test build dev349)

Not tested in the game yet.

### Fixed
- **VODKA's Native renderer:** arrow keys and controllers should work in the VC Network menu. Native never uses the controller library the mod listened to, so no press reached the menu. Nothing changes on the Legacy renderer or LarpMoreBetter.

### New
- **Street pickups** at some corners at night. The screen goes black, nothing is shown. Off with `street_pickups = 0` or in the Settings app, on the Nightlife page.

## 1.9.0

### New
- **Harder police.** Speeding, the wrong side of the road or a red light gives a star if a cop sees it. Long chases go up to 3 stars, hiding takes longer, police cars keep up, and getting busted costs a fine, cash and drugs. Not in story missions.
- **Leonida Highway Patrol.** Speed traps on highways, a trooper who waits ahead after long speeding, and 2 or 3 more as backup.
- **Getting drunk.** Jason stumbles, falls, talks, pisses (LT and Y) and throws up. He sobers up slowly, and eating or sleeping ends it.
- **VC Network on Jason's computer** in Waning Sands House, with the **Master Terminal** that shows the whole empire on one screen.
- **Settings app** for the police, driving, drinking, prices and more.
- **Waning Sands House**, $140,000, with a garage, driveway, couch, TV, fridge and computer. Eight more homes can be turned on in `pandamart.ini`.
- Leonida Keys Trailer has a couch and a parking spot where cars stay.
- Homes can be sold when another one is owned.
- 71 more cars and bikes with photos, a speedometer, calmer steering on a controller, and driving with the app open.

### Changed
- **Hurricanes** are half an in-game day: flooded streets, a power cut, panic, no emergency services, and an alert with sound on Jason's phone.
- **Blackjack** has real card looks and two side bets, Pair and 21+3.
- Homes use the game's own Sleep, Alarm and wardrobe menus.
- A load starts at the bed he last slept in, if the save was made near it.
- Bayside Apartment costs $180,000, was $465,000.
- Silk Alley's buyers use the game's own LT prompt and stand in better places. "Fly it north" always shows, and says if the airfield is missing.
- The Assassination Market has a new look, and the Market's pages are sorted by type.

### Fixed
- A crash when another save was loaded in a storm, and a freeze when Jason said a drunk line.
- Lag and flickering water in hurricanes.
- Pink hair in the wardrobe.
- Sold cars stayed on the map, and called cars had no icon.
- Two house icons on top of each other.
- A buyer's text could stay on screen.
- Sleep prompts in places that aren't his.
- Parked cars stood sideways after a load.
- Friends stood around with guns out, or shot at cops while he was hiding.

### Removed
- "Make it your main home" and its cash stash. The game's own stash in Jason's house stays.
- The "Change station" button at La Casita.

## 1.8.0

### New
- **La Casita.** A trap house in Underworld for $60,000. Cook crack by hand, 28 g a batch, with supplies from Juan. Tyrone sells it and leaves the cash on the kitchen counter, buyers walk up to the front door, or you deliver it all over the map.
- **Drug flights.** Fly crack, meth, acid or anything from Juan from Southpoint Airfield to Wild Hog Airfield or Lummox. One sale a day. The more the load pays, the lower you must fly (250, 200 or 150 feet, or 4 stars) and the likelier it is a robbery (1 in 4, 1 in 3 or 1 in 2).
- **Wholesale.** Lab stock goes in a bag at the lab and sells all at once at the Key Lento garage.
- **Meth is cooked by hand**, 40 g a batch, and can be sold on Silk Alley.
- **Thorpe Adventures**, an airboat tour business: $160,000, $4,600 a day.
- **The Accountant** texts every morning what each business paid.
- **The Y Hotel suite** for rent from Chapter 5 on, $3,000 per in-game day.
- **Real time** in Weather & Time: the game clock follows the computer's.
- New messages show as bubbles, and friends text by themselves.
- Lucia texts when the mod GTA: The World Is Yours is installed.

### Changed
- Silk Alley has a new market look with photos, and each drug's page says how it is sold.
- Street prices, both labs' prices, and the risk of a deal, which goes up with its pay. Robbers bring armed friends.
- Friends are the game's own companions. Knocked out ones go to the hospital.
- RydeMe and taxi drivers put you out while you carry drugs.
- Brian's runs pay half.
- Southpoint Airfield has its own tab in Homes & Storage.

### Fixed
- "Startup check failed" on LarpMoreBetter together with VISE.
- Targets in the Assassination Market changed clothes in plain sight.
- A knocked out robber kept your drugs.
- Friends drowned.

### Removed
- Westline Warehouse and Northwood Sawmill. Their price, upgrades, stock and supplies are paid back when you load your save.

## 1.7.1

### Fixed
- **Moving money from the Bank of Hialeah to BuckMe works again when BuckMe is almost empty.** It said "Could not verify your bank account", for example with the save that comes with GTA: The World Is Yours. No money was lost: it is still in the Bank of Hialeah, so move it again after you update. Your accounts are found by whose bank they are in now, not by their amounts.

## 1.7.0

### Fixed
- **LarpMoreBetter 0.9.** The app didn't open from the phone, businesses and drug businesses were off, and the controller didn't reach the app. Players confirmed the fix on LarpMoreBetter 0.9.1. The same file works on VODKA and LarpMoreBetter.
- Armed targets in the Assassination Market who stand still fight back now.
- The fire truck can be delivered.

### New
- Armed targets and bodyguards notice you when you walk up with a gun in your hand. A bar fills, and when it's full they attack.
- Refuel the boat you're in from the Garage app, at real fuel prices.
- One Hold Y at the buyer sells every stash bag you carry, and a ring fills round the button.
- Vice Millions takes $10,000 to $100,000 in the High Roller room, with its own bigger jackpots.

### Changed
- 15 cars that were far too cheap cost more, and selling a vehicle pays 70% instead of half. Auction vehicles still pay half.
- **The Pegassi Penthouse is only for sale together with the mod "GTA: The World Is Yours".** There you get the game's own elevator, balcony, closet and bed. Without that mod it isn't in VC Network. If you bought it here, today's price is paid back. If you rent it, the rent ends and the deposit comes back.

### Removed
- **The cruise ship.** If you bought it, its price and the price of its upgrades are back in your bank when you load your save.

## 1.6.1

### Removed
- The Submersible. The game has no model of it, so it could be bought but never called. If you bought it, the money is back in your bank when you load your save.

### Fixed
- A boat the game can't make no longer says there is no clear water.

## 1.6.0

### New
- **Cars stay at Jason's house.** Park within 80 m of it and the car is still there after you load your save, up to 8 cars.
- Six more boats in the Market: Blade 500, Clarion, Nagasaki Tao, Dingus Garda, Rugger Cretacean and the Inflatable Towring.

### Changed
- **Brian's runs.** Bales are spread out, some land on the shore, and you have one in-game day. Each bale can bring the cops. The Kingfishers come on every run in different numbers, and they aren't marked on the map.
- Assassination Market: the two military targets at the Mile Zero air base are Tier 4 now and pay $50,000 to $75,000.

### Removed
- The Sunrise RV Park Trailer business. If you owned it, you get back what you paid for it, its upgrades and its stock.

### Updating from 1.5.0
- Copy the new files over the old ones. Skip `pandamart.ini` to keep your own prices. The old Brian run settings (`pete_cops_percent`, `pete_kingfishers_percent`, `pete_cocaine_trouble_percent`) no longer do anything.

## 1.5.0

### New
- **Assassination Market** in Underworld. Pick a target by photo, see how far away they are, then find them. Some are armed or have bodyguards. Tier 1 pays about $5,000, Tier 4 up to $75,000. Three jobs open the next tier.
- **Vice Millions** in the casino: slots with three jackpots that keep growing. Bets from $100 to $2,500.
- The acid lab has its own map icon.
- A sound when you switch apps on the phone.

### Changed
- **The casino is part of VC Network now.** `casino.dll` is no longer needed. Take the old one out of your `mods` folder.
- Bayside Apartment and the Pegassi Penthouse are on for new installs. If you keep your old `pandamart.ini`, it keeps your own setting.
- Bayside Apartment works as a real safehouse while you rent or own it: tidy rooms, bed and wardrobe.
- Homes don't need Chapter 1 Forever.

### Fixed
- Money moved from the Bank of Hialeah to BuckMe didn't show in BuckMe and sent no message.
- "Deposit all" kept taking a few dollars at a time.
- Bags at the Cottonmouth Meth Lab got stuck under the oven.
- Two icons at Bayside Apartment.
- Friends and guards got scared when you robbed a store.
- A rare crash at game start with Chapter 1 Forever installed.
- Progress of a deleted save could show up in a new game.
- The ViceHook popup.

### Updating from 1.4
- Delete `casino.dll` from `mods`, then copy the new files over the old ones. Skip `pandamart.ini` if you changed your prices.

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
