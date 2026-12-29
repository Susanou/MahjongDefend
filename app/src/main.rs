//! Mahjong Defend: a riichi mahjong defence trainer.
//! Client-side only: the engine runs in the browser as WebAssembly.

mod store;
mod tiles;

use leptos::prelude::*;
use mahjong_defend_engine::board::{Board, Discard, Meld, MeldKind};
use mahjong_defend_engine::danger::TileReport;
use mahjong_defend_engine::glossary::{segments, GLOSSARY};
use mahjong_defend_engine::lessons::{lesson, Block, Mode, LESSONS};
use mahjong_defend_engine::quiz::{
    self, bucket_of, pct, Answer, Detail, Feedback, Grade, Question, TENPAI_BUCKETS,
};
use mahjong_defend_engine::threat::{round_points, Read};
use mahjong_defend_engine::tile::{parse_tiles, Tile, WIND_NAMES};
use std::sync::Arc;
use store::Progress;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Home,
    Intro(&'static str),
    Drill,
    Stats,
    Glossary,
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Lesson(&'static str),
    Mode(Mode),
    Smart,
}

#[derive(Clone)]
struct Drill {
    source: Source,
    q: Arc<Question>,
    result: Option<(Answer, Arc<Feedback>)>,
    /// Answers given and best answers in this session.
    answered: u32,
    correct: u32,
}

/// Which annotations follow the romaji terms.
#[derive(Clone, Copy, PartialEq, Default)]
struct Gloss {
    kanji: bool,
    english: bool,
}

#[derive(Clone, Copy)]
struct Ctx {
    screen: RwSignal<Screen>,
    drill: RwSignal<Option<Drill>>,
    progress: RwSignal<Progress>,
    gloss: RwSignal<Gloss>,
}

fn new_seed() -> u64 {
    (js_sys::Math::random() * 9_007_199_254_740_992.0) as u64
}

fn start(ctx: Ctx, source: Source) {
    let seed = new_seed();
    let q = match source {
        Source::Lesson(key) => quiz::generate(key, seed),
        Source::Mode(mode) => quiz::generate_mode(mode, seed),
        Source::Smart => {
            let key = ctx
                .progress
                .with_untracked(|p| p.weak_lesson(js_sys::Math::random()));
            quiz::generate(key, seed)
        }
    };
    let (answered, correct) = ctx.drill.with_untracked(|d| match d {
        Some(d) if d.source == source => (d.answered, d.correct),
        _ => (0, 0),
    });
    ctx.drill.set(Some(Drill {
        source,
        q: Arc::new(q),
        result: None,
        answered,
        correct,
    }));
    ctx.screen.set(Screen::Drill);
    if let Some(w) = web_sys::window() {
        w.scroll_to_with_x_and_y(0.0, 0.0);
    }
}

fn submit(ctx: Ctx, answer: Answer) {
    let Some(mut drill) = ctx.drill.get_untracked() else {
        return;
    };
    if drill.result.is_some() {
        return;
    }
    let fb = quiz::grade(&drill.q, &answer);
    ctx.progress.update(|p| {
        p.lessons
            .entry(drill.q.lesson.key.to_string())
            .or_default()
            .record(fb.grade);
        if matches!(drill.q.detail, Detail::Discard) {
            let def = &drill.q.defense;
            let key = def.best().main(&def.threats).label.key();
            p.categories.entry(key.to_string()).or_default().record(fb.grade);
        }
        p.save();
    });
    drill.answered += 1;
    if fb.grade == Grade::Best {
        drill.correct += 1;
    }
    drill.result = Some((answer, Arc::new(fb)));
    ctx.drill.set(Some(drill));
}

// ---------------------------------------------------------------------------
// Small view helpers

thread_local! {
    /// Glosses already written out on the screen being rendered.
    static GLOSSED: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Text with the romaji terms marked up. Depending on `gloss`, the kanji/kana
/// spelling, the English gloss, or both follow the first use of each term on a
/// screen; both are always available on hover. The result is a single inline
/// element, so it behaves as one item inside flex rows.
fn gtext(text: &str, gloss: Gloss) -> AnyView {
    let parts = segments(text)
        .into_iter()
        .map(|s| match (s.kanji, s.gloss) {
            (Some(k), Some(g)) => {
                let first = (gloss.kanji || gloss.english)
                    && GLOSSED.with_borrow_mut(|seen| {
                        let new = !seen.contains(&g);
                        if new {
                            seen.push(g);
                        }
                        new
                    });
                let extra = first.then(|| {
                    let note = match (gloss.kanji, gloss.english) {
                        (true, true) => format!(" ({k} · {g})"),
                        (true, false) => format!(" ({k})"),
                        _ => format!(" ({g})"),
                    };
                    view! { <span class="gloss">{note}</span> }
                });
                view! { <span class="term" title=format!("{k} · {g}")>{s.text}</span>{extra} }
                    .into_any()
            }
            _ => s.text.into_any(),
        })
        .collect_view();
    view! { <span>{parts}</span> }.into_any()
}

fn tile(t: Tile, class: &str) -> AnyView {
    view! { <span class=format!("tile {class}") inner_html=tiles::tile_svg(t)></span> }.into_any()
}

fn tile_row(ts: &[Tile], class: &str) -> AnyView {
    ts.iter().map(|&t| tile(t, class)).collect_view().into_any()
}

fn risk_class(p: f64) -> &'static str {
    if p < 0.005 {
        "risk-safe"
    } else if p < 0.03 {
        "risk-low"
    } else if p < 0.07 {
        "risk-mid"
    } else {
        "risk-high"
    }
}

fn grade_class(g: Grade) -> &'static str {
    match g {
        Grade::Best => "grade-best",
        Grade::Ok => "grade-ok",
        Grade::Miss => "grade-miss",
    }
}

// ---------------------------------------------------------------------------
// Table

/// Winds and round numbers as written on a table; the centre block always
/// uses these, whatever the annotation toggles say.
const WIND_KANJI: [&str; 4] = ["東", "南", "西", "北"];

/// A number below 100 in kanji numerals, e.g. 62 → 六十二.
fn num_kanji(n: usize) -> String {
    const DIGITS: [&str; 10] = ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
    let (tens, ones) = (n / 10 % 10, n % 10);
    let mut s = String::new();
    if tens > 1 {
        s.push_str(DIGITS[tens]);
    }
    if tens > 0 {
        s.push('十');
    }
    if ones > 0 || tens == 0 {
        s.push_str(DIGITS[ones]);
    }
    s
}

/// The round in kanji, e.g. 南三局.
fn round_kanji(b: &Board) -> String {
    format!("{}{}局", WIND_KANJI[b.round_wind as usize % 4], num_kanji(b.round_num as usize))
}

/// Side of the table a seat sits on, by its position relative to the hero.
const SIDES: [&str; 4] = ["bottom", "right", "top", "left"];

/// A pond laid out as on a real table: rows of six, the third row running on.
fn pond_view(pond: &[Discard], marks: bool) -> AnyView {
    let (first, rest) = pond.split_at(pond.len().min(6));
    let (second, third) = rest.split_at(rest.len().min(6));
    let rows = [first, second, third]
        .into_iter()
        .map(|row| {
            let tiles = row
                .iter()
                .map(|d| {
                    let mut class = String::from("pond-tile");
                    if marks && d.tsumogiri {
                        class.push_str(" tsumogiri");
                    }
                    if marks && d.riichi {
                        class.push_str(" sideways");
                    }
                    if d.called_by.is_some() {
                        class.push_str(" called");
                    }
                    tile(d.tile, &class)
                })
                .collect_view();
            view! { <div class="pond-row">{tiles}</div> }
        })
        .collect_view();
    view! { <div class="pond">{rows}</div> }.into_any()
}

/// A called set, with the claimed tile turned sideways on the side it came from.
fn meld_view(m: &Meld, seat: usize) -> AnyView {
    let mut rest: Vec<Tile> = m.tiles.to_vec();
    if let Some(i) = rest.iter().position(|&t| t == m.called) {
        rest.remove(i);
    }
    let at = match (m.from + 4 - seat) % 4 {
        3 => 0,
        2 => 1,
        _ => 2,
    };
    let mut tiles: Vec<AnyView> = rest.iter().map(|&t| tile(t, "")).collect();
    tiles.insert(at.min(tiles.len()), tile(m.called, "sideways"));
    let kind = match m.kind {
        MeldKind::Pon => "pon",
        MeldKind::Chi => "chi",
    };
    view! { <span class="meld" title=kind>{tiles}</span> }.into_any()
}

/// One player's side of the table: name plate, riichi stick, pond, and along
/// the table edge the hand (face down until the reveal) and called sets.
fn seat_view(q: &Question, seat: usize, revealed: bool) -> AnyView {
    let b = &q.board;
    let p = &b.players[seat];
    let is_hero = seat == b.hero;
    let target = matches!(q.detail, Detail::Tenpai { seat: s, .. } if s == seat);
    let class = format!(
        "seat seat-{}{}{}",
        SIDES[(seat + 4 - b.hero) % 4],
        if p.in_riichi() { " in-riichi" } else { "" },
        if target { " target" } else { "" }
    );
    let hand = (!is_hero).then(|| {
        let tiles = if revealed {
            let mut hand = p.hand.clone();
            hand.sort();
            tile_row(&hand, "")
        } else {
            p.hand
                .iter()
                .map(|_| view! { <span class="tile back"></span> })
                .collect_view()
                .into_any()
        };
        view! { <span class="edge-hand">{tiles}</span> }
    });
    let melds = p.melds.iter().map(|m| meld_view(m, seat)).collect_view();
    view! {
        <div class=class>
            <div class="plate">
                <div class="plate-text">
                    <span class="opp-name">
                        {gtext(&b.seat_name(seat), Gloss::default())}
                        {b.is_dealer(seat).then(|| view! { <span class="badge oya">"oya"</span> })}
                        {p.in_riichi().then(|| view! { <span class="badge riichi">"riichi"</span> })}
                    </span>
                    <span class="opp-meta">
                        <span class="opp-wind" lang="ja" title=WIND_NAMES[seat]>{WIND_KANJI[seat]}</span>
                        <span class="opp-score">{p.score.to_string()}</span>
                    </span>
                </div>
            </div>
            {p.in_riichi().then(|| view! { <span class="stick" title="riichi stick"></span> })}
            {pond_view(&p.pond, !is_hero)}
            <div class="edge">{hand}{melds}</div>
        </div>
    }
    .into_any()
}

/// The opponents' hidden hands, listed upright once the drill is answered.
fn reveal_view(q: &Question, order: &[usize], gloss: Gloss) -> AnyView {
    let b = &q.board;
    let rows = order
        .iter()
        .map(|&seat| {
            let mut hand = b.players[seat].hand.clone();
            hand.sort();
            let waits = b.true_waits(seat);
            let status = if waits.is_empty() {
                let s = b.true_shanten(seat);
                view! { <span class="reveal-status">{gtext(&format!("{s}-shanten"), gloss)}</span> }
                    .into_any()
            } else {
                view! {
                    <span class="reveal-status waiting">
                        {gtext("tenpai, waiting on", gloss)} {tile_row(&waits, "small")}
                    </span>
                }
                .into_any()
            };
            view! {
                <div class="reveal">
                    <span class="opp-name">{gtext(&b.seat_name(seat), gloss)}</span>
                    <div class="reveal-hand">{tile_row(&hand, "small")}</div>
                    {status}
                </div>
            }
        })
        .collect_view();
    view! { <div class="reveals">{rows}</div> }.into_any()
}

fn hand_view(ctx: Ctx, q: &Question, result: &Option<(Answer, Arc<Feedback>)>) -> AnyView {
    let b = &q.board;
    let answered = result.is_some();
    let clickable = matches!(q.detail, Detail::Discard) && !answered;
    let show_risk = answered && matches!(q.detail, Detail::Discard | Detail::PushFold(_));
    let chosen = match (result, &q.detail) {
        (Some((Answer::Tile(t), _)), _) => Some(*t),
        (Some((Answer::Push(push), _)), Detail::PushFold(pf)) => {
            Some(if *push { pf.push_tile } else { pf.fold_tile })
        }
        _ => None,
    };
    let best = q.defense.best().tile;

    let mut hand = b.hero_player().hand.clone();
    let drawn = b.drawn;
    if let Some(d) = drawn {
        if let Some(i) = hand.iter().position(|&t| t == d) {
            hand.remove(i);
        }
    }
    hand.sort();
    let mut slots: Vec<(Tile, bool)> = hand.into_iter().map(|t| (t, false)).collect();
    if let Some(d) = drawn {
        slots.push((d, true));
    }
    let mut marked_chosen = false;
    slots
        .into_iter()
        .map(|(t, is_draw)| {
            let report = q.defense.report(t);
            let mut class = String::from("hand-slot");
            if is_draw {
                class.push_str(" drawn");
            }
            let mut tag: Option<&'static str> = None;
            if let Detail::PushFold(pf) = &q.detail {
                if t == pf.push_tile {
                    tag = Some("push");
                } else if t == pf.fold_tile {
                    tag = Some("fold");
                }
            }
            if answered {
                if chosen == Some(t) && !marked_chosen {
                    class.push_str(" chosen");
                    marked_chosen = true;
                }
                if matches!(q.detail, Detail::Discard) && t == best {
                    class.push_str(" best");
                }
            }
            let badge = match (show_risk, report) {
                (true, Some(r)) => Some(view! {
                    <span class=format!("risk {}", risk_class(r.deal_in))>{pct(r.deal_in)}</span>
                }),
                _ => None,
            };
            view! {
                <button
                    class=class
                    disabled=!clickable
                    title=t.name()
                    on:click=move |_| submit(ctx, Answer::Tile(t))
                >
                    {tile(t, "")}
                    {tag.map(|x| view! { <span class=format!("tag tag-{x}")>{x}</span> })}
                    {badge}
                </button>
            }
        })
        .collect_view()
        .into_any()
}

fn board_view(ctx: Ctx, q: &Question, result: &Option<(Answer, Arc<Feedback>)>, gloss: Gloss) -> AnyView {
    let b: &Board = &q.board;
    let revealed = result.is_some();
    let hero = b.hero;
    let order = [(hero + 3) % 4, (hero + 2) % 4, (hero + 1) % 4];
    let info = format!(
        "{} · turn {} · {} tiles left · you are {}{}",
        b.round_label(),
        b.turn(),
        b.wall_left(),
        WIND_NAMES[hero],
        if b.is_dealer(hero) { " (oya)" } else { "" }
    );
    view! {
        <div class="table">
            <div class="info-bar">
                <span>{gtext(&info, gloss)}</span>
                <span class="dora">
                    {gtext("dora indicator", gloss)} {tile(b.dora_indicator, "small")}
                    <span class="arrow">"→"</span> {tile(b.dora(), "small dora-tile")}
                </span>
            </div>
            <div class="board">
                <div class="centre" lang="ja" title=info.clone()>
                    <span class="centre-round">{round_kanji(b)}</span>
                    <div class="centre-body">
                        <span class="centre-dora" title="dora indicator">{tile(b.dora_indicator, "")}</span>
                        <div class="centre-lines">
                            <span>{format!("{}巡目", num_kanji(b.turn()))}</span>
                            <span>{format!("残{}枚", b.wall_left())}</span>
                            <span>
                                {format!("自風{}", WIND_KANJI[hero])}
                                {b.is_dealer(hero).then_some("・親")}
                            </span>
                        </div>
                    </div>
                </div>
                {(0..4).map(|i| seat_view(q, (hero + i) % 4, revealed)).collect_view()}
            </div>
            <div class="hero">
                <span class="label">"Your hand"</span>
                <div class="hand">{hand_view(ctx, q, result)}</div>
            </div>
            {revealed.then(|| reveal_view(q, &order, gloss))}
            <div class="legend">
                {gtext("Sideways tile in a pond: riichi declaration. Dimmed: tsumogiri. Dashed: called by another player. Sideways tile in a called set: the tile that was claimed.", gloss)}
            </div>
        </div>
    }
    .into_any()
}

// ---------------------------------------------------------------------------
// Answer controls and feedback

fn choice_button(
    ctx: Ctx,
    label: AnyView,
    answer: Answer,
    result: &Option<(Answer, Arc<Feedback>)>,
    correct: bool,
) -> AnyView {
    let mut class = String::from("choice");
    if let Some((given, _)) = result {
        if *given == answer {
            class.push_str(" chosen");
        }
        if correct {
            class.push_str(" correct");
        }
    }
    let disabled = result.is_some();
    view! {
        <button class=class disabled=disabled on:click=move |_| submit(ctx, answer.clone())>
            {label}
        </button>
    }
    .into_any()
}

fn controls(ctx: Ctx, q: &Question, result: &Option<(Answer, Arc<Feedback>)>, gloss: Gloss) -> AnyView {
    let b = &q.board;
    match &q.detail {
        Detail::Discard => (result.is_none())
            .then(|| view! { <p class="hint">"Click a tile in your hand to discard it."</p> })
            .into_any(),
        Detail::Threat { best } => {
            let hero = b.hero;
            let mut buttons: Vec<AnyView> = [(hero + 3) % 4, (hero + 2) % 4, (hero + 1) % 4]
                .into_iter()
                .map(|s| {
                    choice_button(
                        ctx,
                        gtext(&b.seat_name(s), gloss),
                        Answer::Seat(Some(s)),
                        result,
                        *best == Some(s),
                    )
                })
                .collect();
            buttons.push(choice_button(
                ctx,
                "Nobody yet".into_any(),
                Answer::Seat(None),
                result,
                best.is_none(),
            ));
            view! { <div class="choices">{buttons}</div> }.into_any()
        }
        Detail::Tenpai { estimate, .. } => {
            let right = bucket_of(*estimate);
            let buttons: Vec<AnyView> = TENPAI_BUCKETS
                .iter()
                .enumerate()
                .map(|(i, (_, _, label))| {
                    choice_button(ctx, (*label).into_any(), Answer::Bucket(i), result, i == right)
                })
                .collect();
            view! { <div class="choices">{buttons}</div> }.into_any()
        }
        Detail::PushFold(pf) => {
            use mahjong_defend_engine::quiz::Verdict;
            let push = view! { "Push: discard " {tile(pf.push_tile, "small")} }.into_any();
            let fold = view! { "Fold: discard " {tile(pf.fold_tile, "small")} }.into_any();
            view! {
                <div class="choices">
                    {choice_button(ctx, push, Answer::Push(true), result, pf.verdict != Verdict::Fold)}
                    {choice_button(ctx, fold, Answer::Push(false), result, pf.verdict != Verdict::Push)}
                </div>
            }
            .into_any()
        }
    }
}

fn read_name(r: Read) -> String {
    match r {
        Read::Riichi => "riichi".into(),
        Read::OpenYakuhai => "open, yakuhai".into(),
        Read::OpenHonitsu(s) => format!("open, {} honitsu?", s.name()),
        Read::OpenTanyao => "open, tanyao?".into(),
        Read::OpenUnknown => "open, yaku unknown".into(),
        Read::Quiet => "closed, no riichi".into(),
    }
}

fn tile_table(q: &Question, chosen: Option<Tile>, gloss: Gloss) -> AnyView {
    let def = &q.defense;
    let b = &q.board;
    let max = def.tiles.iter().map(|t| t.deal_in).fold(0.01f64, f64::max);
    let best = def.best().tile;
    let rows = def
        .tiles
        .iter()
        .map(|r: &TileReport| {
            let main = r.main(&def.threats);
            let open = chosen == Some(r.tile) || r.tile == best;
            let width = format!("width:{:.0}%", (r.deal_in / max * 100.0).max(1.0));
            let mut class = String::from("tile-row");
            if chosen == Some(r.tile) {
                class.push_str(" chosen");
            }
            if r.tile == best {
                class.push_str(" best");
            }
            let details = r
                .per_threat
                .iter()
                .zip(&def.threats)
                .filter(|(d, t)| t.tenpai >= 0.5 || d.prob * t.score() >= 15.0)
                .map(|(d, t)| {
                    let head = format!(
                        "Against {} ({}): {}, {} if they are tenpai",
                        b.seat_name(t.seat),
                        read_name(t.read),
                        d.label.text(r.tile).to_lowercase(),
                        pct(d.prob),
                    );
                    let tenpai = (t.tenpai < 0.995).then(|| {
                        format!(" (tenpai about {})", pct(t.tenpai))
                    });
                    view! {
                        <div class="versus">
                            <p class="versus-head">{gtext(&head, gloss)}{tenpai}</p>
                            <ul>
                                {d.notes.iter().map(|n| view! { <li>{gtext(n, gloss)}</li> }).collect_view()}
                            </ul>
                        </div>
                    }
                })
                .collect_view();
            view! {
                <details class=class open=open>
                    <summary>
                        {tile(r.tile, "small")}
                        <span class="row-label">
                            {gtext(&main.label.text(r.tile), gloss)}
                            {r.is_dora.then(|| view! { <span class="badge dora-badge">"dora"</span> })}
                            {(chosen == Some(r.tile)).then(|| view! { <span class="badge you">"your discard"</span> })}
                            {(r.tile == best).then(|| view! { <span class="badge safest">"safest"</span> })}
                        </span>
                        <span class="bar"><span class=format!("fill {}", risk_class(r.deal_in)) style=width></span></span>
                        <span class="row-pct">{pct(r.deal_in)}</span>
                        <span class="row-loss">{format!("−{}", round_points(r.loss))}</span>
                    </summary>
                    {details}
                </details>
            }
        })
        .collect_view();
    view! {
        <section class="card">
            <h3>"Every tile in your hand, safest first"</h3>
            <p class="muted">
                "Deal-in chance and average points lost. Open a row to see why."
            </p>
            <div class="tile-table">{rows}</div>
        </section>
    }
    .into_any()
}

fn feedback_view(ctx: Ctx, drill: &Drill, gloss: Gloss) -> AnyView {
    let Some((answer, fb)) = &drill.result else {
        return ().into_any();
    };
    let q = &drill.q;
    let chosen = match (answer, &q.detail) {
        (Answer::Tile(t), _) => Some(*t),
        (Answer::Push(p), Detail::PushFold(pf)) => Some(if *p { pf.push_tile } else { pf.fold_tile }),
        _ => None,
    };
    let lines = fb
        .lines
        .iter()
        .map(|l| {
            let (tag, text) = if let Some(rest) = l.strip_prefix("[Push] ") {
                (Some("push"), rest)
            } else if let Some(rest) = l.strip_prefix("[Fold] ") {
                (Some("fold"), rest)
            } else if let Some(rest) = l.strip_prefix("[Neutral] ") {
                (Some("neutral"), rest)
            } else {
                (None, l.as_str())
            };
            view! {
                <li>
                    {tag.map(|t| view! { <span class=format!("tag tag-{t}")>{t}</span> })}
                    {gtext(text, gloss)}
                </li>
            }
        })
        .collect_view();
    let list = |title: &'static str, items: &Vec<String>| {
        (!items.is_empty()).then(|| {
            view! {
                <section class="card">
                    <h3>{title}</h3>
                    <ul class="plain">
                        {items.iter().map(|l| view! { <li>{gtext(l, gloss)}</li> }).collect_view()}
                    </ul>
                </section>
            }
        })
    };
    let situation = list("Why this table is dangerous", &fb.situation);
    let table = matches!(q.detail, Detail::Discard | Detail::PushFold(_))
        .then(|| tile_table(q, chosen, gloss));
    let outcome = list("What they actually had", &fb.outcome);
    let source = drill.source;
    view! {
        <div class="feedback">
            <section class=format!("card verdict {}", grade_class(fb.grade))>
                <h2>{gtext(&fb.headline, gloss)}</h2>
                <ul class="plain">{lines}</ul>
                <div class="actions">
                    <button class="primary" on:click=move |_| start(ctx, source)>"Next drill"</button>
                    <button on:click=move |_| ctx.screen.set(Screen::Home)>"Back to lessons"</button>
                </div>
            </section>
            {situation}
            {table}
            {outcome}
        </div>
    }
    .into_any()
}

fn drill_view(ctx: Ctx, gloss: Gloss) -> AnyView {
    let Some(drill) = ctx.drill.get() else {
        return view! { <p>"No drill loaded."</p> }.into_any();
    };
    let q = &drill.q;
    let l = q.lesson;
    let source_label = match drill.source {
        Source::Lesson(_) => format!("Level {} · {}", l.level, l.title),
        Source::Mode(m) => format!("Practice · {}", m.name()),
        Source::Smart => format!("Smart practice · {}", l.title),
    };
    let key = l.key;
    view! {
        <div class="drill">
            <div class="drill-head">
                <div>
                    <p class="eyebrow">{gtext(&source_label, gloss)}</p>
                    <h2 class="prompt">{gtext(&q.prompt, gloss)}</h2>
                </div>
                <div class="session">
                    <span>{format!("{} / {} best this session", drill.correct, drill.answered)}</span>
                    <button class="link" on:click=move |_| ctx.screen.set(Screen::Intro(key))>
                        "Read the lesson"
                    </button>
                </div>
            </div>
            {board_view(ctx, q, &drill.result, gloss)}
            {controls(ctx, q, &drill.result, gloss)}
            {feedback_view(ctx, &drill, gloss)}
            <p class="seed">{format!("Board #{}", q.seed)}</p>
        </div>
    }
    .into_any()
}

// ---------------------------------------------------------------------------
// Other screens

fn meter(recent: &[u8]) -> AnyView {
    let dots = (0..10)
        .map(|i| {
            let class = match recent.get(i) {
                Some(2) => "dot best",
                Some(1) => "dot ok",
                Some(_) => "dot miss",
                None => "dot",
            };
            view! { <span class=class></span> }
        })
        .collect_view();
    view! { <span class="meter" title="Your last ten answers">{dots}</span> }.into_any()
}

fn home_view(ctx: Ctx, gloss: Gloss) -> AnyView {
    let progress = ctx.progress.get();
    let next = progress.next_lesson();
    let next_title = lesson(next).map(|l| l.title).unwrap_or_default();
    let lessons = LESSONS
        .iter()
        .map(|l| {
            let stat = progress.stat(l.key);
            let key = l.key;
            let class = format!(
                "lesson{}{}",
                if stat.mastered() { " mastered" } else { "" },
                if key == next { " next" } else { "" }
            );
            view! {
                <li class=class>
                    <span class="level">{l.level.to_string()}</span>
                    <div class="lesson-body">
                        <h3>{gtext(l.title, gloss)}</h3>
                        <p>{gtext(l.summary, gloss)}</p>
                        <p class="lesson-meta">
                            {meter(&stat.recent)}
                            <span>{format!("{} drills", stat.attempts)}</span>
                            {stat.mastered().then(|| view! { <span class="badge safest">"mastered"</span> })}
                        </p>
                    </div>
                    <div class="lesson-actions">
                        <button on:click=move |_| ctx.screen.set(Screen::Intro(key))>"Read"</button>
                        <button class="primary" on:click=move |_| start(ctx, Source::Lesson(key))>
                            "Drill"
                        </button>
                    </div>
                </li>
            }
        })
        .collect_view();
    let modes = [Mode::Discard, Mode::Threat, Mode::Tenpai, Mode::PushFold]
        .into_iter()
        .map(|m| {
            view! {
                <button on:click=move |_| start(ctx, Source::Mode(m))>{m.name()}</button>
            }
        })
        .collect_view();
    view! {
        <div class="home">
            <section class="hero-card">
                <h1>"Learn to see danger at the mahjong table"</h1>
                <p>
                    {gtext(
                        "Every drill is a real simulated hand. Read the ponds, choose, and get every tile in your hand rated with the reasons: genbutsu, suji, kabe, jihai counts, and what each opponent is likely holding. Then the hidden hands are revealed.",
                        gloss,
                    )}
                </p>
                <div class="actions">
                    <button class="primary" on:click=move |_| ctx.screen.set(Screen::Intro(next))>
                        {format!("Continue: {next_title}")}
                    </button>
                    <button on:click=move |_| start(ctx, Source::Smart)>"Smart practice (weak areas)"</button>
                </div>
            </section>
            <section>
                <h2>"Lessons"</h2>
                <ol class="lessons">{lessons}</ol>
            </section>
            <section>
                <h2>"Free practice"</h2>
                <p class="muted">"Mixed drills by mode, without following the lesson order."</p>
                <div class="actions">{modes}</div>
            </section>
        </div>
    }
    .into_any()
}

fn intro_view(ctx: Ctx, key: &'static str, gloss: Gloss) -> AnyView {
    let Some(l) = lesson(key) else {
        return ().into_any();
    };
    let blocks = l
        .intro
        .iter()
        .map(|b| match b {
            Block::Text(t) => view! { <p>{gtext(t, gloss)}</p> }.into_any(),
            Block::Tiles { caption, tiles } => view! {
                <figure class="example">
                    <div class="example-tiles">{tile_row(&parse_tiles(tiles), "")}</div>
                    <figcaption>{gtext(caption, gloss)}</figcaption>
                </figure>
            }
            .into_any(),
        })
        .collect_view();
    view! {
        <article class="intro card">
            <p class="eyebrow">{format!("Level {} · {}", l.level, l.mode.name())}</p>
            <h1>{gtext(l.title, gloss)}</h1>
            {blocks}
            <div class="actions">
                <button class="primary" on:click=move |_| start(ctx, Source::Lesson(key))>
                    "Start drills"
                </button>
                <button on:click=move |_| ctx.screen.set(Screen::Home)>"Back to lessons"</button>
            </div>
        </article>
    }
    .into_any()
}

fn category_name(key: &str) -> &'static str {
    match key {
        "genbutsu" => "A genbutsu was available",
        "suji" => "Best tile was suji or nakasuji",
        "honor" => "Best tile was jihai",
        "kabe" => "Best tile was no-chance or one-chance",
        "halfsuji" => "Best tile was only katasuji",
        "nosuji" => "Only musuji tiles left",
        "read" => "Best tile was outside their yaku",
        _ => "Other",
    }
}

fn stats_view(ctx: Ctx, gloss: Gloss) -> AnyView {
    let progress = ctx.progress.get();
    let total: u32 = progress.lessons.values().map(|s| s.attempts).sum();
    let lesson_rows = LESSONS
        .iter()
        .map(|l| {
            let s = progress.stat(l.key);
            view! {
                <tr>
                    <td>{l.level.to_string()}</td>
                    <td>{gtext(l.title, gloss)}</td>
                    <td class="num">{s.attempts.to_string()}</td>
                    <td class="num">{if s.attempts > 0 { pct(s.accuracy()) } else { "–".to_string() }}</td>
                    <td>{meter(&s.recent)}</td>
                </tr>
            }
        })
        .collect_view();
    let cat_rows = progress
        .categories
        .iter()
        .map(|(k, s)| {
            view! {
                <tr>
                    <td>{gtext(category_name(k), gloss)}</td>
                    <td class="num">{s.attempts.to_string()}</td>
                    <td class="num">{pct(s.accuracy())}</td>
                    <td>{meter(&s.recent)}</td>
                </tr>
            }
        })
        .collect_view();
    let reset = move |_| {
        let confirmed = web_sys::window()
            .and_then(|w| w.confirm_with_message("Erase all progress?").ok())
            .unwrap_or(false);
        if confirmed {
            ctx.progress.update(|p| {
                p.lessons.clear();
                p.categories.clear();
                p.save();
            });
        }
    };
    view! {
        <div class="stats">
            <h1>"Progress"</h1>
            <p class="muted">
                {format!("{total} drills answered. Progress is stored in this browser only.")}
            </p>
            <section class="card">
                <h3>"By lesson"</h3>
                <table>
                    <thead>
                        <tr><th>"Lv"</th><th>"Lesson"</th><th class="num">"Drills"</th><th class="num">"Best answers"</th><th>"Last ten"</th></tr>
                    </thead>
                    <tbody>{lesson_rows}</tbody>
                </table>
            </section>
            <section class="card">
                <h3>"Safest-discard drills by situation"</h3>
                {if progress.categories.is_empty() {
                    view! { <p class="muted">"No discard drills answered yet."</p> }.into_any()
                } else {
                    view! {
                        <table>
                            <thead>
                                <tr><th>"Situation"</th><th class="num">"Drills"</th><th class="num">"Best answers"</th><th>"Last ten"</th></tr>
                            </thead>
                            <tbody>{cat_rows}</tbody>
                        </table>
                    }
                    .into_any()
                }}
            </section>
            <div class="actions">
                <button on:click=move |_| start(ctx, Source::Smart)>"Smart practice (weak areas)"</button>
                <button class="danger" on:click=reset>"Reset progress"</button>
            </div>
        </div>
    }
    .into_any()
}

fn glossary_view() -> AnyView {
    let mut terms: Vec<(&str, &str, &str)> = GLOSSARY.to_vec();
    terms.sort_by_key(|t| t.0.to_lowercase());
    view! {
        <div class="glossary">
            <h1>"Glossary"</h1>
            <p class="muted">
                "The trainer uses Japanese terms in romaji. Hover any underlined term for its kanji/kana spelling and meaning, or turn on the 漢字・かな and English toggles in the header."
            </p>
            <dl class="card">
                {terms
                    .into_iter()
                    .map(|(t, k, g)| view! {
                        <div class="gl-row"><dt>{t}</dt><dd class="gl-kanji" lang="ja">{k}</dd><dd>{g}</dd></div>
                    })
                    .collect_view()}
            </dl>
        </div>
    }
    .into_any()
}

#[component]
fn App() -> impl IntoView {
    let progress = Progress::load();
    let ctx = Ctx {
        screen: RwSignal::new(Screen::Home),
        drill: RwSignal::new(None),
        gloss: RwSignal::new(Gloss { kanji: progress.kanji, english: progress.gloss }),
        progress: RwSignal::new(progress),
    };
    let save = move || {
        let g = ctx.gloss.get_untracked();
        ctx.progress.update(|p| {
            p.kanji = g.kanji;
            p.gloss = g.english;
            p.save();
        });
    };
    let toggle_kanji = move |ev| {
        let on = event_target_checked(&ev);
        ctx.gloss.update(|g| g.kanji = on);
        save();
    };
    let toggle_english = move |ev| {
        let on = event_target_checked(&ev);
        ctx.gloss.update(|g| g.english = on);
        save();
    };
    let nav = move |label: &'static str, target: Screen| {
        view! {
            <button
                class=move || if ctx.screen.get() == target { "nav current" } else { "nav" }
                on:click=move |_| ctx.screen.set(target)
            >
                {label}
            </button>
        }
    };
    view! {
        <header class="top">
            <button class="brand" on:click=move |_| ctx.screen.set(Screen::Home)>
                <span class="brand-mark">"守"</span>
                "Mahjong Defend"
            </button>
            <nav>
                {nav("Lessons", Screen::Home)}
                {nav("Progress", Screen::Stats)}
                {nav("Glossary", Screen::Glossary)}
<span class="toggles" title="Show next to each romaji term">
                    <label class="toggle">
                        <input
                            type="checkbox"
                            prop:checked=move || ctx.gloss.get().kanji
                            on:change=toggle_kanji
                        />
                        <span lang="ja">"漢字・かな"</span>
                    </label>
                    <label class="toggle">
                        <input
                            type="checkbox"
                            prop:checked=move || ctx.gloss.get().english
                            on:change=toggle_english
                        />
                        "English"
                    </label>
                </span>
            </nav>
        </header>
        <main>
            {move || {
                let gloss = ctx.gloss.get();
                GLOSSED.with_borrow_mut(|seen| seen.clear());
                match ctx.screen.get() {
                    Screen::Home => home_view(ctx, gloss),
                    Screen::Intro(key) => intro_view(ctx, key, gloss),
                    Screen::Drill => drill_view(ctx, gloss),
                    Screen::Stats => stats_view(ctx, gloss),
                    Screen::Glossary => glossary_view(),
                }
            }}
        </main>
        <footer class="foot">
            "Percentages are estimates from a wait-enumeration model, calibrated against simulated hands. They rank tiles reliably; treat the exact numbers as approximate."
        </footer>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
