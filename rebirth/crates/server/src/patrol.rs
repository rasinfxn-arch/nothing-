//! A hero's life in the city, for playing a role: crimes to stop while on patrol, arrests, cash and a name for it, a civilian
//! look to change into, somebody to have along, and guests for the places one goes out to.
//!
//! None of this is DCUO's. The fights are `arena`'s; where a crime happens is one of the places where one can sit
//! (`roles::SEATS`), since those stand on the ground where people are. The game's layer shows what is going on (`said`).
use crate::arena::{self, Sort};
use crate::avatar;
use crate::bag::{self, Bag};
use crate::cast::{self, Guise};
use crate::character::Appearance;
use crate::{clock, might, styles};
use crate::conn::Conn;
use crate::roles::SEATS;
use crate::store::Store;
use crate::wire::Wire;
use crate::world_script::{ALIVE, REMOVED};
use rusqlite::params;
use serde_json::{json, Value as Json};
use std::rc::Rc;

/// Crimes stopped, arrests made and cash earned by one hero, and whether it is on patrol.
const LIFE: (&str, &str) = ("patrol", "(slot INTEGER PRIMARY KEY, on_duty INTEGER NOT NULL DEFAULT 0, solved INTEGER NOT NULL DEFAULT 0, arrests INTEGER NOT NULL DEFAULT 0, earned INTEGER NOT NULL DEFAULT 0)");
/// A hero's two looks, as they are kept: "suit" and "civilian"; and which it wears.
const OUTFITS: (&str, &str) = ("outfit", "(slot INTEGER NOT NULL, look TEXT NOT NULL, kept BLOB NOT NULL, PRIMARY KEY (slot, look))");
const WEARS: (&str, &str) = ("outfit_now", "(slot INTEGER PRIMARY KEY, look TEXT NOT NULL)");
pub const SUIT: &str = "suit";
pub const CIVILIAN: &str = "civilian";

/// What the scanner says, how many there are, times the usual health, and whether a villain leads them.
const CRIMES: [(&str, usize, i64, bool); 8] = [
    ("Mugging in progress", 3, 1, false), ("Store robbery", 4, 1, false), ("Gang fight", 6, 1, false), ("Armed goons on the street", 5, 2, false), ("Car thieves", 3, 1, false),
    ("Bank robbery", 6, 2, false), ("Villain sighted", 3, 2, true), ("Hostage situation", 5, 2, false),
];
/// Who does it: (what one of them is called, their bodies). All of these were looked at in the game.
pub const GANGS: [(&str, &[usize]); 6] = [
    ("Street Thug", &[283, 284, 285, 454]), ("Mobster", &[166, 167, 181, 555]), ("Escaped Prisoner", &[274, 247, 377]), ("Joker's Clown", &[599, 600]), ("League Assassin", &[727, 290, 520, 522, 521]), ("Freeze's Henchman", &[443, 467, 444]),
];
/// Names in the game's own files (`cast-names.json` begins with these), and what we call them.
const VILLAINS: [(&str, &str); 6] = [("Joker", "The Joker"), ("Bizarro", "Bizarro"), ("Lady Shiva", "Lady Shiva"), ("Talia", "Talia al Ghul"), ("The Trickster", "The Trickster"), ("General Zod", "General Zod")];
pub const SIDEKICKS: [(&str, &str); 10] = [
    ("Blackcanary", "Black Canary"), ("Greenarrow", "Green Arrow"), ("Supergirl", "Supergirl"), ("Batman", "Batman"), ("Huntress", "Huntress"), ("Hawkgirl", "Hawkgirl"), ("The Flash", "The Flash"), ("Superman", "Superman"), ("Kilowog", "Kilowog"),
    ("Superboy Symbol", "Superboy"),
];
/// Where one goes out to: (what sort of place, [(its name, its map)]).
pub const OUTINGS: [(&str, &[(&str, &str)]); 4] = [
    ("Food, drinks and music", &[("Diner", "PLAYROOMS/MPYR0235/MPYR0235"), ("Night Club", "PLAYROOMS/MPYR0105/MPYR0105"), ("Iceberg Lounge", "PLAYROOMS/MPYR0254/MPYR0254"), ("Taproom", "PLAYROOMS/MPYR0134/MPYR0134"), ("Symphony Hall", "PLAYROOMS/MPYR0116/MPYR0116"), ("Art Museum", "PLAYROOMS/MPYR0201/MPYR0201")]),
    ("Work and the law", &[("Front Desk", "PLAYROOMS/MPYR0153/MPYR0153"), ("Prison", "LOCALES/MLOC139/MLOC139"), ("Arkham Asylum", "LOCALES/MLOC107/MLOC107"), ("Medical Wing", "PLAYROOMS/MPYR0213/MPYR0213"), ("Parking Garage", "PLAYROOMS/MPYR0216/MPYR0216"), ("Cathedral", "PLAYROOMS/MPYR0343/MPYR0343")]),
    ("Homes", &[("Penthouse", "HIDEOUTS/MHDT0110/MHDT0110"), ("Mansion with a Cave", "HIDEOUTS/MHDT0126/MHDT0126"), ("Cabin", "PLAYROOMS/MPYR0275/MPYR0275")]),
    ("Headquarters", &[("League Hall", "HIDEOUTS/MHDT0120/MHDT0120"), ("Batcave", "LOCALES/MLOC109/MLOC109")]),
];
/// The city's people, by their bodies. Looked at in the game: most of its citizens have no animations at all and would stand there
/// with their arms out.
pub const GUESTS: [usize; 13] = [136, 262, 275, 276, 277, 278, 301, 303, 179, 180, 890, 411, 265];
const NAMES: [&str; 24] = ["Maria", "Tony", "Grace", "Marcus", "Elena", "Ray", "Priya", "Sam", "Nadia", "Victor", "Joy", "Frank", "Lucy", "Omar", "Kim", "Pete", "Dana", "Leo", "Ruth", "Carl", "Ines", "Walt", "Mona", "Gus"];
/// Ranks by crimes stopped.
const RANKS: [(i64, &str); 6] = [(0, "Rookie"), (3, "Local Hero"), (10, "City Protector"), (25, "Headliner"), (50, "Icon"), (100, "Legend")];

/// Meters: how far away a crime can be, and from where on whoever does it can be met.
const NEAR: f64 = 45.;
const FAR: f64 = 320.;
const MEET: f64 = 220.;
/// Seconds: until the next one, until they get away, and how long whoever was beaten lies there to be arrested.
const QUIET: f64 = 35.;
const LASTS: f64 = 420.;
const LIES: f64 = 35.;
/// How near one has to be to arrest somebody.
const REACH: f64 = 3.2;
const PAYS: i64 = 120;
const ARREST_PAYS: i64 = 80;
/// Points of might for each of them that was stopped, and for an arrest.
const MIGHT: i64 = 30;
const ARREST_MIGHT: i64 = 10;

struct Call {
    title: String,
    at: [f64; 3],
    since: f64,
    many: usize,
    strength: i64,
    villain: Option<(&'static str, &'static str)>,
    /// Those who do it, once somebody came.
    who: Vec<i64>,
    /// All of them were beaten, then.
    over: Option<f64>,
}

pub struct Patrol {
    store: Rc<Store>,
    call: Option<Call>,
    next: f64,
    map: Vec<u8>,
    /// What the player is told, and until when.
    note: Option<(String, f64)>,
    /// Changes: with it the same numbers are not drawn twice.
    count: u64,
    looked: f64,
}

pub fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The ground before a seat: a bit of room for whoever stands there.
pub fn before(seat: &[f32; 7]) -> [f64; 3] {
    let (s, c) = f64::from(seat[3]).to_radians().sin_cos();
    [f64::from(seat[0]) + 0.95 * c, f64::from(seat[1]) + 0.95 * s, f64::from(seat[6])]
}

/// Somebody of the cast whose name in the files begins so.
fn model(name: &str) -> Option<usize> {
    let fits = |known: &str| known == name || known.strip_prefix(name).and_then(|rest| rest.strip_prefix(' ')).is_some_and(|rest| rest.starts_with(|letter: char| letter.is_ascii_digit()));
    let mut all: Vec<usize> = cast::models().into_iter().filter(|model| cast::guise(*model, 0, Some(true)).is_some_and(|guise| fits(guise.name()))).collect();
    all.sort_unstable();
    all.first().copied()
}

/// The body of one of the city's people, another one every time.
pub fn somebody() -> Option<usize> {
    let body = *clock::pick(&crate::citizens::PEOPLE);
    cast::guise(body, 0, Some(true)).map(|_| body)
}

pub fn rank(solved: i64) -> &'static str {
    RANKS.iter().rev().find(|rank| solved >= rank.0).map_or("Rookie", |rank| rank.1)
}

impl Patrol {
    pub fn new(store: Rc<Store>) -> Self {
        store.tables(&[LIFE, OUTFITS, WEARS]);
        Self { store, call: None, next: 0., map: Vec::new(), note: None, count: 0, looked: 0. }
    }

    /// (on patrol, crimes stopped, arrests, cash earned)
    fn life(&self) -> (bool, i64, i64, i64) {
        self.store.one::<(i64, i64, i64, i64)>("SELECT on_duty,solved,arrests,earned FROM patrol WHERE slot=?", [self.store.slot()]).map_or((false, 0, 0, 0), |row| (row.0 != 0, row.1, row.2, row.3))
    }

    fn add(&self, what: &str, much: i64) {
        self.store.run("INSERT OR IGNORE INTO patrol(slot) VALUES (?)", [self.store.slot()]);
        self.store.run(&format!("UPDATE patrol SET {what}={what}+? WHERE slot=?"), params![much, self.store.slot()]);
    }

    fn tell(&mut self, what: impl Into<String>) {
        self.note = Some((what.into(), clock::now() + 5.));
    }

    /// A number below `many`, another one every time.
    fn chance(&mut self, many: usize) -> usize {
        self.count += 1;
        // Mixed from the clock and a count: nobody has to be able to repeat it.
        let mut n = (clock::now() * 1000.) as u64 ^ self.count.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        n = (n ^ n >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ n >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((n ^ n >> 31) % many.max(1) as u64) as usize
    }

    pub fn on_duty(&mut self, yes: bool) {
        self.store.run("INSERT OR IGNORE INTO patrol(slot) VALUES (?)", [self.store.slot()]);
        self.store.run("UPDATE patrol SET on_duty=? WHERE slot=?", params![i64::from(yes), self.store.slot()]);
        self.next = clock::now() + 4.;
        if yes {
            self.tell("You're on patrol. Listen to the scanner.");
        } else {
            self.forget();
            self.tell("Your patrol is over.");
        }
    }

    /// Whoever belongs to the crime goes, and it with them.
    fn forget(&mut self) {
        if let Some(call) = self.call.take() {
            for ordinal in call.who {
                remove(&self.store, ordinal);
            }
        }
    }

    /// Where something can happen: on the ground, not too near and not too far.
    fn spot(&mut self, map: &[u8], here: [f64; 3]) -> [f64; 3] {
        let name = String::from_utf8_lossy(map).to_uppercase();
        let some: Vec<[f64; 3]> = SEATS.get(&name).into_iter().flatten().map(before).filter(|at| (NEAR..FAR).contains(&far(*at, here)) && (at[2] - here[2]).abs() < 60.).collect();
        if some.is_empty() {
            // Nothing is known of this map but where the hero stands.
            let angle = self.chance(360) as f64;
            return [here[0] + 14. * angle.to_radians().cos(), here[1] + 14. * angle.to_radians().sin(), here[2]];
        }
        let n = self.chance(some.len());
        some[n]
    }

    fn begin(&mut self, map: &[u8], here: [f64; 3]) {
        let (title, many, strength, led) = CRIMES[self.chance(CRIMES.len())];
        let villain = led.then(|| VILLAINS[self.chance(VILLAINS.len())]).filter(|villain| model(villain.0).is_some());
        let title = villain.map_or(title.to_owned(), |villain| format!("{} sighted", villain.1));
        let at = self.spot(map, here);
        self.tell(format!("Police scanner: {title}"));
        self.call = Some(Call { title, at, since: clock::now(), many, strength, villain, who: Vec::new(), over: None });
    }

    /// Puts them there, in a ring around the spot, looking out.
    fn meet(&mut self) {
        let (called, bodies) = GANGS[self.chance(GANGS.len())];
        let Some((many, strength, at, villain)) = self.call.as_ref().map(|call| (call.many, call.strength, call.at, call.villain)) else { return };
        let mut who = Vec::new();
        for n in 0..many {
            let angle = n as f64 * std::f64::consts::TAU / many as f64;
            let spot = [at[0] + 2.2 * angle.cos(), at[1] + 2.2 * angle.sin(), at[2]];
            let body = bodies[self.chance(bodies.len())];
            if let Ok(ordinal) = arena::place(&self.store, (body, 0), Sort::Enemy, 1, spot, angle, called) {
                // Some have more health, but nobody hits harder: there are many of them.
                arena::toughen(&self.store, ordinal, strength);
                arena::learns(&self.store, ordinal, &styles::hits(&[if n % 2 == 0 { styles::BRUTE } else { styles::MARTIAL }]));
                who.push(ordinal);
            }
        }
        if let Some((body, called)) = villain.and_then(|villain| Some((model(villain.0)?, villain.1))) {
            if let Ok(ordinal) = arena::place(&self.store, (body, 0), Sort::Enemy, 2, at, 0., called) {
                arena::toughen(&self.store, ordinal, 14);
                who.push(ordinal);
            }
        }
        // As many as the game takes can be here already.
        self.call = self.call.take().filter(|_| !who.is_empty()).map(|call| Call { who, ..call });
    }

    /// Ten times a second. Messages for the hero's game.
    pub fn tick(&mut self, conn: &Conn) -> Vec<Vec<u8>> {
        let now = clock::now();
        if now - self.looked < 0.25 {
            return Vec::new();
        }
        self.looked = now;
        if self.note.as_ref().is_some_and(|note| now >= note.1) {
            self.note = None;
        }
        let Some(location) = conn.location.as_ref().filter(|_| conn.hero_sent) else { return Vec::new() };
        if self.map != location.map {
            self.map = location.map.clone();
            self.forget();
            self.next = now + 12.;
        }
        if !self.life().0 {
            return Vec::new();
        }
        let here = location.at.map(|bits| f64::from(f32::from_bits(bits)));
        let Some(call) = &self.call else {
            if now >= self.next {
                let map = self.map.clone();
                self.begin(&map, here);
            }
            return Vec::new();
        };
        if let Some(over) = call.over {
            if now - over > LIES || call.who.iter().all(|ordinal| state(&self.store, *ordinal).is_none_or(|state| state == REMOVED)) {
                self.forget();
                self.next = now + QUIET;
            }
            return Vec::new();
        }
        if call.who.is_empty() {
            if far(call.at, here) < MEET {
                self.meet();
            } else if now - call.since > LASTS {
                self.call = None;
                self.next = now + QUIET;
                self.tell("They got away.");
            }
            return Vec::new();
        }
        if call.who.iter().any(|ordinal| state(&self.store, *ordinal) == Some(ALIVE)) {
            return Vec::new();
        }
        if call.who.iter().all(|ordinal| state(&self.store, *ordinal).is_none()) {
            // Nobody was beaten: they were all sent away.
            self.call = None;
            self.next = now + QUIET;
            return Vec::new();
        }
        let (title, who, pays) = (call.title.clone(), call.who.len(), PAYS * call.who.len() as i64 * if call.villain.is_some() { 3 } else { 1 });
        if let Some(call) = &mut self.call {
            call.over = Some(now);
        }
        let before = rank(self.life().1);
        self.add("solved", 1);
        let (_, solved, ..) = self.life();
        self.tell(if rank(solved) != before { format!("Stopped: {title}. You're a {} now!", rank(solved)) } else { format!("Stopped: {title}. +${pays}. Make your arrests!") });
        self.grow(MIGHT * who as i64);
        self.pay(pays)
    }

    /// The hero grows with it. A new level is worth a word.
    pub fn grow(&mut self, points: i64) {
        if let Some(level) = might::earn(&self.store, points) {
            self.tell(format!("MIGHT LEVEL {level}! You hit harder and take less."));
        }
    }

    pub fn pay(&self, much: i64) -> Vec<Vec<u8>> {
        let slot = self.store.slot();
        self.add("earned", much);
        self.store.run("INSERT INTO purse VALUES (?,?) ON CONFLICT(slot) DO UPDATE SET cash=cash+excluded.cash", params![slot, much]);
        let cash = self.store.one::<(i64,)>("SELECT cash FROM purse WHERE slot=?", [slot]).map_or(0, |row| row.0);
        vec![avatar::change(avatar::key(&self.store.character(2)), bag::PART, Bag::cash_change(cash.max(0) as u64))]
    }

    /// Somebody who lies there and can be arrested from where the hero is.
    fn beaten(&self, here: [f64; 3]) -> Option<i64> {
        let call = self.call.as_ref()?;
        call.who.iter().copied().filter(|ordinal| state(&self.store, *ordinal).is_some_and(|state| state != ALIVE && state != REMOVED)).filter_map(|ordinal| Some((ordinal, far(place(&self.store, ordinal)?, here)))).filter(|one| one.1 < REACH).min_by(|a, b| a.1.total_cmp(&b.1)).map(|one| one.0)
    }

    pub fn arrest(&mut self, conn: &Conn) -> Result<Vec<Vec<u8>>, String> {
        let here = conn.location.as_ref().ok_or("nobody is in the world")?.at.map(|bits| f64::from(f32::from_bits(bits)));
        let who = self.beaten(here).ok_or("there is nobody to arrest here")?;
        remove(&self.store, who);
        self.add("arrests", 1);
        self.tell(format!("Arrested. +${ARREST_PAYS}"));
        self.grow(ARREST_MIGHT);
        Ok(self.pay(ARREST_PAYS))
    }

    /// Somebody walks along with the hero, and one at a time.
    pub fn sidekick(&mut self, name: Option<&str>, here: [f64; 3], facing: [f64; 3]) -> Result<(), String> {
        for (ordinal,) in self.store.rows::<(i64,)>("SELECT ordinal FROM arena_who WHERE slot=? AND sort=2", [self.store.slot()]) {
            remove(&self.store, ordinal);
        }
        let Some(name) = name else { return Ok(()) };
        let known = SIDEKICKS.iter().find(|one| one.1 == name).ok_or("there is nobody like that")?;
        let ahead = facing[1].atan2(facing[0]);
        let beside = [here[0] + 2. * (ahead - 1.).cos(), here[1] + 2. * (ahead - 1.).sin(), here[2]];
        arena::place(&self.store, (model(known.0).ok_or("there is nobody like that")?, 0), Sort::Friend, 5, beside, ahead, known.1)?;
        self.tell(format!("{name} is with you."));
        Ok(())
    }

    /// People for a place one goes out to: they stand where one can sit, near the hero.
    pub fn guests(&mut self, map: &[u8], here: [f64; 3]) -> Result<usize, String> {
        let name = String::from_utf8_lossy(map).to_uppercase();
        let mut spots: Vec<[f64; 3]> = SEATS.get(&name).into_iter().flatten().map(before).filter(|at| (2.5..45.).contains(&far(*at, here)) && (at[2] - here[2]).abs() < 4.).collect();
        if spots.is_empty() {
            spots = (0..8).map(|n| (n as f64 * 45.).to_radians()).map(|angle| [here[0] + 6. * angle.cos(), here[1] + 6. * angle.sin(), here[2]]).collect();
        }
        let mut came = 0;
        while came < 12 && !spots.is_empty() {
            let at = spots.swap_remove(self.chance(spots.len()));
            // Not two on one spot.
            spots.retain(|other| far(*other, at) > 1.4);
            let Some(model) = somebody() else { break };
            let (angle, name) = ((self.chance(360) as f64).to_radians(), NAMES[self.chance(NAMES.len())]);
            let Ok(ordinal) = arena::place(&self.store, (model, 0), Sort::Dummy, 1, at, angle, name) else { break };
            // Nobody's enemy, and with moves for standing around: these bodies have none.
            arena::flees(&self.store, ordinal);
            arena::learns(&self.store, ordinal, &styles::hits(&[styles::MARTIAL]));
            came += 1;
        }
        Ok(came)
    }

    /// What the hero has in its purse, and what the city calls it.
    pub fn purse(&self) -> (i64, &'static str) {
        (self.store.one::<(i64,)>("SELECT cash FROM purse WHERE slot=?", [self.store.slot()]).map_or(0, |row| row.0), rank(self.life().1))
    }

    /// Cash that comes from somebody or goes to somebody: it was not earned.
    pub fn moves(&self, much: i64) -> Vec<Vec<u8>> {
        let slot = self.store.slot();
        self.store.run("INSERT INTO purse VALUES (?,?) ON CONFLICT(slot) DO UPDATE SET cash=cash+excluded.cash", params![slot, much]);
        vec![avatar::change(avatar::key(&self.store.character(2)), bag::PART, Bag::cash_change(self.purse().0.max(0) as u64))]
    }

    /// Some of the hero's cash is gone.
    pub fn lose(&self, share: f64) -> Vec<Vec<u8>> {
        let slot = self.store.slot();
        let cash = self.store.one::<(i64,)>("SELECT cash FROM purse WHERE slot=?", [slot]).map_or(0, |row| row.0);
        let left = (cash as f64 * (1. - share)) as i64;
        self.store.run("UPDATE purse SET cash=? WHERE slot=?", params![left, slot]);
        vec![avatar::change(avatar::key(&self.store.character(2)), bag::PART, Bag::cash_change(left.max(0) as u64))]
    }

    /// Keeps what the hero wears now as one of its two looks.
    pub fn keep(&mut self, look: &str) -> Result<(), String> {
        if ![SUIT, CIVILIAN].contains(&look) {
            return Err("there is no such look".into());
        }
        let mut kept = Vec::new();
        self.store.character(2).appearance.put(&mut kept);
        self.store.run("INSERT OR REPLACE INTO outfit VALUES (?,?,?)", params![self.store.slot(), look, kept]);
        self.store.run("INSERT OR REPLACE INTO outfit_now VALUES (?,?)", params![self.store.slot(), look]);
        self.tell(if look == SUIT { "Saved as your hero suit." } else { "Saved as your civilian look." });
        Ok(())
    }

    fn kept(&self, look: &str) -> Option<Appearance> {
        let (kept,) = self.store.one::<(Vec<u8>,)>("SELECT kept FROM outfit WHERE slot=? AND look=?", params![self.store.slot(), look])?;
        Appearance::take(&mut crate::codec::Read::new(&kept))
    }

    fn wears(&self) -> String {
        self.store.one::<(String,)>("SELECT look FROM outfit_now WHERE slot=?", [self.store.slot()]).map_or(SUIT.to_owned(), |row| row.0)
    }

    /// Changes into the other look. What it holds in its hands stays.
    pub fn change(&mut self) -> Result<(), String> {
        let (now, slot) = (self.wears(), self.store.slot());
        let other = if now == SUIT { CIVILIAN } else { SUIT };
        let Some(mut look) = self.kept(other) else {
            return Err(if other == CIVILIAN { "dress up as a civilian in DCUO's Style menu first, then press Save as Civilian".into() } else { "save your hero suit first".to_owned() });
        };
        let mut record = self.store.character(2);
        // What it wears now comes back next time, with whatever was changed about it in between.
        let mut kept = Vec::new();
        record.appearance.put(&mut kept);
        self.store.run("INSERT OR REPLACE INTO outfit VALUES (?,?,?)", params![slot, now, kept]);
        for hand in [13, 17] {
            if let (Some(new), Some(old)) = (look.pieces.get_mut(hand), record.appearance.pieces.get(hand)) {
                *new = old.clone();
            }
        }
        record.appearance = look;
        self.store.save_character(&record);
        self.store.run("INSERT OR REPLACE INTO outfit_now VALUES (?,?)", params![slot, other]);
        self.tell(if other == CIVILIAN { "Nobody knows it's you." } else { "Suited up." });
        Ok(())
    }

    /// What the layer shows: the crime and where it is, whether somebody can be arrested here, and a line of text.
    pub fn said(&self, conn: &Conn) -> Json {
        let here = conn.location.as_ref().map(|location| location.at.map(|bits| f64::from(f32::from_bits(bits))));
        let call = self.call.as_ref().filter(|call| call.over.is_none()).map(|call| {
            // Once they are met it points at the nearest of them.
            let nearest = here.and_then(|here| call.who.iter().filter(|ordinal| state(&self.store, **ordinal) == Some(ALIVE)).filter_map(|ordinal| place(&self.store, *ordinal)).min_by(|a, b| far(*a, here).total_cmp(&far(*b, here))));
            json!([call.title, nearest.unwrap_or(call.at), call.who.iter().filter(|ordinal| state(&self.store, **ordinal) == Some(ALIVE)).count()])
        });
        json!({ "call": call, "arrest": here.is_some_and(|here| self.beaten(here).is_some()), "note": self.note.as_ref().map(|note| &note.0) })
    }

    /// Whether there is anything for `said` to say.
    pub fn is_quiet(&self) -> bool {
        self.call.is_none() && self.note.is_none()
    }

    /// For the menu's page.
    pub fn state(&self) -> Json {
        let (on, solved, arrests, earned) = self.life();
        json!({ "on": on, "solved": solved, "arrests": arrests, "earned": earned, "rank": rank(solved), "wears": self.wears(), "looks": [self.kept(SUIT).is_some(), self.kept(CIVILIAN).is_some()], "sidekicks": SIDEKICKS.map(|one| one.1), "outings": OUTINGS, "might": might::state(&self.store) })
    }

    /// For what the hero looks like now: nobody else's guise.
    pub fn body(&self, guise: Option<&Guise>, ways: &avatar::Ways) -> Vec<u8> {
        avatar::become_somebody(&self.store.character(2), self.store.choices(), guise, ways)
    }
}

pub fn state(store: &Store, ordinal: i64) -> Option<i64> {
    store.one::<(i64,)>("SELECT state FROM arena_npc WHERE npc=? AND slot=?", params![ordinal, store.slot()]).map(|row| row.0)
}

pub fn place(store: &Store, ordinal: i64) -> Option<[f64; 3]> {
    store.one::<(f64, f64, f64)>("SELECT x,y,z FROM arena_npc WHERE npc=? AND slot=?", params![ordinal, store.slot()]).map(|row| [row.0, row.1, row.2])
}

pub fn remove(store: &Store, ordinal: i64) {
    let _ = store.all(|| {
        store.run("DELETE FROM arena_who WHERE ordinal=?", [ordinal]);
        store.run("DELETE FROM arena_more WHERE ordinal=?", [ordinal]);
        store.run("DELETE FROM arena_npc WHERE npc=?", [ordinal]);
        store.run("DELETE FROM tutorial_actor WHERE actor=?", [ordinal]);
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Location;
    use crate::world_script::DEAD;

    #[test]
    fn a_patrol_from_the_scanner_to_the_arrest() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        // Everybody we name is in the game.
        for (name, called) in VILLAINS.iter().chain(&SIDEKICKS) {
            assert!(model(name).is_some(), "{called}");
        }
        assert!(GUESTS.iter().all(|body| cast::guise(*body, 0, Some(true)).is_some_and(|guise| guise.is_person())));
        for (called, bodies) in GANGS {
            let idle: Vec<_> = bodies.iter().filter(|body| cast::guise(**body, 0, Some(true)).is_none_or(|guise| !guise.fights())).collect();
            println!("{called}: without a move of their own {idle:?}");
            assert!(bodies.iter().all(|body| cast::guise(*body, 0, Some(true)).is_some_and(|guise| guise.is_person())), "{called}");
        }
        let path = std::env::temp_dir().join(format!("patrol-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        store.tables(&[("purse", "(slot INTEGER PRIMARY KEY, cash INTEGER NOT NULL)")]);
        let (mut patrol, mut conn) = (Patrol::new(store.clone()), Conn::new(20904, 1, 0.));
        let put = |conn: &mut Conn, at: [f64; 3]| conn.location = Some(Location { map: b"METROPOLIS/MMET101/MMET101".to_vec(), at: at.map(|part| (part as f32).to_bits()), facing: [1f32.to_bits(), 0, 0] });
        let bench = before(&SEATS["METROPOLIS/MMET101/MMET101"][0]);
        put(&mut conn, bench);
        conn.hero_sent = true;
        // Off patrol nothing ever happens.
        patrol.next = 0.;
        patrol.tick(&conn);
        assert!(patrol.call.is_none());
        patrol.on_duty(true);
        (patrol.next, patrol.looked) = (0., 0.);
        patrol.tick(&conn);
        let call = patrol.call.as_ref().expect("a crime");
        let (at, away) = (call.at, far(call.at, [bench[0], bench[1], 0.]));
        assert!((NEAR..FAR).contains(&away) && call.who.is_empty(), "{away}");
        assert!(patrol.said(&conn)["call"][0].is_string());
        // They are there once the hero comes near.
        put(&mut conn, at);
        patrol.looked = 0.;
        patrol.tick(&conn);
        let who = patrol.call.as_ref().unwrap().who.clone();
        assert!(who.len() >= 3 && who.iter().all(|one| state(&store, *one) == Some(ALIVE) && far(place(&store, *one).unwrap(), at) < 12.), "{who:?}");
        // Beaten: cash, and somebody to arrest, each once.
        for one in &who {
            store.run("UPDATE arena_npc SET state=?, x=?, y=?, z=? WHERE npc=?", params![DEAD, at[0], at[1], at[2], one]);
        }
        patrol.looked = 0.;
        assert_eq!(patrol.tick(&conn).len(), 1);
        assert_eq!(patrol.life().1, 1);
        let cash = || store.one::<(i64,)>("SELECT cash FROM purse", ()).unwrap().0;
        assert!(cash() >= PAYS * who.len() as i64 && patrol.said(&conn)["arrest"] == json!(true));
        let before = cash();
        for _ in &who {
            patrol.arrest(&conn).unwrap();
        }
        assert!(patrol.arrest(&conn).is_err() && cash() == before + ARREST_PAYS * who.len() as i64 && patrol.life().2 == who.len() as i64);
        patrol.looked = 0.;
        patrol.tick(&conn);
        assert!(patrol.call.is_none() && patrol.next > clock::now() + 20.);
        // A civilian look, and back; what is in the hands stays.
        assert!(patrol.change().is_err());
        patrol.keep(SUIT).unwrap();
        let mut record = store.character(2);
        record.appearance.palette = vec![[1, 2, 3]];
        store.save_character(&record);
        patrol.keep(CIVILIAN).unwrap();
        patrol.change().unwrap();
        assert_ne!(store.character(2).appearance.palette, vec![[1, 2, 3]]);
        patrol.change().unwrap();
        assert_eq!(store.character(2).appearance.palette, vec![[1, 2, 3]]);
        // Company and guests.
        patrol.sidekick(Some("Black Canary"), at, [1., 0., 0.]).unwrap();
        patrol.sidekick(Some("Batman"), at, [1., 0., 0.]).unwrap();
        assert_eq!(store.one::<(i64,)>("SELECT COUNT(*) FROM arena_who WHERE sort=2", ()).unwrap().0, 1);
        assert!(patrol.guests(b"PLAYROOMS/MPYR0235/MPYR0235", [-4., -26., 4.]).unwrap() >= 5);
        assert_eq!((rank(0), rank(10), rank(5000)), ("Rookie", "City Protector", "Legend"));
        drop((patrol, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
