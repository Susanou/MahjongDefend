//! Print sample drills. Run: cargo run --release --example show -- <lesson> [seed]
use mahjong_defend_engine::quiz::*;
use mahjong_defend_engine::tile::format_tiles;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let key = args.get(1).map(String::as_str).unwrap_or("genbutsu");
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    if key == "bench" {
        for l in mahjong_defend_engine::lessons::LESSONS {
            let t = Instant::now();
            let mut worst = 0u128;
            for s in 0..200u64 {
                let t1 = Instant::now();
                let _ = generate(l.key, s);
                worst = worst.max(t1.elapsed().as_millis());
            }
            println!("{:<10} avg {:>6.1} ms  worst {} ms", l.key, t.elapsed().as_millis() as f64 / 200.0, worst);
        }
        return;
    }
    let q = generate(key, seed);
    let b = &q.board;
    println!("{} | turn {} | dora {} | hero seat {}", b.round_label(), b.turn(), b.dora(), b.hero);
    for s in b.opponents() {
        let p = &b.players[s];
        let pond: Vec<String> = p.pond.iter().map(|d| format!("{}{}{}", d.tile, if d.riichi { "*" } else { "" }, if d.called_by.is_some() { "^" } else { "" })).collect();
        let melds: Vec<String> = p.melds.iter().map(|m| format_tiles(&m.tiles)).collect();
        println!("{:<9}{} pond: {}  melds: {:?}", b.seat_name(s), if s == 0 { "(oya)" } else { "" }, pond.join(" "), melds);
    }
    println!("Hand: {}", format_tiles(&b.hero_player().hand));
    println!("Q: {}", q.prompt);
    for r in &q.defense.tiles {
        let m = r.main(&q.defense.threats);
        println!("  {:<6} {:<18} {:>6}  loss {:>5.0}", r.tile.name(), m.label.text(r.tile), pct(r.deal_in), r.loss);
        for n in &m.notes { println!("         - {n}"); }
    }
    let ans = match &q.detail {
        Detail::Discard => Answer::Tile(q.defense.tiles.last().unwrap().tile),
        Detail::Threat { best } => Answer::Seat(*best),
        Detail::Tenpai { estimate, .. } => Answer::Bucket(bucket_of(*estimate)),
        Detail::PushFold(_) => Answer::Push(true),
    };
    let fb = grade(&q, &ans);
    println!("\n{:?}: {}", fb.grade, fb.headline);
    for l in &fb.lines { println!("  * {l}"); }
    println!("Situation:"); for l in &fb.situation { println!("  * {l}"); }
    println!("Outcome:"); for l in &fb.outcome { println!("  * {l}"); }
}
