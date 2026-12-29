//! Tile graphics drawn as inline SVG, so the app needs no image assets.

use mahjong_defend_engine::tile::{Suit, Tile};

const BLUE: &str = "#1d5a9e";
const RED: &str = "#c23a2b";
const GREEN: &str = "#1c7c46";
const INK: &str = "#22262b";

fn circle(x: f64, y: f64, r: f64, color: &str) -> String {
    format!(
        r##"<circle cx="{x}" cy="{y}" r="{r}" fill="{color}"/><circle cx="{x}" cy="{y}" r="{:.1}" fill="none" stroke="#fff" stroke-opacity=".55" stroke-width="1.2"/>"##,
        r * 0.5
    )
}

fn stick(x: f64, y: f64, h: f64, color: &str) -> String {
    format!(
        r##"<rect x="{:.1}" y="{:.1}" width="6.5" height="{h}" rx="3" fill="{color}"/><rect x="{:.1}" y="{:.1}" width="8.5" height="2" fill="#fff" fill-opacity=".7"/>"##,
        x - 3.25,
        y - h / 2.0,
        x - 4.25,
        y - 1.0
    )
}

fn pin(n: u8) -> String {
    let mut s = String::new();
    let mut c = |x: f64, y: f64, r: f64, col: &str| s.push_str(&circle(x, y, r, col));
    match n {
        1 => {
            c(30.0, 42.0, 17.0, RED);
            s.push_str(&format!(
                r##"<circle cx="30" cy="42" r="21" fill="none" stroke="{BLUE}" stroke-width="3"/>"##
            ));
        }
        2 => {
            c(30.0, 25.0, 10.0, BLUE);
            c(30.0, 59.0, 10.0, GREEN);
        }
        3 => {
            c(16.0, 20.0, 8.5, BLUE);
            c(30.0, 42.0, 8.5, RED);
            c(44.0, 64.0, 8.5, GREEN);
        }
        4 => {
            for (x, y, col) in [(19.0, 26.0, BLUE), (41.0, 26.0, GREEN), (19.0, 58.0, GREEN), (41.0, 58.0, BLUE)] {
                c(x, y, 9.0, col);
            }
        }
        5 => {
            for (x, y, col) in [(16.0, 22.0, BLUE), (44.0, 22.0, GREEN), (16.0, 62.0, GREEN), (44.0, 62.0, BLUE)] {
                c(x, y, 8.0, col);
            }
            c(30.0, 42.0, 8.0, RED);
        }
        6 => {
            for x in [19.0, 41.0] {
                c(x, 20.0, 8.0, GREEN);
                c(x, 43.0, 8.0, RED);
                c(x, 64.0, 8.0, RED);
            }
        }
        7 => {
            c(14.0, 15.0, 6.5, GREEN);
            c(30.0, 22.0, 6.5, GREEN);
            c(46.0, 29.0, 6.5, GREEN);
            for x in [19.0, 41.0] {
                c(x, 49.0, 7.0, RED);
                c(x, 66.0, 7.0, RED);
            }
        }
        8 => {
            for x in [19.0, 41.0] {
                for y in [15.0, 33.0, 51.0, 69.0] {
                    c(x, y, 7.0, BLUE);
                }
            }
        }
        _ => {
            for (y, col) in [(19.0, GREEN), (42.0, RED), (65.0, BLUE)] {
                for x in [14.0, 30.0, 46.0] {
                    c(x, y, 7.0, col);
                }
            }
        }
    }
    s
}

fn sou(n: u8) -> String {
    let mut s = String::new();
    fn k_slant(s: &mut String, x: f64, y: f64, angle: i32) {
        s.push_str(&format!(
            r#"<g transform="rotate({angle} {x} {y})">{}</g>"#,
            stick(x, y, 24.0, GREEN)
        ));
    }
    macro_rules! k {
        ($x:expr, $y:expr, $h:expr, $col:expr) => {
            s.push_str(&stick($x, $y, $h, $col))
        };
    }
    match n {
        1 => {
            // A stylised bird: body, head and tail.
            s.push_str(&format!(
                r##"<ellipse cx="30" cy="48" rx="9" ry="19" fill="{GREEN}"/><circle cx="30" cy="22" r="8" fill="{RED}"/><circle cx="33" cy="20" r="1.8" fill="#fff"/><path d="M30 60 L20 74 M30 60 L30 76 M30 60 L40 74" stroke="{BLUE}" stroke-width="3" stroke-linecap="round"/>"##
            ));
        }
        2 => {
            k!(30.0, 25.0, 24.0, GREEN);
            k!(30.0, 59.0, 24.0, GREEN);
        }
        3 => {
            k!(30.0, 25.0, 24.0, GREEN);
            k!(19.0, 59.0, 24.0, GREEN);
            k!(41.0, 59.0, 24.0, GREEN);
        }
        4 => {
            for x in [19.0, 41.0] {
                k!(x, 25.0, 24.0, GREEN);
                k!(x, 59.0, 24.0, GREEN);
            }
        }
        5 => {
            for x in [14.0, 46.0] {
                k!(x, 25.0, 24.0, GREEN);
                k!(x, 59.0, 24.0, GREEN);
            }
            k!(30.0, 42.0, 24.0, RED);
        }
        6 => {
            for x in [14.0, 30.0, 46.0] {
                k!(x, 25.0, 24.0, GREEN);
                k!(x, 59.0, 24.0, GREEN);
            }
        }
        7 => {
            k!(30.0, 17.0, 18.0, RED);
            for x in [14.0, 30.0, 46.0] {
                k!(x, 41.0, 18.0, GREEN);
                k!(x, 64.0, 18.0, GREEN);
            }
        }
        8 => {
            // Upright sticks on the outside, slanted ones inside: an M over a W.
            for x in [10.0, 50.0] {
                k!(x, 25.0, 24.0, GREEN);
                k!(x, 59.0, 24.0, GREEN);
            }
            for (x, y, angle) in [(23.5, 25.0, -24), (36.5, 25.0, 24), (23.5, 59.0, 24), (36.5, 59.0, -24)] {
                k_slant(&mut s, x, y, angle);
            }
        }
        _ => {
            for (x, col) in [(14.0, GREEN), (30.0, RED), (46.0, GREEN)] {
                for y in [18.0, 42.0, 66.0] {
                    k!(x, y, 18.0, col);
                }
            }
        }
    }
    s
}

const KANJI_NUM: [&str; 9] = ["一", "二", "三", "四", "五", "六", "七", "八", "九"];
const KANJI_HONOR: [&str; 7] = ["東", "南", "西", "北", "", "發", "中"];

fn face(tile: Tile) -> String {
    let n = tile.num();
    match tile.suit() {
        Suit::Man => format!(
            r##"<text x="30" y="36" text-anchor="middle" font-size="30" font-weight="700" fill="{INK}" class="kanji">{}</text><text x="30" y="70" text-anchor="middle" font-size="30" font-weight="700" fill="{RED}" class="kanji">萬</text>"##,
            KANJI_NUM[(n - 1) as usize]
        ),
        Suit::Pin => pin(n),
        Suit::Sou => sou(n),
        Suit::Honor => {
            if n == 5 {
                format!(
                    r##"<rect x="11" y="13" width="38" height="56" rx="4" fill="none" stroke="{BLUE}" stroke-width="3"/>"##
                )
            } else {
                let color = match n {
                    6 => GREEN,
                    7 => RED,
                    _ => INK,
                };
                format!(
                    r##"<text x="30" y="58" text-anchor="middle" font-size="46" font-weight="700" fill="{color}" class="kanji">{}</text>"##,
                    KANJI_HONOR[(n - 1) as usize]
                )
            }
        }
    }
}

/// SVG markup for a face-up tile.
pub fn tile_svg(tile: Tile) -> String {
    let corner = if tile.is_honor() {
        String::new()
    } else {
        format!(
            r##"<text x="4" y="12" font-size="11" font-weight="700" fill="#6b7078" class="corner">{}</text>"##,
            tile.num()
        )
    };
    format!(
        r##"<svg viewBox="0 0 60 84" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="{name}"><title>{name}</title><rect x="1" y="1" width="58" height="82" rx="7" class="tile-face"/>{face}{corner}</svg>"##,
        name = tile.name(),
        face = face(tile),
    )
}
