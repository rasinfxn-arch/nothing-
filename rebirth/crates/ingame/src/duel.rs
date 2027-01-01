//! Fighting in the air. A hero that flies is made for crossing a city: in a fight it shot past whoever it was after, every tap of a key was
//! ten meters, and a blow found nobody. So near somebody it fights the hero flies otherwise:
//! - the nearer it is, the finer it flies, and it stops where one lets go of the keys;
//! - a blow for close by takes it there, up or down as well, and it stays with the other as long as the blow lasts;
//! - flying aside it goes around the other instead of away from it;
//! - it looks at the other, as one does who fights.
//!
//! Who flies away is free again after a few meters, and at once with the boost. The server says who is near (`duel` there) and is told whom
//! the hero fights. The way of flying itself is the game's; its fine speed is the one it has for fights, and the rest is moved on.
use crate::shade::Camera;
use crate::inside::{self, put, read, AHEAD, ASIDE, CAMERA, CONTROLLER, FORWARD, PLACE, SPEED, SWITCHES, TRUTHS};
use crate::{force, graphics, ram, smash, things, toss};
use egui::{pos2, vec2, Align2, Color32, Pos2, Shape, Stroke, Ui};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

type Vector = [f32; 3];

/// Beyond that nobody holds anybody, in the game's units (a hundred to the meter).
const FAR: f32 = 4500.;
/// There a blow lands, and from so far away one takes the hero there.
const ARM: f32 = 210.;
const LUNGES: f32 = 1900.;
/// How fast it is taken there, and how fast it can follow around somebody.
const PULLS: f32 = 5600.;
const FOLLOWS: f32 = 1500.;
/// Milliseconds: it is a fight for so long after the last blow, and the server's word is good for so long.
const KEEPS: u64 = 7000;
const GOOD: u64 = 900;
/// The other's body is looked for no more often than that.
const AGAIN: u64 = 1200;
/// How much of its speed the hero has right beside the other.
const FINE: f32 = 0.34;

#[derive(Clone, Copy)]
struct Foe {
    ordinal: i64,
    at: Vector,
}

struct Other {
    ordinal: i64,
    pawn: Option<(usize, usize)>,
    looked: u64,
    at: Vector,
    /// How far it was at the end of the last picture.
    far: f32,
}

struct State {
    foes: Vec<Foe>,
    close: Vec<u32>,
    heard: u64,
    other: Option<Other>,
    /// When the last blow was, and the one that goes on now.
    fought: u64,
    doing: u32,
}

static STATE: Mutex<State> = Mutex::new(State { foes: Vec::new(), close: Vec::new(), heard: 0, other: None, fought: 0, doing: inside::NO_MOVE });
/// Whom it fights (0: nobody), how much of its speed it has (0: all, as ever), and where it looks.
static WHOM: AtomicI64 = AtomicI64::new(0);
static SHARE: AtomicU32 = AtomicU32::new(0);
static FLIES: AtomicBool = AtomicBool::new(false);
static LOOKS: Mutex<Option<Vector>> = Mutex::new(None);
/// For the picture: where the other is and how far.
static MARK: Mutex<Option<(Vector, f32)>> = Mutex::new(None);

fn long(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

fn less(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|n| a[n] - b[n])
}

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

/// What the server says of who is near, and of the moves for close by.
pub fn told(said: &Value) {
    let foes: Vec<(i64, Vector)> = serde_json::from_value(said["foes"].clone()).unwrap_or_default();
    if let Ok(mut state) = STATE.lock() {
        state.foes = foes.into_iter().map(|(ordinal, at)| Foe { ordinal, at: at.map(|part| part * 100.) }).collect();
        if let Ok(close) = serde_json::from_value(said["close"].clone()) {
            state.close = close;
        }
        state.heard = inside::now();
    }
}

/// Whom the hero fights in the air, for the server.
pub fn whom() -> Option<i64> {
    Some(WHOM.load(Relaxed)).filter(|whom| *whom != 0)
}

/// The hero is in the air, with flight.
pub fn flies() -> bool {
    FLIES.load(Relaxed)
}

/// How much of its speed the hero is to have in a fight. None: there is none.
pub fn share() -> Option<f32> {
    Some(f32::from_bits(SHARE.load(Relaxed))).filter(|share| *share > 0.)
}

/// Where the hero looks in a fight.
pub fn faces() -> Option<Vector> {
    *LOOKS.lock().ok()?
}

/// The nearer, the finer; who turns away gets going sooner. `leaves`: 1 straight away from the other, -1 straight at it.
fn fine(far: f32, leaves: f32) -> f32 {
    let x = ((far - 700.) / (FAR - 900.)).clamp(0., 1.);
    let share = FINE + (1. - FINE) * x * x * (3. - 2. * x);
    (share + 0.3 * leaves.max(0.)).min(1.)
}

/// Whom one means: near, before the camera, and rather whom one fights already.
fn picks(foes: &[Foe], now: Option<i64>, at: Vector, seen: Vector) -> Option<Foe> {
    let price = |foe: &Foe| {
        let to = less(foe.at, at);
        let far = long(to);
        far * (1.7 - dot(to, seen) / far.max(1.)) - if now == Some(foe.ordinal) { 900. } else { 0. }
    };
    foes.iter().filter(|foe| long(less(foe.at, at)) < FAR).min_by(|a, b| price(a).total_cmp(&price(b))).copied()
}

/// How far the hero is moved toward the other in a picture. `blow`: it is in the middle of one for close by; `around`: it only flies aside.
fn pulls(far: f32, was: f32, blow: bool, around: bool, seconds: f32) -> f32 {
    if blow && far < LUNGES {
        // It gets there softly, and never through.
        return (far - ARM).clamp(0., PULLS * seconds).min((far - ARM).max(0.) * (14. * seconds).min(1.) + 260. * seconds);
    }
    if around && far < 2600. && was > 0. {
        // Around the other: as far away as before, for as long as that one doesn't really get away.
        return (far - was).clamp(-FOLLOWS * seconds, FOLLOWS * seconds);
    }
    0.
}

/// It is over, or there was nothing.
fn rests() {
    WHOM.store(0, Relaxed);
    SHARE.store(0, Relaxed);
    if let Ok(mut looks) = LOOKS.lock() {
        *looks = None;
    }
    if let Ok(mut mark) = MARK.lock() {
        *mark = None;
    }
}

/// Once a picture, on the game's own time, for the player's own hero, after the game moved it.
pub unsafe fn tick(way: usize, body: usize, flies: bool, seconds: f32) {
    let up = flies && read::<u8>(body, inside::PHYSICS) != 1;
    FLIES.store(up, Relaxed);
    let Ok(mut state) = STATE.lock() else { return };
    let state = &mut *state;
    let now = inside::now();
    let busy = ram::holds() || ram::hangs() || toss::goes_on() || smash::goes_on() || crate::carried::goes_on() || force::boosts() || force::by_itself() || force::launches() || crate::social::holds().is_some();
    if !up || busy || now > state.heard + GOOD || state.foes.is_empty() {
        state.other = None;
        state.doing = inside::NO_MOVE;
        return rests();
    }
    let place: Vector = read(body, PLACE);
    let controller = read::<usize>(way, CONTROLLER);
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    let seen: Vector = if camera == 0 { [1., 0., 0.] } else { read(camera, FORWARD) };
    let before = state.other.as_ref().map(|other| other.ordinal);
    let Some(foe) = picks(&state.foes, before, place, seen) else {
        state.other = None;
        return rests();
    };
    if before != Some(foe.ordinal) {
        state.other = Some(Other { ordinal: foe.ordinal, pawn: None, looked: 0, at: foe.at, far: 0. });
    }
    let doing = inside::doing(body);
    let new = doing != inside::NO_MOVE && doing != state.doing;
    state.doing = doing;
    let blow = state.close.contains(&doing);
    if doing != inside::NO_MOVE || read::<u32>(body, TRUTHS) & inside::IN_COMBAT != 0 {
        state.fought = now;
    }
    let Some(other) = state.other.as_mut() else { return };
    if now > state.fought + KEEPS {
        // Only somebody who is there: nothing changes.
        other.far = 0.;
        return rests();
    }
    // Its own body is where it is seen. What the server says is a moment old.
    if other.pawn.is_none_or(|pawn| !things::is_there(pawn)) {
        other.pawn = None;
        if now > other.looked + AGAIN {
            other.looked = now;
            other.pawn = ram::find(body, foe.at, 900.);
        }
    }
    let at = other.pawn.map(|pawn| read::<Vector>(pawn.1, PLACE)).filter(|at| long(less(*at, foe.at)) < 1500.).unwrap_or(foe.at);
    other.at = at;
    let to = less(at, place);
    let far = long(to);
    if !far.is_finite() || far > FAR || far < 1. {
        other.far = 0.;
        return rests();
    }
    let way_there = to.map(|part| part / far);
    let speed: Vector = read(body, SPEED);
    let fast = long(speed);
    let (aside, ahead): (f32, f32) = (read(way, ASIDE), read(way, AHEAD));
    let boosts = read::<u32>(way, SWITCHES) & 2 != 0;
    let leaves = if fast > 200. { -dot(speed, way_there) / fast } else { 0. };
    // With the boost one gets away at once, and near again only where the other is.
    let free = boosts && (leaves > -0.3 || far > 1600.);
    WHOM.store(foe.ordinal, Relaxed);
    SHARE.store(if free { 0f32 } else { fine(far, leaves) }.to_bits(), Relaxed);
    if new {
        graphics::note(&format!("duel: {doing} at {} from {:.1} m, for close by {blow}, its body {}", foe.ordinal, far / 100., if other.pawn.is_some() { "found" } else { "not found" }));
    }
    let around = aside.abs() > 0.4 && ahead.abs() < 0.35 && !boosts;
    let moved = if free { 0. } else { pulls(far, other.far, blow, around, seconds.clamp(0., 0.05)) };
    let mut now_there = place;
    if moved.abs() > 0.5 {
        let parts = (moved.abs() / 80.).ceil().max(1.);
        for _ in 0..parts as u32 {
            if !things::shift(body, way_there.map(|part| part * moved / parts)) {
                break;
            }
        }
        now_there = read(body, PLACE);
    }
    if !free && aside.abs() + ahead.abs() < 0.12 && fast > 30. {
        // Nobody pushes: it stops there instead of gliding on.
        let slow = (-7. * seconds.clamp(0., 0.1)).exp();
        put(body, SPEED, speed.map(|part| part * slow));
    }
    // Who flies aside or after a blow is as far away as it is; everybody else begins anew.
    other.far = if around && other.far > 0. && (far - other.far).abs() < 400. { other.far } else { long(less(at, now_there)) };
    let sees = dot(seen, way_there) > -0.2;
    if let Ok(mut looks) = LOOKS.lock() {
        *looks = (!free && far < 3000. && (sees || blow)).then(|| [way_there[0], way_there[1], way_there[2].clamp(-0.55, 0.55)]);
    }
    if let Ok(mut mark) = MARK.lock() {
        *mark = Some((at, far));
    }
}

/// There is something to show.
pub fn shows() -> bool {
    MARK.lock().is_ok_and(|mark| mark.is_some())
}

/// Four corners around whom the hero fights, with how far that is; or an arrow at the edge if it is out of sight.
pub fn draw(ui: &Ui, camera: &Camera, time: f64) {
    let Some((at, far)) = MARK.lock().ok().and_then(|mark| *mark) else { return };
    let (spot, seen) = crate::life::spot(camera, [at[0], at[1], at[2] + 20.], ui.max_rect());
    mark(ui, spot, seen, far, time);
}

const LIGHT: Color32 = Color32::from_rgb(255, 92, 64);

pub fn mark(ui: &Ui, spot: Pos2, seen: bool, far: f32, time: f64) {
    let paint = ui.painter();
    let near = far < 420.;
    let beat = 0.5 + 0.5 * (time as f32 * if near { 11. } else { 5. }).sin();
    let light = if near { Color32::from_rgb(255, 206, 84) } else { LIGHT };
    let dark = Color32::from_black_alpha(150);
    if seen {
        let half = (5200. / far.max(180.)).clamp(15., 46.) + 3. * beat;
        for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let corner = spot + vec2(half * x, half * y * 1.25);
            let (a, b) = (corner - vec2(half * 0.45 * x, 0.), corner - vec2(0., half * 0.45 * y));
            for (wide, colour) in [(4.5, dark), (2.2, light)] {
                paint.add(Shape::line(vec![a, corner, b], Stroke::new(wide, colour)));
            }
        }
        let words = if near { "IN REACH".to_owned() } else { format!("{:.0} m", far / 100.) };
        let under = spot + vec2(0., half * 1.25 + 13.);
        paint.text(under + vec2(1., 1.5), Align2::CENTER_CENTER, &words, look::tall(17.), dark);
        paint.text(under, Align2::CENTER_CENTER, &words, look::tall(17.), light);
    } else {
        // Out of sight: which way to turn.
        let way = (spot - ui.max_rect().center()).normalized();
        let side = vec2(-way.y, way.x);
        let tip = spot + way * (4. + 5. * beat);
        let points = vec![tip, tip - way * 24. + side * 14., tip - way * 17., tip - way * 24. - side * 14.];
        paint.add(Shape::convex_polygon(vec![points[0], points[1], points[2]], light, Stroke::NONE));
        paint.add(Shape::convex_polygon(vec![points[0], points[2], points[3]], light, Stroke::NONE));
        paint.add(Shape::closed_line(points, Stroke::new(1.5, dark)));
        let words = tip - way * 42.;
        paint.text(pos2(words.x, words.y), Align2::CENTER_CENTER, format!("{:.0} m", far / 100.), look::tall(17.), light);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_it_flies_fine_and_away_it_gets_free() {
        assert!((fine(300., 0.) - FINE).abs() < 1e-4 && fine(1500., 0.) < 0.6 && fine(FAR, 0.) > 0.98);
        assert!(fine(700., 1.) > fine(700., 0.) + 0.25 && fine(4000., 1.) == 1.);
    }

    #[test]
    fn a_blow_takes_it_there_and_not_through() {
        let mut far: f32 = 1500.;
        let mut time = 0.;
        while far > ARM + 60. && time < 2. {
            let step = pulls(far, 0., true, false, 1. / 60.);
            assert!(step >= 0. && step <= far - ARM + 0.01);
            far -= step;
            time += 1. / 60.;
        }
        assert!(time < 0.45, "it took {time} s");
        assert_eq!((pulls(150., 0., true, false, 0.016), pulls(2500., 0., true, false, 0.016), pulls(900., 0., false, false, 0.016)), (0., 0., 0.));
    }

    #[test]
    fn aside_is_around() {
        // Straight aside at 7 meters a second beside somebody who is five meters away: without this it is soon far away.
        let (mut hero, other): (Vector, Vector) = ([500., 0., 0.], [0.; 3]);
        let mut was = 500.;
        for _ in 0..180 {
            let to = less(other, hero);
            let way = to.map(|part| part / long(to));
            hero = [hero[0] - way[1] * 700. / 60., hero[1] + way[0] * 700. / 60., 0.];
            let to = less(other, hero);
            let step = pulls(long(to), was, false, true, 1. / 60.);
            hero = std::array::from_fn(|n| hero[n] + to[n] / long(to) * step);
            assert!((long(less(other, hero)) - 500.).abs() < 2.);
            was = 500.;
        }
    }

    #[test]
    fn it_means_whom_one_looks_at() {
        let foes = [Foe { ordinal: 1, at: [900., 0., 0.] }, Foe { ordinal: 2, at: [-700., 0., 0.] }, Foe { ordinal: 3, at: [9000., 0., 0.] }];
        let picked = |now, seen| picks(&foes, now, [0.; 3], seen).map(|foe| foe.ordinal);
        assert_eq!((picked(None, [1., 0., 0.]), picked(None, [-1., 0., 0.])), (Some(1), Some(2)));
        assert_eq!(picked(None, [0., 1., 0.]), Some(2));
        assert_eq!(picked(Some(1), [0., 1., 0.]), Some(1), "it stays with whom it fights");
        assert!(picks(&foes[2..], None, [0.; 3], [1., 0., 0.]).is_none());
    }
}
