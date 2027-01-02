//! Buildings that break (`wrecks.rs` in the layer knows what they look like and what a hit does to them). Here is only what everybody
//! has to agree on: which pieces of which building are cracked or gone, when one came down, and when it stands again.
//!
//! Every player's server keeps what its own player broke and tells it to the others. What a building looks like is all of that together.
use crate::{clock, peers};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::sync::Mutex;

/// So long after the last hit a building that stands is repaired, and one that came down stands again, in seconds.
pub const REPAIRED: f64 = 240.;
pub const REBUILT: f64 = 150.;
/// More pieces than this no building has.
const MOST: u16 = 2000;

/// What one player broke of one building.
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Wreck {
    pub which: u16,
    pub cracked: Vec<u16>,
    pub gone: Vec<u16>,
    pub last: f64,
    /// When it came down, and which way it leaned.
    pub fell: Option<(f64, f64)>,
}

static MINE: Mutex<(String, Vec<Wreck>)> = Mutex::new((String::new(), Vec::new()));

fn adds(to: &mut Vec<u16>, more: &[u16]) {
    to.extend(more.iter().filter(|one| **one < MOST));
    to.sort_unstable();
    to.dedup();
}

fn over(wreck: &Wreck, now: f64) -> bool {
    wreck.fell.map_or(now > wreck.last + REPAIRED, |fell| now > fell.0 + REBUILT)
}

/// Everybody's together, without those that stand again.
fn together<'a>(all: impl Iterator<Item = &'a Wreck>, now: f64) -> Vec<Wreck> {
    let mut out: Vec<Wreck> = Vec::new();
    for one in all {
        match out.iter_mut().find(|other| other.which == one.which) {
            Some(other) => {
                adds(&mut other.cracked, &one.cracked);
                adds(&mut other.gone, &one.gone);
                other.last = other.last.max(one.last);
                other.fell = match (other.fell, one.fell) { (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }), (a, b) => a.or(b) };
            }
            None => out.push(one.clone()),
        }
    }
    out.retain(|one| !over(one, now));
    out.iter_mut().for_each(|one| if one.fell.is_some() { (one.cracked, one.gone) = (Vec::new(), Vec::new()) });
    out.sort_by_key(|one| one.which);
    out
}

/// The layer says what its hero did: which building, which pieces cracked and which are gone, and whether it comes down and which way.
/// The answer is whether it just came down.
pub fn hit(map: &str, said: &Json) -> Option<bool> {
    let which = u16::try_from(said["which"].as_u64()?).ok()?;
    let list = |name: &str| -> Vec<u16> { said[name].as_array().into_iter().flatten().filter_map(|one| one.as_u64().and_then(|one| u16::try_from(one).ok())).collect() };
    let now = clock::now();
    let all = theirs(map);
    let mut mine = MINE.lock().ok()?;
    if mine.0 != map {
        *mine = (map.to_owned(), Vec::new());
    }
    if together(mine.1.iter().chain(&all), now).iter().any(|one| one.which == which && one.fell.is_some()) {
        return Some(false);
    }
    let at = mine.1.iter().position(|one| one.which == which).unwrap_or_else(|| { mine.1.push(Wreck { which, ..Wreck::default() }); mine.1.len() - 1 });
    let one = &mut mine.1[at];
    if over(one, now) {
        *one = Wreck { which, ..Wreck::default() };
    }
    adds(&mut one.cracked, &list("cracked"));
    adds(&mut one.gone, &list("gone"));
    one.last = now;
    let falls = said["falls"].as_f64().filter(|_| one.fell.is_none());
    if let Some(way) = falls {
        one.fell = Some((now, way));
    }
    let mine = mine.1.clone();
    peers::wrecks(mine);
    Some(falls.is_some())
}

fn theirs(map: &str) -> Vec<Wreck> {
    peers::others().into_iter().filter(|other| other.map == map).flat_map(|other| other.wrecks).collect()
}

/// For the layer: the map, and of every building that isn't whole its number, what is cracked and gone, and for how long it has been down and which way.
pub fn said(map: &str) -> Json {
    let now = clock::now();
    let all = theirs(map);
    let Ok(mut mine) = MINE.lock() else { return Json::Null };
    if mine.0 != map {
        *mine = (map.to_owned(), Vec::new());
    }
    let whole = together(mine.1.iter().chain(&all), now);
    let many = mine.1.len();
    mine.1.retain(|one| whole.iter().any(|other| other.which == one.which));
    if mine.1.len() != many || mine.1.is_empty() {
        peers::wrecks(mine.1.clone());
    }
    json!([map, whole.iter().map(|one| json!([one.which, one.cracked, one.gone, one.fell.map(|fell| now - fell.0), one.fell.map_or(0., |fell| fell.1)])).collect::<Vec<_>>()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_two_players_broke_is_one_wreck_and_stands_again_later() {
        let a = Wreck { which: 3, cracked: vec![1, 2], gone: vec![4], last: 100., fell: None };
        let b = Wreck { which: 3, cracked: vec![2, 5], gone: vec![4, 7], last: 120., fell: None };
        let all = together([&a, &b].into_iter(), 130.);
        assert!(all.len() == 1 && all[0].cracked == [1, 2, 5] && all[0].gone == [4, 7] && all[0].last == 120.);
        // As long as somebody goes on, nothing of it is repaired.
        assert!(together([&a, &b].into_iter(), 100. + REPAIRED + 5.).len() == 1 && together([&a, &b].into_iter(), 121. + REPAIRED).is_empty());
        // Down is down, for everybody from the same moment on.
        let c = Wreck { fell: Some((125., 0.5)), ..a.clone() };
        let d = Wreck { fell: Some((125.2, 2.)), ..b };
        let all = together([&d, &c].into_iter(), 130.);
        assert!(all[0].fell == Some((125., 0.5)) && all[0].gone.is_empty());
        assert!(together([&d, &c].into_iter(), 126. + REBUILT).is_empty());
    }

    #[test]
    fn a_hit_is_kept_and_it_comes_down_once() {
        let map = "WRECKED";
        assert_eq!(hit(map, &json!({"which": 9, "cracked": [1], "gone": [0, 60000]})), Some(false));
        let all = said(map)[1].clone();
        assert!(all[0][0] == 9 && all[0][2] == json!([0]) && all[0][3].is_null());
        assert_eq!(hit(map, &json!({"which": 9, "gone": [2], "falls": 1.5})), Some(true));
        assert_eq!(hit(map, &json!({"which": 9, "falls": 1.5})), Some(false));
        assert!(said(map)[1][0][3].as_f64().is_some_and(|age| age < 1.) && said("ELSEWHERE") == json!(["ELSEWHERE", []]));
        assert_eq!(hit(map, &json!({"gone": [2]})), None);
    }
}
