//! Drill generation and grading for every training mode.

use crate::board::Board;
use crate::danger::{analyze, Defense, Label, TileReport};
use crate::lessons::{lesson, Lesson, Mode, LESSONS};
use crate::rng::Rng;
use crate::shanten::{shanten, ukeire, waits};
use crate::sim::{simulate, SimOptions};
use crate::threat::{round_points, Read};
use crate::tile::{format_tiles, list_names, to_counts, Tile, KINDS};

pub const TENPAI_BUCKETS: [(f64, f64, &str); 5] = [
    (0.0, 0.15, "Under 15%"),
    (0.15, 0.35, "15 to 35%"),
    (0.35, 0.60, "35 to 60%"),
    (0.60, 0.85, "60 to 85%"),
    (0.85, 1.01, "Over 85%"),
];

pub fn bucket_of(p: f64) -> usize {
    TENPAI_BUCKETS
        .iter()
        .position(|&(lo, hi, _)| p >= lo && p < hi)
        .unwrap_or(4)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Push,
    Fold,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PushFold {
    /// Most efficient discard.
    pub push_tile: Tile,
    /// Safest discard.
    pub fold_tile: Tile,
    /// Shanten after the efficient discard.
    pub shanten: i8,
    /// Live tiles that advance (or complete) the hand after pushing.
    pub ukeire: u32,
    pub ukeire_tiles: Vec<Tile>,
    pub han: u32,
    pub push_risk: f64,
    pub fold_risk: f64,
    /// Signed reasons: positive favours pushing.
    pub factors: Vec<(f64, String)>,
    pub score: f64,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Detail {
    Discard,
    Threat {
        /// The seat to fear most, or `None` when nobody is a real threat.
        best: Option<usize>,
    },
    Tenpai {
        seat: usize,
        estimate: f64,
    },
    PushFold(PushFold),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub seed: u64,
    pub lesson: &'static Lesson,
    pub board: Board,
    pub defense: Defense,
    pub prompt: String,
    pub detail: Detail,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Tile(Tile),
    Seat(Option<usize>),
    Bucket(usize),
    Push(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Best,
    Ok,
    Miss,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feedback {
    pub grade: Grade,
    pub headline: String,
    /// Why the answer was right or wrong.
    pub lines: Vec<String>,
    /// Why the situation is dangerous.
    pub situation: Vec<String>,
    /// What the hidden hands actually were.
    pub outcome: Vec<String>,
}

/// Threat score (tenpai chance times cost) above which an opponent counts
/// as a real threat.
pub const THREAT_THRESHOLD: f64 = 1500.0;

pub fn pct(p: f64) -> String {
    let v = p * 100.0;
    if v == 0.0 {
        "0%".to_string()
    } else if v < 10.0 {
        format!("{v:.1}%")
    } else {
        format!("{v:.0}%")
    }
}

fn mix(seed: u64, n: u64) -> u64 {
    Rng::new(seed ^ n.wrapping_mul(0xA24B_AED4_963E_E407)).next_u64()
}

fn hero_shanten(board: &Board) -> i8 {
    shanten(&board.hero_player().counts(), 0)
}

/// Capture the board on the hero's draw once `pred` has held `delay + 1` times.
fn capture(seed: u64, open_bias: bool, delay: usize, pred: &dyn Fn(&Board) -> bool) -> Option<Board> {
    let mut hits = 0;
    simulate(seed, SimOptions { open_bias }, &mut |b: &Board| {
        if pred(b) {
            hits += 1;
            hits > delay
        } else {
            false
        }
    })
}

/// Give the hero a fresh random hand from the tiles nobody has seen.
fn redeal_hero(board: &mut Board, rng: &mut Rng) {
    let hero = board.hero;
    let mut pool = std::mem::take(&mut board.players[hero].hand);
    pool.append(&mut board.wall);
    rng.shuffle(&mut pool);
    let hand: Vec<Tile> = pool.split_off(pool.len() - 14);
    board.drawn = hand.last().copied();
    board.players[hero].hand = hand;
    board.wall = pool;
}

fn riichi_index(board: &Board) -> Option<usize> {
    board
        .opponents()
        .iter()
        .position(|&s| board.players[s].in_riichi())
}

fn discard_filter(key: &str, board: &Board, def: &Defense) -> bool {
    if hero_shanten(board) <= 0 {
        return false;
    }
    if key == "multi" {
        return true;
    }
    let Some(ri) = riichi_index(board) else {
        return false;
    };
    let genbutsu = def
        .tiles
        .iter()
        .filter(|t| t.per_threat[ri].label == Label::Genbutsu)
        .count();
    let best = def.best().per_threat[ri].label;
    match key {
        "genbutsu" => genbutsu >= 1 && genbutsu <= 4,
        "suji" => genbutsu == 0 && matches!(best, Label::Suji | Label::Nakasuji),
        "honors" => genbutsu == 0 && matches!(best, Label::Honor { .. }),
        "kabe" => genbutsu == 0 && matches!(best, Label::NoChance | Label::OneChance),
        "ranking" => genbutsu == 0,
        _ => true,
    }
}

fn gen_discard(lesson: &'static Lesson, seed: u64) -> Question {
    let key = lesson.key;
    let need = if key == "multi" { 2 } else { 1 };
    let pred = move |b: &Board| b.turn() >= 5 && b.riichi_seats().len() >= need;
    let mut fallback: Option<Board> = None;
    let attempts = match key {
        "multi" => 400,
        "genbutsu" => 40,
        _ => 12,
    };
    for i in 0..attempts {
        let s = mix(seed, i);
        let Some(board) = capture(s, false, (s % 3) as usize, &pred) else {
            continue;
        };
        if key != "multi" && board.riichi_seats().len() != 1 {
            continue;
        }
        let def = analyze(&board);
        if discard_filter(key, &board, &def) {
            return discard_question(lesson, seed, board, def);
        }
        if fallback.is_none() {
            fallback = Some(board);
        }
    }
    // Natural hands did not produce the pattern: redeal the hero's hand.
    let mut board = fallback.unwrap_or_else(|| any_board(seed));
    let mut rng = Rng::new(mix(seed, 9999));
    for _ in 0..600 {
        redeal_hero(&mut board, &mut rng);
        let def = analyze(&board);
        if discard_filter(key, &board, &def) {
            return discard_question(lesson, seed, board, def);
        }
    }
    let def = analyze(&board);
    discard_question(lesson, seed, board, def)
}

fn any_board(seed: u64) -> Board {
    for i in 0..10_000 {
        if let Some(b) = capture(mix(seed, 50_000 + i), false, 0, &|b: &Board| {
            b.turn() >= 6 && !b.riichi_seats().is_empty()
        }) {
            return b;
        }
    }
    unreachable!("simulator always produces a riichi board eventually")
}

fn discard_question(lesson: &'static Lesson, seed: u64, board: Board, defense: Defense) -> Question {
    let names: Vec<String> = board
        .riichi_seats()
        .iter()
        .map(|&s| board.seat_name(s))
        .collect();
    let prompt = if names.is_empty() {
        "You are folding. Which discard is safest?".to_string()
    } else {
        format!(
            "{} declared riichi. You are folding: which discard is safest?",
            names.join(" and ")
        )
    };
    Question {
        seed,
        lesson,
        board,
        defense,
        prompt,
        detail: Detail::Discard,
    }
}

fn gen_threat(lesson: &'static Lesson, seed: u64) -> Question {
    let mut last = None;
    for i in 0..200 {
        let s = mix(seed, i);
        let target = 5 + (s % 8) as usize;
        let Some(board) = capture(s, true, 0, &|b: &Board| b.turn() >= target) else {
            continue;
        };
        let active = board
            .opponents()
            .iter()
            .filter(|&&o| board.players[o].in_riichi() || board.players[o].is_open())
            .count();
        let roll = (mix(s, 7) % 100) as usize;
        let keep = match active {
            0 => roll < 10,
            1 => roll < 25,
            _ => true,
        };
        let def = analyze(&board);
        if keep {
            return threat_question(lesson, seed, board, def);
        }
        last = Some((board, def));
    }
    let (board, def) = last.unwrap_or_else(|| {
        let b = any_board(seed);
        let d = analyze(&b);
        (b, d)
    });
    threat_question(lesson, seed, board, def)
}

fn threat_question(lesson: &'static Lesson, seed: u64, board: Board, defense: Defense) -> Question {
    let top = defense.main_threat();
    let best = if top.score() >= THREAT_THRESHOLD {
        Some(top.seat)
    } else {
        None
    };
    Question {
        seed,
        lesson,
        board,
        defense,
        prompt: "Who is the biggest threat right now?".to_string(),
        detail: Detail::Threat { best },
    }
}

fn gen_tenpai(lesson: &'static Lesson, seed: u64) -> Question {
    let mut last = None;
    for i in 0..200 {
        let s = mix(seed, i);
        let target = 5 + (s % 9) as usize;
        let Some(board) = capture(s, true, 0, &|b: &Board| b.turn() >= target) else {
            continue;
        };
        let open: Vec<usize> = board
            .opponents()
            .into_iter()
            .filter(|&o| !board.players[o].in_riichi() && board.players[o].is_open())
            .collect();
        let quiet: Vec<usize> = board
            .opponents()
            .into_iter()
            .filter(|&o| !board.players[o].in_riichi() && !board.players[o].is_open())
            .collect();
        let roll = mix(s, 11);
        let seat = if !open.is_empty() {
            Some(open[(roll % open.len() as u64) as usize])
        } else if !quiet.is_empty() && roll % 100 < 12 {
            Some(quiet[(roll / 100 % quiet.len() as u64) as usize])
        } else {
            None
        };
        let def = analyze(&board);
        if let Some(seat) = seat {
            return tenpai_question(lesson, seed, board, def, seat);
        }
        if let Some(&q) = quiet.first() {
            last = Some((board, def, q));
        }
    }
    let (board, def, seat) = last.expect("some board has a non-riichi opponent");
    tenpai_question(lesson, seed, board, def, seat)
}

fn tenpai_question(
    lesson: &'static Lesson,
    seed: u64,
    board: Board,
    defense: Defense,
    seat: usize,
) -> Question {
    let estimate = defense.threats.iter().find(|t| t.seat == seat).unwrap().tenpai;
    let prompt = format!("How likely is {} to be tenpai right now?", board.seat_name(seat));
    Question {
        seed,
        lesson,
        board,
        defense,
        prompt,
        detail: Detail::Tenpai { seat, estimate },
    }
}

/// Rough han count of the hero's closed hand if it wins after a riichi.
fn estimate_han(board: &Board, hand: &[Tile]) -> (u32, Vec<String>) {
    let dora = board.dora();
    let c = to_counts(hand);
    let mut han = 1;
    let mut parts = vec!["riichi".to_string()];
    let d = c[dora.idx()] as u32;
    if d > 0 {
        han += d;
        parts.push(format!("{d} dora"));
    }
    if hand.iter().all(|t| t.is_simple()) {
        han += 1;
        parts.push("tanyao".to_string());
    }
    for k in 27..KINDS {
        let t = Tile(k as u8);
        if c[k] >= 3 && board.is_yakuhai_for(t, board.hero) {
            han += 1;
            parts.push(format!("yakuhai {t}"));
        }
    }
    (han, parts)
}

pub fn push_fold(board: &Board, def: &Defense) -> PushFold {
    let hero = board.hero_player();
    let unseen = board.unseen_counts();
    let mut c = hero.counts();
    // Most efficient discard: lowest shanten, then widest acceptance, then safest.
    let mut best: Option<(Tile, i8, u32, f64)> = None;
    for r in &def.tiles {
        let k = r.tile.idx();
        c[k] -= 1;
        let s = shanten(&c, 0);
        let (u, _) = ukeire(&c, 0, &unseen);
        c[k] += 1;
        let better = match best {
            None => true,
            Some((_, bs, bu, bl)) => {
                s < bs || (s == bs && (u > bu || (u == bu && r.loss < bl)))
            }
        };
        if better {
            best = Some((r.tile, s, u, r.loss));
        }
    }
    let (push_tile, s, _, _) = best.unwrap();
    let fold = def.best();
    let push = def.report(push_tile).unwrap();
    c[push_tile.idx()] -= 1;
    let (live, tiles) = if s == 0 {
        let w = waits(&c, 0);
        (w.iter().map(|t| unseen[t.idx()] as u32).sum(), w)
    } else {
        ukeire(&c, 0, &unseen)
    };
    let mut after: Vec<Tile> = hero.hand.clone();
    let pos = after.iter().position(|&t| t == push_tile).unwrap();
    after.remove(pos);
    let (han, han_parts) = estimate_han(board, &after);

    let mut factors: Vec<(f64, String)> = Vec::new();
    match s {
        0 => factors.push((
            3.0,
            "You are tenpai after pushing. From tenpai you win about as often as the riichi player does.".to_string(),
        )),
        1 => factors.push((
            0.0,
            "You are 1-shanten after pushing: you still need a tile and then a win, while they only need the win.".to_string(),
        )),
        2 => factors.push((
            -3.0,
            "You are 2-shanten: far too slow to catch a hand that is already tenpai.".to_string(),
        )),
        n => factors.push((
            -6.0,
            format!("You are {n}-shanten: this hand is not going to win this round."),
        )),
    }
    if s == 0 {
        let furiten = tiles.iter().any(|t| hero.pond.iter().any(|d| d.tile == *t));
        if furiten {
            factors.push((
                -2.0,
                format!(
                    "Your wait ({}) includes a tile in your own pond: you are furiten and can only win by tsumo.",
                    list_names(&tiles)
                ),
            ));
        } else if live >= 5 && tiles.len() >= 2 {
            factors.push((
                1.0,
                format!("Good wait: {} with {live} live tiles.", list_names(&tiles)),
            ));
        } else {
            factors.push((
                -1.0,
                format!(
                    "Weak wait: {} with only {live} live tile{}.",
                    list_names(&tiles),
                    if live == 1 { "" } else { "s" }
                ),
            ));
        }
    } else if s == 1 {
        if live >= 16 {
            factors.push((
                0.5,
                format!("Wide 1-shanten: {live} live tiles reach tenpai."),
            ));
        } else {
            factors.push((
                -0.5,
                format!("Narrow 1-shanten: only {live} live tiles reach tenpai."),
            ));
        }
    }
    if s <= 1 {
        let desc = han_parts.join(" + ");
        let v = match han {
            h if h >= 4 => (2.0, format!("Big hand: {desc} is about {han} han, mangan class. Worth taking risk for.")),
            3 => (1.0, format!("Decent value: {desc} is about 3 han, often mangan with tsumo or ura dora.")),
            2 => (
                if s == 0 { 0.5 } else { 0.0 },
                format!("Modest value: {desc} is about 2 han."),
            ),
            _ => (-1.0, format!("Cheap hand: {desc} only. Little reward for the risk.")),
        };
        factors.push(v);
    }
    let pr = push.deal_in;
    let main = push.main(&def.threats);
    let risk_text = format!(
        "{push_tile} is {} against {}, about {} to deal in",
        main.label.text(push_tile).to_lowercase(),
        board.seat_name(main.seat),
        pct(pr)
    );
    factors.push(if pr < 0.03 {
        (1.0, format!("The push tile is cheap: {risk_text}."))
    } else if pr < 0.07 {
        (0.0, format!("The push tile carries moderate risk: {risk_text}."))
    } else if pr < 0.11 {
        (-1.0, format!("The push tile is dangerous: {risk_text}."))
    } else {
        (-1.5, format!("The push tile is very dangerous: {risk_text}."))
    });
    let serious: Vec<_> = def.threats.iter().filter(|t| t.tenpai >= 0.6).collect();
    if serious.iter().any(|t| board.is_dealer(t.seat)) {
        factors.push((
            -1.0,
            "The threat is oya: dealing in costs 1.5 times as much.".to_string(),
        ));
    }
    if serious.len() >= 2 {
        factors.push((
            -1.0,
            "Two opponents are likely tenpai: every push has to pass both.".to_string(),
        ));
    }
    if board.is_dealer(board.hero) {
        factors.push((
            0.5,
            "You are oya: your wins score 1.5 times as much and keep the deal.".to_string(),
        ));
    }
    if s >= 1 && board.turn() >= 12 {
        factors.push((
            -1.0,
            format!(
                "It is turn {}: few draws remain to complete a hand that is not yet tenpai.",
                board.turn()
            ),
        ));
    }
    let score: f64 = factors.iter().map(|f| f.0).sum();
    let verdict = if score >= 1.0 {
        Verdict::Push
    } else if score <= -1.0 {
        Verdict::Fold
    } else {
        Verdict::Close
    };
    PushFold {
        push_tile,
        fold_tile: fold.tile,
        shanten: s,
        ukeire: live,
        ukeire_tiles: tiles,
        han,
        push_risk: pr,
        fold_risk: fold.deal_in,
        factors,
        score,
        verdict,
    }
}

fn gen_pushfold(lesson: &'static Lesson, seed: u64) -> Question {
    let mut last = None;
    for i in 0..300 {
        let s = mix(seed, i);
        let Some(board) = capture(s, false, (s % 2) as usize, &|b: &Board| {
            b.turn() >= 5 && !b.riichi_seats().is_empty()
        }) else {
            continue;
        };
        let def = analyze(&board);
        let pf = push_fold(&board, &def);
        let dilemma = pf.push_tile != pf.fold_tile
            && pf.push_risk >= 0.035
            && pf.fold_risk <= pf.push_risk - 0.03;
        // Mostly hands with something to fight for; a few hopeless ones.
        let roll = mix(s, 3) % 100;
        let keep = match pf.shanten {
            0 | 1 => true,
            2 => roll < 30,
            _ => roll < 6,
        };
        if dilemma && keep {
            return pushfold_question(lesson, seed, board, def, pf);
        }
        if dilemma {
            last = Some((board, def, pf));
        }
    }
    let (board, def, pf) = last.unwrap_or_else(|| {
        let b = any_board(seed);
        let d = analyze(&b);
        let p = push_fold(&b, &d);
        (b, d, p)
    });
    pushfold_question(lesson, seed, board, def, pf)
}

fn pushfold_question(
    lesson: &'static Lesson,
    seed: u64,
    board: Board,
    defense: Defense,
    pf: PushFold,
) -> Question {
    let state = match pf.shanten {
        0 => "tenpai".to_string(),
        n => format!("{n}-shanten"),
    };
    let prompt = format!(
        "Discarding {} keeps you {state}; {} is your safest tile. Push or fold?",
        pf.push_tile, pf.fold_tile
    );
    Question {
        seed,
        lesson,
        board,
        defense,
        prompt,
        detail: Detail::PushFold(pf),
    }
}

/// Generate a drill for a lesson key.
pub fn generate(key: &str, seed: u64) -> Question {
    let l = lesson(key).unwrap_or(&LESSONS[0]);
    match l.mode {
        Mode::Discard => gen_discard(l, seed),
        Mode::Threat => gen_threat(l, seed),
        Mode::Tenpai => gen_tenpai(l, seed),
        Mode::PushFold => gen_pushfold(l, seed),
    }
}

/// Generate a drill for free practice in a mode (mixing lessons of that mode).
pub fn generate_mode(mode: Mode, seed: u64) -> Question {
    let keys: Vec<&'static str> = LESSONS
        .iter()
        .filter(|l| l.mode == mode)
        .map(|l| l.key)
        .collect();
    let key = keys[(mix(seed, 77) % keys.len() as u64) as usize];
    generate(key, seed)
}

// ---------------------------------------------------------------------------
// Grading

fn shanten_name(s: i8) -> String {
    match s {
        i8::MIN..=0 => "tenpai".to_string(),
        n => format!("{n}-shanten"),
    }
}

/// Why the table is dangerous right now.
pub fn situation(q: &Question) -> Vec<String> {
    let b = &q.board;
    let mut out = Vec::new();
    let mut threats: Vec<_> = q.defense.threats.iter().collect();
    threats.sort_by(|a, b| b.score().partial_cmp(&a.score()).unwrap());
    for t in threats {
        if t.score() < 600.0 && t.read == Read::Quiet {
            continue;
        }
        let mut s = format!("{}: ", b.seat_name(t.seat));
        s.push_str(&t.tenpai_notes.join(" "));
        if t.score() >= 600.0 {
            s.push(' ');
            s.push_str(&t.value_notes.join(" "));
            s.push_str(&format!(
                " Expected cost of dealing in: about {} points.",
                round_points(t.value)
            ));
        }
        out.push(s);
    }
    let sh = hero_shanten(b);
    let own = match q.detail {
        Detail::Discard if sh >= 2 => format!(
            "Your own hand is {} on turn {}: too far away to race, so betaori is correct.",
            shanten_name(sh),
            b.turn()
        ),
        Detail::Discard => format!(
            "Your own hand is {} on turn {}. This drill only asks for the safest tile; whether to push is a separate decision.",
            shanten_name(sh),
            b.turn()
        ),
        _ => format!(
            "Turn {}, {} tiles left in the wall. Your hand is {}.",
            b.turn(),
            b.wall_left(),
            shanten_name(sh)
        ),
    };
    out.push(own);
    if matches!(q.detail, Detail::Discard) {
        let safe = q.defense.tiles.iter().filter(|t| t.loss < 1.0).count();
        if safe == 0 {
            out.push("You hold no completely safe tile, so you have to choose the least dangerous one.".to_string());
        } else {
            out.push(format!(
                "You hold {safe} completely safe tile kind{}. The later it gets, the more valuable each one becomes.",
                if safe == 1 { "" } else { "s" }
            ));
        }
    }
    out
}

/// What the hidden hands really were, and what the chosen tile would have done.
fn outcome(q: &Question, discard: Option<Tile>) -> Vec<String> {
    let b = &q.board;
    let mut out = Vec::new();
    let mut hit: Vec<String> = Vec::new();
    for s in b.opponents() {
        let name = b.seat_name(s);
        let w = b.true_waits(s);
        let hand = format_tiles(&b.players[s].hand);
        if !w.is_empty() {
            out.push(format!("{name} was tenpai with {hand}, waiting on {}.", list_names(&w)));
            if let Some(t) = discard {
                let safe = b.safe_against(s)[t.idx()].is_some();
                if w.contains(&t) && !safe {
                    hit.push(name);
                }
            }
        } else if b.players[s].is_open() || matches!(q.detail, Detail::Threat { .. } | Detail::Tenpai { .. }) {
            out.push(format!(
                "{name} was {} with {hand}.",
                shanten_name(b.true_shanten(s))
            ));
        }
    }
    if let Some(t) = discard {
        if hit.is_empty() {
            out.push(format!("This time {t} would have passed."));
        } else {
            out.push(format!(
                "This time {t} would have dealt in to {}.",
                hit.join(" and ")
            ));
        }
        out.push("One hand proves little either way: over many hands the percentages are what you get.".to_string());
    }
    out
}

fn describe(q: &Question, r: &TileReport) -> String {
    let main = r.main(&q.defense.threats);
    format!(
        "{}: {} against {}, about {} to deal in, costing {} points on average.",
        r.tile,
        main.label.text(r.tile).to_lowercase(),
        q.board.seat_name(main.seat),
        pct(r.deal_in),
        round_points(r.loss)
    )
}

pub fn grade(q: &Question, answer: &Answer) -> Feedback {
    let b = &q.board;
    let def = &q.defense;
    let situation = situation(q);
    match (&q.detail, answer) {
        (Detail::Discard, Answer::Tile(t)) => {
            let best = def.best();
            let chosen = def.report(*t).unwrap_or(best);
            let diff = chosen.loss - best.loss;
            let grade = if diff <= (0.1 * best.loss).max(30.0) {
                Grade::Best
            } else if diff <= 150.0 {
                Grade::Ok
            } else {
                Grade::Miss
            };
            let mut lines = vec![describe(q, chosen)];
            if chosen.tile != best.tile {
                if grade == Grade::Best {
                    lines.push(format!(
                        "{} rates as practically equal. Either is fine.",
                        best.tile
                    ));
                } else {
                    lines.push(format!("Safest was {}", describe(q, best)));
                    if let Some(n) = best.main(&def.threats).notes.first() {
                        lines.push(format!("Why {} is better: {}", best.tile, n));
                    }
                    if let Some(n) = chosen.main(&def.threats).notes.first() {
                        lines.push(format!("Why {} is worse: {}", chosen.tile, n));
                    }
                }
            } else if let Some(n) = best.main(&def.threats).notes.first() {
                lines.push(n.clone());
            }
            if chosen.is_dora && chosen.loss > 1.0 {
                lines.push(format!(
                    "{} is the dora: if it deals in, their hand is a han more expensive.",
                    chosen.tile
                ));
            }
            if grade != Grade::Miss && chosen.count >= 2 && chosen.deal_in < 0.03 {
                lines.push(format!(
                    "You hold {} copies of {}, so it also covers your next turn{}.",
                    chosen.count,
                    chosen.tile,
                    if chosen.count > 2 { "s" } else { "" }
                ));
            }
            let headline = match grade {
                Grade::Best => "Safest discard.".to_string(),
                Grade::Ok => format!("Reasonable, but {} was safer.", best.tile),
                Grade::Miss => format!("Too dangerous. {} was the safest tile.", best.tile),
            };
            Feedback {
                grade,
                headline,
                lines,
                situation,
                outcome: outcome(q, Some(*t)),
            }
        }
        (Detail::Threat { best }, Answer::Seat(choice)) => {
            let top = def.main_threat();
            let score_of = |s: usize| def.threats.iter().find(|t| t.seat == s).unwrap().score();
            let grade = match (best, choice) {
                (None, None) => Grade::Best,
                (Some(bs), Some(c)) if bs == c => Grade::Best,
                (Some(_), Some(c)) if score_of(*c) >= 0.85 * top.score() => Grade::Best,
                (Some(_), Some(c)) if score_of(*c) >= 0.6 * top.score() => Grade::Ok,
                (None, Some(c)) if *c == top.seat && top.score() >= 900.0 => Grade::Ok,
                (Some(_), None) if top.score() < 1.3 * THREAT_THRESHOLD => Grade::Ok,
                _ => Grade::Miss,
            };
            let headline = match best {
                Some(s) => format!(
                    "{} {} is the main threat.",
                    match grade {
                        Grade::Best => "Correct:",
                        Grade::Ok => "Close:",
                        Grade::Miss => "No:",
                    },
                    b.seat_name(*s)
                ),
                None => format!(
                    "{} nobody is a serious threat yet.",
                    match grade {
                        Grade::Best => "Correct:",
                        Grade::Ok => "Close:",
                        Grade::Miss => "No:",
                    }
                ),
            };
            let mut ranked: Vec<_> = def.threats.iter().collect();
            ranked.sort_by(|a, b| b.score().partial_cmp(&a.score()).unwrap());
            let mut lines: Vec<String> = ranked
                .iter()
                .map(|t| {
                    format!(
                        "{}: tenpai about {}, cost about {} points if you deal in. Threat score {}.",
                        b.seat_name(t.seat),
                        pct(t.tenpai),
                        round_points(t.value),
                        round_points(t.score())
                    )
                })
                .collect();
            lines.push(format!(
                "Threat score is the chance of tenpai times the cost. Below about {} it is not yet worth bending your hand for.",
                round_points(THREAT_THRESHOLD)
            ));
            Feedback {
                grade,
                headline,
                lines,
                situation,
                outcome: outcome(q, None),
            }
        }
        (Detail::Tenpai { seat, estimate }, Answer::Bucket(choice)) => {
            let right = bucket_of(*estimate);
            let dist = right.abs_diff(*choice);
            let grade = match dist {
                0 => Grade::Best,
                1 => Grade::Ok,
                _ => Grade::Miss,
            };
            let name = b.seat_name(*seat);
            let headline = format!(
                "{} the estimate for {name} is about {} ({}).",
                match grade {
                    Grade::Best => "Correct:",
                    Grade::Ok => "Close:",
                    Grade::Miss => "Off:",
                },
                pct(*estimate),
                TENPAI_BUCKETS[right].2.to_lowercase()
            );
            let t = def.threats.iter().find(|t| t.seat == *seat).unwrap();
            let lines = t.tenpai_notes.clone();
            let mut out = Vec::new();
            let w = b.true_waits(*seat);
            let hand = format_tiles(&b.players[*seat].hand);
            if w.is_empty() {
                out.push(format!(
                    "In this hand {name} was {} with {hand}.",
                    shanten_name(b.true_shanten(*seat))
                ));
            } else {
                out.push(format!(
                    "In this hand {name} really was tenpai with {hand}, waiting on {}.",
                    list_names(&w)
                ));
            }
            out.push("A single hand cannot confirm a percentage. Aim for estimates that hold up over many drills.".to_string());
            Feedback {
                grade,
                headline,
                lines,
                situation: Vec::new(),
                outcome: out,
            }
        }
        (Detail::PushFold(pf), Answer::Push(push)) => {
            let grade = match (pf.verdict, push) {
                (Verdict::Push, true) | (Verdict::Fold, false) => Grade::Best,
                (Verdict::Close, _) => Grade::Ok,
                _ => Grade::Miss,
            };
            let headline = match pf.verdict {
                Verdict::Push => format!(
                    "{} push {}.",
                    if grade == Grade::Best { "Correct:" } else { "No:" },
                    pf.push_tile
                ),
                Verdict::Fold => format!(
                    "{} fold with {}.",
                    if grade == Grade::Best { "Correct:" } else { "No:" },
                    pf.fold_tile
                ),
                Verdict::Close => "Close call: both plays are defensible here.".to_string(),
            };
            let mut lines: Vec<String> = pf
                .factors
                .iter()
                .map(|(v, text)| {
                    let mark = if *v > 0.0 {
                        "Push"
                    } else if *v < 0.0 {
                        "Fold"
                    } else {
                        "Neutral"
                    };
                    format!("[{mark}] {text}")
                })
                .collect();
            lines.push(match pf.verdict {
                Verdict::Push if pf.shanten == 0 => format!(
                    "On balance the reasons to push outweigh the risk: discard {} and declare riichi.",
                    pf.push_tile
                ),
                Verdict::Push => format!(
                    "On balance the reasons to push outweigh the risk: discard {}, and reassess if the next tile is worse.",
                    pf.push_tile
                ),
                Verdict::Fold => format!(
                    "On balance the risk outweighs the reward: betaori, starting with {} (about {} to deal in).",
                    pf.fold_tile,
                    pct(pf.fold_risk)
                ),
                Verdict::Close => "The reasons roughly cancel out. Strong players split on spots like this; score situation and table read decide.".to_string(),
            });
            let t = if *push { pf.push_tile } else { pf.fold_tile };
            Feedback {
                grade,
                headline,
                lines,
                situation,
                outcome: outcome(q, Some(t)),
            }
        }
        _ => Feedback {
            grade: Grade::Miss,
            headline: "That answer does not fit this question.".to_string(),
            lines: Vec::new(),
            situation,
            outcome: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lesson_generates_and_grades() {
        for l in LESSONS {
            for seed in 0..25u64 {
                let q = generate(l.key, seed * 7919 + 1);
                assert_eq!(q.board.hero_player().hand.len(), 14, "{}", l.key);
                let answer = match &q.detail {
                    Detail::Discard => Answer::Tile(q.defense.best().tile),
                    Detail::Threat { best } => Answer::Seat(*best),
                    Detail::Tenpai { estimate, .. } => Answer::Bucket(bucket_of(*estimate)),
                    Detail::PushFold(pf) => Answer::Push(pf.verdict != Verdict::Fold),
                };
                let fb = grade(&q, &answer);
                assert_ne!(fb.grade, Grade::Miss, "{} seed {seed}", l.key);
                assert!(!fb.headline.is_empty());
            }
        }
    }

    #[test]
    fn generation_is_deterministic() {
        let a = generate("suji", 42);
        let b = generate("suji", 42);
        assert_eq!(a.board, b.board);
    }

    #[test]
    fn genbutsu_is_never_a_true_wait() {
        for seed in 0..60u64 {
            let q = generate("genbutsu", seed);
            for r in &q.defense.tiles {
                for (d, t) in r.per_threat.iter().zip(&q.defense.threats) {
                    if d.label == Label::Genbutsu {
                        assert!(!q.board.true_waits(t.seat).contains(&r.tile));
                    }
                }
            }
        }
    }
}
