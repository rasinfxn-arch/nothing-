//! What the game is told about its own hero when something about it changed: health, power, supercharge, experience
//! and level, what it knows and what is on its bar. The rules change the player file; here it is compared with what
//! the game was last told, once a tick.
use crate::codec::Write;
use crate::cast::Guise;
use crate::conn::Conn;
use crate::powers::Power;
use crate::store::{note, Store};
use crate::wire::{self, S};
use crate::{arms, avatar, clock, skills, spells};
use std::collections::HashMap;

const LEARNED: u32 = 0x100e_00f5;
/// The player moved an ability on the bar, or took one off it.
pub const SAVE_BAR: u32 = 0x100e_0015;
/// Which of the hero's lists is the bar.
const BAR: i32 = 5;

wire! {
    pub struct Bar { list: S, places: Vec<u32> }
}

world! {
    /// "You learned ...": for each power set its number and (name, icon) of its abilities, in the order the sets are asked.
    static NOTICES: Vec<(u32, HashMap<String, (String, String)>)> = "baked/learned.json";
}

/// What the game was told when the hero came into sight.
pub fn sent(store: &Store, conn: &mut Conn) {
    let (health, power) = (store.vitals(), store.power());
    conn.health_sent = Some((health.current, health.maximum));
    conn.power_sent = Some((power.current, power.maximum));
    conn.supercharge_sent = Some(store.supercharge());
    conn.xp_sent = Some(store.rewards().xp);
    conn.known_sent = Some(store.learned());
    conn.tray_sent = Some(store.tray());
}

/// Health, supercharge, experience and level.
pub fn vitals(store: &Store, conn: &mut Conn) -> Vec<Vec<u8>> {
    let (key, mut out) = (avatar::key(&store.character(2)), Vec::new());
    let health = store.vitals();
    if conn.health_sent.is_some_and(|sent| sent != (health.current, health.maximum)) {
        out.push(avatar::change(key, 8, avatar::health(health)));
    }
    conn.health_sent = Some((health.current, health.maximum));
    let supercharge = store.supercharge();
    if conn.supercharge_sent.is_some_and(|sent| sent != supercharge) {
        out.push(avatar::change(key, 8, avatar::supercharge(supercharge.0, supercharge.1)));
    }
    conn.supercharge_sent = Some(supercharge);
    let xp = store.rewards().xp;
    if conn.xp_sent.is_some_and(|sent| sent != xp) {
        out.push(avatar::change(key, 24, avatar::experience(xp)));
        out.push(avatar::change(key, 46, avatar::level(store.character(2).level.0)));
        conn.xp_sent = Some(xp);
        eprintln!("    experience now {xp}");
    }
    out
}

/// The moves a hero has besides what it learned: those of its weapon, and those of the combos its abilities begin.
pub fn moves(store: &Store, conn: &mut Conn, guise: Option<&Guise>) -> Vec<u32> {
    let mut moves = arms::knows(store, conn, guise);
    moves.extend(spells::combos(store.learned().into_iter().chain(store.tray().into_iter().map(|place| place.1))));
    moves
}

/// The bar as the player arranged it. The game shows what it is told back, so that comes whatever it asked for.
pub fn save_bar(store: &Store, conn: &mut Conn, request: &[u8], guise: Option<&Guise>) -> Vec<Vec<u8>> {
    let known = avatar::known(&store.learned(), &moves(store, conn, guise));
    match wire::open::<Bar>(SAVE_BAR, request) {
        Some(bar) if bar.list.0 == BAR => {
            store.put_bar(store.slot(), bar.places.iter().enumerate().filter(|(_, ability)| known.contains(ability)).map(|(place, ability)| (place as i64, *ability)));
            note(store, clock::now(), &format!("the bar is now {:?}", store.tray()));
        }
        Some(bar) => note(store, clock::now(), &format!("a bar in list {}, which is not kept", bar.list.0)),
        None => note(store, clock::now(), "a bar that can't be read"),
    }
    abilities(store, conn, guise)
}

/// What the hero knows and has on its bar, after its weapon, its power or whose moves it has changed.
pub fn abilities(store: &Store, conn: &mut Conn, guise: Option<&Guise>) -> Vec<Vec<u8>> {
    let (record, learned, tray) = (store.character(2), store.learned(), store.tray());
    let (key, known) = (avatar::key(&record), avatar::known(&learned, &moves(store, conn, guise)));
    let mut out = vec![avatar::change(key, 9, avatar::knows(known.iter().copied().chain(tray.iter().map(|slot| slot.1)))), avatar::change(key, 32, avatar::loadout(&tray, &known))];
    if Power::named(record.power_name()) == Power::Rage {
        out.push(avatar::change(key, skills::PART, skills::part(&skills::ranks(store, store.slot()), &avatar::rage_traits(&learned))));
    }
    (conn.known_sent, conn.tray_sent) = (Some(learned), Some(tray));
    out
}

/// Power as it comes back, and what the hero learned or put on its bar.
pub fn powers(store: &Store, conn: &mut Conn, guise: Option<&Guise>) -> Vec<Vec<u8>> {
    let (key, mut out) = (avatar::key(&store.character(2)), Vec::new());
    let power = store.regenerate_power(clock::now());
    if conn.power_sent.is_some_and(|sent| sent != (power.current, power.maximum)) {
        out.push(avatar::change(key, 8, avatar::power(power)));
        conn.power_sent = Some((power.current, power.maximum));
    }
    let (learned, tray) = (store.learned(), store.tray());
    if let Some(before) = conn.known_sent.clone().filter(|before| *before != learned || conn.tray_sent.as_ref().is_some_and(|sent| *sent != tray)) {
        out.extend(abilities(store, conn, guise));
        let new: Vec<u32> = learned.iter().copied().filter(|ability| !before.contains(ability)).collect();
        out.extend(notice(&new));
    }
    conn.tray_sent = Some(tray);
    out
}

/// "You learned ...", from the first power set that knows one of these abilities.
fn notice(new: &[u32]) -> Option<Vec<u8>> {
    NOTICES.iter().find_map(|(power, abilities)| {
        let entries: Vec<&(String, String)> = new.iter().filter_map(|ability| abilities.get(&ability.to_string())).collect();
        if entries.is_empty() {
            return None;
        }
        let mut out = LEARNED.to_be_bytes().to_vec();
        out.unsigned(entries.len() as u32);
        for (name, icon) in entries {
            out.raw(&[0, 0]).signed(0x16).text(name.as_bytes()).raw(&[0]).text(icon.as_bytes());
        }
        out.extend_from_slice(&power.to_be_bytes());
        Some(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Read;
    use crate::interest::Change;
    use crate::lookup::Lookup;
    use std::path::Path;

    fn world() -> bool {
        let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        world.join("baked/spells.json").is_file()
    }

    fn part(messages: &[Vec<u8>], wanted: i32) -> Vec<u8> {
        messages.iter().map(|message| Change::read(&mut Read::new(&message[4..])).unwrap()).find(|change| change.part == wanted).unwrap().data
    }

    #[test]
    fn the_bar_stays_as_the_player_put_it() {
        if !world() {
            return;
        }
        let path = std::env::temp_dir().join(format!("bar-check-{}.sqlite3", std::process::id()));
        for power in ["Fire", "Rage", "Hope", "Ice", "Water"] {
            let store = Store::open(&path).unwrap();
            let mut record = store.character(2);
            record.labels[1] = crate::character::Label::new(power.as_bytes());
            store.save_character(&record);
            store.set_level(30).unwrap();
            store.new_powers(store.slot()).unwrap();
            let mut conn = Conn::new(1, 1, 0.);
            let learned = store.learned();
            let last = learned[learned.len() - 1];
            // The message as the game writes it: the bar's number, then eighteen places. One has something nobody knows.
            let mut places = vec![u32::MAX; 18];
            (places[0], places[2], places[5], places[4]) = (last, learned[1], learned[0], 77);
            let request = wire::message(SAVE_BAR, &Bar { list: S(BAR), places });
            assert_eq!(request[..4], [0x10, 0x0e, 0, 0x15]);
            let said = save_bar(&store, &mut conn, &request, None);
            let wanted = vec![(0, last), (2, learned[1]), (5, learned[0])];
            assert_eq!(store.tray(), wanted, "{power}");
            let told = part(&said, 32);
            assert!([last, learned[1], learned[0]].iter().all(|ability| told.windows(4).any(|four| four == ability.to_be_bytes())));
            drop(store);
            // The next login leaves it alone, with its empty places.
            let store = Store::open(&path).unwrap();
            store.sync_progression().unwrap();
            assert_eq!(store.tray(), wanted, "{power} after the next login");
        }
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    /// Every hero glides, and jumps a second time, with abilities the game asks about by their numbers.
    #[test]
    fn the_game_gets_an_answer_about_every_way_through_the_air() {
        if !world() {
            return;
        }
        let lookup = Lookup::load();
        let known = avatar::known(&[], &[]);
        for ability in [0x65e2a_u32, 0x65c7c, 0xff352, 0xff353, 0xff354] {
            assert!(known.contains(&ability) && lookup.knows(ability), "{ability}");
            let answers = lookup.answer(&vec![(9, vec![ability])], None).unwrap();
            assert!(answers.iter().any(|answer| answer.windows(4).any(|four| four == ability.to_be_bytes())), "{ability} is not described");
        }
    }

    /// With HEROES=players.sqlite3 (a copy): what becomes of somebody's own heroes at their next login.
    #[test]
    #[ignore]
    fn heroes_from_a_copy_can_play_on() {
        assert!(world());
        let store = Store::open(Path::new(&std::env::var("HEROES").unwrap())).unwrap();
        for (slot, record) in store.characters() {
            store.select(slot).unwrap();
            let before = (String::from_utf8_lossy(record.power_name()).into_owned(), store.tray().len());
            let mended = crate::creation::mend_power(&store);
            store.sync_progression().unwrap();
            let now = store.character(2);
            let bar: Vec<&str> = store.tray().iter().map(|one| crate::characters::ability_name(one.1).unwrap_or("?")).collect();
            println!("hero {slot}: level {}, {} with {} on the bar -> {}, mended {mended}, bar {bar:?}, health {}", now.level.0, before.0, before.1, String::from_utf8_lossy(now.power_name()), store.vitals().maximum);
            assert!(!Power::named(now.power_name()).first_bar().is_empty() && !bar.is_empty());
            let mut conn = Conn::new(1, 1, 0.);
            assert!(!abilities(&store, &mut conn, None).is_empty());
        }
    }
}
