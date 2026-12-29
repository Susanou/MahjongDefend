//! Progress tracking, saved in the browser's localStorage.

use mahjong_defend_engine::lessons::LESSONS;
use mahjong_defend_engine::quiz::Grade;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const KEY: &str = "mahjong-defend-progress-v1";
const RECENT: usize = 10;

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub struct Stat {
    pub attempts: u32,
    pub best: u32,
    pub ok: u32,
    /// Most recent results, newest last: 2 best, 1 acceptable, 0 miss.
    pub recent: Vec<u8>,
}

impl Stat {
    pub fn record(&mut self, grade: Grade) {
        self.attempts += 1;
        let v = match grade {
            Grade::Best => {
                self.best += 1;
                2
            }
            Grade::Ok => {
                self.ok += 1;
                1
            }
            Grade::Miss => 0,
        };
        self.recent.push(v);
        if self.recent.len() > RECENT {
            self.recent.remove(0);
        }
    }
    /// Share of best answers overall.
    pub fn accuracy(&self) -> f64 {
        if self.attempts == 0 {
            0.0
        } else {
            self.best as f64 / self.attempts as f64
        }
    }
    /// Share of best answers among the recent results.
    pub fn recent_accuracy(&self) -> f64 {
        if self.recent.is_empty() {
            0.0
        } else {
            self.recent.iter().filter(|&&v| v == 2).count() as f64 / self.recent.len() as f64
        }
    }
    pub fn mastered(&self) -> bool {
        self.recent.len() >= 8 && self.recent_accuracy() >= 0.8
    }
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Progress {
    /// Per lesson key.
    pub lessons: BTreeMap<String, Stat>,
    /// Per tile category of the correct answer in discard drills.
    pub categories: BTreeMap<String, Stat>,
    /// Show English glosses next to the romaji terms.
    pub gloss: bool,
    /// Show the kanji/kana spelling next to the romaji terms.
    pub kanji: bool,
}

impl Progress {
    pub fn load() -> Progress {
        storage()
            .and_then(|s| s.get_item(KEY).ok().flatten())
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        if let (Some(s), Ok(json)) = (storage(), serde_json::to_string(self)) {
            let _ = s.set_item(KEY, &json);
        }
    }
    pub fn stat(&self, key: &str) -> Stat {
        self.lessons.get(key).cloned().unwrap_or_default()
    }
    /// The first lesson that is not yet mastered.
    pub fn next_lesson(&self) -> &'static str {
        LESSONS
            .iter()
            .find(|l| !self.stat(l.key).mastered())
            .unwrap_or(&LESSONS[LESSONS.len() - 1])
            .key
    }
    /// Pick a lesson for smart practice: weak lessons come up more often.
    /// `roll` is uniform in `[0, 1)`.
    pub fn weak_lesson(&self, roll: f64) -> &'static str {
        let next = self.next_lesson();
        let weights: Vec<(&'static str, f64)> = LESSONS
            .iter()
            .filter_map(|l| {
                let s = self.stat(l.key);
                if s.attempts == 0 {
                    (l.key == next).then_some((l.key, 1.0))
                } else {
                    Some((l.key, 1.1 - s.recent_accuracy()))
                }
            })
            .collect();
        let total: f64 = weights.iter().map(|w| w.1).sum();
        let mut x = roll * total;
        for (k, w) in &weights {
            if x < *w {
                return k;
            }
            x -= w;
        }
        next
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
