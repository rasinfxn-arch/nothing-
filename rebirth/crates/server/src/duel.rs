//! Fights in the air, as far as the server has to do with them. The layer keeps the hero close to whom it fights (`ingame/src/duel.rs`); it is
//! told here who is near enough for that, and which of the hero's moves are meant for somebody within arm's reach. In return it says whom
//! the hero fights: that one is hit first, and a bit further off, because both are fast and what is known of the other is a moment old.
use crate::cast::Guise;
use crate::scene::Actor;
use crate::store::Store;
use crate::{arena, arms, clock, spells};
use serde_json::{json, Value as Json};
use std::sync::Mutex;

/// Meters: who is told, and how many of them.
const NEAR: f64 = 55.;
const MOST: usize = 6;
/// A move that goes no farther is one for close by.
const CLOSE: f64 = 9.;
/// By so much farther a hero reaches in the air, and for so many seconds after the layer said it fights there. Both fly at up to 40 m/s, and where
/// they are known to be is a tenth of a second old.
const REACHES: f64 = 4.5;
const LASTS: f64 = 1.5;

static FIGHTS: Mutex<Option<(i64, f64)>> = Mutex::new(None);

/// The layer says whom the hero fights in the air, or that it does no more.
pub fn fights(whom: Option<i64>) {
    if let Ok(mut fights) = FIGHTS.lock() {
        *fights = whom.map(|whom| (whom, clock::now()));
    }
}

/// Whom it fights in the air right now.
pub fn with() -> Option<i64> {
    (*FIGHTS.lock().ok()?).filter(|one| clock::now() - one.1 < LASTS).map(|one| one.0)
}

/// By how many meters more its moves reach.
pub fn reaches() -> f64 {
    if with().is_some() { REACHES } else { 0. }
}

/// Who is near, the nearest first, and the moves for close by. Null: nobody is.
pub fn near(store: &Store, guise: Option<&Guise>, at: [f64; 3], foes: &[Actor]) -> Json {
    let far = |actor: &Actor| (0..3).map(|n| (actor.position[n] - at[n]).powi(2)).sum::<f64>().sqrt();
    let mut all: Vec<(f64, &Actor)> = foes.iter().map(|actor| (far(actor), actor)).filter(|one| one.0 < NEAR && !(one.1.ordinal >= arena::FIRST && arena::falls(store, one.1.ordinal))).collect();
    if all.is_empty() {
        return Json::Null;
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let foes: Vec<(i64, [f64; 3])> = all.iter().take(MOST).map(|one| (one.1.ordinal, one.1.position.map(|part| (part * 100.).round() / 100.))).collect();
    let mut close = arms::close(store, guise, CLOSE);
    close.extend(store.tray().iter().map(|one| one.1).filter(|ability| spells::is_close(*ability, CLOSE)));
    json!({"foes": foes, "close": close})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_near_and_what_is_for_close_by() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let path = std::env::temp_dir().join(format!("duel-{}.sqlite3", std::process::id()));
        let store = Store::open(&path).unwrap();
        store.character(2);
        store.tables(&[]);
        let foe = |ordinal, x| Actor { ordinal, maximum: 100, position: [x, 0., 50.], key: ordinal as u64 };
        assert_eq!(near(&store, None, [0., 0., 50.], &[foe(3, 80.)]), Json::Null);
        let said = near(&store, None, [0., 0., 50.], &[foe(3, 40.), foe(4, 12.), foe(5, 300.)]);
        assert_eq!(said["foes"], json!([[4, [12., 0., 50.]], [3, [40., 0., 50.]]]));
        // Something of the weapon is for close by, and what goes far isn't.
        let close: Vec<u32> = serde_json::from_value(said["close"].clone()).unwrap();
        let moves = &arms::of(&store).moves;
        assert!(moves.iter().all(|(number, one)| close.contains(number) == (one.reach <= CLOSE)));
        assert!(with().is_none() && reaches() == 0.);
        fights(Some(4));
        assert_eq!((with(), reaches()), (Some(4), REACHES));
        fights(None);
        assert_eq!(with(), None);
        drop(store);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
