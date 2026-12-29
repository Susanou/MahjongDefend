//! The danger model.
//!
//! For one opponent we enumerate every wait shape they could be holding
//! (open waits, closed waits, edge waits, pair waits, single waits), remove
//! the ones the table rules out (furiten through their safe tiles, walls of
//! visible tiles) and weight the rest. The chance that a tile deals in is the
//! share of the remaining weight that wins on it. Suji, kabe, honor counting
//! and the like all fall out of that one enumeration, and so do the reasons
//! shown to the trainee.

use crate::board::{Board, SafeReason};
use crate::threat::{Read, Threat};
use crate::tile::{Counts, Suit, Tile, KINDS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormKind {
    /// Two-sided wait such as 4-5 waiting on 3 and 6.
    Ryanmen,
    /// Closed (middle) wait such as 4-6 waiting on 5.
    Kanchan,
    /// Edge wait: 1-2 waiting on 3, or 8-9 waiting on 7.
    Penchan,
    /// Pair wait (two pairs, either completes).
    Shanpon,
    /// Single-tile pair wait.
    Tanki,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dead {
    /// One of the form's winning tiles is safe against them (furiten).
    Furiten(Tile),
    /// No unseen copy of a tile they would need to hold.
    Wall(Tile),
    /// Not enough unseen copies to hold a pair.
    NoPair,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub kind: FormKind,
    pub held: Vec<Tile>,
    pub waits: Vec<Tile>,
    pub weight: f64,
    pub dead: Option<Dead>,
    /// A held tile with exactly one unseen copy left.
    pub thin: Option<Tile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    Genbutsu,
    /// Honor tile with this many copies you cannot see (besides your own).
    Honor { unseen: u8 },
    /// Every two-sided wait is furiten.
    Suji,
    /// A 4, 5 or 6 with both sides furiten.
    Nakasuji,
    /// Every two-sided wait is blocked, at least one by a wall.
    NoChance,
    /// A 4, 5 or 6 with only one of its two sides ruled out.
    HalfSuji,
    /// A two-sided wait survives only through a single unseen tile.
    OneChance,
    NoSuji,
    /// The opponent's apparent hand has no use for this tile.
    OffRead,
}

impl Label {
    pub fn text(self, tile: Tile) -> String {
        let band = || match tile.num() {
            1 | 9 => "1·9",
            2 | 8 => "2·8",
            3 | 7 => "3·7",
            _ => "4·5·6",
        };
        match self {
            Label::Genbutsu => "Genbutsu".into(),
            Label::Honor { unseen: 0 } => "Jihai, last copy".into(),
            Label::Honor { unseen: 1 } => "Jihai, 1 unseen".into(),
            Label::Honor { unseen: 2 } => "Jihai, 2 unseen".into(),
            Label::Honor { .. } => "Jihai, shonpai".into(),
            Label::Suji => format!("Suji {}", band()),
            Label::Nakasuji => "Nakasuji".into(),
            Label::NoChance => "No-chance".into(),
            Label::HalfSuji => "Katasuji".into(),
            Label::OneChance => "One-chance".into(),
            Label::NoSuji => format!("Musuji {}", band()),
            Label::OffRead => "Outside their yaku".into(),
        }
    }
    /// Stable key for progress statistics.
    pub fn key(self) -> &'static str {
        match self {
            Label::Genbutsu => "genbutsu",
            Label::Honor { .. } => "honor",
            Label::Suji | Label::Nakasuji => "suji",
            Label::NoChance | Label::OneChance => "kabe",
            Label::HalfSuji => "halfsuji",
            Label::NoSuji => "nosuji",
            Label::OffRead => "read",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TileDanger {
    pub seat: usize,
    pub tile: Tile,
    /// Chance of dealing in, given that this opponent is tenpai.
    pub prob: f64,
    pub label: Label,
    pub notes: Vec<String>,
}

pub struct WaitModel {
    pub seat: usize,
    pub forms: Vec<Form>,
    pub total: f64,
    pub safe: [Option<SafeReason>; KINDS],
    pub tile_factor: [f64; KINDS],
    pub unseen: Counts,
    riichi_tile: Option<Tile>,
    early: Vec<Tile>,
    read: Read,
}

fn pair_text(a: Tile, b: Tile) -> String {
    format!("{}-{}{}", a.num(), b.num(), a.suit().letter())
}

fn waits_text(w: &[Tile]) -> String {
    if w.len() == 2 {
        pair_text(w[0], w[1])
    } else {
        w[0].name()
    }
}

impl WaitModel {
    pub fn new(board: &Board, threat: &Threat) -> WaitModel {
        let seat = threat.seat;
        let opp = &board.players[seat];
        let safe = board.safe_against(seat);
        let unseen = board.unseen_counts();
        let dora = board.dora();
        let u = |t: Tile| unseen[t.idx()] as f64;

        let riichi_tile = opp
            .pond
            .iter()
            .find(|d| d.riichi && !d.tsumogiri)
            .map(|d| d.tile)
            .filter(|t| !t.is_honor());
        let early: Vec<Tile> = opp
            .pond
            .iter()
            .take(5)
            .filter(|d| !d.riichi && !d.tile.is_honor())
            .map(|d| d.tile)
            .collect();

        let mut tile_factor = [1.0f64; KINDS];
        match threat.read {
            Read::OpenHonitsu(s) => {
                for k in 0..27 {
                    if Tile(k as u8).suit() != s {
                        tile_factor[k] = 0.08;
                    }
                }
            }
            Read::OpenTanyao => {
                for (k, f) in tile_factor.iter_mut().enumerate() {
                    if !Tile(k as u8).is_simple() {
                        *f = 0.06;
                    }
                }
            }
            _ => {}
        }

        let mut forms: Vec<Form> = Vec::new();
        let mut push = |kind: FormKind, held: Vec<Tile>, waits: Vec<Tile>, base: f64| {
            let mut weight = base;
            let mut dead = None;
            let mut thin = None;
            match kind {
                FormKind::Shanpon => {
                    let n = u(held[0]);
                    weight *= n * (n - 1.0) / 12.0;
                    if n < 2.0 {
                        dead = Some(Dead::NoPair);
                    }
                }
                FormKind::Tanki => {
                    let n = u(held[0]);
                    weight *= n / 4.0;
                    if n < 1.0 {
                        dead = Some(Dead::Wall(held[0]));
                    }
                }
                _ => {
                    for &h in &held {
                        weight *= u(h) / 4.0;
                        if u(h) < 1.0 && dead.is_none() {
                            dead = Some(Dead::Wall(h));
                        } else if u(h) == 1.0 {
                            thin = Some(h);
                        }
                    }
                }
            }
            if dead.is_none() {
                if let Some(&w) = waits.iter().find(|w| safe[w.idx()].is_some()) {
                    dead = Some(Dead::Furiten(w));
                }
            }
            // Shapes built around a tile they threw away early are less likely.
            if !matches!(kind, FormKind::Shanpon | FormKind::Tanki)
                && held.iter().any(|h| early.contains(h))
            {
                weight *= 0.6;
            }
            if let Some(r) = riichi_tile {
                // Tiles next to the riichi tile were kept until the end.
                if kind == FormKind::Ryanmen && held.contains(&r) {
                    weight *= 1.4;
                }
                // The suji of the riichi tile is a classic closed-wait trap.
                if matches!(kind, FormKind::Kanchan | FormKind::Penchan)
                    && (r.offset(3) == Some(waits[0]) || r.offset(-3) == Some(waits[0]))
                {
                    weight *= 1.6;
                }
            }
            if held.contains(&dora) {
                weight *= if matches!(kind, FormKind::Shanpon | FormKind::Tanki) {
                    1.4
                } else {
                    1.3
                };
            }
            // Shapes the apparent hand cannot contain.
            let held_factor = held
                .iter()
                .map(|h| tile_factor[h.idx()])
                .fold(1.0f64, f64::min);
            weight *= held_factor;
            if dead.is_some() {
                weight = 0.0;
            }
            forms.push(Form {
                kind,
                held,
                waits,
                weight,
                dead,
                thin,
            });
        };

        for suit in [Suit::Man, Suit::Pin, Suit::Sou] {
            let t = |n: u8| Tile::new(suit, n);
            for a in 2..=7u8 {
                push(FormKind::Ryanmen, vec![t(a), t(a + 1)], vec![t(a - 1), t(a + 2)], 3.0);
            }
            push(FormKind::Penchan, vec![t(1), t(2)], vec![t(3)], 1.1);
            push(FormKind::Penchan, vec![t(8), t(9)], vec![t(7)], 1.1);
            for a in 2..=8u8 {
                push(FormKind::Kanchan, vec![t(a - 1), t(a + 1)], vec![t(a)], 0.9);
            }
        }
        for k in 0..KINDS {
            let t = Tile(k as u8);
            let (shanpon, tanki) = if t.is_honor() {
                if board.is_yakuhai_for(t, seat) {
                    (1.5, 0.25)
                } else {
                    (1.1, 0.25)
                }
            } else if t.is_terminal() {
                (1.1, 0.2)
            } else {
                (0.7, 0.12)
            };
            push(FormKind::Shanpon, vec![t], vec![t], shanpon);
            push(FormKind::Tanki, vec![t], vec![t], tanki);
        }

        let mut total = 0.0;
        for f in &forms {
            let wf = f
                .waits
                .iter()
                .map(|w| tile_factor[w.idx()])
                .fold(0.0f64, f64::max);
            // A pair wait hand holds two pair shapes, so each carries half a hand.
            let share = if f.kind == FormKind::Shanpon { 0.5 } else { 1.0 };
            total += f.weight * wf * share;
        }

        WaitModel {
            seat,
            forms,
            total: total.max(1e-9),
            safe,
            tile_factor,
            unseen,
            riichi_tile,
            early,
            read: threat.read,
        }
    }

    pub fn danger(&self, board: &Board, tile: Tile) -> TileDanger {
        let name = board.seat_name(self.seat);
        let k = tile.idx();
        let mut notes: Vec<String> = Vec::new();

        if let Some(reason) = self.safe[k] {
            notes.push(match reason {
                SafeReason::OwnDiscard => format!(
                    "{name} discarded {tile} themselves, so it is genbutsu: furiten means they can never ron a tile in their own pond. 100% safe against them."
                ),
                SafeReason::PassedAfterRiichi { by } => format!(
                    "{} discarded {tile} after {name}'s riichi and there was no ron. A riichi hand cannot change, so that tile is genbutsu for the rest of the hand.",
                    board.seat_name(by)
                ),
                SafeReason::PassedThisTurn { by } => format!(
                    "{} discarded {tile} since {name}'s last turn and {name} did not ron it. Until {name} draws again they are in temporary furiten: safe right now, but not next turn.",
                    board.seat_name(by)
                ),
            });
            return TileDanger {
                seat: self.seat,
                tile,
                prob: 0.0,
                label: Label::Genbutsu,
                notes,
            };
        }

        let relevant: Vec<&Form> = self.forms.iter().filter(|f| f.waits.contains(&tile)).collect();
        let weight: f64 = relevant.iter().map(|f| f.weight).sum::<f64>() * self.tile_factor[k];
        let prob = (weight / self.total).min(0.6);
        let unseen = self.unseen[k];

        if self.tile_factor[k] < 0.5 {
            notes.push(match self.read {
                Read::OpenHonitsu(s) => format!(
                    "{name} appears to be going for a {} honitsu. A {} tile is almost useless to that hand.",
                    s.name(),
                    tile.suit().name()
                ),
                Read::OpenTanyao => format!(
                    "{name}'s calls are all simples, so the hand is probably tanyao: terminals and jihai cannot complete it."
                ),
                _ => String::new(),
            });
            return TileDanger {
                seat: self.seat,
                tile,
                prob,
                label: Label::OffRead,
                notes,
            };
        }

        if tile.is_honor() {
            let seen = 4 - unseen;
            notes.push(match unseen {
                0 => format!(
                    "You can see all four {tile} tiles. Nobody can hold one, so it can only lose to kokushi."
                ),
                1 => format!(
                    "You can see {seen} of the four {tile} (yours included). {name} can hold at most one, so only a tanki wait beats it. Rare."
                ),
                2 => format!(
                    "You can see {seen} of the four {tile}. {name} would need both remaining copies for a shanpon, or one for a tanki."
                ),
                _ => format!(
                    "{tile} is shonpai: no copy is visible. Jihai only lose to shanpon and tanki, but a live one is exactly what those waits tend to be{}.",
                    if board.is_yakuhai_for(tile, self.seat) {
                        ", and this one is yakuhai for them"
                    } else {
                        ""
                    }
                ),
            });
            return TileDanger {
                seat: self.seat,
                tile,
                prob,
                label: Label::Honor { unseen },
                notes,
            };
        }

        // Number tile: look at each two-sided wait that could win on it.
        let sides: Vec<&&Form> = relevant.iter().filter(|f| f.kind == FormKind::Ryanmen).collect();
        let mut alive = 0;
        let mut by_wall = 0;
        let mut thin_sides = 0;
        for f in &sides {
            let shape = pair_text(f.held[0], f.held[1]);
            let w = waits_text(&f.waits);
            match f.dead {
                Some(Dead::Furiten(x)) => {
                    notes.push(format!(
                        "A {shape} ryanmen would wait on {w}, but {x} is genbutsu against {name}. That wait would be furiten, so it is ruled out (suji)."
                    ));
                }
                Some(Dead::Wall(x)) => {
                    by_wall += 1;
                    notes.push(format!(
                        "All four {x} are visible (kabe), so nobody can hold {shape}. The {w} ryanmen is impossible."
                    ));
                }
                _ => {
                    alive += 1;
                    if let Some(x) = f.thin {
                        thin_sides += 1;
                        notes.push(format!(
                            "A {shape} ryanmen waiting on {w} is still possible, but only one {x} is unseen (one-chance), which makes it unlikely."
                        ));
                    } else {
                        notes.push(format!(
                            "A {shape} ryanmen waiting on {w} is fully possible, and ryanmen is the most common wait of all."
                        ));
                    }
                }
            }
        }
        let label = if alive == 0 {
            if by_wall > 0 {
                Label::NoChance
            } else if sides.len() == 2 {
                Label::Nakasuji
            } else {
                Label::Suji
            }
        } else if alive == thin_sides {
            Label::OneChance
        } else if alive < sides.len() {
            Label::HalfSuji
        } else {
            Label::NoSuji
        };

        // What is left besides two-sided waits.
        let mut rest: Vec<String> = Vec::new();
        let mut trap = false;
        for f in &relevant {
            if f.dead.is_some() {
                continue;
            }
            match f.kind {
                FormKind::Kanchan => {
                    rest.push(format!("kanchan ({})", pair_text(f.held[0], f.held[1])));
                    if let Some(r) = self.riichi_tile {
                        if r.offset(3) == Some(tile) || r.offset(-3) == Some(tile) {
                            trap = true;
                        }
                    }
                }
                FormKind::Penchan => {
                    rest.push(format!("penchan ({})", pair_text(f.held[0], f.held[1])))
                }
                FormKind::Shanpon => rest.push("shanpon".to_string()),
                FormKind::Tanki => rest.push("tanki".to_string()),
                FormKind::Ryanmen => {}
            }
        }
        if alive == 0 {
            if rest.is_empty() {
                notes.push("Nothing can wait on it at all.".to_string());
            } else {
                notes.push(format!(
                    "What can still beat it: {}. These are much rarer than ryanmen.",
                    join_or(&rest)
                ));
            }
        } else if !rest.is_empty() {
            notes.push(format!("It also loses to {}.", join_or(&rest)));
        }
        if unseen == 0 && alive == 0 {
            notes.push(format!(
                "You hold the last {tile}, so shanpon and tanki on it are impossible too."
            ));
        }
        if trap {
            if let Some(r) = self.riichi_tile {
                notes.push(format!(
                    "Caution: {tile} is suji of the riichi tile {r} (moro hikkake). Shapes like {} discard {r} and end in a kanchan on exactly this tile, so it is riskier than ordinary suji.",
                    trap_shape(r, tile)
                ));
            }
        }
        if let Some(r) = self.riichi_tile {
            if sides
                .iter()
                .any(|f| f.dead.is_none() && f.held.contains(&r))
            {
                notes.push(format!(
                    "The riichi tile was {r}. Tiles kept until the end sit next to the final shape, so a ryanmen built on {r} is more likely than average."
                ));
            }
        }
        if alive > 0
            && sides
                .iter()
                .any(|f| f.dead.is_none() && f.held.iter().any(|h| self.early.contains(h)))
        {
            notes.push(
                "They discarded a tile from that shape early on, which makes it somewhat less likely.".to_string(),
            );
        }

        TileDanger {
            seat: self.seat,
            tile,
            prob,
            label,
            notes,
        }
    }
}

fn trap_shape(riichi: Tile, wait: Tile) -> String {
    // e.g. riichi 5, wait 2: holding 1-3-5.
    let (lo, hi) = (wait.num() - 1, wait.num() + 1);
    let mut nums = vec![lo, hi, riichi.num()];
    nums.sort();
    format!(
        "{}{}{}{}",
        nums[0],
        nums[1],
        nums[2],
        riichi.suit().letter()
    )
}

fn join_or(items: &[String]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        n => format!("{} or {}", items[..n - 1].join(", "), items[n - 1]),
    }
}

/// One of the hero's tiles rated against every opponent.
#[derive(Clone, Debug, PartialEq)]
pub struct TileReport {
    pub tile: Tile,
    pub count: u8,
    pub is_dora: bool,
    pub per_threat: Vec<TileDanger>,
    /// Overall chance that discarding it deals in.
    pub deal_in: f64,
    /// Expected points lost by discarding it.
    pub loss: f64,
}

impl TileReport {
    /// The danger entry to headline for this tile: among the serious threats
    /// (at least half the top threat score), the one this tile is worst
    /// against. A tile that is genbutsu against all of them reads as genbutsu
    /// even if a quiet opponent adds a sliver of risk.
    pub fn main(&self, threats: &[Threat]) -> &TileDanger {
        let top = threats.iter().map(|t| t.score()).fold(0.0f64, f64::max);
        let mut best = 0;
        let mut best_v = -1.0;
        for (i, d) in self.per_threat.iter().enumerate() {
            if threats[i].score() < 0.5 * top {
                continue;
            }
            let v = d.prob * threats[i].score();
            if v > best_v {
                best_v = v;
                best = i;
            }
        }
        &self.per_threat[best]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Defense {
    /// The three opponents in seat order after the hero.
    pub threats: Vec<Threat>,
    /// Distinct tiles of the hero's hand, safest first.
    pub tiles: Vec<TileReport>,
}

impl Defense {
    pub fn report(&self, tile: Tile) -> Option<&TileReport> {
        self.tiles.iter().find(|r| r.tile == tile)
    }
    pub fn best(&self) -> &TileReport {
        &self.tiles[0]
    }
    /// The opponent with the highest tenpai-times-value score.
    pub fn main_threat(&self) -> &Threat {
        self.threats
            .iter()
            .max_by(|a, b| a.score().partial_cmp(&b.score()).unwrap())
            .unwrap()
    }
}

pub fn analyze(board: &Board) -> Defense {
    let threats: Vec<Threat> = board
        .opponents()
        .into_iter()
        .map(|s| crate::threat::assess(board, s))
        .collect();
    let models: Vec<WaitModel> = threats.iter().map(|t| WaitModel::new(board, t)).collect();
    let dora = board.dora();
    let hand = &board.hero_player().hand;
    let mut kinds: Vec<Tile> = hand.clone();
    kinds.sort();
    kinds.dedup();
    let mut tiles: Vec<TileReport> = kinds
        .into_iter()
        .map(|tile| {
            let per_threat: Vec<TileDanger> = models.iter().map(|m| m.danger(board, tile)).collect();
            let mut pass = 1.0;
            let mut loss = 0.0;
            for (d, t) in per_threat.iter().zip(&threats) {
                let p = d.prob * t.tenpai;
                pass *= 1.0 - p;
                loss += p * t.value * if tile == dora { 1.4 } else { 1.0 };
            }
            TileReport {
                tile,
                count: hand.iter().filter(|&&t| t == tile).count() as u8,
                is_dora: tile == dora,
                per_threat,
                deal_in: 1.0 - pass,
                loss,
            }
        })
        .collect();
    tiles.sort_by(|a, b| a.loss.partial_cmp(&b.loss).unwrap().then(a.tile.cmp(&b.tile)));
    Defense { threats, tiles }
}
