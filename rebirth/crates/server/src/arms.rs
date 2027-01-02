//! Weapons: what each one's moves do, which of them a hero knows, and what they look like. The game knows a move by its
//! number and asks the server for the rest, so a hero with a Shield is told about the same numbers as one with Hand
//! Blast, with other animations and longer combos behind them (`baked/arms.json.gz`, made from `weapon-moves.json`).
//!
//! The game keeps what it is told about a move until the player logs in again. So those numbers mean the weapon the hero
//! had then (`Conn::first_weapon`); one taken up later has moves with numbers of its own, and so has somebody the hero
//! plays as and whose animations it uses (`cast`).
use crate::cast::Guise;
use crate::conn::Conn;
use crate::lookup::{answer_with, Asked};
use crate::store::Store;
use crate::{data, numbers};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

/// What a hero nobody designed fights with, and one whose weapon has no moves here.
const HAND_BLAST: u32 = 503_870;
/// Abilities are the 11th list of a lookup's answer.
const ABILITIES: usize = 10;

#[derive(Deserialize, Debug)]
pub struct Move {
    pub name: String,
    damage: i64,
    pub supercharge: i64,
    /// Metres.
    pub reach: f64,
    pub targets: usize,
    /// When it hits, in seconds after the button: as often as its animation does.
    pub lands: Vec<f64>,
}

impl Move {
    pub fn damage(&self, level: u32) -> i64 {
        let reference = numbers::might(numbers::combat("weapon_reference_level") as u32);
        numbers::round(self.damage as f64 * numbers::might(level) as f64 / reference as f64).max(1)
    }
}

#[derive(Deserialize)]
struct File {
    knows: Vec<u32>,
    own_knows: Vec<u32>,
    moves: HashMap<u32, Move>,
    /// Rows as they were recorded, and what this weapon has instead.
    instead: Vec<(String, String)>,
    new: HashMap<u32, String>,
}

pub struct Weapon {
    knows: Vec<u32>,
    own_knows: Vec<u32>,
    pub moves: HashMap<u32, Move>,
    instead: HashMap<u32, Vec<(Vec<u8>, Vec<u8>)>>,
}

/// The rows of all moves that have a number of ours, whichever weapon they belong to.
static ROWS: LazyLock<HashMap<u32, Vec<u8>>> = LazyLock::new(|| {
    data::json::<HashMap<u32, File>>("baked/arms.json.gz").into_values().flat_map(|file| file.new).map(|(number, row)| (number, data::hex(&row))).collect()
});

/// The moves of somebody the hero plays as are made from this pattern: its first number, and how many there are.
const PATTERN: u32 = 1_969_999_900;
const MOVES: u32 = 17;
/// So many numbers from here on for each model.
const SOMEBODY: u32 = 1_970_000_000;
const EACH: u32 = 32;
/// Which places of the pattern are a melee tap, one that is held, the lunge, and what goes far.
const TAPS: std::ops::Range<u32> = 0..4;
const HOLDS: std::ops::Range<u32> = 4..8;

static WEAPONS: LazyLock<HashMap<u32, Weapon>> = LazyLock::new(|| {
    data::json::<HashMap<u32, File>>("baked/arms.json.gz").into_iter().map(|(id, file)| {
        let mut instead: HashMap<u32, Vec<(Vec<u8>, Vec<u8>)>> = HashMap::new();
        for (before, now) in &file.instead {
            let before = data::hex(before);
            let number = u32::from_be_bytes([before[0], before[1], before[2], before[3]]);
            instead.entry(number).or_default().push((before, data::hex(now)));
        }
        (id, Weapon { knows: file.knows, own_knows: file.own_knows, moves: file.moves, instead })
    }).collect()
});

/// A weapon made of another game's moves: for the game it is the one it runs `as`, with other animations for its taps and holds.
#[derive(Deserialize)]
pub struct Borrowed {
    pub id: u32,
    pub name: String,
    pub r#as: u32,
    pub set: String,
    /// What the hand holds at first. 0: what that weapon usually looks like.
    #[serde(default)]
    pub look: u32,
}

#[derive(Deserialize)]
struct BorrowedFile {
    weapons: Vec<Borrowed>,
}

static BORROWED: LazyLock<Vec<Borrowed>> = LazyLock::new(|| data::json::<BorrowedFile>("borrowed-weapons.json").weapons);

/// Those whose moves are on this computer.
pub fn borrowed() -> impl Iterator<Item = &'static Borrowed> {
    BORROWED.iter().filter(|one| crate::avatar::has_file(&format!("{}.UPK", one.set.split('.').next().unwrap_or(""))))
}

const STYLES: (&str, &str) = ("fighting_style", "(slot INTEGER PRIMARY KEY, weapon INTEGER NOT NULL)");

/// The borrowed weapon the hero fights with, if that is what it picked and it still holds the one it runs as.
pub fn style(store: &Store) -> Option<&'static Borrowed> {
    store.tables(&[STYLES]);
    let (id,) = store.one::<(i64,)>("SELECT weapon FROM fighting_style WHERE slot=?", [store.slot()])?;
    let held = store.choices()?.weapon;
    borrowed().find(|one| i64::from(one.id) == id && one.r#as == held)
}

/// The hero fights with a borrowed weapon from now on, or with none of them.
pub fn pick_style(store: &Store, id: Option<u32>) {
    store.tables(&[STYLES]);
    match id {
        Some(id) => store.run("INSERT OR REPLACE INTO fighting_style VALUES (?,?)", [store.slot(), i64::from(id)]),
        None => store.run("DELETE FROM fighting_style WHERE slot=?", [store.slot()]),
    };
}

/// The number of what the hero fights with: a borrowed weapon has one of its own.
pub fn number_of(store: &Store) -> u32 {
    style(store).map_or_else(|| store.choices().map_or(HAND_BLAST, |choices| choices.weapon), |one| one.id)
}

fn weapon(id: u32) -> &'static Weapon {
    WEAPONS.get(&id).or_else(|| WEAPONS.get(&HAND_BLAST)).expect("The download is incomplete: arms.json.gz has no weapons.")
}

/// The weapon of the selected hero.
pub fn of(store: &Store) -> &'static Weapon {
    weapon(number_of(store))
}

/// The weapon the hero had when the game learned the moves every hero is given.
pub fn first(store: &Store, conn: &mut Conn) -> &'static Weapon {
    weapon(*conn.first_weapon.get_or_insert_with(|| number_of(store)))
}

/// The animations somebody fights with, for the places of the pattern: melee and ranged ones, the short ones first. None:
/// it has none of its own, so it fights like the hero.
fn animations(guise: &Guise) -> Option<(Vec<u32>, Vec<u32>)> {
    guise.fights().then(|| guise.attacks())
}

/// Which animation each place of the pattern gets. Somebody without one sort uses the other for it.
fn animation(place: u32, melee: &[u32], ranged: &[u32]) -> u32 {
    let (melee, ranged) = (if melee.is_empty() { ranged } else { melee }, if ranged.is_empty() { melee } else { ranged });
    let long = |all: &[u32], back: u32| all[all.len() - 1 - back as usize % all.len()];
    if TAPS.contains(&place) {
        melee[place as usize % melee.len()]
    } else if HOLDS.contains(&place) {
        long(melee, place - HOLDS.start)
    } else if place < 11 {
        ranged[(place - 8) as usize % ranged.len()]
    } else {
        long(ranged, place - 11)
    }
}

/// What a hero knows of its weapon, or of the ways of whoever it plays as.
pub fn knows(store: &Store, conn: &mut Conn, guise: Option<&Guise>) -> Vec<u32> {
    if let Some(guise) = guise.filter(|guise| guise.own && animations(guise).is_some()) {
        return (0..MOVES).map(|place| SOMEBODY + guise.model as u32 * EACH + place).collect();
    }
    let _ = first(store, conn);
    let weapon = of(store);
    if conn.first_weapon == Some(number_of(store)) { weapon.knows.clone() } else { weapon.own_knows.clone() }
}

/// What a move does that belongs to the hero's weapon, or to whoever it plays as.
pub fn rule(store: &Store, guise: Option<&Guise>, ability: u32) -> Option<(&'static Move, Vec<f64>)> {
    if let (Some(guise), Some(place)) = (guise, ability.checked_sub(SOMEBODY).filter(|_| ability < SOMEBODY + (1 << 24))) {
        let (place, (melee, ranged)) = (place % EACH, animations(guise)?);
        let rule = weapon_of_somebody().moves.get(&(PATTERN + place))?;
        let lands = crate::cast::lands(animation(place, &melee, &ranged));
        return Some((rule, if lands.is_empty() { rule.lands.clone() } else { lands }));
    }
    of(store).moves.get(&ability).map(|rule| (rule, rule.lands.clone()))
}

/// The moves of the hero, or of whoever it plays as, that go no farther than that.
pub fn close(store: &Store, guise: Option<&Guise>, far: f64) -> Vec<u32> {
    let own = guise.filter(|guise| guise.own && animations(guise).is_some());
    let (weapon, from) = own.map_or((of(store), None), |guise| (weapon_of_somebody(), Some(SOMEBODY + guise.model as u32 * EACH)));
    weapon.moves.iter().filter(|(_, one)| one.reach <= far).filter_map(|(number, _)| from.map_or(Some(*number), |from| Some(from + number.checked_sub(PATTERN)?))).collect()
}

fn weapon_of_somebody() -> &'static Weapon {
    weapon(0)
}

/// The row of a move of whoever a hero plays as: the pattern's, with the character's animation and numbers.
fn made(ability: u32) -> Option<Vec<u8>> {
    let (model, place) = (ability.checked_sub(SOMEBODY)? / EACH, (ability - SOMEBODY) % EACH);
    let (melee, ranged) = animations(&crate::cast::guise(model as usize, 0, Some(true))?)?;
    let mut row = ROWS.get(&(PATTERN + place))?.clone();
    // What it costs and how far it goes, two texts and two sounds are before its animation.
    let mut r = crate::codec::Read::new(&row);
    r.raw(32)?;
    r.text()?;
    r.text()?;
    r.raw(8)?;
    let at = row.len() - r.rest.len();
    row[at..at + 4].copy_from_slice(&animation(place, &melee, &ranged).to_be_bytes());
    // Its own number, and those of the moves that can follow.
    for at in 0..row.len() - 3 {
        let number = u32::from_be_bytes([row[at], row[at + 1], row[at + 2], row[at + 3]]);
        if (PATTERN..PATTERN + MOVES).contains(&number) {
            row[at..at + 4].copy_from_slice(&(SOMEBODY + model * EACH + number - PATTERN).to_be_bytes());
        }
    }
    Some(row)
}

/// For checks: the row the game gets.
pub fn row(ability: u32) -> Option<Vec<u8>> {
    ROWS.get(&ability).cloned().or_else(|| made(ability)).or_else(|| crate::spells::row(ability))
}

/// The three animations in the row of an ability: how it begins, what goes on, how it ends. None: it is too short for that.
pub fn animations_in(row: &[u8]) -> Option<[u32; 3]> {
    // What it costs and how far it goes, two texts and two sounds are before them.
    let mut r = crate::codec::Read::new(row);
    r.raw(32)?;
    r.text()?;
    r.text()?;
    r.raw(8)?;
    Some([r.u32()?, r.u32()?, r.u32()?])
}

/// The animations of a move of the hero's weapon, or of whoever it plays as. The game shows its own hero's by itself; this is for
/// everybody else's.
pub fn swing(store: &Store, ability: u32) -> Option<[u32; 3]> {
    let weapon = of(store);
    // The numbers every hero's moves have mean those of its own weapon, which stand in the same order.
    let own = weapon.knows.iter().position(|number| *number == ability).and_then(|place| weapon.own_knows.get(place)).copied();
    animations_in(&row(own.unwrap_or(ability))?)
}

/// Answers for the moves among what the game asks that no recording has, and the questions that are left.
pub fn described(asked: Asked) -> (Vec<Vec<u8>>, Asked) {
    let (mut out, mut rest) = (Vec::new(), Asked::new());
    for (name, numbers) in asked {
        let (mut ours, mut others) = (Vec::new(), Vec::new());
        for &number in &numbers {
            match row(number) {
                Some(row) => ours.push(row),
                None => others.push(number),
            }
        }
        if !ours.is_empty() {
            let mut rows = Vec::new();
            crate::codec::Write::unsigned(&mut rows, ours.len() as u32);
            ours.iter().for_each(|row| rows.extend_from_slice(row));
            out.push(answer_with(name, ABILITIES, &rows));
        }
        if !others.is_empty() || numbers.is_empty() {
            rest.push((name, others));
        }
    }
    (out, rest)
}

impl Weapon {
    /// Puts this weapon's rows in the place of the recorded ones. A row has no length before it and nothing points into
    /// an answer, so one can simply take the place of another.
    pub fn dress(&self, answer: Vec<u8>) -> Vec<u8> {
        if self.instead.is_empty() || !answer.starts_with(&crate::lookup::ANSWER.to_be_bytes()) {
            return answer;
        }
        let (mut out, mut kept, mut at) = (Vec::new(), 0, 12);
        while at + 4 <= answer.len() {
            let number = u32::from_be_bytes([answer[at], answer[at + 1], answer[at + 2], answer[at + 3]]);
            match self.instead.get(&number).and_then(|rows| rows.iter().find(|row| answer[at..].starts_with(&row.0))) {
                Some((before, now)) => {
                    out.extend_from_slice(&answer[kept..at]);
                    out.extend_from_slice(now);
                    at += before.len();
                    kept = at;
                }
                None => at += 1,
            }
        }
        if kept == 0 {
            return answer;
        }
        out.extend_from_slice(&answer[kept..]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_swing_of_every_weapon_can_be_shown() {
        data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let mut all = 0;
        for (id, weapon) in WEAPONS.iter().filter(|weapon| *weapon.0 != 0) {
            assert_eq!(weapon.knows.len(), weapon.own_knows.len(), "weapon {id}");
            for own in &weapon.own_knows {
                assert!(row(*own).and_then(|row| animations_in(&row)).is_some(), "weapon {id}, move {own}");
                all += 1;
            }
        }
        println!("weapons: {all} moves of {} weapons can be shown to others", WEAPONS.len() - 1);
        assert_eq!(animations_in(&[0; 20]), None);
        // The moves every hero has besides: rolls, lunges, blocks.
        let lookup = crate::lookup::Lookup::load();
        let known: Vec<u32> = crate::avatar::STARTER_KNOWN.into_iter().filter(|ability| lookup.animations(*ability).is_some()).collect();
        println!("weapons: and {} of the {} moves every hero has: {known:?}", known.len(), crate::avatar::STARTER_KNOWN.len());
        assert!(!known.is_empty());
    }

    #[test]
    fn a_shield_has_its_own_moves_in_every_answer() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/arms.json.gz").is_file() {
            println!("arms: the world is not built (cargo run --release -p world -- bake server/world)");
            return;
        }
        data::set_folder(world);
        let shield = &WEAPONS[&1_479_215];
        // The game's eleven, the pattern for everybody else, and the borrowed ones.
        assert_eq!(WEAPONS.len(), 12 + BORROWED.len());
        assert!(shield.moves[&242_259].reach >= 6. && shield.moves[&519_868].reach >= 25. && shield.moves.len() == 2 * shield.knows.len());
        assert!(shield.own_knows.iter().all(|number| shield.moves.contains_key(number) && ROWS.contains_key(number) && !shield.knows.contains(number)));
        // The first swing of a shield connects a fifth of a second after the button.
        assert_eq!(shield.moves[&242_259].lands, [0.191]);
        // What the game asks as it starts: the basics of every hero. Every recorded row of a move is replaced.
        let lookup = crate::lookup::Lookup::load();
        let asked = vec![(1, crate::avatar::STARTER_KNOWN.to_vec())];
        let (before, ring) = (lookup.answer(&asked, None).unwrap(), b"Spinning Backhand");
        let has = |answers: &[Vec<u8>], words: &[u8]| answers.iter().any(|answer| answer.windows(words.len()).any(|some| some == words));
        assert!(has(&before, b"Leap Attack") && !has(&before, ring));
        let after: Vec<Vec<u8>> = before.into_iter().map(|answer| shield.dress(answer)).collect();
        assert!(has(&after, ring) && !has(&after, b"Leap Attack"));
        // The moves nobody recorded are answered here, and only those.
        let (own, rest) = described(vec![(7, vec![shield.own_knows[0], 5])]);
        assert_eq!((own.len(), rest), (1, vec![(7, vec![5])]));
        // Hand Blast is as it was recorded.
        assert!(WEAPONS[&HAND_BLAST].instead.is_empty() && WEAPONS[&HAND_BLAST].knows.len() == 13);
    }
}
