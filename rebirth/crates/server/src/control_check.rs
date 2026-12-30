//! Knocking down and pulling, played through as in the game: a real cast on the game server's side, then the area's
//! server moving the real people of Grodd's Lab ten times a second. Needs the built world (`dcuo-world bake`).
#![cfg(test)]
use crate::ability::{Activate, ACTIVATE};
use crate::combat::Combat;
use crate::conn::Conn;
use crate::replay::WORLD_CLOCK;
use crate::store::{Location, Store};
use crate::wire::{self, Key, S};
use crate::world_dist::flat;
use crate::world_push::{Push, Seen};
use crate::{clock, data, game, roster, spells, world_script};
use std::path::Path;
use std::rc::Rc;

const LAB: u16 = 20902;
const FLASHPOINT: u32 = 475657;
const ENGULF: u32 = 5028441;

struct Lab {
    store: Rc<Store>,
    push: Push,
    combat: Combat,
    conn: Conn,
    seen: Seen,
    hero: [f64; 3],
    now: f64,
}

impl Lab {
    fn at(&self, ordinal: i64) -> [f64; 3] {
        self.push.script.rows(&self.store).into_iter().find(|row| row.ordinal == ordinal).expect("somebody of the lab").at
    }

    fn gap(&self, ordinal: i64) -> f64 {
        flat(self.at(ordinal), self.hero)
    }

    fn put(&self, ordinal: i64, away: f64) {
        self.push.script.set(&self.store, ordinal, [self.hero[0] + away, self.hero[1], self.hero[2]], world_script::ALIVE, 0.);
    }

    /// So many looks of the area's server, a tenth of a second each.
    fn play(&mut self, looks: usize) {
        for _ in 0..looks {
            self.now += 0.1;
            clock::fix(self.now, 7);
            let actors = roster::scripted(&self.store, &self.push.script, &[]);
            self.combat.land(&actors, self.now);
            self.push.tick(&self.conn, &mut self.seen);
        }
    }

    fn cast(&mut self, ability: u32, target: u64) {
        self.store.fill_pools(self.store.slot(), 1);
        let request = Activate { ability, target: Key(target), u32x3_b0: [0; 3], vector: [0; 3], u32x3_d0: [0; 3], u32_e0: 0, frame: S(0), i32_e8: S(0) };
        let actors = roster::scripted(&self.store, &self.push.script, &[]);
        assert!(self.combat.activate(&self.conn, &wire::message(ACTIVATE, &request), &actors).is_some(), "not taken for a Fire ability");
        assert!(self.store.ready_at(ability) > self.now, "the cast was refused");
        // Nothing happens before the animation gets there.
        self.play((spells::lands(ability) * 10.).ceil() as usize);
    }
}

#[test]
fn enemies_are_thrown_and_pulled_and_bosses_are_not() {
    let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
    if !world.join("baked/areas.json").is_file() {
        println!("control check: the world is not built (cargo run --release -p world -- bake server/world)");
        return;
    }
    data::set_folder(world);
    let path = std::env::temp_dir().join(format!("control-check-{}.sqlite3", std::process::id()));
    let now = 1_000_000.;
    clock::fix(now, 7);
    let store = Rc::new(Store::open(&path).expect("a player file"));
    store.character(2);
    store.set_tray(store.slot(), &[FLASHPOINT, ENGULF]);

    let mut file = world_script::area(LAB);
    let script = file.script.take().expect("the people of the lab");
    let of = |boss: bool| script.people.iter().find(|person| person.hostile() && (person.maximum >= 1000) == boss).map(|person| (person.ordinal, person.key, person.spawn, person.maximum)).expect("one of them");
    let ((small, key, spawn, full), (boss, ..)) = (of(false), of(true));
    let hero = spawn.map(|v| f64::from(v as f32));
    store.save_location(&Location { map: file.map.clone().into_bytes(), at: hero.map(|v| (v as f32).to_bits()), facing: [1f32.to_bits(), 0, 0] });
    script.ensure(&store);
    script.person(small).into_iter().chain(script.person(boss)).for_each(|person| script.add(&store, person));

    let mut combat = Combat::new(store.clone());
    combat.maps.push(file.map.into_bytes());
    let mut conn = Conn::new(game::PORT, 1, now);
    conn.served.insert(WORLD_CLOCK, 1);
    conn.anchor = Some((0, now, 0));
    let mut lab = Lab { push: Push::new(store.clone(), script, Vec::new(), false), store, combat, conn, seen: Seen::default(), hero, now };

    // Both stand by the hero and fight.
    lab.put(small, 2.2);
    lab.put(boss, 2.4);
    lab.play(25);
    assert!(lab.seen.hit.contains_key(&small) && lab.seen.hit.contains_key(&boss), "nobody fights");

    // Flashpoint: the small one slides away, lies there and hits nobody. The boss stays and goes on.
    let before = lab.gap(small);
    lab.cast(FLASHPOINT, 0);
    let last_hit = lab.seen.hit[&small];
    lab.play(5);
    let lies = lab.at(small);
    println!("Flashpoint: {before:.1} m -> {:.1} m, the boss at {:.1} m", lab.gap(small), lab.gap(boss));
    assert!(lab.gap(small) > before + 2.);
    lab.play(9);
    assert_eq!((lab.at(small), lab.seen.hit[&small]), (lies, last_hit), "it got up too early");
    assert!(lab.gap(boss) < 3., "the boss was thrown");
    // Then it comes back and hits again.
    lab.play(40);
    assert!(lab.gap(small) < 3. && lab.seen.hit[&small] > last_hit, "it never came back");

    // Engulf from 20 metres: beside the hero in a second. Walking takes more than three.
    lab.put(small, 20.);
    lab.put(boss, 20.);
    // Flashpoint leaves it nearly beaten, and whoever Engulf beats is not pulled any more: full health again.
    lab.store.set_actor_health(small, full, full);
    lab.cast(ENGULF, key);
    let boss_walked_to = lab.gap(boss);
    lab.play(11);
    println!("Engulf: 20 m -> {:.1} m in 1.1 s, the boss at {:.1} m", lab.gap(small), lab.gap(boss));
    assert!(lab.gap(small) < 2.6);
    assert!(lab.gap(boss) > boss_walked_to - 8., "the boss was pulled");

    // Nothing of it is left behind once it is over.
    lab.play(20);
    lab.combat.ticks(&[]);
    let left = lab.store.rows::<(String,)>("SELECT kind FROM rage_status WHERE kind IN ('pulled','knocked')", ());
    assert!(left.is_empty(), "{left:?}");

    drop(lab);
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", path.display()));
    }
}
