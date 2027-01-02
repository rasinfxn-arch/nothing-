//! `arms.json`: the moves of each weapon. The recorded hero had Hand Blast, so its moves are the only ones whose place
//! in a combo is known: which button starts one, and what can follow. The moves of the other weapons are in the
//! recorded lookups too, but as the official server shows them to a hero who borrows them for a longer combo.
//!
//! So each weapon gets Hand Blast's eight moves, by their own numbers, with the animations, effects, sounds, names and
//! reach of its own ones (`weapon-moves.json` says which). The game asks for them, and uses them, as it always did. Taps
//! beyond the third and what holding melee does have no number the recordings know, or only the number; those rows are
//! made here in the same way.
//!
//! The game keeps the first description of a move it gets until the player logs in again. So every weapon also has all of
//! its moves under numbers of its own (`own`), for a hero who takes up another weapon while playing.
//!
//! `animations.json` has the game's animations by name, and when their hits land. A weapon whose moves were never recorded
//! names its animations in the list itself.
use crate::bake::{Bake, FIRST, GAME};
use crate::lists;
use crate::rows::{bytes, Ability, Answer};
use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

const LIST: &str = "weapon-moves.json";
/// Weapons with the moves of other games (`tools/borrowed_fights.py`): each runs as one of the list above.
const BORROWED: &str = "borrowed-weapons.json";
const HAND_BLAST: u32 = 503_870;
const BRAWLING: u32 = 17_740;
/// Hand Blast's moves: three taps, what holding melee first does, three ranged taps, and holding ranged first.
const TAPS: [u32; 3] = [242_259, 242_278, 242_297];
const LUNGE: u32 = 501_906;
const SHOTS: [u32; 3] = [519_868, 519_900, 519_884];
const CHARGED: u32 = 2_259_840;
/// Holding melee after the first and the second tap. The recordings name these numbers and nothing more.
const HOLDS: [u32; 2] = [494_819, 501_792];
/// Holding ranged after each ranged tap, and the two that follow the charged one.
const THROWS: [u32; 5] = [522_165, 501_787, 490_909, 502_101, 489_749];
/// Our own numbers: a hundred for each weapon.
const FIRST_OF_OURS: u32 = 7_710_000;
/// How much further the numbers are with which a weapon does without Hand Blast's.
const OWN: u32 = 10_000;
/// When a move lands whose animation does not say, in seconds.
const LANDS: f64 = 0.3;
/// Of a move that is only lent for a longer combo.
const LENT: u32 = 0x1_0000;

#[derive(Deserialize)]
struct Damage {
    melee: Vec<i64>,
    melee_last: i64,
    holds: i64,
    lunge: i64,
    ranged: Vec<i64>,
    charged: i64,
    throws: i64,
}

#[derive(Deserialize, Clone)]
struct Weapon {
    id: u32,
    /// For a borrowed one: which weapon the game takes it for, and with that which combos go on.
    #[serde(skip)]
    like: u32,
    name: String,
    /// Its moves stay as they are recorded.
    #[serde(default)]
    own: bool,
    melee: Vec<u32>,
    holds: Vec<u32>,
    lunge: u32,
    ranged: Vec<u32>,
    charged: u32,
    throws: Vec<u32>,
    /// Names of animations that take the place of those of the moves above.
    #[serde(default)]
    animations: Names,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Names {
    melee: Vec<String>,
    holds: Vec<String>,
    lunge: String,
    ranged: Vec<String>,
    charged: String,
    throws: Vec<String>,
}

/// What takes the place of a weapon's own moves, and when each of them lands.
#[derive(Deserialize)]
struct Borrowed {
    id: u32,
    name: String,
    r#as: u32,
    melee: Vec<String>,
    holds: Vec<String>,
    lunge: String,
    lands: BTreeMap<String, Vec<f64>>,
}

#[derive(Deserialize)]
struct BorrowedFile {
    weapons: Vec<Borrowed>,
}

impl Weapon {
    /// The number the game knows it by.
    fn known_as(&self) -> u32 {
        if self.like == 0 { self.id } else { self.like }
    }

    /// This weapon with other taps and holds, as many as there are. What a move is called and sounds like comes from its own.
    fn with(&self, borrowed: &Borrowed) -> Self {
        let (taps, holds) = (self.melee.len() - 1, self.holds.len());
        let count = borrowed.melee.len();
        Self {
            id: borrowed.id,
            like: self.id,
            name: borrowed.name.clone(),
            melee: (0..count).map(|n| self.melee[if n + 1 == count { taps } else { n % taps }]).collect(),
            holds: (0..borrowed.holds.len()).map(|n| self.holds[n % holds]).collect(),
            animations: Names { melee: borrowed.melee.clone(), holds: borrowed.holds.clone(), lunge: borrowed.lunge.clone(), ..self.animations.clone() },
            ..self.clone()
        }
    }
}

#[derive(Deserialize)]
struct Animation {
    name: String,
    length: f64,
    hits: Vec<f64>,
}

#[derive(Deserialize)]
struct Animations {
    animations: BTreeMap<u32, Animation>,
}

impl Animations {
    /// Gives a move the animation of this name, if there is one.
    fn give(&self, row: &mut Ability, name: Option<&String>) -> Result<(), String> {
        let Some(name) = name.filter(|name| !name.is_empty()) else { return Ok(()) };
        let number = self.animations.iter().find(|one| one.1.name == *name).ok_or_else(|| format!("{LIST} names the animation {name}, and the game has none."))?.0;
        (row.animation, row.word_64, row.word_68) = (*number, u32::MAX, u32::MAX);
        Ok(())
    }

    fn lands(&self, row: &Ability) -> Vec<f64> {
        let hits: Vec<f64> = self.animations.get(&row.animation).map_or(Vec::new(), |one| one.hits.iter().copied().filter(|at| *at <= one.length).collect());
        if hits.is_empty() { vec![LANDS] } else { hits }
    }
}

#[derive(Deserialize)]
struct File {
    damage: Damage,
    supercharge: BTreeMap<String, i64>,
    weapons: Vec<Weapon>,
}

/// Every way a move's row was recorded: different versions of the game may have sent it differently.
#[derive(Default)]
struct Library(BTreeMap<u32, BTreeSet<Vec<u8>>>);

impl Library {
    fn take(&mut self, answer: &[u8]) {
        for row in Answer::read(answer).into_iter().flat_map(|answer| answer.abilities) {
            self.0.entry(row.identifier).or_default().extend(bytes(&row));
        }
    }

    fn read(bake: &Bake) -> Result<Self, String> {
        let name = "static-pairs.json.gz";
        let wrong = |why: String| format!("{name}: {why}");
        let packed = std::fs::read(bake.world.join(name)).map_err(|why| wrong(why.to_string()))?;
        let mut text = Vec::new();
        GzDecoder::new(&packed[..]).read_to_end(&mut text).map_err(|why| wrong(why.to_string()))?;
        let pairs: Map<String, Value> = serde_json::from_slice(&text).map_err(|why| wrong(why.to_string()))?;
        let mut out = Self::default();
        for body in pairs.values().filter_map(Value::as_array).flatten() {
            out.take(&[&[0x10, 0x63, 0, 1][..], &[0; 8], &lists::hex(name, body.as_str().unwrap_or_default())?].concat());
        }
        for (from_game, message) in bake.connection(FIRST, GAME)? {
            if !from_game {
                out.take(&message);
            }
        }
        Ok(out)
    }

    fn row(&self, number: u32) -> Result<Ability, String> {
        use server::wire::Wire;
        self.0.get(&number).and_then(|rows| Ability::read(rows.first()?)).ok_or_else(|| format!("{LIST} names the move {number}, and no recording has it."))
    }
}

/// `place`: the move of Hand Blast whose button and place in a combo it gets. `look`: the move it looks like.
fn dressed(place: &Ability, look: &Ability, number: u32, holds: bool) -> Ability {
    let mut row = place.clone();
    row.identifier = number;
    (row.animation, row.word_64, row.word_68) = (look.animation, look.word_64, look.word_68);
    (row.word_58, row.word_5c, row.word_a4) = (look.word_58, look.word_5c, look.word_a4);
    (row.effect, row.effect_2, row.effects) = (look.effect.clone(), look.effect_2.clone(), look.effects.clone());
    (row.shown, row.map_ec, row.set_2c8, row.reach) = (look.shown.clone(), look.map_ec.clone(), look.set_2c8.clone(), look.reach);
    if holds {
        // How long it is held or takes to land belongs to the animation.
        row.word_14 = look.word_14;
    }
    row.word_10 &= !LENT;
    row
}

/// This move can be followed by these with this weapon; `needs`: it only comes as part of a combo.
fn chain(row: &mut Ability, weapon: u32, next: &[u32], needs: bool) {
    row.map_164.0.retain(|entry| entry.0 != weapon);
    if !next.is_empty() {
        row.map_164.0.push((weapon, next.to_vec()));
        row.map_164.0.sort_by_key(|entry| entry.0);
    }
    if needs && !row.set_18c.contains(&weapon) {
        row.set_18c.push(weapon);
        row.set_18c.sort_unstable();
    }
}

struct Move {
    row: Ability,
    damage: i64,
    sort: &'static str,
}

/// The moves of one weapon, each with the row the game gets and what it does.
fn moves(library: &Library, file: &File, weapon: &Weapon, at: u32, animations: &Animations) -> Result<Vec<Move>, String> {
    let names = &weapon.animations;
    let ours = |n: u32| FIRST_OF_OURS + at * 100 + n;
    let count = weapon.melee.len();
    if count < TAPS.len() || weapon.holds.len() + 1 != count || weapon.ranged.len() != SHOTS.len() || weapon.throws.len() != THROWS.len() {
        return Err(format!("{LIST}: {} needs at least three melee moves, a hold for each but the last, three ranged moves and five throws.", weapon.name));
    }
    let tap = |n: usize| match n {
        0 | 1 => TAPS[n],
        n if n + 1 == count => TAPS[2],
        n => ours(n as u32),
    };
    let hold = |n: usize| HOLDS.get(n).copied().unwrap_or_else(|| ours(50 + n as u32));
    let mut out = Vec::new();
    for (n, &look) in weapon.melee.iter().enumerate() {
        let last = n + 1 == count;
        let place = library.row(TAPS[if last { 2 } else { n.min(1) }])?;
        let mut row = dressed(&place, &library.row(look)?, tap(n), false);
        animations.give(&mut row, names.melee.get(n))?;
        chain(&mut row, weapon.known_as(), &if last { Vec::new() } else { vec![tap(n + 1), hold(n)] }, n > 0);
        let damage = if last { file.damage.melee_last } else { *file.damage.melee.get(n).or(file.damage.melee.last()).unwrap_or(&30) };
        out.push(Move { row, damage, sort: if last { "melee_last" } else { "melee" } });
    }
    for (n, &look) in weapon.holds.iter().enumerate() {
        // Held like the lunge, but only as part of a combo.
        let mut row = dressed(&library.row(LUNGE)?, &library.row(look)?, hold(n), true);
        animations.give(&mut row, names.holds.get(n))?;
        chain(&mut row, weapon.known_as(), &[], true);
        out.push(Move { row, damage: file.damage.holds, sort: "holds" });
    }
    let mut row = dressed(&library.row(LUNGE)?, &library.row(weapon.lunge)?, LUNGE, true);
    animations.give(&mut row, Some(&names.lunge))?;
    out.push(Move { row, damage: file.damage.lunge, sort: "lunge" });
    for (n, &look) in weapon.ranged.iter().enumerate() {
        let mut row = dressed(&library.row(SHOTS[n])?, &library.row(look)?, SHOTS[n], false);
        animations.give(&mut row, names.ranged.get(n))?;
        let next: Vec<u32> = SHOTS.get(n + 1).copied().into_iter().chain([THROWS[n]]).collect();
        chain(&mut row, weapon.known_as(), &next, n > 0);
        out.push(Move { row, damage: *file.damage.ranged.get(n).unwrap_or(&30), sort: "ranged" });
    }
    let mut row = dressed(&library.row(CHARGED)?, &library.row(weapon.charged)?, CHARGED, true);
    animations.give(&mut row, Some(&names.charged))?;
    chain(&mut row, weapon.known_as(), &THROWS[3..], false);
    out.push(Move { row, damage: file.damage.charged, sort: "charged" });
    for (n, &look) in weapon.throws.iter().enumerate() {
        let mut row = dressed(&library.row(THROWS[n])?, &library.row(look)?, THROWS[n], true);
        animations.give(&mut row, names.throws.get(n))?;
        chain(&mut row, weapon.known_as(), &[], true);
        out.push(Move { row, damage: file.damage.throws, sort: "throws" });
    }
    Ok(out)
}

/// Hand Blast as it was recorded, with the finishers the server left out.
fn recorded(library: &Library, file: &File) -> Result<Vec<Move>, String> {
    let d = &file.damage;
    let all = [(TAPS[0], d.melee[0], "melee"), (TAPS[1], d.melee[1], "melee"), (TAPS[2], d.melee_last, "melee_last"), (LUNGE, d.lunge, "lunge"), (SHOTS[0], d.ranged[0], "ranged"),
               (SHOTS[1], d.ranged[1], "ranged"), (SHOTS[2], d.ranged[2], "ranged"), (CHARGED, d.charged, "charged")];
    all.into_iter().chain(THROWS.map(|number| (number, d.throws, "throws"))).map(|(number, damage, sort)| Ok(Move { row: library.row(number)?, damage, sort })).collect()
}

/// A move that names several enemies hits those around the one it is aimed at.
fn targets(row: &Ability) -> usize {
    let about = String::from_utf8_lossy(&row.shown.description.text).to_lowercase();
    if ["nearby", "enemies", "all "].iter().any(|word| about.contains(word)) { 3 } else { 1 }
}

/// The number a move has when a weapon does without those of Hand Blast.
fn own(number: u32, at: u32) -> u32 {
    let places = TAPS.iter().chain([&LUNGE]).chain(&SHOTS).chain([&CHARGED]).chain(&HOLDS).chain(&THROWS);
    match places.copied().position(|place| place == number) {
        Some(place) => FIRST_OF_OURS + OWN + at * 100 + 70 + place as u32,
        None => number + OWN,
    }
}

/// Moves without a weapon's animations: a pattern for those of whoever a hero plays as. The server puts in the animations
/// that character has, and numbers of its own for `PATTERN` and up. Four taps with three holds, a lunge, three shots, a
/// charged one and five throws, in this order.
pub const PATTERN: u32 = 1_969_999_900;

fn pattern(library: &Library, file: &File) -> Result<Vec<Move>, String> {
    let brawling = file.weapons.iter().find(|weapon| weapon.id == BRAWLING).ok_or_else(|| format!("{LIST} has no Brawling."))?;
    let (d, number) = (&file.damage, |at: usize| PATTERN + at as u32);
    let (tap, hold, shot, throw) = (|n| number(n), |n| number(4 + n), |n| number(8 + n), |n| number(12 + n));
    let mut out = Vec::new();
    let everybody: Vec<u32> = file.weapons.iter().map(|weapon| weapon.id).collect();
    let mut add = |mut row: Ability, next: Vec<u32>, needs: bool, damage: i64, sort: &'static str| {
        row.map_164.0.clear();
        everybody.iter().for_each(|weapon| chain(&mut row, *weapon, &next, needs));
        (row.word_64, row.word_68) = (u32::MAX, u32::MAX);
        out.push(Move { row, damage, sort });
    };
    for n in 0..4 {
        let row = dressed(&library.row(TAPS[if n == 3 { 2 } else { n.min(1) }])?, &library.row(brawling.melee[n])?, tap(n), false);
        add(row, if n == 3 { Vec::new() } else { vec![tap(n + 1), hold(n)] }, n > 0, if n == 3 { d.melee_last } else { d.melee[n] }, if n == 3 { "melee_last" } else { "melee" });
    }
    for n in 0..3 {
        add(dressed(&library.row(LUNGE)?, &library.row(brawling.holds[n])?, hold(n), true), Vec::new(), true, d.holds, "holds");
    }
    add(dressed(&library.row(LUNGE)?, &library.row(brawling.lunge)?, number(7), true), Vec::new(), false, d.lunge, "lunge");
    for n in 0..3 {
        let next: Vec<u32> = (n < 2).then(|| shot(n + 1)).into_iter().chain([throw(n)]).collect();
        add(dressed(&library.row(SHOTS[n])?, &library.row(brawling.ranged[n])?, shot(n), false), next, n > 0, d.ranged[n], "ranged");
    }
    add(dressed(&library.row(CHARGED)?, &library.row(brawling.charged)?, number(11), true), vec![throw(3), throw(4)], false, d.charged, "charged");
    for n in 0..5 {
        add(dressed(&library.row(THROWS[n])?, &library.row(brawling.throws[n])?, throw(n), true), Vec::new(), true, d.throws, "throws");
    }
    Ok(out)
}

fn list(library: &Library, file: &File, borrowed: &BorrowedFile, animations: &Animations) -> Result<Value, String> {
    let mut out = Map::new();
    let more = others(file, borrowed)?;
    let when: BTreeMap<u32, &Borrowed> = borrowed.weapons.iter().map(|one| (one.id, one)).collect();
    for (at, weapon) in file.weapons.iter().chain(&more).enumerate() {
        let mut all = if weapon.own { recorded(library, file)? } else { moves(library, file, weapon, at as u32, animations)? };
        if weapon.own != (weapon.id == HAND_BLAST) {
            return Err(format!("{LIST}: only Hand Blast's moves are recorded whole."));
        }
        let (mut instead, mut new, mut does, mut knows) = (Vec::new(), Map::new(), Map::new(), Vec::new());
        for Move { row, damage, sort } in &all {
            let number = row.identifier;
            let now = bytes(row).ok_or_else(|| format!("{LIST}: the row of {number} can't be read back as it was written."))?;
            match library.0.get(&number) {
                Some(before) => instead.extend(before.iter().filter(|before| **before != now).map(|before| json!([lists::hexed(before), lists::hexed(&now)]))),
                None => drop(new.insert(number.to_string(), json!(lists::hexed(&now)))),
            }
            let reach = f64::from(f32::from_bits(row.reach)).max(if matches!(*sort, "ranged" | "charged" | "throws") { 25.0 } else { 6.0 });
            // A borrowed animation stands under the name of another one, and the game's list only knows when that one landed.
            let lands = when.get(&weapon.id).and_then(|one| one.lands.get(&animations.animations.get(&row.animation)?.name)).cloned().unwrap_or_else(|| animations.lands(row));
            let rule = json!({ "name": row.name().trim(), "damage": damage, "supercharge": file.supercharge.get(*sort).copied().unwrap_or(10), "reach": reach, "targets": targets(row), "lands": lands });
            does.insert(own(number, at as u32).to_string(), rule.clone());
            does.insert(number.to_string(), rule);
            knows.push(number);
        }
        // The same moves once more, under numbers that are only this weapon's.
        for Move { row, .. } in &mut all {
            row.identifier = own(row.identifier, at as u32);
            row.map_164.0.iter_mut().filter(|entry| entry.0 == weapon.known_as()).flat_map(|entry| &mut entry.1).for_each(|next| *next = own(*next, at as u32));
            let now = bytes(row).ok_or_else(|| format!("{LIST}: the row of {} can't be read back as it was written.", row.identifier))?;
            new.insert(row.identifier.to_string(), json!(lists::hexed(&now)));
        }
        let own_knows: Vec<u32> = all.iter().map(|one| one.row.identifier).collect();
        out.insert(weapon.id.to_string(), json!({ "name": weapon.name, "knows": knows, "own_knows": own_knows, "moves": does, "instead": instead, "new": new }));
    }
    let (mut new, mut does, mut knows) = (Map::new(), Map::new(), Vec::new());
    for Move { row, damage, sort } in pattern(library, file)? {
        let far = matches!(sort, "ranged" | "charged" | "throws");
        does.insert(row.identifier.to_string(), json!({ "name": if far { "Ranged Attack" } else { "Melee Attack" }, "damage": damage, "supercharge": file.supercharge.get(sort).copied().unwrap_or(10), "reach": if far { 25.0 } else { 6.0 }, "targets": if sort == "holds" { 3 } else { 1 }, "lands": [LANDS] }));
        new.insert(row.identifier.to_string(), json!(lists::hexed(&bytes(&row).ok_or_else(|| format!("{LIST}: the pattern can't be read back."))?)));
        knows.push(row.identifier);
    }
    out.insert("0".into(), json!({ "name": "Somebody Else", "knows": knows, "own_knows": knows, "moves": does, "instead": [], "new": new }));
    Ok(Value::Object(out))
}

/// The weapons that are made of other ones and borrowed moves.
fn others(file: &File, borrowed: &BorrowedFile) -> Result<Vec<Weapon>, String> {
    borrowed.weapons.iter().map(|one| {
        let base = file.weapons.iter().find(|weapon| weapon.id == one.r#as && !weapon.own).ok_or_else(|| format!("{BORROWED}: {} runs as {}, which is no weapon.", one.name, one.r#as))?;
        if one.melee.len() > 20 || one.holds.len() > 20 {
            return Err(format!("{BORROWED}: {} has too many moves for its numbers.", one.name));
        }
        Ok(base.with(one))
    }).collect()
}

pub fn bake(bake: &Bake) -> Result<(), String> {
    let file: File = lists::read(&bake.world, LIST)?;
    let library = Library::read(bake)?;
    let animations: Animations = lists::read(&bake.world, "animations.json")?;
    let borrowed: BorrowedFile = lists::read(&bake.world, BORROWED)?;
    bake.write("arms.json.gz", list(&library, &file, &borrowed, &animations)?.to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use server::wire::Wire;

    #[test]
    fn a_combo_can_be_played_from_the_first_tap_to_the_last() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        let bake = Bake::new(&world, None);
        let file: File = lists::read(&world, LIST).unwrap();
        let library = Library::read(&bake).unwrap();
        let animations: Animations = lists::read(&world, "animations.json").unwrap();
        // Whoever the hero plays as: every move in its own animation, each read back as it was written.
        let everybody = pattern(&library, &file).unwrap();
        assert!(everybody.len() == 17 && everybody.iter().all(|one| Ability::read(&one.row.bytes()).as_ref() == Some(&one.row)));
        let more = others(&file, &lists::read(&world, BORROWED).unwrap()).unwrap();
        assert!(!more.is_empty());
        for (at, weapon) in file.weapons.iter().chain(&more).enumerate().filter(|(_, weapon)| !weapon.own) {
            let all = moves(&library, &file, weapon, at as u32, &animations).unwrap();
            let find = |number: u32| all.iter().find(|one| one.row.identifier == number).unwrap_or_else(|| panic!("{} has no move {number}", weapon.name));
            let next = |row: &Ability| row.map_164.0.iter().find(|entry| entry.0 == weapon.known_as()).map_or(Vec::new(), |entry| entry.1.clone());
            // Every move that can follow is there, and only comes after another one.
            for one in &all {
                next(&one.row).iter().for_each(|number| assert!(find(*number).row.set_18c.contains(&weapon.known_as()), "{number} could start a combo"));
                assert_eq!(Ability::read(&one.row.bytes()).as_ref(), Some(&one.row));
                assert_eq!(one.row.word_10 & LENT, 0);
            }
            let (mut at, mut taps) = (TAPS[0], 1);
            while let Some(&tap) = next(&find(at).row).first() {
                (at, taps) = (tap, taps + 1);
            }
            assert_eq!((at, taps), (TAPS[2], weapon.melee.len()), "{}", weapon.name);
            for start in [TAPS[0], LUNGE, SHOTS[0], CHARGED] {
                assert!(find(start).row.set_18c.is_empty(), "{start} can't start a combo with {}", weapon.name);
            }
        }
    }
}
