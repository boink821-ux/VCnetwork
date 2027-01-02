//! The texts of the Messages app: Mandy and Cal, free friends who come armed and
//! stay with him (guards' slots of their own, shopguards.rs). This writes both sides of the threads from the lines below, does
//! what he sends, and has them write of what happened. Kept with the save
//! (modsave tag `chat`) as numbers into these lists: new lines go at the end
//! of a list, new kinds at the end of the kinds.

use super::{CAP, HIRED, Here, State, TIERS};
use larp_hle::settings::shop::{self as menu, chat::{self, Contact, Line, Sticker, Who}};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(super) const FRIENDS: usize = CAP - HIRED;
const KINDS: usize = 46;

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
// (16: shot, but on his feet again; before the hospital.)
const RANDOM: usize = 17;
const LEFT: usize = 18;
const ME_DRESS: usize = 19;
// (20: the answer to it.)
/// Small talk, each with its answer after it. Two are offered at a time.
const TALK: [usize; 8] = [21, 23, 25, 27, 33, 35, 37, 39];
/// To a text out of nowhere, while that is the last one.
const ME_LOL: usize = 41;
/// Shot down: the note, his word from there, and that he is out.
const WARDED: usize = 43;
const WARD: usize = 44;
const OUT: usize = 45;
/// Cal's word about the acid lab (shopempire.rs); the others say nothing of it.
pub(crate) const LAB_COPS: usize = 29;
pub(crate) const LAB_THIEVES: usize = 30;
pub(crate) const LAB_SAFE: usize = 31;
pub(crate) const LAB_LOST: usize = 32;
const CAL: usize = 1;

type Said = &'static [(&'static str, Sticker)];

use Sticker::{Beer, Eyes, Heart, Kiss, Laugh, Lips, None as No};

const LINES: [[Said; KINDS]; FRIENDS] = [
    [
        &[("You busy babe?", No)],
        &[("always busy missing you. dinner date or shootout date?", Kiss), ("never too busy for you handsome. whats the plan", Kiss), ("i was literally about to text you", Heart), ("for you? never. for everyone else? always", Lips), ("depends. are you bringing food", Eyes), ("i was busy. then you texted. now im not", Heart), ("who is this. kidding. hi handsome", Kiss), ("hey you. took you long enough", Kiss), ("what did you do. you only say hi like that when its bad", Eyes), ("hi. i was just staring at my phone like a normal person", Heart), ("busy looking good. go on", Lips), ("one second im pretending im busy. ok done", Kiss), ("yes i miss you too. thats what you were gonna say right", Heart)],
        &[("Shootout. Bring the gun", No)],
        &[("ooh my favorite kind of date. omw babe", Eyes), ("bringing both guns and looking cute doing it", Lips), ("nobody messes with you but me. omw", Kiss), ("who hurt you. give me a name", Lips), ("canceling my nail appointment for this. you owe me", Eyes), ("omw. wearing the boots i dont mind getting blood on", Lips), ("ok but i get to do the talking. then the shooting", Heart), ("nobody ruins my evening but you. omw", Lips), ("is this a sneakers thing or a heels thing. never mind omw", Eyes), ("you say the sweetest things. loading it now", Kiss), ("omw. try not to get shot before i get there", Heart)],
        &[("Come hang out with me", No)],
        &[("omw babe. do i look cute? trick question", Kiss), ("say no more. save me the front seat", Heart), ("finally. i was getting bored without you", Eyes), ("omw. if youre late i start without you", Kiss), ("yes. but somewhere with ac this time", Heart), ("give me 5 minutes. so 20", Lips), ("omw and i expect to be fed", Eyes), ("omw. act surprised when you see me", Kiss), ("yes. im bringing snacks and opinions", Eyes), ("omw. im already in the car. dont ask why", Heart), ("fine but i pick the radio", Lips), ("you had me at come", Kiss)],
        &[("You're the best", No)],
        &[("i know. keep going", Lips), ("stop it, im blushing with a loaded gun", Heart), ("you better mean that babe", Kiss), ("screenshotted. framing it", Heart), ("say it again but slower", Lips), ("wow. who taught you manners. was it me", Eyes), ("you want something dont you", Kiss), ("stop. ok dont stop", Heart), ("are you dying. are we dying", Eyes), ("best you ever had. finish the sentence", Lips), ("i told my mirror the same thing this morning", Kiss)],
        &[("Wait here babe", No)],
        &[("fine, but youre buying me tacos after", Heart), ("dont you dare forget me here", Lips), ("ok. miss you already", Kiss), ("im counting. out loud. in public", Eyes), ("if someone cute walks by thats on you", Lips), ("fine. im judging everybody who walks past", Eyes), ("ok. if im gone when you get back i got a better offer", Eyes), ("fine. ill just stand here and be gorgeous", Lips), ("hurry up. my ice cream is melting", Heart), ("two minutes. then i start calling your name", Kiss)],
        &[("Come with me", No)],
        &[("lead the way handsome", Eyes), ("right behind you babe", Heart), ("finally. a guy here tried to sell me a crab", Eyes), ("my turn to pick the music", Heart), ("coming. slow down these are heels", Lips), ("finally. i was about to make friends", Lips), ("coming. walk slow so i can look at you", Kiss), ("where are we going. is it illegal. nice", Eyes), ("ok but hold my hand", Heart)],
        &[("Head home babe", No)],
        &[("ok but text me later. promise", Kiss), ("booo. fine. be safe", Heart), ("im taking your hoodie with me", Lips), ("wow. dumped at the curb. love you anyway", Heart), ("ok but i get the leftovers", Eyes), ("text me when youre home. i mean it", Kiss), ("fine. my couch misses me anyway", Heart), ("you get one goodnight text. make it good", Lips), ("ok. dont do anything fun without me", Eyes), ("bye handsome. drive like i like you", Kiss)],
        &[("Mandy joined you", No)],
        &[("nobody shoots at my man but me", Lips), ("you ok babe? he isnt", Kiss), ("that was kind of romantic", Eyes), ("he said hi to me first. so technically he started it", Lips), ("did you see that shot. im never shutting up about it", Eyes), ("you take me to the nicest places", Heart), ("i just got this jacket cleaned", Lips), ("and thats why you text me first", Lips), ("you owe me a drink. a tall one", Kiss), ("is it bad that i had fun", Eyes), ("are you hurt. let me see. ok youre fine", Heart), ("he ruined my hair. so i ruined his day", Lips), ("we should not go back to that street for a while", Eyes)],
        &[("ow ow ow. im ok. you owe me flowers", Heart), ("broke a nail AND got shot. call me when youre done", Lips), ("im fine. my outfit is not", Lips), ("tell whoever did that i know where he parks", Eyes), ("ok that hurt. you owe me dinner AND dessert", Kiss), ("i saw my life flash. you were late in all of it", Heart), ("rude. i was winning", Lips), ("kiss it better. thats doctors orders", Kiss), ("somebody take my picture i look dramatic", Eyes)],
        &[("thinking about you. thats it thats the text", Heart), ("driving past our taco place. wish you were here", Eyes), ("you never call me anymore. call me", Kiss), ("saw a car like yours and got excited for nothing", Heart), ("dreamed you forgot my birthday. im mad at you", Lips), ("made dinner. it was cereal", Heart), ("the neighbors are fighting again. i got popcorn", Eyes), ("i parallel parked on the first try. be proud", Heart), ("a pelican stole my sandwich. handle it", Lips), ("what are we. dont answer. just thinking", Eyes), ("my horoscope says avoid you. so when are you coming", Kiss), ("somebody called me maam today. i need revenge", Lips), ("found your hoodie. its mine now", Heart), ("do you think fish know theyre in leonida", Eyes), ("bought a plant. named it after you. it needs attention too", Heart), ("i told my mom about you. i left out a lot", Lips), ("quick question. how do you get blood out of suede", Eyes), ("thinking of robbing a jewelry store. or just walking by", Kiss), ("the gym put me on hold so i ate a donut", Laugh), ("there is a man on my street selling one shoe", Eyes), ("heard our song at the gas station. we have a song now", Heart), ("my ex liked my picture. his thumb is brave", Lips), ("dont text back. im playing hard to get", Kiss), ("i got a parking ticket so i parked there again", Laugh), ("do we know anybody with a boat. asking for a dress i have", Eyes), ("cooked for real today. the smoke alarm clapped", Heart), ("i look amazing today and nobody is here. tragic", Lips), ("my nail lady says you sound like trouble. i said thanks", Laugh), ("if you had to pick. me or your car. be careful", Eyes), ("i cant sleep. say something boring", Heart), ("saw a couple fighting at the mall. we do it better", Kiss), ("i got sunburned through a window", Laugh), ("i just winked at a cop. for you. youre welcome", Lips), ("be safe out there. thats an order", Heart), ("my phone says i walked 200 steps. to the fridge", Eyes), ("the bird on my balcony has a girlfriend now. good for him", Laugh), ("wear the good shirt next time. you know the one", Kiss), ("found your sunglasses. they look better on me", Lips)],
        &[("Mandy went home", No)],
        &[("Change your outfit", No)],
        &[("give me five minutes babe", Lips)],
        &[("What are you up to?", No)],
        &[("lying on the floor. its a whole mood", Lips), ("online shopping with money you dont know about", Eyes), ("spying on the neighbors. she kept the dog", Eyes), ("painting my nails. so this took me 9 minutes", Lips), ("winning an argument in the shower. with you", Kiss), ("waiting for you to text. wow that was easy", Heart), ("getting ready. for what. no idea", Lips), ("trying on dresses i will take back tomorrow", Kiss), ("burning a candle. and a letter. and a little bit of table", Laugh), ("watching a man parallel park. day two", Eyes), ("making a playlist for the car. your car", Heart)],
        &[("You hungry?", No)],
        &[("i could eat. i could always eat", Heart), ("tacos. if you say salad we are done", Lips), ("yes and im ordering for you this time", Kiss), ("only if its the place with the good chairs", Eyes), ("i already ate. so yes", Lips), ("starving. come fix it", Kiss), ("i want sushi. or a fight. sushi first", Lips), ("are you cooking or are we surviving", Eyes), ("i had a coffee and a grudge for breakfast", Laugh), ("yes. somewhere with tablecloths this time", Heart)],
        &[("Tell me something good", No)],
        &[("you texted first today. im writing it down", Heart), ("i keyed the right car this time", Lips), ("your credit card still works", Eyes), ("nobody has shot at us in hours", Kiss), ("im prettier than yesterday. science", Lips), ("me. im something good", Kiss), ("i saved you the last slice. ok half of it", Heart), ("my ex got towed. i watched the whole thing", Laugh), ("i found a dress with pockets", Lips), ("no sirens for a whole hour. weird right", Eyes)],
        &[("You vs a gator, who wins?", No)],
        &[("me. and i get a matching bag out of it", Lips), ("depends. did he flirt with you", Eyes), ("gator. i just did my nails", Kiss), ("i dated worse", Lips), ("hold my earrings", Eyes), ("gators dont have thumbs. i do", Lips), ("i would talk to him until he left", Laugh), ("i would let you go first. for love", Eyes), ("im wearing him by friday", Kiss), ("we would win. you hold him", Heart)],
        &[],
        &[],
        &[],
        &[],
        &[("Any good gossip?", No)],
        &[("my neighbor has two boyfriends and one parking spot", Eyes), ("my nail lady is dating her landlord. rent is suddenly free", Lips), ("the guy at the gym is wearing a wig. it fell in the pool", Laugh), ("somebody stole the flamingos off the lawn next door. all 9", Eyes), ("people are saying i have a very handsome boyfriend", Kiss), ("my cousin is engaged. again. same guy", Heart), ("the bank lady has a new nose and a new car. think about it", Lips), ("the priest down the road got caught at the dog track", Laugh)],
        &[("Give me some advice", No)],
        &[("never argue in flip flops", Lips), ("when in doubt call me. when not in doubt also call me", Kiss), ("if they say trust me check the trunk", Eyes), ("drink water. and tell me im pretty", Heart), ("smile first. shoot second. or was it the other way", Laugh), ("never date a dj. or a guy who says he knows a dj", Lips), ("always know where the back door is", Eyes), ("go to bed. you look like a raccoon", Heart)],
        &[("How was your day?", No)],
        &[("long. i won two arguments and lost a shoe", Laugh), ("better now", Kiss), ("i returned a dress i wore to three weddings", Lips), ("somebody cut the line in front of me. he wont do it again", Eyes), ("nobody asked me that all week. good. thank you", Heart), ("i sat in traffic so long i made a friend", Laugh), ("perfect hair. nobody to show it to. so bad", Lips), ("boring without you. dont let it go to your head", Heart)],
        &[("Truth or dare?", No)],
        &[("dare. always dare. what kind of question is that", Lips), ("truth. i like you more than the car. barely", Kiss), ("dare. but im picking it and youre doing it", Eyes), ("truth. i have never paid for parking", Laugh), ("truth. i keep your voicemails", Heart), ("dare. i already did it. dont check the news", Lips), ("truth. i read your texts to my friends out loud", Eyes), ("dare. come over and find out", Kiss)],
        &[("Lol what", No)],
        &[("you heard me", Lips), ("dont lol me. answer me", Eyes), ("i know. im hilarious", Kiss), ("i just wanted you to text back. it worked", Heart), ("its a long story. there was wine", Laugh), ("ill tell you in person. wear something nice", Lips), ("i said what i said", Eyes), ("laugh all you want handsome. im serious", Kiss)],
        &[("Mandy is in the hospital", No)],
        &[("you got me SHOT. bring flowers. big ones", Lips), ("the gown is ugly and i still look good", Lips), ("the nurse says no visitors. i said no nurse", Eyes), ("im in the hospital. they took my boots. MY BOOTS", Heart)],
        &[("im out. you owe me tacos and an apology", Kiss), ("all patched up. did you miss me", Heart), ("they let me go. i was too much", Lips)],
    ],
    [
        &[("Yo you up?", No)],
        &[("barely bro. whats the move", Laugh), ("bro always. what are we doing", No), ("i was napping but like, productively", Laugh), ("yo. define up", Laugh), ("been up since yesterday bro", Beer), ("bro i was just talking about you. to a pigeon", Laugh), ("present", No), ("yo. my phone is at 2 percent so make it good", Laugh), ("im up. im in a tree tho", No), ("bro i was asleep standing up. its a gift", Laugh), ("always up for you bro. what day is it", Beer), ("who told you i was awake. was it the pigeon", Laugh), ("yo. whatever you heard it wasnt me", No)],
        &[("I need backup, bring a gun", No)],
        &[("already putting my shoes on. wrong feet. omw", Laugh), ("say less. who are we mad at", No), ("bro i got you. 2 minutes", No), ("bringing the shotgun. and snacks", Beer), ("bro is it that guy. i told you about that guy", No), ("omw. running two yellow lights. orange lights", Laugh), ("finally some cardio", Laugh), ("omw. do i need shoes", Laugh), ("nobody touches my best bro. omw", No), ("ok but i get to yell something this time", Laugh), ("chugging this and coming over", Beer)],
        &[("Come hang out", No)],
        &[("say less. bringing beers", Beer), ("omw. can we get food tho", Beer), ("hell yeah bro", Beer), ("omw. do we need ice. i got ice", Beer), ("already in the car bro. whose car is this", Laugh), ("yes. dont tell my sister", No), ("omw but we gotta stop for wings", Beer), ("omw. i got half a pizza and a full heart", Beer), ("bro yes. i was talking to a wall", Laugh), ("on my way. taking the shortcut. its a fence", No), ("omw. can i bring my crab", Laugh), ("hell yeah. i got nowhere to be until i die", Beer)],
        &[("You're a legend", No)],
        &[("i know bro. tell people", Laugh), ("love you too man. no homework", Laugh), ("put that on my headstone", Beer), ("bro dont. ill cry in this gas station", Laugh), ("get that notarized", Laugh), ("my mom says that too but you mean it", Beer), ("legend with a D average", Laugh), ("bro say that again im recording", Laugh), ("you too man. top 3. no top 2", Beer), ("i peaked in 7th grade but thanks", Laugh), ("that got me right in the chest bro", No)],
        &[("Wait here", No)],
        &[("cool. i saw a bench anyway", No), ("aight. if im asleep just honk", Laugh), ("bet. gonna practice my kickflip. no board", Laugh), ("ok but i cant promise ill be awake", Beer), ("copy that. guarding this sidewalk with my life", No), ("cool. me and this cone are gonna bond", Laugh), ("ok. im gonna count seagulls", No), ("wait here like wait here or like go get wings", Beer), ("i was born to stand here bro", Laugh)],
        &[("Let's go", No)],
        &[("right behind you bro", No), ("lets ride", Beer), ("bro i made a friend. hes a dog. ok bye dog", Laugh), ("moving. my leg is asleep tho", Laugh), ("where we going. dont care. lets go", Beer), ("ok ok ok. i lost count of the seagulls anyway", Laugh), ("moving. do i bring the cone", No), ("lets go. i dont even need to know", Beer), ("coming. tie your shoe bro. oh its mine", Laugh)],
        &[("Head home bro", No)],
        &[("aight. later bro", Beer), ("good. my show is on", Laugh), ("cool im gonna go look at the ocean", No), ("sweet. pizza is still warm probably", Beer), ("later bro. love you. hanging up. this is a text", Laugh), ("ok bro. gonna microwave something", Beer), ("which way is home. kidding. kind of", Laugh), ("cool. see you in like an hour probably", No), ("bet. my couch has a me shaped hole in it", Laugh)],
        &[("Cal joined you", No)],
        &[("bro that dude was NOT friendly. handled it", Laugh), ("did you see that?? tell me you saw that", Laugh), ("my ears are ringing. worth it", Beer), ("i yelled something cool but the gun was loud", Laugh), ("bro we should get jackets. matching", Beer), ("im 80 percent sure that was the right guy", Laugh), ("thats going in the group chat. we need a group chat", Laugh), ("bro i did a roll. nobody saw the roll", Laugh), ("we good? ok. my legs are jelly", No), ("i closed my eyes for most of that", Laugh), ("that guy needs a hug. and an ambulance", Beer), ("ok who do we call. nobody? ok cool", Laugh), ("i lost my gum in there bro", No)],
        &[("bro i got SHOT. im good. kinda cool actually", Laugh), ("walking it off. need a beer and a doctor", Beer), ("bro i saw a light. it was a gas station sign", Laugh), ("im alive. do i get a scar. tell me i get a scar", Laugh), ("ouch. 2 stars. would not recommend", Beer), ("tell my crab i love him", Laugh), ("bro the ground here is actually comfortable", No), ("im gonna feel that tomorrow. or right now. yep right now", Beer), ("did i at least look cool", Laugh)],
        &[("bro i found a lizard", Laugh), ("do sharks sleep. serious question", No), ("im at the gas station you need anything", Beer), ("bro what if the aliens are also scared of us", Laugh), ("is a hot dog a taco. need answer fast", Laugh), ("i got banned from the mini golf", No), ("bro i can hear colors. ok i need sleep", Laugh), ("got a job. quit the job. good morning", Beer), ("what if we bought a submarine", Laugh), ("there is a gator in the pool. its chill", No), ("i wrote a song. its called gas station. its about you", Laugh), ("do you think birds get tired of flying. walk bro", Laugh), ("found 20 bucks. lost 40. so im down 20", Beer), ("my landlord said we need to talk. moving to your place", Laugh), ("bro the moon is out in the DAY. who approved this", Laugh), ("bro i waved at a guy for like a minute. it was a sign", Laugh), ("who keeps ice in a freezer. oh wait. everyone", Laugh), ("made a sandwich so good i got sad when it ended", Beer), ("do you have my other sock. serious question", No), ("i think my neighbor is a spy. he has a hat", Laugh), ("bro what if we are the background guys", Laugh), ("i just learned pickles are cucumbers. i need a minute", No), ("its 5 oclock somewhere. im going there", Beer), ("i got stuck in a kids slide. im out now. dont come", Laugh), ("my phone keeps correcting bro to brie. i let it", Laugh), ("a guy sold me a kayak. no paddle. thats extra", No), ("i tried yoga. i live on this floor now", Laugh), ("wings are half price today. this is not a drill", Beer), ("bro a seagull looked me in the eyes and took my fries", Laugh), ("whats your blood type. no reason", No), ("i put my keys somewhere safe. so theyre gone", Laugh), ("if a turtle loses his shell is he homeless or naked", Laugh), ("we should start a band. i got a triangle", Beer), ("i just high fived a cop by accident", Laugh), ("dont eat at the blue truck. trust me. dont", No), ("i set an alarm for nap time and slept through it", Laugh), ("bro the ocean is just soup if you think about it", Laugh), ("thinking about cutting my own hair. talk me out of it", Beer), ("update. i cut my own hair", Laugh), ("you ever smell rain and feel like fighting", No), ("my horoscope said chill. finally some respect", Laugh)],
        &[("Cal went home", No)],
        &[("Bro change your clothes", No)],
        &[("ok ok. this one has fewer holes", Laugh), ("bro these were clean. mostly", Laugh), ("fine. fashion show. dont blink", No)],
        &[("What you up to?", No)],
        &[("staring at the fridge. waiting for new food", Laugh), ("trying to teach a crab to high five", Laugh), ("bro i dont know. i just got here. in my own house", Laugh), ("laundry. so shorts in the sink", Beer), ("napping competitively", Laugh), ("looking for my phone. oh", Laugh), ("watching a guy fix my roof. i dont have a roof guy", Laugh), ("building a raft. dont ask how long", No), ("grilling. inside. its fine. window is open", Beer), ("playing chess with a kid. he brought his own clock", Laugh), ("trying to get a chip out of the couch. its personal", Laugh)],
        &[("You hungry?", No)],
        &[("bro i was born hungry", Beer), ("ate an hour ago. so yes", Laugh), ("theres a hot dog here with nobodys name on it", Laugh), ("wings. final answer", Beer), ("i got half a sub. been a while tho. you want it", Laugh), ("always. gas station sushi. lets live a little", Beer), ("i had cereal with water. so yes. please", Laugh), ("i can be there in 4 minutes with a fork", No), ("bro lets do a buffet until they ask us to leave", Beer), ("i licked a stamp earlier. thats it", Laugh)],
        &[("Tell me something good", No)],
        &[("they put the fries on TOP of the burger bro", Laugh), ("i got called sir today. by a cop. but still", Laugh), ("found out im allergic to nothing. i checked", Beer), ("you and me. gas station nachos. tonight", Beer), ("i beat a kid at air hockey. he was 9. a win is a win", Laugh), ("i parked perfect today. took a picture. wanna see", Laugh), ("free refills bro. think about that", Beer), ("a dog followed me for a mile. felt chosen", No), ("i remembered my password on the first try", Laugh), ("you got a friend with a grill and no plans", Laugh)],
        &[("You vs a gator, who wins?", No)],
        &[("we become friends. i got a plan for this", Laugh), ("bro i already lost one shoe finding out", Laugh), ("me. i run zig zag. he runs zig", Laugh), ("whats his cardio like", No), ("gator. but its close. in my heart", Beer), ("i bite first. he never sees that coming", Laugh), ("depends. land or pool", No), ("gator. but i take his confidence", Laugh), ("neither. we split a rotisserie chicken", Beer), ("bro there is one right here ill ask him", Laugh)],
        &[("yo your lab is about to get raided. go get your stuff out", Eyes), ("bro cops are about to hit your lab. grab the acid and go", No)],
        &[("theyre robbing the lab in key lento bro hurry", No), ("bro some dudes are robbing your lab right now. go go", Eyes)],
        &[("bro you good?? ok good. beers on you", Beer), ("lets gooo. still in business", Laugh), ("bro i almost called my mom. good job", Beer), ("they ran bro. did you see them run", Laugh)],
        &[("damn bro. they got all of it", No), ("its all gone man. sorry bro", Eyes)],
        &[("Any good gossip?", No)],
        &[("the wings guy got fired. he took the sauce recipe bro", Laugh), ("my neighbor has a new boat and no job. im just saying", No), ("the lizard is back. and he brought a girl", Laugh), ("they say the mini golf is haunted. i say good", Beer), ("my landlord wears a toupee. it blew into my yard. i have it", Laugh), ("a guy at the pier swears he saw a mermaid. he was so calm", No), ("somebody proposed at the gas station. she said maybe", Laugh), ("i heard we are cool now. from me. i started it", Laugh)],
        &[("Give me some advice", No)],
        &[("never trust a guy with a clean truck bro", No), ("if you drop food outside its the birds food now. law", Laugh), ("eat before the store. or dont. live", Beer), ("dont fight a man in sandals. he has nothing to lose", Laugh), ("stretch first. i didnt. im on the floor", Laugh), ("if a guy says no refunds bro walk away", No), ("call your mom. and tell her i said hi", Beer), ("never microwave a fish in somebody elses house", Laugh)],
        &[("How was your day?", No)],
        &[("good i think. i missed the middle of it", Laugh), ("i got a free soda. so a 10", Beer), ("weird. a guy thanked me and left", No), ("i lost a race to a lady with a stroller", Laugh), ("pretty busy. i sat down twice", Laugh), ("best day ever. nothing happened", Beer), ("i got lost in a parking lot. made it home tho", No), ("i fixed the sink. now the shower is the sink", Laugh)],
        &[("Truth or dare?", No)],
        &[("dare. i already took my shirt off", Laugh), ("truth. i dont know what taxes are", No), ("truth. i told people you taught me to fish. you didnt", Laugh), ("dare. can it be food", Beer), ("truth. i cried at a truck commercial", Laugh), ("dare. ok i did it. am i allowed back in the store", Laugh), ("truth. i still got your charger. two of them", No), ("dare. but i gotta be home by never", Beer)],
        &[("Lol what", No)],
        &[("bro im serious", Laugh), ("i dont know man. it just came to me", No), ("dont laugh. ok laugh", Laugh), ("ill explain over beers", Beer), ("thats what the lady said too", Laugh), ("read it again but slower", No), ("i forgot what i was talking about", Laugh), ("its deep bro. sit with it", Laugh)],
        &[("Cal is in the hospital", No)],
        &[("bro im in the hospital. they have jello", Laugh), ("i got a bracelet with my name on it bro. vip", Laugh), ("doctor says no beer. need a new doctor", Beer), ("bro the bed goes up AND down", Laugh)],
        &[("im out bro. i kept the gown", Laugh), ("free man. they found a lizard in my pocket", Laugh), ("all good bro. lets get wings", Beer)],
    ],
    [
        &[("Dunk. You alive?", No)],
        &[("define alive", Laugh), ("depends who's asking. oh its you. yeah im good", No), ("shh. im hiding. its fine. whats up", Eyes), ("if this is a cop you have to tell me", Eyes), ("yeah man. in a bush. long story", Laugh), ("who gave you this number. oh me. ok hi", Laugh), ("alive and mostly legal", No), ("whos asking. oh. hey", Eyes), ("yeah. one eye open. always", Laugh), ("im here. im not HERE here. but im here", No), ("wrong number. wait no. hi", Laugh), ("hey man. you got ten bucks", Beer), ("say something only you would know", Eyes)],
        &[("I need backup, bring a gun", No)],
        &[("i got a gun. i got like one bullet but i got a gun", Laugh), ("omw. peaches is watching the trailer", No), ("is it the kolts?? please dont be the kolts", Eyes), ("i can bring the gun or the courage. not both", Laugh), ("omw. if i see a kolt im turning around", Eyes), ("sure. can we settle it with a coupon first", Laugh), ("ok but i stand BEHIND you", No), ("ok. im bringing a bat. its a lamp. its a lamp", Laugh), ("do they know my face. omw either way", Eyes), ("omw. if we win you never saw me shake", No), ("you sure you texted the right guy. ok omw", Laugh)],
        &[("Come hang out", No)],
        &[("hell yeah. hiding out with friends is just hanging out", Beer), ("omw. can we avoid the car wash", No), ("the dunkmaster is on his way", Laugh), ("yes. is there food. is there a back exit", Eyes), ("omw. parking two blocks away. habit", No), ("cool. i brought my own chair", Beer), ("on my way. borrowed a truck. dont ask", Laugh), ("omw. act like you dont know me for the first minute", Laugh), ("yes. i got two warm beers and a story", Beer), ("coming. is there a camera there. which wall", Eyes), ("sure. i was only hiding for fun anyway", No), ("omw. i might bring merchandise", Laugh)],
        &[("You're alright, Dunk", No)],
        &[("man nobody ever says that. im gonna screenshot this", Heart), ("a hundred percent alright. ask anybody. not the kolts", Laugh), ("im telling peaches you said that", Beer), ("whats the catch", Eyes), ("my own mom hung up on me today so this helps", Heart), ("thank you for your service. wait thats not it", Laugh), ("put it in writing. my lawyer will want it", Laugh), ("careful man ill name a dog after you", Heart), ("did vicki put you up to this", Eyes), ("finally some good press", Laugh), ("that goes on the resume. thats the resume", Beer)],
        &[("Wait here", No)],
        &[("cool cool. what if somebody i owe money walks by", Eyes), ("standing still is like my best skill", Laugh), ("ok. if i run its not personal", Laugh), ("im gonna look at this wall so nobody sees my face", Eyes), ("sure. selling a guy some sunglasses anyway", No), ("ok. im gonna blend in. do i look like a bush", Laugh), ("here? in the open? ok. ok", Eyes), ("sure. ill work the crowd", No), ("fine. if a guy named ray asks im not here", Laugh)],
        &[("Let's go", No)],
        &[("thank god. a guy was looking at me", Eyes), ("right behind you. way behind you if they shoot", Laugh), ("moving. that van has been there a while", Eyes), ("yep. sold the sunglasses", Laugh), ("oh thank god. i told a guy my name was kevin", Laugh), ("go go go. dont look back. i looked back. its fine", Eyes), ("good. i sold a guy a parking spot. we gotta move", Laugh), ("coming. you got a hat i can borrow", No), ("always man. where we going. how fast", Heart)],
        &[("Head home Dunk", No)],
        &[("good. peaches needs her dinner", Heart), ("aight. taking the back roads", No), ("copy. using the window", Laugh), ("later man. if anybody asks i was fishing", Eyes), ("cool. peaches has a guy over. another dog", Laugh), ("home. sure. which one", Laugh), ("ok man. thanks for the company. for real", Heart), ("aight. dont follow me. i mean anybody. in general", Eyes), ("later. i got a guy coming about a fridge", Beer)],
        &[("Dunk joined you", No)],
        &[("did i hit him? i had my eyes closed", Laugh), ("im a lover man not a whatever that was", Eyes), ("tell me nobody got the license plate", No), ("i threw the gun at him. was that wrong", Laugh), ("my mullet has a hole in it. MY MULLET", Eyes), ("we good? are we good? im gonna throw up", No), ("im billing you for the bullet. i only had the one", Laugh), ("i pointed it at him and it went off. thats legal right", Laugh), ("did anybody get that on video. can we buy the video", Eyes), ("im gonna sit down. im already sitting. ok", No), ("ill be honest i was aiming at the tire", Laugh), ("i need a drink and a new identity", Beer), ("you saved my life man. or i saved yours. lets split it", Heart)],
        &[("im hit im hit. wait. no thats a cramp. ok yeah im hit", Laugh), ("somebody call doctor bill", No), ("tell peaches i love her. ok nvm im up", Heart), ("doctor bill gave me something. i can see tuesday", Laugh), ("im not dead im networking with the floor", Laugh), ("is this what insurance is for", Laugh), ("check my wallet. is it still there. ok im fine", Eyes), ("i heard my grandma. she wants her money", No), ("i been hit harder by vicki", Laugh)],
        &[("you wanna buy a boat motor. dont ask whose", Laugh), ("peaches ate something. its probably fine", Eyes), ("new batch today. 100 percent legit. like 80", No), ("if anybody asks i was with you tuesday", Eyes), ("got 40 phone chargers. fell off a truck. gently", Laugh), ("a kolt waved at me. was it a nice wave", Eyes), ("peaches barked at a mailman. he was no mailman", Eyes), ("need a cosigner for a jet ski", Laugh), ("vicki says hi. she said something else but basically hi", Laugh), ("started a podcast. nobody can know its me", No), ("my trailer is leaning. or i am", Laugh), ("if you see my face on a poster thats my cousin", Eyes), ("is it still theft if you put it back broken", Laugh), ("got a haircut. business is shorter. party is the same", Beer), ("who wants a parrot. it knows things about me", Laugh), ("you need a couch? come get it before the owner does", Laugh), ("peaches buried my keys. so i live outside now", Heart), ("a car drove by twice. or it was two cars", Eyes), ("selling ten left gloves. good price", Laugh), ("do you know a notary who doesnt read", No), ("i got a job interview. at my cousins. for my cousins job", Laugh), ("if a man calls about a pontoon i drowned", Eyes), ("peaches has more followers than me. i have none", Laugh), ("sold a mattress to the guy i got it from", Beer), ("is 3 in the morning too early for fireworks", No), ("i put an ad in the paper. the paper called the cops", Laugh), ("who owns the moon. is anybody watching it", Eyes), ("going legit. day one. ok thats enough", Laugh), ("peaches met a horse. shes different now", Heart), ("got a deal on eggs. how many can you hold", Laugh), ("you know anything about bees. fast", No), ("my shadow looked wrong today. watch yours", Eyes), ("somebody stole my stolen bike. what a city", Laugh), ("vicki let me borrow sugar. we are basically married", Beer), ("i got a coupon that expired in 2009. im gonna try it", Laugh), ("if you see a blue van just wave. dont run", Eyes), ("lost a bet with a parrot. long story", No), ("i sell umbrellas now. pray for rain", Laugh), ("thanks for not blocking me man", Heart), ("dentist said no. just no. to all of it", Laugh)],
        &[("Dunk went home", No)],
        &[("Change your clothes Dunk", No)],
        &[("these are my clothes", No)],
        &[("What are you doing?", No)],
        &[("nothing. who said i was doing something", Eyes), ("counting money. took four seconds", Laugh), ("hiding in a laundromat. its warm. i like it", Laugh), ("giving peaches a bath. she is winning", Heart), ("selling a guy his own hubcaps", Laugh), ("yoga. ok its lying down but outside", Beer), ("inventory. its three things. im still counting", Laugh), ("sitting very still. dont type so loud", Eyes), ("teaching peaches to answer the door", Heart), ("putting new stickers on old phones", Laugh), ("waiting on a guy who is waiting on a guy", No)],
        &[("You hungry?", No)],
        &[("i had a mint tuesday. so yeah", Laugh), ("yes but i cant go in that diner anymore. or that one", Eyes), ("can peaches come. she tips better than me", Heart), ("i know a guy with shrimp. dont ask what hour", Laugh), ("you paying? starving. you not paying? im good", Laugh), ("i got a key to a vending machine. come on", Laugh), ("i could eat. i could also run right after", Beer), ("yes but i pick the seat. back to the wall", Eyes), ("starving. peaches ate mine. and the plate", Heart), ("i know a wedding we can walk into", Laugh)],
        &[("Tell me something good", No)],
        &[("my court date got moved. nobody told me where", Laugh), ("i found my other shoe. different shoe. but shoe", Laugh), ("peaches learned sit. she sits on the evidence", Heart), ("nobody followed me today. i think", Eyes), ("im down to only two storage units", Beer), ("i got a clean shirt. smells like somebody elses house", Laugh), ("peaches wagged at me before i had food", Heart), ("i paid somebody back today. felt sick", No), ("found a beer in the couch. still good. its a beer", Beer), ("nobody knocked all day", Eyes)],
        &[("You vs a gator, who wins?", No)],
        &[("gator. put money on it. i already did", Laugh), ("one of em got my cousin. just the hat tho", Eyes), ("id sell him something before he got to me", Laugh), ("me. he cant climb a vending machine", Laugh), ("is he a kolt gator", Eyes), ("i owe a gator money already", Laugh), ("they never blink man. like landlords", Eyes), ("peaches. peaches wins", Heart), ("me if there is a fence. big fence", No), ("i run. he eats the guy i ran past", Laugh)],
        &[],
        &[],
        &[],
        &[],
        &[("Any good gossip?", No)],
        &[("the kolts got a new guy. he cant ride. he has a scooter", Eyes), ("the car wash is a front. the front is also a front", Laugh), ("somebody is stealing copper. bad copper. my copper", No), ("the motel ghost is just a guy named ray", Laugh), ("vicki smiled tuesday. we all saw it", Eyes), ("the mayor bought a jet ski off me. it does not float", Laugh), ("my cousin is out. my other cousin is in. they waved", Beer), ("a guy is going around selling fake fakes", Eyes)],
        &[("Give me some advice", No)],
        &[("never sign anything. never spell your name", Laugh), ("always park facing out", Eyes), ("pay your friends last. they wait", No), ("if it beeps leave it", Laugh), ("never sell to a man with a clipboard", Beer), ("get a dog man. dogs dont testify", Heart), ("two exits. if there is one exit thats a trap", Eyes), ("only carry cash. not a lot. in case its me who robs you", Laugh)],
        &[("How was your day?", No)],
        &[("made 40 bucks. lost a shoe. so i broke even", Laugh), ("quiet. i hate quiet", Eyes), ("i ran twice. once was for exercise", No), ("peaches got a bath. i got a bigger bath", Heart), ("got fired from a place i dont work at", Laugh), ("i sat in a chair i sold a guy. nice chair", Beer), ("a cop said good morning. what did he mean", Eyes), ("great until i got up", Laugh)],
        &[("Truth or dare?", No)],
        &[("dare. truth is how i got in this mess", Laugh), ("truth? is this recorded", Eyes), ("truth. my real name is also dunk. weird right", Laugh), ("dare. nothing with bees again", No), ("truth. youre my emergency contact. sorry", Heart), ("dare. but if i run just let me run", Laugh), ("truth. i never read a contract in my life", Beer), ("neither. thats a trap. who sent you", Eyes)],
        &[("Lol what", No)],
        &[("delete that. delete all of it", Eyes), ("im not joking man i got a warehouse of it", Laugh), ("ok forget i said anything. unless you got cash", No), ("sounded better in my head", Laugh), ("see this is why i text you", Heart), ("shh. not on the phone", Eyes), ("laugh now. you will want one later", Laugh), ("long story. there was a goat", Beer)],
        &[("Dunk is in the hospital", No)],
        &[("im in the hospital. i gave them a fake name. its kevin", Eyes), ("they want my insurance. whats insurance", Laugh), ("somebody feed peaches", Heart), ("the guy in the next bed is a kolt. pray for me", Eyes)],
        &[("im out. used the window. dont ask about the bill", Laugh), ("doctor says im fine. he asked me to leave", Laugh), ("out. selling some bandages if you need any", Eyes)],
    ],
    [
        &[("Hey Vicki", No)],
        &[("hey trouble. what did you break", Laugh), ("make it quick the kid just went down for a nap", No), ("if this is about money i already spent it", Eyes), ("what. nice to hear from you. what", Laugh), ("im on my break. you got till i finish this smoke", No), ("oh look who remembered i exist", Eyes), ("alive. caffeinated. barely", Beer), ("if you need bail im broke", Laugh), ("hey. talk fast im hiding from my boss", No), ("who is this. im kidding. what", Eyes), ("hey. you sound like trouble and its only text", Laugh), ("hey you. you eating enough", Heart), ("its my day off. so four jobs instead of five", Beer)],
        &[("I need backup, bring a gun", No)],
        &[("finally something fun. omw", Eyes), ("let me find a sitter. ok found one. omw", Laugh), ("who is it and do i already hate them", No), ("oh i been waiting to hit somebody all week", Laugh), ("omw. telling the kid im at the dentist", Laugh), ("bringing my good knife. and the gun. relax", Eyes), ("is it an ex. please let it be an ex", Laugh), ("omw. im already mad so this works out", Eyes), ("let me take my earrings off. ok omw", Laugh), ("where and how many. actually dont care. omw", No), ("good. i was about to yell at a microwave", Laugh)],
        &[("Come hang out", No)],
        &[("yes please get me out of this motel", Heart), ("ok but im picking the music", Laugh), ("omw. you owe me a drink from last time", Beer), ("ok. no drama tonight. ok a little drama", Laugh), ("yes. anywhere without a vending machine", No), ("omw. my shift ended an hour ago in my heart", Laugh), ("only if somebody else is driving", Beer), ("yes. first round is on you. second one too", Beer), ("give me five. i gotta find pants without glitter on them", Laugh), ("ok. i could use a friend tonight", Heart), ("omw. if this is a pyramid scheme im leaving", Eyes), ("yes. im wearing slippers. deal with it", Laugh)],
        &[("You're the coolest neighbor", No)],
        &[("i know. the bar was on the floor but i know", Laugh), ("aw. you hit your head or something", Eyes), ("careful ill start charging you rent", Laugh), ("gross. thank you. gross", Laugh), ("who died. why are you being nice", Eyes), ("dont make it weird. but same", Heart), ("put that in my tip jar", Laugh), ("what do you want. how much", Eyes), ("finally somebody said it. took years", Laugh), ("stop im at work. my eyes are sweating", Heart), ("ok thats enough. thank you. enough", No)],
        &[("Wait here", No)],
        &[("you got ten minutes then im taking your car", Laugh), ("fine. smoke break", No), ("ok. if a man talks to me hes your problem", Eyes), ("sure let me just grow old here", Laugh), ("fine. im reading the graffiti. its about dunk", Laugh), ("ill wait. im a mom. waiting is the whole job", Laugh), ("ok but i charge after ten minutes", Eyes), ("fine. leave the keys", No), ("go. ill be here judging peoples shoes", Laugh)],
        &[("Let's go", No)],
        &[("took you long enough", No), ("about time. my feet hurt", Laugh), ("coming. the graffiti had bad spelling anyway", Laugh), ("yep. pick up the pace trouble", No), ("lets go before i start caring", Eyes), ("finally. i named all the pigeons", Laugh), ("coming. my knees arent. but i am", No), ("ok where. and why are you smiling", Eyes), ("lets go. there better be a chair there", Beer)],
        &[("Go home Vicki", No)],
        &[("ok. text me if you do something stupid. so text me", Laugh), ("night night. lock your door for once", Heart), ("bye. drink some water you look terrible", Heart), ("cool. back to paradise and its one working light", Laugh), ("later. dont die its annoying", Laugh), ("good. my bra comes off in ten minutes", Laugh), ("ok. be careful out there. i mean it", Heart), ("fine. got a double in the morning anyway", No), ("bye. dont call me from jail. its long distance", Laugh)],
        &[("Vicki joined you", No)],
        &[("ive had worse shifts honestly", Laugh), ("nobody touches my friends. nobody", Heart), ("ok my hands are shaking but that was sick", Eyes), ("i broke a nail and his nose. fair trade", Laugh), ("that was for every table that never tipped", Eyes), ("did we win. it feels like we won", Beer), ("im too old for this. im also amazing at this", Laugh), ("im writing that down as cardio", Laugh), ("nobody saw me. i was at bingo. say it back", Eyes), ("my hands smell like a gun and fries", Beer), ("i threw a shoe. it helped", Laugh), ("you ok? show me. ok youre a big baby", Heart), ("i got work in an hour. do i have anything on my face", No)],
        &[("they got my good shirt. im gonna kill somebody", No), ("im ok. been through childbirth this is nothing", Laugh), ("not in front of my tattoos man come on", Laugh), ("im up. who did that. i just wanna talk", Eyes), ("ow. ok. add it to your tab", Laugh), ("i dont have time for this i got laundry in", Laugh), ("who shot me. what is his mothers name", Eyes), ("im fine. im fine. ok im a little not fine", No), ("ive had worse from a crockpot", Laugh)],
        &[("dunk is outside my door again. come get him", Laugh), ("the ice machine is broken again. welcome to paradise", No), ("bored. do a crime with me", Eyes), ("got a new tattoo idea. its a bat. another one", Laugh), ("kid asked what you do for work. i said weather", Laugh), ("dunk tried to pay me back in batteries", Laugh), ("somebody is singing in room 9. badly. send help", No), ("my car made a new noise. it has a rhythm", Laugh), ("dunk still owes me a lighter. just saying", Eyes), ("the pool is green again. more green", No), ("a guy flirted with me using a coupon. i kept the coupon", Laugh), ("found a gator behind the motel. named him rent", Laugh), ("baby daddy called. i let it ring. felt great", Eyes), ("i cut my own bangs. do not say anything", No), ("if i win the lotto you never met me. ok maybe lunch", Laugh), ("the kid cut the tv cord to see what was inside", Laugh), ("room 4 checked out. took the door", Laugh), ("there is a man in the pool in a suit. day two", Eyes), ("who invented mornings. i want his address", No), ("i got a tip in the form of advice. dont wear purple", Laugh), ("kid drew you. you have three arms. its cute", Heart), ("i yelled at a parking meter and it gave me an hour", Laugh), ("my boss said smile. so i did. he said stop", Eyes), ("tequila was a mistake. i will make it again friday", Beer), ("dunk is selling my own chairs back to me", Laugh), ("power went out. so did half the guests. through windows", No), ("i bought the good toilet paper. im rich now", Laugh), ("somebody left a snake in room 11. do you want a snake", Eyes), ("just checking you are alive. no need to be cute about it", Heart), ("my mom called. i need a drink and a lawyer", Laugh), ("if i sell one kidney thats two months. just doing math", No), ("i dreamed i slept eight hours. woke up tired", Laugh), ("the vending machine took a guys arm. he got a soda tho", Eyes), ("laundry day. im wearing a curtain", Laugh), ("two for one at the bar. i can be both", Beer), ("i won 12 dollars on a scratcher. bought 12 more. lost", Laugh), ("the kid has a loose tooth and a price in mind", No), ("a guy asked for a wake up call. i said get a job", Laugh), ("you did good last time. dont get used to hearing it", Heart), ("somebody is crying in the ice room. its not me. today", Eyes)],
        &[("Vicki went home", No)],
        &[("Change your outfit", No)],
        &[("this is the outfit", No)],
        &[("What are you up to?", No)],
        &[("cleaning. ok looking at the mess", Laugh), ("smoke break. my third first one", No), ("teaching the kid poker. lost a sandwich", Laugh), ("fixing the sink with a fork. its going great", Laugh), ("telling dunk no. its a full time job", Eyes), ("hiding in the bathroom. its my vacation", Laugh), ("hiding candy from a child. and from me", Laugh), ("paying bills. one of them. the loud one", No), ("mopping a floor that is mostly ceiling", Laugh), ("watching two guys fight over a towel", Eyes), ("sitting. nobody ruin it", Beer)],
        &[("You hungry?", No)],
        &[("i eat standing up over the sink like a queen", Laugh), ("if its got a drive thru im in", No), ("yes. bring something the kid wont lick first", Laugh), ("always. im like a raccoon with bills", Laugh), ("only if we sit down like people", Heart), ("i had half a grilled cheese and somebodys crust", Laugh), ("buy me nachos and ill tell you secrets", Beer), ("yes. if i have to cook it im not hungry", No), ("i got ketchup packets. we could make soup", Laugh), ("yes. and you should eat a vegetable", Heart)],
        &[("Tell me something good", No)],
        &[("the ice machine worked. once. i was there", Laugh), ("the kid said a nice thing. then a bad one. but still", Heart), ("i made rent. early. by an hour", Beer), ("dunk wasnt home all day. so peaceful", Laugh), ("found a twenty in my winter coat. its leonida. huh", Laugh), ("kid slept all night. i checked. twice", Heart), ("somebody returned a towel. first time ever", Laugh), ("happy hour is two hours now", Beer), ("i told a rude guy we were full. we were empty", Eyes), ("my bangs are growing back", Laugh)],
        &[("You vs a gator, who wins?", No)],
        &[("me. i got a kid. im not scared of teeth", Laugh), ("gator taps out when i start talking about my week", Laugh), ("i already fight one for my parking spot", No), ("depends if he owes child support", Eyes), ("put it on tv. i need the money", Laugh), ("gators dont do night shift. i win", Laugh), ("i got a broom and no patience", No), ("ask the one behind the motel. he limps now", Eyes), ("me. i would send dunk in first", Laugh), ("dont you go near a gator. im serious", Heart)],
        &[],
        &[],
        &[],
        &[],
        &[("Any good gossip?", No)],
        &[("room 7 is two people who are married. not to each other", Eyes), ("dunk got a haircut from the pet lady", Laugh), ("the manager sleeps in his car. its a nicer room", No), ("the preacher from the billboard paid cash. twice", Laugh), ("my ex got a boat. so i know where the money went", Eyes), ("somebody proposed by the ice machine. she said its broken", Laugh), ("the bartender and the health inspector. enough said", Beer), ("there is a guy with no luggage and four phones in 12", Eyes)],
        &[("Give me some advice", No)],
        &[("dont lend dunk anything with a plug", Laugh), ("sleep. and call your people back", Heart), ("never get a name tattooed. i got two", No), ("if he has no socks he has no plan", Eyes), ("never stay anywhere that charges by the hour. except mine", Laugh), ("tip your waitress. thats it. thats the advice", Beer), ("dont sit on the bedspread. any bedspread", Laugh), ("put twenty bucks in a shoe. thank me later", No)],
        &[("How was your day?", No)],
        &[("a man tipped me a button. so great", Laugh), ("long. my feet have their own heartbeat", No), ("i got called maam six times and a word once", Laugh), ("kid made me breakfast. it was dirt. i ate it", Heart), ("somebody tried to check in as the president", Eyes), ("its not over yet and im already done with it", Beer), ("i fell asleep on a mop. standing. its a skill", Laugh), ("ok now. thanks for asking. weirdo", Heart)],
        &[("Truth or dare?", No)],
        &[("truth. im too tired to stand up", Laugh), ("dare. somebody hold my cigarette", Eyes), ("truth. i ate the kids halloween candy. all of it", Laugh), ("truth. i like this motel. dont tell the motel", No), ("dare. does it come with a drink", Beer), ("dare. my week cant get worse", Laugh), ("truth. im glad you moved in near me", Heart), ("truth. i know where dunk hides his money. its nine bucks", Eyes)],
        &[("Lol what", No)],
        &[("dont lol me i live here", Laugh), ("im too tired to explain it", No), ("you laugh. i mop", Eyes), ("welcome to my life. bring gloves", Laugh), ("ill tell you the rest over a drink", Beer), ("i wish i was joking", Laugh), ("glad somebody thinks its funny", Heart), ("yeah. exactly. thats what i said", No)],
        &[("Vicki is in the hospital", No)],
        &[("in the hospital. first nap i had in a year", Laugh), ("i got shot and the kid still wants dinner", No), ("the food here is worse than the diner. wow", Laugh), ("dont call. im lying down and nobody needs me", No)],
        &[("im out. back to work. yay", No), ("they stitched me up. im billing you", Eyes), ("home. the kid drew on my cast", Heart)],
    ],
    [
        &[("Yo DWNPLY", No)],
        &[("yo who gave you this number. nah im playing", Laugh), ("whats good. im in the studio", No), ("talk to me. i got like four minutes", No), ("you caught me between fittings", Eyes), ("my guy. what we doing", Beer), ("who dis. new phone. new watch too", Eyes), ("yo. keep it short im on vocal rest", No), ("my guy. they let you have a phone", Laugh), ("yo. perfect timing. i was bored of rich people", Beer), ("speak. im getting my hair done", Laugh), ("whats the word", No), ("yo. good to hear from somebody real", Heart)],
        &[("I need backup, bring a gun", No)],
        &[("say less. this is going on the album", Eyes), ("omw. tell em who is coming", No), ("bet. bush said dont go so im going", Laugh), ("who is it. do they know my music", Laugh), ("sending the car. the car is me", No), ("omw. let me change into my fighting chain", Laugh), ("who. say the name. i need it to rhyme", Eyes), ("on my way. windows up", No), ("my lawyer said no. my lawyer isnt here", Laugh), ("dont start til i get there", Eyes)],
        &[("Come hang out", No)],
        &[("pull up on you in a sec", No), ("bet. no cameras. ok one camera", Laugh), ("omw. is there food. real food", Beer), ("yeah i need to get out this studio", No), ("cool but if fans come we run", Laugh), ("omw. somewhere with bad lighting please", Beer), ("yeah. i need regular people today", No), ("omw. im bringing nobody. thats growth", Laugh), ("bet. if they ask im my own cousin", Eyes), ("say less. i been in this booth 12 hours", Heart)],
        &[("Your new track is fire", No)],
        &[("which one. they all fire", Laugh), ("i know. say it louder tho", Eyes), ("appreciate you. for real", Heart), ("tell the dimez that", Laugh), ("you got taste. rare in this city", Beer), ("i cried making it. allergies", Laugh), ("that one is for my block. thank you", Heart), ("play it louder then. in traffic", Eyes), ("drinks on me. i mean the label", Beer), ("rate it. careful tho", Laugh)],
        &[("Wait here", No)],
        &[("i dont wait. ok i can wait", Laugh), ("cool ill sign some shoes", No), ("aight writing a verse real quick", No), ("make it quick people are staring", Eyes), ("ten minutes. i bill by the hour", Laugh), ("wait? they wait for ME. ok fine", Laugh), ("ok but somebody hold an umbrella", Eyes), ("cool. im freestyling to this traffic light", No), ("if i get mobbed thats on you", Laugh), ("aight. leave the ac on", Beer)],
        &[("Let's go", No)],
        &[("finally. some kid had me sign his cast", Laugh), ("right behind you", No), ("bet. im done here", No), ("yep. got two verses out of that", Beer), ("lets move before they post it", Eyes), ("lead the way. somebody has to be security", Laugh), ("coming. watch the shoes", No), ("ok. where. and is there parking", Eyes), ("yep. i was out of autographs", Beer), ("always. you never ask me for nothing", Heart)],
        &[("Head home DWNPLY", No)],
        &[("aight. hit me when its a movie", No), ("cool. studio time anyway", Beer), ("later. stay out the blogs", Laugh), ("bet. next one is on you", No), ("peace. dont sell my number", Eyes), ("aight. i got a session at 2. in the morning", No), ("cool. my house is too big anyway. echo", Laugh), ("later. if it leaks i know it was you", Eyes), ("peace. send me the bill. ill send it to bush", Beer), ("stay safe. im serious", Heart)],
        &[("DWNPLY joined you", No)],
        &[("thats the music video right there", Eyes), ("nobody saw that. everybody saw that", Laugh), ("my heart is at like 160 bpm. good tempo", Laugh), ("they scuffed my shoes. my own shoes", No), ("i got a hook out of that. wrote it down", Beer), ("im gonna need that gun sound for the intro", Laugh), ("did he say he was a fan. that was cold of me", Eyes), ("my publicist cant know. my mom cant know", No), ("i did my own stunts today", Laugh), ("you a real one. i saw that", Heart), ("first verse writes itself", Beer), ("nobody tag me", Eyes)],
        &[("they hit me. they actually hit ME", No), ("im good. chain took most of it", Laugh), ("im down. tell em i was winning", Laugh), ("ok im up. nobody post that", Eyes), ("not the face. ok it wasnt the face. good", Laugh), ("somebody move my car", No), ("i saw a bright light. it was a phone. put it down", Eyes), ("that was close. my mama would kill me", Heart), ("ima need a week and a masseuse", Beer)],
        &[("new shoes drop friday. i got you a pair", Eyes), ("cant sleep. wrote six songs. two are good", Laugh), ("if the dimez ask you dont know me", Eyes), ("come by the studio. bring wings", Beer), ("they put my face on a bus. wrong side", Laugh), ("somebody is selling fake me shirts. better than mine", Laugh), ("my barber has a barber. thats the level im at", Laugh), ("what rhymes with alligator. not later. used it", No), ("a fan got my face tattooed. its not my face", Eyes), ("chef quit. so its cereal in a crystal bowl", Beer), ("wrote a love song. to a car. its number one in my heart", Laugh), ("they want me on a morning show. i dont do mornings", No), ("talked to kids at my old school. best show all year", Heart), ("somebody asked me if im famous. i said no. it hurt", Laugh), ("label wants a christmas song. i gave them threats and bells", Eyes), ("my jeweler sent flowers. i spend too much there", Laugh), ("turn your radio on. no the other one. ok you missed it", No), ("bought a house with a pool. cant swim. dont post that", Laugh), ("somebody in my camp is talking. might be the dog", Eyes), ("vip is boring. come make it weird", Beer), ("my grandma has my album on tape. she had it MADE on tape", Heart), ("tried to go to the store like normal. took 3 hours", Laugh), ("you ever hear a beat in a dryer. im recording a dryer", No), ("my watch is worth more than this plane. im on the bus tho", Laugh), ("if anybody asks im 25", Eyes), ("i got into it with a dj. over a sandwich", Laugh), ("its raining on my car. the inside. i left the top down", No), ("sent you nothing. just wanted to say i thought about it", Beer), ("they misspelled my name on the cake. it only has 6 letters", Laugh), ("dont open links from me. thats not me. this is me", Eyes)],
        &[("DWNPLY went home", No)],
        &[("Change your clothes", No)],
        &[("this fit costs more than your car", Laugh)],
        &[("What are you doing?", No)],
        &[("signing shoes. my hand is gone", Laugh), ("arguing with a producer. im winning", No), ("sitting in a car worth more than my school", Laugh), ("reading comments. bad idea", Eyes), ("nothing. looking expensive", Laugh), ("looking for a word. i lost it in the shower", No), ("watching a man polish my car. he seems happier than me", Laugh), ("reading a contract. page 1 of all of them", Eyes), ("nothing for once. its loud", Beer), ("listening to old tapes. i was good at 15", Heart), ("picking a chain. i been here an hour", Laugh)],
        &[("You hungry?", No)],
        &[("always. rider says wings", Beer), ("i got a chef. i want a gas station hot dog", Laugh), ("yeah but we eat in the back", Eyes), ("if you paying im starving", Laugh), ("i ate caviar. so yes. im starving", Laugh), ("burgers. the kind that ruin a shirt", Beer), ("yeah but no sushi. i got sushi people now. im tired", No), ("my mom is cooking. i can get you a plate", Heart), ("always. who is driving", Eyes)],
        &[("Tell me something good", No)],
        &[("sold out the show. bush cried", Laugh), ("my mom likes the new song. first time", Heart), ("got a plaque today. its heavy", Beer), ("a kid knew every word. every one", Heart), ("no meetings tomorrow. zero", Beer), ("i beat my manager at pool. he let me. still", Laugh), ("found a verse in my old jeans. its good", No), ("they play me at the corner store i used to get kicked out of", Heart), ("the other guys album flopped. im praying for him. lol", Eyes)],
        &[("You vs a gator, who wins?", No)],
        &[("me. gator got no flow", Laugh), ("depends. is he signed", Laugh), ("i wear gator. i win", Eyes), ("bush vs a gator. i film it", Laugh), ("gator. i got insurance on these hands", Laugh), ("me. i got security. he dont", No), ("he can have the shoes. im gone", Laugh), ("call it a draw. we do a song together", Beer), ("gators are from here. respect", Heart)],
        &[],
        &[],
        &[],
        &[],
        &[("Any good gossip?", No)],
        &[("half the rappers here rent the car", Laugh), ("somebodys album is all his cousin. i cant say who", Eyes), ("a certain star is wearing heels under them jeans", Laugh), ("a club got shut down. the bathroom was bigger than the club", No), ("that beef is fake. they had lunch. i paid", Eyes), ("his chain turned the pool green. i was in the pool", Laugh), ("bush got a girlfriend. he is smiling at contracts", Beer), ("a big name is going country. pray for us", No)],
        &[("Give me some advice", No)],
        &[("own your masters. and your house. in that order", Heart), ("read it before you sign it", No), ("never fight in white shoes", Laugh), ("everybody is your cousin when you got money", Eyes), ("buy the watch used. nobody can tell time anyway", Laugh), ("eat before the party. rich people food is tiny", Beer), ("keep your circle small and your trunk big", No), ("call home. even when its going good", Heart)],
        &[("How was your day?", No)],
        &[("14 meetings. i nodded in all of them", Laugh), ("long. my voice is gone. good thing i can text", No), ("good. i slept. they said it couldnt be done", Beer), ("somebody followed me home. it was my driver", Eyes), ("heard my song out of a strangers car. still hits", Heart), ("i signed a baby. the mom asked. i dont know man", Laugh), ("rough. deleted a whole song. it was honest tho", No), ("somebody valet parked my car. it was not valet", Laugh)],
        &[("Truth or dare?", No)],
        &[("dare. but nothing with my hair", Laugh), ("truth. i ghostwrote for somebody you hate", Eyes), ("truth. i learned the piano off a cereal box", Laugh), ("dare. insured until midnight", No), ("truth. i get scared before every show", Heart), ("truth. this chain is fake. the other one is real. or is it", Laugh), ("dare. i bet the car. its a rental", Beer), ("truth is off the record. dare is on camera. pick", Eyes)],
        &[("Lol what", No)],
        &[("thats the hook. dont steal it", Laugh), ("screenshot that and we are done", Eyes), ("its art. give it a day", No), ("im being for real", Laugh), ("come by. ill tell you the whole thing", Beer), ("see. you get it", Heart), ("you laugh but it sold a million", Laugh), ("nah for real tho", No)],
        &[("DWNPLY is in the hospital", No)],
        &[("in the hospital. already wrote two songs", Laugh), ("got shot. this is great for the album", Eyes), ("the nurse asked for a picture. i asked first", Laugh), ("they cut my shirt off. that was a LIMITED shirt", No)],
        &[("im out. comeback tour starts now", Laugh), ("discharged. put that on a shirt", Eyes), ("back on my feet. new shoes too", Heart)],
    ],
];

const NAMES: [(&str, &str); FRIENDS] = [("Mandy", "42470004"), ("Cal", "42470005"), ("Dunk", "dunk"), ("Vicki", "vicki"), ("DWNPLY", "dwnply")];

/// Their names in shopcontacts.rs.
const PICTURES: [&str; FRIENDS] = ["mandy", "cal", "dunk", "vicki", "dwnply"];

/// Lines kept of a thread.
const KEEP: usize = 14;
const ANSWER: Duration = Duration::from_millis(1_800);
/// They write of a fight at most this often.
const FIGHTS_APART: Duration = Duration::from_secs(150);
/// Out of nowhere, while not with him.
const RANDOM_APART: std::ops::Range<u32> = 12 * 60..20 * 60;
/// The first one of a session.
const RANDOM_FIRST: Duration = Duration::from_secs(5 * 60);
/// Nobody could write (a mission): looked at again.
const RANDOM_AGAIN: Duration = Duration::from_secs(2 * 60);
/// One whose texts he leaves unread writes no more than these.
const RANDOM_UNREAD: u32 = 3;
/// Those who write out of nowhere: the friends, then Brian and Juan.
const WRITERS: usize = FRIENDS + 2;

#[derive(Clone, Debug)]
struct Thread {
    log: Vec<(u8, u8)>,
    unread: u32,
    due: Vec<(Instant, usize)>,
    /// The lines of each kind he has read (a bit each), and the last one: none
    /// comes again before all have been.
    heard: [u64; KINDS],
    last: [Option<u8>; KINDS],
    /// Which small talk is offered.
    turn: usize,
    /// Called, and not there yet.
    expected: bool,
    fought: Option<Instant>,
}

// (By hand: more kinds than an array's own default goes to.)
impl Default for Thread {
    fn default() -> Self {
        Self { log: Vec::new(), unread: 0, due: Vec::new(), heard: [0; KINDS], last: [None; KINDS], turn: 0, expected: false, fought: None }
    }
}

#[derive(Default)]
struct Chats {
    all: [Thread; FRIENDS],
    random: Option<Instant>,
    /// How often each wrote out of nowhere, and who did last.
    wrote: [u32; WRITERS],
    writer: Option<usize>,
    photos: Option<Vec<Option<std::path::PathBuf>>>,
}

/// Tyrone's place in the list as it was last shown.
static TYRONE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
/// And the Accountant's, after him.
/// The weather alerts' place in the list, after them all.
static STRANGER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
static ALERTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
static BOOKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

static CHATS: Mutex<Option<Chats>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Chats) -> R) -> R {
    f(CHATS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Chats::default))
}

fn who(kind: usize) -> Who {
    match kind {
        JOINED | LEFT | WARDED => Who::Note,
        ME_HI | ME_FIGHT | ME_HANG | ME_NICE | ME_WAIT | ME_FOLLOW | ME_HOME | ME_DRESS | ME_LOL => Who::Me,
        _ if TALK.contains(&kind) => Who::Me,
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
    /// Any line of the kind that he has not read since the last round of them.
    fn pick(&mut self, friend: usize, kind: usize) -> u8 {
        let n = LINES[friend][kind].len() as u8;
        let free = |heard: u64| (0..n).filter(|v| heard >> v & 1 == 0).collect::<Vec<_>>();
        let mut left = free(self.heard[kind]);
        if left.is_empty() {
            self.heard[kind] = if n > 1 { self.last[kind].map_or(0, |v| 1 << v) } else { 0 };
            left = free(self.heard[kind]);
        }
        let line = left[luck() as usize % left.len()];
        self.heard[kind] |= 1 << line;
        self.last[kind] = Some(line);
        line
    }

    /// The last word is one that came out of nowhere.
    fn out_of_nowhere(&self) -> bool {
        self.log.last().is_some_and(|l| usize::from(l.0) == RANDOM)
    }

    /// Whether it shows as a bubble (shoppopup.rs).
    fn say(&mut self, friend: usize, kind: usize) -> bool {
        let line = self.pick(friend, kind);
        self.log.push((kind as u8, line));
        if who(kind) == Who::Friend {
            self.unread += 1;
        }
        let over = self.log.len().saturating_sub(KEEP);
        self.log.drain(..over);
        who(kind) == Who::Friend && crate::shoppopup::text(NAMES[friend].0, crate::shopcontacts::portrait(PICTURES[friend]), LINES[friend][kind][usize::from(line)].0)
    }

    fn later(&mut self, kind: usize, after: Duration) {
        self.due.push((Instant::now() + after, kind));
    }
}

/// What he can send, by whether the friend is with him and waits.
fn replies(friend: usize, hired: bool, waits: bool, turn: usize, nowhere: bool, ward: bool) -> Vec<usize> {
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
    let talk = |i: usize| TALK[(turn + i) % TALK.len()];
    let more = [if nowhere { ME_LOL } else { talk(1) }, talk(0)];
    // (From the hospital he only talks.)
    if ward { [&[ME_HI][..], &more].concat() } else { [&[a, b, c][..], &more].concat() }
}

/// Cal writes about the lab, now: his words, and whether they show as a
/// bubble (if not, for the line on the screen).
pub(crate) fn lab(kind: usize) -> (&'static str, bool) {
    with(|c| {
        let t = &mut c.all[CAL];
        let bubble = t.say(CAL, kind);
        (t.log.last().map_or("", |&(k, v)| LINES[CAL][usize::from(k)][usize::from(v)].0), bubble)
    })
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

/// He was shot down and is in the hospital.
pub(super) fn warded(friend: usize) {
    with(|c| {
        let t = &mut c.all[friend];
        t.expected = false;
        t.due.clear();
        t.later(WARDED, Duration::from_secs(1));
        t.later(WARD, Duration::from_secs(40));
    });
}

/// On the hook's thread, ten times a second, with the save read.
pub(super) fn tick(s: &mut State) {
    // (Brian is the first in the list: shopgrouper.rs has his side.)
    let sent = chat::take_sent().and_then(|(to, reply)| {
        if to == 0 {
            super::super::grouper::sent(reply);
        }
        // (And Juan after them: shopalley.rs; then Lucia: shoplucia.rs.)
        if to == FRIENDS + 1 {
            super::super::alley::sent(reply);
        }
        if to == FRIENDS + 2 && to != TYRONE.load(std::sync::atomic::Ordering::Relaxed) {
            super::super::lucia::sent(reply);
        }
        if to == TYRONE.load(std::sync::atomic::Ordering::Relaxed) {
            super::super::trap::sent(reply);
        }
        if to == STRANGER.load(std::sync::atomic::Ordering::Relaxed) {
            super::super::stranger::sent(reply);
        }
        Some((to.checked_sub(1)?, reply))
    });
    let shown = chat::shown();
    let brian = super::super::grouper::contact(shown == Some(0));
    let juan = super::super::alley::contact(shown == Some(FRIENDS + 1));
    let was = TYRONE.load(std::sync::atomic::Ordering::Relaxed);
    let lucia = super::super::lucia::contact(shown == Some(FRIENDS + 2) && was != FRIENDS + 2);
    // (The last in the list, whether or not Lucia is in it.)
    let tyrone = super::super::trap::contact(shown == Some(was));
    TYRONE.store(if tyrone.is_some() { FRIENDS + 2 + usize::from(lucia.is_some()) } else { usize::MAX }, std::sync::atomic::Ordering::Relaxed);
    let books = super::super::books::contact(shown == Some(BOOKS.load(std::sync::atomic::Ordering::Relaxed)));
    BOOKS.store(if books.is_some() { FRIENDS + 2 + usize::from(lucia.is_some()) + usize::from(tyrone.is_some()) } else { usize::MAX }, std::sync::atomic::Ordering::Relaxed);
    let alerts = crate::shopweather::contact(shown == Some(ALERTS.load(std::sync::atomic::Ordering::Relaxed)));
    ALERTS.store(if alerts.is_some() { FRIENDS + 2 + [lucia.is_some(), tyrone.is_some(), books.is_some()].into_iter().map(usize::from).sum::<usize>() } else { usize::MAX }, std::sync::atomic::Ordering::Relaxed);
    let stranger = super::super::stranger::contact(shown == Some(STRANGER.load(std::sync::atomic::Ordering::Relaxed)));
    STRANGER.store(if stranger.is_some() { FRIENDS + 2 + [lucia.is_some(), tyrone.is_some(), books.is_some(), alerts.is_some()].into_iter().map(usize::from).sum::<usize>() } else { usize::MAX }, std::sync::atomic::Ordering::Relaxed);
    let shown = shown.and_then(|i| i.checked_sub(1));
    with(|c| {
        if let Some((to, reply)) = sent.filter(|x| x.0 < FRIENDS) {
            let (slot, reply) = (HIRED + to, usize::from(reply));
            let hired = s.hired[slot].is_some();
            if replies(to, hired, s.friend_waits[to], c.all[to].turn, c.all[to].out_of_nowhere(), s.ward[to] != 0).contains(&reply) {
                let t = &mut c.all[to];
                if TALK.contains(&reply) {
                    // (The one he sent makes room for another.)
                    t.turn += if reply == TALK[t.turn % TALK.len()] { 1 } else { 2 };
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
        for i in 0..FRIENDS {
            let slot = HIRED + i;
            let t = &mut c.all[i];
            if t.expected && s.bodies[slot].here == Here::Yes && !s.bodies[slot].arrives {
                t.expected = false;
                t.later(JOINED, Duration::ZERO);
            }
            if s.ward[i] != 0 && super::discharged(s.ward[i], super::EPOCH.load(std::sync::atomic::Ordering::Relaxed)) {
                s.ward[i] = 0;
                t.later(OUT, Duration::ZERO);
                tracing::info!("chat: {} is out of the hospital", NAMES[i].0);
            }
            let now = Instant::now();
            // (In the order they come due.)
            t.due.sort_by_key(|d| d.0);
            while t.due.first().is_some_and(|d| d.0 <= now) {
                let kind = t.due.remove(0).1;
                if !t.say(i, kind) && kind == RANDOM {
                    s.notices.push(format!("{} texted you. Open Messages in VC Network.", NAMES[i].0));
                }
            }
            if shown == Some(i) {
                t.unread = 0;
            }
        }
        // One of those not with him writes now and then.
        let next = *c.random.get_or_insert_with(|| Instant::now() + RANDOM_FIRST);
        if Instant::now() >= next {
            let free = |i: usize| match i.checked_sub(FRIENDS) {
                None => s.hired[HIRED + i].is_none() && s.ward[i] == 0 && c.all[i].due.is_empty() && c.all[i].unread < RANDOM_UNREAD,
                Some(0) => brian.unread < RANDOM_UNREAD && super::super::grouper::idle(),
                Some(_) => juan.unread < RANDOM_UNREAD && super::super::alley::idle(),
            };
            // (Whoever wrote least, any of them; not one twice in a row.)
            let turn = if s.away { None } else { (0..WRITERS).filter(|&i| c.writer != Some(i) && free(i)).min_by_key(|&i| (c.wrote[i], luck())) };
            if let Some(turn) = turn {
                c.wrote[turn] += 1;
                c.writer = Some(turn);
                match turn.checked_sub(FRIENDS) {
                    None => c.all[turn].later(RANDOM, Duration::ZERO),
                    Some(0) => super::super::grouper::chats(luck()),
                    Some(_) => super::super::alley::chats(luck()),
                }
                tracing::info!("chat: {} writes out of nowhere", NAMES.get(turn).map_or(if turn == FRIENDS { "Brian" } else { "Juan" }, |n| n.0));
            }
            c.random = Some(Instant::now() + if turn.is_some() { Duration::from_secs(u64::from(RANDOM_APART.start + luck() % (RANDOM_APART.end - RANDOM_APART.start))) } else { RANDOM_AGAIN });
        }
        let mut all = view(c, s);
        all.insert(0, brian);
        all.push(juan);
        all.extend(lucia);
        all.extend(tyrone);
        all.extend(books);
        all.extend(alerts);
        all.extend(stranger);
        chat::publish(all);
    });
}

fn view(c: &mut Chats, s: &State) -> chat::View {
    let photos = c.photos.get_or_insert_with(|| {
        let dir = crate::shopphone::pictures().join("guards");
        NAMES.iter().map(|n| Some(dir.join(format!("{}.png", n.1))).filter(|p| p.is_file())).collect()
    }).clone();
    (0..FRIENDS).map(|i| {
        let t = &c.all[i];
        let slot = HIRED + i;
        let hired = s.hired[slot].is_some();
        let now = Instant::now();
        Contact {
            name: NAMES[i].0,
            photo: crate::shopcontacts::photo(PICTURES[i]).or_else(|| photos[i].clone()),
            status: status(s, slot, s.friend_waits[i]),
            near: hired,
            lines: t.log.iter().filter_map(|&(k, v)| {
                let (text, sticker) = *LINES[i].get(usize::from(k))?.get(usize::from(v))?;
                Some(Line { who: who(usize::from(k)), text, sticker })
            }).collect(),
            replies: replies(i, hired, s.friend_waits[i], t.turn, t.out_of_nowhere(), s.ward[i] != 0).into_iter().map(|k| (k as u8, LINES[i][k][0].0)).collect(),
            unread: t.unread,
            typing: t.due.iter().any(|d| who(d.1) == Who::Friend && d.0 < now + ANSWER),
        }
    }).collect()
}

fn status(s: &State, slot: usize, waits: bool) -> &'static str {
    if s.ward[slot - HIRED] != 0 {
        return "In the hospital";
    }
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
    }).collect())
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
            // (Those still in the thread do not come again soon.)
            let (mut heard, mut last) = ([0; KINDS], [None; KINDS]);
            for &(kind, v) in &k.2 {
                heard[usize::from(kind)] |= 1 << v;
                last[usize::from(kind)] = Some(v);
            }
            *t = Thread { log: k.2.clone(), unread: k.1, heard, last, ..Thread::default() };
        }
        c.random = None;
    });
    kept.map(|k| k.0)
}

/// For the notice of one who was shot down.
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
                assert!(!said.is_empty() || (LAB_COPS..=LAB_LOST).contains(&k) && i != CAL, "{i} {k}");
                // (A bit each in `heard`.)
                assert!(said.len() <= 64);
                assert!((0..said.len()).all(|a| (0..a).all(|b| said[a].0 != said[b].0)), "{i} {k}");
                assert!(said.iter().all(|l| l.0.len() <= 60 && l.0.is_ascii()));
                if who(k) == Who::Me {
                    assert_eq!((said.len(), who(k + 1)), (1, Who::Friend));
                }
            }
        }
        for (hired, waits) in [(false, false), (true, false), (true, true)] {
            for (i, nowhere) in (0..FRIENDS * TALK.len()).flat_map(|i| [(i, false), (i, true)]) {
                assert!([false, true].iter().flat_map(|&ward| replies(i / TALK.len(), hired, waits, i, nowhere, ward)).collect::<Vec<_>>().iter().all(|&k| who(k) == Who::Me && who(k + 1) == Who::Friend));
            }
        }
    }

    #[test]
    fn no_line_comes_again_before_all_have_been() {
        let mut t = Thread::default();
        let n = LINES[0][RANDOM].len();
        let mut before = None;
        for _ in 0..3 {
            // (A round after the first leaves out the one before it.)
            let round: Vec<u8> = (0..n - usize::from(before.is_some())).map(|_| t.pick(0, RANDOM)).collect();
            assert!(round.iter().all(|v| Some(*v) != before));
            assert_eq!(round.iter().collect::<std::collections::HashSet<_>>().len(), round.len());
            before = round.last().copied();
        }
        // (The longest list may fill all the bits, a single line comes always.)
        assert_eq!((t.pick(0, ME_HI), t.pick(0, ME_HI)), (0, 0));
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
