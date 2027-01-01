//! The Speed Force. In super speed Q breaks the usual limit for as long as it is held (`limit`): the lightning behind the hero grows and
//! stays blue, and the hero becomes a blur (`ps_blur`). Fast enough, T is offered: a dome closes around the hero
//! (`ps_force`), with a menu of places to go to (`menu`) and music of its own (`doom`). The hero runs on in there: the game believes that
//! the keys are still held (`hooks`), and as soon as nothing of the world can be seen it runs on the spot (`stays`), so that it comes out
//! where it went in and into nothing on the way.
//!
//! DCUO itself lets nobody run faster than about 82 metres a second (183 mph), whatever it is told. What is missing past that `ways` moves
//! the hero on by itself (`misses`).
//!
//! The moment the key breaks the limit there is a sonic boom: a cone of vapour, a ring over the ground and through the picture (`ps_boom`),
//! a kick, and its sound (`sound`). `ps_boom` also opens the view the more the faster it gets.
//!
//! Flying it is the same key and the same boom, without the way into the Speed Force (`boosts`). And who gathers on the ground first (`launch`)
//! runs off past the limit at once, for a moment without any key: the lightning of that is `gathers` and `bursts`.
//!
//! Everything here is only this player's: the server hears of nothing but where to go. Others see a fast hero without the lightning.
//!
//! The colours, sizes and keys are the numbers right below. The lightning has pictures of its own (`ART`): FLASH and TRAIL, with the
//! same sixteen in each, in the folder `VFX` of the content like the other sheets. Without them it is made of those everybody has (`plain`).
use crate::limit::{self, soft, Limit};
use crate::shade::Camera;
use crate::sprites::{self, band, faces, ground, Flat, PARTS};
use crate::{doom, hooks, inside, launch, menu, sound, ways};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS};

type Vector = [f32; 3];

/// The keys. DCUO has both (the next target, the next tray): it does not hear them while they mean something here.
pub const BREAKS: u8 = b'Q';
pub const ENTERS: u8 = b'T';
/// The light of the trail, the same past the limit: there is no white lightning. (The larger pictures have their colours in them.)
const BLUE: Vector = [0.22, 0.55, 1.0];
/// And in the dome.
const GOLD: Vector = [1.0, 0.62, 0.16];
/// The trail begins at this many miles per hour.
const TRAILS: f32 = 28.;
/// The dome, in the game's units (100 are a metre): the camera has to have room in it.
const DOME: f32 = 2200.;
/// The first half of the time it is only a ball of lightning around the hero, this share of its size; then it bursts open over the camera.
const BALL: f32 = 0.155;
/// Seconds it takes to close and to open again; and how long it waits for another map.
const CLOSES: f32 = 1.3;
const OPENS: f32 = 0.8;
const TRAVELS: f32 = 12.;
const M: f32 = 100.;
/// How much more of the world the picture shows in its middle: past the limit, for a moment with the boom, and in the dome.
const WIDER: (f32, f32, f32) = (0.19, 0.14, 0.10);
/// A boom lasts so many seconds, comes from so many miles per hour on, and not again for so long.
const BOOMS: f32 = 0.85;
const BOOMS_MPH: f32 = 22.;
const BOOMS_AGAIN: f32 = 1.6;
/// Off with super speed: how far past the limit that goes and how many seconds the hero runs on for that, with next to nothing gathered and
/// what all of it adds; and how long one waits for super speed to be switched on.
const LAUNCH: (f32, f32) = (0.50, 0.50);
const LAUNCHES_FOR: (f32, f32) = (1.0, 1.4);
const LAUNCH_WAITS: f32 = 0.9;
/// The lightning of that lasts so many seconds.
const BURSTS: f32 = 0.55;
/// So long a trail is kept, in the game's units.
const LONG: f32 = 60. * M;

/// Our own sheets, in the order they follow those of `sprites`.
pub const ART: [&str; 2] = ["FLASH", "TRAIL"];
const FLASH_: usize = sprites::SHEETS.len();
const TRAIL_: usize = FLASH_ + 1;

/// The places in the dome's menu: what it is called, and what the server is told. All others are below them, from the server's own list.
pub const PLACES: [(&str, &str, &str); 12] = [
    ("Metropolis", "warp", "metropolis"),
    ("Gotham City", "map", "GOTHAM/MGOT101/MGOT101"),
    ("Hall of Doom", "map", "HEADQUARTERS/MHQS102/MHQS102"),
    ("Watchtower", "map", "HEADQUARTERS/MHQS103/MHQS103"),
    ("House of Legends", "map", "HEADQUARTERS/MHQS104/MHQS104"),
    ("Batcave", "map", "LOCALES/MLOC109/MLOC109"),
    ("Arkham Asylum", "map", "LOCALES/MLOC107/MLOC107"),
    ("Coast City", "map", "ADVENTUREZONES/MADV114/MADV114"),
    ("Atlantis", "map", "LOCALES/MLOC136/MLOC136"),
    ("Khandaq", "map", "ADVENTUREZONES/MADV111/MADV111"),
    ("Krypton", "map", "ADVENTUREZONES/MADV152/MADV152"),
    ("DCUO's Speed Force", "map", "PLAYROOMS/MPYR0308/MPYR0308"),
];

/// What the shaders get.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Shown {
    /// How far the dome is closed, the light when that happens, and the time.
    pub dome: f32,
    pub flash: f32,
    pub time: f32,
    /// How much of a blur the hero is; which way it runs, and how many units it smears.
    pub blur: f32,
    pub way: Vector,
    pub smear: f32,
    /// How much wider the view is; how far the boom has come, 0 to 1, and how strong it is: 0 is none.
    pub wide: f32,
    pub boom: (f32, f32),
}

impl Shown {
    pub const RADIUS: f32 = DOME;

    pub fn is_wide(&self) -> bool {
        self.wide > 0.003 || self.boom.1 > 0.
    }

    pub fn is_dome(&self) -> bool {
        self.dome > 0.001 || self.flash > 0.004
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Runs,
    Inside,
    /// It opens again.
    Leaves,
    /// Off to somewhere: since then, and whether the old map is gone.
    Travels(f32, bool),
}

struct Force {
    limit: Limit,
    phase: Phase,
    dome: f32,
    flash: f32,
    time: f32,
    mph: f32,
    /// How bright the trail is: it comes and goes softly.
    trail: f32,
    /// Seconds since the last boom, and whether this press of the key had its own.
    boom: f32,
    boomed: bool,
    /// For the log: since the key went down, the next line, and the fastest it was.
    held: (f32, f32, f32),
    way: Vector,
    /// It flies and does not run.
    flies: bool,
    /// Off: with how much and since when that waits; how many seconds it still runs by itself for it, and how far past the limit; and the
    /// seconds since it went off, from where, and how strongly.
    waits: Option<(f32, f32)>,
    off: (f32, f32),
    burst: (f32, Vector, f32),
    /// Where the hero was, the newest last.
    path: VecDeque<Vector>,
}

static FORCE: Mutex<Force> = Mutex::new(Force { limit: Limit::NEW, phase: Phase::Runs, dome: 0., flash: 0., time: 0., mph: 0., trail: 0., boom: 100., boomed: false, held: (0., 0., 0.), way: [1., 0., 0.], flies: false, waits: None, off: (0., 0.), burst: (100., [0.; 3], 0.), path: VecDeque::new() });
/// What the game's own movement asks for: how far past the limit, and whether the hero is held.
static BROKE: AtomicU32 = AtomicU32::new(0);
/// What super speed would be without the key, in the game's units a second, as the game was told last; and how often it asked.
static USUAL: AtomicU32 = AtomicU32::new(0);
static ASKS: AtomicU32 = AtomicU32::new(0);
/// The key was pressed by somebody who has super speed but runs on foot: until then a line says what to do.
static FOOT: AtomicU64 = AtomicU64::new(0);
/// The key is held, or the dome is there: its music plays.
static PLAYS: AtomicBool = AtomicBool::new(false);
/// The hero runs on by itself; and on the spot, since nothing of the world can be seen.
static RUNS_ON: AtomicBool = AtomicBool::new(false);
static STAYS: AtomicBool = AtomicBool::new(false);
static SPOT: Mutex<Option<Vector>> = Mutex::new(None);
/// So long nothing made it run although it should (seconds), and whether the last means is needed for that.
static IDLE: AtomicU32 = AtomicU32::new(0);
static BY_ITSELF: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);
/// The key is held and the hero flies.
static BOOSTS: AtomicBool = AtomicBool::new(false);
/// And that long enough to be meant: a letter typed into the chat sends nobody off.
static MEANT: AtomicBool = AtomicBool::new(false);
const MEANS: f32 = 0.22;
/// Off, with so much gathered: 0 is not; the hero runs by itself for it, and for how long already; and something was in the way.
static GO: AtomicU32 = AtomicU32::new(0);
static LAUNCHES: AtomicBool = AtomicBool::new(false);
static SINCE: AtomicU32 = AtomicU32::new(0);
static BLOCKED: AtomicBool = AtomicBool::new(false);
/// It would go off, but super speed is not on yet.
static WAITS: AtomicBool = AtomicBool::new(false);
static ENTER: AtomicBool = AtomicBool::new(false);
static OFFERS: AtomicBool = AtomicBool::new(false);
static INSIDE: AtomicBool = AtomicBool::new(false);
/// Whether the player ever held the key: until then a line says what it does.
static KNOWN: AtomicBool = AtomicBool::new(false);
static KNOWN_UP: AtomicBool = AtomicBool::new(false);

fn length(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

/// How fast super speed is now, where `usual` is what it would be.
pub fn pace(usual: f32) -> f32 {
    ASKS.fetch_add(1, Relaxed);
    USUAL.store((if usual < 200. { usual * 100. } else { usual }).to_bits(), Relaxed);
    // Who gathers stays where it is, whatever keys are held.
    if launch::gathers() {
        return usual * 0.01;
    }
    limit::pace(usual, f32::from_bits(BROKE.load(Relaxed)))
}

/// How fast the hero should be while the key is held, in the game's units a second, where the game itself makes it `own` fast.
pub fn wants(own: f32) -> Option<f32> {
    let broke = f32::from_bits(BROKE.load(Relaxed));
    (broke > 0.02 && own.is_finite() && !RUNS_ON.load(Relaxed)).then(|| limit::pace(own.max(2500.), broke))
}

/// The hero flies and the key is held: it is a boost, for whatever wants to know.
pub fn boosts() -> bool {
    BOOSTS.load(Relaxed)
}

/// Who hovers and holds it flies ahead.
pub fn boosts_ahead() -> bool {
    boosts() && MEANT.load(Relaxed)
}

/// The hero lets go of what it gathered: `much` of all there can be.
pub fn launch(much: f32) {
    GO.store(much.clamp(0.01, 1.).to_bits(), Relaxed);
}

/// It is on its way for that, and runs ahead also when nobody holds a key.
pub fn launches() -> bool {
    LAUNCHES.load(Relaxed)
}

/// That has only just begun: whatever move the hero is still in the middle of is over.
pub fn has_just_launched() -> bool {
    launches() && f32::from_bits(SINCE.load(Relaxed)) < 0.5
}

/// It is about to, as soon as super speed is on: whatever holds the hero has to let go of it for that.
pub fn waits() -> bool {
    WAITS.load(Relaxed)
}

/// How far the hero is moved in a picture right after that, where the game itself moved it `went`: that takes its time to get going.
pub fn hurries(wanted: f32, went: f32, seconds: f32) -> f32 {
    let share = 0.2 + 0.8 * soft(f32::from_bits(SINCE.load(Relaxed)) / 0.18);
    (wanted * share * seconds.clamp(0., 0.05) - went).clamp(0., 700.)
}

/// It ran into something.
pub fn blocked() {
    BLOCKED.store(true, Relaxed);
}

/// A line of somebody else's.
pub fn note(what: &str) {
    say(what);
}

/// How far the hero still has to be moved in this picture, where the game itself moved it `went`: nothing for who runs into something or
/// has only just begun.
pub fn misses(wanted: f32, went: f32, seconds: f32) -> f32 {
    let seconds = seconds.clamp(0., 0.05);
    if seconds < 0.001 || went < 1500. * seconds { 0. } else { (wanted * seconds - went).clamp(0., 700.) }
}

/// The same after the game had forgotten where the hero was put: it is back there, and the whole way of this picture is still to go.
pub fn lacks(wanted: f32, seconds: f32) -> f32 {
    (wanted * seconds.clamp(0., 0.05)).clamp(0., 1000.)
}

/// How often it did since the key went down, and how far that was at most: for the log.
static FORGOT: (AtomicU32, AtomicU32) = (AtomicU32::new(0), AtomicU32::new(0));

pub fn forgotten(far: f32) {
    FORGOT.0.fetch_add(1, Relaxed);
    FORGOT.1.fetch_max(far as u32, Relaxed);
}

/// What came of that, for the log: how fast it should be and the game made it, how far it was to be moved and was, and how much higher or
/// lower than meant it ended up.
pub fn moved(wanted: f32, own: f32, more: f32, went: f32, up: f32) {
    static TIMES: AtomicU32 = AtomicU32::new(0);
    let times = TIMES.fetch_add(1, Relaxed);
    if times < 8 || times % 90 == 0 {
        say(&format!("  moved on: {:.0} mph wanted, {:.0} by the game, {more:.0} more in this picture, came {went:.0}, {up:.1} up", wanted / 44.704, own / 44.704));
    }
}

/// The hero runs, whether or not anybody still holds a key for that.
pub fn runs_on() -> bool {
    RUNS_ON.load(Relaxed)
}

/// The game has to be told on every picture that the hero wants to go ahead.
pub fn by_itself() -> bool {
    BY_ITSELF.load(Relaxed) && RUNS_ON.load(Relaxed)
}

/// Once a picture, on the game's own time: whether the hero is told to go anywhere. If nobody does, the key for it is pressed for the
/// game; and if it does not care for that either, it is told in its own words.
pub fn goes(pushed: bool, seconds: f32) {
    if !RUNS_ON.load(Relaxed) {
        IDLE.store(0, Relaxed);
        BY_ITSELF.store(false, Relaxed);
        return;
    }
    if pushed {
        return;
    }
    let before = f32::from_bits(IDLE.load(Relaxed));
    let idle = before + seconds.clamp(0., 0.1);
    IDLE.store(idle.to_bits(), Relaxed);
    if before < 0.12 && idle >= 0.12 {
        say("nobody holds a key to run: pressing it for the game");
        hooks::look_at_run(true);
    } else if idle >= 0.45 && !BY_ITSELF.swap(true, Relaxed) {
        say("the game does not run for that key: telling it in every picture");
    }
}

/// Where the hero has to be put back to, as it runs on the spot. `stands`: it is on the ground.
pub fn stays(at: Vector, stands: bool) -> Option<Vector> {
    let mut spot = SPOT.lock().ok()?;
    if !STAYS.load(Relaxed) {
        *spot = None;
        return None;
    }
    let far = spot.map_or(0., |there| length(plus(at, there, -1.)));
    if far > 1200. {
        say(&format!("the hero is {:.0} m from where it was put: it stays here now", far / M));
        *spot = Some(at);
    } else if spot.is_none() && stands {
        *spot = Some(at);
    }
    spot.filter(|_| far > 1. && far <= 1200.)
}

/// How fast the legs of the hero should go in there: as fast as they can, also when a wall it can't see holds it up. `turn`: where it looks.
pub fn legs(speed: Vector, turn: f32) -> Vector {
    const DASHES: f32 = 4600.;
    let level = speed[0].hypot(speed[1]);
    if level > 600. { [speed[0] / level * DASHES, speed[1] / level * DASHES, 0.] } else { [turn.cos() * DASHES, turn.sin() * DASHES, 0.] }
}

/// For the game to look at that again: a number that changes whenever the pace did.
pub fn asked() -> u32 {
    (f32::from_bits(BROKE.load(Relaxed)) * 60.) as u32 + if launch::gathers() { 1000 } else { 0 }
}

/// The dome is there and its menu is up.
pub fn is_inside() -> bool {
    INSIDE.load(Relaxed)
}

/// Its music plays: while the key that breaks the limit is held, and in the dome until the hero is somewhere else.
pub fn plays() -> bool {
    PLAYS.load(Relaxed)
}

pub fn offers() -> bool {
    OFFERS.load(Relaxed)
}

/// Whether to say what the key does.
pub fn hints() -> bool {
    !KNOWN.load(Relaxed) && ways::super_speed() && crate::speedo::current_mph() > TRAILS
}

/// The same for who flies.
pub fn hints_up() -> bool {
    !KNOWN_UP.load(Relaxed) && ways::flies() && crate::speedo::current_mph() > 20.
}

/// Whether to say that super speed has to be switched on first.
pub fn on_foot() -> bool {
    inside::now() < FOOT.load(Relaxed) && !ways::super_speed()
}

/// A key goes down or up, and no menu is open. True: the game must not hear of it.
pub fn key(message: u32, w: usize, again: bool) -> bool {
    static OURS: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    if message == WM_KILLFOCUS {
        HELD.store(false, Relaxed);
        return false;
    }
    let Some(which) = [BREAKS, ENTERS].iter().position(|key| usize::from(*key) == w) else { return false };
    match message {
        WM_KEYDOWN => {
            let means = if which == 0 { ways::super_speed() || ways::flies() } else { offers() };
            if !again {
                if which == 0 && !means && ways::could_run() && ways::sprints() {
                    FOOT.store(inside::now() + 3500, Relaxed);
                    say("Q while sprinting on foot: super speed is switched off");
                }
                OURS[which].store(means, Relaxed);
                if means && which == 1 {
                    ENTER.store(true, Relaxed);
                }
            }
            // Held since before super speed began it counts from then on.
            if which == 0 && means {
                HELD.store(true, Relaxed);
                if ways::flies() { &KNOWN_UP } else { &KNOWN }.store(true, Relaxed);
                return true;
            }
            OURS[which].load(Relaxed)
        }
        WM_KEYUP => {
            if which == 0 {
                HELD.store(false, Relaxed);
            }
            OURS[which].swap(false, Relaxed)
        }
        _ => false,
    }
}

/// A line in `graphics.log`: what somebody reads who wants to know why nothing happened.
fn say(what: &str) {
    static LINES: AtomicU32 = AtomicU32::new(0);
    if LINES.fetch_add(1, Relaxed) < 400 {
        crate::graphics::note(&format!("speed force: {what}"));
    }
}

/// What the graphics made of the dome, once each time: whether the card has its shader, and how many pieces of lightning there are; or
/// that nobody could say where the hero is.
pub fn drawn(shader: bool, hero: bool, flats: usize) {
    static SAID: AtomicBool = AtomicBool::new(false);
    let there = STAYS.load(Relaxed);
    if SAID.swap(there, Relaxed) != there && there {
        say(&format!("the dome is on the screen: shader {shader}, hero known {hero}, {flats} pieces of lightning"));
    }
}

/// The menu sends the hero somewhere.
pub fn travels() {
    if let Ok(mut force) = FORCE.lock() {
        if force.phase == Phase::Inside {
            say("off to another place");
            force.phase = Phase::Travels(0., false);
            INSIDE.store(false, Relaxed);
        }
    }
}

impl Force {
    fn step(&mut self, seconds: f32, body: Option<(Vector, Vector)>, runs: bool, flies: bool, menu_open: bool) {
        self.flies = flies;
        self.time = (self.time + seconds) % 1000.;
        self.flash *= (-3.2 * seconds).exp();
        match self.phase {
            Phase::Runs | Phase::Leaves if ENTER.swap(false, Relaxed) && self.limit.offers => {
                (self.phase, self.flash) = (Phase::Inside, 0.45);
                INSIDE.store(true, Relaxed);
                say(&format!("T at {:.0} mph: the dome closes", self.mph));
                doom::begin();
                doom::plays("BLAST", 0.7);
                if !menu_open {
                    menu::toggle();
                }
            }
            Phase::Runs => {}
            // Whoever closes the menu goes on from here; and so does who is no more in the world.
            Phase::Inside if !menu_open || body.is_none() => {
                (self.phase, self.flash) = (Phase::Leaves, 0.6);
                INSIDE.store(false, Relaxed);
                say("out of the dome again, right here");
            }
            Phase::Inside => {}
            Phase::Leaves if self.dome <= 0. => self.phase = Phase::Runs,
            Phase::Leaves => {}
            Phase::Travels(since, gone) => {
                self.phase = Phase::Travels(since + seconds, gone || body.is_none());
                if gone && body.is_some() {
                    // There: out of the light, with the dome gone.
                    (self.phase, self.dome, self.flash) = (Phase::Runs, 0., 1.);
                    self.path.clear();
                } else if !gone && since > TRAVELS {
                    (self.phase, self.flash) = (Phase::Leaves, 0.6);
                }
            }
        }
        let closed = matches!(self.phase, Phase::Inside | Phase::Travels(..));
        let before = self.dome;
        self.dome = (self.dome + if closed { seconds / CLOSES } else { -seconds / OPENS }).clamp(0., 1.);
        if before < 0.5 && self.dome >= 0.5 {
            self.flash = 0.85;
            sound::boom();
            crate::rush::crash(30.);
        }
        let breaks = HELD.load(Relaxed) && ways::super_speed() && !menu_open && body.is_some();
        if breaks {
            doom::begin();
        }
        PLAYS.store(closed || breaks, Relaxed);
        // The world is gone from sight a moment before that is over.
        STAYS.store(closed && self.dome > 0.97, Relaxed);
        let runs_on = self.phase == Phase::Inside || matches!(self.phase, Phase::Travels(_, false));
        if RUNS_ON.swap(runs_on, Relaxed) && !runs_on {
            hooks::look_at_run(false);
        }
        self.mph = crate::speedo::current_mph();
        let held = HELD.load(Relaxed) && !menu_open;
        let off = self.launches(seconds, body.map(|body| body.0), runs && self.phase == Phase::Runs && !menu_open);
        self.limit.step((runs || flies) && self.phase == Phase::Runs, held || off, self.mph, seconds);
        if off && !held {
            self.limit.broke = self.limit.broke.min(self.off.1);
        }
        // There is no way in from up there.
        self.limit.offers &= runs;
        self.booms(seconds, (runs || flies) && !menu_open);
        BOOSTS.store(held && flies && body.is_some(), Relaxed);
        MEANT.store(self.held.0 > MEANS, Relaxed);
        sound::gathers(launch::much());
        BROKE.store(self.limit.broke.to_bits(), Relaxed);
        OFFERS.store(self.limit.offers && !menu_open, Relaxed);
        let Some((at, speed)) = body else {
            (self.trail, self.limit) = (0., Limit::NEW);
            self.path.clear();
            return;
        };
        let fast = length(speed);
        if fast > 200. {
            self.way = speed.map(|part| part / fast);
        }
        let wanted = if closed { 1. } else if runs { soft((self.mph - TRAILS) / 40.) } else if flies { soft(self.limit.broke * 1.8) } else { 0. };
        self.trail += (wanted - self.trail) * (1. - (-5. * seconds).exp());
        let far = self.path.back().map_or(f32::MAX, |last| length(plus(at, *last, -1.)));
        if far > 60. * M {
            if let (Phase::Travels(since, _), false) = (self.phase, self.path.is_empty()) {
                // To another place on the same map: it is there at once.
                if since > 0.1 {
                    (self.phase, self.dome, self.flash) = (Phase::Runs, 0., 1.);
                }
            }
            self.path.clear();
        }
        if far > 40. {
            self.path.push_back(at);
        }
        // So much of it as is ever drawn.
        let mut all = 0.;
        let keep = self.path.iter().rev().zip(self.path.iter().rev().skip(1)).take_while(|(a, b)| {
            all += length(plus(**a, **b, -1.));
            all < LONG
        }).count() + 2;
        let many = self.path.len();
        self.path.drain(..many.saturating_sub(keep));
    }

    /// Off with super speed, as soon as that is on. True: the hero is on its way for it.
    fn launches(&mut self, seconds: f32, at: Option<Vector>, runs: bool) -> bool {
        self.burst.0 = (self.burst.0 + seconds).min(100.);
        let go = f32::from_bits(GO.swap(0, Relaxed));
        if go > 0. {
            self.waits = Some((go, 0.));
        }
        if let (Some((much, waited)), Some(at)) = (self.waits, at) {
            self.waits = (waited < LAUNCH_WAITS).then_some((much, waited + seconds));
            if runs {
                self.waits = None;
                self.off = (LAUNCHES_FOR.0 + LAUNCHES_FOR.1 * much, LAUNCH.0 + LAUNCH.1 * much);
                self.limit.broke = self.limit.broke.max(self.off.1);
                self.burst = (0., at, 0.45 + 0.55 * much);
                SINCE.store(0, Relaxed);
                BLOCKED.store(false, Relaxed);
                self.bang(28. + 24. * much);
                say(&format!("off with {:.0}% gathered, for {:.1} s", much * 100., self.off.0));
            } else if self.waits.is_none() {
                say("no launch: super speed did not come on");
            }
        }
        WAITS.store(self.waits.is_some(), Relaxed);
        if BLOCKED.swap(false, Relaxed) && self.off.0 > 0. {
            say("the launch ran into something");
            self.off.0 = 0.;
        }
        let off = self.off.0 > 0. && runs && at.is_some();
        self.off.0 = if off { self.off.0 - seconds } else { 0. };
        SINCE.store((f32::from_bits(SINCE.load(Relaxed)) + seconds).to_bits(), Relaxed);
        LAUNCHES.store(off, Relaxed);
        off
    }

    /// The boom itself, and how hard the picture shakes with it.
    fn bang(&mut self, hard: f32) {
        self.boom = 0.;
        sound::boom();
        crate::rush::crash(hard);
        if let Some(at) = self.path.back().filter(|_| !self.flies) {
            (0..5).for_each(|n| sprites::dust(plus(*at, [0., 0., 1.], 30.), std::array::from_fn(|k| self.way[k] * -500. + if k == 2 { 120. } else { (dice(n, k as u32) - 0.5) * 900. })));
        }
    }

    /// The moment the limit breaks; and a line in the log every now and then while the key is held.
    fn booms(&mut self, seconds: f32, runs: bool) {
        self.boom = (self.boom + seconds).min(100.);
        let held = runs && HELD.load(Relaxed) && self.phase == Phase::Runs;
        if !held {
            if self.held.0 > 0. {
                say(&format!("Q let go after {:.1} s, {:.0} mph at most; put back {} times, {} units at most", self.held.0, self.held.2, FORGOT.0.swap(0, Relaxed), FORGOT.1.swap(0, Relaxed)));
            }
            (self.boomed, self.held) = (false, (0., 0., 0.));
            return;
        }
        if self.held.0 == 0. {
            say(&format!("Q held {} at {:.0} mph", if self.flies { "flying" } else { "in super speed" }, self.mph));
        }
        self.held = (self.held.0 + seconds, self.held.1 - seconds, self.held.2.max(self.mph));
        if self.held.1 <= 0. {
            self.held.1 = 1.;
            say(&format!("  {:.0} mph, past the limit {:.2}, the game asked {} times, usual {:.0}, prompt {}", self.mph, self.limit.broke, ASKS.load(Relaxed), f32::from_bits(USUAL.load(Relaxed)), self.limit.offers));
        }
        if !self.boomed && self.mph > BOOMS_MPH && self.boom > BOOMS_AGAIN {
            self.boomed = true;
            self.bang(36.);
        }
    }

    fn boom_shown(&self) -> (f32, f32) {
        let age = self.boom / BOOMS;
        if age < 1. { (age, 1.) } else { (1., 0.) }
    }

    /// The cone of vapour around the hero, and the ring over the ground.
    fn cone(&self, camera: &Camera, at: Vector, out: &mut Vec<Flat>) {
        let (age, there) = self.boom_shown();
        if there == 0. {
            return;
        }
        let gone = (1. - age) * (1. - age);
        let grown = 1. - gone;
        let middle = plus(at, [0., 0., 1.], 100.);
        for n in 0..5u32 {
            let back = n as f32 / 4.;
            let size = (110. + 330. * back) * (0.7 + 1.5 * grown);
            out.extend(sprites::across(camera, plus(middle, self.way, 90. - (330. + 260. * grown) * back), self.way, size, RING, PARTS, [0.86, 0.94, 1., 0.62 * gone * (1. - 0.45 * back)]));
        }
        out.extend(sprites::across(camera, plus(middle, self.way, -60.), self.way, 260. + 700. * grown, 6, PARTS, [0.75, 0.88, 1., 0.34 * gone]));
        // Up in the air there is no ground to see it on.
        for (size, alpha) in [(300. + 2600. * grown, 0.75), (180. + 1500. * grown, 0.5)].into_iter().filter(|_| !self.flies) {
            out.extend(ground(camera, plus(at, [0., 0., 1.], 8.), size, RING, PARTS, [0.85, 0.93, 1., alpha * gone]));
        }
        out.extend(faces(camera, middle, 500., 0., 6, PARTS, [0.9, 0.96, 1., 0.8 * gone * gone], 120.));
    }

    /// Places along the way the hero came, beginning with the hero, this far apart.
    fn along(&self, at: Vector, apart: f32, most: usize) -> Vec<Vector> {
        if self.dome > 0.97 {
            // On the spot it is the dome that goes by.
            return (0..most).map(|n| plus(at, self.way, -apart * n as f32)).collect();
        }
        let mut out = vec![at];
        let (mut from, mut left) = (at, apart);
        for to in self.path.iter().rev() {
            loop {
                let way = plus(*to, from, -1.);
                let long = length(way);
                if long < left {
                    left -= long;
                    from = *to;
                    break;
                }
                from = plus(from, way, left / long);
                out.push(from);
                left = apart;
                if out.len() >= most {
                    return out;
                }
            }
        }
        out
    }

    fn running(&self, camera: &Camera, at: Vector, out: &mut Vec<Flat>) {
        // In the dome it is all there, and golden.
        let (much, dome) = (self.trail, soft(self.dome * 1.4));
        let broke = soft(self.limit.broke).max(0.8 * dome);
        // Who flies leaves nothing behind: there it is the boom, the blur and the wider view.
        if much < 0.02 || self.flies && dome < 0.02 {
            return;
        }
        let colour = plus(BLUE.map(|part| part * (1. - dome)), GOLD, dome);
        let tint = |alpha: f32| [colour[0], colour[1], colour[2], (alpha * much).min(1.)];
        // It is another lightning so many times a second.
        let beat = (self.time * 22.) as u32;
        let side: Vector = { let flat = self.way[0].hypot(self.way[1]).max(0.01); [-self.way[1] / flat, self.way[0] / flat, 0.] };
        // Thin lines from the body back along the way: only in the dome.
        let lines = if dome > 0.02 { 3 + (4. * broke) as u32 } else { 0 };
        let apart = 30. + 14. * broke;
        let places = self.along(at, apart, 18 + (34. * broke) as usize);
        for line in 0..lines {
            let (high, wide) = (25. + 150. * dice(line, 7), 30. * (dice(line, 3) - 0.5));
            let jag = |n: usize| {
                let shakes = 9. + 15. * (n as f32 / 8.).min(1.);
                let own = line * 97 + n as u32 * 13;
                plus(plus(places[n], side, wide + shakes * (dice(own, beat) - 0.5) * 2.), [0., 0., 1.], high - 90. * f32::from(inside_middle()) + shakes * (dice(own + 5, beat) - 0.5) * 2.)
            };
            for n in 0..places.len().saturating_sub(1) {
                let gone = 1. - n as f32 / places.len() as f32;
                let (a, b) = (jag(n), jag(n + 1));
                out.extend(band(camera, a, b, 11. + 5. * broke, sprites::line(), PARTS, tint(0.20 * gone * gone * dome), 60.));
                out.extend(band(camera, a, b, 2.2 + 0.8 * broke, sprites::line(), PARTS, [0.95, 0.86, 0.55, 0.45 * dome * gone * much], 30.));
            }
        }
        // The larger bolts and the streaks: blue at any speed, and golden in the dome.
        let steps = self.along(at, 420. + 160. * broke, 4 + (7. * broke) as usize);
        let sheets = [(TRAIL_, 1. - dome), (FLASH_, dome)];
        // Large and close by its bright middle would look white: the faster, the deeper the blue.
        let deep = |sheet: usize, alpha: f32| if sheet == TRAIL_ { [0.80 - 0.42 * broke, 0.92 - 0.22 * broke, 1., alpha] } else { [1., 1., 1., alpha] };
        for (n, two) in steps.windows(2).enumerate() {
            let gone = 1. - n as f32 / steps.len() as f32;
            let up = 95. - 90. * f32::from(inside_middle());
            let (a, b) = (plus(two[1], [0., 0., 1.], up), plus(two[0], [0., 0., 1.], up));
            for (sheet, share) in sheets.into_iter().filter(|one| one.1 > 0.02) {
                for k in 0..2 {
                    let own = n as u32 * 31 + k * 7;
                    let (bolt, streak) = (4 + (dice(own, beat / 2) * 4.) as u8 % 4, 12 + (dice(own, 1) * 4.) as u8 % 4);
                    let off = plus([0.; 3], side, 60. * (dice(own + 2, beat / 2) - 0.5));
                    out.extend(band(camera, plus(a, off, 1.), plus(b, off, 1.), 150. + 90. * broke, sprites::turned(sprites::cell(bolt), dice(own, beat) > 0.5), sheet, deep(sheet, (0.8 - 0.20 * broke) * share * gone * much), 60.));
                    out.extend(band(camera, a, b, 130. + 80. * broke, sprites::lying(sprites::cell(streak)), sheet, deep(sheet, (0.35 - 0.10 * broke) * share * gone * much), 60.));
                }
            }
        }
        // Lightning over the hero, light around it, and on the ground.
        let middle = plus(at, [0., 0., 1.], 95. - 90. * f32::from(inside_middle()));
        for k in 0..2 + (4. * broke) as u32 {
            let turn = 6.283 * dice(k, beat / 2);
            let a = plus(plus(middle, camera.right, turn.cos() * 50.), camera.up, turn.sin() * 85.);
            let b = plus(plus(middle, camera.right, turn.cos() * (120. + 90. * broke)), camera.up, turn.sin() * (130. + 60. * broke));
            for (sheet, share) in sheets.into_iter().filter(|one| one.1 > 0.02) {
                out.extend(band(camera, a, b, 45., sprites::cell(4 + (k + beat / 2) as u8 % 4), sheet, deep(sheet, 0.9 * share * much), 20.));
            }
        }
        out.extend(faces(camera, middle, 230. + 170. * broke, 0., 6, PARTS, tint(0.20 + 0.26 * broke), 120.));
        out.extend(ground(camera, plus(middle, [0., 0., 1.], -85.), 330. + 260. * broke, 6, PARTS, tint(0.30 + 0.25 * broke)));
    }

    /// Lightning over the ground, from `from` to `to`, in so many pieces that never stand still.
    fn bolt(camera: &Camera, from: Vector, to: Vector, pieces: u32, wild: f32, wide: f32, sheet: usize, own: u32, alpha: f32, out: &mut Vec<Flat>) {
        let point = |n: u32| {
            let loose = if n == 0 || n == pieces { 0. } else { wild };
            let on = plus(from, plus(to, from, -1.), n as f32 / pieces as f32);
            std::array::from_fn(|k| on[k] + loose * (dice(own * 7 + n, 40 + k as u32) - 0.5) * if k == 2 { 0.7 } else { 2. })
        };
        for n in 0..pieces {
            let cell = sprites::turned(sprites::cell(4 + (dice(own + n, 3) * 4.) as u8 % 4), dice(own + n, 5) > 0.5);
            out.extend(band(camera, point(n), point(n + 1), wide, cell, sheet, [1., 1., 1., alpha.min(1.)], 40.));
        }
    }

    /// The hero gathers for running off: lightning on the ground around it, over its body and out of the air, more and wilder all the time,
    /// and everything runs towards it. Reddish yellow.
    fn gathers(&self, camera: &Camera, at: Vector, far: f32, out: &mut Vec<Flat>) {
        if far <= 0. {
            return;
        }
        const TURN: f32 = std::f32::consts::TAU;
        let much = soft(0.25 + 0.75 * far);
        let hot = soft((far - 0.55) / 0.45);
        let around = |turn: f32, r: f32, up: f32| [at[0] + turn.cos() * r, at[1] + turn.sin() * r, at[2] + up];
        let pulse = 0.75 + 0.25 * (self.time * (14. + 26. * far)).sin();
        // Light on the ground, and around the hero.
        out.extend(ground(camera, around(0., 0., 6.), 260. + 420. * far, 6, PARTS, [GOLD[0], GOLD[1] * 0.85, GOLD[2], 0.55 * much * pulse]));
        out.extend(ground(camera, around(0., 0., 7.), 130. + 170. * far, 6, PARTS, [1., 0.90, 0.66, 0.65 * hot * pulse]));
        out.extend(faces(camera, around(0., 0., 95.), 240. + 170. * far, 0., 6, PARTS, [GOLD[0], GOLD[1], GOLD[2], (0.16 + 0.30 * far) * pulse], 120.));
        // Rings of it that go around its feet, the outer one coming in.
        let beat = (self.time * 18.) as u32;
        for ring in 0..2 + u32::from(far > 0.5) {
            let r = [70. + 40. * far, 250. - 60. * far, 420. - 120. * far][ring as usize];
            let spin = self.time * [2.6, -1.7, 1.1][ring as usize] * (1. + far);
            let alpha = 0.9 - 0.2 * ring as f32;
            for n in 0..9u32 {
                if dice(n + ring * 20, beat) > 0.25 + 0.65 * far {
                    continue;
                }
                let turn = |n: u32| spin + n as f32 / 9. * TURN;
                let jump = |n: u32| around(turn(n), r * (0.86 + 0.28 * dice(n % 9 + ring * 9, beat)), 6. + 34. * far * dice(n % 9 + 50, beat));
                out.extend(band(camera, jump(n), jump(n + 1), 46. + 40. * far, sprites::turned(sprites::cell(4 + (dice(n, beat + ring) * 4.) as u8 % 4), dice(n + 7, beat) > 0.5), FLASH_, [1., 1., 1., alpha * much], 25.));
            }
        }
        // From the ground up over its body.
        for k in 0..3 + (7. * far) as u32 {
            let clock = self.time * (7. + 4. * dice(k, 1)) + 9. * dice(k, 2);
            let (own, age) = (clock as u32 * 13 + k * 101, clock.fract());
            let (turn, up) = (TURN * dice(own, 6), 40. + 140. * dice(own, 7));
            Self::bolt(camera, around(turn, 80. + 110. * dice(own, 9), 5.), around(turn + 0.9, 16., up), 2, 26., 50. + 26. * far, FLASH_, own, much * (1. - age * age), out);
        }
        // Great ones over the ground, from far around to its feet; and at last out of the sky.
        for k in 0..1 + (6. * far) as u32 {
            let clock = self.time * (3.2 + 2.4 * dice(k, 11)) + 9. * dice(k, 12);
            let (own, age) = (clock as u32 * 17 + k * 211, clock.fract() * 1.9);
            if age < 1. {
                let turn = TURN * dice(own, 13);
                let flickers = if (0.3..0.45).contains(&age) { 0.25 } else { 1. };
                Self::bolt(camera, around(turn, (260. + 380. * dice(own, 14)) * (0.6 + 0.6 * far), 6. + 50. * dice(own, 15)), around(turn, 14., 30.), 4, 80., 90. + 40. * far, FLASH_, own, much * (1. - age) * flickers, out);
            }
        }
        for k in 0..(3. * hot) as u32 {
            let clock = self.time * (2.1 + 1.3 * dice(k, 21)) + 9. * dice(k, 22);
            let (own, age) = (clock as u32 * 19 + k * 307, clock.fract() * 2.6);
            if age < 1. {
                Self::bolt(camera, around(TURN * dice(own, 23), 260. * dice(own, 24), 1100.), around(0., 0., 150.), 5, 130., 150., FLASH_, own, hot * (1. - age), out);
            }
        }
        // Sparks: drawn in from all around, and thrown up from the ground.
        for k in 0..14 + (46. * far) as u32 {
            let clock = self.time * (0.8 + 0.8 * dice(k, 31) + 0.9 * far) + 9. * dice(k, 32);
            let (own, age) = (clock as u32 * 23 + k * 401, clock.fract());
            let (turn, start) = (TURN * dice(own, 33), 240. + 420. * dice(own, 34));
            let there = |age: f32| around(turn + 1.6 * age * age, start * (1. - age) + 12., (20. + 260. * dice(own, 35)) * (1. - age) + 90. * age);
            let warm = dice(own, 36);
            out.extend(band(camera, there(age), there((age - 0.07 - 0.05 * far).max(0.)), 1.8 + 1.8 * warm, sprites::line(), PARTS, [1., 0.62 + 0.33 * warm, 0.20 + 0.6 * warm * hot, much * (age * 5.).min(1.)], 10.));
        }
        for k in 0..8 + (26. * far) as u32 {
            let clock = self.time * (1.5 + 1.3 * dice(k, 41)) + 9. * dice(k, 42);
            let (own, age) = (clock as u32 * 29 + k * 503, clock.fract());
            let (turn, r) = (TURN * dice(own, 43), 30. + 210. * dice(own, 44));
            let up = (170. + 260. * far) * dice(own, 45);
            let rise = |age: f32| around(turn, r, 5. + up * age * (1.5 - 0.6 * age));
            out.extend(band(camera, rise(age), rise((age - 0.09).max(0.)), 2.2, sprites::line(), PARTS, [1., 0.74, 0.32, much * (1. - age)], 10.));
        }
    }

    /// And off: all of it bursts out from where the hero stood.
    fn bursts(&self, camera: &Camera, out: &mut Vec<Flat>) {
        let (since, from, much) = self.burst;
        let age = since / BURSTS;
        if age >= 1. {
            return;
        }
        let (gone, grown) = ((1. - age) * much, 1. - (1. - age) * (1. - age));
        let around = |turn: f32, r: f32, up: f32| [from[0] + turn.cos() * r, from[1] + turn.sin() * r, from[2] + up];
        let beat = (self.time * 24.) as u32;
        for k in 0..14u32 {
            let turn = k as f32 / 14. * std::f32::consts::TAU + 0.5 * dice(k, 51);
            let long = (260. + 900. * grown) * (0.6 + 0.4 * dice(k, 52));
            Self::bolt(camera, around(turn, 40. + 500. * grown * grown, 10.), around(turn + 0.25 * (dice(k, 53) - 0.5), long + 90., 10. + 120. * dice(k, 54)), 3, 70., 120., FLASH_, k * 31 + beat, gone * 1.3, out);
        }
        for (size, alpha) in [(200. + 1900. * grown, 0.9), (120. + 1000. * grown, 0.7)] {
            out.extend(ground(camera, around(0., 0., 9.), size, RING, PARTS, [1., 0.74, 0.36, alpha * gone]));
        }
        out.extend(ground(camera, around(0., 0., 7.), 500. + 500. * grown, 6, PARTS, [1., 0.66, 0.24, 0.9 * gone * gone]));
        out.extend(faces(camera, around(0., 0., 100.), 700., 0., 6, PARTS, [1., 0.88, 0.62, gone * gone], 120.));
        // Sparks that fly after the hero.
        for k in 0..40u32 {
            let (turn, fast) = (std::f32::consts::TAU * dice(k, 61), 300. + 1300. * dice(k, 62));
            let there = |age: f32| plus(around(turn, fast * 0.35 * age, 20. + 420. * dice(k, 63) * age * (1.3 - age)), self.way, fast * age);
            out.extend(band(camera, there(age), there((age - 0.06).max(0.)), 4., sprites::line(), PARTS, [1., 0.78, 0.40, gone], 10.));
        }
    }

    /// Lightning in the dome: over its wall, around the light it all comes from, and streaks from there.
    fn around(&self, camera: &Camera, at: Vector, out: &mut Vec<Flat>) {
        let much = soft((self.dome - 0.55) / 0.40);
        if much < 0.02 {
            return;
        }
        let flat = self.way[0].hypot(self.way[1]);
        let ahead: Vector = if flat > 0.05 { [self.way[0] / flat, self.way[1] / flat, 0.] } else { [1., 0., 0.] };
        let side: Vector = [-ahead[1], ahead[0], 0.];
        let foot = plus(at, [0., 0., 1.], -90. * f32::from(inside_middle()));
        // A place on the wall: how far from the light, 0 to 1 is all the way behind, and which way around it; 0 is up.
        let wall = |w: f32, turn: f32, r: f32| {
            let (s, c) = (w * std::f32::consts::PI).sin_cos();
            plus(plus(plus(foot, ahead, c * r), side, s * turn.sin() * r), [0., 0., 1.], s * turn.cos() * r)
        };
        let near = DOME * 0.93;
        let mut add = |flat: Option<Flat>| out.extend(flat.map(|flat| flat.before(0.12)));
        let light = wall(0., 0., near);
        let up = plus(light, [0., 0., 1.], 330.);
        for k in 0..3u32 {
            let grown = (self.time * 0.55 + k as f32 / 3.).fract();
            add(faces(camera, up, 260. + 1500. * grown, self.time * 0.4 + k as f32, ((self.time * 14.) as u32 + k) as u8 % 4, FLASH_, [1., 1., 1., 0.75 * much * (grown * 5.).min(1.) * (1. - grown)], 1.));
        }
        add(faces(camera, up, 620., (self.time * 9.).floor(), 8 + (self.time * 9.) as u8 % 2, FLASH_, [1., 1., 1., 0.9 * much], 1.));
        add(faces(camera, up, 1150., self.time * 0.7, 10 + (self.time * 3.) as u8 % 2, FLASH_, [1., 1., 1., 0.35 * much], 1.));
        // Great bolts from the ground on one side over the hero to the other: the ribs of the dome. They wander from ahead to behind.
        for k in 0..5u32 {
            let come = (self.time * 0.42 + k as f32 / 5.).fract();
            let (w, beat) = (0.10 + 0.80 * come, (self.time * 11.) as u32 + k * 17);
            let bright = 0.85 * much * (come * 6.).min(1.) * ((1. - come) * 5.).min(1.) * if dice(k * 3, beat) < 0.2 { 0.35 } else { 1. };
            let point = |n: u32| wall(w + 0.035 * (dice(k * 31 + n, beat) - 0.5), (n as f32 / 8. - 0.5) * 3.1, near);
            for n in 0..8u32 {
                add(band(camera, point(n), point(n + 1), 250., sprites::turned(sprites::cell(4 + (dice(k * 7 + n, beat) * 4.) as u8 % 4), dice(n, beat) > 0.5), FLASH_, [1., 1., 1., bright], 1.));
            }
        }
        // And one all the way around its foot.
        let beat = (self.time * 12.) as u32;
        let rim = |n: u32| { let (s, c) = (n as f32 / 16. * std::f32::consts::TAU).sin_cos(); plus(plus(plus(foot, ahead, c * near), side, s * near), [0., 0., 1.], 25. + 70. * dice(n % 16, beat)) };
        for n in 0..16u32 {
            add(band(camera, rim(n), rim(n + 1), 170., sprites::cell(4 + (dice(n + 60, beat) * 4.) as u8 % 4), FLASH_, [1., 1., 1., 0.8 * much], 1.));
        }
        for k in 0..26u32 {
            // Each lives for a quarter of a second or so, somewhere else every time.
            let clock = self.time * (2.6 + 1.6 * dice(k, 1)) + dice(k, 2) * 9.;
            let (beat, age) = (clock as u32, clock.fract());
            let (w, turn) = (0.10 + 0.75 * dice(k * 5 + 1, beat), 2.7 * (dice(k * 5 + 2, beat) - 0.5));
            let (w2, turn2) = (w + 0.16 + 0.10 * dice(k * 5 + 3, beat), turn + 0.7 * (dice(k * 5 + 4, beat) - 0.5));
            let bright = much * (1. - age) * if (0.2..0.32).contains(&age) { 0.3 } else { 1. };
            add(band(camera, wall(w, turn, near), wall(w2, turn2, near), 330., sprites::cell(4 + (dice(k, beat) * 4.) as u8 % 4), FLASH_, [1., 1., 1., bright], 1.));
        }
        // From the wall to the hero, every now and then.
        for k in 0..5u32 {
            let clock = self.time * (1.5 + 0.8 * dice(k, 11)) + dice(k, 12) * 5.;
            let (beat, age) = (clock as u32, clock.fract() * 3.2);
            if age < 1. {
                let turn = 2.6 * (dice(k * 9 + 1, beat) - 0.5);
                let to = plus(plus(foot, [0., 0., 1.], 60. + 110. * dice(k * 9 + 2, beat)), side, 60. * turn.sin());
                let from = wall(0.12 + 0.5 * dice(k * 9 + 3, beat), turn, near * 0.8);
                let bright = much * (1. - age) * if (0.3..0.45).contains(&age) { 0.25 } else { 1. };
                add(band(camera, from, to, 210., sprites::cell(4 + (dice(k * 9 + 4, beat) * 4.) as u8 % 4), FLASH_, [1., 1., 1., bright], 1.));
            }
        }
        for k in 0..22u32 {
            let clock = self.time * (0.9 + 0.9 * dice(k, 5)) + dice(k, 6) * 7.;
            let (beat, age) = (clock as u32, clock.fract());
            let (turn, w) = (3.0 * (dice(k * 3, beat) - 0.5), 0.06 + 0.86 * age * age);
            add(band(camera, wall((w - 0.10 - 0.10 * age).max(0.02), turn, near), wall(w, turn, near), 170., sprites::lying(sprites::cell(12 + k as u8 % 4)), FLASH_, [1., 1., 1., 0.85 * much * (age * 6.).min(1.) * (1. - age * age)], 1.));
        }
        // Sparks that fly past, from the light to behind the camera.
        for k in 0..70u32 {
            let clock = self.time * (0.9 + 0.7 * dice(k, 21)) + dice(k, 22) * 9.;
            let (beat, age) = (clock as u32, clock.fract());
            let (turn, r) = (2.9 * (dice(k * 3 + 100, beat) - 0.5), 170. + 1000. * dice(k * 3 + 101, beat));
            let shakes = 26. * (self.time * 31. + k as f32 * 2.1).sin();
            let at = plus(plus(plus(foot, ahead, 1950. - 2900. * age), side, turn.sin() * r + shakes), [0., 0., 1.], 40. + turn.cos().max(-0.02) * r);
            let (long, hot) = (60. + 190. * dice(k, 23), dice(k, 24));
            let colour = [1., 0.60 + 0.35 * hot, 0.14 + 0.55 * hot, much * (age * 7.).min(1.)];
            add(band(camera, plus(at, ahead, long), at, 5. + 5. * hot, sprites::line(), PARTS, colour, 1.));
        }
        // And those the feet strike from the ground.
        for k in 0..26u32 {
            let clock = self.time * (2.2 + 1.4 * dice(k, 31)) + dice(k, 32) * 5.;
            let (beat, age) = (clock as u32, clock.fract());
            let back = (90. + 620. * dice(k * 7 + 1, beat)) * age;
            let up = 210. * dice(k * 7 + 2, beat) * age * (1.35 - age) * 2.;
            let at = plus(plus(plus(foot, ahead, -20. - back), side, 170. * (dice(k * 7 + 3, beat) - 0.5) * (0.3 + age)), [0., 0., 1.], 6. + up);
            add(band(camera, plus(at, ahead, 26.), plus(at, [0., 0., 1.], 7.), 3.6, sprites::line(), PARTS, [1., 0.78, 0.34, much * (1. - age)], 1.));
        }
        // And a glow at the hero's feet.
        out.extend(ground(camera, plus(foot, [0., 0., 1.], 5.), 420., 6, PARTS, [GOLD[0], GOLD[1], GOLD[2], 0.35 * much]));
    }
}

/// The ring on the sheet PARTS.
const RING: u8 = 5;

/// The game keeps a hero's middle as its place, about 90 units over the ground, when this is right. `sprites` counts from the feet.
const fn inside_middle() -> bool {
    false
}

/// 0 to 1, always the same for the same two.
fn dice(one: u32, two: u32) -> f32 {
    let mut n = one.wrapping_mul(0x9e37_79b1) ^ two.wrapping_mul(0x85eb_ca77).wrapping_add(0x27d4_eb2f);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}

/// Called once a picture.
pub fn tick(seconds: f32) {
    let body = ways::body().filter(|_| !doom::choosing()).map(|body| unsafe { (inside::read::<Vector>(body, inside::PLACE), inside::read::<Vector>(body, inside::SPEED)) }).filter(|(at, speed)| at.iter().chain(speed).all(|part| part.is_finite()));
    if let Ok(mut force) = FORCE.lock() {
        force.step(seconds.min(0.1), body, ways::super_speed(), ways::flies(), hooks::OPEN.load(Relaxed));
    }
}

/// For the test program: "dome,flash,time,blur,x,y,z,smear,trail".
static TEST: LazyLock<Option<Vec<f32>>> = LazyLock::new(|| Some(std::env::var("DCUO_FORCE").ok()?.split(',').filter_map(|word| word.parse().ok()).collect::<Vec<f32>>()).filter(|all| all.len() == 9));

pub fn shown() -> Option<Shown> {
    if let Some(t) = &*TEST {
        return Some(Shown { dome: t[0], flash: t[1], time: t[2], blur: t[3], way: [t[4], t[5], t[6]], smear: t[7], ..Shown::default() });
    }
    let force = FORCE.lock().ok()?;
    let blur = soft(force.limit.broke) * force.trail;
    let boom = force.boom_shown();
    let wide = WIDER.0 * soft(force.limit.broke) + WIDER.1 * boom.1 * (1. - boom.0).powi(3) + WIDER.2 * soft(force.dome);
    let shown = Shown { dome: size(force.dome), flash: force.flash, time: force.time, blur, way: force.way, smear: 90. + 330. * blur, wide, boom };
    (shown.is_dome() || shown.is_wide() || blur > 0.01).then_some(shown)
}

/// How large the dome is, as a share, when it is so far closed.
fn size(closed: f32) -> f32 {
    if closed < 0.5 { BALL * soft(closed * 3.2) } else { BALL + (1. - BALL) * soft(closed - 0.5) * 2. }
}

pub fn any() -> bool {
    shown().is_some() || launch::much() > 0. || FORCE.lock().is_ok_and(|force| force.trail > 0.02 || force.burst.0 < BURSTS)
}

/// The same without our own sheets: a bolt of the storm's, and light for everything else, in the colour the picture would have had.
fn plain(mut flat: Flat) -> Flat {
    let own = match flat.sheet {
        FLASH_ => GOLD,
        TRAIL_ => BLUE,
        _ => return flat,
    };
    let middle = |n: usize| flat.corners.iter().map(|corner| corner.0[n]).sum::<f32>() / 6.;
    let row = (middle(4) * 4.) as u32;
    // The second of the four rows has bolts; those of the storm are as wide, and as high as their whole sheet.
    let bolt = row == 1;
    let [left, top, right, bottom] = sprites::cell(6);
    flat.sheet = if bolt { sprites::BOLTS } else { PARTS };
    for corner in &mut flat.corners {
        let part = &mut corner.0;
        let down = (part[4] * 4. - row as f32).clamp(0.016, 0.984);
        if bolt {
            part[4] = down;
        } else {
            (part[3], part[4]) = (left + (right - left) * (part[3] * 4.).fract(), top + (bottom - top) * down);
        }
        part[6] = f32::from(bolt);
        (0..3).for_each(|n| part[8 + n] *= own[n]);
    }
    flat
}

/// The lightning there is now, the farthest first.
pub fn flats(camera: &Camera, hero: Option<Vector>) -> Vec<Flat> {
    let all = lightning(camera, hero);
    if sprites::has_lightning() { all } else { all.into_iter().map(plain).collect() }
}

fn lightning(camera: &Camera, hero: Option<Vector>) -> Vec<Flat> {
    let (Some(at), Ok(force)) = (hero, FORCE.lock()) else { return Vec::new() };
    let mut out = Vec::new();
    if force.dome > 0. {
        force.around(camera, at, &mut out);
        let before = out.len();
        force.running(camera, at, &mut out);
        // Closed, nothing of the world hides any of it.
        if force.dome > 0.6 {
            let trail = out.split_off(before);
            out.extend(trail.into_iter().map(|flat| if flat.lies { flat } else { flat.before(0.12) }));
        }
    } else {
        force.gathers(camera, at, launch::much(), &mut out);
        force.bursts(camera, &mut out);
        force.running(camera, at, &mut out);
        force.cone(camera, at, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_its_own_pictures_there_still_is_lightning() {
        let camera = Camera { at: [0.; 3], right: [0., 1., 0.], up: [0., 0., 1.], ahead: [1., 0., 0.], lens: [1.; 2], nearest: 10. };
        let made = |cell: u8, sheet: usize| plain(band(&camera, [900., -100., 0.], [900., 100., 0.], 50., sprites::cell(cell), sheet, [1.; 4], 1.).unwrap());
        for n in 0..16u8 {
            for (sheet, own) in [(FLASH_, GOLD), (TRAIL_, BLUE)] {
                let flat = made(n, sheet);
                let bolt = n / 4 == 1;
                assert_eq!(flat.sheet, if bolt { sprites::BOLTS } else { PARTS }, "{n}");
                let part = if bolt { [f32::from(n % 4) / 4., 0., f32::from(n % 4) / 4. + 0.25, 1.] } else { sprites::cell(6) };
                for corner in &flat.corners {
                    let at = &corner.0;
                    assert!(at[3] >= part[0] - 0.001 && at[3] <= part[2] + 0.001 && at[4] >= part[1] - 0.001 && at[4] <= part[3] + 0.001, "{n}: {at:?}");
                    assert_eq!([at[8], at[9], at[10]], own);
                }
            }
        }
        assert_eq!(made(6, PARTS).sheet, PARTS);
    }
}
