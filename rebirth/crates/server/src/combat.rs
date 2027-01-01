//! Fights, on the game server's side: the hero uses a power or its weapon, and the player file learns what that did.
//! Which rules apply is decided by the hero's power, every time, because the player can pick another hero while the
//! server runs. Nothing is answered here: the area's server reads the hits and casts from the player file and shows
//! them, and the game server's own tick tells the game about health, power and experience.
use crate::ability::{Activate, ACTIVATE};
use crate::cast::Guise;
use crate::conn::Conn;
use crate::hits::{Blow, Everybody, When};
use crate::hope::Hope;
use crate::powers::Power;
use crate::scene::Actor;
use crate::store::{note, Location, Store};
use crate::{arms, clock, fire, ice, numbers, rage, skills, spells, wire};
use std::rc::Rc;

/// Brainiac's ship, where a new hero learns to fight.
pub const SHIP: &[u8] = b"PLAYROOMS/MPYR0334/MPYR0334";
/// Metres around the one it is aimed at in which a wide move hits others too.
const WIDE: f64 = 5.;
/// The hero and its enemies have moved a little since the button was pressed.
const LEEWAY: f64 = 1.;
/// The pile in front of the ship's first door: the three pieces that count, and how near a swing has to be.
const DEBRIS: [[f64; 3]; 3] = [[-42.90, -109.44, 48.76], [-40.60, -109.56, 48.76], [-38.89, -109.51, 48.76]];
const DEBRIS_REACH: f64 = 2.65;
/// Things that can be broken are numbered from here on the ship; below are people.
const FIRST_PROP: i64 = 5000;

pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum::<f64>().sqrt()
}

/// The first of the nearest.
pub fn nearest<'a>(among: &[&'a Actor], from: [f64; 3]) -> Option<&'a Actor> {
    among.iter().copied().min_by(|a, b| distance(from, a.position).total_cmp(&distance(from, b.position)))
}

/// Within sixty degrees of where somebody at `here` looks.
pub fn in_front(here: [f64; 3], facing: [f64; 3], at: [f64; 3]) -> bool {
    let along: f64 = (0..3).map(|i| (at[i] - here[i]) * facing[i]).sum();
    along >= 0.5 * distance(here, at) * distance(facing, [0.; 3])
}

/// An enemy, not a thing that can be broken.
pub fn foe(actor: &Actor) -> bool {
    actor.ordinal < FIRST_PROP
}

/// What every rule of a fight asks about: the hero's place, and who is there to be fought.
pub struct Fight<'a> {
    pub store: &'a Store,
    pub actors: &'a [Actor],
    /// Experience for each one that goes down.
    pub xp: i64,
    pub location: Option<Location>,
    /// The hero is on a map with fights.
    pub fighting_map: bool,
    /// The ability a combo can go on from.
    pub last: Option<u32>,
}

impl<'a> Fight<'a> {
    fn new(store: &'a Store, actors: &'a [Actor], maps: &[Vec<u8>], xp: i64) -> Self {
        let location = store.location();
        let fighting_map = location.as_ref().is_some_and(|location| maps.contains(&location.map));
        Self { store, actors, xp, location, fighting_map, last: None }
    }

    /// Where the hero stands, wherever that is.
    pub fn at(&self) -> Option<[f64; 3]> {
        self.location.as_ref().map(|location| location.at.map(|bits| f64::from(f32::from_bits(bits))))
    }

    /// Where the hero stands, if there are fights on that map.
    pub fn place(&self) -> Option<[f64; 3]> {
        self.at().filter(|_| self.fighting_map)
    }

    pub fn facing(&self) -> [f64; 3] {
        self.location.as_ref().map_or([0.; 3], |location| location.facing.map(|bits| f64::from(f32::from_bits(bits))))
    }

    /// On the ship nobody fights before the first door is open. Everywhere else there is no such wait.
    pub fn ready(&self) -> bool {
        self.location.as_ref().is_some_and(|location| location.map != SHIP) || self.store.stage() >= 3
    }

    /// Who is here to be fought: nobody on a map without fights.
    pub fn here(&self) -> &'a [Actor] {
        if self.fighting_map { self.actors } else { &[] }
    }

    pub fn alive(&self, actor: &Actor) -> bool {
        self.store.actor_health(actor.ordinal, actor.maximum).current > 0
    }

    pub fn living(&self) -> Vec<&'a Actor> {
        self.actors.iter().filter(|actor| self.alive(actor)).collect()
    }

    pub fn everybody(&self) -> Everybody {
        self.actors.iter().map(|actor| (actor.ordinal, actor.maximum)).collect()
    }

    pub fn on_bar(&self, ability: u32) -> bool {
        self.store.tray().iter().any(|place| place.1 == ability)
    }

    /// A move of the hero's weapon. On the ship it first clears the door, later it hits whoever is aimed at, or else the
    /// nearest one the hero looks at. Anything that is no move of its weapon does nothing.
    ///
    /// A move whose animation connects several times comes here each time, with its share of the damage.
    fn swing(&self, request: &Activate, guise: Option<&Guise>, part: usize, parts: usize) {
        let store = self.store;
        let now = clock::now();
        let Some((with, _)) = arms::rule(store, guise, request.ability) else {
            note(store, now, &format!("ability {} is no move of this hero's", request.ability));
            return;
        };
        if store.vitals().current == 0 {
            return;
        }
        let (stage, on_ship) = (store.stage(), self.location.as_ref().is_some_and(|location| location.map == SHIP));
        if let (true, 2, Some(here)) = (on_ship, stage, self.at()) {
            store.hit_debris(DEBRIS.iter().enumerate().filter(|(_, piece)| distance(here, **piece) <= DEBRIS_REACH).fold(0, |pieces, (piece, _)| pieces | 1 << piece));
            return;
        }
        if on_ship && stage < 3 {
            return;
        }
        let Some(here) = self.place() else { return };
        let near: Vec<&Actor> = self.living().into_iter().filter(|actor| distance(here, actor.position) <= with.reach + LEEWAY + crate::duel::reaches()).collect();
        let ahead: Vec<&Actor> = near.iter().copied().filter(|actor| in_front(here, self.facing(), actor.position)).collect();
        let aimed = near.iter().copied().find(|actor| actor.key == request.target.0);
        // Up in the air it is the one it stays close to.
        let duel = crate::duel::with().and_then(|whom| near.iter().copied().find(|actor| actor.ordinal == whom));
        let Some(main) = aimed.or(duel).or_else(|| nearest(&ahead, here)).or_else(|| nearest(&near, here)) else {
            let nearest = self.living().iter().map(|actor| distance(here, actor.position)).min_by(f64::total_cmp).map_or("nobody is here".into(), |far| format!("the nearest is {far:.0} m away"));
            note(store, now, &format!("{} ({}) reached nobody within {} m, {nearest}", with.name, request.ability, with.reach));
            return;
        };
        let mut hit: Vec<&Actor> = near.iter().copied().filter(|actor| actor.key != main.key && distance(main.position, actor.position) <= WIDE).collect();
        hit.sort_by(|a, b| distance(main.position, a.position).total_cmp(&distance(main.position, b.position)));
        hit.insert(0, main);
        hit.truncate(with.targets.max(1));
        let damage = fire::weapon_damage(store, with.damage(store.character(2).level.0), now);
        let better = 1. + skills::bonus(store, store.slot(), "weapon");
        let damage = numbers::round(damage as f64 * better * numbers::share(hit.len()) / parts as f64).max(1);
        let hits: Vec<(i64, i64)> = hit.iter().map(|actor| (actor.ordinal, damage)).collect();
        if store.hits(&Blow::plain(&hits, &self.everybody(), self.xp, now)) {
            if part == 0 {
                store.gain_supercharge(store.slot(), with.supercharge);
            }
        }
        note(store, now, &format!("{} ({}) hit {} for {damage}", with.name, request.ability, hits.len()));
    }
}

pub struct Combat {
    store: Rc<Store>,
    /// The maps with fights. The ship is one; every scene that has enemies adds its own.
    pub maps: Vec<Vec<u8>>,
    /// Experience for each enemy that goes down. The ship's story gives its own, smaller one.
    pub xp: i64,
    /// Who the hero plays as.
    pub guise: Option<Guise>,
    hope: Hope,
    /// Hits on their way: when they land, the move, which of its hits, and how many it has.
    swings: Vec<(f64, Activate, usize, usize)>,
    /// The same for abilities: when, whose rules, the button, and which of its hits.
    late: Vec<(f64, Late, Activate, usize)>,
    /// The last ability, and until when a combo can go on from it.
    pub last: Option<(u32, f64)>,
}

#[derive(Clone, Copy)]
enum Late {
    Rage,
    Fire,
    Ice,
    Spell(&'static spells::Spell),
    /// The hero goes on with the ability that plays the next part of its move.
    Goes(u32),
}

impl Combat {
    pub fn new(store: Rc<Store>) -> Self {
        Self { store, maps: vec![SHIP.to_vec()], xp: 250, guise: None, hope: Hope::default(), swings: Vec::new(), late: Vec::new(), last: None }
    }

    fn power(&self) -> Power {
        Power::named(self.store.character(2).power_name())
    }

    /// The game says the hero uses an ability. `Some`: it was one of its power's, and there is nothing to answer.
    /// `None`: it was not, and what the recording answered stands; a weapon move has still done its damage.
    pub fn activate(&mut self, conn: &Conn, request: &[u8], actors: &[Actor]) -> Option<Vec<Vec<u8>>> {
        let Some(request) = wire::open::<Activate>(ACTIVATE, request) else {
            eprintln!("combat: an ability request that can't be read");
            return None;
        };
        // Speed Force and Supersonic: whether the game asks for them at all is worth knowing.
        if [3928, 3929].contains(&request.ability) {
            crate::store::note(&self.store, clock::now(), &format!("movement boost {}", request.ability));
        }
        crate::roles::pressed(request.ability);
        // First the button. What it does comes when its animation gets there.
        let (now, ability, press) = (clock::now(), request.ability, When::Press);
        let fight = Fight { last: self.last.filter(|last| now <= last.1).map(|last| last.0), ..Fight::new(&self.store, actors, &self.maps, self.xp) };
        let done = match self.power() {
            Power::Rage => rage::cast(&fight, &request, press).map(|done| (done, Late::Rage, vec![spells::lands(ability)])),
            Power::Fire => fire::cast(&fight, &request, press).map(|done| (done, Late::Fire, vec![spells::lands(ability)])),
            Power::Ice => ice::cast(&fight, &request, press).map(|done| (done, Late::Ice, vec![spells::lands(ability)])),
            Power::Hope if self.hope.cast(&fight, conn.id, &request) => return Some(Vec::new()),
            _ => None,
        };
        let done = done.or_else(|| spells::press(&fight, &request).map(|(spell, done)| (done, Late::Spell(spell), spell.lands.clone())));
        if let Some((done, late, lands)) = done {
            if done {
                // What the layer draws by itself needs no shots as well (`looks`).
                if !matches!(late, Late::Spell(spell) if !spell.look.is_empty()) {
                    crate::shots::cast(&fight, ability, request.target.0, &lands);
                }
                crate::bosses::forms::aims(request.target.0);
                self.lets_go();
                if let Late::Spell(spell) = late {
                    self.late.extend(spell.goes_on.iter().map(|(at, ability)| (now + at, Late::Goes(*ability), request.clone(), 0)));
                }
                self.last = Some((ability, now + lands.last().copied().unwrap_or(0.) + spells::COMBO));
                self.late.extend(lands.iter().enumerate().map(|(part, at)| (now + at, late, request.clone(), part)));
            }
            return Some(Vec::new());
        }
        self.lets_go();
        let lands = arms::rule(&self.store, self.guise.as_ref(), request.ability).map_or(vec![0.], |rule| rule.1);
        for (part, at) in lands.iter().enumerate() {
            self.swings.push((now + at, request.clone(), part, lands.len()));
        }
        None
    }

    /// Whoever does something else doesn't go on with what it did, and lets go of a beam.
    fn lets_go(&mut self) {
        self.late.retain(|late| !matches!(late.1, Late::Goes(_)) && !matches!(late.1, Late::Spell(spell) if spell.look == "beam"));
    }

    /// The swings that have landed by now, in the order they do.
    pub fn land(&mut self, actors: &[Actor], now: f64) {
        let mut there = Vec::new();
        self.late.retain(|late| {
            if late.0 <= now {
                there.push(late.clone());
            }
            late.0 > now
        });
        there.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, late, request, part) in there {
            let fight = Fight::new(&self.store, actors, &self.maps, self.xp);
            match late {
                Late::Rage => drop(rage::cast(&fight, &request, When::Land)),
                Late::Fire => drop(fire::cast(&fight, &request, When::Land)),
                Late::Ice => drop(ice::cast(&fight, &request, When::Land)),
                Late::Spell(spell) => spells::land(&fight, spell, &request, part),
                Late::Goes(ability) => spells::goes_on(&fight, &request, ability),
            }
        }
        let mut landed: Vec<_> = Vec::new();
        self.swings.retain(|swing| {
            let there = swing.0 <= now;
            if there {
                landed.push(swing.clone());
            }
            !there
        });
        landed.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, request, part, parts) in landed {
            Fight::new(&self.store, actors, &self.maps, self.xp).swing(&request, self.guise.as_ref(), part, parts);
        }
    }

    /// Every tick, first of all and on every map: Hope's hits that were still in the air, and its combo button that
    /// was pressed early.
    pub fn flush(&mut self, conn: &Conn, actors: &[Actor]) {
        self.land(actors, clock::now());
        if self.power() != Power::Hope {
            return;
        }
        let fight = Fight::new(&self.store, actors, &self.maps, self.xp);
        if let Some(swing) = self.hope.flush(&fight, conn.id) {
            fight.swing(&swing, self.guise.as_ref(), 0, 1);
        }
    }

    /// Every tick on a map with fights, before the hero's health comes back by itself: healing over time.
    pub fn heals(&self) {
        fire::heals(&self.store, clock::now());
    }

    /// Every tick on a map with fights, after the hero's health came back: damage over time, and what is over ends.
    pub fn ticks(&self, actors: &[Actor]) {
        rage::tick(&Fight::new(&self.store, actors, &self.maps, self.xp), clock::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{Key, S};

    /// Rage, Fire and Ice: the button costs power and shows the move, and the damage comes with the animation.
    #[test]
    fn the_older_powers_hit_when_their_animation_does() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            return;
        }
        crate::data::set_folder(world);
        let path = std::env::temp_dir().join(format!("older-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        let slot = store.slot();
        store.set_level(30).unwrap();
        let map = b"SOMEWHERE".to_vec();
        store.save_location(&Location { map: map.clone(), at: [0; 3], facing: [1f32.to_bits(), 0, 0] });
        let actor = |ordinal: i64, x: f64| Actor { ordinal, maximum: 90_000, position: [x, 0., 0.], key: ordinal as u64 };
        let actors = [actor(1, 3.), actor(2, 4.)];
        let mut combat = Combat::new(store.clone());
        combat.maps.push(map);
        let conn = Conn::new(1, 1, 0.);
        // The rest are shields, heals and the like: eight of Rage's have no damage in rage.json, four of Ice's in its lists.
        for (name, least) in [("Rage", 16), ("Fire", 16), ("Ice", 13)] {
            let mut record = store.character(2);
            record.labels[1] = crate::character::Label::new(name.as_bytes());
            store.save_character(&record);
            store.new_powers(slot).unwrap();
            let (mut hurt, all) = (0, Power::named(name.as_bytes()).unlocked(30).unwrap());
            for &ability in &all {
                ["rage_status", "tutorial_actor", "ability_cooldown", "tutorial_cast"].iter().for_each(|table| { store.run(&format!("DELETE FROM {table}"), ()); });
                store.fill_pools(slot, 30);
                store.run("INSERT OR REPLACE INTO supercharge VALUES (?,10000)", [slot]);
                store.set_tray(slot, &[ability]);
                let request = Activate { ability, target: Key(1), u32x3_b0: [0; 3], vector: [0; 3], u32x3_d0: [0; 3], u32_e0: 0, frame: S(0), i32_e8: S(0) };
                assert!(combat.activate(&conn, &wire::message(ACTIVATE, &request), &actors).is_some(), "{name} {ability} is nobody's");
                assert_eq!(store.pop_casts(None).len(), 1, "{name} {ability} is not seen once");
                let lost = || actors.iter().map(|actor| 90_000 - store.actor_health(actor.ordinal, 90_000).current).sum::<i64>();
                assert_eq!(lost(), 0, "{name} {ability} hits at once");
                combat.land(&actors, clock::now() + 9.);
                hurt += (lost() > 0) as usize;
            }
            println!("combat: {hurt} of {} abilities of {name} do damage as they land", all.len());
            assert!(hurt >= least, "{name}: {hurt}");
        }
        drop((combat, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }

    /// A Shield hero of the level a new one has after the ship, with three enemies in front of it and one behind.
    #[test]
    fn a_shield_hits_near_and_far_and_wide() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/arms.json.gz").is_file() {
            println!("combat: the world is not built (cargo run --release -p world -- bake server/world)");
            return;
        }
        crate::data::set_folder(world);
        let path = std::env::temp_dir().join(format!("shield-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        store.run("INSERT INTO choices(slot,weapon) VALUES (?,1479215)", [store.slot()]);
        store.set_level(5).unwrap();
        let map = b"SOMEWHERE".to_vec();
        store.save_location(&Location { map: map.clone(), at: [0; 3], facing: [1f32.to_bits(), 0, 0] });
        let actor = |ordinal: i64, x: f64, y: f64| Actor { ordinal, maximum: 900, position: [x, y, 0.], key: ordinal as u64 };
        let actors = [actor(1, 20., 0.), actor(2, 21., 1.), actor(3, 22., 2.), actor(4, -3., 0.)];
        let mut combat = Combat::new(store.clone());
        combat.maps.push(map);
        let conn = Conn::new(1, 1, 0.);
        let mut lost = |ability: u32, target: u64| -> Vec<i64> {
            store.run("DELETE FROM tutorial_actor", ());
            let request = Activate { ability, target: Key(target), u32x3_b0: [0; 3], vector: [0; 3], u32x3_d0: [0; 3], u32_e0: 0, frame: S(0), i32_e8: S(0) };
            combat.activate(&conn, &wire::message(ACTIVATE, &request), &actors);
            // Nothing has landed the moment the button is pressed.
            assert!(actors.iter().all(|actor| store.actor_health(actor.ordinal, 900).current == 900));
            combat.land(&actors, clock::now() + 9.);
            actors.iter().map(|actor| 900 - store.actor_health(actor.ordinal, 900).current).collect()
        };
        // A throw reaches what stands 20 metres away, a swing does not and hits who is near instead.
        let shot = lost(519868, 0);
        assert!(shot[0] > 10 && shot[1..] == [0, 0, 0], "{shot:?}");
        let swing = lost(242259, 1);
        assert!(swing[3] > 10 && swing[..3] == [0, 0, 0], "{swing:?}");
        // Later in a combo a swing hits harder, and moves of another weapon or none at all do nothing.
        assert!(lost(242297, 4)[3] > 2 * swing[3]);
        assert_eq!((lost(5, 4), lost(784768, 4)), (vec![0; 4], vec![0; 4]));
        // A move that says it hits several does.
        let wide = arms::of(&store).moves.iter().find(|(_, with)| with.targets > 1 && with.reach > 24.);
        println!("a wide throw of the shield: {:?}", wide.map(|(_, with)| &with.name));
        if let Some((&number, _)) = wide {
            let hit = lost(number, 1);
            assert!(hit[..3].iter().all(|lost| *lost > 5) && hit[3] == 0, "{hit:?}");
        }
        // Every hit is one the area shows: with its number floating up, not only on the health bar.
        assert!(store.one::<(i64,)>("SELECT COUNT(*) FROM combat_event", ()).unwrap().0 >= 3);
        drop((combat, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
