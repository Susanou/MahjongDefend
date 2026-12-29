//! A lightweight four-player hand simulator.
//!
//! Every training board comes from a real simulated hand, so ponds, calls and
//! riichi declarations are consistent with actual hidden hands that can be
//! revealed after the trainee answers. The AI plays simple tile efficiency,
//! declares riichi when closed and tenpai, and a few opponents pursue open
//! hands (yakuhai, half flush, all simples).

use crate::board::{Board, Discard, Meld, MeldKind, Player, Strategy};
use crate::rng::Rng;
use crate::shanten::{shanten, ukeire, waits};
use crate::tile::{to_counts, Counts, Suit, Tile, KINDS};

#[derive(Clone, Copy, Debug, Default)]
pub struct SimOptions {
    /// Make opponents more willing to go for open hands.
    pub open_bias: bool,
}

fn strategy_counts(c: &Counts, strategy: Strategy) -> Counts {
    let mut f = *c;
    match strategy {
        Strategy::Honitsu(s) => {
            for k in 0..27 {
                if Tile(k as u8).suit() != s {
                    f[k] = 0;
                }
            }
        }
        Strategy::Tanyao => {
            for k in 0..KINDS {
                if !Tile(k as u8).is_simple() {
                    f[k] = 0;
                }
            }
        }
        _ => {}
    }
    f
}

fn yakuhai_secured(b: &Board, seat: usize, c: &Counts) -> bool {
    let p = &b.players[seat];
    p.melds
        .iter()
        .any(|m| m.kind == MeldKind::Pon && b.is_yakuhai_for(m.tiles[0], seat))
        || (27..KINDS).any(|k| c[k] >= 3 && b.is_yakuhai_for(Tile(k as u8), seat))
}

/// Does the hand (concealed counts including the winning tile) have a yaku
/// that survives being open?
fn has_open_yaku(b: &Board, seat: usize, c: &Counts) -> bool {
    if yakuhai_secured(b, seat, c) {
        return true;
    }
    let p = &b.players[seat];
    let mut all: Vec<Tile> = Vec::new();
    for k in 0..KINDS {
        if c[k] > 0 {
            all.push(Tile(k as u8));
        }
    }
    for m in &p.melds {
        all.extend(m.tiles);
    }
    if all.iter().all(|t| t.is_simple()) {
        return true;
    }
    let mut suits = [false; 3];
    for t in &all {
        if !t.is_honor() {
            suits[t.suit_idx()] = true;
        }
    }
    suits.iter().filter(|&&x| x).count() == 1
}

fn pick_strategy(b: &Board, seat: usize, rng: &mut Rng, opts: SimOptions) -> Strategy {
    let c = b.players[seat].counts();
    let bias = opts.open_bias;
    let has_yakuhai_pair = (27..KINDS).any(|k| c[k] >= 2 && b.is_yakuhai_for(Tile(k as u8), seat));
    if has_yakuhai_pair && rng.chance(if bias { 0.95 } else { 0.8 }) {
        return Strategy::Yakuhai;
    }
    let honors: u8 = c[27..].iter().sum();
    for (i, suit) in [Suit::Man, Suit::Pin, Suit::Sou].into_iter().enumerate() {
        let n: u8 = c[i * 9..i * 9 + 9].iter().sum();
        let need = if bias { 8 } else { 9 };
        if n + honors >= need && n >= 6 && rng.chance(if bias { 0.9 } else { 0.7 }) {
            return Strategy::Honitsu(suit);
        }
    }
    let simples: u8 = (0..27).filter(|&k| Tile(k as u8).is_simple()).map(|k| c[k]).sum();
    let need = if bias { 10 } else { 11 };
    if simples >= need && shanten(&c, 0) <= 3 && rng.chance(if bias { 0.7 } else { 0.4 }) {
        return Strategy::Tanyao;
    }
    Strategy::Closed
}

/// How much the AI wants to keep a tile when efficiency is otherwise equal.
fn keep_value(b: &Board, seat: usize, t: Tile) -> i32 {
    let mut v = if t.is_honor() {
        if b.is_yakuhai_for(t, seat) {
            1
        } else {
            0
        }
    } else {
        match t.num() {
            1 | 9 => 2,
            2 | 8 => 3,
            3 | 7 => 4,
            _ => 5,
        }
    };
    if t == b.dora() {
        v += 3;
    }
    v
}

fn pond_has(p: &Player, t: Tile) -> bool {
    p.pond.iter().any(|d| d.tile == t)
}

/// Returns the tile to discard and whether to declare riichi with it.
fn choose_discard(b: &Board, seat: usize, drew: Option<Tile>, rng: &mut Rng) -> (Tile, bool) {
    let p = &b.players[seat];
    if p.in_riichi() {
        return (drew.expect("riichi player always draws"), false);
    }
    let melds = p.melds.len();
    let mut c = p.counts();

    // Strategy-driven junk first.
    match p.strategy {
        Strategy::Honitsu(s) => {
            let off: Vec<Tile> = p
                .hand
                .iter()
                .copied()
                .filter(|t| !t.is_honor() && t.suit() != s)
                .collect();
            if !off.is_empty() {
                let t = *off
                    .iter()
                    .min_by_key(|t| (keep_value(b, seat, **t), rng.below(8)))
                    .unwrap();
                return (t, false);
            }
        }
        Strategy::Tanyao => {
            let junk: Vec<Tile> = p.hand.iter().copied().filter(|t| !t.is_simple()).collect();
            if !junk.is_empty() {
                let t = *junk
                    .iter()
                    .min_by_key(|t| (keep_value(b, seat, **t), rng.below(8)))
                    .unwrap();
                return (t, false);
            }
        }
        _ => {}
    }

    let unseen = b.unseen_for(seat);
    let protect_pairs = p.strategy == Strategy::Yakuhai && !yakuhai_secured(b, seat, &c);
    let mut cands: Vec<(Tile, i8)> = Vec::new();
    for k in 0..KINDS {
        if c[k] == 0 {
            continue;
        }
        let t = Tile(k as u8);
        if protect_pairs && c[k] == 2 && b.is_yakuhai_for(t, seat) && unseen[k] > 0 {
            continue;
        }
        c[k] -= 1;
        cands.push((t, shanten(&c, melds)));
        c[k] += 1;
    }
    if cands.is_empty() {
        return (p.hand[0], false);
    }
    let best_s = cands.iter().map(|x| x.1).min().unwrap();
    cands.retain(|x| x.1 == best_s);
    let mut best: Option<(Tile, i64)> = None;
    for (t, _) in &cands {
        let score = if cands.len() == 1 {
            0
        } else {
            c[t.idx()] -= 1;
            let (u, _) = ukeire(&c, melds, &unseen);
            c[t.idx()] += 1;
            u as i64 * 100 - keep_value(b, seat, *t) as i64 * 10 + rng.below(8) as i64
        };
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((*t, score));
        }
    }
    let tile = best.unwrap().0;

    let mut riichi = false;
    if melds == 0 && best_s == 0 && !p.dama && b.wall.len() >= 4 && p.score >= 1000 {
        c[tile.idx()] -= 1;
        let w = waits(&c, 0);
        let furiten = w.iter().any(|&t| t == tile || pond_has(p, t));
        let live: u32 = w.iter().map(|t| unseen[t.idx()] as u32).sum();
        riichi = !furiten && live > 0;
    }
    (tile, riichi)
}

fn can_ron(b: &Board, seat: usize, tile: Tile) -> bool {
    let p = &b.players[seat];
    let melds = p.melds.len();
    let mut c = p.counts();
    if c[tile.idx()] >= 4 {
        return false;
    }
    c[tile.idx()] += 1;
    if shanten(&c, melds) != -1 {
        return false;
    }
    let has_yaku = p.in_riichi() || has_open_yaku(b, seat, &c);
    if !has_yaku {
        return false;
    }
    c[tile.idx()] -= 1;
    !waits(&c, melds).iter().any(|&w| pond_has(p, w))
}

struct Call {
    seat: usize,
    kind: MeldKind,
    used: [Tile; 2],
}

fn find_call(b: &Board, from: usize, tile: Tile) -> Option<Call> {
    // Pon takes priority over chi.
    for step in 1..4 {
        let q = (from + step) % 4;
        let p = &b.players[q];
        if q == b.hero || p.in_riichi() || p.strategy == Strategy::Closed {
            continue;
        }
        let c = p.counts();
        if c[tile.idx()] < 2 {
            continue;
        }
        let melds = p.melds.len();
        let yakuhai = b.is_yakuhai_for(tile, q);
        let before = shanten(&strategy_counts(&c, p.strategy), melds);
        let mut after_c = c;
        after_c[tile.idx()] -= 2;
        let after = shanten(&strategy_counts(&after_c, p.strategy), melds + 1);
        let improves = after < before;
        let ok = match p.strategy {
            Strategy::Yakuhai => yakuhai || (yakuhai_secured(b, q, &c) && improves),
            Strategy::Honitsu(s) => {
                (tile.is_honor() || tile.suit() == s) && (yakuhai || improves)
            }
            Strategy::Tanyao => tile.is_simple() && improves && before <= 3,
            Strategy::Closed => false,
        };
        if ok {
            return Some(Call {
                seat: q,
                kind: MeldKind::Pon,
                used: [tile, tile],
            });
        }
    }
    let q = (from + 1) % 4;
    let p = &b.players[q];
    if q == b.hero || p.in_riichi() || p.strategy == Strategy::Closed || tile.is_honor() {
        return None;
    }
    let c = p.counts();
    let melds = p.melds.len();
    let allowed = match p.strategy {
        Strategy::Yakuhai => yakuhai_secured(b, q, &c),
        Strategy::Honitsu(s) => tile.suit() == s,
        Strategy::Tanyao => tile.is_simple(),
        Strategy::Closed => false,
    };
    if !allowed {
        return None;
    }
    let before = shanten(&strategy_counts(&c, p.strategy), melds);
    if p.strategy == Strategy::Tanyao && before > 3 {
        return None;
    }
    let mut best: Option<([Tile; 2], i8)> = None;
    for (d1, d2) in [(-2i8, -1i8), (-1, 1), (1, 2)] {
        let (Some(a), Some(bb)) = (tile.offset(d1), tile.offset(d2)) else {
            continue;
        };
        if c[a.idx()] == 0 || c[bb.idx()] == 0 {
            continue;
        }
        if p.strategy == Strategy::Tanyao && !(a.is_simple() && bb.is_simple()) {
            continue;
        }
        let mut after_c = c;
        after_c[a.idx()] -= 1;
        after_c[bb.idx()] -= 1;
        let after = shanten(&strategy_counts(&after_c, p.strategy), melds + 1);
        if after < before && best.map_or(true, |(_, s)| after < s) {
            best = Some(([a, bb], after));
        }
    }
    best.map(|(used, _)| Call {
        seat: q,
        kind: MeldKind::Chi,
        used,
    })
}

fn remove_tile(hand: &mut Vec<Tile>, t: Tile) {
    let i = hand.iter().position(|&x| x == t).expect("tile in hand");
    hand.swap_remove(i);
}

/// Deal and play a hand. `capture` is consulted every time the hero has just
/// drawn; returning true stops the hand and yields that board. Returns `None`
/// if the hand ends (win or exhausted wall) before a capture.
pub fn simulate(
    seed: u64,
    opts: SimOptions,
    capture: &mut dyn FnMut(&Board) -> bool,
) -> Option<Board> {
    let mut rng = Rng::new(seed);
    let mut wall: Vec<Tile> = (0..136).map(|i| Tile((i / 4) as u8)).collect();
    rng.shuffle(&mut wall);
    let dead: Vec<Tile> = wall.split_off(136 - 14);
    let hero = rng.below(4);
    let mut players: Vec<Player> = (0..4)
        .map(|seat| Player {
            seat,
            hand: Vec::with_capacity(14),
            pond: Vec::new(),
            melds: Vec::new(),
            riichi: None,
            score: 25000,
            strategy: Strategy::Closed,
            dama: false,
        })
        .collect();
    for p in players.iter_mut() {
        for _ in 0..13 {
            p.hand.push(wall.pop().unwrap());
        }
    }
    let mut b = Board {
        seed,
        round_wind: rng.below(2) as u8,
        round_num: 1 + rng.below(4) as u8,
        hero,
        players,
        dora_indicator: dead[0],
        wall,
        next_seq: 0,
        drawn: None,
    };
    for seat in 0..4 {
        if seat != hero {
            b.players[seat].strategy = pick_strategy(&b, seat, &mut rng, opts);
            b.players[seat].dama = rng.chance(0.2);
        }
    }

    let mut cur = 0usize;
    let mut need_draw = true;
    loop {
        let mut drew = None;
        if need_draw {
            let t = b.wall.pop()?;
            b.players[cur].hand.push(t);
            drew = Some(t);
            let c = to_counts(&b.players[cur].hand);
            let melds = b.players[cur].melds.len();
            if shanten(&c, melds) == -1 && (melds == 0 || has_open_yaku(&b, cur, &c)) {
                return None; // tsumo
            }
            if cur == hero {
                b.drawn = Some(t);
                if capture(&b) {
                    return Some(b);
                }
            }
        }
        let (tile, riichi) = choose_discard(&b, cur, drew, &mut rng);
        let seq = b.next_seq;
        b.next_seq += 1;
        {
            let p = &mut b.players[cur];
            remove_tile(&mut p.hand, tile);
            p.pond.push(Discard {
                tile,
                tsumogiri: drew == Some(tile),
                riichi,
                called_by: None,
                seq,
            });
            if riichi {
                p.riichi = Some(seq);
                p.score -= 1000;
            }
        }
        for step in 1..4 {
            if can_ron(&b, (cur + step) % 4, tile) {
                return None;
            }
        }
        if !b.wall.is_empty() {
            if let Some(call) = find_call(&b, cur, tile) {
                b.players[cur].pond.last_mut().unwrap().called_by = Some(call.seat);
                let q = &mut b.players[call.seat];
                remove_tile(&mut q.hand, call.used[0]);
                remove_tile(&mut q.hand, call.used[1]);
                let mut tiles = [call.used[0], call.used[1], tile];
                tiles.sort();
                q.melds.push(Meld {
                    kind: call.kind,
                    tiles,
                    called: tile,
                    from: cur,
                });
                cur = call.seat;
                need_draw = false;
                continue;
            }
        }
        cur = (cur + 1) % 4;
        need_draw = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_boards_are_consistent() {
        let mut captured = 0;
        for seed in 0..400u64 {
            let board = simulate(seed, SimOptions::default(), &mut |b: &Board| {
                b.turn() >= 6 && !b.riichi_seats().is_empty()
            });
            let Some(b) = board else { continue };
            captured += 1;
            // Tile conservation: 136 tiles minus the 13 unseen dead-wall tiles.
            let mut total = b.wall.len() + 1;
            for p in &b.players {
                total += p.hand.len() + p.melds.len() * 3;
                total += p.visible_pond().count();
            }
            assert_eq!(total, 136 - 13, "seed {seed}");
            assert_eq!(b.hero_player().hand.len(), 14);
            for s in b.riichi_seats() {
                assert_eq!(b.true_shanten(s), 0, "riichi player is tenpai");
                // A riichi player's waits are never safe tiles.
                let safe = b.safe_against(s);
                for w in b.true_waits(s) {
                    assert!(safe[w.idx()].is_none(), "seed {seed}: wait {w} marked safe");
                }
            }
        }
        assert!(captured > 100, "only {captured} boards captured");
    }
}
