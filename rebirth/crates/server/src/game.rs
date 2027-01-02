//! The game server: the connection a game keeps for as long as it is in the world. It sends the hero from map to map,
//! tells the game about its own hero, and answers everything that is not about what stands and moves on a map (that is
//! the area servers' part).
use crate::areas::Areas;
use crate::characters::PLACES;
use crate::avatar::{self, Carried, Hero};
use crate::calls::Calls;
use crate::conn::Conn;
use crate::doors::Doors;
use crate::holds;
use crate::interest::Change;
use crate::journal::Journal;
use crate::lookup::{self, Lookup};
use crate::devmenu::Menu;
use crate::story::Stories;
use crate::combat::Combat;
use crate::ability;
use crate::news;
use crate::shops::{self, Shops};
use crate::{arms, bag, clock, hero, knockout, menus, skills, wardrobe};
use crate::replay::Rules;
use crate::store::{note, Location, Store};
use crate::wire;
use crate::zone::{self, Input, Warp};
use std::collections::HashMap;
use std::rc::Rc;

pub const PORT: u16 = 20800;
/// How many requests of a kind that nobody answers are written down.
const UNANSWERED: u32 = 5;

/// Kinds the rules of this server make themselves. Made by rules they pass; out of a recording they are another
/// player's and are left out.
const OURS: [u32; 61] = [
    0x100e_0019, 0x100e_00f5, 0x100e_0221, 0x100e_009f, 0x100e_0212, 0x100e_01d4, 0x100e_00e6, 0x100e_00e7, 0x100e_00fd, 0x100e_00fe, 0x100e_01f7, 0x100e_0111, 0x100e_00da, 0x100e_00dc,
    0x100e_0073, 0x100e_00d0, 0x102a_0004, 0x102a_0023, 0x102a_0027, 0x102a_002a, 0x100e_009b, 0x100e_00a0, 0x100e_00a2, 0x100e_00a4, 0x100e_00a6, 0x100e_00dd, 0x100e_0127, 0x100e_012f,
    0x100e_025e, 0x100e_0261, 0x1086_0009, 0x104d_001a, 0x1056_000b, 0x100e_0245, 0x100e_0169, 0x100e_0172, 0x100e_0125, 0x100e_00e1, 0x1055_0018, 0x1055_001d, 0x100e_0165, 0x1036_0012,
    0x100e_00df, 0x100e_0257, 0x100e_022a, 0x100e_0266, 0x100e_009a, 0x104d_0004, 0x104d_002d, 0x100e_0043, 0x100e_014c, 0x100e_0059, 0x100e_005c, 0x100e_0224, 0x100e_00c5, 0x100e_00b6,
    wardrobe::SELECTED, wardrobe::COLOURED, 0, 0, 0,
];
/// Recorded answers that are about the game and its maps, not about the player who was recorded.
const CONTENT: [u32; 18] = [
    0x100e_0003, 0x100e_01f5, 0x100e_0105, 0x100e_0102, 0x100e_00ea, 0x100e_010d, 0x100e_00ec, 0x100e_00ee, 0x100e_010b, 0x100e_0081, 0x100e_0082, 0x100e_0086, 0x100e_002a, 0x100e_00fa,
    0x1063_0001, 0x100e_01d3, 0x100e_0172, 0x100e_0125,
];

pub struct Game {
    pub store: Rc<Store>,
    pub areas: Areas,
    lookup: Lookup,
    /// The mission journal.
    book: Journal,
    calls: Calls,
    doors: Doors,
    shops: Shops,
    news: news::Hero,
    pub menu: Menu,
    stories: Stories,
    combat: Combat,
    /// Kinds of requests nobody answers, and how often each was written down.
    unanswered: HashMap<u32, u32>,
    /// The animations of each move with each weapon, once they were looked up.
    swung: HashMap<(u32, u32), Option<[u32; 3]>>,
    /// When to tell everybody about new colours and materials: the Style screen says them one by one.
    restyled: Option<f64>,
    /// Where the hero was last, when, and which way it was going then, in meters a second.
    went: ([f64; 3], f64, [f64; 2]),
    /// How often it jumped a second time in the air.
    jumps: usize,
}

/// A map's name as text.
fn text(map: &[u8]) -> String {
    map.iter().map(|byte| *byte as char).collect()
}

/// The roll everybody has, and the flips to the left and to the right (`tools/borrowed_sets.py` has them for Advanced Acrobatics).
const ROLL: u32 = 587_294;
const FLIPS: [u32; 2] = [727_003, 718_153];
/// The second jump of acrobatics, and the flips that take turns with its own one.
const JUMP: u32 = 416_892;
const TURNS: [u32; 2] = [3_027_897, 888_913];

/// Which flip the n-th second jump is; None: the one the game plays by itself.
fn turn(number: usize) -> Option<u32> {
    (number % (TURNS.len() + 1)).checked_sub(1).map(|at| TURNS[at])
}

/// Whether somebody who looks there and goes that way goes to the right (true) or the left of it. None: more ahead or back than aside.
fn aside(facing: [f64; 2], going: [f64; 2]) -> Option<bool> {
    let (ahead, right) = (facing[0] * going[0] + facing[1] * going[1], facing[0] * going[1] - facing[1] * going[0]);
    (right.abs() > 1.5 && right.abs() > ahead.abs()).then_some(right > 0.)
}

impl Game {
    pub fn new(store: Rc<Store>, host: &str) -> Self {
        let stories = Stories::new(store.clone());
        let areas = Areas::load(host);
        let mut combat = Combat::new(store.clone());
        // Fights count on every map there is an area for, and an enemy on the scripted ship is worth this much.
        combat.maps = areas.list.iter().map(|area| area.map.clone()).collect();
        combat.xp = 2;
        Self { book: Journal::new(store.clone(), stories.scenes()), calls: Calls::new(store.clone()), doors: Doors::default(), shops: Shops::new(store.clone()), news: news::Hero::new(PLACES.iter().map(|place| (place.1.to_owned(), place.2.to_owned())).collect()), menu: Menu::new(store.clone()), stories, combat, store, areas, lookup: Lookup::load(), unanswered: HashMap::new(), swung: HashMap::new(), restyled: None, went: ([0.; 3], 0., [0.; 2]), jumps: 0 }
    }

    fn hero(&mut self, conn: &mut Conn) -> Option<Vec<u8>> {
        skills::give(&self.store);
        let (store, record) = (&self.store, self.store.character(2));
        conn.hero_sent = true;
        hero::sent(store, conn);
        let (tray, learned) = (store.tray(), store.learned());
        let moves = hero::moves(store, conn, self.menu.guise.as_ref());
        self.book.open(&text(&conn.location.as_ref()?.map));
        let carried = Carried { journal: Some(self.book.sheet()), cash: self.book.cash(), bag: self.book.bag.items(), tokens: self.book.bag.tokens() };
        let hero = Hero {
            record: &record, location: conn.location.as_ref()?, health: store.vitals(), power: store.power(), choices: store.choices(), tray: &tray, learned: &learned, moves: &moves,
            xp: store.rewards().xp, supercharge: store.supercharge(), ranks: skills::ranks(store, store.slot()), carried, guise: self.menu.guise, ways: avatar::ways(store),
        };
        let said = hero.write();
        crate::peers::came(&record.name, record.key(), &said);
        Some(said)
    }

    fn loaded(&mut self, conn: &mut Conn, first: Option<&[Vec<u8>]>) -> Option<Vec<Vec<u8>>> {
        conn.ready = true;
        let recorded = first?;
        let has = |kind| recorded.iter().any(|answer| wire::kind(answer) == kind);
        // The hero comes first, then what the recording said about the map, then the doors if it forgot them.
        let before = (self.areas.has_avatar && !conn.hero_sent && !has(avatar::APPEARS)).then(|| avatar::APPEARS.to_be_bytes().to_vec());
        let after = conn.area.and_then(|area| self.areas.doors(area)).filter(|_| !has(zone::DOORS));
        if before.is_none() && after.is_none() {
            return None;
        }
        Some(before.into_iter().chain(recorded.iter().cloned()).chain(after.cloned()).collect())
    }

    /// The Style screen. Who looks like somebody else puts clothes on and sees them when it is itself again.
    fn style(&mut self, request: &[u8]) -> Option<Vec<Vec<u8>>> {
        let mut out = wardrobe::handle(&self.store, request)?;
        if wardrobe::many_at_once(wire::kind(request)) {
            self.restyled = Some(clock::now() + 0.25);
        }
        out.retain(|answer| self.menu.guise.is_none() || wire::kind(answer) != avatar::CHANGES);
        Some(out)
    }

    /// The hero swings its weapon, lunges or rolls. Its own game shows that by itself; the other players' games are told here. (What a
    /// power does they hear where everybody is shown it, `entity_cast`.)
    fn swings(&mut self, conn: &Conn, request: &[u8]) -> Option<Vec<Vec<u8>>> {
        let asked = wire::open::<ability::Activate>(ability::ACTIVATE, request)?;
        let store = self.store.clone();
        let animations = *self.swung.entry((arms::number_of(&store), asked.ability)).or_insert_with(|| arms::swing(&store, asked.ability).or_else(|| self.lookup.animations(asked.ability)));
        let jumps = if asked.ability == JUMP && self.tricks() {
            self.jumps += 1;
            turn(self.jumps - 1)
        } else {
            None
        };
        if let Some(flip) = jumps.or_else(|| animations.filter(|made| made[0] == ROLL).and_then(|_| self.flip(conn))) {
            let shown = crate::entity_report::plays(store.character(2).key(), crate::entity::NOBODY, flip)?;
            crate::peers::cast(&[crate::entity::frame(&[shown.clone()])]);
            return Some(vec![crate::entity::frame(&[shown])]);
        }
        // A block, and whatever else goes on until the button is let go: `peers::lets_go`.
        if animations.is_some_and(|animations| crate::cast::length(animations[1]) > 0. || crate::cast::name_of_move(animations[0]).is_some_and(|name| name.contains("BLOCK"))) {
            crate::peers::holds(asked.ability);
        }
        let target = if asked.aimed() { asked.target.0 } else { crate::entity::NOBODY };
        if let Some(shown) = animations.and_then(|animations| crate::entity_report::makes(store.character(2).key(), target, animations)) {
            crate::peers::cast(&[crate::entity::frame(&[shown])]);
        }
        None
    }

    /// Who does Advanced Acrobatics flips to the side instead of rolling ahead while it goes aside, as it does around whoever it is locked on to.
    fn flip(&self, conn: &Conn) -> Option<u32> {
        Some(()).filter(|()| self.tricks())?;
        let facing = conn.location.as_ref()?.facing.map(f32::from_bits);
        aside([f64::from(facing[0]), f64::from(facing[1])], self.went.2).map(|right| FLIPS[usize::from(right)])
    }

    fn tricks(&self) -> bool {
        avatar::style(&self.store).is_some_and(|style| style.name == avatar::TRICKS) && avatar::has_file("DCHRANIMREB72.UPK")
    }

    fn traveled(&mut self, conn: &Conn, visit: u64) {
        if conn.visit != visit && !conn.hero_sent {
            self.stories.forget(conn);
        }
    }

    fn moved(&mut self, conn: &mut Conn, request: &[u8]) -> Vec<Vec<u8>> {
        // While a new map loads the game still reports from the old one.
        if !conn.ready {
            return Vec::new();
        }
        let (Some(input), Some(area)) = (wire::open::<Input>(zone::INPUT, request), conn.area) else { return Vec::new() };
        let location = Location { map: self.areas.list[area].map.clone(), at: input.at, facing: input.facing };
        if !location.valid() {
            return Vec::new();
        }
        (conn.moving, conn.input_tick) = (input.movement.0 == 1, Some(input.tick));
        self.menu.hero_at(input.at, conn.moving);
        let i = &input;
        crate::peers::hero_at(&location.map, i.at, i.facing, conn.moving, vec![i.u32_c0.into(), i.u32x3_d0[0].into(), i.u32x3_d0[1].into(), i.u32x3_d0[2].into(), i.i32_e0.0.into(), i.u32_e4.into(), i.u8_e8.into(), i.u8_e9.into(), i.movement.0.into(), i.i32_f0.0.into(), i.u32_f4.into(), i.u32x3_100[0].into(), i.u32x3_100[1].into(), i.u32x3_100[2].into()]);
        let (at, now) = (input.at.map(|one| f64::from(f32::from_bits(one))), clock::now());
        let took = now - self.went.1;
        if took > 0.04 {
            self.went = (at, now, if took < 1. { [0, 1].map(|axis| (at[axis] - self.went.0[axis]) / took) } else { [0.; 2] });
        }
        self.store.save_location(&location);
        conn.location = Some(location);
        Vec::new()
    }
}

impl Rules for Game {
    fn joined(&mut self, conn: &mut Conn) {
        // Whoever logs in is itself, also after a game that did not take somebody's looks well; or one of the player's own characters.
        self.menu.guise = self.menu.comes_as();
        self.areas.connect(&self.store, conn);
    }

    fn handle(&mut self, conn: &mut Conn, request: &[u8], first: Option<&[Vec<u8>]>) -> Option<Vec<Vec<u8>>> {
        let visit = conn.visit;
        match wire::kind(request) {
            zone::WARP => {
                let target = wire::open::<Warp>(zone::WARP, request)?.target;
                let Some(area) = self.areas.list.iter().position(|a| a.target == Some(target) && a.zone.is_some()) else { return Some(Vec::new()) };
                self.areas.enter(&self.store, conn, area, None);
                Some(vec![wire::message(zone::BEGIN, &self.areas.list[area].begin)])
            }
            zone::ZONE_REQUEST => {
                conn.scope = self.areas.list[conn.area.unwrap_or(0)].scope.clone();
                let Some(details) = self.areas.details(conn, self.store.character(2).key()) else { return Some(Vec::new()) };
                Some(first.unwrap_or_default().iter().filter(|answer| wire::kind(answer) != zone::ZONE).cloned().chain([details]).collect())
            }
            knockout::UP => {
                let map = conn.location.as_ref().map(|location| location.map.clone()).unwrap_or_default();
                Some(knockout::up(&self.store, conn, self.stories.prefix(&map)))
            }
            bag::USE | bag::YES | bag::PICK => self.book.bag.handle(request),
            hero::SAVE_BAR => Some(hero::save_bar(&self.store, conn, request, self.menu.guise.as_ref())),
            skills::BUY => {
                let mut out = skills::buy(&self.store, request)?;
                // An iconic power is one more thing the hero knows.
                out.extend(hero::abilities(&self.store, conn, self.menu.guise.as_ref()));
                Some(out)
            }
            shops::CLOSED => self.shops.closed(),
            shops::BUY => Some(self.shops.buy(request, &self.book)),
            zone::USE | zone::EXIT | zone::ACCEPT_INSTANCE => {
                // The use button: a door, somebody who talks, or a way out that was recorded.
                if wire::kind(request) == zone::USE {
                    let there = wire::open::<zone::Use>(zone::USE, request).and_then(|used| self.stories.who(used.who.0));
                    let mine = self.doors.used(conn, request, &self.areas, &self.store).or_else(|| self.shops.open(conn, request, there.as_ref())).or_else(|| self.calls.talk(conn, request, there.as_ref().and_then(|there| there.kind), &self.book));
                    self.traveled(conn, visit);
                    return mine.or_else(|| Some(self.stories.used(conn, request)));
                }
                let accept = wire::kind(request) == zone::ACCEPT_INSTANCE;
                if accept && conn.queue_step != 3 {
                    return Some(Vec::new());
                }
                let area = self.areas.exit(conn, request)?;
                self.areas.enter(&self.store, conn, area, None);
                if accept {
                    conn.queue_step = 4;
                }
                Some(vec![wire::message(zone::BEGIN, &self.areas.list[area].begin)])
            }
            zone::INPUT => {
                let out = self.moved(conn, request);
                self.stories.moved(conn);
                Some(out)
            }
            zone::LOADED => self.loaded(conn, first),
            holds::SUBTITLE => Some(holds::subtitle(request)),
            holds::NAME => Some(holds::name(request)),
            lookup::REQUEST => {
                let asked = lookup::asked(request)?;
                // Styles, moves of the hero's weapon and missions are answered by their own rules; what the recording said to
                // this question is then no answer to the rest.
                let (mut out, rest) = wardrobe::described(&asked, |number| self.lookup.knows(number));
                let styles = out.len();
                let (moves, rest) = arms::described(rest);
                let (texts, rest) = self.book.texts(&rest);
                // The game waits for what nobody answers, so that is worth knowing.
                let nobody: Vec<u32> = rest.iter().flat_map(|question| &question.1).copied().filter(|number| !self.lookup.knows(*number)).collect();
                if styles > 0 || !nobody.is_empty() {
                    let count = asked.iter().map(|question| question.1.len()).sum::<usize>();
                    note(&self.store, clock::now(), &format!("lookup of {count}: {styles} answers about styles; nobody knows {} {:?}", nobody.len(), &nobody[..nobody.len().min(40)]));
                }
                out.extend(moves.into_iter().chain(texts));
                if out.is_empty() {
                    return self.lookup.answer(&asked, first);
                }
                if !rest.is_empty() {
                    out.extend(self.lookup.answer(&lookup::in_order(rest), None).unwrap_or_default());
                }
                Some(out)
            }
            ability::ACTIVATE => {
                self.combat.guise = self.menu.guise;
                let done = self.combat.activate(conn, request, &self.stories.actors());
                if done.is_none() {
                    return self.swings(conn, request);
                }
                done
            }
            _ => self.calls.handle(conn, request, &mut self.book, &self.areas).or_else(|| self.style(request)).or_else(|| menus::handle(&self.store, conn, request)).or_else(|| holds::fixed(conn, request)).or_else(|| menus::library(request)),
        }
    }

    fn tick(&mut self, conn: &mut Conn) -> Vec<Vec<u8>> {
        self.news.look(&self.store, conn, clock::now());
        let visit = conn.visit;
        let mut out = self.menu.tick(conn, &self.areas, &mut self.stories);
        if conn.hero_sent && self.restyled.take_if(|at| clock::now() >= *at).is_some() && self.menu.guise.is_none() {
            out.push(wardrobe::seen(&self.store));
        }
        self.traveled(conn, visit);
        self.combat.flush(conn, &self.stories.actors());
        for ability in std::mem::take(&mut self.menu.casts) {
            self.combat.guise = self.menu.guise;
            self.combat.activate(conn, &wire::message(ability::ACTIVATE, &ability::Activate::of(ability)), &self.stories.actors());
        }
        out.extend(self.stories.held(conn));
        // Every map that is loaded has fights.
        if conn.ready && self.store.location().is_some_and(|location| self.areas.by_map(&location.map).is_some()) {
            self.combat.heals();
            self.store.regenerate_health(clock::now());
            self.combat.ticks(&self.stories.actors());
            out.extend(hero::vitals(&self.store, conn));
            out.extend(self.stories.tick(conn, &self.areas, &self.book));
            out.extend(hero::powers(&self.store, conn, self.menu.guise.as_ref()));
        }
        if conn.hero_sent != conn.welcomed {
            conn.welcomed = conn.hero_sent;
            if conn.hero_sent {
                out.splice(0..0, holds::welcome());
            }
        }
        let Some(location) = conn.location.clone().filter(|_| conn.ready && conn.hero_sent && self.book.slot.is_some()) else { return out };
        if conn.moving {
            self.book.moving();
        }
        self.book.look(&text(&location.map), location.at.map(|bits| f64::from(f32::from_bits(bits))));
        out.extend(self.stories.town(&mut self.book));
        let visit = conn.visit;
        out.extend(self.calls.tick(conn, &mut self.book));
        out.extend(self.doors.tick(conn, &self.areas, &self.book, &self.store));
        self.traveled(conn, visit);
        out.extend(knockout::tick(&self.store, conn, self.stories.prefix(&location.map)));
        out.extend(self.book.flush());
        out
    }

    fn unanswered(&mut self, request: &[u8]) {
        let times = self.unanswered.entry(wire::kind(request)).or_default();
        *times += 1;
        // What the Style screen asks is still being worked out, materials above all: all of that is kept, and whole.
        let style_screen = matches!(wire::kind(request), 0x100e_00a0..=0x100e_00d8 | 0x100e_015d);
        if *times <= if style_screen { 200 } else { UNANSWERED } {
            note(&self.store, clock::now(), &format!("nobody answers {}", request.iter().take(if style_screen { 600 } else { 80 }).map(|byte| format!("{byte:02x}")).collect::<String>()));
        }
    }

    fn left(&mut self, conn: &mut Conn) {
        self.stories.forget(conn);
        self.news.left(conn);
    }

    fn answer(&mut self, conn: &mut Conn, answer: Vec<u8>, ours: bool) -> Option<Vec<u8>> {
        let kind = wire::kind(&answer);
        if ours && OURS.contains(&kind) {
            return Some(answer);
        }
        match kind {
            avatar::JOIN => return Some(avatar::join(&self.store.character(2), conn.location.as_ref()?)),
            avatar::APPEARS => return self.hero(conn),
            // Changes to the hero itself are ours; anybody else's are the recorded player's.
            avatar::CHANGES => {
                let own = Change::read(&mut crate::codec::Read::new(&answer[4..])).is_some_and(|change| change.key == self.store.character(2).key());
                return own.then_some(answer);
            }
            zone::BEGIN => return self.areas.begin(conn),
            // The hero's weapon has moves of its own, whoever wrote the answer.
            lookup::ANSWER => return Some(arms::first(&self.store, conn).dress(answer)),
            _ => {}
        }
        CONTENT.contains(&kind).then_some(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::{aside, turn};

    #[test]
    fn every_second_jump_is_another_flip() {
        let all: Vec<_> = (0..4).map(turn).collect();
        assert!(all[0].is_none() && all[1] != all[2] && all[1].is_some() && all[2].is_some() && all[3] == all[0]);
    }

    #[test]
    fn a_flip_goes_where_the_hero_goes() {
        // Looking along x, the right hand points along y.
        assert_eq!([[0., 5.], [0., -5.], [5., 1.], [0., 0.5], [-5., 2.]].map(|going| aside([1., 0.], going)), [Some(true), Some(false), None, None, None]);
    }
}
