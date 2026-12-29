//! Reading opponents from public information only: how likely they are to be
//! tenpai, what kind of hand they seem to have, and what dealing in would cost.

use crate::board::{Board, MeldKind};
use crate::tile::Suit;

/// What the visible evidence says about an opponent's hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Read {
    Riichi,
    /// Open hand with a value-honor triplet: the yaku is secured, any wait is possible.
    OpenYakuhai,
    /// Open hand that looks like a half flush in this suit.
    OpenHonitsu(Suit),
    /// Open hand of simples only: probably all simples (tanyao).
    OpenTanyao,
    /// Open hand whose yaku is not visible.
    OpenUnknown,
    /// Closed, no riichi.
    Quiet,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Threat {
    pub seat: usize,
    pub read: Read,
    /// Estimated probability that they are tenpai right now.
    pub tenpai: f64,
    pub tenpai_notes: Vec<String>,
    /// Estimated points lost if you deal into them.
    pub value: f64,
    pub value_notes: Vec<String>,
}

impl Threat {
    /// Expected weight of this opponent: chance of tenpai times cost.
    pub fn score(&self) -> f64 {
        self.tenpai * self.value
    }
}

const TURNS: [f64; 6] = [3.0, 6.0, 9.0, 12.0, 15.0, 18.0];
/// Rule-of-thumb tenpai rates by number of calls (rows) and discards made
/// (columns, see `TURNS`). Approximations of published statistics.
const TENPAI_TABLE: [[f64; 6]; 4] = [
    [0.005, 0.02, 0.05, 0.09, 0.13, 0.16],
    [0.03, 0.12, 0.25, 0.38, 0.48, 0.55],
    [0.13, 0.28, 0.48, 0.63, 0.73, 0.80],
    [0.45, 0.65, 0.82, 0.90, 0.94, 0.96],
];

pub fn base_tenpai_rate(calls: usize, discards: usize) -> f64 {
    if calls >= 4 {
        return 0.98;
    }
    let row = &TENPAI_TABLE[calls];
    let t = discards as f64;
    if t <= TURNS[0] {
        return row[0] * (t / TURNS[0]).max(0.3);
    }
    for i in 1..TURNS.len() {
        if t <= TURNS[i] {
            let f = (t - TURNS[i - 1]) / (TURNS[i] - TURNS[i - 1]);
            return row[i - 1] + f * (row[i] - row[i - 1]);
        }
    }
    row[5]
}

/// Typical ron value for a non-dealer hand with this many han.
fn points_for_han(han: f64) -> f64 {
    const TABLE: [f64; 8] = [1000.0, 1300.0, 2600.0, 4500.0, 7700.0, 8000.0, 12000.0, 12000.0];
    let h = han.clamp(0.0, 7.0);
    let lo = h.floor() as usize;
    let hi = (lo + 1).min(7);
    TABLE[lo] + (h - lo as f64) * (TABLE[hi] - TABLE[lo])
}

fn pct(p: f64) -> String {
    format!("{:.0}%", p * 100.0)
}

pub fn classify(board: &Board, seat: usize) -> Read {
    let p = &board.players[seat];
    if p.in_riichi() {
        return Read::Riichi;
    }
    if p.melds.is_empty() {
        return Read::Quiet;
    }
    if p
        .melds
        .iter()
        .any(|m| m.kind == MeldKind::Pon && board.is_yakuhai_for(m.tiles[0], seat))
    {
        // A yakuhai pon can still be part of a flush; flag the flush when it shows.
        if let Some(s) = flush_suit(board, seat) {
            return Read::OpenHonitsu(s);
        }
        return Read::OpenYakuhai;
    }
    if let Some(s) = flush_suit(board, seat) {
        return Read::OpenHonitsu(s);
    }
    if p.melds.iter().all(|m| m.tiles.iter().all(|t| t.is_simple())) {
        return Read::OpenTanyao;
    }
    Read::OpenUnknown
}

/// All melds in one suit (plus honors) and that suit nearly absent from the pond.
fn flush_suit(board: &Board, seat: usize) -> Option<Suit> {
    let p = &board.players[seat];
    let mut suit: Option<Suit> = None;
    for m in &p.melds {
        let t = m.tiles[0];
        if t.is_honor() {
            continue;
        }
        match suit {
            None => suit = Some(t.suit()),
            Some(s) if s != t.suit() => return None,
            _ => {}
        }
    }
    let s = suit?;
    let discards = p.pond.len();
    let in_suit = p.pond.iter().filter(|d| d.tile.suit() == s).count();
    let others = p
        .pond
        .iter()
        .filter(|d| !d.tile.is_honor() && d.tile.suit() != s)
        .count();
    if discards >= 5 && in_suit <= 1 && others >= 4 {
        Some(s)
    } else {
        None
    }
}

pub fn assess(board: &Board, seat: usize) -> Threat {
    let p = &board.players[seat];
    let read = classify(board, seat);
    let name = board.seat_name(seat);
    let dealer = board.is_dealer(seat);
    let dora = board.dora();
    let unseen_dora = board.unseen_counts()[dora.idx()] as f64;
    let mut tenpai_notes = Vec::new();
    let mut value_notes = Vec::new();

    // ---- tenpai estimate -------------------------------------------------
    let calls = p.melds.len();
    let discards = p.pond.len();
    let tenpai = if read == Read::Riichi {
        tenpai_notes.push(format!(
            "{name} declared riichi: tenpai is certain, and the hand can no longer change."
        ));
        1.0
    } else {
        let base = base_tenpai_rate(calls, discards);
        let mut est = base;
        tenpai_notes.push(match calls {
            0 => format!(
                "Closed hand with no riichi after {discards} discards: dama tenpai is uncommon, roughly {}.",
                pct(base)
            ),
            n => format!(
                "{n} call{} after {discards} discards: players in this spot are tenpai roughly {} of the time.",
                if n == 1 { "" } else { "s" },
                pct(base)
            ),
        });
        let streak = p.pond.iter().rev().take_while(|d| d.tsumogiri).count();
        if streak >= 3 && discards >= 7 {
            let bump = if calls > 0 { 0.10 } else { 0.05 };
            est += bump;
            tenpai_notes.push(format!(
                "The last {streak} discards were all tsumogiri: the hand has stopped changing, which often means it is already tenpai."
            ));
        }
        if p.pond.iter().skip(5).any(|d| d.tile == dora) {
            est += 0.08;
            tenpai_notes.push(format!(
                "They let go of the dora ({dora}) mid-hand. Players rarely do that unless the hand is nearly finished."
            ));
        }
        if let Read::OpenHonitsu(s) = read {
            let overflow = p
                .pond
                .iter()
                .rev()
                .take(2)
                .any(|d| d.tile.suit() == s);
            if overflow {
                est += 0.15;
                tenpai_notes.push(format!(
                    "They just discarded from their own honitsu suit ({}): the hand is overflowing with it, a strong tenpai sign.",
                    s.name()
                ));
            }
        }
        if calls > 0 && p.pond.last().map_or(false, |d| !d.tsumogiri) && streak == 0 && discards >= 9 {
            let late_middle = p
                .pond
                .last()
                .map_or(false, |d| !d.tile.is_honor() && (3..=7).contains(&d.tile.num()));
            if late_middle {
                est += 0.05;
                tenpai_notes.push(
                    "Their latest discard is a tedashi of a middle tile, late in the hand: useful tiles get released when a hand is complete.".to_string(),
                );
            }
        }
        est.clamp(0.01, 0.97)
    };

    // ---- value estimate --------------------------------------------------
    let mut value = match read {
        Read::Riichi => {
            let mut v = 5800.0;
            value_notes.push(
                "Dealing into a riichi costs a little under mangan on average once ura dora are counted: about 5,800 from a non-oya.".to_string(),
            );
            let f = 0.82 + 0.09 * unseen_dora;
            v *= f;
            if unseen_dora >= 3.0 {
                value_notes.push(format!(
                    "{} of the four dora ({dora}) are unaccounted for, so the hand is more likely to be expensive.",
                    unseen_dora as u8
                ));
            } else if unseen_dora <= 1.0 {
                value_notes.push(format!(
                    "You can see most of the dora ({dora}), which makes a big hand less likely."
                ));
            }
            v
        }
        Read::Quiet => {
            value_notes.push(
                "A dama tenpai is usually either cheap or already big; assume about 4,500.".to_string(),
            );
            4500.0
        }
        _ => {
            let mut han = 0.0;
            let mut yakuhai = 0;
            let mut dora_count = 0;
            for m in &p.melds {
                dora_count += m.tiles.iter().filter(|&&t| t == dora).count();
                if m.kind == MeldKind::Pon {
                    let t = m.tiles[0];
                    if t.is_dragon() {
                        yakuhai += 1;
                    }
                    if t == board.round_wind_tile() {
                        yakuhai += 1;
                    }
                    if t == board.seat_wind_tile(seat) {
                        yakuhai += 1;
                    }
                }
            }
            if yakuhai > 0 {
                han += yakuhai as f64;
                value_notes.push(format!("Visible yakuhai: {yakuhai} han."));
            }
            match read {
                Read::OpenHonitsu(s) => {
                    han += 2.0;
                    value_notes.push(format!(
                        "The calls and the pond point to a {} honitsu: 2 han open, often with yakuhai on top.",
                        s.name()
                    ));
                }
                Read::OpenTanyao => {
                    han += 1.0;
                    value_notes.push(
                        "Only simples called: most likely tanyao, 1 han, cheap unless dora are involved.".to_string(),
                    );
                }
                Read::OpenUnknown if yakuhai == 0 => {
                    han += 1.0;
                    value_notes.push(
                        "No yaku is visible yet; they need one hidden in the hand (a concealed yakuhai triplet, a straight, three colours...).".to_string(),
                    );
                }
                _ => {}
            }
            if dora_count > 0 {
                han += dora_count as f64;
                value_notes.push(format!(
                    "{dora_count} dora already exposed in their calls: every one is a han."
                ));
            }
            let hidden = 0.15 * unseen_dora;
            han += hidden;
            let v = points_for_han(han);
            value_notes.push(format!(
                "About {:.1} han counting a share of the unseen dora: roughly {} points.",
                han,
                round_points(v)
            ));
            v
        }
    };
    if dealer {
        value *= 1.5;
        value_notes.push("They are oya: everything costs 1.5 times as much.".to_string());
    }

    Threat {
        seat,
        read,
        tenpai,
        tenpai_notes,
        value,
        value_notes,
    }
}

pub fn round_points(v: f64) -> String {
    let r = (v / 100.0).round() as i64 * 100;
    let s = r.to_string();
    if s.len() > 3 {
        format!("{},{}", &s[..s.len() - 3], &s[s.len() - 3..])
    } else {
        s
    }
}
