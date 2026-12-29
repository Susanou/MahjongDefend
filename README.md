# Mahjong Defend

A riichi mahjong defence trainer that runs in the browser. It teaches you to
recognise when a table is dangerous, which tile is safest, and when to fold or
push.

Every drill is a simulated hand shown as a table seen from above, with each
player's discards in rows of six in front of their seat. You read the ponds and
calls, answer, and then
see every tile in your hand rated with its deal-in chance, the average points
it costs, and the reason (genbutsu, suji, kabe, jihai counts, what each
opponent is likely holding). The opponents' hidden hands are revealed
afterwards.

Everything runs client-side as WebAssembly. There is no server and no account;
progress is stored in the browser's `localStorage`.

## Lessons

| Level | Lesson | Drill |
| --- | --- | --- |
| 1 | Genbutsu: the 100% safe tiles | Safest discard |
| 2 | Suji: reading ryanmen waits | Safest discard |
| 3 | Jihai and counting copies | Safest discard |
| 4 | Kabe: walls of visible tiles | Safest discard |
| 5 | Nothing safe: choosing the least bad tile | Safest discard |
| 6 | Two threats at once | Safest discard |
| 7 | Spot the threat | Pick the most dangerous opponent |
| 8 | Tenpai rate | Estimate how likely an opponent is tenpai |
| 9 | Push or fold | Attack or defend |

Each lesson has a short written introduction and unlimited generated drills. A
lesson counts as mastered once at least 80% of your last ten answers (minimum
eight answered) are the best answer. Besides the lesson order there is free
practice by drill type and a smart practice mode that favours your weak
lessons.

## Language

All text uses the Japanese terms in romaji (genbutsu, suji, kamicha). Two
independent toggles in the header add annotations after the first use of each
term on a screen:

| Toggle | Example |
| --- | --- |
| off | genbutsu |
| 漢字・かな | genbutsu (現物) |
| English | genbutsu (tile that is 100% safe against a player) |
| both | genbutsu (現物 · tile that is 100% safe against a player) |

Hovering any underlined term shows both, whatever the toggles say, and the
Glossary page lists every term. The terms live in `engine/src/glossary.rs`.

## Build and run

Requirements:

- Rust with the `wasm32-unknown-unknown` target
  (`rustup target add wasm32-unknown-unknown`)
- `wasm-bindgen-cli`, at exactly the `wasm-bindgen` version in `Cargo.lock`
  (currently 0.2.117): `cargo install wasm-bindgen-cli --version 0.2.117`
- Optional: `wasm-opt` (Binaryen), used to shrink the binary when present
- Optional: `python3`, used only by `./build.sh serve`

```sh
./build.sh          # build static files into ./dist
./build.sh serve    # build, then serve on http://localhost:8080
```

`dist/` is plain static files (about 1.3 MB) and can be hosted anywhere. It
must be served over HTTP; opening `index.html` from disk does not work because
browsers refuse to load WebAssembly modules from `file://`.

## Deploying to GitHub Pages

`.github/workflows/pages.yml` builds the trainer and publishes `dist/` on every
push to `master` (it can also be run by hand from the Actions tab). One-time
setup: in the repository's Settings → Pages, set Source to "GitHub Actions".
The site is then served at `https://<user>.github.io/<repository>/`. All asset
URLs are relative, so it works from that sub-path without configuration.

## Project layout

```
engine/            Pure Rust, no dependencies
  src/tile.rs        Tiles and compact notation (123m456p789s11z)
  src/shanten.rs     Shanten and wait calculation
  src/sim.rs         Hand simulator that produces the drill boards
  src/board.rs       Table state as seen by the trainee
  src/danger.rs      Per-tile danger model: wait enumeration, suji, kabe, counts
  src/threat.rs      Per-opponent read: tenpai chance and hand value
  src/quiz.rs        Drill generation and grading for each lesson
  src/lessons.rs     Lesson texts
  src/glossary.rs    Romaji terms with kanji/kana and English glosses
  examples/          show (print a drill), calibrate (check the model)
app/               Leptos UI, compiled to WebAssembly
  src/main.rs        Screens and components
  src/tiles.rs       SVG tile faces
  src/store.rs       Progress in localStorage
  static/            index.html and style.css
build.sh           Build script
```

## Development

```sh
cargo test -p mahjong-defend-engine --release

# Print a drill in the terminal: <lesson key> [seed]
cargo run --release -p mahjong-defend-engine --example show -- suji 42

# Time drill generation for every lesson
cargo run --release -p mahjong-defend-engine --example show -- bench

# Compare the danger model and tenpai rates with simulated outcomes
cargo run --release -p mahjong-defend-engine --example calibrate
```

Lesson keys: `genbutsu`, `suji`, `honors`, `kabe`, `ranking`, `multi`, `open`,
`tenpai`, `pushfold`.

Drills are deterministic for a given lesson and seed. The seed is shown under
each drill as "Board #…", which makes a specific board reproducible with the
`show` example.

## About the numbers

The percentages come from a wait-enumeration model calibrated against the
project's own simulated hands, not against logs of real games. They rank tiles
reliably, but the exact figures are approximate. The simulated opponents play
simple tile efficiency, declare riichi whenever they are closed and tenpai, and
sometimes go for open hands (yakuhai, honitsu, tanyao). They never fold and
never bluff, so treat the trainer as practice for reading a table rather than
as a reference for precise odds.
