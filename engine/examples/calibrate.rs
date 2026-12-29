//! Compare the danger model and the tenpai-rate table with what actually
//! happens in simulated hands. Run: cargo run --release --example calibrate
use mahjong_defend_engine::board::Board;
use mahjong_defend_engine::danger::WaitModel;
use mahjong_defend_engine::sim::{simulate, SimOptions};
use mahjong_defend_engine::threat::{assess, base_tenpai_rate};
use mahjong_defend_engine::tile::Tile;
use std::collections::BTreeMap;

fn main() {
    let mut by_label: BTreeMap<String, (f64, f64, f64)> = BTreeMap::new();
    let mut boards = 0;
    let mut turns = 0usize;
    for seed in 0..20000u64 {
        let Some(b) = simulate(seed, SimOptions::default(), &mut |b: &Board| {
            b.turn() >= 5 && b.riichi_seats().len() == 1
        }) else { continue };
        boards += 1;
        turns += b.turn();
        let seat = b.riichi_seats()[0];
        let threat = assess(&b, seat);
        let model = WaitModel::new(&b, &threat);
        let waits = b.true_waits(seat);
        for k in 0..34u8 {
            let t = Tile(k);
            if b.unseen_counts()[k as usize] == 0 && !b.hero_player().hand.contains(&t) { continue; }
            let d = model.danger(&b, t);
            let e = by_label.entry(d.label.text(t)).or_insert((0.0, 0.0, 0.0));
            e.0 += 1.0;
            e.1 += d.prob;
            e.2 += waits.contains(&t) as u8 as f64;
        }
    }
    println!("{boards} single-riichi boards, mean turn {:.1}", turns as f64 / boards as f64);
    println!("{:<22} {:>8} {:>10} {:>10}", "label", "n", "model %", "actual %");
    for (k, (n, p, a)) in &by_label {
        println!("{:<22} {:>8} {:>10.2} {:>10.2}", k, n, 100.0 * p / n, 100.0 * a / n);
    }

    // Tenpai rate by calls and discards.
    let mut rate: BTreeMap<(usize, usize), (f64, f64, f64)> = BTreeMap::new();
    for seed in 0..20000u64 {
        let want = 4 + (seed % 11) as usize;
        let Some(b) = simulate(seed, SimOptions::default(), &mut |b: &Board| b.turn() >= want) else { continue };
        for s in b.opponents() {
            let p = &b.players[s];
            if p.in_riichi() { continue; }
            let key = (p.melds.len(), (p.pond.len() / 3) * 3);
            let e = rate.entry(key).or_insert((0.0, 0.0, 0.0));
            e.0 += 1.0;
            e.1 += (b.true_shanten(s) == 0) as u8 as f64;
            e.2 += assess(&b, s).tenpai;
        }
    }
    println!("\n{:<8} {:<10} {:>7} {:>9} {:>9} {:>9}", "calls", "discards", "n", "actual %", "table %", "est %");
    for ((calls, d), (n, a, e)) in &rate {
        if *n < 30.0 { continue; }
        println!("{:<8} {:<10} {:>7} {:>9.1} {:>9.1} {:>9.1}", calls, format!("{}-{}", d, d + 2), n, 100.0 * a / n, 100.0 * base_tenpai_rate(*calls, d + 1), 100.0 * e / n);
    }
}
