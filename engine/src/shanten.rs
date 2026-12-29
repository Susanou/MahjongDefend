//! Shanten (distance from tenpai), waits and tile acceptance.
//!
//! `shanten` returns -1 for a complete hand, 0 for tenpai, n for n-shanten.
//! `melds` is the number of called sets; the concealed part then holds
//! `13 - 3 * melds` (or one more) tiles.

use crate::tile::{Counts, Tile, KINDS};
use std::cell::RefCell;
use std::collections::HashMap;

/// For a single suit: the most partial blocks (pairs / two-tile shapes)
/// obtainable alongside exactly `m` complete sets, or -1 if `m` is impossible.
type SuitTable = [i8; 5];

thread_local! {
    static SUIT_CACHE: RefCell<HashMap<u32, SuitTable>> = RefCell::new(HashMap::new());
}

fn suit_key(c: &[u8]) -> u32 {
    c.iter().fold(0u32, |k, &x| k * 5 + x as u32)
}

fn suit_rec(c: &mut [u8; 9], start: usize, m: usize, t: i8, best: &mut SuitTable) {
    let mut i = start;
    while i < 9 && c[i] == 0 {
        i += 1;
    }
    if i == 9 {
        if t > best[m] {
            best[m] = t;
        }
        return;
    }
    if m < 4 {
        if c[i] >= 3 {
            c[i] -= 3;
            suit_rec(c, i, m + 1, t, best);
            c[i] += 3;
        }
        if i + 2 < 9 && c[i + 1] > 0 && c[i + 2] > 0 {
            c[i] -= 1;
            c[i + 1] -= 1;
            c[i + 2] -= 1;
            suit_rec(c, i, m + 1, t, best);
            c[i] += 1;
            c[i + 1] += 1;
            c[i + 2] += 1;
        }
    }
    if c[i] >= 2 {
        c[i] -= 2;
        suit_rec(c, i, m, t + 1, best);
        c[i] += 2;
    }
    if i + 1 < 9 && c[i + 1] > 0 {
        c[i] -= 1;
        c[i + 1] -= 1;
        suit_rec(c, i, m, t + 1, best);
        c[i] += 1;
        c[i + 1] += 1;
    }
    if i + 2 < 9 && c[i + 2] > 0 {
        c[i] -= 1;
        c[i + 2] -= 1;
        suit_rec(c, i, m, t + 1, best);
        c[i] += 1;
        c[i + 2] += 1;
    }
    c[i] -= 1;
    suit_rec(c, i, m, t, best);
    c[i] += 1;
}

fn suit_table(c: &[u8]) -> SuitTable {
    let key = suit_key(c);
    if let Some(t) = SUIT_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return t;
    }
    let mut arr = [0u8; 9];
    arr.copy_from_slice(c);
    let mut best = [-1i8; 5];
    suit_rec(&mut arr, 0, 0, 0, &mut best);
    SUIT_CACHE.with(|cache| cache.borrow_mut().insert(key, best));
    best
}

fn honor_table(c: &[u8]) -> SuitTable {
    let triplets = c.iter().filter(|&&x| x >= 3).count().min(4);
    let pairs = c.iter().filter(|&&x| x == 2).count();
    let mut best = [-1i8; 5];
    for (k, slot) in best.iter_mut().enumerate().take(triplets + 1) {
        *slot = (pairs + triplets - k) as i8;
    }
    best
}

fn group_table(counts: &Counts, g: usize) -> SuitTable {
    if g < 3 {
        suit_table(&counts[g * 9..g * 9 + 9])
    } else {
        honor_table(&counts[27..34])
    }
}

/// Best `2 * sets + partial blocks (+ head)` over all ways to split the hand.
fn eval(tables: &[SuitTable; 4], melds: usize, head: bool) -> i8 {
    let mut dp: SuitTable = [-1; 5];
    dp[0] = 0;
    for tab in tables {
        let mut next: SuitTable = [-1; 5];
        for m1 in 0..5 {
            if dp[m1] < 0 {
                continue;
            }
            for m2 in 0..5 - m1 {
                if tab[m2] < 0 {
                    continue;
                }
                let v = dp[m1] + tab[m2];
                if v > next[m1 + m2] {
                    next[m1 + m2] = v;
                }
            }
        }
        dp = next;
    }
    let cap = 4usize.saturating_sub(melds);
    let mut best = 0i8;
    for (m, &t) in dp.iter().enumerate().take(cap + 1) {
        if t < 0 {
            continue;
        }
        let t = t.min((cap - m) as i8);
        let v = 2 * (m + melds) as i8 + t + head as i8;
        best = best.max(v);
    }
    best
}

/// Shanten for the standard four-sets-and-a-pair shape.
pub fn shanten_regular(counts: &Counts, melds: usize) -> i8 {
    let mut tables = [
        group_table(counts, 0),
        group_table(counts, 1),
        group_table(counts, 2),
        group_table(counts, 3),
    ];
    let mut best = eval(&tables, melds, false);
    let mut c = *counts;
    for k in 0..KINDS {
        if c[k] >= 2 {
            let g = (k / 9).min(3);
            c[k] -= 2;
            let saved = tables[g];
            tables[g] = group_table(&c, g);
            best = best.max(eval(&tables, melds, true));
            tables[g] = saved;
            c[k] += 2;
        }
    }
    8 - best
}

pub fn shanten_chiitoi(counts: &Counts) -> i8 {
    let pairs = counts.iter().filter(|&&x| x >= 2).count() as i8;
    let kinds = counts.iter().filter(|&&x| x >= 1).count() as i8;
    6 - pairs + (7 - kinds).max(0)
}

pub fn shanten_kokushi(counts: &Counts) -> i8 {
    const YAOCHU: [usize; 13] = [0, 8, 9, 17, 18, 26, 27, 28, 29, 30, 31, 32, 33];
    let kinds = YAOCHU.iter().filter(|&&k| counts[k] >= 1).count() as i8;
    let pair = YAOCHU.iter().any(|&k| counts[k] >= 2) as i8;
    13 - kinds - pair
}

/// Shanten over all hand shapes (seven pairs and thirteen orphans only when closed).
pub fn shanten(counts: &Counts, melds: usize) -> i8 {
    let mut s = shanten_regular(counts, melds);
    if melds == 0 {
        let total: u32 = counts.iter().map(|&x| x as u32).sum();
        if total >= 13 {
            s = s.min(shanten_chiitoi(counts)).min(shanten_kokushi(counts));
        }
    }
    s
}

/// Tiles that complete a tenpai hand (13 - 3*melds concealed tiles).
pub fn waits(counts: &Counts, melds: usize) -> Vec<Tile> {
    let mut c = *counts;
    let mut out = Vec::new();
    for k in 0..KINDS {
        if c[k] >= 4 {
            continue;
        }
        c[k] += 1;
        if shanten(&c, melds) == -1 {
            out.push(Tile(k as u8));
        }
        c[k] -= 1;
    }
    out
}

/// Tiles whose draw would lower the shanten of this hand, and how many
/// copies of them are still unseen.
pub fn ukeire(counts: &Counts, melds: usize, unseen: &Counts) -> (u32, Vec<Tile>) {
    let base = shanten(counts, melds);
    let mut c = *counts;
    let mut total = 0u32;
    let mut tiles = Vec::new();
    for k in 0..KINDS {
        if c[k] >= 4 || unseen[k] == 0 {
            continue;
        }
        c[k] += 1;
        if shanten(&c, melds) < base {
            total += unseen[k] as u32;
            tiles.push(Tile(k as u8));
        }
        c[k] -= 1;
    }
    (total, tiles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{parse_tiles, to_counts};

    fn sh(s: &str) -> i8 {
        shanten(&to_counts(&parse_tiles(s)), 0)
    }

    #[test]
    fn complete_and_tenpai() {
        assert_eq!(sh("123m456p789s11122z"), -1);
        assert_eq!(sh("123m456p789s1112z"), 0);
        assert_eq!(sh("123m456p789s1123z"), 1);
        assert_eq!(sh("1133557799m1122z"), -1);
        assert_eq!(sh("19m19p19s1234567z"), 0);
        assert_eq!(sh("19m19p19s12345677z"), -1);
    }

    #[test]
    fn far_hands() {
        assert_eq!(sh("1289m1289p1289s1z"), 4);
        assert_eq!(sh("2378m2378p2378s5z"), 4);
        assert_eq!(sh("123m456p79s11345z"), 2);
    }

    #[test]
    fn open_hands() {
        let c = to_counts(&parse_tiles("234m5677p"));
        assert_eq!(shanten(&c, 2), 0);
        let w = waits(&c, 2);
        assert_eq!(w, parse_tiles("47p"));
        let c = to_counts(&parse_tiles("5p"));
        assert_eq!(shanten(&c, 4), 0);
        assert_eq!(waits(&c, 4), parse_tiles("5p"));
    }

    #[test]
    fn wait_shapes() {
        let c = to_counts(&parse_tiles("2345678m123p456s"));
        assert_eq!(waits(&c, 0), parse_tiles("258m"));
        let c = to_counts(&parse_tiles("123m456p78s11155z"));
        assert_eq!(waits(&c, 0), parse_tiles("69s"));
    }
}
