//! How mighty a hero has become. DCUO's own levels end at 30, and its heroes grow on with the gear of its missions, which this
//! server doesn't have. Here a hero grows with what it does in the city (`patrol`, `bosses`): every level of might makes all it
//! does hit harder, and everything that hits it hurt less.
use crate::store::Store;
use rusqlite::params;
use serde_json::{json, Value as Json};

/// In the player file from the start (`Store`): every hit looks here.
pub const TABLE: (&str, &str) = ("might", "(slot INTEGER PRIMARY KEY, points INTEGER NOT NULL)");
pub const MOST: i64 = 50;
/// For every level after the first: so much harder it hits, and so much less it takes.
const HITS: f64 = 0.09;
const TAKES: f64 = 0.06;

/// Points from this level to the next.
fn needs(level: i64) -> i64 {
    60 + 30 * (level - 1)
}

/// The level these points make, and how many are left over for the next.
fn level(mut points: i64) -> (i64, i64) {
    let mut level = 1;
    while level < MOST && points >= needs(level) {
        points -= needs(level);
        level += 1;
    }
    (level, points)
}

fn of(store: &Store) -> (i64, i64) {
    level(store.one::<(i64,)>("SELECT points FROM might WHERE slot=?", [store.slot()]).map_or(0, |row| row.0))
}

/// How many times as hard as a hero of DCUO's it hits.
pub fn hits(store: &Store) -> f64 {
    1. + HITS * (of(store).0 - 1) as f64
}

/// How many times as hard something has to hit a hero of this level to hurt it like one without any might.
pub fn at(level: i64) -> f64 {
    1. + TAKES * (level - 1) as f64
}

/// What is left of a blow.
pub fn softened(store: &Store, amount: i64) -> i64 {
    if amount <= 0 { amount } else { ((amount as f64 / at(of(store).0)).round() as i64).max(1) }
}

/// The hero did something. The level it has now, if that is a new one.
pub fn earn(store: &Store, points: i64) -> Option<i64> {
    let before = of(store).0;
    store.run("INSERT INTO might VALUES (?,?) ON CONFLICT(slot) DO UPDATE SET points=points+excluded.points", params![store.slot(), points]);
    Some(of(store).0).filter(|now| *now > before)
}

/// The level, and how far it is to the next, 0 to 1.
pub fn now(store: &Store) -> (i64, f64) {
    let (level, have) = of(store);
    (level, if level < MOST { have as f64 / needs(level) as f64 } else { 1. })
}

/// For the menu: the level, the points for the next and how many it takes, and what it is good for in percent.
pub fn state(store: &Store) -> Json {
    let (level, have) = of(store);
    let more = |each: f64| (each * (level - 1) as f64 * 100.).round() as i64;
    json!({ "level": level, "have": have, "needs": if level < MOST { needs(level) } else { 0 }, "hits": more(HITS), "takes": more(TAKES) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hero_grows_with_what_it_does() {
        assert_eq!((level(0), level(59), level(60), level(60 + 90)), ((1, 0), (1, 59), (2, 0), (3, 0)));
        assert_eq!(level(i64::MAX / 2).0, MOST);
        let path = std::env::temp_dir().join(format!("might-check-{}.sqlite3", std::process::id()));
        let store = Store::open(&path).unwrap();
        store.character(2);
        // At first it is one of DCUO's.
        assert_eq!((hits(&store), softened(&store, 100), softened(&store, 0)), (1., 100, 0));
        assert_eq!((earn(&store, 30), earn(&store, 30), earn(&store, 10)), (None, Some(2), None));
        assert!(hits(&store) > 1.08 && softened(&store, 100) == 94 && softened(&store, 1) == 1);
        earn(&store, 1_000_000);
        assert!(state(&store)["level"] == MOST && state(&store)["needs"] == 0 && hits(&store) > 5. && softened(&store, 1000) < 260);
        drop(store);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
