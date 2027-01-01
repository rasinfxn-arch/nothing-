//! What the layer in the game has to know of the ability bar, to draw one of its own: for each place whether something is there, how long
//! until it is ready again, and which share of a whole supercharge it takes.
use crate::store::{Store, BAR};
use crate::{clock, fire, rage, spells};
use serde_json::{json, Value};

const PLACES: i64 = 8;
const FULL: f64 = 10_000.;

fn takes(ability: u32) -> i64 {
    fire::takes(ability).or_else(|| rage::takes(ability)).or_else(|| spells::spell(ability).filter(|spell| spell.supercharge).map(|spell| spell.cost)).unwrap_or(0)
}

pub fn said(store: &Store) -> Value {
    let (now, tray) = (clock::now(), store.tray());
    json!((0..PLACES).map(|place| {
        tray.iter().find(|one| one.0 == place).map(|one| [((store.ready_at(one.1) - now).max(0.) * 100.).round() / 100., takes(one.1) as f64 / FULL])
    }).collect::<Vec<_>>())
}

/// What the hero can do from the last two places, which DCUO keeps for a trinket and a soda: it casts nothing that lies there, so the
/// layer asks for it (`cast-place`). For each place 0: nothing, 1: something that heals, 2: something else.
pub fn casts(store: &Store) -> Value {
    let tray = store.tray();
    json!((0..PLACES).map(|place| {
        let spell = tray.iter().find(|one| one.0 == place && place >= BAR as i64).and_then(|one| spells::spell(one.1)).filter(|spell| spell.button.is_empty());
        spell.map_or(0, |spell| if spell.heals() { 1 } else { 2 })
    }).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lies_where_dcuo_casts_nothing_is_for_the_layer() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let store = Store::open(std::path::Path::new(":memory:")).unwrap();
        // Energy, with its seventh move.
        store.set_tray(store.slot(), &(1_980_001_400..=1_980_001_406).collect::<Vec<u32>>());
        assert_eq!(casts(&store), json!([0, 0, 0, 0, 0, 0, 1, 0]));
        // And Lanterns Light, which fills all eight places.
        store.set_tray(store.slot(), &(1_980_001_500..=1_980_001_507).collect::<Vec<u32>>());
        assert_eq!(casts(&store), json!([0, 0, 0, 0, 0, 0, 2, 2]));
    }

    #[test]
    fn it_says_what_is_ready_and_what_takes_a_supercharge() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let store = Store::open(std::path::Path::new(":memory:")).unwrap();
        // Rage's Infuriate takes half a supercharge.
        store.set_tray(store.slot(), &[15_794_182, 15_794_177]);
        store.set_ready_at(15_794_177, clock::now() + 5.);
        let said = said(&store);
        assert_eq!((&said[0], &said[2], said.as_array().unwrap().len()), (&json!([0.0, 0.5]), &Value::Null, 8));
        assert!((4.0..=5.0).contains(&said[1][0].as_f64().unwrap()) && said[1][1] == json!(0.0));
    }
}
