//! The heroes of other players. The game moves and draws them by itself; here is what it can't know: whether one of them boosts,
//! which only their own game sees, and where they all are, also those on another map (`crew`). The server says it with everything
//! else, ten times a second.
use crate::inside::now;
use serde_json::Value;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
struct Other {
    who: u64,
    /// In the game's units.
    at: [f32; 3],
    boosts: bool,
    /// When that last began or ended, in the layer's milliseconds.
    changed: u64,
}

/// Somebody who plays along, wherever that is.
#[derive(Clone, Debug, PartialEq)]
pub struct Friend {
    pub who: u64,
    pub name: String,
    /// In the game's units.
    pub at: [f32; 3],
    /// 0 to 1.
    pub health: f32,
    /// The name of the map it is on, if that is another one.
    pub place: Option<String>,
}

static CREW: Mutex<Vec<Friend>> = Mutex::new(Vec::new());

static OTHERS: Mutex<(Vec<Other>, u64)> = Mutex::new((Vec::new(), 0));
/// How far a body can be from where its server said it is: it goes on moving in between.
const NEAR: f32 = 4000.;
/// After so many milliseconds without a word nothing is known any more.
const FRESH: u64 = 2000;

fn place(at: &Value) -> Option<[f32; 3]> {
    at.as_array()?.iter().filter_map(Value::as_f64).map(|part| part as f32 * 100.).collect::<Vec<_>>().try_into().ok()
}

fn friends(said: &Value) -> Vec<Friend> {
    said.as_array().into_iter().flatten().filter_map(|one| {
        Some(Friend { who: one[0].as_u64()?, name: one[1].as_str()?.to_owned(), at: place(&one[2])?, health: one[4].as_f64().unwrap_or(1.) as f32, place: one[5].as_str().map(str::to_owned) })
    }).collect()
}

/// Everybody who plays along, for as long as the server is there to say so.
pub fn crew() -> Vec<Friend> {
    if OTHERS.lock().map_or(true, |others| now() - others.1 >= FRESH) {
        return Vec::new();
    }
    CREW.lock().map(|crew| crew.clone()).unwrap_or_default()
}

/// Where another player's hero on this map is.
pub fn place_of(who: u64) -> Option<[f32; 3]> {
    OTHERS.lock().ok()?.0.iter().find(|other| other.who == who).map(|other| other.at)
}

fn read(said: &Value, before: &[Other], now: u64) -> Vec<Other> {
    // Those on another map have no body here.
    said.as_array().into_iter().flatten().filter(|one| one[5].is_null()).filter_map(|one| {
        let (who, boosts) = (one[0].as_u64()?, one[3].as_bool()?);
        let at = place(&one[2])?;
        let changed = before.iter().find(|other| other.who == who && other.boosts == boosts).map_or(now, |other| other.changed);
        Some(Other { who, at, boosts, changed })
    }).collect()
}

pub fn told(said: &Value) {
    if let Ok(mut crew) = CREW.lock() {
        *crew = friends(said);
    }
    if let Ok(mut others) = OTHERS.lock() {
        *others = (read(said, &others.0, now()), now());
    }
}

fn nearest(others: &[Other], at: [f32; 3]) -> Option<&Other> {
    let far = |other: &Other| (0..3).map(|n| (other.at[n] - at[n]).powi(2)).sum::<f32>().sqrt();
    others.iter().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|other| far(other) < NEAR)
}

/// Whether the body at this place is another player's who boosts, and for how many milliseconds already.
pub fn boosts(at: [f32; 3]) -> Option<u64> {
    let others = OTHERS.lock().ok()?;
    let other = nearest(&others.0, at).filter(|other| other.boosts && now() - others.1 < FRESH)?;
    Some(now().saturating_sub(other.changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_one_is_meant() {
        let said = serde_json::json!([[2, "Friend", [10., 0., 0.], true], [3, "Other", [400., 0., 0.], false]]);
        let others = read(&said, &[], 500);
        assert_eq!(others.len(), 2);
        assert_eq!(nearest(&others, [1200., 0., 0.]).unwrap().who, 2);
        assert_eq!(nearest(&others, [39000., 0., 0.]).unwrap().who, 3);
        assert_eq!(nearest(&others, [20000., 0., 0.]), None, "too far from both");
        // It goes on since then, until it stops.
        let later = read(&said, &others, 900);
        assert_eq!(later[0].changed, 500);
        assert_eq!(read(&serde_json::json!([[2, "Friend", [10., 0., 0.], false]]), &later, 1300)[0].changed, 1300);
        assert!(read(&Value::Null, &later, 1300).is_empty());
        // One on another map belongs to the crew all the same, but has no body here.
        let said = serde_json::json!([[2, "Friend", [10., 0., 0.], true, 0.5, null], [3, "Other", [10., 0., 0.], false, 1., "Gotham"]]);
        let crew = friends(&said);
        assert_eq!((read(&said, &[], 0).len(), crew.len(), crew[0].health, crew[1].place.as_deref()), (1, 2, 0.5, Some("Gotham")));
    }
}
