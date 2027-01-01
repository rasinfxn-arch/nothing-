//! Moves whose effects DCUO doesn't have: the layer in the game draws them (`energy.rs` there) as soon as this server says that one
//! begins, and where it hits. It is told at once, not only when it asks: a blade that comes late is no blade. The other players on the map
//! see and hear it too: it stands in what this server says to theirs (`peers`), and those pass it on to their layers.
use crate::scene::Actor;
use crate::{clock, peers};
use crate::spells::Spell;
use serde_json::{json, Value as Json};
use std::sync::Mutex;

/// So much is kept at most, for when nobody listens.
const MOST: usize = 40;
static OUT: Mutex<Vec<Json>> = Mutex::new(Vec::new());

/// What another player's layer gets: a number that is never used again, which way the hero looks (its angle), and the line.
pub type Word = (u64, f64, Json);
/// Seconds one is told again and again, so that a lost packet loses nothing; and how many at most.
const AGAIN: f64 = 1.2;
const LATEST: usize = 16;
static WORDS: Mutex<(u64, Vec<(f64, Word)>)> = Mutex::new((0, Vec::new()));

fn say(line: Json, facing: [f64; 3]) {
    let now = clock::now();
    if let Ok(mut words) = WORDS.lock() {
        // Another one than any server had before, also after a new start; and small enough for whoever reads it as a float.
        let number = (words.0 + 1).max((now * 1000.) as u64 & 0x1ff_ffff_ffff);
        words.0 = number;
        words.1.retain(|one| now - one.0 < AGAIN);
        let yaw = (facing[1].atan2(facing[0]) * 1000.).round() / 1000.;
        words.1.push((now, (number * 8 + u64::from(peers::who() - 1), yaw, line.clone())));
        let much = words.1.len().saturating_sub(LATEST);
        words.1.drain(..much);
    }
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

/// What this server's own hero did just now, for the others.
pub fn mine() -> Vec<Word> {
    let now = clock::now();
    WORDS.lock().map(|words| words.1.iter().filter(|one| now - one.0 < AGAIN).map(|one| one.1.clone()).collect()).unwrap_or_default()
}

/// In meters, no finer than a centimeter.
fn short(at: [f64; 3]) -> [f64; 3] {
    at.map(|part| (part * 100.).round() / 100.)
}

/// The hero does it, and it is aimed at somebody there.
pub fn begins(spell: &Spell, aimed: Option<&Actor>, facing: [f64; 3]) {
    if spell.look.is_empty() {
        return;
    }
    // A move that is held goes on a little after it did the last thing.
    let held = match spell.lands[..] {
        [first, second, .., last] if matches!(spell.look.as_str(), "beam" | "gatling") => last - first + (second - first),
        // What holds somebody is there as long as it holds them.
        _ => spell.lasts().max(if spell.look == "cage" { spell.hold } else { 0. }),
    };
    say(json!(["begins", spell.look, spell.lands, aimed.map(|actor| short(actor.position)), held]), facing);
}

/// It did something, to these.
pub fn lands(spell: &Spell, part: usize, hits: &[&Actor], facing: [f64; 3]) {
    if !spell.look.is_empty() {
        say(json!(["lands", spell.look, part, hits.iter().take(8).map(|actor| short(actor.position)).collect::<Vec<_>>()]), facing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spells;

    #[test]
    fn every_move_of_lanterns_light_has_its_look() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            return;
        }
        crate::data::set_folder(world);
        let light = spells::sets().iter().find(|set| set.name == "Lanterns Light").unwrap();
        assert!(light.runs_as != 0 && light.abilities.len() == 8 && light.abilities.iter().all(|spell| spell.level == 1), "eight keys, eight moves");
        let moves: Vec<&Spell> = light.abilities.iter().chain(spells::combos(light.abilities.iter().map(|spell| spell.id)).into_iter().filter_map(spells::spell)).collect();
        let mut names: Vec<&str> = moves.iter().map(|spell| spell.look.as_str()).collect();
        names.sort_unstable();
        // The layer knows these (`named` in its `lantern.rs`).
        assert_eq!(names, ["cage", "chain", "fist", "fist 2", "fist 3", "gatling", "hammer", "hammer 2", "jets", "oath", "train"]);
        for spell in &moves {
            assert!(!spell.lands.is_empty() && spell.lands.windows(2).all(|two| two[0] < two[1]), "{}: {:?}", spell.look, spell.lands);
        }
        let lands = |look: &str| moves.iter().find(|spell| spell.look == look).unwrap().lands.len();
        assert_eq!((lands("gatling"), lands("jets"), lands("train"), lands("fist")), (7, 3, 3, 1));
        // How long the layer shows a thing of light that stays.
        let foe = Actor { ordinal: 1, maximum: 10, position: [1., 2., 3.], key: 1 };
        for (look, seconds) in [("cage", 5.), ("oath", 8.), ("gatling", 1.75)] {
            begins(moves.iter().find(|spell| spell.look == look).unwrap(), Some(&foe), [1., 0., 0.]);
            assert!(mine().iter().any(|word| word.2[1] == look && (word.2[4].as_f64().unwrap() - seconds).abs() < 0.01), "{look}");
        }
    }

    /// Every move of the energy power says which one it is, and the layer knows all of them (`Kind::named` in its `energy.rs`).
    #[test]
    fn every_move_of_the_energy_power_has_its_look() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            return;
        }
        crate::data::set_folder(world);
        let energy = spells::sets().iter().find(|set| set.name == "Energy").unwrap();
        assert!(energy.runs_as != 0 && energy.abilities.len() == 7 && energy.abilities.iter().all(|spell| spell.level == 1), "seven keys, seven moves");
        let moves: Vec<&Spell> = energy.abilities.iter().chain(spells::combos(energy.abilities.iter().map(|spell| spell.id)).into_iter().filter_map(spells::spell)).collect();
        let mut names: Vec<&str> = moves.iter().map(|spell| spell.look.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["beam", "blade", "blade 2", "blade 3", "blast", "heal", "nova", "shield", "twin", "twin 2", "twin 3"]);
        let foe = Actor { ordinal: 1, maximum: 10, position: [1., 2., 3.], key: 1 };
        for spell in moves {
            begins(spell, Some(&foe), [0., 1., 0.]);
            lands(spell, 0, &[&foe], [0., 1., 0.]);
            // Other tests may say something in between.
            let said: Vec<Json> = take().into_iter().filter(|line| line["energy"][1] == json!(spell.look)).collect();
            assert!(said.len() >= 2 && said[0]["energy"][0] == "begins" && said[0]["energy"][3] == json!([1., 2., 3.]), "{said:?}");
            assert_eq!(said[0]["energy"][2].as_array().unwrap().len(), spell.lands.len());
            assert!(spell.look != "beam" || (1.5..2.5).contains(&said[0]["energy"][4].as_f64().unwrap()), "{said:?}");
        }
        // Whatever DCUO has effects for says nothing.
        let other = spells::sets().iter().find(|set| set.name == "Atomic").unwrap();
        // The others hear the same, each word with a number of its own.
        let words = mine();
        assert!(words.len() >= 2 && words.windows(2).all(|two| two[0].0 < two[1].0), "{words:?}");
        assert!(words.iter().any(|word| word.2 == json!(["lands", "nova", 0, [[1., 2., 3.]]]) && (word.1 - 1.571).abs() < 1e-6), "{words:?}");
        begins(&other.abilities[0], None, [1., 0., 0.]);
        assert!(take().iter().all(|line| line["energy"][1] != json!("")));
    }
}
