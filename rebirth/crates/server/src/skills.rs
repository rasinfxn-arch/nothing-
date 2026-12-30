//! The skill trees: the masteries of each weapon, the stats, and the iconic powers. The game has the trees; what it is told
//! is how many points there are, what was bought, and what can be. There are always more points than anybody can spend.
//!
//! Every move of a weapon's mastery is there without it, so buying one only lights it up. A stat makes the hero better at
//! something, and an iconic power is one more ability for the bar (`skills.json`, made by `tools/skills.py`, has both).
use crate::character::Label;
use crate::codec::Read;
use crate::fields::{self, Fields};
use crate::store::{note, Store};
use crate::wire::{self, Wire, S};
use crate::{avatar, clock};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const BUY: u32 = 0x100e_0161;
const BOUGHT: u32 = 0x100e_0162;
pub const POINTS: u32 = 999;
/// The game's word for a skill in its lists.
const SKILL: u16 = 49;
/// The part of a hero its skills are in.
pub const PART: i32 = 28;

wire! {
    /// A skill of a hero: how many points are in it, why it can't be bought, and whether it was, can be, and counts.
    pub struct Skill { key: u64, kind: u16, id: u32, rank: i32, u32_12: u32, reasons: Vec<(u32, Vec<Label>)>, bought: u8, free: u8, counts: u8 }
    /// Which of the hero's sets of skills, and so many points for each of these.
    pub struct Buy { set: S, wanted: Vec<(u32, u32)> }
}

#[derive(Deserialize)]
struct Line {
    id: u32,
    name: String,
    page: String,
    /// So many points go into it.
    most: i32,
    /// What a stat makes better, and by how many percent for each point.
    #[serde(default)]
    does: String,
    #[serde(default)]
    percent: f64,
    /// The ability an iconic power is.
    #[serde(default)]
    teaches: u32,
}

world! {
    static LINES: Vec<Line> = "skills.json";
}

/// The points in each skill that has any.
pub type Ranks = BTreeMap<u32, i32>;

pub fn ranks(store: &Store, slot: i64) -> Ranks {
    store.rows::<(u32, i32)>("SELECT skill,rank FROM skill WHERE slot=?", [slot]).into_iter().collect()
}

/// The abilities the hero bought.
pub fn taught(store: &Store) -> Vec<u32> {
    let ranks = ranks(store, store.slot());
    LINES.iter().filter(|line| line.teaches != 0 && ranks.contains_key(&line.id)).map(|line| line.teaches).collect()
}

/// How much better the hero's points make it at something: 0.1 is ten percent.
pub fn bonus(store: &Store, slot: i64, what: &str) -> f64 {
    let ranks = ranks(store, slot);
    let both = matches!(what, "weapon" | "power");
    LINES.iter().filter(|line| line.does == what || both && line.does == "both").filter_map(|line| Some(f64::from(*ranks.get(&line.id)?) * line.percent / 100.)).sum()
}

fn skill(id: u32, rank: i32) -> Skill {
    Skill { key: u64::from(id), kind: SKILL, id, rank, u32_12: 0, reasons: Vec::new(), bought: u8::from(rank > 0), free: 1, counts: 1 }
}

/// The skills the game lists for every hero, as they were recorded.
static EVERYBODYS: LazyLock<Vec<Skill>> = LazyLock::new(|| {
    let recorded = avatar::everybodys(PART);
    let mut r = Read::new(&recorded);
    let count = r.u16().unwrap_or(0);
    (0..count).map_while(|_| Skill::take(&mut r)).collect()
});

/// The part of the hero with its points and its skills. `own`: (skill, has it) for a power whose skills are this server's.
pub fn part(ranks: &Ranks, own: &[(u32, bool)]) -> Vec<u8> {
    let ours: BTreeMap<u32, i32> = LINES.iter().map(|line| (line.id, ranks.get(&line.id).copied().unwrap_or(0))).collect();
    let mut all: Vec<Vec<u8>> = EVERYBODYS.iter().filter(|one| !ours.contains_key(&one.id)).map(Wire::bytes).collect();
    all.extend(ours.iter().map(|(id, rank)| skill(*id, *rank).bytes()));
    all.extend(own.iter().map(|(id, has)| Skill { free: 0, bought: 0, ..skill(*id, i32::from(*has)) }.bytes()));
    let mut list = (all.len() as u16).to_be_bytes().to_vec();
    all.iter().for_each(|one| list.extend(one));
    let spent: i32 = ranks.values().sum();
    let row = |second: u32| fields::numbers([0, second, 0, 0, 0, 0, 0, 0]);
    // What is left to spend, what came as a present, and what was ever given.
    Fields::new().all(2, 0, &row(POINTS)).all(3, 0, &row(0)).all(4, 0, &row(POINTS + spent.max(0) as u32)).all(5, 0, &list).done()
}

/// Points go into skills. Answers for the game: that it worked, and what changed. None: there is no such skill to buy.
pub fn buy(store: &Store, request: &[u8]) -> Option<Vec<Vec<u8>>> {
    // The game leaves out which set when there is only one; the recorded purchase named it.
    let wanted = match wire::open::<Buy>(BUY, request) {
        Some(bought) => bought.wanted,
        None => wire::open::<Vec<(u32, u32)>>(BUY, request)?,
    };
    let slot = store.slot();
    let before = ranks(store, slot);
    let mut now = before.clone();
    for (id, points) in &wanted {
        let Some(line) = LINES.iter().find(|line| line.id == *id) else {
            note(store, clock::now(), &format!("nobody knows the skill {id}"));
            return None;
        };
        if line.name.starts_with("Focus: ") {
            // Of these there is only ever one.
            now.retain(|id, _| !LINES.iter().any(|other| other.id == *id && other.name.starts_with("Focus: ")));
        }
        let rank = (now.get(id).copied().unwrap_or(0) + (*points).clamp(1, 1000) as i32).min(line.most);
        now.insert(*id, rank);
        note(store, clock::now(), &format!("{} of {} is now {rank}", line.name, line.page));
    }
    keep(store, slot, &now);
    let changed: Vec<Vec<u8>> = LINES.iter().filter(|line| before.get(&line.id) != now.get(&line.id)).map(|line| skill(line.id, now.get(&line.id).copied().unwrap_or(0)).bytes()).collect();
    let changes: Vec<(u8, &[u8])> = changed.iter().map(|one| (3, &one[..])).collect();
    let mut answers = vec![[&BOUGHT.to_be_bytes()[..], &[1]].concat()];
    if !changes.is_empty() {
        answers.push(avatar::change(avatar::key(&store.character(2)), PART, Fields::new().raw(5, &fields::changes(0, &changes)).done()));
    }
    Some(answers)
}

fn keep(store: &Store, slot: i64, ranks: &Ranks) {
    let _ = store.all(|| {
        store.run("DELETE FROM skill WHERE slot=?", [slot]);
        for (id, rank) in ranks {
            store.run("INSERT INTO skill VALUES (?,?,?)", rusqlite::params![slot, id, rank]);
        }
        store.resize_pools(slot);
        Ok(())
    });
}

/// How many lines of the trees have points, of how many.
pub fn count(store: &Store) -> (usize, usize) {
    (ranks(store, store.slot()).len(), LINES.len())
}

/// Takes every point back.
pub fn reset(store: &Store) {
    let taught = taught(store);
    keep(store, store.slot(), &Ranks::new());
    for ability in taught {
        store.run("DELETE FROM tray WHERE slot=? AND ability=?", rusqlite::params![store.slot(), ability]);
    }
}

/// The tree that came to the list after heroes had been given everything in it.
const LATER: &str = "Flight";

/// Every hero has all of it from its first login on, and what is new in the list from the next one. Whoever takes the
/// points back afterwards keeps it that way.
pub fn give(store: &Store) {
    store.tables(&[("skill_given", "(slot INTEGER PRIMARY KEY)"), ("skill_offered", "(slot INTEGER, skill INTEGER, PRIMARY KEY (slot, skill))")]);
    let slot = store.slot();
    let had: Vec<u32> = store.rows::<(u32,)>("SELECT skill FROM skill_offered WHERE slot=?", [slot]).into_iter().map(|row| row.0).collect();
    let before = had.is_empty() && store.one::<(i64,)>("SELECT slot FROM skill_given WHERE slot=?", [slot]).is_some();
    let new: Vec<&Line> = LINES.iter().filter(|line| if before { line.page == LATER } else { !had.contains(&line.id) }).collect();
    if new.is_empty() {
        return;
    }
    let (mut now, all) = (ranks(store, slot), everything());
    now.extend(new.iter().filter_map(|line| Some((line.id, *all.get(&line.id)?))));
    keep(store, slot, &now);
    let _ = store.all(|| {
        for line in LINES.iter() {
            store.run("INSERT OR IGNORE INTO skill_offered VALUES (?,?)", rusqlite::params![slot, line.id]);
        }
        store.run("INSERT OR IGNORE INTO skill_given VALUES (?)", [slot]);
        Ok(())
    });
    note(store, clock::now(), &format!("{} skills were given", new.len()));
}

/// All there is to buy: every mastery, every iconic power, every way to fly, and every stat as far as it goes.
fn everything() -> Ranks {
    let mut focus = false;
    LINES.iter().filter(|line| !line.name.starts_with("Focus: ") || !std::mem::replace(&mut focus, true)).map(|line| (line.id, line.most)).collect()
}

/// Buys all there is to buy.
pub fn buy_everything(store: &Store) {
    keep(store, store.slot(), &everything());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interest::Change;

    #[test]
    fn points_buy_skills_and_never_run_out() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world);
        let path = std::env::temp_dir().join(format!("skills-check-{}.sqlite3", std::process::id()));
        let store = Store::open(&path).unwrap();
        store.character(2);
        store.set_level(30).unwrap();
        // All the skills of the recorded hero were read, to the last byte.
        let recorded = avatar::everybodys(PART);
        let again: Vec<u8> = EVERYBODYS.iter().flat_map(Wire::bytes).collect();
        assert_eq!([&recorded[..2], &again].concat(), recorded, "{} skills", EVERYBODYS.len());

        // The purchase that was recorded: Meteor Blast, with the official answer.
        let request = crate::data::hex("100e0161111100097b0600000001");
        let answers = buy(&store, &request).unwrap();
        assert_eq!(answers[0], [0x10, 0x0e, 0x01, 0x62, 1]);
        let change = Change::read(&mut Read::new(&answers[1][4..])).unwrap();
        assert_eq!((change.part, &change.data[..]), (PART, &crate::data::hex("0105000100000000001b030000000000097b06003100097b06000000010000000010010101")[..]));
        assert_eq!(ranks(&store, store.slot()), [(621_318, 1)].into());
        buy(&store, &request).unwrap();
        assert_eq!(ranks(&store, store.slot()), [(621_318, 1)].into(), "more points than it takes");
        // What the game itself sent on 2026-12-29, without the set: Black Hand Corruption, and 20 points into a stat.
        reset(&store);
        for (request, skill, rank) in [("100e0161110087d4b100000001", 8_901_809, 1), ("100e016111004e230a00000014", 5_120_778, 20)] {
            assert_eq!(buy(&store, &crate::data::hex(request)).expect("the game's own purchase").len(), 2);
            assert_eq!(ranks(&store, store.slot()).get(&skill), Some(&rank));
        }
        reset(&store);
        // Everything is there once, and stays away when it was taken back.
        give(&store);
        assert_eq!(taught(&store).len(), 27);
        reset(&store);
        give(&store);
        assert!(taught(&store).is_empty());
        // The user's hero had been given everything before the tree of flying was in the list: it gets that, once.
        store.run("DELETE FROM skill_offered", ());
        give(&store);
        let flying = || LINES.iter().filter(|line| line.page == LATER).filter(|line| ranks(&store, store.slot()).contains_key(&line.id)).count();
        assert!(flying() == 15 && taught(&store).is_empty(), "{}", flying());
        assert!(LINES.iter().any(|line| line.name == "Supersonic" && line.id == 625_545));
        reset(&store);
        give(&store);
        assert_eq!(flying(), 0);
        // A stat makes a difference, an iconic power is learned, and of the three ways to focus there is one.
        let line = |name: &str| LINES.iter().find(|line| line.name == name).unwrap();
        let get = |name: &str, points: u32| buy(&store, &wire::message(BUY, &Buy { set: S(1), wanted: vec![(line(name).id, points)] })).unwrap();
        let health = store.vitals().maximum;
        get("Health", 100);
        assert!((bonus(&store, store.slot(), "health") - 0.2).abs() < 1e-9 && store.vitals().maximum == crate::numbers::round(health as f64 * 1.2));
        get("Focus: Weapons Expert", 1);
        get("Focus: Superpowered", 1);
        assert_eq!((bonus(&store, store.slot(), "weapon"), bonus(&store, store.slot(), "power")), (0., 0.15));
        assert!(taught(&store).is_empty());
        get("Heat Vision", 1);
        assert_eq!(taught(&store), [line("Heat Vision").teaches]);
        assert!(store.learned().contains(&line("Heat Vision").teaches) && crate::spells::spell(line("Heat Vision").teaches).is_some());
        assert!(LINES.iter().filter(|line| line.page == "Iconic Powers").all(|line| crate::spells::spell(line.teaches).is_some_and(|spell| spell.name == line.name)));
        assert!(buy(&store, &wire::message(BUY, &Buy { set: S(1), wanted: vec![(5, 1)] })).is_none());
        reset(&store);
        assert!(ranks(&store, store.slot()).is_empty() && store.vitals().maximum == health);
        buy_everything(&store);
        assert_eq!(taught(&store).len(), 27);
        println!("skills: {} can be bought, {} in the game's list", LINES.len(), EVERYBODYS.len());
        drop(store);
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
