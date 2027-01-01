//! Under the water of Metropolis and Gotham. DCUO only has the top of it: a sheet everybody walks on, with nothing below. Here a hero goes
//! under it and swims:
//! - who flies down into it, or falls from high up, breaks through; who stands on it dives with the button that opens doors.
//! - below it swims, whatever its way to get around is: for the game that is flying, with the moves DCUO made for Atlanteans. The server
//!   makes it a swimmer and says where the water is, how high it stands and how far it is to land (`sea` there).
//! - there is a ground, which goes down from the land. It is only drawn (`ps_water` in `shaders/effects.hlsl`), so nobody gets below it here.
//! - who swims up through the surface is out again, and gets around as before.
//!
//! The sheet is a `DCWaterBorderActor`. It lets everything through while the hero goes in or out or is under water, and holds everybody
//! up again afterwards.
use crate::inside::{self, put, read, AHEAD, ASIDE, CAMERA, CONTROLLER, FORWARD, OWN_WAY, PHYSICS, PLACE, SPEED, WAY_NOW};
use crate::shade::Camera;
use crate::{things, ways};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

type Vector = [f32; 3];

/// What everything is counted in: a hundred to the meter.
const METER: f32 = 100.;
/// The hero's middle is so far over its feet. Who walks on the water has it that far above; who stands still there floats, for DCUO, and has
/// it right at the surface.
const MIDDLE: f32 = 95.;
/// So far below the surface that middle is when it is in, and when it is out again.
const IN: f32 = 60.;
const OUT: f32 = 20.;
/// So fast it is taken down when it dives, and up when it comes out.
const TAKES: f32 = 700.;
/// Until it is so far down, and for so many milliseconds it isn't let up again: taking off with flight goes up at first. Less deep, the
/// camera has no room between the hero and what the game has below the surface.
const DOWN: f32 = 450.;
const HOLDS: u64 = 1300;
/// Who swims level stays at least so far below, or one would only see the water from above.
const LEVEL: f32 = 400.;
/// So near the ground it gets.
const OVER_GROUND: f32 = 130.;
/// Who flies down so fast goes in, and who falls so fast.
const FLIES_IN: f32 = 300.;
const FALLS_IN: f32 = 1500.;
/// The game has something in the way below the surface as well: whoever wants up is taken through from here.
const LID: f32 = 520.;
/// So far up the camera has to look for that: who swims backwards and looks at itself from above stays in.
const UP: f32 = 0.28;
/// A fast one goes on as fast as it came, at most so fast.
const RUSHES: f32 = 6000.;
/// So fast it swims when it can't fly, and sinks.
const PADDLES: f32 = 650.;
const SINKS: f32 = 60.;
/// Who runs over the water faster than that isn't asked whether it wants to dive.
const SLOW: f32 = 1100.;
/// Milliseconds: the sheet stays open for so long after somebody wanted in.
const OPEN: u64 = 1500;
/// The server is told again after so many, and flying is switched on again after so many.
const TELLS: u64 = 1200;
const SWITCHES_ON: u64 = 900;
/// The game's objects are looked through for sheets so many at a time, and all of them again after so many milliseconds.
const LOOKS_AT: usize = 5000;
const AGAIN: u64 = 2500;
pub const BUBBLES: usize = 24;

#[derive(Debug, Clone)]
struct Water {
    part: [f32; 4],
    high: f32,
    deep: f32,
    bends: Option<(f32, f32)>,
}

/// The waters of a map, and the picture of how far it is to land.
pub struct Sea {
    map: String,
    waters: Vec<Water>,
    x: f32,
    y: f32,
    step: f32,
    each: f32,
    pub wide: usize,
    pub tall: usize,
    pub of: Vec<u8>,
    /// In front of a beach: DCUO's own sand is under the water there, and who dives would be below that.
    shallow: Vec<bool>,
    /// Another one has another number.
    pub number: u32,
}

/// How far the ground is below the surface, so far from land: the same as `below` in the shader.
fn below(far: f32, deep: f32) -> f32 {
    (700. + 5300. * (1. - (-far / 17_000.).exp())).min(deep)
}

impl Sea {
    fn read(said: &Value) -> Option<Self> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        type Told = ([f32; 4], f32, f32, Option<(f32, f32)>);
        let number = |name: &str| said[name].as_f64().map(|number| number as f32);
        let waters = serde_json::from_value::<Vec<Told>>(said["waters"].clone()).ok()?.into_iter()
            .map(|(part, high, deep, bends)| Water { part: part.map(|one| one * METER), high: high * METER, deep: deep * METER, bends: bends.map(|(middle, much)| (middle * METER, much / METER)) }).collect::<Vec<_>>();
        let of: Vec<u8> = said["of"].as_str()?.as_bytes().chunks_exact(2).filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()).collect();
        let wide = said["wide"].as_u64()? as usize;
        let mut shallow = vec![false; of.len()];
        for (first, many) in serde_json::from_value::<Vec<(usize, usize)>>(said["shallow"].clone()).unwrap_or_default() {
            shallow.iter_mut().skip(first).take(many).for_each(|one| *one = true);
        }
        let (x, y, step, each) = (number("x")?, number("y")?, number("step")?, number("each")?);
        (wide > 1 && of.len() >= 2 * wide && of.len() % wide == 0 && !waters.is_empty()).then(|| Self {
            map: said["map"].as_str().unwrap_or("").to_uppercase(), waters, x: x * METER, y: y * METER, step: step * METER, each: each * METER,
            wide, tall: of.len() / wide, of, shallow, number: NUMBER.fetch_add(1, Relaxed) + 1,
        })
    }

    fn water(&self, x: f32, y: f32) -> Option<&Water> {
        self.waters.iter().find(|water| {
            let [x0, y0, x1, y1] = water.part;
            let from = y0 + water.bends.map_or(0., |(middle, much)| much * (x - middle) * (x - middle));
            (x0..=x1).contains(&x) && (from..=y1).contains(&y)
        })
    }

    /// The four squares of the picture around a place, and how much each of them counts.
    fn four(&self, x: f32, y: f32) -> [(u8, f32); 4] {
        let (i, k) = ((x - self.x) / self.step - 0.5, (y - self.y) / self.step - 0.5);
        let (i, k) = (i.clamp(0., self.wide as f32 - 1.), k.clamp(0., self.tall as f32 - 1.));
        let (a, b) = (i.fract(), k.fract());
        let at = |n: usize, m: usize| self.of[(k as usize + m).min(self.tall - 1) * self.wide + (i as usize + n).min(self.wide - 1)];
        [(at(0, 0), (1. - a) * (1. - b)), (at(1, 0), a * (1. - b)), (at(0, 1), (1. - a) * b), (at(1, 1), a * b)]
    }

    /// How far it is to land.
    fn far(&self, x: f32, y: f32) -> f32 {
        (self.four(x, y).iter().map(|(one, much)| f32::from(*one) * much).sum::<f32>() - 1.).max(0.) * self.each
    }

    /// Whether there is nothing but land around.
    fn is_dry(&self, x: f32, y: f32) -> bool {
        self.four(x, y).iter().all(|one| one.0 == 0)
    }

    /// Whether somebody can go in there.
    fn takes(&self, x: f32, y: f32) -> bool {
        let (i, k) = ((x - self.x) / self.step, (y - self.y) / self.step);
        let inside = i >= 0. && k >= 0. && i < self.wide as f32 && k < self.tall as f32;
        self.at(x, y).is_some() && !(inside && self.shallow[k as usize * self.wide + i as usize])
    }

    /// How high the surface and the ground are there. None: no water, or land.
    fn at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let water = self.water(x, y).filter(|_| !self.is_dry(x, y))?;
        Some((water.high, water.high - below(self.far(x, y), water.deep)))
    }
}

/// A sheet of water: its number among the game's objects, where it is, and what was taken from it while it is open.
struct Sheet {
    which: (usize, usize),
    took: Option<u32>,
}

#[derive(Clone, Copy, Default)]
struct Bubble {
    at: Vector,
    large: f32,
    age: f32,
    sways: f32,
}

struct State {
    sheets: Vec<Sheet>,
    class: usize,
    looking: usize,
    looked: u64,
    /// The hero is under water, since then; and the last place where it was in water.
    under: bool,
    since: u64,
    wet: Vector,
    open_until: u64,
    /// Until then it goes no higher than it was, or it is lifted out.
    down_until: u64,
    up_until: u64,
    last: f32,
    /// How fast it was a moment ago: the surface stops it, for the game.
    rush: f32,
    told: u64,
    switched: u64,
    bubbles: [Bubble; BUBBLES],
    next: usize,
    breath: f32,
    dice: u32,
    /// Where it swims now: how high the surface is.
    high: f32,
    deep: f32,
    noted: u64,
    filmed: u64,
}

static SEA: Mutex<Option<Arc<Sea>>> = Mutex::new(None);
static STATE: Mutex<State> = Mutex::new(State {
    sheets: Vec::new(), class: 0, looking: 0, looked: 0, under: false, since: 0, wet: [0.; 3], open_until: 0, down_until: 0, up_until: 0, last: 0., rush: 0., told: 0, switched: 0,
    bubbles: [Bubble { at: [0.; 3], large: 0., age: 0., sways: 0. }; BUBBLES], next: 0, breath: 0., dice: 0x2545_f491, high: 0., deep: 6000., noted: 0, filmed: 0,
});
/// The map the hero is on, and which one the server was asked about last.
static MAP: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
/// The server has the hero swim.
static SWIMS: AtomicBool = AtomicBool::new(false);
static UNDER: AtomicBool = AtomicBool::new(false);
/// It went in or out just now.
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// It stands on water, and the button was pressed there.
static STANDS: AtomicBool = AtomicBool::new(false);
static DIVES: AtomicBool = AtomicBool::new(false);
/// Flying is to be switched on or off, when the game can take that.
static SWITCH: AtomicBool = AtomicBool::new(false);
static SAYS: Mutex<Vec<Value>> = Mutex::new(Vec::new());
/// For the sound: how many splashes there were.
static SPLASHES: AtomicU32 = AtomicU32::new(0);

/// Which map the hero is on.
pub fn on(map: &str) {
    if let Ok(mut now) = MAP.lock() {
        if now.0 != map {
            now.0 = map.to_owned();
            if let Ok(mut sea) = SEA.lock() {
                *sea = None;
            }
        }
    }
}

/// Whether the server is to be asked for the water of this map: once for each.
pub fn wants() -> bool {
    MAP.lock().is_ok_and(|mut map| {
        let city = ["METROPOLIS/MMET101", "GOTHAM/MGOT101"].iter().any(|city| map.0.to_uppercase().starts_with(city));
        let wants = map.0 != map.1 && city;
        if map.0 != map.1 {
            map.1 = map.0.clone();
        }
        wants
    })
}

pub fn told(said: &Value) {
    let new = Sea::read(said);
    crate::graphics::note(&match &new {
        Some(sea) => format!("water of {}: {} of them, {} by {} squares", sea.map, sea.waters.len(), sea.wide, sea.tall),
        None => "water: none on this map".to_owned(),
    });
    if let Ok(mut sea) = SEA.lock() {
        *sea = new.map(Arc::new);
    }
}

/// The server says whether the hero swims.
pub fn swims(yes: bool) {
    SWIMS.store(yes, Relaxed);
}

/// What the server is to be told, in order.
pub fn says() -> Vec<Value> {
    SAYS.lock().map(|mut says| std::mem::take(&mut *says)).unwrap_or_default()
}

fn says_swim(yes: bool, wet: bool) {
    if let Ok(mut says) = SAYS.lock() {
        says.push(json!({"do": "swim", "in": yes, "wet": wet}));
    }
}

/// The hero is under water, or was a moment ago: what stops it there is no wall.
pub fn wet() -> bool {
    UNDER.load(Relaxed) || inside::now() < CROSSED.load(Relaxed) + 700
}

pub fn under() -> bool {
    UNDER.load(Relaxed)
}

/// It stands on water and could dive.
pub fn near() -> bool {
    STANDS.load(Relaxed)
}

/// The button was pressed. True: it dives.
pub fn press() -> bool {
    let dives = near();
    if dives {
        DIVES.store(true, Relaxed);
    }
    dives
}

/// For the sound: whether the hero is under water, and how many splashes there were.
pub fn sounds() -> (bool, u32) {
    (under(), SPLASHES.load(Relaxed))
}

/// Whether somebody goes in: so far over the surface, so fast, in the air with flight or falling.
fn goes_in(over: f32, speed: Vector, flies: bool, falls: bool) -> bool {
    let fast = speed.iter().map(|part| part * part).sum::<f32>().sqrt();
    // Some pictures ahead: the sheet has to be open before the hero is there.
    let soon = over < 260. + (-speed[2]).max(0.) * 0.14;
    soon && (flies && speed[2] < -FLIES_IN && -speed[2] > 0.22 * fast || falls && speed[2] < -FALLS_IN)
}

/// Up or down, as much as the player steers there: where the camera looks while it goes on ahead, or up with the jump button.
unsafe fn steers(body: usize) -> f32 {
    if crate::charge::jumps() {
        return 1.;
    }
    let way = read::<usize>(body, WAY_NOW);
    let controller = if way == 0 { 0 } else { read::<usize>(way, CONTROLLER) };
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    if camera == 0 { 0. } else { read::<Vector>(camera, FORWARD)[2] * read::<f32>(way, AHEAD).clamp(-1., 1.) }
}

/// Where the player wants to go, for who can't fly at the moment: in the middle of a fight the game doesn't let it.
unsafe fn drives(body: usize) -> Vector {
    let way = read::<usize>(body, WAY_NOW);
    let controller = if way == 0 { 0 } else { read::<usize>(way, CONTROLLER) };
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    let mut to: Vector = [0.; 3];
    if camera != 0 {
        let (seen, ahead, aside) = (read::<Vector>(camera, FORWARD), read::<f32>(way, AHEAD), read::<f32>(way, ASIDE));
        if seen.iter().chain([&ahead, &aside]).all(|part| part.is_finite()) {
            let (ahead, aside) = (ahead.clamp(-1., 1.), aside.clamp(-1., 1.));
            to = [seen[0] * ahead - seen[1] * aside, seen[1] * ahead + seen[0] * aside, seen[2] * ahead];
        }
    }
    if crate::charge::jumps() {
        to[2] = 1.;
    }
    to
}

fn chance(dice: &mut u32) -> f32 {
    *dice ^= *dice << 13;
    *dice ^= *dice >> 17;
    *dice ^= *dice << 5;
    *dice as f32 / u32::MAX as f32
}

impl State {
    /// Looks through some of the game's objects for sheets of water.
    unsafe fn finds(&mut self, now: u64) {
        self.sheets.retain(|sheet| things::is_there(sheet.which));
        if self.looking == 0 && now < self.looked + AGAIN {
            return;
        }
        let (objects, many) = things::objects();
        let end = (self.looking + LOOKS_AT).min(many);
        for number in self.looking..end {
            let object = read::<usize>(objects, 8 * number);
            if object == 0 {
                continue;
            }
            let class = things::class(object);
            if class == 0 || self.class != 0 && class != self.class || self.class == 0 && !things::text(class).eq_ignore_ascii_case("DCWaterBorderActor") {
                continue;
            }
            self.class = class;
            if self.sheets.iter().all(|sheet| sheet.which != (number, object)) && !things::text(object).to_ascii_uppercase().starts_with("DEFAULT__") {
                self.sheets.push(Sheet { which: (number, object), took: None });
                let at: Vector = read(object, PLACE);
                crate::graphics::note(&format!("water: a sheet, {} at {:.0} {:.0} {:.0}", things::text(object), at[0], at[1], at[2]));
            }
        }
        if end >= many {
            (self.looking, self.looked) = (0, now);
        } else {
            self.looking = end;
        }
    }

    unsafe fn opens(&mut self) {
        for sheet in self.sheets.iter_mut().filter(|sheet| sheet.took.is_none()) {
            sheet.took = Some(things::loose(sheet.which.1));
        }
    }

    unsafe fn closes(&mut self) {
        for sheet in &mut self.sheets {
            if let Some(took) = sheet.took.take().filter(|_| things::is_there(sheet.which)) {
                things::tight(sheet.which.1, took);
            }
        }
    }

    fn breathes(&mut self, at: Vector, spread: f32, large: f32) {
        let mut some = || chance(&mut self.dice) * 2. - 1.;
        let off = [some() * spread, some() * spread, some() * spread];
        let (size, sways) = (some().abs(), some() * 3.);
        self.bubbles[self.next % BUBBLES] = Bubble { at: std::array::from_fn(|n| at[n] + off[n]), large: (0.9 + 4.6 * size * size) * large, age: 0., sways };
        self.next += 1;
    }

    /// The bubbles rise, swaying, get larger, and are gone at the surface.
    fn bubbles_rise(&mut self, seconds: f32) {
        let high = self.high;
        for bubble in self.bubbles.iter_mut().filter(|bubble| bubble.large > 0.) {
            bubble.age += seconds;
            let up = 70. + 16. * bubble.large;
            bubble.at[0] += (bubble.age * 5. + bubble.sways).sin() * 26. * seconds;
            bubble.at[1] += (bubble.age * 4.3 + 2. * bubble.sways).cos() * 26. * seconds;
            bubble.at[2] += up * seconds;
            if bubble.at[2] > high || bubble.age > 9. {
                bubble.large = 0.;
            }
        }
    }

    fn crosses(&mut self, goes_in: bool, at: Vector, fast: f32, now: u64) {
        (self.under, self.since) = (goes_in, now);
        UNDER.store(goes_in, Relaxed);
        CROSSED.store(now, Relaxed);
        SPLASHES.fetch_add(1, Relaxed);
        self.told = now;
        says_swim(goes_in, true);
        if goes_in {
            (0..BUBBLES).for_each(|_| self.breathes([at[0], at[1], at[2] - 30.], 95., 1.25));
        }
        crate::graphics::note(&format!("water: {} at {:.0} {:.0} {:.0}, {:.0} m/s, {} sheets", if goes_in { "in" } else { "out" }, at[0], at[1], at[2], fast / METER, self.sheets.len()));
    }
}

/// How high the water stands there, if there is any.
pub fn level(at: Vector) -> Option<f32> {
    let sea = SEA.lock().ok()?.clone()?;
    sea.at(at[0], at[1])?;
    sea.water(at[0], at[1]).map(|water| water.high).filter(|high| *high < at[2] + 20. * METER)
}

/// Once a picture, on the game's own time, for the player's own hero, after the game moved it.
pub unsafe fn tick(body: usize, flies: bool, seconds: f32) {
    let sea = SEA.lock().ok().and_then(|sea| sea.clone());
    let Ok(mut state) = STATE.lock() else { return };
    let state = &mut *state;
    let now = inside::now();
    let mut place: Vector = read(body, PLACE);
    let mut speed: Vector = read(body, SPEED);
    let fast = speed.iter().map(|part| part * part).sum::<f32>().sqrt();
    let (step, rises) = (seconds.clamp(0., 0.05), speed[2]);
    state.rush = fast.max(state.rush - 9000. * step).min(RUSHES);
    let here = sea.as_ref().and_then(|sea| sea.at(place[0], place[1]));
    let water = sea.as_ref().and_then(|sea| sea.water(place[0], place[1]));
    // Far away from all water, or out of it by a door, a map or a boss.
    if water.is_none_or(|water| place[2] > water.high + 40. * METER) || place.iter().any(|part| !part.is_finite()) {
        STANDS.store(false, Relaxed);
        if state.under {
            state.under = false;
            UNDER.store(false, Relaxed);
        }
        state.closes();
        if SWIMS.load(Relaxed) && now > state.told + TELLS {
            state.told = now;
            says_swim(false, false);
        }
        return;
    }
    let Some(water) = water else { return };
    (state.high, state.deep) = (water.high, water.deep);
    state.finds(now);
    state.bubbles_rise(seconds.clamp(0., 0.1));
    let over = place[2] - water.high;
    let physics = read::<u8>(body, PHYSICS);
    let held = crate::carried::goes_on() || crate::toss::goes_on() || things::leaves(false);
    // What the game does with it there, for whoever reads the log.
    let to = if flies || state.under { steers(body) } else { 0. };
    let busy = now < state.open_until + 500 || now < CROSSED.load(Relaxed) + 1500;
    if over.abs() < 600. && now > state.filmed + if busy { 400 } else { 15_000 } {
        state.filmed = now;
        crate::graphics::note(&format!("water: over {over:.0}, goes {:.0} {:.0} {:.0}, physics {physics}, flies {flies}, under {}, open {}, wet {}, dive {}, swims {}, steers {to:.2}", speed[0], speed[1], speed[2], state.under, state.sheets.iter().filter(|sheet| sheet.took.is_some()).count(), here.is_some(), STANDS.load(Relaxed), SWIMS.load(Relaxed)));
    }

    if !state.under {
        // On top of it: that is where it can dive.
        let near = if flies { over < MIDDLE + 200. } else { over < MIDDLE + 40. && speed[2].abs() < 250. };
        let takes = sea.as_ref().is_some_and(|sea| sea.takes(place[0], place[1]));
        STANDS.store(takes && near && over > -IN && fast < SLOW && !held, Relaxed);
        if takes && !held {
            let pressed = DIVES.swap(false, Relaxed);
            // Close above it nothing goes further down, for the game: there it counts where the player steers.
            let steered = flies && to < -0.4 && over < MIDDLE + 120. && now > CROSSED.load(Relaxed) + 1200;
            if pressed || over > -OUT && (steered || goes_in(over, speed, flies, physics == 2)) {
                (state.open_until, state.up_until) = (now + OPEN, 0);
            }
        }
        if now < state.open_until {
            state.opens();
            // DCUO holds who is at the surface there, and whatever else is in the way holds nobody either.
            if pressed_through(over) {
                let takes = state.rush.max(TAKES);
                put(body, SPEED, [speed[0], speed[1], speed[2].min(-takes)]);
                place[2] -= takes * step;
                things::place_at(body, place);
            }
        } else if now < state.up_until && over < MIDDLE + 10. {
            place[2] = place[2].max(state.last) + state.rush.max(TAKES) * step;
            state.last = place[2];
            things::place_at(body, place);
        } else if over > MIDDLE + 4. || now > state.up_until + 200 {
            state.closes();
        }
        if over < -IN && here.is_some_and(|here| place[2] > here.1 - 12. * METER) {
            (state.wet, state.last, state.down_until) = (place, place[2], now + HOLDS);
            state.crosses(true, place, fast, now);
        } else if SWIMS.load(Relaxed) && now > state.told + TELLS {
            state.told = now;
            says_swim(false, false);
        }
        return;
    }

    // --- under water
    STANDS.store(false, Relaxed);
    DIVES.store(false, Relaxed);
    state.opens();
    if over > -OUT && (now > state.down_until || over > MIDDLE) {
        state.crosses(false, place, fast, now);
        (state.open_until, state.up_until) = (now, now + 700);
        // Who doesn't fly by itself hops out, and comes down on the water.
        put(body, SPEED, [speed[0], speed[1], speed[2].max(TAKES).max(0.9 * state.rush)]);
        state.last = place[2];
        return;
    }
    if !SWIMS.load(Relaxed) && now > state.told + TELLS {
        state.told = now;
        says_swim(true, false);
    }
    // Swimming is flying, for the game: that is switched on as soon as the hero can.
    let own = read::<usize>(body, OWN_WAY);
    let can = own != 0 && ways::can_fly();
    let busy = held || inside::doing(body) != inside::NO_MOVE;
    let new = now < state.since + 4 * SWITCHES_ON;
    if SWIMS.load(Relaxed) && can && read::<usize>(body, WAY_NOW) != own && now > state.switched + if new { SWITCHES_ON } else { 3 * SWITCHES_ON } && now > state.since + 150 && !busy {
        state.switched = now;
        if new {
            state.down_until = now + HOLDS;
        }
        SWITCH.store(true, Relaxed);
    }
    let mut moved = false;
    if now < state.down_until {
        let down = if over > -DOWN { state.last - (TAKES * 0.8).max(0.7 * state.rush) * step } else { state.last };
        if place[2] > down {
            place[2] = down;
            moved = true;
        }
        if speed[2] > 0. {
            speed[2] = 0.;
            put(body, SPEED, speed);
        }
    }
    if !flies {
        // Until then it sinks slowly, and swims as well as it can. What it came down with is gone soon.
        let (to, much) = (drives(body), (4. * step).min(1.));
        for n in 0..3 {
            let want = to[n] * PADDLES - if n == 2 { SINKS } else { 0. };
            speed[n] += (want - speed[n]) * if n == 2 && speed[2] < want { 1. } else { much };
        }
        if now < state.down_until {
            speed[2] = speed[2].min(0.);
        }
        put(body, SPEED, speed);
    }
    match here {
        Some((_, ground)) => {
            state.wet = place;
            let least = ground + OVER_GROUND;
            if place[2] < least {
                // Softly, unless it is far below.
                place[2] += (least - place[2]).min((900. * seconds).max((least - place[2]) * 0.35));
                moved = true;
                if speed[2] < 0. {
                    put(body, SPEED, [speed[0], speed[1], 0f32]);
                }
            } else if to > UP && over > -LID && now > state.down_until {
                // Something there stops it, though nobody sees what: through that it is taken.
                if rises < 250. {
                    place[2] = place[2].max(state.last) + state.rush.max(TAKES) * to.max(0.5) * step;
                    moved = true;
                }
            } else if speed[2] < 60. && over > -LEVEL && place[2] - 40. > least {
                place[2] -= (over + LEVEL).min(320. * seconds);
                moved = true;
            }
        }
        // Under the city there is no water.
        None => {
            let back: Vector = std::array::from_fn(|n| state.wet[n] - place[n]);
            place = [place[0] + back[0], place[1] + back[1], place[2]];
            moved = true;
            put(body, SPEED, [-0.2 * speed[0], -0.2 * speed[1], speed[2]]);
        }
    }
    if moved {
        things::place_at(body, place);
    }
    state.last = place[2];
    // It breathes out, and the faster it swims, the more air there is around it.
    state.breath += seconds * (1.1 + (fast / 260.).min(16.));
    while state.breath >= 1. {
        state.breath -= 1.;
        let turn = (read::<i32>(body, inside::YAW) & 0xffff) as f32 * std::f32::consts::TAU / 65536.;
        let head = [place[0] + 25. * turn.cos() - speed[0] * 0.02, place[1] + 25. * turn.sin() - speed[1] * 0.02, place[2] + 35. - speed[2] * 0.02];
        state.breathes(head, if fast > 700. { 48. } else { 10. }, 1.);
    }
    if now > state.noted + 15_000 {
        state.noted = now;
        crate::graphics::note(&format!("water: {:.1} m down, ground {:.1} m further, {:.0} m/s, swims {}, flies {flies}, sheets {}", -over / METER, here.map_or(0., |here| (place[2] - here.1) / METER), fast / METER, SWIMS.load(Relaxed), state.sheets.len()));
    }
}

/// Right at the surface, from above.
fn pressed_through(over: f32) -> bool {
    (-IN - 20. ..MIDDLE + 60.).contains(&over)
}

/// From where the game reads its controller.
pub unsafe fn on_the_games_time() {
    if SWITCH.swap(false, Relaxed) && under() {
        inside::toggle_way();
    }
}

/// How far away the camera may be: from above the water one doesn't see who is under it. None: as far as the player wants.
pub unsafe fn nearer(way: usize, body: usize) -> Option<f32> {
    if !under() {
        return None;
    }
    let high = STATE.try_lock().ok()?.high;
    let controller = read::<usize>(way, CONTROLLER);
    let camera = if controller == 0 { return None } else { read::<usize>(controller, CAMERA) };
    let seen: Vector = if camera == 0 { return None } else { read(camera, FORWARD) };
    let place: Vector = read(body, PLACE);
    limit(high - place[2], seen[2])
}

/// `deep`: how far below the surface the hero is; `down`: how far down the camera looks (-1: straight).
fn limit(deep: f32, down: f32) -> Option<f32> {
    // It looks over the hero's shoulder, from a bit above.
    (down < -0.02).then(|| ((deep - 85.) / -down).max(130.))
}

/// What the shader gets.
#[derive(Clone)]
pub struct Shown {
    pub sea: Arc<Sea>,
    /// How high the surface is over the camera, how deep the water is at most, how bright the day is, and the time.
    pub how: [f32; 4],
    /// Where on the picture the camera is, and how much of it a unit of the world is.
    pub chart: [f32; 4],
    pub much: f32,
    pub splash: f32,
    pub bubbles: [[f32; 4]; BUBBLES],
}

pub fn shown(camera: &Camera) -> Option<Shown> {
    if !wet() {
        return None;
    }
    let sea = SEA.lock().ok()?.clone()?;
    let state = STATE.lock().ok()?;
    let water = sea.water(camera.at[0], camera.at[1])?;
    let above = water.high - camera.at[2];
    if above < -70. || (water.high - state.high).abs() > 100. {
        return None;
    }
    let day = crate::clock::light(crate::clock::hour());
    let since = (inside::now().saturating_sub(CROSSED.load(Relaxed))) as f32 / 1000.;
    let bubbles = std::array::from_fn(|n| {
        let one = &state.bubbles[n];
        [one.at[0] - camera.at[0], one.at[1] - camera.at[1], one.at[2] - camera.at[2], one.large]
    });
    let (wide, tall) = (sea.wide as f32 * sea.step, sea.tall as f32 * sea.step);
    Some(Shown {
        how: [above, water.deep, 0.24 + 0.76 * day, (inside::now() % 3_600_000) as f32 / 1000.],
        chart: [(camera.at[0] - sea.x) / wide, (camera.at[1] - sea.y) / tall, 1. / wide, 1. / tall],
        much: 1., splash: (1. - since / 0.7).clamp(0., 1.).powi(2), bubbles, sea,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sea of ten by ten squares of twelve meters with land to the left, and a pond in the land.
    fn sea() -> Sea {
        let of: String = (0..100).map(|n| match (n % 10, n / 10) { (0..4, _) => "00", (4, _) => "01", (x, _) => ["07", "0d", "13", "19", "1f"][x - 5] }).collect();
        Sea::read(&json!({"map": "Gotham/MGOT101/MGOT101", "waters": [[[0., 0., 12., 12.], -5., 4., null], [[-900., 60., 900., 900.], -80., 60., [60., 0.01]], [[-900., -900., 900., 900.], -13., 60., null]],
            "x": 0., "y": 0., "step": 12., "wide": 10, "each": 2., "shallow": [[5, 1]], "of": of})).unwrap()
    }

    #[test]
    fn the_ground_goes_down_from_the_land() {
        let sea = sea();
        assert!(sea.at(1000., 5000.).is_none() && sea.is_dry(1000., 5000.) && (sea.wide, sea.tall) == (10, 10));
        let (high, near) = sea.at(5400., 5000.).unwrap();
        let (_, far) = sea.at(11_000., 5000.).unwrap();
        assert!(high == -1300. && (-2010. ..-1990.).contains(&near) && far < near - 1000., "{near} {far}");
        // Behind the dam the water stands lower, and beyond the picture it is as at its edge.
        assert_eq!((sea.at(6000., 6100.).unwrap().0, sea.at(11_900., 6100.).unwrap().0), (-8000., -1300.));
        assert!((sea.far(90_000., 5000.) - 6000.).abs() < 1. && below(1e6, 6000.) == 6000. && below(1e6, 400.) == 400.);
        assert_eq!(sea.water(600., 600.).unwrap().high, -500.);
        // In front of a beach nobody dives.
        assert!(!sea.takes(6600., 600.) && sea.at(6600., 600.).is_some() && sea.takes(6600., 1800.) && !sea.takes(1000., 5000.) && sea.takes(90_000., 5000.));
    }

    #[test]
    fn who_wants_in_gets_in() {
        // Flying down into it, and falling from high up; not flying along it, walking on it, or hopping there.
        assert!(goes_in(300., [500., 0., -900.], true, false) && goes_in(400., [0., 0., -2400.], false, true) && goes_in(900., [0., 0., -6000.], true, false));
        assert!(!goes_in(100., [3000., 0., -350.], true, false) && !goes_in(100., [500., 0., 0.], true, false) && !goes_in(100., [600., 0., -700.], false, true) && !goes_in(3000., [0., 0., -900.], true, false));
    }

    #[test]
    fn the_camera_stays_below() {
        assert!(limit(400., 0.3).is_none() && (limit(400., -0.5).unwrap() - 630.).abs() < 1. && limit(100., -1.) == Some(130.));
    }
}
