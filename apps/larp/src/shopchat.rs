//! The texts of the Crew app: Mandy and Cal, free friends who come armed and
//! stay with him (guards' slots of their own, shopguards.rs), and an ex he
//! blocked. This writes both sides of the threads from the lines below, does
//! what he sends, and has them write of what happened. Kept with the save
//! (modsave tag `chat`) as numbers into these lists: new lines go at the end
//! of a list, new kinds at the end of the kinds.

use super::{CAP, HIRED, Here, State, TIERS};
use larp_hle::settings::shop::{self as menu, chat::{self, Contact, Line, Sticker, Who}};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(super) const FRIENDS: usize = CAP - HIRED;
const KINDS: usize = 29;

const ME_HI: usize = 0;
const HI: usize = 1;
const ME_FIGHT: usize = 2;
const FIGHT: usize = 3;
const ME_HANG: usize = 4;
const HANG: usize = 5;
const ME_NICE: usize = 6;
const NICE: usize = 7;
const ME_WAIT: usize = 8;
const WAIT: usize = 9;
const ME_FOLLOW: usize = 10;
const FOLLOW: usize = 11;
const ME_HOME: usize = 12;
const HOME: usize = 13;
const JOINED: usize = 14;
const FOUGHT: usize = 15;
const DOWN: usize = 16;
const RANDOM: usize = 17;
const LEFT: usize = 18;
const ME_DRESS: usize = 19;
// (20: the answer to it.)
/// Small talk: four, each with its answer after it. Two are offered at a time.
const TALK: usize = 21;
const TALKS: usize = 4;

type Said = &'static [(&'static str, Sticker)];

use Sticker::{Beer, Eyes, Heart, Kiss, Laugh, Lips, None as No};

const LINES: [[Said; KINDS]; FRIENDS] = [
    [
        &[("You busy babe?", No)],
        &[("always busy missing you. dinner date or shootout date?", Kiss), ("never too busy for you handsome. whats the plan", Kiss), ("i was literally about to text you", Heart), ("for you? never. for everyone else? always", Lips), ("depends. are you bringing food", Eyes), ("i was busy. then you texted. now im not", Heart), ("who is this. kidding. hi handsome", Kiss)],
        &[("Shootout. Bring the gun", No)],
        &[("ooh my favorite kind of date. omw babe", Eyes), ("bringing both guns and looking cute doing it", Lips), ("nobody messes with you but me. omw", Kiss), ("who hurt you. give me a name", Lips), ("canceling my nail appointment for this. you owe me", Eyes), ("omw. wearing the boots i dont mind getting blood on", Lips), ("ok but i get to do the talking. then the shooting", Heart)],
        &[("Come hang out with me", No)],
        &[("omw babe. do i look cute? trick question", Kiss), ("say no more. save me the front seat", Heart), ("finally. i was getting bored without you", Eyes), ("omw. if youre late i start without you", Kiss), ("yes. but somewhere with ac this time", Heart), ("give me 5 minutes. so 20", Lips), ("omw and i expect to be fed", Eyes)],
        &[("You're the best", No)],
        &[("i know. keep going", Lips), ("stop it, im blushing with a loaded gun", Heart), ("you better mean that babe", Kiss), ("screenshotted. framing it", Heart), ("say it again but slower", Lips), ("wow. who taught you manners. was it me", Eyes), ("you want something dont you", Kiss)],
        &[("Wait here babe", No)],
        &[("fine, but youre buying me tacos after", Heart), ("dont you dare forget me here", Lips), ("ok. miss you already", Kiss), ("im counting. out loud. in public", Eyes), ("if someone cute walks by thats on you", Lips), ("fine. im judging everybody who walks past", Eyes)],
        &[("Come with me", No)],
        &[("lead the way handsome", Eyes), ("right behind you babe", Heart), ("finally. a guy here tried to sell me a crab", Eyes), ("my turn to pick the music", Heart), ("coming. slow down these are heels", Lips)],
        &[("Head home babe", No)],
        &[("ok but text me later. promise", Kiss), ("booo. fine. be safe", Heart), ("im taking your hoodie with me", Lips), ("wow. dumped at the curb. love you anyway", Heart), ("ok but i get the leftovers", Eyes), ("text me when youre home. i mean it", Kiss)],
        &[("Mandy joined you", No)],
        &[("nobody shoots at my man but me", Lips), ("you ok babe? he isnt", Kiss), ("that was kind of romantic", Eyes), ("he said hi to me first. so technically he started it", Lips), ("did you see that shot. im never shutting up about it", Eyes), ("you take me to the nicest places", Heart), ("i just got this jacket cleaned", Lips)],
        &[("ow ow ow. im ok. you owe me flowers", Heart), ("broke a nail AND got shot. call me when youre done", Lips), ("im fine. my outfit is not", Lips), ("tell whoever did that i know where he parks", Eyes), ("ok that hurt. you owe me dinner AND dessert", Kiss)],
        &[("thinking about you. thats it thats the text", Heart), ("driving past our taco place. wish you were here", Eyes), ("you never call me anymore. call me", Kiss), ("saw a car like yours and got excited for nothing", Heart), ("dreamed you forgot my birthday. im mad at you", Lips), ("made dinner. it was cereal", Heart), ("the neighbors are fighting again. i got popcorn", Eyes), ("i parallel parked on the first try. be proud", Heart), ("a pelican stole my sandwich. handle it", Lips), ("what are we. dont answer. just thinking", Eyes), ("my horoscope says avoid you. so when are you coming", Kiss), ("somebody called me maam today. i need revenge", Lips), ("found your hoodie. its mine now", Heart), ("do you think fish know theyre in leonida", Eyes)],
        &[("Mandy went home", No)],
        &[("Change your outfit", No)],
        &[("give me five minutes babe", Lips)],
        &[("What are you up to?", No)],
        &[("lying on the floor. its a whole mood", Lips), ("online shopping with money you dont know about", Eyes), ("spying on the neighbors. she kept the dog", Eyes), ("painting my nails. so this took me 9 minutes", Lips), ("winning an argument in the shower. with you", Kiss), ("waiting for you to text. wow that was easy", Heart)],
        &[("You hungry?", No)],
        &[("i could eat. i could always eat", Heart), ("tacos. if you say salad we are done", Lips), ("yes and im ordering for you this time", Kiss), ("only if its the place with the good chairs", Eyes), ("i already ate. so yes", Lips)],
        &[("Tell me something good", No)],
        &[("you texted first today. im writing it down", Heart), ("i keyed the right car this time", Lips), ("your credit card still works", Eyes), ("nobody has shot at us in hours", Kiss), ("im prettier than yesterday. science", Lips)],
        &[("You vs a gator, who wins?", No)],
        &[("me. and i get a matching bag out of it", Lips), ("depends. did he flirt with you", Eyes), ("gator. i just did my nails", Kiss), ("i dated worse", Lips), ("hold my earrings", Eyes)],
    ],
    [
        &[("Yo you up?", No)],
        &[("barely bro. whats the move", Laugh), ("bro always. what are we doing", No), ("i was napping but like, productively", Laugh), ("yo. define up", Laugh), ("been up since yesterday bro", Beer), ("bro i was just talking about you. to a pigeon", Laugh), ("present", No)],
        &[("I need backup, bring a gun", No)],
        &[("already putting my shoes on. wrong feet. omw", Laugh), ("say less. who are we mad at", No), ("bro i got you. 2 minutes", No), ("bringing the shotgun. and snacks", Beer), ("bro is it that guy. i told you about that guy", No), ("omw. running two yellow lights. orange lights", Laugh), ("finally some cardio", Laugh)],
        &[("Come hang out", No)],
        &[("say less. bringing beers", Beer), ("omw. can we get food tho", Beer), ("hell yeah bro", Beer), ("omw. do we need ice. i got ice", Beer), ("already in the car bro. whose car is this", Laugh), ("yes. dont tell my sister", No), ("omw but we gotta stop for wings", Beer)],
        &[("You're a legend", No)],
        &[("i know bro. tell people", Laugh), ("love you too man. no homework", Laugh), ("put that on my headstone", Beer), ("bro dont. ill cry in this gas station", Laugh), ("get that notarized", Laugh), ("my mom says that too but you mean it", Beer), ("legend with a D average", Laugh)],
        &[("Wait here", No)],
        &[("cool. i saw a bench anyway", No), ("aight. if im asleep just honk", Laugh), ("bet. gonna practice my kickflip. no board", Laugh), ("ok but i cant promise ill be awake", Beer), ("copy that. guarding this sidewalk with my life", No)],
        &[("Let's go", No)],
        &[("right behind you bro", No), ("lets ride", Beer), ("bro i made a friend. hes a dog. ok bye dog", Laugh), ("moving. my leg is asleep tho", Laugh), ("where we going. dont care. lets go", Beer)],
        &[("Head home bro", No)],
        &[("aight. later bro", Beer), ("good. my show is on", Laugh), ("cool im gonna go look at the ocean", No), ("sweet. pizza is still warm probably", Beer), ("later bro. love you. hanging up. this is a text", Laugh)],
        &[("Cal joined you", No)],
        &[("bro that dude was NOT friendly. handled it", Laugh), ("did you see that?? tell me you saw that", Laugh), ("my ears are ringing. worth it", Beer), ("i yelled something cool but the gun was loud", Laugh), ("bro we should get jackets. matching", Beer), ("im 80 percent sure that was the right guy", Laugh), ("thats going in the group chat. we need a group chat", Laugh)],
        &[("bro i got SHOT. im good. kinda cool actually", Laugh), ("walking it off. need a beer and a doctor", Beer), ("bro i saw a light. it was a gas station sign", Laugh), ("im alive. do i get a scar. tell me i get a scar", Laugh), ("ouch. 2 stars. would not recommend", Beer)],
        &[("bro i found a lizard", Laugh), ("do sharks sleep. serious question", No), ("im at the gas station you need anything", Beer), ("bro what if the aliens are also scared of us", Laugh), ("is a hot dog a taco. need answer fast", Laugh), ("i got banned from the mini golf", No), ("bro i can hear colors. ok i need sleep", Laugh), ("got a job. quit the job. good morning", Beer), ("what if we bought a submarine", Laugh), ("there is a gator in the pool. its chill", No), ("i wrote a song. its called gas station. its about you", Laugh), ("do you think birds get tired of flying. walk bro", Laugh), ("found 20 bucks. lost 40. so im down 20", Beer), ("my landlord said we need to talk. moving to your place", Laugh), ("bro the moon is out in the DAY. who approved this", Laugh)],
        &[("Cal went home", No)],
        &[("Bro change your clothes", No)],
        &[("ok ok. this one has fewer holes", Laugh), ("bro these were clean. mostly", Laugh), ("fine. fashion show. dont blink", No)],
        &[("What you up to?", No)],
        &[("staring at the fridge. waiting for new food", Laugh), ("trying to teach a crab to high five", Laugh), ("bro i dont know. i just got here. in my own house", Laugh), ("laundry. so shorts in the sink", Beer), ("napping competitively", Laugh), ("looking for my phone. oh", Laugh)],
        &[("You hungry?", No)],
        &[("bro i was born hungry", Beer), ("ate an hour ago. so yes", Laugh), ("theres a hot dog here with nobodys name on it", Laugh), ("wings. final answer", Beer), ("i got half a sub. been a while tho. you want it", Laugh)],
        &[("Tell me something good", No)],
        &[("they put the fries on TOP of the burger bro", Laugh), ("i got called sir today. by a cop. but still", Laugh), ("found out im allergic to nothing. i checked", Beer), ("you and me. gas station nachos. tonight", Beer), ("i beat a kid at air hockey. he was 9. a win is a win", Laugh)],
        &[("You vs a gator, who wins?", No)],
        &[("we become friends. i got a plan for this", Laugh), ("bro i already lost one shoe finding out", Laugh), ("me. i run zig zag. he runs zig", Laugh), ("whats his cardio like", No), ("gator. but its close. in my heart", Beer)],
    ],
    [
        &[("Dunk. You alive?", No)],
        &[("define alive", Laugh), ("depends who's asking. oh its you. yeah im good", No), ("shh. im hiding. its fine. whats up", Eyes), ("if this is a cop you have to tell me", Eyes), ("yeah man. in a bush. long story", Laugh), ("who gave you this number. oh me. ok hi", Laugh), ("alive and mostly legal", No)],
        &[("I need backup, bring a gun", No)],
        &[("i got a gun. i got like one bullet but i got a gun", Laugh), ("omw. peaches is watching the trailer", No), ("is it the kolts?? please dont be the kolts", Eyes), ("i can bring the gun or the courage. not both", Laugh), ("omw. if i see a kolt im turning around", Eyes), ("sure. can we settle it with a coupon first", Laugh), ("ok but i stand BEHIND you", No)],
        &[("Come hang out", No)],
        &[("hell yeah. hiding out with friends is just hanging out", Beer), ("omw. can we avoid the car wash", No), ("the dunkmaster is on his way", Laugh), ("yes. is there food. is there a back exit", Eyes), ("omw. parking two blocks away. habit", No), ("cool. i brought my own chair", Beer), ("on my way. borrowed a truck. dont ask", Laugh)],
        &[("You're alright, Dunk", No)],
        &[("man nobody ever says that. im gonna screenshot this", Heart), ("a hundred percent alright. ask anybody. not the kolts", Laugh), ("im telling peaches you said that", Beer), ("whats the catch", Eyes), ("my own mom hung up on me today so this helps", Heart), ("thank you for your service. wait thats not it", Laugh), ("put it in writing. my lawyer will want it", Laugh)],
        &[("Wait here", No)],
        &[("cool cool. what if somebody i owe money walks by", Eyes), ("standing still is like my best skill", Laugh), ("ok. if i run its not personal", Laugh), ("im gonna look at this wall so nobody sees my face", Eyes), ("sure. selling a guy some sunglasses anyway", No)],
        &[("Let's go", No)],
        &[("thank god. a guy was looking at me", Eyes), ("right behind you. way behind you if they shoot", Laugh), ("moving. that van has been there a while", Eyes), ("yep. sold the sunglasses", Laugh), ("oh thank god. i told a guy my name was kevin", Laugh)],
        &[("Head home Dunk", No)],
        &[("good. peaches needs her dinner", Heart), ("aight. taking the back roads", No), ("copy. using the window", Laugh), ("later man. if anybody asks i was fishing", Eyes), ("cool. peaches has a guy over. another dog", Laugh)],
        &[("Dunk joined you", No)],
        &[("did i hit him? i had my eyes closed", Laugh), ("im a lover man not a whatever that was", Eyes), ("tell me nobody got the license plate", No), ("i threw the gun at him. was that wrong", Laugh), ("my mullet has a hole in it. MY MULLET", Eyes), ("we good? are we good? im gonna throw up", No), ("im billing you for the bullet. i only had the one", Laugh)],
        &[("im hit im hit. wait. no thats a cramp. ok yeah im hit", Laugh), ("somebody call doctor bill", No), ("tell peaches i love her. ok nvm im up", Heart), ("doctor bill gave me something. i can see tuesday", Laugh), ("im not dead im networking with the floor", Laugh)],
        &[("you wanna buy a boat motor. dont ask whose", Laugh), ("peaches ate something. its probably fine", Eyes), ("new batch today. 100 percent legit. like 80", No), ("if anybody asks i was with you tuesday", Eyes), ("got 40 phone chargers. fell off a truck. gently", Laugh), ("a kolt waved at me. was it a nice wave", Eyes), ("peaches barked at a mailman. he was no mailman", Eyes), ("need a cosigner for a jet ski", Laugh), ("vicki says hi. she said something else but basically hi", Laugh), ("started a podcast. nobody can know its me", No), ("my trailer is leaning. or i am", Laugh), ("if you see my face on a poster thats my cousin", Eyes), ("is it still theft if you put it back broken", Laugh), ("got a haircut. business is shorter. party is the same", Beer), ("who wants a parrot. it knows things about me", Laugh)],
        &[("Dunk went home", No)],
        &[("Change your clothes Dunk", No)],
        &[("these are my clothes", No)],
        &[("What are you doing?", No)],
        &[("nothing. who said i was doing something", Eyes), ("counting money. took four seconds", Laugh), ("hiding in a laundromat. its warm. i like it", Laugh), ("giving peaches a bath. she is winning", Heart), ("selling a guy his own hubcaps", Laugh), ("yoga. ok its lying down but outside", Beer)],
        &[("You hungry?", No)],
        &[("i had a mint tuesday. so yeah", Laugh), ("yes but i cant go in that diner anymore. or that one", Eyes), ("can peaches come. she tips better than me", Heart), ("i know a guy with shrimp. dont ask what hour", Laugh), ("you paying? starving. you not paying? im good", Laugh)],
        &[("Tell me something good", No)],
        &[("my court date got moved. nobody told me where", Laugh), ("i found my other shoe. different shoe. but shoe", Laugh), ("peaches learned sit. she sits on the evidence", Heart), ("nobody followed me today. i think", Eyes), ("im down to only two storage units", Beer)],
        &[("You vs a gator, who wins?", No)],
        &[("gator. put money on it. i already did", Laugh), ("one of em got my cousin. just the hat tho", Eyes), ("id sell him something before he got to me", Laugh), ("me. he cant climb a vending machine", Laugh), ("is he a kolt gator", Eyes)],
    ],
    [
        &[("Hey Vicki", No)],
        &[("hey trouble. what did you break", Laugh), ("make it quick the kid just went down for a nap", No), ("if this is about money i already spent it", Eyes), ("what. nice to hear from you. what", Laugh), ("im on my break. you got till i finish this smoke", No), ("oh look who remembered i exist", Eyes), ("alive. caffeinated. barely", Beer)],
        &[("I need backup, bring a gun", No)],
        &[("finally something fun. omw", Eyes), ("let me find a sitter. ok found one. omw", Laugh), ("who is it and do i already hate them", No), ("oh i been waiting to hit somebody all week", Laugh), ("omw. telling the kid im at the dentist", Laugh), ("bringing my good knife. and the gun. relax", Eyes), ("is it an ex. please let it be an ex", Laugh)],
        &[("Come hang out", No)],
        &[("yes please get me out of this motel", Heart), ("ok but im picking the music", Laugh), ("omw. you owe me a drink from last time", Beer), ("ok. no drama tonight. ok a little drama", Laugh), ("yes. anywhere without a vending machine", No), ("omw. my shift ended an hour ago in my heart", Laugh), ("only if somebody else is driving", Beer)],
        &[("You're the coolest neighbor", No)],
        &[("i know. the bar was on the floor but i know", Laugh), ("aw. you hit your head or something", Eyes), ("careful ill start charging you rent", Laugh), ("gross. thank you. gross", Laugh), ("who died. why are you being nice", Eyes), ("dont make it weird. but same", Heart), ("put that in my tip jar", Laugh)],
        &[("Wait here", No)],
        &[("you got ten minutes then im taking your car", Laugh), ("fine. smoke break", No), ("ok. if a man talks to me hes your problem", Eyes), ("sure let me just grow old here", Laugh), ("fine. im reading the graffiti. its about dunk", Laugh)],
        &[("Let's go", No)],
        &[("took you long enough", No), ("about time. my feet hurt", Laugh), ("coming. the graffiti had bad spelling anyway", Laugh), ("yep. pick up the pace trouble", No), ("lets go before i start caring", Eyes)],
        &[("Go home Vicki", No)],
        &[("ok. text me if you do something stupid. so text me", Laugh), ("night night. lock your door for once", Heart), ("bye. drink some water you look terrible", Heart), ("cool. back to paradise and its one working light", Laugh), ("later. dont die its annoying", Laugh)],
        &[("Vicki joined you", No)],
        &[("ive had worse shifts honestly", Laugh), ("nobody touches my friends. nobody", Heart), ("ok my hands are shaking but that was sick", Eyes), ("i broke a nail and his nose. fair trade", Laugh), ("that was for every table that never tipped", Eyes), ("did we win. it feels like we won", Beer), ("im too old for this. im also amazing at this", Laugh)],
        &[("they got my good shirt. im gonna kill somebody", No), ("im ok. been through childbirth this is nothing", Laugh), ("not in front of my tattoos man come on", Laugh), ("im up. who did that. i just wanna talk", Eyes), ("ow. ok. add it to your tab", Laugh)],
        &[("dunk is outside my door again. come get him", Laugh), ("the ice machine is broken again. welcome to paradise", No), ("bored. do a crime with me", Eyes), ("got a new tattoo idea. its a bat. another one", Laugh), ("kid asked what you do for work. i said weather", Laugh), ("dunk tried to pay me back in batteries", Laugh), ("somebody is singing in room 9. badly. send help", No), ("my car made a new noise. it has a rhythm", Laugh), ("lucia still owes me a lighter. just saying", Eyes), ("the pool is green again. more green", No), ("a guy flirted with me using a coupon. i kept the coupon", Laugh), ("found a gator behind the motel. named him rent", Laugh), ("baby daddy called. i let it ring. felt great", Eyes), ("i cut my own bangs. do not say anything", No), ("if i win the lotto you never met me. ok maybe lunch", Laugh)],
        &[("Vicki went home", No)],
        &[("Change your outfit", No)],
        &[("this is the outfit", No)],
        &[("What are you up to?", No)],
        &[("cleaning. ok looking at the mess", Laugh), ("smoke break. my third first one", No), ("teaching the kid poker. lost a sandwich", Laugh), ("fixing the sink with a fork. its going great", Laugh), ("telling dunk no. its a full time job", Eyes), ("hiding in the bathroom. its my vacation", Laugh)],
        &[("You hungry?", No)],
        &[("i eat standing up over the sink like a queen", Laugh), ("if its got a drive thru im in", No), ("yes. bring something the kid wont lick first", Laugh), ("always. im like a raccoon with bills", Laugh), ("only if we sit down like people", Heart)],
        &[("Tell me something good", No)],
        &[("the ice machine worked. once. i was there", Laugh), ("the kid said a nice thing. then a bad one. but still", Heart), ("i made rent. early. by an hour", Beer), ("dunk wasnt home all day. so peaceful", Laugh), ("found a twenty in my winter coat. its leonida. huh", Laugh)],
        &[("You vs a gator, who wins?", No)],
        &[("me. i got a kid. im not scared of teeth", Laugh), ("gator taps out when i start talking about my week", Laugh), ("i already fight one for my parking spot", No), ("depends if he owes child support", Eyes), ("put it on tv. i need the money", Laugh)],
    ],
];

const NAMES: [(&str, &str); FRIENDS + 1] = [("Mandy", "42470004"), ("Cal", "42470005"), ("Dunk", "dunk"), ("Vicki", "vicki"), ("Lucia", "lucia")];

/// What he can throw at her, and what comes back. Kept with the save by their
/// numbers: new ones go at the end.
const SPATS: [(&str, [&str; 3]); 12] = [
    ("You drive like you're blindfolded", ["says the man who parked in a LAKE", "i drove 11 getaways. you drove us into a burger shot", "i will drive over your foot. slowly. with my eyes OPEN"]),
    ("Mandy is a better shot than you", ["put her on the phone. put her on the phone RIGHT NOW", "tell mandy i said good luck and a roll of quarters", "better shot?? i shot the gun out of a mans HAND jason"]),
    ("Your cooking is a crime", ["you cried when i made that rice. HAPPY tears. liar", "your last meal was gas station eggs. PLURAL", "good. choke. on somebody elses cooking"]),
    ("I kept the good couch", ["i peed on that couch. enjoy", "i know where the couch lives jason", "that couch was stolen anyway. i stole it. its MINE"]),
    ("Prison was more fun than you", ["then go BACK. ill call. i have the number", "you lasted one weekend and cried about the pillows", "you visited me TWICE jason. TWICE"]),
    ("You snore like an airboat", ["i was awake jason. that was me SCREAMING", "you talk in your sleep. want me to tell mandy what you say", "at least i dont drool like a dog with a job"]),
    ("New phone who dis", ["your worst nightmare with good hair", "the reason your tires are flat", "you texted ME you absolute parking cone"]),
    ("I never liked your music", ["you SANG. in the car. with the hand moves. i have video", "your playlist is one song and an ad", "i hope your radio gets stuck on the traffic report"]),
    ("You still owe me 40 bucks", ["i took a BULLET for you. thats 40 bucks", "come get it. bring a helmet", "deduct it from the car i put in the canal"]),
    ("I deleted all our pictures", ["i didnt. im making a calendar. guess which one is january", "good. your forehead was in all of them", "i sent mine to your boss. all your bosses"]),
    ("Even Cal liked me more", ["cal liked the DOG more and we didnt have one", "cal texts me every sunday. ask him. ASK HIM", "cal thinks a lizard is his cousin jason"]),
    ("Bet you miss me", ["i miss my toaster. you i would run over", "i miss the quiet before you started breathing", "like a mosquito misses a windshield"]),
];
/// What she adds now and then.
const MORE: [&str; 5] = ["and ANOTHER thing. never mind. you wouldnt get it", "im not done. im just reloading", "blocking you. unblocking you. so i can be mad", "tell your mother i said hi. SHE is lovely", "dont text me. ...what did you say"];
/// As she sets out.
const COMING: [&str; 12] = ["im coming for you jason. youre cooked", "putting my hair up. you know what that means jason", "dont move. actually RUN. its more fun", "i know where you are. you post EVERYTHING", "tying my shoes. double knots. pray", "im outside. ok not yet. ok NOW im outside", "thats it. im getting in the car. YOUR car", "say goodbye to your knees jason", "im on my way and i skipped lunch. im ANGRY", "turn around. not yet. ok now", "youre done jason. DONE. well done. burnt", "i hope that text was worth it. see you in ten seconds"];
/// After he beat her.
const BEATEN: [&str; 3] = ["im in the HOSPITAL jason. they gave me JELLO", "you put me in the hospital. the gown has DUCKS on it", "guess where i am. ill give you a hint. BEEPING"];
/// From her bed, and once she is out of it.
const WARD: [&str; 7] = ["the doctor says no stress. so stop EXISTING", "my roommate snores WORSE than you. a miracle", "im writing your name on my cast. then hitting it", "the nurse asked for my emergency contact. i said NOBODY", "when i get out of this bed its over for you", "they took my shoes so i cant leave. SMART", "im on so much medicine i almost forgave you. almost"];
const OUT: [&str; 3] = ["guess who got discharged. sleep with one eye open", "im out. they gave me a lollipop and a REASON TO LIVE", "back on my feet. both of them have your name on them"];
/// After she lost him.
const GONE: [&str; 3] = ["you RAN. i saw you. everybody saw you", "my shoes were wrong. next time different shoes", "go ahead. hide. ill wait. i got snacks"];
/// Kinds after the spats' own (a hundred on, to leave them room).
const MORE_AT: usize = 200;
const COMING_AT: usize = 201;
const BEATEN_AT: usize = 202;
const GONE_AT: usize = 203;
const WARD_AT: usize = 204;
const OUT_AT: usize = 205;

fn extra(kind: usize) -> Option<&'static [&'static str]> {
    match kind {
        MORE_AT => Some(&MORE),
        COMING_AT => Some(&COMING),
        BEATEN_AT => Some(&BEATEN),
        GONE_AT => Some(&GONE),
        WARD_AT => Some(&WARD),
        OUT_AT => Some(&OUT),
        _ => None,
    }
}

/// How her visit ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in super::super) enum Rage {
    Beaten,
    Gone,
}

/// Insults it takes.
const ENOUGH: u32 = 1;
/// In the hospital after he beat her, of the game's time.
const WARD_STAY: i64 = 3 * 86_400;
/// The game's clock, as the maker thread last read it.
pub(in super::super) static EPOCH: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

fn epoch() -> i64 {
    EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}

/// Between two visits, and from the last insult to one.
const RAGE_APART: Duration = Duration::from_secs(3 * 60);
const RAGE_AFTER: u64 = 8;

/// Whether she is on her way to him now (until `rage_over`).
pub(in super::super) fn rage_due() -> bool {
    CHATS.try_lock().is_ok_and(|c| c.as_ref().is_some_and(|c| c.lucia.rage.is_some_and(|at| Instant::now() >= at)))
}

pub(in super::super) fn rage_over(how: Rage) {
    with(|c| {
        let l = &mut c.lucia;
        (l.rage, l.heat, l.calm) = (None, 0, Some(Instant::now() + RAGE_APART));
        l.due.retain(|d| d.1 != COMING_AT);
        if how == Rage::Beaten {
            l.ward = Some(epoch() + WARD_STAY);
            l.due.push((Instant::now() + Duration::from_secs(45), BEATEN_AT));
            l.due.push((Instant::now() + Duration::from_secs(150), WARD_AT));
        } else {
            l.due.push((Instant::now() + Duration::from_secs(40), GONE_AT));
        }
    });
}
const INSULTS: usize = 4;

/// The thread with her: (kind, which line): his at twice the spat's number,
/// hers after it, and `MORE_AT`.
#[derive(Clone, Debug, Default)]
struct Spat {
    log: Vec<(u8, u8)>,
    unread: u32,
    due: Vec<(Instant, usize)>,
    turn: usize,
    /// Insults since she last came; when she does; not before this again.
    heat: u32,
    rage: Option<Instant>,
    calm: Option<Instant>,
    /// In the hospital until then, by the game's clock (saved).
    ward: Option<i64>,
}

impl Spat {
    /// The insults offered now.
    fn offers(&self) -> [usize; INSULTS] {
        std::array::from_fn(|i| (self.turn + i) % SPATS.len())
    }

    fn say(&mut self, kind: usize) {
        let n = extra(kind).map_or(if kind % 2 == 1 { 3 } else { 1 }, <[_]>::len);
        let mut v = (luck() % n as u32) as u8;
        // (Not the answer she gave to it the last time.)
        if n > 1 && self.log.iter().rev().find(|l| l.0 == kind as u8).is_some_and(|l| l.1 == v) {
            v = (v + 1) % n as u8;
        }
        self.log.push((kind as u8, v));
        if kind % 2 == 1 || extra(kind).is_some() {
            self.unread += 1;
        }
        let over = self.log.len().saturating_sub(KEEP);
        self.log.drain(..over);
    }

    fn sent(&mut self, reply: usize) -> bool {
        let Some(at) = self.offers().iter().position(|&o| o == reply) else { return false };
        self.turn = (self.turn + at + 1) % SPATS.len();
        self.say(reply * 2);
        self.due.push((Instant::now() + ANSWER, reply * 2 + 1));
        if self.ward.is_some() {
            // (She can only write.)
            if luck() % 5 < 3 {
                self.due.push((Instant::now() + ANSWER * 3, WARD_AT));
            }
            return true;
        }
        if luck() % 5 < 2 {
            self.due.push((Instant::now() + ANSWER * 3, MORE_AT));
        }
        self.heat += 1;
        if self.rage.is_none() && self.calm.is_none_or(|t| Instant::now() >= t) && self.heat >= ENOUGH {
            // (No word of it on the screen: only her text, after her answer.)
            let after = RAGE_AFTER + u64::from(luck() % 4);
            self.rage = Some(Instant::now() + Duration::from_secs(after));
            self.due.push((Instant::now() + Duration::from_secs(after - 4), COMING_AT));
            tracing::info!("chat: Lucia comes in {after} s");
        }
        true
    }

    /// Out of the hospital once it is time.
    fn heals(&mut self, epoch: i64) {
        // (A clock from before she went in is an older save's: out as well.)
        if self.ward.is_some_and(|w| epoch > 0 && (epoch >= w || epoch < w - WARD_STAY - 86_400)) {
            (self.ward, self.heat, self.calm) = (None, 0, None);
            self.due.push((Instant::now(), OUT_AT));
        }
    }

    fn text(k: u8, v: u8) -> Option<(Who, &'static str)> {
        let (k, v) = (usize::from(k), usize::from(v));
        if let Some(all) = extra(k) {
            return Some((Who::Friend, *all.get(v)?));
        }
        let spat = SPATS.get(k / 2)?;
        if k % 2 == 0 { Some((Who::Me, spat.0)) } else { Some((Who::Friend, spat.1.get(v)?)) }
    }

    fn lines(&self) -> Vec<Line> {
        let mut all = if self.log.len() < KEEP { ex() } else { Vec::new() };
        if !self.log.is_empty() && self.log.len() < KEEP {
            all.push(Line { who: Who::Note, text: "You unblocked Lucia", sticker: No });
        }
        all.extend(self.log.iter().filter_map(|&(k, v)| Spat::text(k, v)).map(|(who, text)| Line { who, text, sticker: No }));
        all
    }

    fn save(&self) -> Option<String> {
        (!self.log.is_empty()).then(|| format!("chat ex {} {} {}{}", self.unread, self.turn, self.ward.map_or_else(String::new, |w| format!("h={w} ")), self.log.iter().map(|(k, v)| format!("{k}.{v}")).collect::<Vec<_>>().join(" ")))
    }

    fn parse(lines: &[String]) -> Spat {
        let Some(w) = crate::modsave::tagged(lines, "chat").find(|w| w.first() == Some(&"ex")) else { return Spat::default() };
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        Spat {
            unread: n(1).min(9) as u32,
            turn: n(2) % SPATS.len(),
            ward: w.iter().find_map(|x| x.strip_prefix("h=")?.parse().ok()),
            log: w.iter().skip(3).filter_map(|p| {
                let (k, v) = p.split_once('.')?;
                let (k, v) = (k.parse().ok()?, v.parse().ok()?);
                Spat::text(k, v).map(|_| (k, v))
            }).take(KEEP).collect(),
            ..Spat::default()
        }
    }
}

fn ex() -> Vec<Line> {
    let l = |who, text| Line { who, text, sticker: No };
    vec![
        l(Who::Me, "its over lucia. im breaking up with you"),
        l(Who::Friend, "excuse me??"),
        l(Who::Friend, "over TEXT jason. TEXT"),
        l(Who::Friend, "after i did TIME for you"),
        l(Who::Me, "take care of yourself"),
        l(Who::Friend, "ill take care of ur car. keys are in the canal btw"),
        l(Who::Note, "You blocked Lucia"),
    ]
}

/// Lines kept of a thread.
const KEEP: usize = 14;
const ANSWER: Duration = Duration::from_millis(1_800);
/// They write of a fight at most this often.
const FIGHTS_APART: Duration = Duration::from_secs(150);
/// Out of nowhere, while not with him.
const RANDOM_APART: Duration = Duration::from_secs(45 * 60);

#[derive(Clone, Debug, Default)]
struct Thread {
    log: Vec<(u8, u8)>,
    unread: u32,
    due: Vec<(Instant, usize)>,
    /// How often each kind was said, for the next one of its lines.
    said: [u8; KINDS],
    begun: [bool; KINDS],
    /// Which small talk is offered.
    turn: usize,
    /// Called, and not there yet.
    expected: bool,
    fought: Option<Instant>,
}

#[derive(Default)]
struct Chats {
    all: [Thread; FRIENDS],
    lucia: Spat,
    random: Option<Instant>,
    /// How often each wrote out of nowhere.
    wrote: [u32; FRIENDS],
    photos: Option<Vec<Option<std::path::PathBuf>>>,
}

static CHATS: Mutex<Option<Chats>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Chats) -> R) -> R {
    f(CHATS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Chats::default))
}

fn who(kind: usize) -> Who {
    match kind {
        JOINED | LEFT => Who::Note,
        ME_HI | ME_FIGHT | ME_HANG | ME_NICE | ME_WAIT | ME_FOLLOW | ME_HOME | ME_DRESS => Who::Me,
        TALK.. if (kind - TALK).is_multiple_of(2) => Who::Me,
        _ => Who::Friend,
    }
}

/// Some number, another each time.
fn luck() -> u32 {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() ^ d.as_secs() as u32);
    (t ^ n.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b) >> 9
}

impl Thread {
    fn say(&mut self, friend: usize, kind: usize) {
        let n = LINES[friend][kind].len() as u8;
        // (The first of a session is any of them too.)
        if !std::mem::replace(&mut self.begun[kind], true) && n > 1 {
            self.said[kind] = (luck() % u32::from(n)) as u8;
        }
        self.log.push((kind as u8, self.said[kind] % n));
        // (Another one than now, any of them.)
        self.said[kind] = (self.said[kind] % n + 1 + if n > 2 { (luck() % u32::from(n - 1)) as u8 } else { 0 }) % n;
        if who(kind) == Who::Friend {
            self.unread += 1;
        }
        let over = self.log.len().saturating_sub(KEEP);
        self.log.drain(..over);
    }

    fn later(&mut self, kind: usize, after: Duration) {
        self.due.push((Instant::now() + after, kind));
    }
}

/// What he can send, by whether the friend is with him and waits.
fn replies(friend: usize, hired: bool, waits: bool, turn: usize) -> [usize; 5] {
    let [a, b, c] = if !hired {
        [ME_HANG, ME_FIGHT, ME_HI]
    } else if waits {
        [ME_FOLLOW, ME_NICE, ME_HOME]
    } else if friend == 1 {
        // (Cal's clothes: shopguards.rs `Wear`.)
        [ME_WAIT, ME_DRESS, ME_HOME]
    } else {
        [ME_WAIT, ME_NICE, ME_HOME]
    };
    [a, b, c, TALK + turn % TALKS * 2, TALK + (turn + 1) % TALKS * 2]
}

pub(super) fn fought(friend: usize) {
    with(|c| {
        let t = &mut c.all[friend];
        if t.fought.is_none_or(|at| at.elapsed() > FIGHTS_APART) {
            t.fought = Some(Instant::now());
            t.later(FOUGHT, Duration::from_secs(9));
        }
    });
}

pub(super) fn down(friend: usize) {
    with(|c| c.all[friend].later(DOWN, Duration::from_secs(12)));
}

/// On the hook's thread, ten times a second, with the save read.
pub(super) fn tick(s: &mut State) {
    // (Pete is the first in the list: shopgrouper.rs has his side.)
    let sent = chat::take_sent().and_then(|(to, reply)| {
        if to == 0 {
            super::super::grouper::sent(reply);
        }
        Some((to.checked_sub(1)?, reply))
    });
    let shown = chat::shown();
    let pete = super::super::grouper::contact(shown == Some(0));
    let shown = shown.and_then(|i| i.checked_sub(1));
    with(|c| {
        if let Some((to, reply)) = sent.filter(|x| x.0 < FRIENDS) {
            let (slot, reply) = (HIRED + to, usize::from(reply));
            let hired = s.hired[slot].is_some();
            if replies(to, hired, s.friend_waits[to], c.all[to].turn).contains(&reply) {
                let t = &mut c.all[to];
                if reply >= TALK {
                    // (The one he sent makes room for another.)
                    t.turn = if reply == TALK + t.turn % TALKS * 2 { t.turn + 1 } else { t.turn + 2 };
                }
                t.say(to, reply);
                t.later(reply + 1, ANSWER);
                match reply {
                    ME_FIGHT | ME_HANG => {
                        s.hired[slot] = Some(HIRED + to);
                        s.friend_waits[to] = false;
                        t.expected = true;
                    }
                    ME_WAIT | ME_FOLLOW => {
                        s.friend_waits[to] = reply == ME_WAIT;
                        s.bodies[slot].told_wait = false;
                    }
                    ME_DRESS => s.cal.change = true,
                    ME_HOME => {
                        s.hired[slot] = None;
                        s.friend_waits[to] = false;
                        t.expected = false;
                        t.later(LEFT, ANSWER * 2);
                    }
                    _ => {}
                }
                tracing::info!("chat: {}: he sent {reply} ({}); with him {}", NAMES[to].0, LINES[to][reply][0].0, s.hired[slot].is_some());
            }
        }
        if let Some((_, reply)) = sent.filter(|x| x.0 == FRIENDS) {
            let took = c.lucia.sent(usize::from(reply));
            tracing::info!("chat: Lucia: he sent {reply}: {took}");
        }
        c.lucia.heals(epoch());
        c.lucia.due.sort_by_key(|d| d.0);
        while c.lucia.due.first().is_some_and(|d| d.0 <= Instant::now()) {
            let kind = c.lucia.due.remove(0).1;
            c.lucia.say(kind);
        }
        if shown == Some(FRIENDS) {
            c.lucia.unread = 0;
        }
        for i in 0..FRIENDS {
            let slot = HIRED + i;
            let t = &mut c.all[i];
            if t.expected && s.bodies[slot].here == Here::Yes && !s.bodies[slot].arrives {
                t.expected = false;
                t.later(JOINED, Duration::ZERO);
            }
            let now = Instant::now();
            // (In the order they come due.)
            t.due.sort_by_key(|d| d.0);
            while t.due.first().is_some_and(|d| d.0 <= now) {
                let kind = t.due.remove(0).1;
                t.say(i, kind);
                if kind == RANDOM {
                    s.notices.push(format!("{} texted you. Open Crew in VC Network.", NAMES[i].0));
                }
            }
            if shown == Some(i) {
                t.unread = 0;
            }
        }
        // One of those not with him writes now and then.
        let next = *c.random.get_or_insert_with(|| Instant::now() + RANDOM_APART / 3);
        if Instant::now() >= next {
            c.random = Some(Instant::now() + RANDOM_APART);
            let turn = (0..FRIENDS).min_by_key(|&i| (c.wrote[i], i)).unwrap_or(0);
            c.wrote[turn] += 1;
            if s.hired[HIRED + turn].is_none() && !s.away && c.all[turn].unread == 0 {
                c.all[turn].later(RANDOM, Duration::ZERO);
            }
        }
        let mut all = view(c, s);
        all.insert(0, pete);
        chat::publish(all);
    });
}

fn view(c: &mut Chats, s: &State) -> chat::View {
    let photos = c.photos.get_or_insert_with(|| {
        let dir = crate::shopphone::pictures().join("guards");
        NAMES.iter().map(|n| Some(dir.join(format!("{}.png", n.1))).filter(|p| p.is_file())).collect()
    }).clone();
    let mut all: chat::View = (0..FRIENDS).map(|i| {
        let t = &c.all[i];
        let slot = HIRED + i;
        let hired = s.hired[slot].is_some();
        let now = Instant::now();
        Contact {
            name: NAMES[i].0,
            photo: photos[i].clone(),
            status: status(s, slot, s.friend_waits[i]),
            near: hired,
            lines: t.log.iter().filter_map(|&(k, v)| {
                let (text, sticker) = *LINES[i].get(usize::from(k))?.get(usize::from(v))?;
                Some(Line { who: who(usize::from(k)), text, sticker })
            }).collect(),
            replies: replies(i, hired, s.friend_waits[i], t.turn).map(|k| (k as u8, LINES[i][k][0].0)).into(),
            unread: t.unread,
            typing: t.due.iter().any(|d| who(d.1) == Who::Friend && d.0 < now + ANSWER),
        }
    }).collect();
    let l = &c.lucia;
    all.push(Contact {
        name: NAMES[FRIENDS].0,
        photo: photos[FRIENDS].clone(),
        status: if l.ward.is_some() { "In the hospital" } else { "Mad at you" },
        near: false,
        lines: l.lines(),
        replies: l.offers().map(|k| (k as u8, SPATS[k].0)).into(),
        unread: l.unread,
        typing: l.due.iter().any(|d| d.0 < Instant::now() + ANSWER),
    });
    all
}

fn status(s: &State, slot: usize, waits: bool) -> &'static str {
    if s.hired[slot].is_none() {
        return "Available";
    }
    match s.bodies[slot].here {
        Here::Yes if s.bodies[slot].arrives => "On the way",
        Here::Yes if waits => "Waiting for you",
        Here::Yes => "With you",
        _ if s.away => "Back after the mission",
        _ => match super::OFF_PLACE.load(std::sync::atomic::Ordering::Relaxed) {
            2 | 3 => "Waiting ashore",
            1 | 4 => "Waiting outside",
            _ => "On the way",
        },
    }
}

pub(super) fn save_lines(waits: &[bool; FRIENDS]) -> Vec<String> {
    with(|c| (0..FRIENDS).filter_map(|i| {
        let t = &c.all[i];
        if t.log.is_empty() && !waits[i] {
            return None;
        }
        Some(format!("chat {i} {} {}{}", u8::from(waits[i]), t.unread, t.log.iter().map(|(k, v)| format!(" {k}.{v}")).collect::<String>()))
    }).chain(c.lucia.save()).collect())
}

type Kept = (bool, u32, Vec<(u8, u8)>);

fn parse(lines: &[String]) -> [Kept; FRIENDS] {
    let mut all: [Kept; FRIENDS] = std::array::from_fn(|_| (false, 0, Vec::new()));
    for w in crate::modsave::tagged(lines, "chat") {
        let Some(i) = w.first().and_then(|i| i.parse::<usize>().ok()).filter(|&i| i < FRIENDS) else { continue };
        let said = w.iter().skip(3).filter_map(|p| {
            let (k, v) = p.split_once('.')?;
            let (k, v): (u8, u8) = (k.parse().ok()?, v.parse().ok()?);
            LINES[i].get(usize::from(k))?.get(usize::from(v))?;
            Some((k, v))
        }).take(KEEP).collect();
        all[i] = (w.get(1) == Some(&"1"), w.get(2).and_then(|n| n.parse().ok()).unwrap_or(0).min(9), said);
    }
    all
}

/// Whether each was told to wait.
pub(super) fn restore(lines: &[String]) -> [bool; FRIENDS] {
    let kept = parse(lines);
    with(|c| {
        for (t, k) in c.all.iter_mut().zip(&kept) {
            // The next lines go on from the last ones said.
            let mut said = [0; KINDS];
            for &(kind, v) in &k.2 {
                said[usize::from(kind)] = v + 1;
            }
            *t = Thread { log: k.2.clone(), unread: k.1, said, ..Thread::default() };
        }
        c.random = None;
        c.lucia = Spat::parse(lines);
    });
    kept.map(|k| k.0)
}

/// For the notice of one who was shot.
pub(super) fn name(friend: usize) -> &'static str {
    TIERS[HIRED + friend].name
}

pub(super) fn tell(line: String) {
    menu::status(line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_has_an_answer_and_fits() {
        for (i, all) in LINES.iter().enumerate() {
            for (k, said) in all.iter().enumerate() {
                assert!(!said.is_empty(), "{i} {k}");
                assert!(said.iter().all(|l| l.0.len() <= 60 && l.0.is_ascii()));
                if who(k) == Who::Me {
                    assert_eq!((said.len(), who(k + 1)), (1, Who::Friend));
                }
            }
        }
        for (hired, waits) in [(false, false), (true, false), (true, true)] {
            assert!((0..FRIENDS * TALKS).all(|i| replies(i / TALKS, hired, waits, i).iter().all(|&k| who(k) == Who::Me && who(k + 1) == Who::Friend)));
        }
    }

    #[test]
    fn she_has_an_answer_to_all_of_it() {
        assert!(SPATS.len() * 2 < MORE_AT);
        for (me, hers) in &SPATS {
            assert!(hers.iter().chain([me]).all(|t| t.len() <= 60 && t.is_ascii()));
        }
        let mut s = Spat::default();
        assert!(s.save().is_none() && s.lines().len() == ex().len());
        // Only what is offered, and then others are.
        assert!(!s.sent(INSULTS + 1));
        for _ in 0..30 {
            let k = s.offers()[1];
            assert!(s.sent(k) && !s.offers().contains(&k));
            for (_, kind) in std::mem::take(&mut s.due) {
                s.say(kind);
            }
        }
        assert!(s.log.len() == KEEP && s.lines().len() == KEEP);
        let back = Spat::parse(&[s.save().unwrap()]);
        assert_eq!((back.log, back.turn, back.unread), (s.log, s.turn, 9));
    }

    #[test]
    fn she_comes_after_enough_of_them_and_not_at_once_again() {
        let mut s = Spat::default();
        for _ in 0..ENOUGH {
            assert!(s.sent(s.offers()[0]));
        }
        assert!(s.rage.is_some() && s.due.iter().filter(|d| d.1 == COMING_AT).count() == 1);
        (s.rage, s.heat, s.calm) = (None, 0, Some(Instant::now() + RAGE_APART));
        for _ in 0..20 {
            assert!(s.sent(s.offers()[0]));
        }
        assert!(s.rage.is_none());
        // Beaten: three days in which she only writes, also after a load.
        (s.ward, s.calm) = (Some(1_000 + WARD_STAY), None);
        s.due.clear();
        for _ in 0..20 {
            assert!(s.sent(s.offers()[0]));
        }
        assert!(s.rage.is_none() && s.due.iter().any(|d| d.1 == WARD_AT));
        assert_eq!(Spat::parse(&[s.save().unwrap()]).ward, s.ward);
        s.heals(1_000 + WARD_STAY - 1);
        assert!(s.ward.is_some());
        s.heals(1_000 + WARD_STAY);
        assert!(s.ward.is_none() && s.due.last().is_some_and(|d| d.1 == OUT_AT));
        assert!(s.sent(s.offers()[0]) && s.rage.is_some());
        for kind in [COMING_AT, BEATEN_AT, GONE_AT, WARD_AT, OUT_AT] {
            s.say(kind);
            let (k, v) = *s.log.last().unwrap();
            assert!(Spat::text(k, v).is_some_and(|t| t.0 == Who::Friend));
        }
    }

    #[test]
    fn a_thread_is_kept_with_the_save_and_does_not_grow() {
        let mut t = Thread::default();
        for _ in 0..20 {
            t.say(1, ME_HI);
            t.say(1, HI);
        }
        assert_eq!((t.log.len(), t.unread), (KEEP, 20));
        let first: Vec<u8> = t.log.iter().filter(|l| l.0 == HI as u8).map(|l| l.1).collect();
        assert!(first.windows(2).all(|w| w[0] != w[1]));
        let line = format!("chat 1 1 2 {}", t.log.iter().map(|(k, v)| format!("{k}.{v}")).collect::<Vec<_>>().join(" "));
        let kept = parse(&[line, "chat 9 1 1 0.0".into(), "chat 0 0 0 99.0 1.99 x".into()]);
        assert_eq!(kept[1], (true, 2, t.log));
        assert_eq!(kept[0], (false, 0, vec![]));
    }
}
