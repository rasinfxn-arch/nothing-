//! Moves whose effects DCUO doesn't have: the layer in the game draws them (`energy.rs` there) as soon as this server says that one
//! begins, and where it hits. It is told at once, not only when it asks: a blade that comes late is no blade.
use crate::scene::Actor;
use crate::spells::Spell;
use serde_json::{json, Value as Json};
use std::sync::Mutex;

/// So much is kept at most, for when nobody listens.
const MOST: usize = 40;
static OUT: Mutex<Vec<Json>> = Mutex::new(Vec::new());

fn say(line: Json) {
    if let Ok(mut out) = OUT.lock() {
        if out.len() >= MOST {
            out.remove(0);
        }
        out.push(json!({ "energy": line }));
    }
}

/// What the layer has to hear now, in order.
pub fn take() -> Vec<Json> {
    OUT.lock().map(|mut out| std::mem::take(&mut *out)).unwrap_or_default()
}

/// The hero does it, and it is aimed at somebody there.
pub fn begins(spell: &Spell, aimed: Option<&Actor>) {
    if spell.look.is_empty() {
        return;
    }
    // A move that is held goes on a little after it did the last thing.
    let held = match spell.lands[..] {
        [first, second, .., last] if spell.look == "beam" => last - first + (second - first),
        _ => spell.lasts(),
    };
    say(json!(["begins", spell.look, spell.lands, aimed.map(|actor| actor.position), held]));
}

/// It did something, to these.
pub fn lands(spell: &Spell, part: usize, hits: &[&Actor]) {
    if !spell.look.is_empty() {
        say(json!(["lands", spell.look, part, hits.iter().take(8).map(|actor| actor.position).collect::<Vec<_>>()]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spells;

    /// Every move of the energy power says which one it is, and the layer knows all of them (`Kind::named` in its `energy.rs`).
    #[test]
    fn every_move_of_the_energy_power_has_its_look() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            return;
        }
        crate::data::set_folder(world);
        let energy = spells::sets().iter().find(|set| set.name == "Energy").unwrap();
        assert!(energy.runs_as != 0 && energy.abilities.len() == 6 && energy.abilities.iter().all(|spell| spell.level == 1), "six keys, six moves");
        let moves: Vec<&Spell> = energy.abilities.iter().chain(spells::combos(energy.abilities.iter().map(|spell| spell.id)).into_iter().filter_map(spells::spell)).collect();
        let mut names: Vec<&str> = moves.iter().map(|spell| spell.look.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["beam", "blade", "blade 2", "blade 3", "blast", "nova", "shield", "twin", "twin 2", "twin 3"]);
        let foe = Actor { ordinal: 1, maximum: 10, position: [1., 2., 3.], key: 1 };
        for spell in moves {
            begins(spell, Some(&foe));
            lands(spell, 0, &[&foe]);
            // Other tests may say something in between.
            let said: Vec<Json> = take().into_iter().filter(|line| line["energy"][1] == json!(spell.look)).collect();
            assert!(said.len() >= 2 && said[0]["energy"][0] == "begins" && said[0]["energy"][3] == json!([1., 2., 3.]), "{said:?}");
            assert_eq!(said[0]["energy"][2].as_array().unwrap().len(), spell.lands.len());
            assert!(spell.look != "beam" || (1.5..2.5).contains(&said[0]["energy"][4].as_f64().unwrap()), "{said:?}");
        }
        // Whatever DCUO has effects for says nothing.
        let other = spells::sets().iter().find(|set| set.name == "Atomic").unwrap();
        begins(&other.abilities[0], None);
        assert!(take().iter().all(|line| line["energy"][1] != json!("")));
    }
}
