//! Friends fight each other for fun: whoever switches it on can aim at everybody who did the same, and be aimed at by them. Nobody dies of
//! it. A hit takes a small part of one's health; who is hit again and again within a few seconds flies off; and who has no health left
//! has lost: it is thrown far away and is whole again. Every server does that for its own hero.
use crate::peers::{self, Strike};
use crate::store::Store;
use rusqlite::params;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

static ON: AtomicBool = AtomicBool::new(false);
/// The last hits on this server's hero, each with whose it was; and when it last flew off.
static HITS: Mutex<(Vec<(u8, f64)>, f64)> = Mutex::new((Vec::new(), f64::NEG_INFINITY));

/// So many hits within so many seconds send somebody off, so many meters, and no more often than that.
const MANY: usize = 4;
const WITHIN: f64 = 3.5;
const GOES: f64 = 45.;
const AGAIN: f64 = 5.;
/// How far the one who lost flies.
const LOST: f64 = 110.;

pub fn switch(on: bool) {
    ON.store(on, Relaxed);
}

pub fn on() -> bool {
    ON.load(Relaxed)
}

/// What a hit takes: never more than a fourteenth of all the health, and never so little that nobody notices.
fn takes(amount: i64, maximum: i64) -> i64 {
    amount.clamp((maximum / 45).max(1), (maximum / 14).max(1))
}

/// Whether that hit sends the hero off.
fn sends(hits: &mut (Vec<(u8, f64)>, f64), who: u8, now: f64) -> bool {
    hits.0.retain(|one| now - one.1 < WITHIN);
    hits.0.push((who, now));
    if hits.0.iter().filter(|one| one.0 == who).count() < MANY || now - hits.1 < AGAIN {
        return false;
    }
    hits.0.clear();
    hits.1 = now;
    true
}

/// A friend hit this server's hero. What happens to it on top of the health it loses, if anything does.
pub fn is_hit(store: &Store, by: &peers::State, at: [f64; 3], amount: i64, now: f64) -> Option<Strike> {
    let vitals = store.vitals();
    if vitals.current <= 0 || amount <= 0 {
        return None;
    }
    let way = (at[1] - by.at[1]).atan2(at[0] - by.at[0]);
    let much = takes(amount, vitals.maximum);
    if much >= vitals.current {
        store.run("UPDATE vitals SET current=maximum WHERE slot=?", params![store.slot()]);
        if let Ok(mut hits) = HITS.lock() {
            *hits = (Vec::new(), now);
        }
        peers::strikes(by.who, Strike { beat: true, ..Strike::default() });
        return Some(Strike { thrown: Some(way), far: LOST, ..Strike::default() });
    }
    crate::entity_hurt::receive(store, much, now);
    HITS.lock().is_ok_and(|mut hits| sends(&mut hits, by.who, now)).then(|| Strike { thrown: Some(way), far: GOES, ..Strike::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_is_never_much_and_the_fourth_sends_off() {
        assert_eq!((takes(1, 2700), takes(100, 2700), takes(90_000, 2700)), (60, 100, 192));
        let mut hits = (Vec::new(), f64::NEG_INFINITY);
        let sent: Vec<bool> = (0..8).map(|n| sends(&mut hits, 2, n as f64 * 0.5)).collect();
        assert_eq!(sent, [false, false, false, true, false, false, false, false], "and not again right away");
        let mut hits = (Vec::new(), f64::NEG_INFINITY);
        assert!((0..9).all(|n| !sends(&mut hits, 2, n as f64 * 2.)), "slow ones do not");
        assert!(!sends(&mut (vec![(3, 0.), (3, 0.1), (3, 0.2)], f64::NEG_INFINITY), 2, 0.3), "nor do those of several friends together");
    }
}
