//! Tile representation.
//!
//! A tile kind is an index 0..34:
//! 0..9 man (characters), 9..18 pin (circles), 18..27 sou (bamboo),
//! 27..31 winds (E S W N), 31..34 dragons (white, green, red).

use std::fmt;

pub const KINDS: usize = 34;
pub type Counts = [u8; KINDS];

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Tile(pub u8);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Suit {
    Man,
    Pin,
    Sou,
    Honor,
}

impl Suit {
    pub fn letter(self) -> char {
        match self {
            Suit::Man => 'm',
            Suit::Pin => 'p',
            Suit::Sou => 's',
            Suit::Honor => 'z',
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Suit::Man => "man",
            Suit::Pin => "pin",
            Suit::Sou => "sou",
            Suit::Honor => "honor",
        }
    }
}

pub const HONOR_NAMES: [&str; 7] = ["Ton", "Nan", "Shaa", "Pei", "Haku", "Hatsu", "Chun"];
pub const WIND_NAMES: [&str; 4] = ["Ton", "Nan", "Shaa", "Pei"];

impl Tile {
    pub fn new(suit: Suit, num: u8) -> Tile {
        let base = match suit {
            Suit::Man => 0,
            Suit::Pin => 9,
            Suit::Sou => 18,
            Suit::Honor => 27,
        };
        Tile(base + num - 1)
    }
    pub fn idx(self) -> usize {
        self.0 as usize
    }
    pub fn suit(self) -> Suit {
        match self.0 / 9 {
            0 => Suit::Man,
            1 => Suit::Pin,
            2 => Suit::Sou,
            _ => Suit::Honor,
        }
    }
    /// Suit index 0..3 for number tiles, 3 for honors.
    pub fn suit_idx(self) -> usize {
        (self.0 / 9) as usize
    }
    /// 1..=9 for number tiles, 1..=7 for honors.
    pub fn num(self) -> u8 {
        self.0 % 9 + 1
    }
    pub fn is_honor(self) -> bool {
        self.0 >= 27
    }
    pub fn is_wind(self) -> bool {
        (27..31).contains(&self.0)
    }
    pub fn is_dragon(self) -> bool {
        self.0 >= 31
    }
    pub fn is_terminal(self) -> bool {
        !self.is_honor() && (self.num() == 1 || self.num() == 9)
    }
    pub fn is_simple(self) -> bool {
        !self.is_honor() && !self.is_terminal()
    }
    /// The tile a dora indicator points at.
    pub fn dora_next(self) -> Tile {
        if self.is_wind() {
            Tile(27 + (self.0 - 27 + 1) % 4)
        } else if self.is_dragon() {
            Tile(31 + (self.0 - 31 + 1) % 3)
        } else {
            let base = self.0 / 9 * 9;
            Tile(base + (self.0 - base + 1) % 9)
        }
    }
    /// Short notation such as `5p` or `Ton`.
    pub fn name(self) -> String {
        if self.is_honor() {
            HONOR_NAMES[(self.0 - 27) as usize].to_string()
        } else {
            format!("{}{}", self.num(), self.suit().letter())
        }
    }
    /// Same-suit tile offset by `d`, if it exists (number tiles only).
    pub fn offset(self, d: i8) -> Option<Tile> {
        if self.is_honor() {
            return None;
        }
        let n = self.num() as i8 + d;
        if (1..=9).contains(&n) {
            Some(Tile::new(self.suit(), n as u8))
        } else {
            None
        }
    }
}

impl fmt::Display for Tile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Parse compact notation like `123m456p77z` into tiles.
pub fn parse_tiles(s: &str) -> Vec<Tile> {
    let mut out = Vec::new();
    let mut pending: Vec<u8> = Vec::new();
    for ch in s.chars() {
        if let Some(d) = ch.to_digit(10) {
            pending.push(d as u8);
        } else {
            let suit = match ch {
                'm' => Suit::Man,
                'p' => Suit::Pin,
                's' => Suit::Sou,
                'z' => Suit::Honor,
                _ => continue,
            };
            for &d in &pending {
                out.push(Tile::new(suit, d));
            }
            pending.clear();
        }
    }
    out
}

pub fn to_counts(tiles: &[Tile]) -> Counts {
    let mut c = [0u8; KINDS];
    for t in tiles {
        c[t.idx()] += 1;
    }
    c
}

/// Compact notation of a tile list, e.g. `123m55p`.
pub fn format_tiles(tiles: &[Tile]) -> String {
    let mut sorted = tiles.to_vec();
    sorted.sort();
    let mut out = String::new();
    let mut last: Option<Suit> = None;
    for t in sorted {
        if let Some(s) = last {
            if s != t.suit() {
                out.push(s.letter());
            }
        }
        out.push(char::from(b'0' + t.num()));
        last = Some(t.suit());
    }
    if let Some(s) = last {
        out.push(s.letter());
    }
    out
}

/// Join tile names in prose: "3p, 4p and Ton".
pub fn list_names(tiles: &[Tile]) -> String {
    let names: Vec<String> = tiles.iter().map(|t| t.name()).collect();
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n => format!("{} and {}", names[..n - 1].join(", "), names[n - 1]),
    }
}
