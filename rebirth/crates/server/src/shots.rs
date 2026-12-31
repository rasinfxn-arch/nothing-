//! What heroes and villains shoot, throw and gather, as the game's layer draws it (`shots.rs` there): beams, bolts, breath, balls of
//! energy, strikes out of the sky, waves, auras and shields. DCUO's own effects of that sort go on until somebody ends them, and some
//! can't be ended at all: whatever would, is one of these instead (`draws`). They come in the colour of the power, or in the one the
//! player picked, and everybody on the map sees them.
use crate::bosses::Move;
use crate::combat::{distance, Fight};
use crate::store::Store;
use crate::villains::Great;
use crate::{clock, entity_cast, heights, peers, spells};
use rusqlite::params;
use std::f64::consts::TAU;
use std::sync::Mutex;

type Place = [f64; 3];
type Colour = [f32; 3];

/// In the layer's order.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Beam,
    Bolt,
    Nova,
    Breath,
    Orb,
    Fall,
    Wave,
    Aura,
    Shield,
    /// Heat out of somebody's eyes: a flat fan of it, and wave after wave runs out through it.
    Heat,
    /// It is over before its time: the one whose number stands in the place of whose it is.
    Over,
}
use Kind::*;

/// The streams they are made of.
const FIRE: u8 = 0;
const SILK: u8 = 1;
const SPARKS: u8 = 2;
const PLAIN: u8 = 3;

/// (number, kind, from, to, colour, seconds, size, stream, whose), in meters. `whose`: the player it goes with, or 0.
pub type Word = (u64, u8, Place, Place, Colour, f64, f64, u8, u64);

/// Seconds one is told again and again, so that a lost packet loses nothing; and how many at most.
const AGAIN: f64 = 1.2;
const MOST: usize = 24;
/// How long an aura is, and how long before its end the next one begins.
const AURA: f64 = 12.;
const AURA_OVER: f64 = 0.4;

/// Those to come and those that came just now: (when, what).
static ALL: Mutex<Vec<(f64, Word)>> = Mutex::new(Vec::new());
static LAST: Mutex<u64> = Mutex::new(0);

const SHINES: (&str, &str) = ("shines", "(slot INTEGER PRIMARY KEY, colour INTEGER NOT NULL DEFAULT 0, aura INTEGER NOT NULL DEFAULT 0)");

/// What a player can pick instead of the colour a power has.
pub const COLOURS: [(&str, Colour); 12] = [
    ("Power's Own", [0.; 3]), ("Red", [1., 0.08, 0.05]), ("Orange", [1., 0.42, 0.08]), ("Gold", [1., 0.8, 0.25]), ("Green", [0.22, 1., 0.3]), ("Toxic", [0.65, 1., 0.1]),
    ("Cyan", [0.2, 0.95, 1.]), ("Blue", [0.18, 0.42, 1.]), ("Purple", [0.62, 0.2, 1.]), ("Pink", [1., 0.28, 0.75]), ("White", [1., 1., 1.]), ("Shadow", [0.3, 0.06, 0.42]),
];

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub kind: Kind,
    pub from: Place,
    pub to: Place,
    pub colour: Colour,
    pub lasts: f64,
    pub size: f64,
    pub stream: u8,
    pub whose: u64,
}

fn short(at: Place) -> Place {
    at.map(|part| (part * 100.).round() / 100.)
}

/// It begins after so many seconds. The answer is its number.
pub fn fires(after: f64, shot: Shot) -> u64 {
    let now = clock::now();
    let number = {
        let Ok(mut last) = LAST.lock() else { return 0 };
        // Another one than any server had before, also after a new start; and small enough for whoever reads it as a float.
        *last = (*last + 1).max((now * 1000.) as u64 & 0x1ff_ffff_ffff);
        *last * 8 + u64::from(peers::who() - 1)
    };
    let hundredths = |much: f64| (much * 100.).round() / 100.;
    let word = (number, shot.kind as u8, short(shot.from), short(shot.to), shot.colour, hundredths(shot.lasts), hundredths(shot.size), shot.stream, shot.whose);
    if let Ok(mut all) = ALL.lock() {
        all.retain(|one| now - one.0 < AGAIN);
        all.push((now + after.max(0.), word));
    }
    number
}

/// That one is over. One that has not begun yet never does.
pub fn ends(number: u64) {
    if number == 0 {
        return;
    }
    if let Ok(mut all) = ALL.lock() {
        all.retain(|one| one.1.0 != number || one.0 <= clock::now());
    }
    fires(0., Shot { kind: Over, from: [0.; 3], to: [0.; 3], colour: [0.; 3], lasts: 0., size: 0., stream: 0, whose: number });
}

/// What this server's own hero and bosses shoot now.
pub fn mine() -> Vec<Word> {
    let now = clock::now();
    let Ok(all) = ALL.lock() else { return Vec::new() };
    let mut there: Vec<(f64, Word)> = all.iter().filter(|one| (0. ..AGAIN).contains(&(now - one.0))).copied().collect();
    there.sort_by(|a, b| b.0.total_cmp(&a.0));
    there.truncate(MOST);
    there.into_iter().rev().map(|one| one.1).collect()
}

/// What is left of DCUO's own effects and has to go: (number, whose, how near to that one's hero in meters, the names of its particles).
pub type Rest = (u64, u8, f64, Vec<String>);
static RESTS: Mutex<Vec<(f64, Rest)>> = Mutex::new(Vec::new());

/// The layer puts those out now, in every player's game.
pub fn puts_out(radius: f64, names: &[&str]) {
    if names.is_empty() {
        return;
    }
    let now = clock::now();
    let Ok(mut all) = RESTS.lock() else { return };
    let Ok(mut last) = LAST.lock() else { return };
    *last = (*last + 1).max((now * 1000.) as u64 & 0x1ff_ffff_ffff);
    all.retain(|one| now - one.0 < AGAIN);
    all.push((now, (*last * 8 + u64::from(peers::who() - 1), peers::who(), radius, names.iter().map(|name| (*name).to_owned()).collect())));
}

pub fn rests() -> Vec<Rest> {
    let now = clock::now();
    RESTS.lock().map(|all| all.iter().filter(|one| now - one.0 < AGAIN).map(|one| one.1.clone()).collect()).unwrap_or_default()
}

/// By power: its colour, and what it is made of. In the order of the numbers `own-powers.json` gives them.
const POWERS: [(Colour, u8); 14] = [
    ([0.35, 1., 0.22], SILK), ([0.35, 0.62, 1.], SPARKS), ([0.18, 1., 0.35], SILK), ([1., 0.55, 0.18], SILK), ([0.72, 0.3, 1.], SILK), ([0.5, 1., 0.2], SILK), ([1., 0.75, 0.25], SPARKS), ([0.9, 0.2, 0.7], SILK),
    ([0.42, 0.45, 1.], SPARKS), ([1., 0.85, 0.42], SILK), ([1., 0.5, 0.15], FIRE), ([0.2, 0.62, 1.], SILK), ([0.55, 0.9, 1.], SILK), ([0.3, 1., 0.35], SPARKS),
];
const RAGE: (Colour, u8) = ([1., 0.06, 0.04], FIRE);
const BURNS: (Colour, u8) = ([1., 0.4, 0.08], FIRE);
const HOPES: (Colour, u8) = ([0.22, 0.5, 1.], SILK);
/// Celestial has two sides.
const DEMONIC: (Colour, u8) = ([0.55, 0.12, 1.], SILK);

fn look(ability: u32, effect: &str) -> (Colour, u8) {
    let of = |place: u32| POWERS.get(place as usize).copied();
    if effect.contains("DEMONIC") {
        return DEMONIC;
    }
    match ability {
        1_980_000_000..=1_980_001_399 => of((ability - 1_980_000_000) / 100),
        1_980_500_000..=1_980_513_999 => of((ability - 1_980_500_000) / 1000),
        1_980_590_000..=1_980_590_999 | 15_794_000..=15_794_999 => Some(RAGE),
        15_990_000..=15_990_999 => Some(HOPES),
        1_980_595_007 => of(10),
        1_980_595_000..=1_980_595_999 => of(2),
        _ => Some(BURNS),
    }
    .unwrap_or(BURNS)
}

/// How an ability is drawn: what it is, how many of them one after the other, and how large. A beam or a bolt: half as wide as it
/// is; everything else: how far it reaches.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Plan(Kind, usize, f64);

/// Those that say it themselves: the iconic powers, and Fire's and Rage's own. With a colour, or in their power's.
const OWN: [(u32, Kind, usize, f64, Option<(Colour, u8)>); 26] = [
    // Two rays, from the eyes.
    (1_980_900_000, Beam, 2, 0.09, Some(([1., 0.1, 0.05], PLAIN))),
    (1_980_900_001, Breath, 1, 7., Some(([0.6, 0.9, 1.], SILK))),
    (1_980_900_002, Nova, 3, 9., Some(([0.85, 0.9, 1.], PLAIN))),
    (1_980_900_003, Breath, 1, 6., Some(([0.85, 0.9, 1.], PLAIN))),
    (1_980_900_004, Fall, 1, 1.1, Some(([0.6, 0.78, 1.], SPARKS))),
    (1_980_900_005, Bolt, 3, 0.12, Some(([1., 0.8, 0.35], PLAIN))),
    (1_980_900_007, Beam, 1, 0.09, Some(([1., 0.8, 0.2], SILK))),
    (1_980_900_008, Beam, 1, 0.09, Some(([1., 0.12, 0.1], SILK))),
    (1_980_900_010, Shield, 1, 1.75, Some(([0.18, 1., 0.35], SILK))),
    (1_980_900_017, Bolt, 1, 0.3, Some(([0.5, 1., 0.2], SILK))),
    (1_980_900_018, Beam, 1, 0.22, Some(([0.45, 0.1, 0.85], SILK))),
    (1_980_900_020, Bolt, 3, 0.26, Some(([0.4, 1., 0.3], SILK))),
    (1_980_900_022, Nova, 2, 7., Some(([1., 0.35, 0.06], FIRE))),
    (1_980_900_023, Nova, 1, 9., Some(([1., 0.88, 0.5], SILK))),
    (1_980_900_024, Beam, 1, 0.18, Some(([0.2, 0.9, 1.], SPARKS))),
    (1_980_595_003, Orb, 1, 0.5, None),
    // Earth's Reinforce: DCUO's own is a ball so large that nothing else is in the picture.
    (1_980_000_310, Shield, 1, 1.75, None),
    // Fire.
    (535_348, Breath, 1, 6., None),
    (543_807, Bolt, 4, 0.28, None),
    (658_118, Beam, 1, 0.24, None),
    (661_179, Nova, 1, 8., None),
    // Rage.
    (15_794_184, Breath, 1, 6., None),
    (15_794_193, Breath, 1, 5., None),
    (1_980_590_000, Nova, 1, 6., None),
    (1_980_590_011, Bolt, 1, 0.24, None),
    (1_980_590_012, Bolt, 1, 0.24, None),
];

/// What the names of those effects say that fly from the hero to somebody.
const FLIES: [&str; 20] = ["BEAM", "PROJ", "_CHANNEL_", "BOLT", "GRENADE", "HARVEST", "LASSO", "SPIT", "ROCKET", "DART", "FREEZE_RAY", "STICKY_BOMB", "CURSE", "MINIGUN", "CHAINGUN", "BREATH", "DIVINELIGHT", "ADMONISH", "_CONE", "POWERSURGE"];
/// Those that come as many small ones.
const VOLLEYS: [&str; 3] = ["MINIGUN", "CHAINGUN", "BARRAGE"];

fn plan(ability: u32) -> Option<Plan> {
    if let Some(own) = OWN.iter().find(|own| own.0 == ability) {
        return Some(Plan(own.1, own.2, own.3));
    }
    let spell = spells::spell(ability)?;
    let effect = spell.cast.to_uppercase();
    if !entity_cast::never_ends(effect.as_bytes()) {
        return None;
    }
    let (flies, held) = (FLIES.iter().any(|word| effect.contains(word)), entity_cast::held(ability));
    match spell.shape.as_str() {
        "one" | "blast" | "cone" if VOLLEYS.iter().any(|word| effect.contains(word)) => Some(Plan(Bolt, 9, 0.09)),
        "one" | "blast" if flies => Some(if held || effect.contains("BEAM") { Plan(Beam, 1, 0.2) } else { Plan(Bolt, 1, 0.26) }),
        "cone" if flies => Some(Plan(Breath, 1, 6.)),
        "around" if spell.seconds <= 0. => Some(Plan(Nova, 1, spell.radius.clamp(5., 14.))),
        _ => None,
    }
}

/// Whether an ability is drawn by the layer, instead of by an effect of DCUO's that would never end.
pub fn draws(ability: u32) -> bool {
    plan(ability).is_some()
}

fn picked(store: &Store) -> (usize, bool) {
    store.one::<(i64, i64)>("SELECT colour,aura FROM shines WHERE slot=?", [store.slot()]).map_or((0, false), |row| (row.0 as usize % COLOURS.len(), row.1 != 0))
}

/// Which colour the player picked, and whether an aura burns around the hero.
pub fn wants(store: &Store) -> (usize, bool) {
    store.tables(&[SHINES]);
    picked(store)
}

pub fn wish(store: &Store, colour: Option<usize>, aura: Option<bool>) {
    let had = wants(store);
    let (colour, aura) = (colour.unwrap_or(had.0) % COLOURS.len(), aura.unwrap_or(had.1));
    store.run("INSERT OR REPLACE INTO shines VALUES (?,?,?)", params![store.slot(), colour as i64, i64::from(aura)]);
}

fn tinted(store: &Store, (colour, stream): (Colour, u8)) -> (Colour, u8) {
    match wants(store).0 {
        0 => (colour, stream),
        n => (COLOURS[n].1, stream),
    }
}

/// The colour of the hero's power, for its aura.
fn own_colour(store: &Store) -> (Colour, u8) {
    let name = String::from_utf8_lossy(store.character(2).power_name()).into_owned();
    let look = match name.as_str() {
        "Rage" => RAGE,
        "Hope" => HOPES,
        "Fire" => BURNS,
        "Ice" => POWERS[12],
        _ => spells::sets().iter().find(|set| set.name == name).and_then(|set| set.abilities.first()).map_or(BURNS, |spell| look(spell.id, "")),
    };
    tinted(store, look)
}

fn moved(at: Place, way: Place, far: f64) -> Place {
    std::array::from_fn(|n| at[n] + way[n] * far)
}

/// How long a beam that begins so late is seen: until the hero lets go of it.
fn goes_on(begins: f64) -> f64 {
    (spells::HELD + 0.2 - begins).max(0.7)
}

/// The hero uses an ability: `lands` are the seconds after which it does something.
pub fn cast(fight: &Fight, ability: u32, chosen: u64, lands: &[f64]) {
    let Some(here) = fight.at() else { return };
    let (store, whose) = (fight.store, u64::from(peers::who()));
    let spell = spells::spell(ability);
    let first = lands.first().copied().unwrap_or(0.45);
    let effect = spell.map_or("", |spell| spell.cast.as_str());
    let own = OWN.iter().find(|own| own.0 == ability).and_then(|own| own.4);
    let (colour, stream) = tinted(store, own.unwrap_or_else(|| look(ability, effect)));
    let facing = fight.facing();
    let long = facing[0].hypot(facing[1]);
    let ahead = if long > 0.01 { [facing[0] / long, facing[1] / long, 0.] } else { [1., 0., 0.] };
    // At whoever is aimed at, or stands there; at nobody: straight ahead.
    let living = fight.living();
    let aimed = living.iter().find(|actor| actor.key == chosen).or_else(|| {
        living.iter().filter(|actor| distance(here, actor.position) < 40. && {
            let to: Place = std::array::from_fn(|n| actor.position[n] - here[n]);
            to[0] * ahead[0] + to[1] * ahead[1] > 0.6 * distance(here, actor.position)
        }).min_by(|a, b| distance(here, a.position).total_cmp(&distance(here, b.position)))
    }).map(|actor| actor.position).filter(|at| distance(here, *at) < 90.);
    let aside = [-ahead[1], ahead[0], 0.];
    let hands = moved(moved(here, ahead, 0.65), [0., 0., 1.], 1.25);
    let chest = aimed.map_or_else(|| moved(hands, ahead, 24.), |at| moved(at, [0., 0., 1.], 1.1));
    let shot = Shot { kind: Bolt, from: hands, to: chest, colour, lasts: 0.35, size: 0.25, stream, whose };
    if let Some(Plan(kind, many, size)) = plan(ability) {
        let shot = Shot { kind, size, ..shot };
        for n in 0..many {
            let turn = n as f64;
            match kind {
                Beam => {
                    // The eyes, if there are two of them.
                    let from = if many == 2 { moved(moved(moved(here, ahead, 0.2), [0., 0., 1.], 1.68), aside, 0.07 - 0.14 * turn) } else { hands };
                    let begins = (first - 0.12).max(0.);
                    fires(begins, Shot { from, lasts: if entity_cast::held(ability) { goes_on(begins) } else { 0.7 }, ..shot });
                }
                Bolt => {
                    let wild = |much: f64| (clock::roll() - 0.5) * much;
                    let (from, to) = (moved(hands, aside, if many > 1 { 0.35 * (turn % 2. * 2. - 1.) } else { 0.25 }), if many > 4 { [chest[0] + wild(1.2), chest[1] + wild(1.2), chest[2] + wild(1.)] } else { chest });
                    // It gets there when it does something.
                    let takes = (distance(from, to) / 45.).clamp(0.16, 0.5);
                    let when = if many > 1 { lands.get(n).copied().unwrap_or(first + turn * 0.16) } else { first };
                    fires((when - takes).max(0.05), Shot { from, to, lasts: takes, whose: 0, ..shot });
                }
                Nova => drop(fires(first + 0.18 * turn, Shot { to: here, lasts: 0.7, size: size * (1. + 0.15 * turn), whose: 0, ..shot })),
                Breath => {
                    let reach = 2.2 * size;
                    let mouth = moved(moved(here, ahead, 0.35), [0., 0., 1.], 1.5);
                    let to = moved(mouth, aimed.map_or(ahead, |at| {
                        let away = distance(here, at).max(1.);
                        std::array::from_fn(|n| (at[n] - here[n]) / away)
                    }), reach);
                    let begins = (first - 0.15).max(0.);
                    fires(begins, Shot { from: mouth, to, lasts: if entity_cast::held(ability) { goes_on(begins) } else { 0.8 }, size: 0.42 * size, ..shot });
                }
                Fall => {
                    let at = aimed.unwrap_or_else(|| moved(here, ahead, 4.));
                    fires((first - 0.55).max(0.), Shot { from: [at[0] - 6. * ahead[0], at[1] - 6. * ahead[1], at[2] + 45.], to: at, lasts: 0.55, whose: 0, ..shot });
                }
                Shield => drop(fires(0.25, Shot { to: here, lasts: spell.map_or(8., |spell| spell.seconds.max(3.)), ..shot })),
                Orb => drop(fires(0., Shot { from: hands, to: here, lasts: first.max(0.4), ..shot })),
                Wave | Aura | Heat | Over => {}
            }
        }
    }
    // What costs supercharge is worth seeing: it gathers in the hands, and then it goes off.
    let Some(spell) = spell.filter(|spell| spell.supercharge && !(1_980_900_000..1_980_901_000).contains(&spell.id)) else { return };
    fires(0., Shot { kind: Orb, to: here, lasts: first.clamp(0.4, 3.), size: 0.55, ..shot });
    match spell.shape.as_str() {
        "one" | "blast" => {
            let at = aimed.unwrap_or_else(|| moved(here, ahead, 10.));
            for n in 0..3 {
                let turn = n as f64 * TAU / 3.;
                let to = if n == 0 { at } else { [at[0] + 3.2 * turn.cos(), at[1] + 3.2 * turn.sin(), at[2]] };
                fires((first - 0.6).max(0.) + 0.14 * n as f64, Shot { kind: Fall, from: [to[0] + 8. * turn.cos(), to[1] + 8. * turn.sin(), to[2] + 50.], to, lasts: 0.6, size: if n == 0 { 0.95 } else { 0.5 }, whose: 0, ..shot });
            }
        }
        "self" => {
            fires(first, Shot { kind: Nova, to: here, lasts: 0.8, size: 7., whose: 0, ..shot });
            fires(first, Shot { kind: Aura, to: here, lasts: spell.seconds.clamp(4., 15.), size: 1.5, ..shot });
        }
        _ => drop(fires(first, Shot { kind: Wave, to: here, lasts: 0.95, size: spell.radius.clamp(10., 18.), whose: 0, ..shot })),
    }
}

/// The aura the player wants around the hero, for as long as it wants it. Called every tick; `next`: when the next one begins, and the
/// one that burns now.
pub fn burns(store: &Store, here: Option<Place>, next: &mut (f64, u64)) {
    let now = clock::now();
    if now < next.0 {
        return;
    }
    let Some(here) = here.filter(|_| wants(store).1) else {
        ends(std::mem::take(&mut next.1));
        next.0 = now + 0.5;
        return;
    };
    let (colour, stream) = own_colour(store);
    next.1 = fires(0., Shot { kind: Aura, from: here, to: here, colour, lasts: AURA, size: 1.25, stream, whose: u64::from(peers::who()) });
    next.0 = now + AURA - AURA_OVER;
}

/// It is changed at once.
pub fn again(next: &mut (f64, u64)) {
    ends(std::mem::take(&mut next.1));
    next.0 = 0.;
}

/// Somebody great, for what it shoots: how large it is, its colour, and in which way the world ends when it comes (`bosses::OMENS`).
#[derive(Clone, Copy)]
pub struct Villain {
    pub wide: f64,
    pub omen: u8,
    pub colour: Colour,
    /// Seconds until then.
    pub after: f64,
    /// The player it is, or 0.
    pub whose: u64,
}

impl Villain {
    fn shot(&self, kind: Kind, from: Place, to: Place, lasts: f64, size: f64) -> Shot {
        let stream = [FIRE, SPARKS, SILK, FIRE, SILK, FIRE, SILK][usize::from(self.omen) % 7];
        Shot { kind, from, to, colour: self.colour, lasts, size, stream, whose: 0 }
    }

    fn hands(&self, at: Place, way: f64) -> Place {
        [at[0] + (0.9 + 0.5 * self.wide) * way.cos(), at[1] + (0.9 + 0.5 * self.wide) * way.sin(), at[2] + 1.35 + 0.75 * self.wide]
    }

    /// It begins: everybody sees what it gathers. The answer is what has to be ended if somebody stops it.
    pub fn begins(&self, what: Move, at: Place, place: Place, way: f64, seconds: f64) -> u64 {
        let body = 1. + 0.55 * self.wide;
        match what {
            Move::Cone => fires(0., self.shot(Orb, self.hands(at, way), at, seconds, 0.4 * body)),
            // Over its head, and it grows until it is as large as itself.
            Move::Charge => fires(0.5, self.shot(Orb, [place[0], place[1], place[2] + 3.2 + 2.1 * self.wide], place, seconds - 0.5, 1.5 * body)),
            Move::Slam | Move::Wave | Move::Rush => fires(0., self.shot(Aura, at, at, seconds, 1.7 * body)),
            Move::Rain => {
                let takes = seconds.min(0.95);
                for n in 0..4 {
                    let turn = n as f64 * TAU / 3. + 7. * clock::roll();
                    let off = if n == 0 { 0. } else { 3.5 + 3.5 * clock::roll() };
                    let to = [place[0] + off * turn.cos(), place[1] + off * turn.sin(), place[2]];
                    fires(seconds - takes + 0.12 * n as f64, self.shot(Fall, [to[0] + 22. * way.cos(), to[1] + 22. * way.sin(), to[2] + 60.], to, takes, if n == 0 { 1.25 } else { 0.7 }));
                }
                0
            }
            Move::Leap | Move::Toss | Move::Flurry => 0,
        }
    }

    /// It lands.
    pub fn lands(&self, what: Move, great: Option<&Great>, at: Place, way: f64, reach: f64, blasts: bool) {
        let along = |far: f64, up: f64, turn: f64| [at[0] + far * (way + turn).cos(), at[1] + far * (way + turn).sin(), at[2] + up];
        let hands = self.hands(at, way);
        match what {
            Move::Cone => {
                let name = great.map_or("", |great| great.1);
                let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
                if great.is_some_and(|great| crate::villains::is_of_the_eyes(great) && !great.3.is_empty()) {
                    // DCUO has a beam of its own for that one, and one is enough.
                } else if let Some(great) = great.filter(|great| crate::villains::is_of_the_eyes(great)) {
                    // As long as the head is up. Heat is red, whoever it comes from.
                    let from = [at[0] + 0.3 * way.cos(), at[1] + 0.3 * way.sin(), at[2] + 1.7 + 1.35 * self.wide];
                    let colour = if name.contains("MARTIAN") { [0.15, 1., 0.2] } else if name.contains("COLD") { [0.35, 0.8, 1.] } else { [1., 0.10, 0.035] };
                    let rises = crate::cast::length(crate::cast::number(great.2[0]).unwrap_or(0));
                    fires(self.after, Shot { colour, whose: self.whose, ..self.shot(Heat, from, along(reach, 0.25, 0.), (crate::villains::takes(great) - rises).max(0.7), 0.42 * reach) });
                } else if has(&["GUN", "BULLET", "GRENADES", "OWLARANGS", "GLOVE", "STORM"]) {
                    for n in 0..10 {
                        let to = along(reach * (0.55 + 0.45 * clock::roll()), 0.4, 0.9 * (clock::roll() - 0.5));
                        fires(self.after + 0.07 * n as f64, self.shot(Bolt, hands, to, 0.32, 0.2 + 0.05 * self.wide));
                    }
                } else if has(&["SPIKES", "CHASM"]) {
                    for n in 1..6 {
                        let far = reach * n as f64 / 5.5;
                        fires(self.after + 0.09 * n as f64, self.shot(Nova, at, along(far, 0., 0.), 0.7, 1.6 + 0.4 * far));
                    }
                } else if has(&["BEAM", "CANNON", "BLAST", "STAFF"]) {
                    fires(self.after + 0., self.shot(Beam, hands, along(reach, 0.5, 0.), 1., 0.5 + 0.16 * self.wide));
                    fires(self.after + 0.1, self.shot(Nova, at, along(reach, 0., 0.), 0.9, 6.));
                } else {
                    fires(self.after + 0., self.shot(Breath, hands, along(reach, 0.3, 0.), 1.05, 0.46 * reach));
                }
            }
            Move::Rush => {
                fires(self.after + 0., self.shot(Beam, along(0.5, 1.1, 0.), along(reach, 1.1, 0.), 0.5, 0.6 + 0.25 * self.wide));
                fires(self.after + 0.05, self.shot(Nova, at, along(reach, 0., 0.), 0.8, 7.));
            }
            Move::Wave => drop(fires(self.after + 0., self.shot(Wave, at, at, 1.1, reach))),
            Move::Charge => {
                fires(self.after + 0., self.shot(Wave, at, at, 1.4, reach.min(60.)));
                fires(self.after + 0., self.shot(Nova, at, at, 1.1, reach.min(26.)));
            }
            Move::Slam | Move::Leap => {
                fires(self.after + 0., self.shot(Nova, at, at, 0.85, reach));
                if blasts {
                    fires(self.after + 0.05, self.shot(Wave, at, at, 1.2, 1.4 * reach));
                }
            }
            Move::Toss => drop(fires(self.after + 0., self.shot(Nova, at, hands, 0.55, 3.5 + self.wide))),
            Move::Flurry => drop(fires(self.after + 0., self.shot(Nova, at, moved(hands, [way.cos(), way.sin(), 0.], 1.), 0.4, 2. + 0.6 * self.wide))),
            // It came down by itself.
            Move::Rain => {}
        }
    }
}

/// For a look at them: one after the other before the hero.
pub fn shows(store: &Store, here: Place, facing: Place, which: usize) -> Result<(), String> {
    const KINDS: [Kind; 9] = [Beam, Bolt, Nova, Breath, Orb, Fall, Wave, Aura, Shield];
    let kind = *KINDS.get(which).ok_or("there is no such one")?;
    let (colour, stream) = own_colour(store);
    let hands = moved([here[0], here[1], here[2] + 1.25], facing, 0.7);
    let to = moved(here, facing, 14.);
    let (from, to, size, lasts) = match kind {
        Beam => (hands, [to[0], to[1], to[2] + 1.1], 0.25, 1.5),
        Bolt => (hands, [to[0], to[1], to[2] + 1.1], 0.3, 0.8),
        Breath => (hands, [to[0], to[1], to[2] + 0.8], 5., 1.5),
        Orb => ([to[0], to[1], to[2] + 3.], to, 1.4, 3.),
        Fall => ([to[0] + 10., to[1], to[2] + 50.], to, 1., 1.),
        Nova => (to, to, 8., 1.),
        Wave => (to, to, 20., 1.6),
        _ => (here, here, if kind == Shield { 1.75 } else { 1.3 }, 4.),
    };
    fires(0., Shot { kind, from, to, colour, lasts, size, stream, whose: if matches!(kind, Aura | Shield) { u64::from(peers::who()) } else { 0 } });
    Ok(())
}

/// Where the ground is there, for what bursts on it.
pub fn ground(map: &str, at: Place) -> Place {
    heights::of(map).and_then(|city| city.ground(at, 3.)).map_or(at, |ground| [at[0], at[1], ground])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that would never end is either drawn, or switched on and off again.
    #[test]
    fn whatever_flies_is_drawn() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        if !world.join("baked/spells.json").is_file() {
            return;
        }
        crate::data::set_folder(world);
        let kind = |ability: u32| plan(ability).map(|plan| plan.0);
        // Geiger Beam, Nuclear Blast, Tesla Ball, Freeze Ray, Divine Light, Photon Blast, Smite.
        assert_eq!([1_980_000_004, 1_980_000_001, 1_980_000_102, 1_980_001_201, 1_980_000_905, 1_980_000_608, 1_980_509_000].map(kind), [Some(Beam), Some(Bolt), Some(Bolt), Some(Beam), Some(Breath), Some(Beam), Some(Bolt)]);
        // Bullet Frenzy comes as many of them; what protects the hero, and the gloves of light, are DCUO's own.
        assert_eq!(plan(1_980_001_006), Some(Plan(Bolt, 9, 0.09)));
        assert_eq!([1_980_000_403, 1_980_000_204, 1_980_000_303].map(kind), [None; 3]);
        for set in spells::sets() {
            for spell in &set.abilities {
                println!("{:12} {:28} {:8} {:?}{}", set.name, spell.name, spell.shape, plan(spell.id), if entity_cast::never_ends(spell.cast.as_bytes()) { "" } else { "  (ends by itself)" });
            }
        }
    }

    #[test]
    fn one_that_is_stopped_never_comes() {
        let shot = Shot { kind: Orb, from: [0.; 3], to: [0.; 3], colour: [1.; 3], lasts: 5., size: 1., stream: 0, whose: 0 };
        let (now, later) = (fires(0., shot), fires(30., shot));
        assert!(now != later && mine().iter().any(|one| one.0 == now) && !mine().iter().any(|one| one.0 == later));
        ends(later);
        ends(now);
        let said = mine();
        assert!(said.iter().any(|one| one.1 == Over as u8 && one.8 == now));
        assert!(!ALL.lock().unwrap().iter().any(|one| one.1.0 == later));
        // Numbers a float can hold.
        assert!(now < 1 << 53);
    }
}
