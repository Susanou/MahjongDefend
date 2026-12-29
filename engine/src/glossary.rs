//! Japanese mahjong terms used throughout the trainer, with their kanji/kana
//! spelling and an English gloss. All generated text uses the romaji terms;
//! the UI can show the kanji/kana, the English gloss, or both next to each
//! term when the trainee turns the toggles on.

/// (romaji term as written in text, kanji/kana, English gloss)
pub const GLOSSARY: &[(&str, &str, &str)] = &[
    ("moro hikkake", "モロ引っ掛け", "suji trap built on the riichi tile"),
    ("ura dora", "裏ドラ", "hidden bonus tiles revealed after a riichi win"),
    ("ryanmen", "両面", "two-sided wait, e.g. 4-5 waiting on 3 and 6"),
    ("kanchan", "嵌張", "closed wait, e.g. 4-6 waiting on 5"),
    ("penchan", "辺張", "edge wait: 1-2 waiting on 3, or 8-9 waiting on 7"),
    ("shanpon", "双碰", "pair wait: two pairs, either one completes"),
    ("tanki", "単騎", "single-tile wait for the pair"),
    ("genbutsu", "現物", "tile that is 100% safe against a player"),
    ("nakasuji", "中筋", "middle suji: a 4, 5 or 6 with both partners discarded"),
    ("katasuji", "片筋", "half suji: only one of the two partners discarded"),
    ("musuji", "無筋", "no suji: nothing rules out a two-sided wait"),
    ("suji", "筋", "tiles three apart, covered by the same two-sided wait"),
    ("kabe", "壁", "wall: all four copies of a tile are visible"),
    ("no-chance", "ノーチャンス", "two-sided waits impossible because of a wall"),
    ("one-chance", "ワンチャンス", "only one unseen copy could complete the shape"),
    ("furiten", "振聴", "a player cannot ron if a winning tile is in their own pond"),
    ("tenpai", "聴牌", "ready: one tile from winning"),
    ("shanten", "向聴", "number of tiles away from tenpai"),
    ("riichi", "立直", "declared closed tenpai; the hand is locked"),
    ("dama", "ダマ", "closed tenpai without declaring riichi"),
    ("tsumogiri", "ツモ切り", "discarding the tile just drawn"),
    ("tedashi", "手出し", "discarding a tile from the hand"),
    ("tsumo", "自摸", "winning on your own draw"),
    ("ron", "ロン", "winning on another player's discard"),
    ("pon", "ポン", "calling a discard to make a triplet"),
    ("chi", "チー", "calling a discard to make a sequence"),
    ("yakuhai", "役牌", "value honors: dragons, round wind, own seat wind"),
    ("honitsu", "混一色", "half flush: one suit plus honors"),
    ("tanyao", "断么九", "all simples: only 2 through 8"),
    ("yaku", "役", "scoring pattern required to win"),
    ("dora", "ドラ", "bonus tile, one han each"),
    ("han", "翻", "scoring unit: each one roughly doubles the hand"),
    ("jihai", "字牌", "honor tiles: winds and dragons"),
    ("shonpai", "生牌", "live tile: no copy visible yet"),
    ("kokushi", "国士無双", "thirteen orphans"),
    ("mangan", "満貫", "8,000 points (12,000 for the dealer)"),
    ("oya", "親", "dealer"),
    ("kamicha", "上家", "player on your left"),
    ("toimen", "対面", "player across from you"),
    ("shimocha", "下家", "player on your right"),
    ("betaori", "ベタオリ", "complete fold: only safe discards"),
    ("ukeire", "受け入れ", "number of tiles that improve the hand"),
    ("Ton", "東", "East"),
    ("Nan", "南", "South"),
    ("Shaa", "西", "West"),
    ("Pei", "北", "North"),
    ("Haku", "白", "white dragon"),
    ("Hatsu", "發", "green dragon"),
    ("Chun", "中", "red dragon"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub text: String,
    /// English gloss, when the segment is a glossary term.
    pub gloss: Option<&'static str>,
    /// Kanji/kana spelling, when the segment is a glossary term.
    pub kanji: Option<&'static str>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}

/// Split text into plain runs and glossary terms.
pub fn segments(text: &str) -> Vec<Segment> {
    let lower = text.to_lowercase();
    // `to_lowercase` keeps byte offsets for the ASCII terms we search for only
    // when the text has no case-expanding characters; fall back to plain text.
    if lower.len() != text.len() {
        return vec![Segment {
            text: text.to_string(),
            gloss: None,
            kanji: None,
        }];
    }
    let mut out: Vec<Segment> = Vec::new();
    let mut plain_start = 0;
    let mut i = 0;
    let bytes = lower.as_bytes();
    while i < lower.len() {
        if !lower.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let at_start = i == 0
            || !lower[..i].chars().next_back().map_or(false, is_word);
        let mut matched = None;
        if at_start && bytes[i].is_ascii_alphabetic() {
            for (term, kanji, gloss) in GLOSSARY {
                let t = term.to_lowercase();
                if lower[i..].starts_with(&t) {
                    let end = i + t.len();
                    let boundary = lower[end..].chars().next().map_or(true, |c| !is_word(c));
                    if boundary {
                        matched = Some((end, *kanji, *gloss));
                        break;
                    }
                }
            }
        }
        if let Some((end, kanji, gloss)) = matched {
            if plain_start < i {
                out.push(Segment {
                    text: text[plain_start..i].to_string(),
                    gloss: None,
            kanji: None,
                });
            }
            out.push(Segment {
                text: text[i..end].to_string(),
                gloss: Some(gloss),
                kanji: Some(kanji),
            });
            i = end;
            plain_start = end;
        } else {
            i += 1;
        }
    }
    if plain_start < text.len() {
        out.push(Segment {
            text: text[plain_start..].to_string(),
            gloss: None,
            kanji: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_terms_on_word_boundaries() {
        let s = segments("A kanchan or nakasuji, not suji-like tsumogiri.");
        let terms: Vec<&str> = s
            .iter()
            .filter(|x| x.gloss.is_some())
            .map(|x| x.text.as_str())
            .collect();
        assert_eq!(terms, ["kanchan", "nakasuji", "suji", "tsumogiri"]);
        assert_eq!(s.iter().find_map(|x| x.kanji), Some("嵌張"));
        let joined: String = s.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(joined, "A kanchan or nakasuji, not suji-like tsumogiri.");
    }
}
