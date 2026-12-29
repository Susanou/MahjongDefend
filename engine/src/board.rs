//! A snapshot of a hand in progress, seen from the hero's seat, plus the
//! hidden truth (opponents' hands) used for the post-answer reveal.

use crate::shanten;
use crate::tile::{to_counts, Counts, Suit, Tile, KINDS};

#[derive(Clone, Debug, PartialEq)]
pub struct Discard {
    pub tile: Tile,
    /// Discarded straight from the draw (hand did not change).
    pub tsumogiri: bool,
    /// The riichi declaration tile.
    pub riichi: bool,
    /// Seat that called this tile, if any.
    pub called_by: Option<usize>,
    /// Global order of the discard within the hand.
    pub seq: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeldKind {
    Chi,
    Pon,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meld {
    pub kind: MeldKind,
    pub tiles: [Tile; 3],
    pub called: Tile,
    pub from: usize,
}

/// How a simulated player approaches the hand (hidden from the quiz).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Strategy {
    Closed,
    Yakuhai,
    Honitsu(Suit),
    Tanyao,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub seat: usize,
    /// Concealed tiles.
    pub hand: Vec<Tile>,
    pub pond: Vec<Discard>,
    pub melds: Vec<Meld>,
    /// `seq` of the riichi declaration discard.
    pub riichi: Option<u32>,
    pub score: i32,
    pub strategy: Strategy,
    pub dama: bool,
}

impl Player {
    pub fn counts(&self) -> Counts {
        to_counts(&self.hand)
    }
    pub fn in_riichi(&self) -> bool {
        self.riichi.is_some()
    }
    pub fn is_open(&self) -> bool {
        !self.melds.is_empty()
    }
    pub fn last_discard_seq(&self) -> Option<u32> {
        self.pond.last().map(|d| d.seq)
    }
    /// Discards still lying in the pond (not called away).
    pub fn visible_pond(&self) -> impl Iterator<Item = &Discard> {
        self.pond.iter().filter(|d| d.called_by.is_none())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub seed: u64,
    /// 0 = East round, 1 = South round.
    pub round_wind: u8,
    /// Hand number within the round, 1..=4.
    pub round_num: u8,
    pub hero: usize,
    pub players: Vec<Player>,
    pub dora_indicator: Tile,
    /// Remaining live wall (hidden); draws come from the end.
    pub wall: Vec<Tile>,
    pub next_seq: u32,
    /// The tile the hero just drew.
    pub drawn: Option<Tile>,
}

/// Why a tile cannot be won on by a given opponent right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SafeReason {
    /// They discarded it themselves (permanent furiten).
    OwnDiscard,
    /// Someone discarded it after their riichi and they did not win.
    PassedAfterRiichi { by: usize },
    /// Discarded since their last turn; they let it go (temporary furiten).
    PassedThisTurn { by: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Hero,
    Right,
    Across,
    Left,
}

impl Position {
    pub fn label(self) -> &'static str {
        match self {
            Position::Hero => "You",
            Position::Right => "Shimocha",
            Position::Across => "Toimen",
            Position::Left => "Kamicha",
        }
    }
    pub fn english(self) -> &'static str {
        match self {
            Position::Hero => "",
            Position::Right => "right",
            Position::Across => "across",
            Position::Left => "left",
        }
    }
}

impl Board {
    pub fn hero_player(&self) -> &Player {
        &self.players[self.hero]
    }
    pub fn dora(&self) -> Tile {
        self.dora_indicator.dora_next()
    }
    pub fn wall_left(&self) -> usize {
        self.wall.len()
    }
    /// The hero's turn number (1-based).
    pub fn turn(&self) -> usize {
        self.hero_player().pond.len() + 1
    }
    pub fn position(&self, seat: usize) -> Position {
        match (seat + 4 - self.hero) % 4 {
            0 => Position::Hero,
            1 => Position::Right,
            2 => Position::Across,
            _ => Position::Left,
        }
    }
    /// Display name: "You", "Shimocha", "Toimen" or "Kamicha".
    pub fn seat_name(&self, seat: usize) -> String {
        if seat == self.hero {
            "You".to_string()
        } else {
            self.position(seat).label().to_string()
        }
    }
    pub fn opponents(&self) -> [usize; 3] {
        [(self.hero + 1) % 4, (self.hero + 2) % 4, (self.hero + 3) % 4]
    }
    pub fn is_dealer(&self, seat: usize) -> bool {
        seat == 0
    }
    pub fn seat_wind_tile(&self, seat: usize) -> Tile {
        Tile(27 + seat as u8)
    }
    pub fn round_wind_tile(&self) -> Tile {
        Tile(27 + self.round_wind)
    }
    /// Is this honor worth a han as a triplet for the given seat?
    pub fn is_yakuhai_for(&self, tile: Tile, seat: usize) -> bool {
        tile.is_dragon() || tile == self.round_wind_tile() || tile == self.seat_wind_tile(seat)
    }
    /// Could this honor be yakuhai for anyone at the table (dragons, round wind)?
    pub fn is_value_honor(&self, tile: Tile) -> bool {
        tile.is_dragon() || tile == self.round_wind_tile()
    }

    /// Tiles on the table everybody can see: ponds, melds, dora indicator.
    pub fn table_counts(&self) -> Counts {
        let mut c = [0u8; KINDS];
        c[self.dora_indicator.idx()] += 1;
        for p in &self.players {
            for d in p.visible_pond() {
                c[d.tile.idx()] += 1;
            }
            for m in &p.melds {
                for t in m.tiles {
                    c[t.idx()] += 1;
                }
            }
        }
        c
    }
    /// Everything the hero can see, own hand included.
    pub fn visible_counts(&self) -> Counts {
        let mut c = self.table_counts();
        for t in &self.hero_player().hand {
            c[t.idx()] += 1;
        }
        c
    }
    /// Copies of each tile the hero cannot see.
    pub fn unseen_counts(&self) -> Counts {
        let v = self.visible_counts();
        let mut u = [0u8; KINDS];
        for k in 0..KINDS {
            u[k] = 4u8.saturating_sub(v[k]);
        }
        u
    }
    /// Unseen copies from an arbitrary seat's point of view.
    pub fn unseen_for(&self, seat: usize) -> Counts {
        let mut c = self.table_counts();
        for t in &self.players[seat].hand {
            c[t.idx()] += 1;
        }
        let mut u = [0u8; KINDS];
        for k in 0..KINDS {
            u[k] = 4u8.saturating_sub(c[k]);
        }
        u
    }

    /// Tiles that are 100% safe against `opp` right now, with the reason.
    pub fn safe_against(&self, opp: usize) -> [Option<SafeReason>; KINDS] {
        let mut safe = [None; KINDS];
        let o = &self.players[opp];
        let last = o.last_discard_seq();
        for p in &self.players {
            if p.seat == opp {
                continue;
            }
            for d in &p.pond {
                if let Some(r) = o.riichi {
                    if d.seq > r {
                        safe[d.tile.idx()] = Some(SafeReason::PassedAfterRiichi { by: p.seat });
                        continue;
                    }
                }
                let passed = match last {
                    Some(l) => d.seq > l,
                    None => true,
                };
                if passed && safe[d.tile.idx()].is_none() {
                    safe[d.tile.idx()] = Some(SafeReason::PassedThisTurn { by: p.seat });
                }
            }
        }
        for d in &o.pond {
            safe[d.tile.idx()] = Some(SafeReason::OwnDiscard);
        }
        safe
    }

    /// Hidden truth: shanten of a seat's current hand (13-tile hands only).
    pub fn true_shanten(&self, seat: usize) -> i8 {
        let p = &self.players[seat];
        shanten::shanten(&p.counts(), p.melds.len())
    }
    /// Hidden truth: the tiles a seat is waiting on (empty if not tenpai).
    pub fn true_waits(&self, seat: usize) -> Vec<Tile> {
        let p = &self.players[seat];
        let c = p.counts();
        if shanten::shanten(&c, p.melds.len()) == 0 {
            shanten::waits(&c, p.melds.len())
        } else {
            Vec::new()
        }
    }
    pub fn riichi_seats(&self) -> Vec<usize> {
        self.opponents()
            .into_iter()
            .filter(|&s| self.players[s].in_riichi())
            .collect()
    }
    pub fn round_label(&self) -> String {
        format!(
            "{} {}",
            if self.round_wind == 0 { "Ton" } else { "Nan" },
            self.round_num
        )
    }
}
