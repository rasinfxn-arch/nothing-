//! A player who has become one of the bosses: its body and its size, its great moves by button, its song. In the others' games it is an
//! enemy: they can aim at it and hurt it, and its health is the player's. (A part of `bosses`, whose numbers all of this goes by.)
//!
//! Its hero is no longer shown there as a hero, but under the number of somebody of the arena (`Played`): what DCUO does with
//! enemies works on it by itself, and it still moves as the player moves it.
//!
//! It can also be one of the heroes (`villains::legends`). That one is on everybody's side: nobody aims at it, no sky burns, and the
//! villains come for it as they do for the player's own hero.
use super::*;
use crate::villains::USUAL;

/// So long it lies there once it was beaten, until the player is a hero again.
const LIES: f64 = 4.;
/// A plain hit of a boss does so many times as much to a hero, by its tier.
const PUNCHES: [i64; 5] = [1, 2, 2, 3, 4];
/// How far ahead somebody is meant by a move that goes to a place, and half of how wide that is, in radians.
const MEANS: (f64, f64) = (48., 1.);
/// Without anybody there it goes this far ahead.
const AHEAD: f64 = 18.;
/// This share of its health lost while it gathers everything it has stops it.
const STOPS_IT: f64 = 0.03;
/// Which of them come first on the player's bar: the first four are those of the left trigger.
const ORDER: [Move; 9] = [Move::Slam, Move::Rush, Move::Toss, Move::Leap, Move::Cone, Move::Wave, Move::Rain, Move::Flurry, Move::Charge];
pub const PLACES: usize = 8;
/// The last number a server has for its people is for its player.
const NUMBER: i64 = arena::EACH - 1;
const BEFORE: (&str, &str) = ("boss_form", "(slot INTEGER PRIMARY KEY, maximum INTEGER NOT NULL)");

/// Seconds until it can do that again.
fn rests(what: Move) -> f64 {
    match what {
        Move::Slam | Move::Rush => 5.,
        Move::Leap | Move::Cone => 6.,
        Move::Wave | Move::Toss => 7.,
        Move::Rain => 9.,
        Move::Flurry => 4.,
        Move::Charge => 20.,
    }
}

pub struct Form {
    boss: &'static Boss,
    /// What it can do, and when again.
    moves: Vec<(&'static Great, f64)>,
    act: Option<Act>,
    song: u8,
    /// Its aura burns on this map.
    lit: bool,
    /// Until when something else burns in the aura's place: a beam or a trail of its move. There is only one such place on a body.
    burns: Option<f64>,
    /// And what burns there a little later: when, what, and until when.
    waits: Option<(f64, String, f64)>,
    /// When it last did something, and when it was beaten.
    fought: f64,
    fell: Option<f64>,
    good: bool,
    /// The number of whoever its last move was for.
    faces: u64,
}

/// Nobody, as a number.
const NOBODY: u64 = u64::MAX;

/// What the others' servers have to know of it.
#[derive(Clone)]
pub struct Played {
    pub name: &'static str,
    pub model: usize,
    pub tough: i64,
    pub size: &'static str,
    pub wide: f64,
    pub alive: bool,
    /// One of the heroes, not a villain.
    pub good: bool,
}

static PLAYED: std::sync::Mutex<Option<Played>> = std::sync::Mutex::new(None);
/// What others did to it since it last looked.
static HITS: std::sync::Mutex<i64> = std::sync::Mutex::new(0);
/// Whom the player last hit or meant to, by the number it has here, and when.
static AIMED: std::sync::Mutex<(u64, f64)> = std::sync::Mutex::new((0, 0.));

pub fn played() -> Option<Played> {
    PLAYED.lock().ok()?.clone()
}

/// The same, if it is somebody the others fight.
pub fn villain() -> Option<Played> {
    played().filter(|played| !played.good)
}

/// The number of a player in worlds in which it can be aimed at: that of a boss everywhere, and of everybody in a boss's own.
pub fn ordinal(who: u8) -> i64 {
    arena::begins(who) + NUMBER
}

/// Whether that number is a player's.
pub fn is_players(ordinal: i64) -> bool {
    ordinal >= arena::FIRST && ordinal == arena::begins(arena::owner(ordinal)) + NUMBER
}

/// Somebody that this server's player can aim at now, although it is another player. None: they are friends.
pub fn foe(state: &peers::State) -> Option<i64> {
    // Whoever lies on the ground is left alone.
    (state.plays.is_some() || state.alive && (villain().is_some() || state.spars && crate::spar::on())).then(|| ordinal(state.who))
}

/// A boss's plain hit on this server's own hero. `by`: whose.
pub fn is_punched(store: &Store, by: &peers::State, amount: i64, now: f64) {
    let grade = by.folk_name().and_then(boss).map_or(1, |boss| boss.2);
    let vitals = store.vitals();
    // One hit is never the end of a healthy hero.
    let much = (amount * PUNCHES[grade - 1]).min(vitals.maximum / 6);
    if vitals.current > 0 {
        entity_hurt::receive(store, much, now);
    }
}

/// Another player hurt it.
pub fn is_hit(amount: i64) {
    if let Ok(mut hits) = HITS.lock() {
        *hits += amount.max(0);
    }
}

/// The player does something to somebody: that is whom its great moves are for as well.
pub fn aims(key: u64) {
    if let Ok(mut aimed) = AIMED.lock() {
        *aimed = (key, clock::now());
    }
}

/// How many times as large as anybody a tree of the game makes a body: its name says it.
fn times(tree: &str) -> f64 {
    tree.trim_start_matches(|letter: char| !letter.is_ascii_digit()).parse::<f64>().map_or(1., |hundred| hundred / 100.)
}

fn boss(name: &str) -> Option<&'static Boss> {
    CITIES.iter().flat_map(|city| city.1).find(|boss| boss.1 == name).or_else(|| villains::legends::of(name).map(|legend| &legend.who))
}

/// Whether somebody of that name is on the heroes' side.
fn is_good(name: &str) -> bool {
    villains::legends::of(name).is_some_and(|legend| legend.good)
}

/// The tree of a body as large as that boss. None: it is as large as it is.
pub fn body_of(name: &str) -> Option<&'static str> {
    boss(name).map(|boss| size(boss).0).filter(|tree| !tree.is_empty())
}

/// Its own great moves, and what every boss can do besides, up to as many as the bar has places.
fn moves(boss: &Boss) -> Vec<&'static Great> {
    let own = villains::kit(boss.1).map_or(&[][..], |kit| kit.greats);
    let mut all: Vec<(&'static Great, bool)> = ORDER.iter().flat_map(|what| {
        let some: Vec<_> = own.iter().filter(|great| great.0 == *what).map(|great| (great, true)).collect();
        if some.is_empty() { USUAL.iter().filter(|great| great.0 == *what).map(|great| (great, false)).collect() } else { some }
    }).collect();
    while all.len() > PLACES {
        let last = all.iter().rposition(|one| !one.1).unwrap_or(all.len() - 1);
        all.remove(last);
    }
    all.into_iter().map(|one| one.0).collect()
}

/// A hero that was a boss when the server ended has its own health back.
pub fn begins(store: &Store) {
    store.tables(&[BEFORE]);
    for (slot, maximum) in store.rows::<(i64, i64)>("SELECT slot,maximum FROM boss_form", []) {
        store.run("UPDATE vitals SET current=?1, maximum=?1 WHERE slot=?2", params![maximum, slot]);
        store.run("DELETE FROM boss_form WHERE slot=?", [slot]);
    }
}

impl Bosses {
    pub fn is_boss(&self) -> bool {
        self.form.is_some()
    }

    /// It is one of the heroes, and no villain.
    pub fn is_good(&self) -> bool {
        self.form.as_ref().is_some_and(|form| form.good)
    }

    /// The player becomes that boss. Answers with the number of its body.
    pub fn becomes(&mut self, name: &str) -> Result<usize, String> {
        let boss = boss(name).ok_or("there is no such boss")?;
        let (now, good, legend) = (clock::now(), is_good(boss.1), villains::legends::of(boss.1).is_some());
        let had = self.store.one::<(i64,)>("SELECT maximum FROM boss_form WHERE slot=?", [self.store.slot()]).map_or(self.store.vitals().maximum, |row| row.0);
        self.store.run("INSERT OR REPLACE INTO boss_form VALUES (?,?)", [self.store.slot(), had]);
        let whole = arena::HEALTH * tier(boss).0;
        self.store.save_vitals(crate::store::Pool { current: whole, maximum: whole });
        let (tree, wide) = size(boss);
        if let (Ok(mut played), Ok(mut hits)) = (PLAYED.lock(), HITS.lock()) {
            (*played, *hits) = (Some(Played { name: boss.1, model: boss.0, tough: tier(boss).0, size: tree, wide, alive: true, good }), 0);
        }
        self.leave();
        // Only the bosses bring a song of their own.
        let song = if legend { 0 } else { self.next_song() };
        self.form = Some(Form { boss, moves: moves(boss).into_iter().map(|great| (great, 0.)).collect(), act: None, song, lit: false, burns: None, waits: None, fought: now, fell: None, good, faces: NOBODY });
        let who = if !peers::is_open() { "THIS IS YOU NOW".into() } else { format!("{} {}", peers::name(None).to_uppercase(), if good { "IS HERE TO HELP" } else { "HAS BECOME A VILLAIN" }) };
        self.banner = Some((boss.1.to_uppercase(), if legend { who } else { format!("TIER {}   {who}", ROMAN[boss.2 - 1]) }, now + 4.2));
        self.thuds += if good { 0 } else { 2 };
        Ok(boss.0)
    }

    /// And is itself again, with the health it had.
    pub fn is_itself(&mut self) {
        let Some(form) = self.form.take() else { return };
        shots::ends(form.act.and_then(|act| act.seen).unwrap_or(0));
        arena::shows(entity::effect_off(avatar::key(&self.store.character(2))));
        begins(&self.store);
        if let Ok(mut played) = PLAYED.lock() {
            *played = None;
        }
        self.comes = clock::now() + REST;
    }

    /// It was beaten, and has lain there long enough.
    pub fn is_over(&self) -> bool {
        self.form.as_ref().is_some_and(|form| form.fell.is_some_and(|fell| clock::now() - fell > LIES))
    }

    /// Everybody it could mean: the other players' heroes, and whoever fights in this server's world. (whose, where, its number there)
    fn foes(&self) -> Vec<(Option<u8>, [f64; 3], i64)> {
        // A hero only means the villains among them.
        let good = self.is_good();
        let bad: Vec<u8> = peers::others().iter().filter(|other| other.plays.is_some()).map(|other| other.who).collect();
        let heroes = peers::heroes(&self.map).into_iter().filter(|hero| !good || bad.contains(&hero.0)).map(|(who, at)| (Some(who), at, 0));
        let folk = self.store.rows::<(i64, f64, f64, f64)>("SELECT n.npc,n.x,n.y,n.z FROM arena_npc n JOIN arena_who w ON w.ordinal=n.npc WHERE n.state=? AND w.sort=0", [ALIVE]).into_iter().filter(|row| !is_players(row.0)).map(|row| (None, [row.1, row.2, row.3], row.0));
        heroes.chain(folk).collect()
    }

    /// One of its great moves, by its place on the bar. `way`: where the hero looks.
    pub fn does(&mut self, place: usize, at: [f64; 3], way: f64) -> Result<(), String> {
        let (now, foes, map) = (clock::now(), self.foes(), self.map_name());
        let form = self.form.as_mut().ok_or("you are no boss right now")?;
        let (great, ready) = form.moves.get(place).copied().ok_or("there is no such move")?;
        if form.fell.is_some() || form.act.is_some() || now < ready {
            return Ok(());
        }
        let (grade, wide) = (form.boss.2 - 1, size(form.boss).1);
        let reach = wide + match great.0 {
            Move::Slam => SLAMS,
            Move::Leap => LEAPS,
            Move::Rain => RAINS,
            Move::Charge => CHARGES,
            Move::Wave => WAVES,
            Move::Toss => TOSSES,
            Move::Cone => CONES,
            Move::Rush => RUSHES,
            Move::Flurry => FLURRIES,
        }[grade].1;
        // Whoever is ahead is meant; the nearest one first.
        let aside = |there: [f64; 3]| {
            let turn = (there[1] - at[1]).atan2(there[0] - at[0]) - way;
            turn.sin().atan2(turn.cos()).abs()
        };
        // Whom the player has just aimed at counts before everybody else.
        let (aimed, when) = AIMED.lock().map(|aimed| *aimed).unwrap_or_default();
        let number = |foe: &(Option<u8>, [f64; 3], i64)| arena::key_of(foe.0.map_or(foe.2, ordinal));
        let aimed = foes.iter().find(|foe| now - when < 8. && far(at, foe.1) < 1.5 * MEANS.0 && number(foe) == aimed);
        let meant = aimed.or_else(|| foes.iter().filter(|foe| far(at, foe.1) < MEANS.0 && (aside(foe.1) < MEANS.1 || far(at, foe.1) < 4. + wide)).min_by(|a, b| far(at, a.1).total_cmp(&far(at, b.1))));
        // Its body turns to whom it is for. For nobody it stays as it looks; for itself it would turn to the north of the map.
        let faces = meant.map_or(NOBODY, number);
        let meant = meant.map(|foe| foe.1);
        let way = meant.filter(|_| matches!(great.0, Move::Cone | Move::Rush)).map_or(way, |there| (there[1] - at[1]).atan2(there[0] - at[0]));
        // Its move begins at once, and hits when it does in DCUO.
        let play = villains::plays(great);
        let lands = now + play.and_then(|play| cast::lands(play[0]).first().copied()).unwrap_or(SWINGS).clamp(0.4, 1.6) * if great.0 == Move::Charge { 1.8 } else { 1. };
        let ground = |there: [f64; 3]| heights::of(&map).and_then(|city| city.ground(there, 6.)).unwrap_or(there[2]);
        let mut place_ = at;
        match great.0 {
            Move::Leap | Move::Rain => {
                place_ = meant.unwrap_or_else(|| {
                    let there = [at[0] + AHEAD * way.cos(), at[1] + AHEAD * way.sin(), at[2]];
                    [there[0], there[1], ground(there)]
                });
                if great.0 == Move::Leap {
                    let away = far(at, place_);
                    // Next to whom it means, not on it.
                    let share = if meant.is_some() { ((away - 1.5 - wide) / away.max(0.1)).max(0.) } else { 1. };
                    let to = [at[0] + (place_[0] - at[0]) * share, at[1] + (place_[1] - at[1]) * share, place_[2]];
                    self.toss = (self.toss.0 + 1, Some(heights::Arc { from: at, to, up: (away / 5.).clamp(2.5, 11.), seconds: (lands - now - 0.05).max(0.35) }));
                    self.flies = lands + 0.6;
                }
            }
            Move::Rush => {
                // As far as nothing is in the way. Where nobody measured the map only a little.
                let free = heights::of(&map).map_or(12., |city| {
                    let mut high = at[2];
                    (1..=reach as i64).take_while(|step| {
                        let there = [at[0] + *step as f64 * way.cos(), at[1] + *step as f64 * way.sin(), high];
                        city.ground(there, 1.6).or((at[2] > high + 6.).then_some(high)).map(|ground| high = ground).is_some()
                    }).last().unwrap_or(1) as f64
                });
                let long = (free - 1.).clamp(1., reach);
                let to = [at[0] + long * way.cos(), at[1] + long * way.sin(), at[2]];
                self.toss = (self.toss.0 + 1, Some(heights::Arc { from: at, to: [to[0], to[1], ground(to)], up: 0.4, seconds: (long / 42.).clamp(0.3, 0.9) }));
                self.flies = lands + 0.6;
            }
            _ => {}
        }
        let form = self.form.as_mut().ok_or("you are no boss right now")?;
        form.moves[place].1 = lands + rests(great.0);
        (form.fought, form.faces) = (now, faces);
        let seen = shoots(form.boss).begins(great.0, at, place_, way, (lands - now).max(0.2));
        form.act = Some(Act {
            what: great.0, at: place_, reach, began: now, lands, had: self.store.vitals().current, swung: true, great: Some(great), way, blasts: false, seen: Some(seen),
            more: match great.0 {
                Move::Rain => DROPS_IN_RAIN - 1,
                Move::Flurry => BLOWS,
                _ => 0,
            },
            says: warns(form.boss, great.0, Some(great)),
        });
        let key = avatar::key(&self.store.character(2));
        if let Some(play) = play {
            entity_report::makes(key, faces, play).into_iter().for_each(arena::shows);
        }
        if villains::is_of_the_eyes(great) && !great.3.is_empty() {
            // The beam is there when the head is up, and goes when it comes down.
            if let Some(form) = self.form.as_mut() {
                form.waits = Some((now + 0.5, format!("DCFX{}", great.3), now + villains::takes(great) - 0.1));
            }
        } else if let Some(effect) = villains::shown(great.3) {
            spells::shows_on_hero(&self.store, &effect, 0.);
        } else if let Some((effect, form)) = villains::lasts(great.3).zip(self.form.as_mut()) {
            arena::shows(entity::effect_on(key, effect.as_bytes()));
            form.burns = Some(lands + 0.45);
        }
        Ok(())
    }

    /// Ten times a second while the player is a boss.
    pub(super) fn plays(&mut self, at: [f64; 3], way: f64, now: f64) {
        let amount = HITS.lock().map(|mut hits| std::mem::take(&mut *hits)).unwrap_or_default();
        let Some(mut form) = self.form.take() else { return };
        let key = avatar::key(&self.store.character(2));
        let (aura, blow) = look(form.boss);
        if let Some((_, effect, until)) = form.waits.take_if(|waits| now >= waits.0) {
            arena::shows(entity::effect_on(key, effect.as_bytes()));
            form.burns = Some(until);
        }
        if form.burns.take_if(|until| now >= *until).is_some() {
            arena::shows(entity::effect_off(key));
            form.lit = false;
        }
        if !form.lit && form.burns.is_none() {
            form.lit = true;
            if !aura.is_empty() {
                arena::shows(entity::effect_on(key, aura.as_bytes()));
            }
        }
        // What the others did to it. Nobody is knocked out in this body: it falls, and is a hero again.
        let vitals = self.store.vitals();
        if amount > 0 && form.fell.is_none() && !form.good {
            form.fought = now;
            // As it is: the hero's own might and shields are not this body's.
            self.store.run("UPDATE vitals SET current=max(1,current-?) WHERE slot=?", params![amount, self.store.slot()]);
            self.store.note_hurt(self.store.slot(), now);
        }
        // A hero is knocked out as the player's own is, and gets up again as itself.
        if form.fell.is_none() && !form.good && (amount >= vitals.current || vitals.current <= 1) {
            form.fell = Some(now);
            shots::ends(form.act.take().and_then(|act| act.seen).unwrap_or(0));
            arena::shows(entity::effect_off(key));
            self.banner = Some((format!("{} HAS FALLEN", form.boss.1.to_uppercase()), format!("{} IS SAVED", self.city()), now + LIES));
            let (_, _, might, cash, _) = tier(form.boss);
            peers::wins(form.boss.1, cash, might);
            self.thuds += 2;
            if let Ok(mut played) = PLAYED.lock() {
                played.iter_mut().for_each(|played| played.alive = false);
            }
        }
        let foes = self.foes();
        let lands = form.act.as_ref().is_some_and(|act| now >= act.lands);
        let stopped = form.act.as_ref().is_some_and(|act| act.what == Move::Charge && (act.had - self.store.vitals().current) as f64 > STOPS_IT * vitals.maximum as f64);
        if stopped {
            shots::ends(form.act.take().and_then(|act| act.seen).unwrap_or(0));
            self.tell(format!("{} was stopped!", form.boss.1), 3.);
        } else if let Some(mut act) = form.act.take_if(|_| lands) {
            form.fought = now;
            self.lands(&form, &act, at, &foes, &blow, now);
            if let Some(effect) = act.great.filter(|great| !villains::is_of_the_eyes(great)).and_then(|great| villains::lasts(great.4)) {
                arena::shows(entity::effect_on(key, effect.as_bytes()));
                form.burns = Some(now + 0.9);
            }
            if act.more > 0 {
                // One after the other, at whoever is there now.
                let grade = form.boss.2 - 1;
                let next = if act.what == Move::Flurry { at } else { foes.iter().filter(|foe| far(act.at, foe.1) < 14.).min_by(|a, b| far(act.at, a.1).total_cmp(&far(act.at, b.1))).map_or(act.at, |foe| foe.1) };
                let takes = if act.what == Move::Flurry { 0.42 } else { RAINS[grade].0 * 0.55 };
                let seen = shoots(form.boss).begins(act.what, at, next, way, takes);
                (act.more, act.at, act.began, act.lands, act.way, act.seen) = (act.more - 1, next, now, now + takes, way, Some(seen));
                if act.what == Move::Flurry {
                    let near = villains::kit(form.boss.1).map_or(Vec::new(), |kit| villains::numbers(kit.near));
                    if let Some(one) = near.get(act.more % near.len().max(1)) {
                        entity_report::makes(key, form.faces, [*one, u32::MAX, u32::MAX]).into_iter().for_each(arena::shows);
                    }
                }
                form.act = Some(act);
            }
        }
        self.form = Some(form);
    }

    /// It lands: on the others' heroes, on whoever else fights here, and on the ground.
    fn lands(&mut self, form: &Form, act: &Act, at: [f64; 3], foes: &[(Option<u8>, [f64; 3], i64)], blow: &str, now: f64) {
        let (boss, wide) = (form.boss, size(form.boss).1);
        shots::Villain { whose: u64::from(peers::who()), ..shoots(boss) }.lands(act.what, act.great, if act.what == Move::Flurry { at } else { act.at }, act.way, act.reach, false);
        let hurts = hurts(act.what);
        self.thuds += 1;
        let fire = matches!(act.what, Move::Rain | Move::Charge) || !matches!(act.what, Move::Toss | Move::Flurry) && boss.2 >= 4;
        match act.what {
            Move::Cone | Move::Rush => {
                for share in [0.35, 0.65, 0.95] {
                    let long = share * act.reach;
                    self.blows_all([act.at[0] + long * act.way.cos(), act.at[1] + long * act.way.sin(), act.at[2]], if act.what == Move::Cone { 2.5 + 4. * share } else { 4. }, fire);
                }
            }
            Move::Flurry => self.blows_all(act.at, 3., false),
            _ => self.blows_all(act.at, act.reach.min(24.), fire),
        }
        let effect = act.great.and_then(|great| villains::shown(great.4)).unwrap_or(blow.to_owned());
        spells::shows_on_hero(&self.store, &effect, 0.);
        let goes = flies(act, boss.2);
        let high = match act.what {
            Move::Charge => 60.,
            Move::Toss => 5. + 3. * wide,
            Move::Cone => 9.,
            _ => 3.5 + wide,
        };
        for (who, there, ordinal) in foes.iter().filter(|foe| is_in(act, wide, foe.1)) {
            let above = there[2] - act.at[2];
            if !(-6. ..high).contains(&above) || act.what == Move::Wave && above > 0.7 {
                continue;
            }
            match who {
                // Another player who is a villain, for a hero: it loses what somebody of this world would, and flies as everybody does.
                Some(who) if form.good => {
                    let way = (goes > 0.).then(|| (there[1] - at[1]).atan2(there[0] - at[0]));
                    arena::hurt(&self.store, self::ordinal(*who), (hurts * (arena::HEALTH * 9) as f64) as i64 * boss.2 as i64);
                    peers::strikes(*who, peers::Strike { share: 0., level: 1, knocked: false, thrown: way, far: goes, ..Default::default() });
                }
                Some(who) => {
                    let way = (goes > 0.).then(|| (there[1] - at[1]).atan2(there[0] - at[0]) + (clock::roll() - 0.5) * 0.5);
                    peers::strikes(*who, peers::Strike { share: hurts, level: tier(boss).4, knocked: way.is_none() && !matches!(act.what, Move::Rain | Move::Flurry), thrown: way, far: goes, ..Default::default() });
                }
                None => {
                    arena::hurt(&self.store, *ordinal, (hurts * (arena::HEALTH * 9) as f64) as i64 * boss.2 as i64);
                    let _ = self.store.all(|| {
                        control::knock(&self.store, self.store.slot(), *ordinal, now, 1.6, spells::IMPACT);
                        Ok(())
                    });
                }
            }
        }
    }

    /// On another map everything around it has to be lit again.
    pub(super) fn moved_on(&mut self) {
        if let Some(form) = &mut self.form {
            (form.lit, form.burns, form.waits, form.act) = (false, None, None, None);
        }
    }

    pub(super) fn form_doom(&self) -> Option<Json> {
        let form = self.form.as_ref().filter(|form| form.fell.is_none())?;
        let omen = OMENS.iter().find(|omen| omen.0 == form.boss.1)?;
        // It is darker while it fights.
        let fights = (1. - (clock::now() - form.fought) / 20.).clamp(0., 1.);
        let vitals = self.store.vitals();
        let lost = 1. - vitals.current as f64 / vitals.maximum.max(1) as f64;
        Some(json!([form.boss.1, (0.20 + 0.05 * form.boss.2 as f64 + 0.22 * fights + 0.25 * lost).clamp(0., 1.), omen.1, omen.2, form.song]))
    }

    pub(super) fn form_act(&self) -> Option<(&'static Boss, &Act)> {
        // Nobody has to run from a hero.
        let form = self.form.as_ref().filter(|form| !form.good)?;
        Some((form.boss, form.act.as_ref()?))
    }

    pub(super) fn form_storms(&self) -> bool {
        self.form.as_ref().is_some_and(|form| form.boss.2 >= 4 && form.fell.is_none() && !form.good)
    }

    /// Its name, where it is, and how healthy, as the layer shows a boss that fights.
    pub(super) fn form_bar(&self, at: [f64; 3]) -> Option<Json> {
        let form = self.form.as_ref().filter(|form| !form.good)?;
        let vitals = self.store.vitals();
        let share = if form.fell.is_some() { 0. } else { vitals.current as f64 / vitals.maximum.max(1) as f64 };
        let name = if villains::legends::of(form.boss.1).is_some() { form.boss.1.to_owned() } else { format!("{}  {}", form.boss.1, ROMAN[form.boss.2 - 1]) };
        Some(json!([name, at, (share * 1000.).round() / 1000.]))
    }

    /// For the player's own bar: what it is, and each move: name, which sort, seconds until it can do it again, and seconds in all.
    pub fn form_said(&self) -> Json {
        let Some(form) = &self.form else { return Json::Null };
        let now = clock::now();
        json!({ "name": form.boss.1, "good": form.good, "large": times(size(form.boss).0), "moves": form.moves.iter().map(|(great, ready)| {
            let sort = ORDER.iter().position(|what| *what == great.0).unwrap_or(0);
            json!([great.1, sort, ((ready - now).max(0.) * 100.).round() / 100., rests(great.0)])
        }).collect::<Vec<_>>() })
    }

    /// People run from it while it fights.
    pub(super) fn form_fights(&self, at: [f64; 3]) -> Option<[f64; 3]> {
        self.form.as_ref().filter(|form| !form.good && clock::now() - form.fought < 12.).map(|_| at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_full_bar_with_its_own_moves_first() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        for boss in CITIES.iter().flat_map(|city| city.1).chain(villains::legends::LEGENDS.iter().map(|legend| &legend.who)) {
            let (all, own) = (moves(boss), villains::kit(boss.1).unwrap().greats);
            assert_eq!(all.len(), PLACES, "{}", boss.1);
            assert!(own.len() > PLACES || own.iter().all(|great| all.iter().any(|one| one.1 == great.1)), "{} misses one of its own", boss.1);
            assert!(all.iter().all(|great| villains::plays(great).is_some()), "{}: a move nobody can make", boss.1);
            // Who has little of its own can at least do what every boss can.
            let basics = [Move::Slam, Move::Rush, Move::Toss].iter().filter(|what| own.iter().all(|great| great.0 != **what)).count();
            assert!(own.len() + basics > PLACES || [Move::Slam, Move::Rush, Move::Toss].iter().all(|what| all.iter().any(|great| great.0 == *what)), "{} can't slam, ram or throw: {:?}", boss.1, all.iter().map(|great| great.1).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_player_becomes_a_boss_and_is_itself_again() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let store = Rc::new(Store::open(std::path::Path::new(":memory:")).unwrap());
        // The first one who asks for the hero makes it.
        store.character(2);
        store.save_vitals(crate::store::Pool { current: 1000, maximum: 2700 });
        let mut bosses = Bosses::new(store.clone());
        assert!(bosses.becomes("Nobody").is_err() && !bosses.is_boss());
        bosses.becomes("Doomsday").unwrap();
        let whole = arena::HEALTH * TIERS[4].0;
        assert_eq!((store.vitals().maximum, played().unwrap().name), (whole, "Doomsday"));
        assert_eq!((times(SIZES[0].0), times(SIZES[4].0), bosses.form_said()["large"].as_f64()), (1.2, 4., Some(4.)));
        // It strikes the ground, and can't do it again at once.
        let slam = ORDER.iter().position(|what| *what == Move::Slam).unwrap();
        bosses.does(slam, [0.; 3], 0.).unwrap();
        let ready = |bosses: &Bosses| bosses.form_said()["moves"][slam][2].as_f64().unwrap();
        assert!(bosses.danger().is_some() && ready(&bosses) > 4.);
        // Others hurt it, and in the end it falls: nobody is knocked out by that.
        is_hit(1000);
        assert_eq!((store.vitals().current, store.vitals().maximum), (whole, whole));
        bosses.plays([0.; 3], 0., clock::now());
        assert_eq!(store.vitals().current, whole - 1000);
        is_hit(whole);
        bosses.plays([0.; 3], 0., clock::now());
        assert!(store.vitals().current >= 1 && !played().unwrap().alive && bosses.form.as_ref().unwrap().fell.is_some());
        bosses.is_itself();
        assert_eq!((store.vitals().current, store.vitals().maximum, played().is_none()), (2700, 2700, true));
        // A hero is nobody's enemy, and its health is not that of a fight against everybody.
        bosses.becomes("Superman").unwrap();
        assert!(bosses.is_good() && villain().is_none() && played().unwrap().good && body_of("Superman").is_none() && bosses.form_bar([0.; 3]).is_none());
        bosses.plays([0.; 3], 0., clock::now());
        is_hit(1000);
        bosses.plays([0.; 3], 0., clock::now());
        assert_eq!(store.vitals().current, arena::HEALTH * TIERS[1].0);
        bosses.is_itself();
        bosses.becomes("Sinestro").unwrap();
        assert!(!bosses.is_good() && villain().is_some() && bosses.form_bar([0.; 3]).is_some());
        bosses.is_itself();
        assert_eq!(store.vitals().maximum, 2700);
        // The server ended while the player was one.
        bosses.becomes("Jinx").unwrap();
        begins(&store);
        assert_eq!(store.vitals().maximum, 2700);
        bosses.is_itself();
    }
}
