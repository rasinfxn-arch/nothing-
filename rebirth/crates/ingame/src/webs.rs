//! Webs: a line that shoots out from under a wrist, holds on to something far up, gives and hums under the weight, and whips away when the
//! hand lets go. The own hero's come from `swing`, those of the other players from their servers, and each is drawn from the real hand of
//! whoever holds it, in every game that sees them.
//!
//! As with the boards (`board`): the picture is older than what the game knows when it is drawn, so the last few moments are kept, each with
//! where the camera was then.
use crate::inside::{self, read, CAMERA, CONTROLLER, PLACE, WAY_NOW};
use crate::shade::Camera;
use crate::sprites::Corner;
use crate::{board, charge, energy, peers, sound, things};
use serde_json::Value;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::Mutex;

type Vector = [f32; 3];
/// Where a web leaves a hand: under the wrist, and through the palm; and 10 from the first, to where the thumb is.
type Hand = [Vector; 3];

/// So long a line is on its way, and so long one is still seen after the hand let go.
const FLIES: f32 = 0.13;
const GOES: f32 = 0.85;
/// A clip is seen so long after it was asked for: until then the hand isn't up.
const OWN: f32 = 0.09;
const THEIRS: f32 = 0.05;
/// So far under the wrist's bone the skin is, and the palm in front of its own.
const UNDER: f32 = 2.7;
const PALM: f32 = 2.4;
const PARTS: usize = 44;
const MOMENTS: usize = 8;
/// How long the forearm of DCUO's usual body is (`rest` in `tools/surf.py`).
const FOREARM: f32 = 32.28;
/// Of an arm, the right one first: the wrist, the first bone of the middle finger, and of those beside it.
const BONES: [[&str; 4]; 2] = [["RIGHTWRIST", "RIGHTHANDMIDDLE1", "RIGHTHANDINDEX1", "RIGHTHANDPINKY1"], ["LEFTWRIST", "LEFTHANDMIDDLE1", "LEFTHANDINDEX1", "LEFTHANDPINKY1"]];

struct Web {
    who: u64,
    /// Its number among all of them here, and the one its own server gave it.
    number: u32,
    theirs: u32,
    /// 0: the right hand.
    hand: usize,
    top: Vector,
    wall: bool,
    hangs: bool,
    what: What,
    born: f32,
    /// Where the hand was last, when, and how fast it goes.
    last: Option<(Hand, f32)>,
    speed: Vector,
    /// When it was let go.
    free: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Web,
    /// The rope of a grappling hook: of steel, and as straight as one.
    Rope,
    /// No line at all: a tool in the right hand (`held`).
    Tool,
}

/// How large the grappling hook is in a hand, where that holds it, and where the rope comes out (`grapple` in `tools/models_list.py`).
pub const TOOL: f32 = 0.66;
const GRIP: Vector = [-28., 0., 19.];
const MUZZLE: f32 = 52.;

/// Somebody with a web: the body, the piece of it that has bones, and when that was looked for.
struct Body {
    who: u64,
    body: usize,
    piece: Option<(usize, usize)>,
    since: u64,
}

/// Where the camera was, and where the hand of each web.
type Moment = (Vector, Vec<(u32, Hand)>);

static WEBS: Mutex<Vec<Web>> = Mutex::new(Vec::new());
static BODIES: Mutex<(Vec<Body>, Option<[[u32; 4]; 2]>)> = Mutex::new((Vec::new(), None));
static MOMENTS_: Mutex<VecDeque<Moment>> = Mutex::new(VecDeque::new());
/// The camera; and of each web the body it is on, with its hand from there: for looking once more when the picture is drawn.
static LIVE: Mutex<(usize, Vec<(u32, usize, Hand)>)> = Mutex::new((0, Vec::new()));

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn long(a: Vector) -> f32 {
    dot(a, a).sqrt()
}

fn unit(a: Vector) -> Vector {
    let long = long(a).max(1e-4);
    a.map(|part| part / long)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// ---- what comes and goes

fn adds(webs: &mut Vec<Web>, who: u64, theirs: u32, hand: u8, top: Vector, wall: bool, hangs: bool) {
    static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    frees(webs, who);
    let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    webs.push(Web { who, number, theirs, hand: usize::from(hand == 1), top, wall, hangs, what: if hand == 2 { What::Rope } else { What::Web }, born: charge::clock() + if who == 0 { OWN } else { THEIRS }, last: None, speed: [0.; 3], free: None });
    // A friend's is heard from where that one is.
    let loud = if who == 0 { 0.55 } else { peers::place_of(who).zip(crate::ways::place()).map_or(0., |(at, here)| 0.5 * (1. - long(plus(at, here, -1.)) / 7000.).max(0.)) };
    if loud > 0.02 && !cfg!(test) && (hand != 2 || who != 0) {
        sound::plays(if hand == 2 { sound::CHAINS } else { sound::WEB }, loud, if who == 0 { [0.25, -0.25][usize::from(hand.min(1))] } else { 0. });
    }
}

fn frees(webs: &mut [Web], who: u64) {
    for web in webs.iter_mut().filter(|web| web.who == who && web.free.is_none() && web.what != What::Tool) {
        web.free = Some(charge::clock());
    }
}

/// Who has a grappling hook in the hand now.
pub fn holders(all: &[u64]) {
    let Ok(mut webs) = WEBS.lock() else { return };
    webs.retain(|web| web.what != What::Tool || all.contains(&web.who));
    for who in all {
        if !webs.iter().any(|web| web.what == What::Tool && web.who == *who) {
            webs.push(Web { who: *who, number: u32::MAX - *who as u32, theirs: u32::MAX, hand: 0, top: [0.; 3], wall: false, hangs: false, what: What::Tool, born: 0., last: None, speed: [0.; 3], free: None });
        }
    }
}

/// Where those are, for a picture from there: their own zero, and the ways they lie.
pub fn held(camera: &Camera) -> Vec<(Vector, [Vector; 3])> {
    let Ok(webs) = WEBS.lock() else { return Vec::new() };
    if !webs.iter().any(|web| web.what == What::Tool) {
        return Vec::new();
    }
    let hands = hands(camera);
    webs.iter().filter(|web| web.what == What::Tool).filter_map(|web| {
        let hand = hands.iter().find(|one| one.0 == web.number)?.1;
        let ahead = unit(plus(hand[1], hand[0], -1.));
        let thumb = plus(hand[2], hand[0], -1.);
        let up = unit(plus(thumb, ahead, -dot(thumb, ahead)));
        let axes = [ahead, cross(up, ahead), up];
        let at = (0..3).fold(hand[1], |at, n| plus(at, axes[n], -GRIP[n] * TOOL));
        Some((at, axes))
    }).collect()
}

/// A web out of that hand (0: the right one; 2: the rope of a grappling hook, from the right one) to there. `who`: 0 is the player here.
pub fn shoots(who: u64, hand: u8, top: Vector, wall: bool) {
    if let Ok(mut webs) = WEBS.lock() {
        adds(&mut webs, who, 0, hand, top, wall, false);
    }
}

/// One straight up, to hang on.
pub fn hangs(who: u64, top: Vector) {
    if let Ok(mut webs) = WEBS.lock() {
        adds(&mut webs, who, 0, 1, top, false, true);
    }
}

pub fn lets_go(who: u64) {
    if let Ok(mut webs) = WEBS.lock() {
        frees(&mut webs, who);
    }
}

/// The webs of the other players on this map: whose, which number, which hand, where it holds, whether that is a wall, and whether somebody
/// hangs on it.
pub fn told(said: &Value) {
    let all: Vec<(u64, u32, u8, Vector, bool, bool)> = serde_json::from_value(said.clone()).unwrap_or_default();
    let Ok(mut webs) = WEBS.lock() else { return };
    let gone: Vec<u64> = webs.iter().filter(|web| web.who != 0 && web.free.is_none() && web.what != What::Tool && !all.iter().any(|one| one.0 == web.who && one.1 == web.theirs)).map(|web| web.who).collect();
    gone.into_iter().for_each(|who| frees(&mut webs, who));
    for (who, number, hand, top, wall, hangs) in all {
        if who != 0 && !webs.iter().any(|web| web.who == who && web.theirs == number) {
            adds(&mut webs, who, number, hand, top.map(|part| part * 100.), wall, hangs);
        }
    }
}

// ---- where the hands are, on the game's own time

/// A hand out of its four bones.
fn hand([wrist, middle, index, pinky]: [Vector; 4], side: usize) -> Option<Hand> {
    let along = plus(middle, wrist, -1.);
    if !(3. ..30.).contains(&long(along)) {
        return None;
    }
    let palm = unit(cross(plus(index, wrist, -1.), plus(pinky, wrist, -1.))).map(|part| if side == 0 { -part } else { part });
    let (along, thumb) = (unit(along), unit(plus(index, pinky, -1.)));
    let under = plus(plus(wrist, palm, UNDER), along, -1.);
    Some([under, plus(plus(middle, palm, PALM), along, -1.5), plus(under, thumb, 10.)])
}

unsafe fn hand_of(body: &Body, side: usize, bones: &[[u32; 4]; 2]) -> Option<Hand> {
    let piece = body.piece.filter(|piece| things::is_there(*piece))?;
    let mut four = [[0.; 3]; 4];
    for (at, name) in four.iter_mut().zip(bones[side]) {
        *at = things::bone(piece.1, name)?;
    }
    let place: Vector = read(body.body, PLACE);
    hand(four, side).filter(|hand| hand.iter().flatten().all(|part| part.is_finite()) && long(plus(hand[0], place, -1.)) < 900.)
}

/// How large a body is next to DCUO's usual one, by its forearm, which is always as long. That looks through all the game has: not in every picture.
pub unsafe fn size(body: usize) -> Option<f32> {
    if !energy::may_ask() {
        return None;
    }
    let [Some(elbow), Some(wrist)] = things::names(&["RIGHTELBOW", "RIGHTWRIST"])[..] else { return None };
    let found = things::pieces(body, "Skel").into_iter().find_map(|piece| {
        let arm = long(plus(things::bone(piece.1, elbow)?, things::bone(piece.1, wrist)?, -1.));
        (10. ..110.).contains(&arm).then_some(arm / FOREARM)
    });
    energy::answered();
    found
}

/// Once a picture, before anybody moves on. `own`: the player's own body.
pub unsafe fn tick(own: usize) {
    let now = charge::clock();
    let Ok(mut webs) = WEBS.lock() else { return };
    webs.retain(|web| web.free.is_none_or(|free| now - free < GOES));
    if webs.is_empty() || own == 0 || !energy::may_ask() {
        if let Ok(mut moments) = MOMENTS_.lock() {
            moments.clear();
        }
        return;
    }
    let Ok(mut known) = BODIES.lock() else { return };
    let (bodies, bones) = &mut *known;
    if bones.is_none() {
        let all = things::names(&BONES.concat());
        *bones = all.iter().copied().collect::<Option<Vec<u32>>>().map(|all| std::array::from_fn(|side| std::array::from_fn(|n| all[4 * side + n])));
        energy::answered();
    }
    let Some(bones) = *bones else { return };
    bodies.retain(|body| webs.iter().any(|web| web.who == body.who) && (body.who != 0 || body.body == own));
    let (mut hands, mut live) = (Vec::new(), Vec::new());
    for web in webs.iter_mut().filter(|web| web.free.is_none()) {
        let place = bodies.iter().position(|body| body.who == web.who);
        let lost = place.is_none_or(|n| !bodies[n].piece.is_some_and(|piece| things::is_there(piece)) && inside::now() > bodies[n].since + 800);
        if lost {
            if let Some(n) = place {
                bodies.swap_remove(n);
            }
            let taken: Vec<usize> = bodies.iter().map(|body| body.body).collect();
            let body = if web.who == 0 { Some(own) } else { peers::place_of(web.who).and_then(|at| crate::follow::body_of(own, at, &taken)).map(|body| body.1) };
            let mut new = Body { who: web.who, body: body.unwrap_or(0), piece: None, since: inside::now() };
            if let Some(body) = body {
                for piece in things::pieces(body, "Skel") {
                    new.piece = Some(piece);
                    if hand_of(&new, web.hand, &bones).is_some() {
                        break;
                    }
                    new.piece = None;
                }
                energy::answered();
            }
            bodies.push(new);
        }
        let Some(body) = bodies.iter().find(|body| body.who == web.who && body.body != 0) else { continue };
        let Some(hand) = hand_of(body, web.hand, &bones) else { continue };
        if let Some((last, at)) = web.last.filter(|last| (0.001..0.2).contains(&(now - last.1))) {
            let fast = plus(hand[1], last[1], -1.).map(|part| part / (now - at));
            web.speed = std::array::from_fn(|n| web.speed[n] + (fast[n] - web.speed[n]) * 0.25);
        }
        web.last = Some((hand, now));
        let place: Vector = read(body.body, PLACE);
        hands.push((web.number, hand));
        live.push((web.number, body.body, hand.map(|at| plus(at, place, -1.))));
    }
    let way = read::<usize>(own, WAY_NOW);
    let controller = if way == 0 { 0 } else { read::<usize>(way, CONTROLLER) };
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    if let Ok(mut now) = LIVE.lock() {
        *now = (camera, live);
    }
    if let Ok(mut moments) = MOMENTS_.lock() {
        moments.push_back((board::eye(camera), hands));
        while moments.len() > MOMENTS {
            moments.pop_front();
        }
    }
}

// ---- how they look

pub fn any() -> bool {
    WEBS.lock().is_ok_and(|webs| !webs.is_empty())
}

/// A place on a line: where, how far along it, and how much of it there is.
type Point = (Vector, f32, f32);

/// The line itself, from the hand on. None: it isn't there yet, or no more.
fn line(web: &Web, hand: Hand, now: f32) -> Option<Vec<Point>> {
    let age = now - web.born;
    if web.what == What::Tool {
        return None;
    }
    let steel = web.what == What::Rope;
    let muzzle = if steel { plus(hand[1], unit(plus(hand[1], hand[0], -1.)), MUZZLE * TOOL) } else { hand[1] };
    let (from, way) = (muzzle, plus(web.top, muzzle, -1.));
    let far = long(way);
    if age <= 0. || far < 1. {
        return None;
    }
    let along = unit(way);
    let aside = unit(cross(along, if along[2].abs() > 0.97 { [1., 0., 0.] } else { [0., 0., 1.] }));
    let up = cross(aside, along);
    let mut out = Vec::with_capacity(PARTS + 2);
    if let Some(free) = web.free {
        // The hand let go: the end whips up and falls, and the line goes out.
        let t = now - free;
        if steel {
            // It is reeled in.
            let left = (1. - t / 0.3).max(0.);
            return (left > 0.).then(|| (0..=PARTS).map(|n| { let s = n as f32 / PARTS as f32; (plus(from, way, s * left), far * left * s, 1.) }).collect());
        }
        let much = 1. - smooth(0.2, GOES, t);
        for n in 0..=PARTS {
            let s = n as f32 / PARTS as f32;
            let loose = (1. - s).powf(1.3);
            let curls = (260. * (t * 2.6).min(1.) * loose * (1. - 0.6 * s)).min(far * 0.12);
            let turns = TAU * (2.6 * s + 1.9 * t) + web.number as f32;
            let at = plus(plus(plus(from, way, s), aside, curls * turns.sin()), up, curls * turns.cos());
            // What the hand had goes on for a moment, and it is light: air holds it.
            let at = plus(at, web.speed, loose * 0.35 * (1. - (-t * 2.6).exp()));
            out.push(([at[0], at[1], at[2] - 420. * t * t * loose], far * s, much * (0.35 + 0.65 * s)));
        }
        return Some(out);
    }
    let share = (age / FLIES).min(1.);
    let reach = 1. - (1. - share) * (1. - share);
    if steel {
        // Straight, but for a little slack until it pulls.
        let slack = 0.02 * far * (1. - smooth(0., 0.2, age - FLIES));
        return Some((0..=PARTS).map(|n| { let s = n as f32 / PARTS as f32; let at = plus(from, way, s * reach); ([at[0], at[1], at[2] - slack * (PI * s).sin()], far * reach * s, 1.) }).collect());
    }
    // On its way it is a corkscrew that pulls itself straight; then it hums, and the wind bends it.
    let stuck = (age - FLIES).max(0.);
    let corkscrew = (0.014 * far).min(42.) * (1. - smooth(0., 0.16, stuck)) * (0.35 + 0.65 * share);
    let hums = (0.010 * far).min(24.) * (-stuck * 4.2).exp() * (TAU * 7.5 * stuck).sin() * if stuck > 0. { 1. } else { 0. };
    let weight = if web.hangs { 1. } else { smooth(0.02, 0.24, stuck) };
    let wind = plus(web.speed, along, -dot(web.speed, along)).map(|part| -part * 0.022);
    let wind = wind.map(|part| part * (0.022 * far / long(wind).max(0.022 * far)));
    let sags = (1. - weight) * 0.035 * far + 0.0025 * far;
    out.push((hand[0], -6., 1.));
    for n in 0..=PARTS {
        let s = n as f32 / PARTS as f32;
        let bow = (PI * s).sin();
        let turns = TAU * far * reach / 900. * s - 34. * age + web.number as f32;
        let rough = corkscrew * bow.max(0.).sqrt();
        let at = plus(plus(plus(from, way, s * reach), aside, rough * turns.cos() + hums * bow + 0.35 * hums * (3. * PI * s).sin()), up, rough * turns.sin());
        let at = plus(at, wind, bow * weight);
        out.push(([at[0], at[1], at[2] - sags * bow], far * reach * s, 1.));
    }
    Some(out)
}

/// Where it holds on a wall it is splashed on it, in some short threads.
fn splash(web: &Web, hand: Hand, now: f32) -> Vec<Vec<Point>> {
    let age = now - web.born - FLIES;
    if web.what != What::Web || !web.wall || age <= 0. {
        return Vec::new();
    }
    let much = web.free.map_or(1., |free| 1. - smooth(0.3, GOES, now - free));
    let looks = plus(web.top, hand[1], -1.);
    let looks = unit([looks[0], looks[1], 0.]);
    let (aside, up) = ([-looks[1], looks[0], 0.], [0., 0., 1.]);
    let opens = smooth(0., 0.07, age);
    (0..9).map(|n| {
        let turn = TAU * (n as f32 / 9. + 0.06 * (n as f32 * 5.3 + web.number as f32).sin());
        let wide = (46. + 34. * (n as f32 * 3.7 + web.number as f32).sin().abs()) * opens;
        (0..=3).map(|k| {
            let s = k as f32 / 3.;
            let at = plus(plus(web.top, aside, turn.cos() * wide * s), up, turn.sin() * wide * s);
            (plus(at, looks, -5. + 3. * s), wide * s, much * (1. - 0.5 * s))
        }).collect()
    }).collect()
}

/// A flat band along a line that always faces the camera, so that it looks round. `half`: half as wide as it is.
fn band(out: &mut Vec<Corner>, points: &[Point], half: f32, sort: f32, much: f32, camera: &Camera, bright: f32) {
    const NEAREST: f32 = 27.;
    // Half a pixel and a bit, of a picture as wide as most are.
    let thin = 0.75 / 960. / camera.lens[0];
    let places: Vec<Vector> = points.iter().map(|point| plus(point.0, camera.at, -1.)).collect();
    let sides: Vec<Vector> = (0..places.len()).map(|n| unit(cross(plus(places[(n + 1).min(places.len() - 1)], places[n.saturating_sub(1)], -1.), places[n]))).collect();
    let corner = |place: Vector, side: Vector, along: f32, there: f32, edge: f32| {
        let deep = dot(place, camera.ahead);
        let wide = half.max(thin * deep);
        let at = plus(place, side, wide * edge);
        // Thinner than a pixel it is only some of one.
        let there = there * much * (half / wide).powf(0.45);
        Corner([dot(at, camera.right) * camera.lens[0], dot(at, camera.up) * camera.lens[1], dot(at, camera.ahead).max(1.), edge, along / 100., 0., sort, 0., bright, 0., 0., there, side[0], side[1], side[2], 0.])
    };
    for n in 1..places.len() {
        let mut ends = [n - 1, n].map(|n| (places[n], sides[n], points[n].1, points[n].2));
        let deep = ends.map(|end| dot(end.0, camera.ahead));
        if deep.iter().all(|deep| *deep < NEAREST) {
            continue;
        }
        for k in 0..2 {
            if deep[k] < NEAREST {
                let share = (NEAREST - deep[k]) / (deep[1 - k] - deep[k]);
                let (a, b) = (ends[k], ends[1 - k]);
                ends[k] = (plus(a.0, plus(b.0, a.0, -1.), share), b.1, a.2 + (b.2 - a.2) * share, a.3);
            }
        }
        let [a, b, c, d] = [(0, -1.), (0, 1.), (1, 1.), (1, -1.)].map(|(k, edge): (usize, f32)| corner(ends[k].0, ends[k].1, ends[k].2, ends[k].3, edge));
        out.extend([a, b, c, a, c, d]);
    }
}

/// All webs as the camera sees them, as triangles. `bright`: how much light there is, 0 to 1.
pub fn shown(camera: &Camera, bright: f32) -> Vec<Corner> {
    let Ok(webs) = WEBS.lock() else { return Vec::new() };
    if webs.is_empty() {
        return Vec::new();
    }
    let hands = hands(camera);
    let (now, mut out) = (charge::clock(), Vec::new());
    for web in webs.iter() {
        // A new rope isn't in the older pictures yet, what shot it is.
        let hand = if web.free.is_some() { web.last.map(|last| last.0) } else { hands.iter().find(|one| one.0 == web.number).or_else(|| hands.iter().find(|one| web.what == What::Rope && one.0 == u32::MAX - web.who as u32)).map(|one| one.1).or(web.last.map(|last| last.0)) };
        let Some(hand) = hand else { continue };
        let Some(points) = line(web, hand, now) else { continue };
        if web.what == What::Rope {
            band(&mut out, &points, 1.7, 0., 1., camera, bright * 0.22);
            // The hook at its end: three claws.
            if let [.., before, last] = points[..] {
                let along = unit(plus(last.0, before.0, -1.));
                let aside = unit(cross(along, [0.3, 0.2, 0.93]));
                let up = cross(aside, along);
                for n in 0..3 {
                    let (s, c) = (TAU * n as f32 / 3.).sin_cos();
                    let out_ = plus(aside.map(|part| part * c), up, s);
                    let claw: Vec<Point> = [(0., -4.), (14., 2.), (17., 14.)].iter().map(|(wide, ahead)| (plus(plus(last.0, out_, *wide), along, *ahead - 12.), *wide, 1.)).collect();
                    band(&mut out, &claw, 2.4, 0., 1., camera, bright * 0.3);
                }
            }
            continue;
        }
        for threads in splash(web, hand, now) {
            band(&mut out, &threads, 0.9, 2., 0.85, camera, bright);
        }
        band(&mut out, &points, 1.25, 0., 1., camera, bright);
        // A thinner one that winds around it.
        let winds: Vec<Point> = (0..points.len()).map(|n| {
            let (a, b) = (points[n.saturating_sub(1)].0, points[(n + 1).min(points.len() - 1)].0);
            let along = unit(plus(b, a, -1.));
            let aside = unit(cross(along, [0.3, 0.2, 0.93]));
            let turn = n as f32 * 2.4;
            (plus(plus(points[n].0, aside, 2.3 * turn.cos()), cross(aside, along), 2.3 * turn.sin()), points[n].1, points[n].2)
        }).collect();
        band(&mut out, &winds, 0.5, 1., 0.75, camera, bright);
    }
    out
}

/// The hands of all of them as they were when that picture was made.
fn hands(camera: &Camera) -> Vec<(u32, Hand)> {
    let live: Option<Moment> = LIVE.lock().ok().filter(|now| now.0 != 0).map(|now| unsafe {
        (board::eye(now.0), now.1.iter().map(|(number, body, hand)| { let place: Vector = read(*body, PLACE); (*number, hand.map(|at| plus(at, place, 1.))) }).collect())
    });
    let Ok(moments) = MOMENTS_.lock() else { return Vec::new() };
    let away = |moment: &&Moment| long(plus(moment.0, camera.at, -1.));
    moments.iter().chain(&live).min_by(|a, b| away(a).total_cmp(&away(b))).map(|moment| moment.1.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web(free: Option<f32>) -> Web {
        Web { who: 0, number: 3, theirs: 0, hand: 0, top: [1500., 0., 2500.], wall: true, hangs: false, what: What::Web, born: 10., last: None, speed: [2000., 0., 0.], free }
    }
    const HAND: Hand = [[0., 0., 190.], [8., 0., 200.], [0., -10., 190.]];

    #[test]
    fn it_shoots_out_holds_and_whips_away() {
        let end = |now: f32, free: Option<f32>| line(&web(free), HAND, now).unwrap();
        assert!(line(&web(None), HAND, 9.9).is_none());
        let far = |points: &[Point]| long(plus(points.last().unwrap().0, HAND[1], -1.));
        assert!(far(&end(10.04, None)) < 0.7 * far(&end(10.2, None)));
        // It begins under the wrist, goes through the palm, and ends where it holds.
        let holds = end(10.8, None);
        assert!(holds[0].0 == HAND[0] && long(plus(holds[1].0, HAND[1], -1.)) < 0.1 && long(plus(holds.last().unwrap().0, [1500., 0., 2500.], -1.)) < 0.1);
        // Under the weight it is nearly straight, but it bends with the wind.
        let bends = |points: &[Point]| { let way = unit(plus([1500., 0., 2500.], HAND[1], -1.)); points[1..].iter().map(|point| { let from = plus(point.0, HAND[1], -1.); long(plus(from, way, -dot(from, way))) }).fold(0f32, f32::max) };
        assert!((15. ..90.).contains(&bends(&holds)), "{}", bends(&holds));
        let gone = end(11.5, Some(11.));
        assert!(bends(&gone) > 120. && gone[0].2 < 0.6);
        assert_eq!(splash(&web(None), HAND, 10.5).len(), 9);
    }

    #[test]
    fn the_palm_is_where_the_veins_are() {
        // The right hand ahead, its palm down: the thumb's side is on the left. The game has y to the right.
        let right = hand([[0.; 3], [9., 0., 0.], [8.5, -3., 0.], [8.5, 3., 0.]], 0).unwrap();
        let left = hand([[0.; 3], [9., 0., 0.], [8.5, 3., 0.], [8.5, -3., 0.]], 1).unwrap();
        assert!(right.iter().chain(&left).all(|at| at[2] < -2.) && right[2][1] < -8. && left[2][1] > 8., "{right:?} {left:?}");
    }

    #[test]
    fn it_is_drawn_also_when_it_goes_past_the_camera() {
        let camera = Camera { at: [700., -40., 1400.], ..Camera::USUAL };
        let mut out = Vec::new();
        band(&mut out, &line(&web(None), HAND, 10.6).unwrap(), 1.25, 0., 1., &camera, 1.);
        assert!(!out.is_empty() && out.len() % 3 == 0 && out.iter().all(|corner| corner.0.iter().all(|part| part.is_finite()) && corner.0[2] > 20.));
    }

    #[test]
    fn the_others_webs_come_and_go() {
        told(&serde_json::json!([[2, 7, 1, [1., 2., 30.], true, false]]));
        told(&serde_json::json!([[2, 7, 1, [1., 2., 30.], true, false]]));
        assert_eq!(WEBS.lock().unwrap().iter().filter(|web| web.who == 2).count(), 1);
        told(&serde_json::json!([[2, 8, 0, [1., 2., 40.], false, false]]));
        assert_eq!(WEBS.lock().unwrap().iter().filter(|web| web.who == 2 && web.free.is_none()).map(|web| (web.theirs, web.top[2])).collect::<Vec<_>>(), [(8, 4000.)]);
        told(&Value::Null);
        assert!(WEBS.lock().unwrap().iter().all(|web| web.free.is_some()));
        WEBS.lock().unwrap().clear();
    }
}
