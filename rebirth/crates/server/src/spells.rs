//! Powers this server runs by rules of its own: Atomic and the others nobody recorded, more abilities for Ice, the iconic
//! powers one buys with skill points, and the combos (`baked/spells.json`, made from `own-powers.json`; `tools/powers.py`
//! has the tables). Their effects and animations are the game's; the numbers are ours.
//!
//! The game itself knows from an ability's description which move of a combo can follow it and which button of the weapon
//! that takes. Here such a move only counts when it does follow.
//!
//! An ability costs something the moment its button is pressed, and does something when its animation gets there. What it
//! leaves behind (damage and healing over time, shields, a hotter weapon) is kept and ended where Rage and Fire keep theirs.
use crate::ability::Activate;
use crate::combat::{distance, in_front, nearest, Fight};
use crate::control;
use crate::hits::{Blow, Change, Everybody, When, With};
use crate::rage::{self, Lasting, HERO};
use crate::scene::Actor;
use crate::avatar::{Animation, NO_ANIMATION, STANCES};
use crate::store::{Cast, Maybe, No, Store};
use crate::wire::{Wire, S};
use crate::{clock, fire, looks, numbers};
use rusqlite::params;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct Spell {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub level: u32,
    pub cost: i64,
    /// It costs supercharge, not power.
    pub supercharge: bool,
    cooldown: f64,
    /// When it does something, in seconds after the button. Damage is shared out over all of them.
    pub lands: Vec<f64>,
    /// The effects on the hero and on whoever is hit.
    pub cast: String,
    hit: String,
    /// "one", "blast" (one and those near it), "around" and "cone" (the hero), "self".
    pub shape: String,
    reach: f64,
    pub radius: f64,
    targets: usize,
    damage: i64,
    /// Damage each second, for so many seconds. `seconds` is also how long everything else lasts.
    tick: i64,
    pub seconds: f64,
    /// Shares of the hero's full health: at once, each second, and taken off hits.
    heal: f64,
    /// And that much more at once for a hero who is nearly down (`NEARLY`).
    rescue: f64,
    hot: f64,
    shield: f64,
    /// Percent more damage with the weapon.
    weapon: i64,
    /// The share of its power the hero gets back.
    restore: f64,
    /// The share of the damage that heals the hero.
    steal: f64,
    /// "pull", "knock" or "hold", and for how long.
    control: String,
    pub hold: f64,
    /// The moves of a combo that can follow, and the button of the weapon for one that only comes that way.
    next: Vec<u32>,
    pub button: String,
    /// An effect on the hero in the moment it does something.
    burst: String,
    /// So many seconds of it, for one that would go on until it is told to stop; and what glows on the hero from the button on.
    burst_seconds: f64,
    aura: String,
    aura_seconds: f64,
    /// A material that covers all of the hero for so long (`avatar::cover`): from the moment it does something, or from
    /// the button on.
    cover: String,
    cover_seconds: f64,
    cover_early: bool,
    /// What it leaves whoever it hits in, and whom it hurts half as much again.
    leaves: String,
    against: String,
    /// The game's channels end at once for its own hero, and some moves are only half of one. So this goes on with other
    /// animations: after so many seconds, the ability that plays it.
    pub goes_on: Vec<(f64, u32)>,
    /// What the layer in the game draws for it (`looks`), for a move DCUO has no effects for.
    pub look: String,
}

impl Spell {
    pub fn heals(&self) -> bool {
        self.heal != 0. || self.hot != 0.
    }

    /// How long what it does goes on.
    pub fn lasts(&self) -> f64 {
        self.seconds
    }
}

#[derive(Deserialize)]
pub struct Set {
    /// Its number in the hero creator, or one of ours.
    pub creator: u32,
    pub name: String,
    /// The power the game is told it is, for one the game does not know.
    #[serde(default)]
    pub runs_as: u32,
    pub abilities: Vec<Spell>,
    /// Sets of animations its hero carries for it.
    #[serde(default)]
    pub sets: Vec<String>,
}

/// The sets the hero with this power carries, for the places 24 and 25 (`avatar::Ways`).
pub fn carried(power: &[u8]) -> &'static [String] {
    FILE.powers.iter().find(|set| set.name.as_bytes() == power).map_or(&[], |set| &set.sets)
}

#[derive(Deserialize)]
struct File {
    /// The row of an ability that only makes the hero move.
    pattern: String,
    /// When the abilities of the other powers do something, and which moves can follow them.
    lands: HashMap<u32, f64>,
    after: HashMap<u32, Vec<u32>>,
    powers: Vec<Set>,
    iconic: Vec<Spell>,
    follow_ups: Vec<Spell>,
}

world! {
    static FILE: File = "baked/spells.json";
}

static SPELLS: LazyLock<HashMap<u32, &'static Spell>> = LazyLock::new(|| FILE.powers.iter().flat_map(|set| &set.abilities).chain(&FILE.iconic).chain(&FILE.follow_ups).map(|spell| (spell.id, spell)).collect());

/// The effect of a hit goes to the area's server like a cast, under this number.
pub const IMPACT: u32 = 1;
/// In place of somebody who is hit: the hero itself.
pub const ON_HERO: i64 = -2;
/// When an ability does something that says nothing about it.
const LANDS: f64 = 0.45;
/// Seconds after an ability got there in which a combo can go on.
pub const COMBO: f64 = 4.;
/// How long what an ability leaves somebody in lasts, and how much more that is worth to the ones made for it.
const LEFT: f64 = 12.;
const INTERACTION: f64 = 1.5;
/// How long an animation that goes on until it is stopped is played, in milliseconds, and the game's word for such a move.
const GOES_ON: u32 = 5000;
pub const CHANNEL: u32 = 2;

/// Every animation in `stances.json` has an ability from here on, by its place in the list, and all are made from `PATTERN`.
pub const PLAY: u32 = 1_965_000_000;
pub const PATTERN: u32 = PLAY - 1;

/// The animation an ability of these plays.
pub fn played(ability: u32) -> Option<&'static Animation> {
    if ability >= crate::roles::FIRST {
        return crate::roles::played(ability);
    }
    let place = ability.checked_sub(PLAY)? as usize;
    STANCES.moves.iter().flat_map(|group| &group.1).nth(place)
}

/// Moves that only this server's own files have (`tools/rebirth_anims.py`): the super jump's, those of Atomic Re Imagined and those
/// for playing a role. They stand under names some bosses of DCUO's use, whom no hero ever is.
pub fn is_ours(ability: u32) -> bool {
    ability >= crate::roles::FIRST || played(ability).and_then(|played| crate::cast::name_of_move(played.0)).is_some_and(|name| name.starts_with("GLUTTONY"))
}

/// Seconds such an ability takes, from the first of its parts to the last.
pub fn takes(animation: &Animation) -> f64 {
    let part = |number: u32| if number == NO_ANIMATION { 0. } else { crate::cast::length(number) };
    part(animation.0) + part(animation.4) + if animation.3 == NO_ANIMATION { 0. } else { f64::from(GOES_ON) / 1000. }
}

/// So long a beam is held.
pub const HELD: f64 = 1.42;

/// Seconds an ability is seen, for one that would be seen for ever: what protects the hero or makes it stronger as long as it does that,
/// and everything else until just before the move is over: once it is, the game no longer knows what belonged to it. It lets go of a beam
/// after 1.6 seconds, however long it was to be. `moves`: how long all parts of the move take.
pub fn shown_for(ability: u32, held: bool, moves: f64) -> f64 {
    let Some(spell) = spell(ability) else { return if held { HELD } else { (moves - 0.1).clamp(0.6, 5.) } };
    if spell.seconds > 0. && (spell.shape == "self" || spell.shield > 0. || spell.weapon > 0) {
        return spell.seconds.min(30.);
    }
    let last = spell.lands.iter().copied().fold(0., f64::max);
    if held { HELD } else { (moves - 0.1).clamp(0.6, 5.).max(last.min(moves - 0.05)) }
}

/// The row of such an ability.
pub fn row(ability: u32) -> Option<Vec<u8>> {
    let &(animation, _, _, goes_on, end) = played(ability)?;
    let mut row = crate::data::hex(&FILE.pattern);
    let mut r = crate::codec::Read::new(&row);
    r.raw(32)?;
    r.text()?;
    r.text()?;
    r.raw(8)?;
    let at = row.len() - r.rest.len();
    // Five numbers, the first three of them animations; how it is used; one byte; and what sort of move it is.
    r.raw(20)?;
    S::take(&mut r)?;
    r.raw(1)?;
    let sort = row.len() - r.rest.len();
    let mut put = |at: usize, number: u32| row[at..at + 4].copy_from_slice(&number.to_be_bytes());
    put(0, ability);
    put(at, animation);
    if goes_on != NO_ANIMATION {
        put(12, GOES_ON);
        put(at + 4, goes_on);
        put(at + 8, end);
        put(sort, CHANNEL);
    }
    Some(row)
}

pub fn sets() -> &'static [Set] {
    &FILE.powers
}

pub fn spell(ability: u32) -> Option<&'static Spell> {
    SPELLS.get(&ability).copied()
}

/// The moves of a combo that can follow an ability.
fn next(ability: u32) -> &'static [u32] {
    spell(ability).map(|spell| &spell.next).or_else(|| FILE.after.get(&ability)).map_or(&[], Vec::as_slice)
}

/// All moves of the combos these abilities begin.
pub fn combos(abilities: impl Iterator<Item = u32>) -> Vec<u32> {
    let (mut all, mut ahead) = (BTreeSet::new(), abilities.collect::<Vec<_>>());
    while let Some(ability) = ahead.pop() {
        ahead.extend(next(ability).iter().filter(|next| spell(**next).is_some_and(|spell| !spell.button.is_empty()) && all.insert(**next)));
    }
    all.into_iter().collect()
}

/// When an ability of Fire, Ice or Rage does something.
pub fn lands(ability: u32) -> f64 {
    FILE.lands.get(&ability).copied().unwrap_or(LANDS)
}

/// Numbers are for the level a new hero has after the ship, and grow like those of weapons.
fn grown(store: &Store, number: i64) -> i64 {
    let reference = numbers::might(numbers::combat("weapon_reference_level") as u32);
    numbers::round(number as f64 * numbers::might(store.character(2).level.0) as f64 / reference as f64).max(1)
}

/// Whether a move of these powers is one for somebody within arm's reach.
pub fn is_close(ability: u32, far: f64) -> bool {
    spell(ability).is_some_and(|spell| match spell.shape.as_str() {
        "one" | "blast" => spell.reach <= far,
        "cone" | "around" => spell.radius <= far && spell.damage > 0,
        _ => false,
    })
}

fn reached<'a>(spell: &Spell, here: [f64; 3], facing: [f64; 3], chosen: u64, living: &[&'a Actor]) -> Vec<&'a Actor> {
    let one = || {
        let near: Vec<&Actor> = living.iter().copied().filter(|actor| distance(here, actor.position) <= spell.reach + 1. + crate::duel::reaches()).collect();
        near.iter().copied().find(|actor| actor.key == chosen).or_else(|| crate::duel::with().and_then(|whom| near.iter().copied().find(|actor| actor.ordinal == whom))).or_else(|| nearest(&near.iter().copied().filter(|actor| in_front(here, facing, actor.position)).collect::<Vec<_>>(), here)).or_else(|| nearest(&near, here))
    };
    let centre = match spell.shape.as_str() {
        "one" => return one().into_iter().collect(),
        "blast" => match one() {
            Some(main) => main.position,
            None => return Vec::new(),
        },
        "around" | "cone" => here,
        _ => return Vec::new(),
    };
    let mut all: Vec<&Actor> = living.iter().copied().filter(|actor| distance(centre, actor.position) <= spell.radius && (spell.shape != "cone" || distance(here, actor.position) < 1. || in_front(here, facing, actor.position))).collect();
    all.sort_by(|a, b| distance(centre, a.position).total_cmp(&distance(centre, b.position)));
    all.truncate(spell.targets.max(1));
    all
}

/// The button: it is paid and everybody sees it. None: no ability of these powers; false: it did not happen.
pub fn press(fight: &Fight, request: &Activate) -> Option<(&'static Spell, bool)> {
    let spell = spell(request.ability)?;
    let (store, now) = (fight.store, clock::now());
    let there = if spell.button.is_empty() { fight.on_bar(spell.id) } else { fight.last.is_some_and(|last| next(last).contains(&spell.id)) };
    if !there || !fight.ready() || now < store.ready_at(spell.id) || store.vitals().current == 0 {
        return Some((spell, false));
    }
    let Some(here) = fight.place() else { return Some((spell, false)) };
    let living = fight.living();
    let aim = reached(spell, here, fight.facing(), request.target.0, &living).first().copied();
    let aimed = aim.map_or(-1, |actor| actor.ordinal);
    let done = store.hits(&Blow {
        hits: &[],
        everybody: &fight.everybody(),
        xp: fight.xp,
        cost: if spell.supercharge { 0 } else { spell.cost },
        cooldown: Some((spell.id, now + spell.cooldown)),
        cast: Some(Cast { ability: spell.id, actor: aimed, vector: request.vector, primary: spell.cast.clone().into_bytes(), secondary: Vec::new() }),
        now,
        when: When::Press,
        with: With::Spell(spell, 0),
    });
    if done {
        looks::begins(spell, aim, fight.facing());
    }
    if done && !spell.aura.is_empty() {
        shows_on_hero(store, &spell.aura, spell.aura_seconds);
    }
    if done && spell.cover_early {
        shows_on_hero(store, &spell.cover, spell.cover_seconds);
    }
    Some((spell, done))
}

/// An effect on the hero, right now, or a material all over it. `seconds`: when to stop it; 0: it stops by itself.
pub fn shows_on_hero(store: &Store, effect: &str, seconds: f64) {
    store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,?,0,0,0,?,?)", params![store.slot(), clock::now(), IMPACT, ON_HERO, effect.as_bytes(), if seconds > 0. { seconds.to_string().into_bytes() } else { Vec::new() }]);
}

/// The ability that plays an animation, by the game's own name for it.
pub fn plays(name: &str) -> Option<u32> {
    let number = crate::cast::number(name)?;
    STANCES.moves.iter().flat_map(|group| &group.1).position(|one| one.0 == number).map(|place| PLAY + place as u32)
}

/// The hero goes on with another animation of the same move, unless it can't any more.
pub fn goes_on(fight: &Fight, request: &Activate, ability: u32) {
    if fight.place().is_none() || !fight.ready() || fight.store.vitals().current == 0 {
        return;
    }
    let aimed = fight.living().into_iter().find(|actor| actor.key == request.target.0).map_or(-1, |actor| actor.ordinal);
    fight.store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,?,0,0,0,?,?)", params![fight.store.slot(), clock::now(), ability, aimed, Vec::<u8>::new(), Vec::<u8>::new()]);
}

/// One of the moments at which it does something.
pub fn land(fight: &Fight, spell: &'static Spell, request: &Activate, part: usize) {
    let Some(here) = fight.place() else { return };
    let (store, now, parts) = (fight.store, clock::now(), spell.lands.len().max(1));
    if part == 0 && !spell.burst.is_empty() {
        shows_on_hero(store, &spell.burst, spell.burst_seconds);
    }
    if part == 0 && !spell.cover.is_empty() && !spell.cover_early {
        shows_on_hero(store, &spell.cover, spell.cover_seconds);
    }
    let targets = reached(spell, here, fight.facing(), request.target.0, &fight.living());
    looks::lands(spell, part, &targets, fight.facing());
    if targets.is_empty() && spell.shape != "self" {
        return;
    }
    let each = numbers::round(grown(store, spell.damage) as f64 * numbers::share(targets.len()) / parts as f64).max(1);
    let hits: Vec<(i64, i64)> = targets.iter().filter(|_| spell.damage != 0).map(|actor| (actor.ordinal, if is_in(store, &spell.against, actor.ordinal, now) { numbers::round(each as f64 * INTERACTION) } else { each })).collect();
    store.hits(&Blow { hits: &hits, everybody: &fight.everybody(), xp: fight.xp, cost: 0, cooldown: None, cast: None, now, when: When::Land, with: With::Spell(spell, part) });
}

/// What Fire's own abilities also leave.
const BURNING: &str = "Burning";

/// Whether an enemy is in what some ability left it in.
fn is_in(store: &Store, what: &str, actor: i64, now: f64) -> bool {
    let slot = store.slot();
    !what.is_empty() && (rage::active(store, slot, &format!("in:{what}"), actor, now) != 0 || what == BURNING && fire::burning(store, slot, actor, now))
}

/// Inside the press's `all`: a supercharge takes its supercharge.
pub fn before_cast(store: &Store, slot: i64, spell: &Spell) -> Maybe<()> {
    if spell.supercharge {
        let current = store.supercharge().0;
        if current < spell.cost {
            return Err(No::Power);
        }
        store.run("INSERT OR REPLACE INTO supercharge VALUES (?,?)", params![slot, current - spell.cost]);
    }
    Ok(())
}

/// A hero with less than this share of its health is nearly down.
const NEARLY: f64 = 0.35;

/// Inside the landing's `all`: what it leaves behind. What happens once does so with the first hit.
pub fn after_cast(store: &Store, slot: i64, spell: &Spell, part: usize, now: f64, changes: &[Change], everybody: &Everybody) {
    let (full, ability) = (store.vitals().maximum as f64, spell.id);
    for change in changes {
        if !spell.hit.is_empty() {
            store.run("INSERT INTO tutorial_cast(slot,created,ability,actor,x,y,z,primary_asset,secondary_asset) VALUES (?,?,?,?,0,0,0,?,?)", params![slot, clock::now(), IMPACT, change.actor, spell.hit.as_bytes(), Vec::<u8>::new()]);
        }
    }
    if spell.steal != 0. {
        let taken: i64 = changes.iter().map(|change| change.before - change.after).sum();
        rage::heal(store, slot, numbers::round(taken as f64 * spell.steal));
    }
    if part != 0 {
        return;
    }
    let until = now + spell.seconds;
    for change in changes.iter().filter(|change| change.after > 0) {
        let actor = change.actor;
        if spell.tick != 0 {
            Lasting { kind: &format!("dot:{ability}"), actor, until, amount: grown(store, spell.tick), ability, next: now + 1. }.keep(store, slot);
        }
        if spell.leaves == BURNING {
            fire::ignite(store, slot, actor, now);
        } else if !spell.leaves.is_empty() {
            Lasting { kind: &format!("in:{}", spell.leaves), actor, until: now + LEFT, amount: 1, ability, next: 0. }.keep(store, slot);
        }
        // Whoever is too strong for Fire's knocks is too strong for these.
        if everybody.get(&actor).is_some_and(|full| fire::gives_way(*full)) {
            match spell.control.as_str() {
                "pull" => control::pull(store, slot, actor, now, spell.hold, ability),
                "knock" => control::knock(store, slot, actor, now, spell.hold, ability),
                "hold" => control::hold(store, slot, actor, now, spell.hold, ability),
                _ => {}
            }
        }
    }
    let mine = |kind: &str, amount: i64, next: f64| Lasting { kind, actor: HERO, until, amount, ability, next }.keep(store, slot);
    if spell.heal != 0. {
        let nearly = (store.vitals().current as f64) < NEARLY * full;
        rage::heal(store, slot, numbers::round((spell.heal + if nearly { spell.rescue } else { 0. }) * full));
    }
    if spell.hot != 0. {
        mine(&format!("hot:{ability}"), numbers::round(spell.hot * full), now + 1.);
    }
    if spell.shield != 0. {
        mine("shield", numbers::round(spell.shield * full), 0.);
    }
    if spell.weapon != 0 {
        mine("fiery_weapon", spell.weapon, 0.);
    }
    if spell.restore != 0. {
        let pool = store.power();
        store.run("INSERT OR REPLACE INTO power VALUES (?,?,?)", params![slot, pool.maximum.min(pool.current + numbers::round(pool.maximum as f64 * spell.restore)), pool.maximum]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Combat;
    use crate::conn::Conn;
    use crate::powers::Power;
    use crate::store::Location;
    use crate::wire::{self, Key, S};
    use std::rc::Rc;

    #[test]
    fn every_animation_has_an_ability_that_plays_it() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            return;
        }
        crate::data::set_folder(world);
        let all: usize = crate::avatar::STANCES.moves.iter().map(|group| group.1.len()).sum();
        let mut in_parts = 0;
        for place in 0..all as u32 {
            let (row, animation) = (row(PLAY + place).unwrap(), played(PLAY + place).unwrap());
            let parts: Vec<u8> = [animation.0, animation.3, animation.4].iter().flat_map(|part| part.to_be_bytes()).collect();
            let goes_on = animation.3 != NO_ANIMATION;
            assert!(row[..4] == (PLAY + place).to_be_bytes() && row.windows(4).any(|four| four == animation.0.to_be_bytes()), "{animation:?}");
            assert!(!goes_on || row.windows(12).any(|some| some == parts) && row[12..16] == GOES_ON.to_be_bytes(), "{animation:?}");
            assert!((0.1..60.).contains(&takes(animation)), "{animation:?} takes {}", takes(animation));
            in_parts += usize::from(goes_on);
        }
        assert!(all > 700 && in_parts > 80 && row(PLAY + all as u32).is_none() && row(PATTERN).is_none());
        println!("spells: {all} animations to play, {in_parts} of them in several parts");
    }

    /// Every ability of every power is used once, by a hero of the highest level among five enemies.
    #[test]
    fn every_ability_does_what_it_says() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            println!("spells: the world is not built (cargo run --release -p world -- bake server/world)");
            return;
        }
        crate::data::set_folder(world);
        let path = std::env::temp_dir().join(format!("spells-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        let slot = store.slot();
        store.set_level(30).unwrap();
        let map = b"SOMEWHERE".to_vec();
        store.save_location(&Location { map: map.clone(), at: [0; 3], facing: [1f32.to_bits(), 0, 0] });
        let full = 990;
        assert!(fire::gives_way(full) && !fire::gives_way(60_000));
        let actor = |ordinal: i64, x: f64, y: f64| Actor { ordinal, maximum: full, position: [x, y, 0.], key: ordinal as u64 };
        let actors = [actor(1, 4., 0.), actor(2, 5., 1.), actor(3, 6., -1.), actor(4, 7., 2.), actor(5, -3., 0.)];
        let mut combat = Combat::new(store.clone());
        combat.maps.push(map);
        let conn = Conn::new(1, 1, 0.);
        let mut count = 0;
        for set in sets() {
            let mut record = store.character(2);
            record.labels[1] = crate::character::Label::new(set.name.as_bytes());
            store.save_character(&record);
            store.new_powers(slot).unwrap();
            let known = Power::named(set.name.as_bytes()).unlocked(30).unwrap();
            assert!(set.abilities.iter().all(|spell| known.contains(&spell.id)), "{} is not learned", set.name);
            assert!(!store.tray().is_empty() && !Power::named(set.name.as_bytes()).first_bar().is_empty(), "{} starts with nothing", set.name);
            for spell in &set.abilities {
                ["rage_status", "tutorial_actor", "ability_cooldown", "tutorial_cast", "combat_event"].iter().for_each(|table| { store.run(&format!("DELETE FROM {table}"), ()); });
                store.fill_pools(slot, 30);
                store.run("INSERT OR REPLACE INTO supercharge VALUES (?,10000)", [slot]);
                store.set_tray(slot, &[spell.id]);
                if spell.heal != 0. || spell.steal != 0. {
                    store.run("UPDATE vitals SET current=maximum/4", ());
                }
                if spell.restore != 0. {
                    store.run("UPDATE power SET current=maximum/4", ());
                }
                let (health, power, charge) = (store.vitals().current, store.power().current, store.supercharge().0);
                let request = Activate { ability: spell.id, target: Key(1), u32x3_b0: [0; 3], vector: [0; 3], u32x3_d0: [0; 3], u32_e0: 0, frame: S(0), i32_e8: S(0) };
                assert!(combat.activate(&conn, &wire::message(crate::ability::ACTIVATE, &request), &actors).is_some(), "{} is nobody's", spell.name);
                assert!(store.ready_at(spell.id) > clock::now() && !store.pop_casts(None).is_empty(), "{} was refused", spell.name);
                if spell.supercharge { assert_eq!(store.supercharge().0, charge - spell.cost) } else { assert!(store.power().current <= power - spell.cost + 1, "{} is free", spell.name) }
                let lost = || actors.iter().map(|actor| full - store.actor_health(actor.ordinal, full).current).collect::<Vec<_>>();
                assert_eq!(lost(), [0; 5], "{} hits before it lands", spell.name);
                combat.land(&actors, clock::now() + 20.);
                let (after, about) = (lost(), format!("{} of {}: {:?}", spell.name, set.name, lost()));
                match spell.shape.as_str() {
                    "one" => assert!(after[0] > 0 && after[1..] == [0; 4], "{about}"),
                    // As many as it can reach, and no more than it may.
                    "blast" => assert!(after[..spell.targets.clamp(1, 3)].iter().all(|lost| *lost > 0), "{about}"),
                    "around" => assert_eq!(after.iter().filter(|lost| **lost > 0).count(), spell.targets.clamp(1, 5), "{about}"),
                    "cone" => assert!(after.iter().filter(|lost| **lost > 0).count() == spell.targets.clamp(1, 4) && after[4] == 0, "{about}"),
                    _ => assert_eq!(after, [0; 5], "{about}"),
                }
                let kept = |kind: &str| store.one::<(i64,)>("SELECT COUNT(*) FROM rage_status WHERE kind LIKE ?", [kind]).unwrap().0;
                assert!((spell.tick != 0) == (kept("dot:%") > 0) && (spell.hot != 0.) == (kept("hot:%") > 0) && (spell.shield != 0.) == (kept("shield") > 0) && (spell.weapon != 0) == (kept("fiery_weapon") > 0), "{about}");
                assert!((!spell.control.is_empty()) == (kept("pulled") + kept("knocked") > 0), "{about}");
                assert!(spell.heal == 0. && spell.steal == 0. || store.vitals().current > health, "{} does not heal", spell.name);
                assert!(spell.restore == 0. || store.power().current > power, "{} gives nothing back", spell.name);
                count += 1;
            }
        }
        println!("spells: {count} abilities of {} powers work", sets().len());

        // Every move of every combo: it works after what begins it, and does nothing by itself.
        let press = |combat: &mut Combat, ability: u32| {
            let request = Activate { ability, target: Key(1), u32x3_b0: [0; 3], vector: [0; 3], u32x3_d0: [0; 3], u32_e0: 0, frame: S(0), i32_e8: S(0) };
            store.pop_casts(None);
            assert!(combat.activate(&conn, &wire::message(crate::ability::ACTIVATE, &request), &actors).is_some());
            !store.pop_casts(None).is_empty()
        };
        let fresh = |bar: &[u32]| {
            ["rage_status", "tutorial_actor", "ability_cooldown", "tutorial_cast", "combat_event", "tutorial_burning"].iter().for_each(|table| { store.run(&format!("DELETE FROM {table}"), ()); });
            store.fill_pools(slot, 30);
            store.run("INSERT OR REPLACE INTO supercharge VALUES (?,10000)", [slot]);
            store.set_tray(slot, bar);
        };
        let mut seen = BTreeSet::new();
        for set in sets() {
            let mut record = store.character(2);
            record.labels[1] = crate::character::Label::new(set.name.as_bytes());
            store.save_character(&record);
            store.new_powers(slot).unwrap();
            for spell in &set.abilities {
                for &second in &spell.next {
                    let mut way = vec![spell.id, second];
                    while let Some(&then) = next(way[way.len() - 1]).iter().find(|one| !way.contains(one)) {
                        way.push(then);
                    }
                    fresh(&[spell.id]);
                    combat.last = None;
                    assert!(!press(&mut combat, second), "{second} works without what begins it");
                    for &ability in &way {
                        store.fill_pools(slot, 30);
                        store.run("DELETE FROM tutorial_actor", ());
                        assert!(press(&mut combat, ability), "{} of {:?} was refused", ability, way);
                        combat.land(&actors, clock::now() + 20.);
                        assert!(store.one::<(i64,)>("SELECT COUNT(*) FROM tutorial_actor", ()).unwrap().0 > 0 || super::spell(ability).unwrap().damage == 0, "{ability} of {way:?} hurts nobody");
                        seen.insert(ability);
                    }
                }
            }
        }
        // Every move of a combo belongs to some ability: the powers' own, Rage's, or an iconic power.
        let begins = sets().iter().flat_map(|set| &set.abilities).chain(&FILE.iconic).map(|spell| spell.id).chain(FILE.after.keys().copied());
        assert_eq!(combos(begins).len(), FILE.follow_ups.len());
        let moves = FILE.follow_ups.iter().filter(|spell| seen.contains(&spell.id)).count();
        assert!(moves >= 40, "{moves}");
        // What one ability leaves makes another one stronger.
        let find = |what: &dyn Fn(&&Spell) -> bool| sets().iter().find_map(|set| Some((set, set.abilities.iter().find(what)?))).unwrap();
        let (_, strong) = find(&|spell| spell.against == "Crushed" && spell.damage > 50 && spell.shape == "one");
        let hurt = |left: bool| {
            fresh(&[strong.id]);
            if left {
                Lasting { kind: "in:Crushed", actor: 1, until: clock::now() + 60., amount: 1, ability: 1, next: 0. }.keep(&store, slot);
            }
            let fight = crate::combat::Fight { fighting_map: true, last: None, store: &store, actors: &actors, xp: 1, location: store.location() };
            let request = Activate { ability: strong.id, target: Key(1), u32x3_b0: [0; 3], vector: [0; 3], u32x3_d0: [0; 3], u32_e0: 0, frame: S(0), i32_e8: S(0) };
            (0..strong.lands.len()).for_each(|part| land(&fight, strong, &request, part));
            full - store.actor_health(1, full).current
        };
        let (plain, more) = ((0..30).map(|_| hurt(false)).sum::<i64>(), (0..30).map(|_| hurt(true)).sum::<i64>());
        assert!(more as f64 > plain as f64 * 1.2, "{plain} and {more}");
        println!("spells: {moves} of {} moves of combos work in their place", FILE.follow_ups.len());
        drop((combat, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
