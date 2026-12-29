//! The curriculum: an ordered list of concepts, each with a short written
//! introduction and a drill generator (see `quiz`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Pick the safest discard.
    Discard,
    /// Pick the most dangerous opponent.
    Threat,
    /// Estimate how likely an opponent is tenpai.
    Tenpai,
    /// Decide between attacking and defending.
    PushFold,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Discard => "Safest discard",
            Mode::Threat => "Spot the threat",
            Mode::Tenpai => "Tenpai rate",
            Mode::PushFold => "Push or fold",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Block {
    Text(&'static str),
    /// An example row of tiles in compact notation, with a caption.
    Tiles {
        caption: &'static str,
        tiles: &'static str,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lesson {
    pub key: &'static str,
    pub level: u8,
    pub title: &'static str,
    pub mode: Mode,
    pub summary: &'static str,
    pub intro: &'static [Block],
}

use Block::{Text, Tiles};

pub const LESSONS: &[Lesson] = &[
    Lesson {
        key: "genbutsu",
        level: 1,
        title: "Genbutsu: the 100% safe tiles",
        mode: Mode::Discard,
        summary: "Furiten makes some tiles impossible to lose with. Find them first.",
        intro: &[
            Text("When an opponent declares riichi they are tenpai, their hand is locked, and dealing in costs about 5,800 points on average (about 8,700 against oya). If your own hand is far from tenpai, the correct play is betaori: stop building and discard only tiles that cannot deal in."),
            Text("The furiten rule gives you tiles that are perfectly safe. A player may not ron any tile sitting in their own discard pond. Those tiles are genbutsu."),
            Tiles { caption: "Riichi player's pond", tiles: "9m1z2p8s5p3m" },
            Text("Against that pond, 9m, Ton, 2p, 8s, 5p and 3m are all 100% safe. There are two more sources of genbutsu. First, anything any player discards after the riichi without a ron stays safe for the rest of the hand, because a riichi hand cannot change. Second, a tile discarded since an opponent's last turn is safe against that opponent until they draw again (temporary furiten)."),
            Text("In the drills, the riichi tile is shown turned sideways and tsumogiri discards are dimmed. Pick the discard with the lowest risk."),
        ],
    },
    Lesson {
        key: "suji",
        level: 2,
        title: "Suji: reading ryanmen waits",
        mode: Mode::Discard,
        summary: "No genbutsu left? Their discards still eliminate the most common waits.",
        intro: &[
            Text("More than half of all riichi hands wait on a ryanmen: holding 4-5 and waiting on 3 and 6. Every ryanmen covers two tiles three apart: 1-4, 2-5, 3-6, 4-7, 5-8 or 6-9. These pairs are the suji."),
            Text("If the riichi player discarded a 4, then a 2-3 shape (waiting on 1-4) and a 5-6 shape (waiting on 4-7) would both be furiten. So 1 and 7 can no longer lose to a ryanmen. They are suji tiles."),
            Tiles { caption: "They discarded 4p, so these are suji", tiles: "17p" },
            Text("Suji is not safety. A suji tile still loses to a kanchan (holding 6-8 for the 7), a penchan, a shanpon or a tanki. Those are rarer, which is why suji is roughly three to four times safer than a musuji tile, not infinitely safer."),
            Text("Not all suji are equal. Suji 1 and 9 only lose to shanpon and tanki. Suji 2 and 8 also lose to a kanchan. Suji 3 and 7 lose to kanchan and penchan. A 4, 5 or 6 needs both of its partners discarded (for 5: both 2 and 8) to be suji at all, which is called nakasuji. With only one partner gone it is only katasuji and still dangerous."),
            Text("One trap is moro hikkake: the suji of the riichi declaration tile itself. A player holding 1-3-5 who discards the 5 to riichi has a kanchan on the 2. Treat riichi-tile suji as noticeably worse than ordinary suji."),
        ],
    },
    Lesson {
        key: "honors",
        level: 3,
        title: "Jihai and counting copies",
        mode: Mode::Discard,
        summary: "Jihai cannot be in a sequence. Count how many you can see.",
        intro: &[
            Text("Jihai (winds and dragons) can never be part of a sequence, so they only lose to shanpon or tanki. How dangerous one is depends almost entirely on how many copies you can see."),
            Tiles { caption: "Count the copies in ponds, calls, the dora indicator and your own hand", tiles: "1z1z1z" },
            Text("If you can see three copies (for example two in the ponds and one in your hand), nobody can hold a pair of them: only a tanki on the last copy beats you, well under 1%. If you can see all four, the tile is safe. With two visible it is still quite safe, around 1%. A shonpai jihai is a real risk of roughly 3%, similar to a suji 2 or 8, and yakuhai (dragons, the round wind, the opponent's seat wind) are a little worse than guest winds."),
            Text("The same counting logic applies to terminals behind suji: a suji 1 or 9 with copies already visible is one of the best non-genbutsu discards in the game."),
        ],
    },
    Lesson {
        key: "kabe",
        level: 4,
        title: "Kabe: walls of visible tiles",
        mode: Mode::Discard,
        summary: "When all four copies of a tile are visible, the shapes that need it cannot exist.",
        intro: &[
            Text("To wait on the 1-4 with a ryanmen, a player needs to hold a 2 and a 3. If you can see all four 3s (in the ponds, in calls, in your hand), nobody can hold one. That is kabe, and the tiles behind it are called no-chance tiles."),
            Tiles { caption: "All four 3s visible: the 1 and 2 behind the wall are no-chance", tiles: "3333s12s" },
            Text("A kabe of 3s protects the 1 and 2. A kabe of 7s protects the 8 and 9. A kabe of a middle tile protects one side of its neighbours: four 5s kill the 5-6 shape, so the 4 can no longer lose to 4-7 from that side, and likewise for the 6."),
            Text("No-chance tiles behave like suji: ryanmen is impossible, shanpon and tanki remain. When you can see three of the four copies, a single tile could still be in the opponent's hand. That is one-chance: clearly safer than a bare musuji tile, clearly worse than no-chance."),
            Text("A kabe is easy to miss because part of it is often in your own hand. Count your own tiles."),
        ],
    },
    Lesson {
        key: "ranking",
        level: 5,
        title: "Nothing safe: choosing the least bad tile",
        mode: Mode::Discard,
        summary: "Rank every tile in your hand when there is no genbutsu.",
        intro: &[
            Text("Often you have no perfectly safe tile. Then you need the whole ranking in your head. From safest to most dangerous, against a typical mid-game riichi:"),
            Text("1. Genbutsu (0%).  2. Jihai with three copies visible, suji terminals (about 1-2%).  3. Jihai with two visible, suji 2 and 8, no-chance tiles (about 1-3%).  4. Shonpai jihai, suji 3 and 7, nakasuji (about 3-5%).  5. One-chance tiles and musuji terminals (about 5-6%).  6. Musuji 2, 8, 3, 7 and katasuji middle tiles (about 7-9%).  7. Musuji 4, 5 and 6 (11% or more)."),
            Text("Two things move these numbers. The later the turn, the more suji have been eliminated, so every remaining musuji tile gets more dangerous: a bare 5 that is 7% on turn 6 can be 15% on turn 14. And the dora is always worse than its category suggests, because dealing it in adds a han to their hand."),
            Text("Also think one turn ahead. If you hold a pair or triplet of a fairly safe tile, discarding it buys you two or three safe turns. That can beat a marginally safer single tile."),
        ],
    },
    Lesson {
        key: "multi",
        level: 6,
        title: "Two threats at once",
        mode: Mode::Discard,
        summary: "A tile must be safe against everyone who is dangerous.",
        intro: &[
            Text("With two opponents attacking, a tile is only as safe as its worst matchup. A genbutsu against one riichi can be a bare musuji tile against the other."),
            Text("Look for common safe tiles first: tiles in both ponds, and anything discarded after the later riichi without a ron. Remember that the second riichi player's declaration tile passed the first riichi player, so it is safe against both."),
            Text("If nothing is safe against both, add up the risk. The trainer shows the danger of every tile against each opponent separately so you can see where the risk comes from. An oya riichi counts for more because it costs 1.5 times as much."),
        ],
    },
    Lesson {
        key: "open",
        level: 7,
        title: "Spot the threat",
        mode: Mode::Threat,
        summary: "No riichi does not mean no danger. Read calls and ponds.",
        intro: &[
            Text("Open hands never announce tenpai. You have to notice it. Three questions decide how much to respect an opponent: how likely are they tenpai, how expensive is the hand, and are they oya."),
            Text("Tenpai likelihood grows with the number of calls and the turn. One call early means little. Two calls in the middle game is a coin flip. Three calls is tenpai most of the time."),
            Text("Value is visible too. A yakuhai pon is one han. Dora inside a call is one han each, and a pon of dora makes the hand at least mangan with any yaku. Calls all in one suit with the other two suits filling the pond point to honitsu: two han open, often with yakuhai on top."),
            Text("A cheap tanyao with two calls deserves less respect than an oya with a dora pon. The trainer scores each opponent as chance of tenpai times cost. Pick the opponent you should be most afraid of, or say that nobody is a real threat yet."),
        ],
    },
    Lesson {
        key: "tenpai",
        level: 8,
        title: "Tenpai rate",
        mode: Mode::Tenpai,
        summary: "Put a number on how likely an opponent is to be waiting.",
        intro: &[
            Text("Good defence is proportional. Folding a good hand against a player who is tenpai 15% of the time is as much a mistake as pushing into one who is tenpai 85% of the time. So practice estimating the rate."),
            Text("Rules of thumb for an open hand, by number of calls: one call is about 12% at turn 6, 25% at turn 9, 38% at turn 12. Two calls are about 28%, 48% and 63%. Three calls are about 65%, 82% and 90%. A closed hand that has not declared riichi is dama tenpai only about 5% of the time at turn 9 and about 10% late in the hand."),
            Text("Then adjust for what the pond says. Several tsumogiri in a row mean the hand has stopped changing. Letting go of the dora or of useful middle tiles late suggests a finished hand. A honitsu hand that starts discarding its own suit is full. Each of these pushes the estimate up."),
            Text("After you answer, the trainer reveals the opponent's real hand. One hand proves nothing: judge yourself on whether your estimates are calibrated over many drills."),
        ],
    },
    Lesson {
        key: "pushfold",
        level: 9,
        title: "Push or fold",
        mode: Mode::PushFold,
        summary: "Weigh your own hand against the threat.",
        intro: &[
            Text("Defence is a decision, not a reflex. Against a riichi, compare what you stand to win with what you risk."),
            Text("Your distance from winning matters most. If you are tenpai you usually push, because you now win about as often as they do. At 1-shanten you need both a good shape and real value to continue. At 2-shanten or worse, fold: you will almost never get there in time."),
            Text("Then adjust. A good wait (ryanmen, five or more live tiles) and a hand worth mangan or more justify pushing. A bad wait on a cheap hand does not. The tile you have to push matters: a suji tile is a small price, a musuji 5 is a large one. An oya riichi costs 1.5 times as much, so respect it more. Being oya yourself is a reason to push a little more. Late in the hand, a hand that is not yet tenpai has few draws left to get there."),
            Text("In these drills you see your most efficient discard and your safest discard. Decide whether to push or fold. Some spots are close, and the trainer says so."),
        ],
    },
];

pub fn lesson(key: &str) -> Option<&'static Lesson> {
    LESSONS.iter().find(|l| l.key == key)
}
