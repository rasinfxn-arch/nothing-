//! The energy power: a blade of light on the hand, one on each, a blast, a beam, a shield and a star that goes out.
//!
//! What the moves do is the server's (`own-powers.json`, `look`); it says when one begins and what it hit (`looks` there). DCUO has no
//! effects for them, so everything one sees is made here, out of one sheet that is drawn when the game starts (`energy_art`): nobody needs
//! a file for it. It is white and takes the colour of the Power Color Changer (`tint`), like the effects of every other power. The blades
//! are where the hero's arms are: the game is asked for that (`tick`), and if it doesn't say they go where the arms would be about then.
//!
//! Other players' moves are seen and heard too: their servers pass on what they said to their own layers (`others`), and everything
//! happens at that player's body, in the colour that one picked.
use crate::inside::{self, read, PLACE, YAW};
use crate::shade::Camera;
use crate::sprites::{self, laid, lit, lying, patch, sides, Flat};
use crate::{energy_art, graphics, peers, rush, sound, things, tint, ways};
use serde_json::Value;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

#[path = "lantern.rs"]
mod lantern;
use lantern::Light;

type Vector = [f32; 3];
/// The two arms, the right one first: where the elbow is, and where the wrist.
type Arms = [[Vector; 2]; 2];

/// A meter in the game's units.
const M: f32 = 100.;
/// The place of the sheet among the others.
pub const SHEET: usize = sprites::SHEETS.len() + crate::force::ART.len();
/// What is on it.
const BLADE: u8 = 0;
const SWING: u8 = 1;
const CRESCENT: u8 = 2;
const STAR: u8 = 3;
const PLASMA: u8 = 4;
const PLASMA_TOO: u8 = 5;
const BEAM: u8 = 6;
const ARCS: u8 = 7;
const SHOCK: u8 = 8;
const DOME: u8 = 9;
const VEINS: u8 = 10;
const BURST: u8 = 11;
const STREAK: u8 = 12;
const GLOW: u8 = 13;
const CLOUD: u8 = 14;
const SHARD: u8 = 15;

/// The colours it has as long as nobody picks one: electric blue, and violet at its edges.
const OWN: [Vector; 2] = [[0.05, 0.40, 1.0], [0.36, 0.08, 1.0]];
/// How long a blade is and half how wide its picture, how far it reaches back over the hand, and for how many seconds it stays after a blow.
const LONG: f32 = 1.45 * M;
const WIDE: f32 = 0.19 * M;
const BACK: f32 = 0.10 * M;
const STAYS: f32 = 2.6;
/// So long one sees where a blade was.
const TRAILS: f32 = 0.17;
/// When the arm of the blast is out: from then on until the server's hit the ball flies.
const THROWN: f32 = 0.52;
/// How far it goes when nobody is aimed at.
const FAR: f32 = 21. * M;
/// The shield: so large, and so long there.
const ROUND: f32 = 1.75 * M;
/// How much of it only adds light; the rest hides what is behind it, so that it keeps its colour before a bright sky.
const ADDS: f32 = 0.45;
/// So many bits there are at most.
const MOST: usize = 620;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Which blow of the combo.
    Blade(u8),
    Twin(u8),
    Blast,
    Beam,
    Shield,
    Nova,
    Heal,
    /// One of Lanterns Light.
    Light(Light),
}

impl Kind {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "blade" => Kind::Blade(0),
            "blade 2" => Kind::Blade(1),
            "blade 3" => Kind::Blade(2),
            "twin" => Kind::Twin(0),
            "twin 2" => Kind::Twin(1),
            "twin 3" => Kind::Twin(2),
            "blast" => Kind::Blast,
            "beam" => Kind::Beam,
            "shield" => Kind::Shield,
            "nova" => Kind::Nova,
            "heal" => Kind::Heal,
            _ => return lantern::named(name).map(Kind::Light),
        })
    }
}

/// What the server says.
#[derive(Clone, Debug)]
enum Said {
    Begins { kind: Kind, lands: Vec<f32>, aim: Option<Vector>, seconds: f32 },
    /// It did something: to those there.
    Lands { kind: Kind, part: usize, hits: Vec<Vector> },
}

/// How a bit stands in the world.
#[derive(Clone, Copy, PartialEq)]
enum Stands {
    Faces,
    Ground,
    /// Drawn out along its way.
    Flies,
    /// Its picture lies between these two ways.
    Plane(Vector, Vector),
    /// Lightning from its place to there, another one every moment.
    Zap(Vector),
}

#[derive(Clone, Copy)]
struct Bit {
    cell: u8,
    stands: Stands,
    at: Vector,
    speed: Vector,
    falls: f32,
    slows: f32,
    /// Seconds until it is there, since then, and how long it stays.
    waits: f32,
    age: f32,
    lasts: f32,
    size: [f32; 2],
    roll: f32,
    turns: f32,
    bright: f32,
    /// It has the second colour.
    deep: bool,
    /// It goes where the hero goes: its place is counted from there.
    with: bool,
    /// It comes slowly, instead of all at once.
    slow: bool,
}

const BLANK: Bit = Bit { cell: GLOW, stands: Stands::Faces, at: [0.; 3], speed: [0.; 3], falls: 0., slows: 0., waits: 0., age: 0., lasts: 0.3, size: [M, M], roll: 0., turns: 0., bright: 1., deep: false, with: false, slow: false };

struct Move {
    kind: Kind,
    age: f32,
    lands: Vec<f32>,
    /// How many of those are over, and whether what comes before the first is.
    done: usize,
    begun: u8,
    aim: Option<Vector>,
    /// Where it goes.
    to: Vector,
    way: Vector,
    seconds: f32,
    next: f32,
}

/// What was thrown and is on its way.
struct Shot {
    from: Vector,
    to: Vector,
    age: f32,
    takes: f32,
    path: VecDeque<Vector>,
}

#[derive(Default)]
struct Blade {
    /// How far it is out, 0 to 1, and until when it stays.
    out: f32,
    until: f32,
    /// Where it was: its root, its tip and when.
    path: VecDeque<(Vector, Vector, f32)>,
}

struct Energy {
    time: f32,
    dice: u32,
    moves: Vec<Move>,
    shots: Vec<Shot>,
    bits: Vec<Bit>,
    blades: [Blade; 2],
    arms: Arms,
    hero: Vector,
    ahead: Vector,
    /// The glow of the hands, and of a shield: how long it was there, for how long, and how much of it there is.
    warm: [f32; 2],
    shield: Option<(f32, f32)>,
    /// The same for what heals.
    heals: Option<(f32, f32)>,
    /// Where the fist was that the shield came out of, from the hero's place.
    fist: Vector,
    /// What a Lantern made.
    made: lantern::Made,
    /// It has a Lantern's power, and where the ring is on its hand, in the world: its middle, which way the finger goes, and its top; and
    /// how large that hand is.
    worn: bool,
    ring: Option<(f32, [Vector; 3])>,
    /// The colours of its power, as long as nobody picks one.
    of: [Vector; 2],
    /// The colour, and the second one; and how much of it only adds light.
    colours: [Vector; 2],
    adds: f32,
    /// It is the player's own: only then the camera shakes, and says how far up or down one aims.
    own: bool,
    /// Where one hears it from: the camera, and what is to the right of it.
    ear: (Vector, Vector),
    /// The sound of the beam, to end it.
    hums: u32,
    /// Whoever does it isn't here any more.
    gone: bool,
}

/// Everybody's: whose (0: the player's own), and what there is of it.
static ENERGY: Mutex<Vec<(u64, Energy)>> = Mutex::new(Vec::new());
/// Whose, which way that one looked then, and what.
static SAID: Mutex<Vec<(u64, Option<f32>, Said)>> = Mutex::new(Vec::new());
/// Until when the arms are asked for.
static WANTED: AtomicU64 = AtomicU64::new(0);
/// The numbers of what other players' servers said that was heard already. None: nothing was said yet.
static HEARD: Mutex<Option<VecDeque<u64>>> = Mutex::new(None);

/// Where the game has the arms, counted from the hero's place; before that too, so that one knows where they go.
#[derive(Clone, Copy)]
struct Seen {
    at: Instant,
    /// Seconds since the picture before.
    passed: f32,
    /// Where that body stands, and which way it looks.
    place: Vector,
    looks: f32,
    arms: Option<Arms>,
    before: Option<(f32, Arms)>,
    /// The finger with the ring: where, counted from the wrist, which way the finger goes, and where the back of it looks; and how large
    /// that hand is next to a usual one.
    finger: Option<(f32, [Vector; 3])>,
}

static ARMS: Mutex<Vec<(u64, Seen)>> = Mutex::new(Vec::new());

// ---- places and ways

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn less(a: Vector, b: Vector) -> Vector {
    plus(a, b, -1.)
}

fn times(a: Vector, much: f32) -> Vector {
    a.map(|part| part * much)
}

fn long(a: Vector) -> f32 {
    dot(a, a).sqrt()
}

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn one(a: Vector) -> Vector {
    let far = long(a);
    if far > 1e-4 { times(a, 1. / far) } else { [1., 0., 0.] }
}

fn between(a: Vector, b: Vector, share: f32) -> Vector {
    plus(times(a, 1. - share), b, share)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// 0 to 1, another one every time.
fn roll(dice: &mut u32) -> f32 {
    *dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*dice >> 8) as f32 / 16_777_216.
}

fn any_way(dice: &mut u32) -> Vector {
    let (up, turn) = (2. * roll(dice) - 1., TAU * roll(dice));
    let level = (1. - up * up).sqrt();
    [level * turn.cos(), level * turn.sin(), up]
}

/// Two ways that stand across a third.
fn aside(way: Vector) -> (Vector, Vector) {
    let side = one(cross(if way[2].abs() > 0.95 { [1., 0., 0.] } else { [0., 0., 1.] }, way));
    (side, cross(way, side))
}

/// Half of a picture that repeats: from there on.
fn runs(which: u8, from: f32, share: f32) -> sprites::Corners {
    let [left, top, right, bottom] = sprites::cell(which);
    let wide = right - left;
    let from = left + 0.5 * wide * from.rem_euclid(1.);
    lying([from, top, from + 0.5 * wide * share.min(1.), bottom])
}

// ---- what the server says

/// A line of the server's about this. False: it is about something else.
pub fn told(line: &Value) -> bool {
    let Some(said) = line.get("energy") else { return false };
    puts(0, None, said);
    true
}

fn puts(who: u64, looks: Option<f32>, said: &Value) {
    if let (Some(new), Ok(mut all)) = (heard(said), SAID.lock()) {
        WANTED.fetch_max(inside::now() + 9000, Relaxed);
        if all.len() < 64 {
            all.push((who, looks, new));
        }
    }
}

/// What the other players on this map do, as their servers said it: `[number, who, which way that one looks, line]`. It is said several
/// times, so that a lost packet loses nothing.
pub fn others(said: &Value) {
    let Some(words) = said.as_array() else { return };
    let Ok(mut heard) = HEARD.lock() else { return };
    // The first word is about what was before.
    let before = heard.is_none();
    let heard = heard.get_or_insert_with(VecDeque::new);
    for word in words {
        let (Some(number), Some(who)) = (word[0].as_u64(), word[1].as_u64().filter(|who| *who > 0)) else { continue };
        if heard.contains(&number) {
            continue;
        }
        heard.push_back(number);
        if heard.len() > 300 {
            heard.pop_front();
        }
        if !before {
            puts(who, word[2].as_f64().map(|yaw| yaw as f32), &word[3]);
        }
    }
}

fn heard(said: &Value) -> Option<Said> {
    let kind = Kind::named(said[1].as_str()?)?;
    let there = |at: Vector| at.map(|part| part * M);
    match said[0].as_str()? {
        "begins" => Some(Said::Begins {
            kind,
            lands: serde_json::from_value(said[2].clone()).ok().filter(|lands: &Vec<f32>| !lands.is_empty() && lands.iter().all(|at| (0. ..30.).contains(at)))?,
            aim: serde_json::from_value::<Vector>(said[3].clone()).ok().map(there),
            seconds: said[4].as_f64().unwrap_or(0.) as f32,
        }),
        "lands" => Some(Said::Lands { kind, part: said[2].as_u64()? as usize, hits: serde_json::from_value::<Vec<Vector>>(said[3].clone()).ok()?.into_iter().map(there).collect() }),
        _ => None,
    }
}

// ---- the arms, on the game's own time

/// The names the game has for the bones of an arm, the right one first.
const BONES: [[&str; 2]; 2] = [["RIGHTELBOW", "RIGHTWRIST"], ["LEFTELBOW", "LEFTWRIST"]];
/// Of the right hand: two bones of the middle finger, which has the ring, and the first ones of those beside it.
const FINGERS: [&str; 4] = ["RIGHTHANDMIDDLE1", "RIGHTHANDMIDDLE2", "RIGHTHANDINDEX1", "RIGHTHANDPINKY1"];
/// 0: nobody asked yet; 1: it is being tried; 2: the game says it; 3: it doesn't.
static ASKS: AtomicU8 = AtomicU8::new(0);

struct Body {
    /// Whose it is, the number and place of that body, the piece of it that moves, and the bones by the numbers of their names.
    who: u64,
    body: usize,
    piece: Option<(usize, usize)>,
    bones: [[u32; 2]; 2],
    fingers: Option<[u32; 4]>,
    /// That a finger was there for a ring is in the log.
    told: bool,
    /// How often its arms were not to be had, and how often it was not where its player is.
    missed: u8,
    away: u8,
    /// When it was looked for, in the layer's milliseconds.
    since: u64,
}

static BODY: Mutex<Vec<Body>> = Mutex::new(Vec::new());
/// How far another player's body can be from where its server said it is.
const NEAR: f32 = 25. * M;

unsafe fn arms_of(body: usize, piece: usize, bones: [[u32; 2]; 2]) -> Option<Arms> {
    let place: Vector = read(body, PLACE);
    let mut arms = [[[0.; 3]; 2]; 2];
    for (arm, names) in arms.iter_mut().zip(bones) {
        for (part, name) in arm.iter_mut().zip(names) {
            let from = less(things::bone(piece, name)?, place);
            // Some moves take the hero up several meters while its place stays on the ground.
            if !from.iter().all(|part| part.is_finite()) || long(from) > 900. {
                return None;
            }
            *part = from;
        }
        let arm = long(less(arm[1], arm[0]));
        if !(6. ..90.).contains(&arm) {
            return None;
        }
    }
    Some(arms)
}

/// The ring's place on a hand, out of its wrist and four bones of its fingers, as they are in the world (`Seen::finger`).
fn finger(wrist: Vector, [middle, next, index, pinky]: [Vector; 4]) -> Option<(f32, [Vector; 3])> {
    let (along, across) = (less(next, middle), less(index, pinky));
    let size = long(less(middle, wrist)) / 9.;
    if ![middle, next, index, pinky].iter().flatten().all(|part| part.is_finite()) || !(0.4..3.).contains(&size) || !(1. ..12.).contains(&long(along)) || long(across) < 1. {
        return None;
    }
    let way = one(along);
    let back = cross(one(across), way);
    (long(back) > 0.3).then(|| (size, [plus(less(middle, wrist), along, 0.48), way, one(back)]))
}

unsafe fn finger_of(piece: usize, names: [u32; 4], wrist: Vector) -> Option<(f32, [Vector; 3])> {
    let mut four = [[0.; 3]; 4];
    for (at, name) in four.iter_mut().zip(names) {
        *at = things::bone(piece, name)?;
    }
    finger(wrist, four)
}

/// Whether the game can be asked where bones are (`webs`). If that was its end the last time, it isn't asked again.
pub(crate) fn may_ask() -> bool {
    if ASKS.load(Relaxed) == 0 {
        if graphics::Try::Bones.failed() {
            ASKS.store(3, Relaxed);
        } else {
            graphics::Try::Bones.begins();
            ASKS.store(1, Relaxed);
        }
    }
    ASKS.load(Relaxed) != 3
}

pub(crate) fn answered() {
    graphics::Try::Bones.worked();
}

/// Looks for the piece of a body that has bones.
unsafe fn find(who: u64, body: usize) -> Body {
    let mut found = Body { who, body, piece: None, bones: [[0; 2]; 2], fingers: None, told: false, missed: 0, away: 0, since: inside::now() };
    let names: Vec<Option<u32>> = things::names(&BONES.concat());
    let [Some(a), Some(b), Some(c), Some(d)] = names[..] else {
        graphics::note(&format!("energy: the game has no bones of that name: {names:?}"));
        return found;
    };
    let bones = [[a, b], [c, d]];
    let pieces: Vec<(usize, usize, Option<Arms>)> = things::pieces(body, "Skel").iter().map(|piece| (piece.0, piece.1, arms_of(body, piece.1, bones))).collect();
    let said = pieces.iter().map(|one| format!("{} {:.0?}", one.0, one.2)).collect::<Vec<_>>().join("; ");
    found.fingers = things::names(&FINGERS).into_iter().collect::<Option<Vec<u32>>>().and_then(|all| all.try_into().ok());
    graphics::note(&format!("energy: player {who}, bones {bones:?}, fingers {:?}, {} pieces with bones: {said}", found.fingers, pieces.len()));
    (found.piece, found.bones) = (pieces.into_iter().find(|one| one.2.is_some()).map(|one| (one.0, one.1)), bones);
    found
}

/// The body of another player: of those that are the same sort of thing as the own hero, the one nearest to where that one's server says
/// it is.
pub(crate) unsafe fn theirs(own: usize, at: Vector, taken: &[usize]) -> Option<usize> {
    let class = things::class(own);
    let far = |body: usize| long(less(read::<Vector>(body, PLACE), at));
    things::numbered().into_iter().map(|one| one.1).filter(|one| *one != own && things::class(*one) == class && !taken.contains(one))
        .map(|one| (one, far(one))).filter(|one| one.1 < NEAR).min_by(|a, b| a.1.total_cmp(&b.1)).map(|one| one.0)
}

/// Once a picture, on the game's own time. `body`: the player's own hero.
pub unsafe fn tick(body: usize) {
    if inside::now() > WANTED.load(Relaxed) && !film::wanted() {
        return;
    }
    looks_at(0, body);
    if ASKS.load(Relaxed) == 3 {
        return;
    }
    let Ok(mut known) = BODY.lock() else { return };
    if ASKS.load(Relaxed) == 0 {
        // Asking could be the end of the game, if that is another one than this was made for: then it isn't asked again.
        if graphics::Try::Bones.failed() {
            graphics::note("energy: the game closed when it was asked for the arms, so it is not asked any more");
            ASKS.store(3, Relaxed);
            return;
        }
        graphics::Try::Bones.begins();
        ASKS.store(1, Relaxed);
    }
    let now = inside::now();
    // A look at everything there is takes a moment: not in every picture, and one at a time.
    static AGAIN: AtomicU64 = AtomicU64::new(0);
    if known.iter().find(|known| known.who == 0).is_none_or(|known| known.body != body || !known.piece.is_some_and(|piece| things::is_there(piece)) && now > known.since + 3000) && now > AGAIN.load(Relaxed) {
        AGAIN.store(now + 700, Relaxed);
        known.retain(|known| known.who != 0);
        known.push(find(0, body));
        // It answered, whatever it said.
        graphics::Try::Bones.worked();
    }
    // The others who do something just now.
    let acting: Vec<u64> = ENERGY.lock().map(|all| all.iter().map(|one| one.0).filter(|who| *who != 0).collect()).unwrap_or_default();
    known.retain(|one| one.who == 0 || acting.contains(&one.who));
    if !acting.is_empty() {
        for friend in peers::crew().into_iter().filter(|friend| friend.place.is_none() && acting.contains(&friend.who)) {
            if let Some(there) = known.iter_mut().find(|known| known.who == friend.who) {
                // It is what it was, and still about where that one is.
                let lost = !there.piece.is_some_and(|piece| things::is_there(piece));
                there.away = if lost || long(less(read(there.body, PLACE), friend.at)) > 2. * NEAR { there.away.saturating_add(1) } else { 0 };
                if there.away == 0 || !lost && there.away < 60 || lost && now < there.since + 3000 {
                    continue;
                }
                known.retain(|known| known.who != friend.who);
            }
            if now > AGAIN.load(Relaxed) {
                AGAIN.store(now + 700, Relaxed);
                let taken: Vec<usize> = known.iter().map(|known| known.body).collect();
                match theirs(body, friend.at, &taken) {
                    Some(found) => known.push(find(friend.who, found)),
                    None => graphics::note(&format!("energy: player {} has no body near {:.0?}", friend.who, friend.at)),
                }
            }
        }
    }
    for there in known.iter_mut() {
        let Some(piece) = there.piece.filter(|piece| things::is_there(*piece)) else { continue };
        // It may have no answer for a picture or two: only when that goes on is another piece looked for.
        let Some(arms) = arms_of(there.body, piece.1, there.bones) else {
            there.missed += 1;
            if there.missed > 20 {
                (there.missed, there.piece) = (0, None);
            }
            continue;
        };
        there.missed = 0;
        if there.who == 0 {
            film::takes(body, arms);
            ASKS.store(2, Relaxed);
        } else {
            looks_at(there.who, there.body);
        }
        if let Some((_, seen)) = ARMS.lock().ok().as_mut().and_then(|all| all.iter_mut().find(|one| one.0 == there.who)) {
            seen.before = seen.arms.filter(|_| (0.001..0.12).contains(&seen.passed)).map(|before| (seen.passed, before));
            seen.arms = Some(arms);
            let wrist = plus(arms[0][1], read(there.body, PLACE), 1.);
            seen.finger = there.fingers.and_then(|names| finger_of(piece.1, names, wrist));
            if let (Some((size, _)), false) = (seen.finger, there.told) {
                there.told = true;
                graphics::note(&format!("energy: player {}, a finger for a ring, hand size {size:.2}", there.who));
            }
        }
    }
}

/// Keeps where a body is and which way it looks.
unsafe fn looks_at(who: u64, body: usize) {
    let (place, looks) = (read::<Vector>(body, PLACE), (read::<i32>(body, YAW) & 0xffff) as f32 * TAU / 65536.);
    let Ok(mut all) = ARMS.lock() else { return };
    let now = Instant::now();
    match all.iter_mut().find(|one| one.0 == who) {
        Some((_, seen)) => {
            seen.passed = now.duration_since(seen.at).as_secs_f32();
            (seen.at, seen.place, seen.looks) = (now, place, looks);
        }
        None => all.push((who, Seen { at: now, passed: 9., place, looks, arms: None, before: None, finger: None })),
    }
}

/// With a file "energy-film-now" beside the settings, holding a number of seconds, this writes down how the arms go in every move, into
/// "power-look/energy-film.txt": so one sees when a hand is where, for the times in `own-powers.json`. Players never have that file.
mod film {
    use super::*;

    static UNTIL: AtomicU64 = AtomicU64::new(0);

    pub fn wanted() -> bool {
        static LOOKED: AtomicU64 = AtomicU64::new(0);
        let now = inside::now();
        if now > LOOKED.load(Relaxed) + 2000 {
            LOOKED.store(now, Relaxed);
            if let Some(file) = graphics::folder().map(|folder| folder.join("energy-film-now")).filter(|file| file.is_file()) {
                let seconds: u64 = std::fs::read_to_string(&file).ok().and_then(|text| text.trim_matches(|one: char| !one.is_ascii_digit()).parse().ok()).unwrap_or(60);
                let _ = std::fs::remove_file(file);
                UNTIL.store(now + 1000 * seconds.min(3600), Relaxed);
            }
        }
        now < UNTIL.load(Relaxed)
    }

    /// As the hero sees it: ahead, to the right and up, the elbow and the wrist of the right arm, then of the left one.
    pub unsafe fn takes(body: usize, arms: Arms) {
        static LAST: Mutex<Arms> = Mutex::new([[[0.; 3]; 2]; 2]);
        let yaw = (read::<i32>(body, YAW) & 0xffff) as f32 * TAU / 65536.;
        let arms = arms.map(|arm| arm.map(|v| [v[0] * yaw.cos() + v[1] * yaw.sin(), -v[0] * yaw.sin() + v[1] * yaw.cos(), v[2]]));
        let Ok(mut last) = LAST.lock() else { return };
        if !wanted() || (0..2).all(|n| long(less(arms[n][1], last[n][1])) < 3.) {
            return;
        }
        *last = arms;
        let now = ENERGY.lock().ok().and_then(|all| all.iter().find(|one| one.0 == 0).and_then(|(_, energy)| energy.moves.last().map(|now| format!("{:?} {:.3}", now.kind, now.age)))).unwrap_or_else(|| "-".into());
        let line = format!("{} {now} {:.0?} {:.0?} {:.0?} {:.0?}\n", inside::now(), arms[0][0], arms[0][1], arms[1][0], arms[1][1]);
        let folder = graphics::folder().map(|folder| folder.join("power-look")).filter(|folder| std::fs::create_dir_all(folder).is_ok());
        if let Some(mut file) = folder.and_then(|folder| std::fs::OpenOptions::new().create(true).append(true).open(folder.join("energy-film.txt")).ok()) {
            let _ = std::io::Write::write_all(&mut file, line.as_bytes());
        }
    }
}

/// Where the game has a body and its arms now. What it said is as old as the picture before, so they go on a little.
fn known(who: u64) -> Option<Seen> {
    let mut seen = ARMS.lock().ok()?.iter().find(|one| one.0 == who).map(|one| one.1).filter(|seen| seen.at.elapsed().as_secs_f32() < 0.15)?;
    if let (Some(arms), Some((passed, before))) = (seen.arms, seen.before) {
        let on = ((seen.at.elapsed().as_secs_f32() + 0.7 * passed) / passed).min(1.6);
        seen.arms = Some(std::array::from_fn(|arm| std::array::from_fn(|part| plus(arms[arm][part], less(arms[arm][part], before[arm][part]), on))));
    }
    Some(seen)
}

/// Where the arms are about then, for whom the game doesn't say it: from the hero's place, forward, to the right and up.
fn guessed(moves: &[Move], time: f32) -> Arms {
    let reach = |side: f32, turn: f32, up: f32, bent: f32| {
        // From the shoulder: turned to the side, and up.
        let shoulder = [4., 21. * side, 143.];
        let way = [turn.cos() * up.cos(), turn.sin() * up.cos(), up.sin()];
        let wrist = plus(shoulder, way, 56. - 16. * bent);
        let elbow = plus(plus(shoulder, way, 27.), [0., 0.3 * side, -1.], 14. * bent);
        [elbow, wrist]
    };
    let breath = 0.03 * (time * 1.7).sin();
    let rest = |side: f32| reach(side, 0.35 * side, -1.15 + breath, 0.6);
    let Some(now) = moves.last() else { return [rest(1.), rest(-1.)] };
    let first = now.lands.first().copied().unwrap_or(0.4);
    let blend = |a: [Vector; 2], b: [Vector; 2], much: f32| std::array::from_fn(|n| between(a[n], b[n], smooth(much)));
    // A blow goes from one side to the other around the moment it lands.
    let blow = |side: f32, from: f32, to: f32, up: f32, land: f32| {
        let share = smooth((now.age - land + 0.10) / 0.22);
        reach(side, from + (to - from) * share, up - 2. * up * share, 0.15)
    };
    let last = now.lands.last().copied().unwrap_or(first);
    let ends = (now.age - last - 0.30) / 0.35;
    let near = now.lands.iter().copied().min_by(|a, b| (a - now.age).abs().total_cmp(&(b - now.age).abs())).unwrap_or(first);
    let turn = if now.lands.iter().position(|land| *land == near).unwrap_or(0) % 2 == 0 { 1. } else { -1. };
    let to = match now.kind {
        Kind::Blade(step) => {
            let way = if step % 2 == 0 { 1. } else { -1. };
            [blow(1., 1.9 * way, -1.0 * way, if step == 2 { 1.2 } else { 0.35 }, first), rest(-1.)]
        }
        Kind::Twin(_) => [blow(1., 1.9 * turn, -1.1 * turn, 0.45 * turn, near), blow(-1., -1.9 * turn, 1.1 * turn, 0.45 * turn, near)],
        Kind::Blast => [reach(1., -0.15, 0.05, if now.age < first - 0.2 { 1. } else { 0. }), rest(-1.)],
        Kind::Beam => [reach(1., -0.28, 0.02, 0.1), reach(-1., 0.28, 0.02, 0.1)],
        Kind::Shield | Kind::Heal => [reach(1., 0.9, 0.5, 0.2), reach(-1., -0.9, 0.5, 0.2)],
        Kind::Nova => if now.age < first - 0.12 { [reach(1., 0.5, 1.2, 0.2), reach(-1., -0.5, 1.2, 0.2)] } else { [reach(1., 0.2, -0.5, 0.1), reach(-1., -0.2, -0.5, 0.1)] },
        Kind::Light(light) => {
            let [right, left] = lantern::arms(light, now.age, first);
            [reach(1., right[0], right[1], 0.1), reach(-1., left[0], left[1], 0.2)]
        }
    };
    let begins = now.age / 0.10;
    [0, 1].map(|n| {
        let rest = rest(if n == 0 { 1. } else { -1. });
        if ends > 0. { blend(to[n], rest, ends) } else { blend(rest, to[n], begins) }
    })
}

// ---- what there is

impl Energy {
    fn new() -> Self {
        Self {
            time: 0., dice: 77, moves: Vec::new(), shots: Vec::new(), bits: Vec::new(), blades: Default::default(), arms: [[[0.; 3]; 2]; 2], hero: [0.; 3], ahead: [1., 0., 0.],
            warm: [0.; 2], shield: None, heals: None, fist: [0., 0., 2. * M], made: lantern::Made::default(), worn: false, ring: None, of: OWN, colours: OWN, adds: ADDS, own: true, ear: ([0.; 3], [0., 1., 0.]), hums: 0, gone: false,
        }
    }

    fn is_empty(&self) -> bool {
        !self.worn && self.moves.is_empty() && self.shots.is_empty() && self.bits.is_empty() && self.shield.is_none() && self.heals.is_none() && self.made.is_empty() && self.blades.iter().all(|blade| blade.out <= 0.) && self.warm.iter().all(|warm| *warm < 0.01)
    }

    fn add(&mut self, bit: Bit) {
        if self.bits.len() < MOST {
            self.bits.push(bit);
        }
    }

    fn roll(&mut self) -> f32 {
        roll(&mut self.dice)
    }

    /// It is heard from where the hero is: quieter the further away, and from that side.
    fn sounds(&self, which: usize, loud: f32) -> u32 {
        let way = less(self.hero, self.ear.0);
        let far = if self.own { 0. } else { long(way) };
        let (loud, aside) = (loud / (1. + (far / (16. * M)).powi(2)), if far > 1. { 0.8 * dot(way, self.ear.1) / far } else { 0. });
        if loud > 0.01 { sound::plays(which, loud, aside) } else { 0 }
    }

    /// The camera feels it, if it is the player's own. 0: only a little.
    fn shakes(&self, hard: f32) {
        if self.own && hard > 0. {
            rush::crash(hard);
        } else if self.own {
            rush::thud();
        }
    }

    /// Lightning jumps from there to all sides, now and a moment later.
    fn zaps(&mut self, at: Vector, many: usize, far: f32, up: f32, lasts: f32) {
        for n in 0..many {
            let way = one(plus(any_way(&mut self.dice), [0., 0., 1.], up));
            let (far, waits, lasts) = (far * (0.5 + 0.7 * self.roll()), 0.5 * lasts * self.roll(), lasts * (0.35 + 0.4 * self.roll()));
            self.add(Bit { cell: ARCS, stands: Stands::Zap(times(way, far)), at: plus(at, way, 0.08 * far), waits, lasts, size: [0.26 * far + 8., 0.10 * far], roll: self.roll_seed(n), bright: 1., deep: n % 3 == 2, ..BLANK });
        }
    }

    fn roll_seed(&self, n: usize) -> f32 {
        (self.dice % 97) as f32 * 0.137 + n as f32 * 0.618
    }

    /// Where a hand is.
    fn hand(&self, n: usize) -> Vector {
        let [elbow, wrist] = self.arms[n];
        plus(wrist, one(less(wrist, elbow)), 12.)
    }

    /// Sparks: from there, that way and `spread` aside of it, or everywhere.
    fn sparks(&mut self, at: Vector, way: Option<Vector>, spread: f32, many: usize, fast: f32, size: f32) {
        for n in 0..many {
            let wild = any_way(&mut self.dice);
            let way = one(way.map_or(plus(wild, [0., 0., 1.], 0.35), |way| plus(way, wild, spread)));
            let (fast, lasts, size) = (fast * (0.35 + 0.9 * self.roll()), 0.35 + 0.55 * self.roll(), size * (0.6 + 0.8 * self.roll()));
            self.add(Bit { cell: STREAK, stands: Stands::Flies, at: plus(at, way, 0.02 * fast), speed: times(way, fast), falls: 9. * M, slows: 1.8, lasts, size: [size, 0.3 * size], bright: 1., deep: n % 3 == 0, ..BLANK });
        }
    }

    /// Bits of light that rise around the hero, slowly.
    fn motes(&mut self, many: usize, bright: f32) {
        for n in 0..many {
            let (turn, far, waits) = (TAU * self.roll(), (0.35 + 0.65 * self.roll()) * M, 0.6 * self.roll());
            let (fast, lasts, size) = ((0.9 + 1.1 * self.roll()) * M, 0.8 + 0.7 * self.roll(), 9. + 10. * self.roll());
            let at = [far * turn.cos(), far * turn.sin(), 0.7 * M * self.roll()];
            self.add(Bit { cell: if n % 4 == 0 { STAR } else { GLOW }, at, speed: [-0.25 * fast * turn.sin(), 0.25 * fast * turn.cos(), fast], with: true, waits, lasts, size: [1.6 * size, 0.7 * size], bright, deep: n % 3 == 0, slow: true, ..BLANK });
        }
    }

    /// Splinters of hard light.
    fn shards(&mut self, at: Vector, many: usize, fast: f32, size: f32) {
        for n in 0..many {
            let way = one(plus(any_way(&mut self.dice), [0., 0., 1.], 0.4));
            let (fast, lasts, size) = (fast * (0.4 + 0.8 * self.roll()), 0.5 + 0.7 * self.roll(), size * (0.5 + self.roll()));
            let (turned, turns) = (TAU * self.roll(), 14. * (self.roll() - 0.5));
            self.add(Bit { cell: SHARD, at: plus(at, way, 0.03 * fast), speed: times(way, fast), falls: 11. * M, slows: 1.2, lasts, size: [size, 0.5 * size], roll: turned, turns, bright: 0.95, deep: n % 2 == 0, ..BLANK });
        }
    }

    /// Light flows together there from all around.
    fn gathers(&mut self, at: Vector, far: f32, many: usize, takes: f32, size: f32, with: bool) {
        for n in 0..many {
            let way = any_way(&mut self.dice);
            let (far, waits) = (far * (0.6 + 0.7 * self.roll()), takes * 0.6 * self.roll());
            let lasts = (takes - waits).clamp(0.12, 0.5);
            self.add(Bit { cell: STREAK, stands: Stands::Flies, at: plus(at, way, far), speed: times(way, -far / lasts), waits, lasts, size: [size, 0.5 * size], bright: 0.9, deep: n % 3 == 0, with, slow: true, ..BLANK });
        }
    }

    /// The same for a hand that moves while it gathers: a few at a time, to where the hand is then.
    fn pulls(&mut self, now: &mut Move, seconds: f32, hand: Vector, far: f32, takes: f32) {
        now.next -= seconds;
        if now.next <= 0. && now.age < takes - 0.06 {
            now.next = 0.035;
            self.gathers(less(hand, self.hero), far, 4, 0.15, 5., true);
        }
    }

    /// Something of it goes off there, that large: a flash, a ball that tears open, lightning, and wisps that hang in the air.
    fn explodes(&mut self, at: Vector, size: f32) {
        let (turned, other) = (TAU * self.roll(), TAU * self.roll());
        let low = [at[0], at[1], at[2] - 0.35 * size];
        self.add(Bit { cell: GLOW, at, lasts: 0.12, size: [1.4 * size, 2.4 * size], bright: 0.95, ..BLANK });
        self.add(Bit { cell: GLOW, at, lasts: 0.80, size: [1.7 * size, 2.1 * size], bright: 0.42, deep: true, ..BLANK });
        self.add(Bit { cell: BURST, at, lasts: 0.40, size: [0.9 * size, 2.5 * size], roll: turned, turns: 0.5, bright: 1., ..BLANK });
        self.add(Bit { cell: BURST, at, waits: 0.05, lasts: 0.50, size: [0.7 * size, 3.2 * size], roll: other, turns: -0.4, bright: 0.75, deep: true, ..BLANK });
        self.add(Bit { cell: PLASMA, at, lasts: 0.34, size: [0.30 * size, 0.95 * size], roll: turned, turns: 4., bright: 0.65, deep: true, ..BLANK });
        self.add(Bit { cell: STAR, at, lasts: 0.20, size: [1.6 * size, 2.4 * size], roll: other, bright: 0.9, ..BLANK });
        self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: low, lasts: 0.65, size: [0.3 * size, 2.8 * size], roll: other, ..BLANK });
        self.add(Bit { cell: VEINS, stands: Stands::Ground, at: low, lasts: 1.3, size: [1.0 * size, 1.9 * size], roll: turned, bright: 0.95, ..BLANK });
        self.add(Bit { cell: GLOW, stands: Stands::Ground, at: low, lasts: 1.4, size: [2.3 * size, 2.7 * size], bright: 0.55, deep: true, ..BLANK });
        for n in 0..8 {
            let way = plus(any_way(&mut self.dice), [0., 0., 1.], 0.35);
            let (fast, lasts, turned, turns) = ((0.6 + 1.1 * self.roll()) * size, 0.6 + 0.7 * self.roll(), TAU * self.roll(), 2.0 * (self.roll() - 0.5));
            self.add(Bit { cell: CLOUD, at: plus(at, way, 0.25 * size), speed: times(way, fast), slows: 2.4, lasts, size: [0.35 * size, 1.05 * size], roll: turned, turns, bright: 0.55, deep: n % 3 != 0, ..BLANK });
        }
        self.zaps(at, 9, 1.5 * size, 0.2, 0.55);
        self.sparks(at, None, 0., 34, 6. * size + 5. * M, 0.030 * size + 3.);
        self.shards(at, 6, 3. * size + 3. * M, 0.04 * size + 5.);
    }

    /// Somebody was cut there.
    fn cuts(&mut self, at: Vector, way: Vector, hard: f32) {
        let at = plus(at, [0., 0., 1.], 1.05 * M);
        let (side, up) = aside(way);
        let turn = (self.roll() - 0.5) * 2.2;
        let along = one(plus(times(side, turn.cos()), up, turn.sin()));
        self.add(Bit { cell: STREAK, stands: Stands::Flies, at: plus(at, along, 1.3 * hard * M), speed: times(along, 9. * M), slows: 9., lasts: 0.26, size: [26. * hard, 8.], bright: 1., ..BLANK });
        self.add(Bit { cell: STAR, at, lasts: 0.20, size: [1.0 * hard * M, 1.9 * hard * M], roll: turn, ..BLANK });
        self.add(Bit { cell: BURST, at, lasts: 0.30, size: [0.3 * hard * M, 1.1 * hard * M], roll: turn, ..BLANK });
        self.add(Bit { cell: GLOW, at, lasts: 0.35, size: [1.1 * hard * M, 1.4 * hard * M], bright: 0.7, deep: true, ..BLANK });
        self.zaps(at, 4, 0.9 * hard * M, 0., 0.35);
        self.sparks(at, Some(plus(way, along, 0.7)), 0.55, (14. * hard) as usize, 12. * M, 5.);
        self.shards(at, 3, 5. * M, 9.);
    }

    /// The cut of a blade that flies on through the air, turned that much around its way.
    fn crescent(&mut self, camera: &Camera, way: Vector, turn: f32, size: f32, fast: f32, waits: f32) {
        let (side, up) = aside(way);
        let span = plus(times(side, turn.cos()), up, turn.sin());
        // Seen from behind one would see nothing of something that flat: it leans towards the camera.
        let mut face = cross(span, camera.ahead);
        if dot(face, up) < 0. {
            face = times(face, -1.);
        }
        let on = one(plus(times(way, 0.75), one(face), 0.65));
        let at = plus(plus(self.hero, [0., 0., 1.], 1.15 * M), way, 0.7 * M);
        for (n, deep) in [(0, false), (1, true)] {
            let n = n as f32;
            self.add(Bit { cell: CRESCENT, stands: Stands::Plane(on, span), at: plus(at, way, -0.35 * n * M), speed: times(way, fast * (1. - 0.18 * n)), slows: 1.2, waits: waits + 0.02 * n, lasts: 0.36, size: [0.75 * size, size * (1.25 + 0.15 * n)], bright: 1. - 0.25 * n, deep, ..BLANK });
        }
    }

    fn lights(&mut self, n: usize, stays: f32) {
        if self.blades[n].out <= 0. {
            let at = self.hand(n);
            self.add(Bit { cell: STAR, at: less(at, self.hero), with: true, lasts: 0.18, size: [0.4 * M, 1.1 * M], bright: 0.8, ..BLANK });
            self.zaps(at, 5, 0.55 * M, 0., 0.30);
            let way = one(less(self.arms[n][1], self.arms[n][0]));
            self.sparks(at, Some(way), 0.5, 12, 8. * M, 4.);
        }
        self.blades[n].until = self.time + stays;
    }

    // ---- the moves

    fn begins(&mut self, camera: &Camera, kind: Kind, lands: Vec<f32>, aim: Option<Vector>, seconds: f32) {
        let chest = plus(self.hero, [0., 0., 1.], 1.2 * M);
        // One mostly looks down at the hero a little. On the ground that must not send everything into the floor right before it.
        let lowest = if self.own && ways::flies() { -0.6 } else { 0. };
        let ahead = one([self.ahead[0], self.ahead[1], if self.own { camera.ahead[2].clamp(lowest, 0.6) } else { 0. }]);
        let to = aim.map_or(plus(chest, ahead, FAR), |aim| plus(aim, [0., 0., 1.], 1.05 * M));
        let way = if long(less(to, chest)) > 60. { one(less(to, chest)) } else { self.ahead };
        let last = lands.last().copied().unwrap_or(0.);
        // Whoever strikes again before the last blow is over has that one behind it.
        // And whoever does something else lets go of a beam, and of a ball that isn't thrown yet.
        sound::ends(std::mem::take(&mut self.hums));
        self.moves.retain(|one| !matches!(one.kind, Kind::Blade(_) | Kind::Twin(_) | Kind::Beam | Kind::Light(Light::Gun | Light::Fist(_) | Light::Hammer(_))) && !(one.kind == Kind::Blast && one.begun < 2));
        if !matches!(kind, Kind::Blade(_) | Kind::Twin(_)) {
            let out = self.time + 0.05;
            self.blades.iter_mut().for_each(|blade| blade.until = blade.until.min(out));
        }
        self.of = if matches!(kind, Kind::Light(_)) { lantern::OWN } else { OWN };
        match kind {
            Kind::Light(light) => self.light_begins(light, &lands, to, way, aim, seconds),
            Kind::Blade(step) => {
                self.lights(0, last + STAYS);
                self.blades[1].until = self.blades[1].until.min(self.time + 0.1);
                self.sounds(if step == 0 { sound::IGNITES } else { sound::SWINGS }, 0.8);
            }
            Kind::Twin(step) => {
                (0..2).for_each(|n| self.lights(n, last + STAYS));
                self.sounds(if step == 0 { sound::IGNITES } else { sound::SWINGS }, 0.9);
            }
            Kind::Blast => drop(self.sounds(sound::CHARGES, 0.55)),
            Kind::Beam => drop(self.sounds(sound::CHARGES, 0.6)),
            Kind::Shield => {
                self.sounds(sound::SHIELD, 0.9);
                self.add(Bit { cell: VEINS, stands: Stands::Ground, at: [0., 0., 6.], with: true, lasts: seconds.max(1.) + 0.6, size: [0.6 * M, 2.7 * M], turns: 0.25, bright: 0.70, slow: true, ..BLANK });
            }
            Kind::Heal => {
                self.sounds(sound::HEALS, 0.9);
                self.gathers([0., 0., 1.15 * M], 2.6 * M, 46, lands[0], 6., true);
                self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: [0., 0., 7.], with: true, lasts: lands[0] + 0.1, size: [4.6 * M, 0.6 * M], bright: 0.6, deep: true, slow: true, ..BLANK });
            }
            Kind::Nova => {
                self.sounds(sound::GATHERS_LIGHT, 1.);
                let takes = lands[0];
                self.add(Bit { cell: VEINS, stands: Stands::Ground, at: [0., 0., 6.], with: true, lasts: takes + 0.4, size: [1. * M, 6.5 * M], turns: 0.5, bright: 0.95, slow: true, ..BLANK });
                self.add(Bit { cell: VEINS, stands: Stands::Ground, at: [0., 0., 7.], with: true, waits: 0.15, lasts: takes + 0.35, size: [0.4 * M, 3.6 * M], turns: -0.9, bright: 0.9, deep: true, slow: true, ..BLANK });
            }
        }
        self.moves.push(Move { kind, age: 0., lands, done: 0, begun: 0, aim, to, way, seconds, next: 0. });
    }

    /// The server says whom it hit.
    fn hits(&mut self, kind: Kind, part: usize, hits: &[Vector]) {
        let mine = self.moves.iter().rposition(|one| one.kind == kind);
        let way = mine.map_or(self.ahead, |n| self.moves[n].way);
        match kind {
            Kind::Blade(step) => {
                hits.iter().take(5).for_each(|at| self.cuts(*at, way, if step == 2 { 1.35 } else { 1. }));
            }
            Kind::Twin(_) => hits.iter().take(4).for_each(|at| self.cuts(*at, way, if part > 0 { 0.9 } else { 1. })),
            Kind::Beam => {
                // It goes where the enemy goes.
                if let (Some(n), Some(at)) = (mine, hits.first()) {
                    let to = plus(*at, [0., 0., 1.], 1.05 * M);
                    (self.moves[n].aim, self.moves[n].to) = (Some(*at), to);
                }
            }
            Kind::Nova => {
                for at in hits.iter().take(8) {
                    // A pillar of light on everybody it gets.
                    let chest = plus(*at, [0., 0., 1.], 1. * M);
                    self.add(Bit { cell: BURST, at: chest, lasts: 0.5, size: [0.5 * M, 2. * M], ..BLANK });
                    self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: plus(*at, [0., 0., 1.], 8.), lasts: 0.6, size: [0.3 * M, 2.4 * M], ..BLANK });
                    self.sparks(chest, Some([0., 0., 1.]), 0.6, 10, 13. * M, 6.);
                }
            }
            Kind::Light(light) => self.light_hits(light, part, hits, way, mine.map_or(5., |n| self.moves[n].seconds)),
            _ => {}
        }
        if !hits.is_empty() && matches!(kind, Kind::Blade(_) | Kind::Twin(_)) {
            self.sounds(sound::CUTS, 0.7);
        }
    }

    /// One picture further with everything the hero does.
    fn acts(&mut self, seconds: f32, camera: &Camera) {
        let mut moves = std::mem::take(&mut self.moves);
        for now in &mut moves {
            now.age += seconds;
            let first = now.lands[0];
            let last = now.lands.last().copied().unwrap_or(first);
            let from = plus(self.hero, [0., 0., 1.], 1.2 * M);
            if now.aim.is_some() && long(less(now.to, from)) > 60. {
                now.way = one(less(now.to, from));
            }
            match now.kind {
                Kind::Light(light) => self.light_acts(light, now, seconds),
                Kind::Blast => {
                    let off = THROWN.min(0.8 * first);
                    let hand = self.hand(0);
                    if now.age < off {
                        self.warm[0] = self.warm[0].max(now.age / off);
                        self.pulls(now, seconds, hand, 1.3 * M, off);
                    } else if now.begun == 0 {
                        now.begun = 2;
                        self.warm[0] = 1.;
                        let (side, up) = aside(now.way);
                        for (k, size) in [(0., 0.85), (1., 0.55)] {
                            self.add(Bit { cell: SHOCK, stands: Stands::Plane(side, up), at: plus(hand, now.way, (0.3 + 0.7 * k) * M), waits: 0.03 * k, lasts: 0.26, size: [0.1 * M, size * M], roll: k, bright: 0.85, deep: k == 1., ..BLANK });
                        }
                        self.zaps(plus(hand, now.way, 0.3 * M), 6, 1.1 * M, 0., 0.30);
                        self.add(Bit { cell: STAR, at: hand, lasts: 0.2, size: [1.4 * M, 2.1 * M], roll: 0.4, ..BLANK });
                        self.add(Bit { cell: BURST, at: hand, lasts: 0.24, size: [0.4 * M, 1.3 * M], ..BLANK });
                        self.sparks(hand, Some(now.way), 0.45, 18, 17. * M, 5.);
                        self.shots.push(Shot { from: hand, to: now.to, age: 0., takes: (first - now.age).max(0.08), path: VecDeque::new() });
                        self.sounds(sound::SHOOTS, 1.);
                    }
                }
                Kind::Beam => {
                    let ends = first + now.seconds;
                    let middle = between(self.hand(0), self.hand(1), 0.5);
                    if now.age < first {
                        self.pulls(now, seconds, middle, 1.9 * M, first);
                    }
                    self.warm = [0, 1].map(|n| self.warm[n].max((now.age / first).min(1.) * if now.age < ends { 1. } else { 0. }));
                    if now.age >= first && now.begun == 0 {
                        (now.begun, now.next) = (2, 0.);
                        self.hums = self.sounds(sound::BEAMS, 0.9);
                        self.shakes(0.);
                        let (side, up) = aside(now.way);
                        for k in 0..3 {
                            let k = k as f32;
                            self.add(Bit { cell: SHOCK, stands: Stands::Plane(side, up), at: plus(middle, now.way, (0.3 + 0.9 * k) * M), waits: 0.04 * k, lasts: 0.45, size: [0.15 * M, (1.25 - 0.3 * k) * M], bright: 0.85, deep: k == 1., ..BLANK });
                        }
                        self.add(Bit { cell: STAR, at: middle, lasts: 0.3, size: [2. * M, 3. * M], ..BLANK });
                    }
                    if now.begun == 2 && now.age >= ends {
                        now.begun = 3;
                        sound::ends(std::mem::take(&mut self.hums));
                    }
                    if now.begun == 2 && now.age < ends {
                        now.next -= seconds;
                        if now.next <= 0. {
                            now.next = 0.085;
                            // Rings run down the beam, and where it ends it burns.
                            let (side, up) = aside(now.way);
                            let far = long(less(now.to, middle));
                            let takes = (far / (38. * M)).clamp(0.08, 0.6);
                            if self.roll() > 0.4 {
                                self.add(Bit { cell: SHOCK, stands: Stands::Plane(side, up), at: plus(middle, now.way, 0.4 * M), speed: times(now.way, far / takes), lasts: takes, size: [0.30 * M, 0.70 * M], bright: 0.7, deep: true, ..BLANK });
                            }
                            let turned = TAU * self.roll();
                            let hits = plus(now.to, now.way, -0.35 * M);
                            self.add(Bit { cell: BURST, at: hits, lasts: 0.22, size: [0.5 * M, 1.7 * M], roll: turned, bright: 0.95, ..BLANK });
                            self.add(Bit { cell: CLOUD, at: hits, lasts: 0.5, speed: plus(times(now.way, -1.5 * M), [0., 0., 1.], M), size: [0.4 * M, 1.3 * M], roll: turned, turns: 1., bright: 0.55, deep: true, ..BLANK });
                            self.zaps(hits, 2, 1.5 * M, 0.2, 0.25);
                            self.zaps(middle, 1, 0.9 * M, 0., 0.20);
                            self.sparks(hits, Some(times(now.way, -1.)), 0.9, 6, 11. * M, 5.);
                            self.add(Bit { cell: GLOW, stands: Stands::Ground, at: plus(now.to, [0., 0., 1.], -1. * M), lasts: 0.35, size: [2.4 * M, 2.8 * M], bright: 0.5, ..BLANK });
                        }
                    }
                }
                // It gathers in the fist, and comes out of it as soon as that is up.
                Kind::Shield if now.age < first => {
                    self.warm[0] = self.warm[0].max(now.age / first);
                    self.pulls(now, seconds, self.hand(0), 1.4 * M, first);
                }
                Kind::Shield if now.begun == 0 => {
                    now.begun = 1;
                    let fist = self.hand(0);
                    (self.shield, self.fist) = (Some((0., now.seconds.max(1.))), less(fist, self.hero));
                    self.warm[0] = 1.;
                    let high = 3.2 * M;
                    self.add(Bit { cell: BEAM, stands: Stands::Plane([0., 0., 1.], [0.; 3]), at: plus(fist, [0., 0., 1.], 0.5 * high), lasts: 0.42, size: [high, 0.5 * M], ..BLANK });
                    self.add(Bit { cell: BURST, at: fist, lasts: 0.4, size: [0.4 * M, 2.2 * M], ..BLANK });
                    self.sparks(fist, Some([0., 0., 1.]), 0.7, 22, 9. * M, 5.);
                    let middle = plus(self.hero, [0., 0., 1.], M);
                    let low = plus(self.hero, [0., 0., 1.], 8.);
                    self.add(Bit { cell: STAR, at: fist, lasts: 0.35, size: [1.6 * M, 2.6 * M], roll: 0.3, ..BLANK });
                    for (k, size) in [(0., 4.5), (1., 6.)] {
                        self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: low, waits: 0.1 * k, lasts: 0.8, size: [0.8 * M, size * M], roll: k, deep: k > 0., ..BLANK });
                    }
                    self.zaps(middle, 10, 2.4 * M, 0.3, 0.6);
                    self.add(Bit { cell: GLOW, stands: Stands::Ground, at: low, lasts: 1.2, size: [4. * M, 5. * M], bright: 0.8, ..BLANK });
                    self.sparks(middle, None, 0., 26, 9. * M, 5.);
                    self.shakes(0.);
                }
                Kind::Heal if now.age < first => {
                    self.warm = self.warm.map(|warm| warm.max(0.8 * now.age / first));
                }
                Kind::Heal if now.begun == 0 => {
                    now.begun = 1;
                    self.heals = Some((0., now.seconds.max(1.)));
                    self.warm = [1.; 2];
                    let (chest, low) = ([0., 0., 1.15 * M], [0., 0., 8.]);
                    self.add(Bit { cell: GLOW, at: chest, with: true, lasts: 0.9, size: [1.2 * M, 3.4 * M], bright: 0.85, ..BLANK });
                    self.add(Bit { cell: STAR, at: chest, with: true, lasts: 0.45, size: [1.2 * M, 2.8 * M], roll: 0.4, bright: 0.9, ..BLANK });
                    self.add(Bit { cell: DOME, at: chest, with: true, lasts: 0.7, size: [0.5 * M, 2.3 * M], bright: 0.55, deep: true, ..BLANK });
                    for (k, size) in [(0., 3.4), (1., 4.8)] {
                        self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: low, with: true, waits: 0.12 * k, lasts: 0.9, size: [0.5 * M, size * M], roll: k, deep: k > 0., bright: 0.9, ..BLANK });
                    }
                    self.motes(26, 1.);
                }
                Kind::Nova => {
                    let ball = self.ball();
                    if now.begun == 0 {
                        now.begun = 1;
                        self.gathers(less(ball, self.hero), 6.5 * M, 90, first, 9., true);
                    }
                    if now.age < first {
                        self.warm = [1.; 2];
                        now.next -= seconds;
                        if now.next <= 0. {
                            now.next = 0.20;
                            self.zaps(ball, 3, (0.8 + 1.6 * now.age / first) * M, 0., 0.25);
                            // Rings on the ground run together under the hero.
                            self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: [0., 0., 8.], with: true, lasts: 0.55, size: [7. * M, 0.8 * M], bright: 0.55, deep: true, slow: true, ..BLANK });
                        }
                    } else if now.begun == 1 {
                        now.begun = 2;
                        self.novas(ball);
                    }
                }
                _ => {}
            }
            while now.lands.get(now.done).is_some_and(|land| now.age >= *land) {
                let part = now.done;
                now.done += 1;
                match now.kind {
                    Kind::Blade(step) => {
                        let turn = [0.45, -0.45, 1.35][usize::from(step).min(2)];
                        self.crescent(camera, now.way, turn, if step == 2 { 2.3 } else { 1.7 } * M, 17. * M, 0.);
                        if step == 2 {
                            self.crescent(camera, now.way, turn - 0.9, 1.7 * M, 21. * M, 0.05);
                        }
                        if step == 0 {
                            self.sounds(sound::SWINGS, 0.8);
                        }
                    }
                    Kind::Twin(step) => {
                        let ends = part + 1 == now.lands.len();
                        let turn = if part % 2 == 0 { 0.5 } else { -0.5 };
                        self.crescent(camera, now.way, turn, 1.6 * M, 16. * M, 0.);
                        self.sounds(sound::SWINGS, 0.7);
                        if ends {
                            // Both at once, crossed.
                            let size = if step == 2 { 2.9 } else { 2.3 } * M;
                            self.crescent(camera, now.way, 0.78, size, 23. * M, 0.03);
                            self.crescent(camera, now.way, -0.78, size, 23. * M, 0.03);
                            self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: plus(self.hero, [0., 0., 1.], 8.), lasts: 0.6, size: [0.5 * M, 4. * M], ..BLANK });
                        }
                    }
                    _ => {}
                }
            }
            let after = match now.kind {
                Kind::Beam | Kind::Light(Light::Gun) => first + now.seconds,
                _ => last,
            };
            // It is over a while after it did the last thing.
            if now.age > after + 0.8 {
                now.lands.clear();
            }
        }
        moves.retain(|one| !one.lands.is_empty());
        moves.append(&mut self.moves);
        self.moves = moves;
    }

    /// Where the star over the hero is.
    fn ball(&self) -> Vector {
        let hands = between(self.arms[0][1], self.arms[1][1], 0.5);
        let high = hands[2].max(self.hero[2] + 1.7 * M) + 0.95 * M;
        [0.6 * self.hero[0] + 0.4 * hands[0], 0.6 * self.hero[1] + 0.4 * hands[1], high]
    }

    /// The star goes out, over everything around.
    fn novas(&mut self, ball: Vector) {
        let low = plus(self.hero, [0., 0., 1.], 10.);
        let middle = plus(self.hero, [0., 0., 1.], 1.2 * M);
        self.sounds(sound::NOVA, 1.);
        self.shakes(60.);
        self.explodes(middle, 2.0 * M);
        self.add(Bit { cell: GLOW, at: ball, lasts: 0.11, size: [9. * M, 15. * M], bright: 1., ..BLANK });
        // A skin of light runs out over everything, with the torn front of the wave on the ground under it.
        self.add(Bit { cell: DOME, at: middle, lasts: 0.60, size: [1.5 * M, 12. * M], bright: 0.75, ..BLANK });
        self.add(Bit { cell: PLASMA_TOO, at: middle, lasts: 0.42, size: [1.2 * M, 6.5 * M], roll: 2., turns: -1.2, bright: 0.32, deep: true, ..BLANK });
        self.add(Bit { cell: BURST, at: middle, lasts: 0.50, size: [3. * M, 10. * M], roll: 0.7, turns: 0.3, bright: 0.70, ..BLANK });
        self.add(Bit { cell: STAR, at: middle, lasts: 0.26, size: [6. * M, 10. * M], roll: 0.3, bright: 0.8, ..BLANK });
        for (k, size) in [(0., 11.), (1., 14.), (2., 17.)] {
            self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: low, waits: 0.10 * k, lasts: 0.95, size: [1. * M, size * M], roll: 2. * k, bright: 1. - 0.15 * k, deep: k == 1., ..BLANK });
        }
        self.add(Bit { cell: VEINS, stands: Stands::Ground, at: low, lasts: 2.2, size: [5. * M, 8.5 * M], bright: 1., ..BLANK });
        self.add(Bit { cell: VEINS, stands: Stands::Ground, at: low, waits: 0.08, lasts: 1.7, size: [3. * M, 11. * M], roll: 1.7, bright: 0.8, deep: true, ..BLANK });
        self.add(Bit { cell: GLOW, stands: Stands::Ground, at: low, lasts: 2.4, size: [9. * M, 11. * M], bright: 0.40, deep: true, ..BLANK });
        self.zaps(middle, 16, 6. * M, 0.25, 0.8);
        // Pillars of light come up in a ring, one after the other.
        for n in 0..12 {
            let turn = (n as f32 + 0.5 * self.roll()) * TAU / 12.;
            let (far, high) = ((4.2 + 2.6 * self.roll()) * M, (5. + 5. * self.roll()) * M);
            let at = plus(low, [turn.cos(), turn.sin(), 0.], far);
            self.add(Bit { cell: BEAM, stands: Stands::Plane([0., 0., 1.], [0.; 3]), at: plus(at, [0., 0., 1.], 0.5 * high), waits: 0.05 + 0.10 * (n as f32 * 0.618_034).fract(), lasts: 0.55, size: [high, 0.42 * M], bright: 0.95, deep: n % 2 == 1, ..BLANK });
            self.sparks(at, Some([0., 0., 1.]), 0.35, 4, 15. * M, 6.);
        }
        for n in 0..12 {
            let turn = n as f32 * TAU / 12.;
            let (turned, lasts) = (TAU * self.roll(), 0.8 + 0.6 * self.roll());
            self.add(Bit { cell: CLOUD, at: plus(low, [turn.cos(), turn.sin(), 0.35], 1.4 * M), speed: [turn.cos() * 13. * M, turn.sin() * 13. * M, 1.2 * M], slows: 2.4, lasts, size: [0.9 * M, 3.0 * M], roll: turned, turns: 1.2, bright: 0.36, deep: n % 3 != 0, ..BLANK });
        }
        self.sparks(middle, None, 0., 70, 24. * M, 9.);
        self.shards(middle, 26, 15. * M, 20.);
    }

    fn step(&mut self, seconds: f32, hero: Option<Vector>, camera: &Camera, said: Vec<Said>, arms: Option<Arms>, looks: f32, picked: Option<Vector>) {
        self.time += seconds;
        if let Some(hero) = hero {
            // To another place: nothing of it comes along.
            if long(less(hero, self.hero)) > 40. * M {
                self.blades.iter_mut().for_each(|blade| blade.path.clear());
            }
            self.hero = hero;
        }
        self.ahead = [looks.cos(), looks.sin(), 0.];
        let right = [-looks.sin(), looks.cos(), 0.];
        self.arms = match arms {
            Some(arms) => arms.map(|arm| arm.map(|part| plus(self.hero, part, 1.))),
            None => guessed(&self.moves, self.time).map(|arm| arm.map(|[on, side, up]| plus(plus(plus(self.hero, self.ahead, on), right, side), [0., 0., 1.], up))),
        };
        for one in said {
            match one {
                Said::Begins { kind, lands, aim, seconds } => self.begins(camera, kind, lands, aim, seconds),
                Said::Lands { kind, part, hits } => self.hits(kind, part, &hits),
            }
        }
        // After what begins: it may be another power than the one before.
        self.colour(picked);
        self.warm = self.warm.map(|warm| warm * (-3.5 * seconds).exp());
        self.acts(seconds, camera);
        self.light_goes(seconds);
        self.fly(seconds);
        for n in 0..2 {
            self.sweeps(n, seconds);
        }
        if let Some((age, lasts)) = self.heals {
            // It beats like a heart: once a second, when the server gives a little more.
            if age.floor() != (age + seconds).floor() && age + seconds < lasts {
                self.add(Bit { cell: SHOCK, stands: Stands::Ground, at: [0., 0., 8.], with: true, lasts: 0.8, size: [0.4 * M, 2.6 * M], bright: 0.6, ..BLANK });
                self.add(Bit { cell: GLOW, at: [0., 0., 1.15 * M], with: true, lasts: 0.6, size: [1. * M, 2.2 * M], bright: 0.45, ..BLANK });
                self.motes(12, 0.8);
            }
            self.heals = (age + seconds < lasts).then_some((age + seconds, lasts));
        }
        if let Some((age, lasts)) = &mut self.shield {
            *age += seconds;
            if *age > *lasts {
                self.shield = None;
                self.breaks();
            }
        }
        for bit in &mut self.bits {
            if bit.waits > 0. {
                bit.waits -= seconds;
                continue;
            }
            bit.age += seconds;
            let slower = (-bit.slows * seconds).exp();
            bit.speed = times(bit.speed, slower);
            bit.speed[2] -= bit.falls * seconds;
            bit.at = plus(bit.at, bit.speed, seconds);
            bit.roll += bit.turns * seconds;
        }
        self.bits.retain(|bit| bit.age < bit.lasts);
    }

    fn colour(&mut self, picked: Option<Vector>) {
        let Some(picked) = picked else {
            (self.colours, self.adds) = (self.of, ADDS);
            return;
        };
        let most = picked.iter().copied().fold(0f32, f32::max);
        // The second one is the same, only deeper: whoever wants it blue wants all of it blue.
        let deep = picked.map(|part| part * (0.35 + 0.65 * (part / most.max(0.01))) * 0.9);
        (self.colours, self.adds) = ([picked, deep], ADDS);
        // Dark light: it hides what is behind it, and only its core shines.
        if most < 0.16 {
            self.adds = 0.12;
        }
    }

    /// What was thrown goes on, and goes off where it was thrown to.
    fn fly(&mut self, seconds: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|shot| {
            shot.age += seconds;
            let at = between(shot.from, shot.to, (shot.age / shot.takes).min(1.));
            shot.path.push_back(at);
            if shot.path.len() > 14 {
                shot.path.pop_front();
            }
            let way = one(less(shot.to, shot.from));
            self.sparks(at, Some(times(way, -1.)), 0.6, 3, 5. * M, 5.);
            let turned = TAU * self.roll();
            self.add(Bit { cell: CLOUD, at, lasts: 0.30, size: [0.45 * M, 0.75 * M], roll: turned, turns: 2., bright: 0.45, deep: true, ..BLANK });
            if shot.age < shot.takes {
                return true;
            }
            self.explodes(at, 2.3 * M);
            self.sounds(sound::BLASTS, 1.);
            self.shakes(0.);
            false
        });
        shots.append(&mut self.shots);
        self.shots = shots;
    }

    /// A blade comes out or goes in, and leaves its trail.
    fn sweeps(&mut self, n: usize, seconds: f32) {
        let (time, [elbow, wrist]) = (self.time, self.arms[n]);
        let blade = &mut self.blades[n];
        let before = blade.out;
        blade.out = if time < blade.until { (blade.out + seconds / 0.13).min(1.) } else { (blade.out - seconds / 0.22).max(0.) };
        if blade.out <= 0. {
            blade.path.clear();
            return;
        }
        let way = one(less(wrist, elbow));
        let (root, tip) = (plus(wrist, way, -BACK), plus(wrist, way, LONG * smooth(blade.out)));
        blade.path.push_back((root, tip, time));
        while blade.path.front().is_some_and(|old| time - old.2 > TRAILS) {
            blade.path.pop_front();
        }
        self.warm[n] = self.warm[n].max(0.75);
        // It sheds sparks, the more the faster it goes.
        let fast = self.blades[n].path.iter().rev().nth(1).map_or(0., |old| long(less(tip, old.1)) / seconds.max(0.004));
        let often = 0.10 + (fast / (30. * M)).min(1.) * 0.9;
        if self.roll() < often {
            let share = 0.25 + 0.75 * self.roll();
            let at = between(root, tip, share);
            self.sparks(at, Some(way), 1.1, 1, 3. * M + 0.2 * fast, 3.5);
        }
        if before > 0.5 && self.blades[n].out <= 0.5 && time >= self.blades[n].until && n == 0 {
            self.sounds(sound::ENDS, 0.5);
        }
    }

    /// The shield is over: it breaks to pieces.
    fn breaks(&mut self) {
        let middle = plus(self.hero, [0., 0., 1.], M);
        for n in 0..34 {
            let way = any_way(&mut self.dice);
            let (fast, lasts, size) = ((3. + 5. * self.roll()) * M, 0.5 + 0.5 * self.roll(), 10. + 14. * self.roll());
            let (turned, turns) = (TAU * self.roll(), 12. * (self.roll() - 0.5));
            self.add(Bit { cell: SHARD, at: plus(middle, way, ROUND), speed: times(way, fast), falls: 7. * M, slows: 1., lasts, size: [size, 0.4 * size], roll: turned, turns, bright: 0.9, deep: n % 3 == 0, ..BLANK });
        }
        self.add(Bit { cell: DOME, at: middle, lasts: 0.3, size: [ROUND, 1.5 * ROUND], bright: 0.7, ..BLANK });
        self.zaps(middle, 9, 2. * M, 0.2, 0.5);
        self.sounds(sound::ENDS, 0.8);
    }

    // ---- how it looks

    fn tone(&self, deep: bool, bright: f32) -> [f32; 4] {
        let [r, g, b] = self.colours[usize::from(deep)];
        [r, g, b, bright.clamp(0., 1.)]
    }

    fn bit(&self, camera: &Camera, bit: &Bit) -> Option<Flat> {
        if bit.waits > 0. {
            return None;
        }
        let share = (bit.age / bit.lasts).clamp(0., 1.);
        // What bursts is large at once; what flows together goes the faster the nearer it is.
        let grown = if bit.slow { share.powf(if bit.size[1] < bit.size[0] { 1.3 } else { 0.35 }) } else { 1. - (1. - share).powi(3) };
        let size = bit.size[0] + (bit.size[1] - bit.size[0]) * grown;
        let there = if bit.slow { (share * 5.).min(1.) * ((1. - share) * 7.).min(1.) } else { ((bit.age + 0.012) * 45.).min(1.) * (1. - share * share).powf(1.1) };
        let at = if bit.with { plus(self.hero, bit.at, 1.) } else { bit.at };
        let colour = self.tone(bit.deep, bit.bright * there);
        if colour[3] < 0.006 {
            return None;
        }
        let soft = (0.45 * size).clamp(8., 220.);
        let tint: Vector = [colour[0], colour[1], colour[2]];
        match bit.stands {
            Stands::Faces => lit(camera, at, size, bit.roll, bit.cell, SHEET, colour, self.adds, soft),
            Stands::Ground => laid(camera, at, size, bit.roll, bit.cell, SHEET, colour, self.adds),
            Stands::Flies => {
                let fast = long(bit.speed);
                let back = plus(at, one(bit.speed), -(5. * size + 0.045 * fast).min(4. * M));
                patch(camera, sides(camera, back, at, [size; 2])?, lying(sprites::cell(bit.cell)), SHEET, tint, [colour[3]; 4], 1., 12.)
            }
            Stands::Zap(to) => {
                // It jumps some twenty times a second.
                let jumps = ((self.time * 24.).floor() * 0.618 + bit.roll).fract();
                let there = colour[3] * (0.45 + 0.55 * jumps);
                let [near, far] = [0.45 * size, size];
                patch(camera, sides(camera, at, plus(at, to, 0.75 + 0.35 * jumps), [near, far])?, runs(ARCS, jumps * 7.3, 0.9), SHEET, tint, [there, there, 0.15 * there, 0.15 * there], 1., 14.)
            }
            // Something upright, turned to the camera: as high as said, and so wide.
            Stands::Plane(up, across) if across == [0.; 3] => {
                let (high, wide) = (bit.size[0], bit.size[1] * (1.25 - 0.9 * share));
                let (low, top) = (plus(at, up, -0.5 * high), plus(at, up, 0.5 * high * (0.3 + 0.7 * (share * 5.).min(1.))));
                patch(camera, sides(camera, low, top, [wide, 0.55 * wide])?, runs(bit.cell, -5. * self.time, 1.), SHEET, tint, [colour[3], colour[3], 0., 0.], self.adds, 40.)
            }
            Stands::Plane(on, across) => {
                let corner = |x: f32, y: f32| plus(plus(at, on, x * size), across, y * size);
                patch(camera, [corner(-1., -1.), corner(-1., 1.), corner(1., -1.), corner(1., 1.)], lying(sprites::cell(bit.cell)), SHEET, tint, [colour[3]; 4], self.adds, 20.)
            }
        }
    }

    /// Light along a line: the picture runs from its beginning to its end, one turn every `turn`.
    #[allow(clippy::too_many_arguments)]
    fn stream(&self, camera: &Camera, out: &mut Vec<Flat>, (from, to): (Vector, Vector), wide: [f32; 2], which: u8, turn: f32, fast: f32, deep: bool, bright: f32) {
        let far = long(less(to, from));
        let many = (far / turn).ceil().clamp(1., 24.) as usize;
        let colour = self.tone(deep, bright);
        for n in 0..many {
            let (a, b) = (n as f32 / many as f32, (n + 1) as f32 / many as f32);
            let half = |share: f32| wide[0] + (wide[1] - wide[0]) * share;
            let Some(places) = sides(camera, between(from, to, a), between(from, to, b), [half(a), half(b)]) else { continue };
            // Both halves of the picture are the same, so it can go on and on.
            out.extend(patch(camera, places, runs(which, -fast * self.time + n as f32 * 0.37, (far / many as f32 / turn).min(1.)), SHEET, [colour[0], colour[1], colour[2]], [colour[3]; 4], self.adds, 14.).map(Flat::over));
        }
    }

    fn blade(&self, camera: &Camera, n: usize, out: &mut Vec<Flat>) {
        let blade = &self.blades[n];
        let Some(&(root, tip, _)) = blade.path.back() else { return };
        // Where it was, as a sheet of light between those places, made smooth.
        let path: Vec<(Vector, Vector, f32)> = blade.path.iter().copied().collect();
        let fast = path.first().map_or(0., |old| long(less(tip, old.1)) / (self.time - old.2).max(0.02));
        let swings = ((fast - 3.5 * M) / (9. * M)).clamp(0., 1.);
        if swings > 0. && path.len() > 2 {
            const FINE: usize = 3;
            let at = |n: isize| path[n.clamp(0, path.len() as isize - 1) as usize];
            let curve = |a: Vector, b: Vector, c: Vector, d: Vector, t: f32| -> Vector {
                std::array::from_fn(|k| 0.5 * (2. * b[k] + (c[k] - a[k]) * t + (2. * a[k] - 5. * b[k] + 4. * c[k] - d[k]) * t * t + (3. * b[k] - a[k] - 3. * c[k] + d[k]) * t * t * t))
            };
            let mut line = Vec::new();
            for n in 0..path.len() as isize - 1 {
                let (a, b, c, d) = (at(n - 1), at(n), at(n + 1), at(n + 2));
                for k in 0..FINE {
                    let t = k as f32 / FINE as f32;
                    line.push((curve(a.0, b.0, c.0, d.0, t), curve(a.1, b.1, c.1, d.1, t), b.2 + (c.2 - b.2) * t));
                }
            }
            line.push((root, tip, self.time));
            let [left, top, right, bottom] = sprites::cell(SWING);
            let old = |then: f32| ((self.time - then) / TRAILS).clamp(0., 1.);
            for (deep, bright, inner) in [(true, 0.9, 0.0), (false, 1., 0.25)] {
                let colour = self.tone(deep, bright * swings);
                for two in line.windows(2) {
                    let (one, two) = (&two[0], &two[1]);
                    let (u0, u1) = (right - (right - left) * old(one.2), right - (right - left) * old(two.2));
                    let corners = [[u0, top], [u0, bottom], [u1, top], [u1, bottom]];
                    let from = |place: &(Vector, Vector, f32)| between(place.0, place.1, inner);
                    out.extend(patch(camera, [one.1, from(one), two.1, from(two)], corners, SHEET, [colour[0], colour[1], colour[2]], [colour[3]; 4], self.adds, 10.).map(Flat::over));
                }
            }
        }
        let flicker = 1. + 0.05 * (self.time * 47.).sin() + 0.04 * (self.time * 31. + n as f32).sin();
        let [r, g, b, _] = self.tone(false, 1.);
        let deep = self.tone(true, 1.);
        let way = one(less(tip, root));
        let there = (blade.out * 3.).min(1.);
        for (wide, colour, thick, turned) in [(1.75 * WIDE * flicker, [deep[0], deep[1], deep[2]], 0.55 * there, true), (WIDE, [r, g, b], there, false)] {
            if let Some(places) = sides(camera, root, tip, [wide; 2]) {
                out.extend(patch(camera, places, sprites::turned(sprites::cell(BLADE), turned), SHEET, colour, [thick; 4], if turned { 1. } else { 0.55 }, 8.).map(Flat::over));
            }
        }
        // Lightning winds around it, another one all the time.
        let jumps = (self.time * 22.).floor();
        self.stream(camera, out, (root, plus(tip, way, -0.12 * M)), [0.17 * M, 0.10 * M], ARCS, 1.1 * M, 0., false, 0.75 * there * (0.5 + 0.5 * ((jumps * 0.618).fract())));
        let hilt = plus(root, way, BACK + 6.);
        out.extend(lit(camera, hilt, 0.62 * M * flicker, self.time * 1.3, STAR, SHEET, self.tone(false, 0.7 * there), 1., 8.).map(Flat::over));
        out.extend(lit(camera, tip, 0.30 * M * flicker, 0., GLOW, SHEET, self.tone(false, 0.6 * there), 1., 8.).map(Flat::over));
        out.extend(lit(camera, between(root, tip, 0.5), 1.25 * M, 0., GLOW, SHEET, self.tone(true, 0.30 * there), 1., 60.));
    }

    fn list(&self, camera: &Camera) -> Vec<Flat> {
        let mut out: Vec<Flat> = Vec::new();
        // What lies on the ground first, then what stands behind, then what the hero holds.
        let lies = |bit: &&Bit| bit.stands == Stands::Ground;
        out.extend(self.bits.iter().filter(lies).filter_map(|bit| self.bit(camera, bit)));
        if self.blades.iter().any(|blade| blade.out > 0.) {
            let bright = self.blades.iter().map(|blade| blade.out).sum::<f32>();
            out.extend(laid(camera, plus(self.hero, [0., 0., 1.], 5.), 2.3 * M, 0., GLOW, SHEET, self.tone(false, 0.32 * bright), 1.));
        }
        self.bubble(camera, &mut out);
        self.mends(camera, &mut out);
        out.extend(self.bits.iter().filter(|bit| !lies(bit)).filter_map(|bit| self.bit(camera, bit)));
        self.shines(camera, &mut out);
        for shot in &self.shots {
            self.comet(camera, shot, &mut out);
        }
        for now in &self.moves {
            self.held(camera, now, &mut out);
        }
        for n in 0..2 {
            self.blade(camera, n, &mut out);
            let warm = self.warm[n];
            if warm > 0.02 {
                let hand = plus(self.arms[n][1], one(less(self.arms[n][1], self.arms[n][0])), 7.);
                let beats = 1. + 0.12 * (self.time * 23. + 2. * n as f32).sin();
                out.extend(lit(camera, hand, 0.42 * M * beats, 0., GLOW, SHEET, self.tone(true, 0.55 * warm), 1., 10.).map(Flat::over));
                out.extend(lit(camera, hand, 0.17 * M * beats, self.time * 6., PLASMA, SHEET, self.tone(false, 0.85 * warm), 0.7, 6.).map(Flat::over));
            }
        }
        out
    }

    /// What the hero has in its hands: a ball of light, the beam, the star over its head.
    fn held(&self, camera: &Camera, now: &Move, out: &mut Vec<Flat>) {
        let first = now.lands[0];
        let beats = 1. + 0.06 * (self.time * 41.).sin();
        match now.kind {
            Kind::Blast if now.begun < 2 => {
                let much = smooth(now.age / first.max(0.1) * 1.4);
                self.orb(camera, plus(self.hand(0), now.way, 10.), 0.42 * M * much * beats, much, out);
            }
            Kind::Beam => {
                let ends = first + now.seconds;
                let middle = plus(between(self.hand(0), self.hand(1), 0.5), now.way, 12.);
                if now.age < first {
                    let much = smooth(now.age / first);
                    self.orb(camera, middle, 0.5 * M * much * beats, much, out);
                    (0..2).for_each(|n| self.stream(camera, out, (self.hand(n), middle), [0.18 * M; 2], ARCS, 0.9 * M, 1.3, false, much));
                } else if now.age < ends + 0.18 {
                    // It bursts out, stands, and thins out at its end.
                    let opens = ((now.age - first) / 0.09).min(1.);
                    let shuts = ((ends + 0.18 - now.age) / 0.18).min(1.);
                    let thick = opens * shuts * (1. + 0.10 * (self.time * 53.).sin() + 0.35 * (1. - ((now.age - first) / 0.25).min(1.)));
                    let to = between(middle, now.to, opens);
                    self.stream(camera, out, (middle, to), [1.00 * M * thick, 1.25 * M * thick], BEAM, 6.5 * M, 3.2, true, 0.6 * shuts);
                    self.stream(camera, out, (middle, to), [0.55 * M * thick, 0.72 * M * thick], BEAM, 4.4 * M, 5.5, false, shuts);
                    let jumps = (self.time * 26.).floor() * 0.31;
                    self.stream(camera, out, (middle, to), [0.55 * M, 0.85 * M], ARCS, 2.8 * M, 2.2, false, 0.85 * shuts);
                    self.stream(camera, out, (middle, plus(to, [0., 0., 1.], 8. * (jumps).sin())), [0.95 * M, 1.30 * M], ARCS, 4.3 * M, -3.1, true, 0.7 * shuts);
                    self.orb(camera, middle, 0.44 * M * beats * shuts, shuts, out);
                    self.orb(camera, to, 0.55 * M * beats * shuts, shuts, out);
                    out.extend(lit(camera, to, 2.6 * M * beats, 0., GLOW, SHEET, self.tone(false, 0.75 * shuts), 1., 120.));
                }
            }
            Kind::Nova if now.age < first => {
                let much = (now.age / first).clamp(0., 1.);
                let size = (0.18 + 1.15 * much.powf(1.4)) * M;
                let ball = self.ball();
                self.orb(camera, ball, size * beats, (much * 6.).min(1.), out);
                out.extend(lit(camera, ball, 3.6 * size, 0., GLOW, SHEET, self.tone(true, 0.5 * much), 1., 150.));
                out.extend(lit(camera, ball, 2.1 * size * beats, 0.4 * self.time, BURST, SHEET, self.tone(false, 0.55 * much), 1., 60.));
                (0..2).for_each(|n| self.stream(camera, out, (self.hand(n), ball), [0.16 * M, 0.40 * M * much], ARCS, 1.3 * M, 2.4, false, (much * 4.).min(1.)));
                // Light comes up out of the ground around the hero.
                for n in 0..9 {
                    let own = (n as f32 * 0.618).fract();
                    let up = (self.time * (0.8 + 0.5 * own) + own).fract();
                    let turn = n as f32 * TAU / 9. + self.time * 0.9;
                    let from = plus(self.hero, [turn.cos(), turn.sin(), 0.], (2.3 + 1.2 * own) * M * (1. - 0.45 * up));
                    let (low, high) = (plus(from, [0., 0., 1.], 3.2 * M * up), plus(from, [0., 0., 1.], (3.2 * up + 1.3) * M));
                    if let Some(places) = sides(camera, low, high, [7.; 2]) {
                        let colour = self.tone(n % 2 == 0, 0.9 * much.sqrt() * (up * PI).sin());
                        out.extend(patch(camera, places, lying(sprites::cell(STREAK)), SHEET, [colour[0], colour[1], colour[2]], [colour[3]; 4], 1., 12.));
                    }
                }
            }
            _ => {}
        }
    }

    /// A ball of energy: two skins that turn against each other, a glow and a hot middle.
    fn orb(&self, camera: &Camera, at: Vector, size: f32, there: f32, out: &mut Vec<Flat>) {
        if size < 2. {
            return;
        }
        out.extend(lit(camera, at, 2.6 * size, 0., GLOW, SHEET, self.tone(true, 0.50 * there), 1., size).map(Flat::over));
        out.extend(lit(camera, at, 1.05 * size, self.time * 2.6, PLASMA, SHEET, self.tone(true, 0.90 * there), 0.05, 0.4 * size).map(Flat::over));
        out.extend(lit(camera, at, 0.80 * size, -self.time * 3.9, PLASMA_TOO, SHEET, self.tone(false, 0.50 * there), 0.25, 0.4 * size).map(Flat::over));
        out.extend(lit(camera, at, 1.9 * size, self.time * 0.9, STAR, SHEET, self.tone(false, 0.60 * there), 1., size).map(Flat::over));
        // It can hardly be held: lightning licks out of it.
        for n in 0..4 {
            let jumps = (self.time * 17. + n as f32 * 0.37).floor() + n as f32 * 31.;
            let turn = jumps * 2.399;
            let up = 1.6 * (jumps * 0.618).fract() - 0.6;
            let way = one([turn.cos(), turn.sin(), up]);
            if let Some(places) = sides(camera, plus(at, way, 0.45 * size), plus(at, way, 1.75 * size), [0.12 * size, 0.42 * size]) {
                let [r, g, b, a] = self.tone(n % 2 == 1, 0.95 * there);
                out.extend(patch(camera, places, runs(ARCS, jumps * 0.37, 0.8), SHEET, [r, g, b], [a, a, 0.2 * a, 0.2 * a], 1., 12.).map(Flat::over));
            }
        }
    }

    /// The blast on its way: a ball with a tail, and three threads that wind around it.
    fn comet(&self, camera: &Camera, shot: &Shot, out: &mut Vec<Flat>) {
        let at = between(shot.from, shot.to, (shot.age / shot.takes).min(1.));
        let way = one(less(shot.to, shot.from));
        let far = long(less(at, shot.from)).min(6.5 * M);
        let tail = plus(at, way, -far);
        self.stream(camera, out, (tail, at), [0.04 * M, 0.62 * M], BEAM, 4. * M, 4., true, 0.8);
        self.stream(camera, out, (plus(at, way, -0.7 * far), at), [0.02 * M, 0.34 * M], BEAM, 2.5 * M, 6., false, 1.);
        let (side, up) = aside(way);
        for k in 0..3 {
            let place = |back: f32| {
                let turn = back / (1.15 * M) * 2.2 + self.time * 21. + k as f32 * TAU / 3.;
                let wide = 0.42 * M * (0.35 + 0.65 * (1. - back / far.max(1.)));
                plus(plus(plus(at, way, -back), side, turn.cos() * wide), up, turn.sin() * wide)
            };
            const PARTS: usize = 9;
            for n in 0..PARTS {
                let (a, b) = (far * n as f32 / PARTS as f32, far * (n + 1) as f32 / PARTS as f32);
                let colour = self.tone(k == 1, 1.);
                let fades = |back: f32| colour[3] * (1. - back / far.max(1.));
                if let Some(places) = sides(camera, place(b), place(a), [5.; 2]) {
                    let [left, top, right, bottom] = sprites::cell(STREAK);
                    let middle = (left + right) / 2.;
                    let part = lying([middle, top, middle + 0.1 * (right - left), bottom]);
                    out.extend(patch(camera, places, part, SHEET, [colour[0], colour[1], colour[2]], [fades(b), fades(b), fades(a), fades(a)], 1., 10.));
                }
            }
        }
        self.orb(camera, at, 0.55 * M * (1. + 0.08 * (self.time * 60.).sin()), 1., out);
        out.extend(lit(camera, at, 2.6 * M, 0., GLOW, SHEET, self.tone(false, 0.6), 1., 100.));
        out.extend(laid(camera, [at[0], at[1], at[2] - 1.1 * M], 3. * M, 0., GLOW, SHEET, self.tone(false, 0.6), 1.));
    }

    /// What heals: two bands of light that wind up around the hero, and a soft light on the ground under it.
    fn mends(&self, camera: &Camera, out: &mut Vec<Flat>) {
        let Some((age, lasts)) = self.heals else { return };
        let there = smooth(age / 0.35) * smooth((lasts - age) / 0.8);
        let beats = 0.72 + 0.28 * (-3. * age.fract()).exp();
        out.extend(laid(camera, plus(self.hero, [0., 0., 1.], 6.), 1.7 * M, 0.5 * self.time, VEINS, SHEET, self.tone(false, 0.45 * there * beats), 1.));
        out.extend(laid(camera, plus(self.hero, [0., 0., 1.], 5.), 2.2 * M, 0., GLOW, SHEET, self.tone(true, 0.5 * there * beats), 1.));
        const PARTS: usize = 40;
        const HIGH: f32 = 2.15 * M;
        for band in 0..2 {
            // From the ground up at first, then it goes on turning.
            let grown = smooth(age / 0.7);
            let place = |share: f32| {
                let turn = band as f32 * PI + 3.4 * PI * share - 3.1 * self.time;
                let round = (0.80 - 0.28 * share) * M;
                plus(self.hero, [round * turn.cos(), round * turn.sin(), 10. + HIGH * share], 1.)
            };
            // Its two edges there: the same for the part before and the one after, so that there is no seam.
            let edge = |share: f32| {
                let near = 0.3 / PARTS as f32;
                sides(camera, place(share - near), place(share + near), [24. - 11. * share; 2]).map(|all| [between(all[0], all[2], 0.5), between(all[1], all[3], 0.5)])
            };
            for n in 0..PARTS {
                let (a, b) = (n as f32 / PARTS as f32, (n + 1) as f32 / PARTS as f32);
                if a >= grown {
                    break;
                }
                let (Some(from), Some(to)) = (edge(a), edge(b)) else { continue };
                let places = [from[0], from[1], to[0], to[1]];
                // Light runs up along it, and it is thin where it begins and ends.
                let thick = |share: f32| there * (share * PI).sin().max(0.).powf(0.6) * (0.75 + 0.25 * (TAU * (1.6 * share - 1.4 * self.time)).sin());
                let colour = self.tone(band == 1, 1.);
                let (first, then) = (thick(a) * colour[3], thick(b) * colour[3]);
                out.extend(patch(camera, places, runs(BEAM, 1.5 * a - 0.9 * self.time, 1.5 / PARTS as f32), SHEET, [colour[0], colour[1], colour[2]], [first, first, then, then], 1., 14.));
            }
        }
    }

    /// The shield: a ball of hexagons around the hero, and plates of hard light that go around it.
    fn bubble(&self, camera: &Camera, out: &mut Vec<Flat>) {
        let Some((age, lasts)) = self.shield else { return };
        let opens = smooth(age / 0.34) * (1. + 0.16 * (-(age - 0.34).max(0.) * 6.).exp() * (age * 22.).sin());
        // It blinks before it is over.
        let left = lasts - age;
        let there = (left / 0.12).clamp(0., 1.) * if left < 1.4 { 0.62 + 0.38 * (left * 19.).sin() } else { 1. };
        let flash = (-age * 3.4).exp();
        // It comes out of the fist, and grows down around the hero.
        let middle = plus(self.hero, between(self.fist, [0., 0., 0.98 * M], (1.15 * opens).min(1.)), 1.);
        let size = ROUND * opens / 0.93;
        let pulse = 0.88 + 0.12 * (self.time * 2.6).sin();
        // The far half behind the hero, the near one before it.
        out.extend(lit(camera, plus(middle, camera.ahead, 0.55 * ROUND), 1.04 * size, 0.12 * self.time, DOME, SHEET, self.tone(true, (0.40 + 0.5 * flash) * there * pulse), self.adds, 60.));
        out.extend(lit(camera, middle, 1.35 * size, 0., GLOW, SHEET, self.tone(false, (0.22 + 0.7 * flash) * there), 1., 90.));
        out.extend(lit(camera, plus(middle, camera.ahead, -0.55 * ROUND), 0.94 * size, -0.08 * self.time, DOME, SHEET, self.tone(false, (0.46 + 0.5 * flash) * there * pulse), self.adds, 60.).map(Flat::over));
        out.extend(laid(camera, plus(self.hero, [0., 0., 1.], 7.), 1.30 * size, 0.3 * self.time, SHOCK, SHEET, self.tone(false, 0.75 * there * pulse), self.adds));
        for n in 0..7 {
            let turn = self.time * 1.7 + n as f32 * TAU / 7.;
            let sways = (self.time * 1.9 + n as f32 * 1.3).sin();
            let place = |turn: f32| plus(middle, [turn.cos() * 1.12 * ROUND, turn.sin() * 1.12 * ROUND, 0.26 * M * sways], opens);
            out.extend(lit(camera, place(turn), 17., 0.25 * sways + PI * 0.03, SHARD, SHEET, self.tone(n % 2 == 1, 0.95 * there), 0.6, 12.).map(Flat::over));
            for k in 0..5 {
                let (a, b) = (turn - 0.09 * k as f32, turn - 0.09 * (k + 1) as f32);
                if let Some(places) = sides(camera, place(b), place(a), [5.; 2]) {
                    let colour = self.tone(n % 2 == 1, 0.6 * there);
                    let [left, top, right, bottom] = sprites::cell(STREAK);
                    let at = (left + right) / 2.;
                    let thick = |k: usize| colour[3] * (1. - k as f32 / 5.);
                    out.extend(patch(camera, places, lying([at, top, at + 0.02, bottom]), SHEET, [colour[0], colour[1], colour[2]], [thick(k + 1), thick(k + 1), thick(k), thick(k)], 1., 10.));
                }
            }
        }
    }
}

// ---- once a picture

pub fn shown_tick(seconds: f32, hero: Option<Vector>, camera: &Camera) {
    energy_art::begin();
    let said = SAID.lock().map(|mut said| std::mem::take(&mut *said)).unwrap_or_default();
    let Ok(mut all) = ENERGY.lock() else { return };
    let worn = wearers();
    if all.is_empty() && said.is_empty() && worn.is_empty() {
        return;
    }
    let seconds = seconds.min(0.1);
    for who in &worn {
        if !all.iter().any(|there| there.0 == *who) {
            all.push((*who, Energy { own: *who == 0, of: lantern::OWN, ..Energy::new() }));
        }
    }
    all.iter_mut().for_each(|(who, energy)| energy.worn = worn.contains(who));
    for (who, looks, one) in &said {
        note(*who, one);
        if !all.iter().any(|there| there.0 == *who) {
            all.push((*who, Energy { own: *who == 0, ..Energy::new() }));
        }
        // Until its body is found: that way.
        if let (Some(there), Some(looks)) = (all.iter_mut().find(|there| there.0 == *who), looks) {
            there.1.ahead = [looks.cos(), looks.sin(), 0.];
        }
    }
    WANTED.fetch_max(inside::now() + 2000, Relaxed);
    let crew = if all.iter().any(|one| one.0 != 0) { peers::crew() } else { Vec::new() };
    for (who, energy) in all.iter_mut() {
        let mine: Vec<Said> = said.iter().filter(|one| one.0 == *who).map(|one| one.2.clone()).collect();
        let seen = known(*who);
        let turned = energy.ahead[1].atan2(energy.ahead[0]);
        let (place, picked) = if *who == 0 { (hero.or_else(ways::place), tint::colour()) } else {
            let Some(friend) = crew.iter().find(|friend| friend.who == *who && friend.place.is_none()) else {
                // It is gone, or on another map.
                sound::ends(energy.hums);
                energy.gone = true;
                continue;
            };
            // Said ten times a second only: it glides there.
            let glides = if long(less(friend.at, energy.hero)) > 30. * M { friend.at } else { between(energy.hero, friend.at, 1. - (-14. * seconds).exp()) };
            (Some(seen.map_or(glides, |seen| seen.place)), tint::colour_of(*who))
        };
        energy.ear = (camera.at, camera.right);
        // In the hero's own place as it is now: what the game said is a picture old.
        energy.ring = seen.filter(|_| energy.worn).and_then(|seen| Some((seen.finger?, seen.arms?[0][1], seen.place))).map(|((size, [at, way, top]), wrist, there)| {
            (size, [plus(plus(place.unwrap_or(there), wrist, 1.), at, 1.), way, top])
        });
        energy.step(seconds, place, camera, mine, seen.and_then(|seen| seen.arms), seen.map_or(turned, |seen| seen.looks), picked);
    }
    all.retain(|(_, energy)| !energy.gone && !energy.is_empty());
}

fn note(who: u64, said: &Said) {
    static LINES: AtomicU64 = AtomicU64::new(0);
    if LINES.fetch_add(1, Relaxed) < 160 {
        let (whose, arms) = (if who == 0 { String::new() } else { format!("player {who}: ") }, if known(who).is_some_and(|seen| seen.arms.is_some()) { "as the game has them" } else { "guessed" });
        graphics::note(&match said {
            Said::Begins { kind, lands, aim, seconds } => format!("energy: {whose}{kind:?} begins, lands {lands:.2?}, aims at {aim:.0?}, {seconds:.1} s, arms {arms}, pictures {}, colour {:.2?}", energy_art::file().is_some(), if who == 0 { tint::colour() } else { tint::colour_of(who) }),
            Said::Lands { kind, part, hits } => format!("energy: {whose}{kind:?} {part} hits {}", hits.len()),
        });
    }
}

/// Whose ring there is to see. Nobody has one as a boss, and nobody sees a hand in a car.
fn wearers() -> Vec<u64> {
    let mut worn = tint::lanterns();
    if crate::form::now().is_some() || crate::scene::rides() {
        worn.retain(|who| *who != 0);
    }
    if worn.iter().any(|who| *who != 0) {
        let crew = peers::crew();
        worn.retain(|who| *who == 0 || crew.iter().any(|friend| friend.who == *who && friend.place.is_none()));
    }
    worn
}

/// Whether there is anything to draw.
pub fn any() -> bool {
    ENERGY.lock().is_ok_and(|all| !all.is_empty())
}

pub fn flats(camera: &Camera) -> Vec<Flat> {
    if energy_art::file().is_none() {
        return Vec::new();
    }
    ENERGY.lock().map(|all| all.iter().flat_map(|one| one.1.list(camera)).collect()).unwrap_or_default()
}

/// What is solid and made of light: its corners, and what the shader wants to know about all of it: the time, and how much of it only
/// adds light.
pub fn solids(camera: &Camera) -> (Vec<sprites::Corner>, [f32; 2]) {
    let Ok(all) = ENERGY.lock() else { return Default::default() };
    let corners = all.iter().flat_map(|one| one.1.solids(camera)).collect();
    (corners, all.iter().find(|one| one.1.worn || !one.1.made.is_empty()).map_or([0.; 2], |one| [one.1.time, one.1.adds]))
}

#[cfg(test)]
#[path = "energy_tests.rs"]
mod tests;
