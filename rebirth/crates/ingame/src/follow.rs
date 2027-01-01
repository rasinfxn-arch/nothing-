//! Other players' heroes while something of ours moves them (`swing`). The game gets their places ten times a second and was never made for a hero
//! that hangs on a line, so it would jump from one to the next. Here each game notes the way its own hero really takes, twenty times a second and
//! with the time; the others get that from the servers and play it back evenly, a moment later. Meanwhile their servers say nothing of where that
//! hero is (`peers::follows` there), and nobody else moves it.
use crate::inside::{self, now, put, read, PLACE, SPEED, YAW};
use crate::{energy, peers, things};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::Mutex;

type Vector = [f32; 3];
/// When, where, and where it looks.
type Point = (f64, Vector, f32);

const EVERY: u64 = 45;
/// It is shown so much later than it is known at the earliest, in seconds: enough for what comes late.
const LATER: f64 = 0.2;
/// It comes out of where the game had it within so long, and goes on so long where nothing more is heard.
const COMES: f64 = 0.25;
const GOES_ON: f64 = 0.15;
const KEEPS: usize = 40;
/// Farther than that from one point to the next, in cm, nobody went: it was put there.
const LEAPS: f32 = 1500.;

struct Track {
    who: u64,
    points: VecDeque<Point>,
    /// How much later than its own clock this one is, at the least.
    apart: f64,
    over: bool,
    heard: u64,
    /// The body with its number, where it was when this began, and when that was.
    body: Option<(usize, usize)>,
    from: Option<(Vector, f64)>,
    looked: u64,
    /// Where it was put last.
    at: Option<(Vector, f32)>,
}

static OUT: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static TRACKS: Mutex<Vec<Track>> = Mutex::new(Vec::new());

/// Once a picture: where the player's own hero really is, for as long as `ours` moves it.
pub unsafe fn mine(body: usize, ours: bool) {
    static LAST: Mutex<(u64, bool)> = Mutex::new((0, false));
    let Ok(mut last) = LAST.lock() else { return };
    if !ours && !last.1 || ours && now() < last.0 + EVERY {
        return;
    }
    *last = (now(), ours);
    let (at, yaw): (Vector, i32) = (read(body, PLACE), read(body, YAW));
    if let Ok(mut out) = OUT.lock() {
        out.push(json!({"do": "web-at", "t": now() as f64 / 1000., "at": at.map(|part| part / 100.), "yaw": (yaw & 0xffff) as f32 / 65536. * TAU, "over": !ours}));
    }
}

pub fn says() -> Vec<Value> {
    OUT.lock().map(|mut out| std::mem::take(&mut *out)).unwrap_or_default()
}

/// What the server says of the others: whose, whether that is over, and the last points of its way.
pub fn told(said: &Value) {
    hears(said, now());
}

fn hears(said: &Value, now: u64) {
    let all: Vec<(u64, bool, Vec<(f64, Vector, f32)>)> = serde_json::from_value(said.clone()).unwrap_or_default();
    let Ok(mut tracks) = TRACKS.lock() else { return };
    for (who, over, points) in all {
        let Some(newest) = points.last().map(|point| point.0) else { continue };
        let place = tracks.iter().position(|track| track.who == who).unwrap_or_else(|| {
            tracks.push(Track { who, points: VecDeque::new(), apart: f64::MAX, over, heard: 0, body: None, from: None, looked: 0, at: None });
            tracks.len() - 1
        });
        let track = &mut tracks[place];
        // Its clock began anew: another run of its game.
        if track.points.back().is_some_and(|last| last.0 > newest + 5.) {
            (track.points, track.apart) = (VecDeque::new(), f64::MAX);
        }
        let known = track.points.back().map_or(f64::MIN, |last| last.0);
        if newest > known {
            track.heard = now;
            track.apart = (track.apart + 0.002).min(now as f64 / 1000. - newest);
            track.points.extend(points.into_iter().filter(|point| point.0 > known).map(|(time, at, yaw)| (time, at.map(|part| part * 100.), yaw)));
            while track.points.len() > KEEPS {
                track.points.pop_front();
            }
        }
        track.over = over;
    }
}

fn mix(a: Vector, b: Vector, share: f32) -> Vector {
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * share)
}

fn far(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

/// Where it was at that time: on a smooth line through all the points.
fn way(points: &VecDeque<Point>, time: f64) -> Option<(Vector, f32)> {
    let (first, last) = (points.front()?, points.back()?);
    if time <= first.0 {
        return Some((first.1, first.2));
    }
    // How fast it goes at a point, by those around it.
    let fast = |n: usize| {
        let (a, b) = (&points[n.saturating_sub(1)], &points[(n + 1).min(points.len() - 1)]);
        let passed = (b.0 - a.0) as f32;
        if passed < 0.001 || far(a.1, b.1) > LEAPS { [0.; 3] } else { mix([0.; 3], std::array::from_fn(|n| b.1[n] - a.1[n]), 1. / passed) }
    };
    if time >= last.0 {
        let on = (time - last.0).min(GOES_ON) as f32;
        let speed = fast(points.len() - 1);
        return Some((std::array::from_fn(|n| last.1[n] + speed[n] * on), last.2));
    }
    let n = points.iter().position(|point| point.0 > time)?;
    let (a, b) = (&points[n - 1], &points[n]);
    let passed = (b.0 - a.0) as f32;
    let s = ((time - a.0) as f32 / passed).clamp(0., 1.);
    let turn = (b.2 - a.2 + PI).rem_euclid(TAU) - PI;
    if far(a.1, b.1) > LEAPS {
        return Some((b.1, b.2));
    }
    let (from, to) = (fast(n - 1), fast(n));
    let (s2, s3) = (s * s, s * s * s);
    let at = std::array::from_fn(|k| a.1[k] * (2. * s3 - 3. * s2 + 1.) + from[k] * passed * (s3 - 2. * s2 + s) + b.1[k] * (3. * s2 - 2. * s3) + to[k] * passed * (s3 - s2));
    Some((at, a.2 + turn * s))
}

/// Whom this game moves by itself now: nobody else has to.
pub fn whom() -> Vec<u64> {
    TRACKS.lock().map(|tracks| tracks.iter().filter(|track| track.at.is_some()).map(|track| track.who).collect()).unwrap_or_default()
}

/// Where another player's hero is and looks, as smoothly as it is known.
pub fn place_of(who: u64) -> Option<(Vector, f32)> {
    TRACKS.lock().ok()?.iter().find(|track| track.who == who).and_then(|track| track.at)
}

/// Once a picture, after the player's own hero moved. `own`: its body.
pub unsafe fn tick(own: usize) {
    calms(own, now());
    let Ok(mut tracks) = TRACKS.lock() else { return };
    if tracks.is_empty() {
        return;
    }
    let (now, clock) = (now(), now() as f64 / 1000.);
    tracks.retain(|track| {
        let stays = now < track.heard + 1500 && !(track.over && track.points.back().is_none_or(|last| clock - track.apart - LATER > last.0));
        if let Some(body) = track.body.filter(|body| !stays && track.at.is_some() && things::is_there(*body)) {
            things::aloft(body.1, false);
        }
        stays
    });
    let taken: Vec<usize> = tracks.iter().filter_map(|track| track.body).map(|body| body.1).collect();
    for track in tracks.iter_mut() {
        if track.body.is_none_or(|body| !things::is_there(body)) {
            (track.body, track.at) = (None, None);
            if track.over || now < track.looked + 400 {
                continue;
            }
            track.looked = now;
            track.body = peers::place_of(track.who).and_then(|at| body_of(own, at, &taken));
            crate::ways::log::say(&format!("FOLLOWS {} with {:x?}, the server says {:.0?}", track.who, track.body, peers::place_of(track.who)));
            track.from = track.body.map(|body| (read(body.1, PLACE), clock));
        }
        let (Some(body), Some((to, yaw))) = (track.body, way(&track.points, clock - track.apart - LATER)) else { continue };
        let share = track.from.map_or(1., |from| ((clock - from.1) / COMES).clamp(0., 1.)) as f32;
        let to = track.from.filter(|from| share < 1. && far(from.0, to) < LEAPS).map_or(to, |from| mix(from.0, to, share * share * (3. - 2. * share)));
        if std::env::var_os("DCUO_LOG").is_some() {
            let was: Vector = read(body.1, PLACE);
            crate::ways::log::say(&format!("FOLLOW {clock:.3} to {:.1} {:.1} {:.1} moved by others {:.1} physics {} late {:.3}", to[0], to[1], to[2], track.at.map_or(0., |at| far(at.0, was)), read::<u8>(body.1, inside::PHYSICS), track.points.back().map_or(0., |last| clock - track.apart - LATER - last.0)));
        }
        track.at = Some((to, yaw));
        place(body.1, to, yaw);
    }
}

/// The body of another player: of the same sort as the own one, or whatever the game calls a character that is nearest to where it has to be.
pub unsafe fn body_of(own: usize, at: Vector, taken: &[usize]) -> Option<(usize, usize)> {
    if let Some(body) = energy::theirs(own, at, taken) {
        return things::numbered().into_iter().find(|one| one.1 == body);
    }
    crate::ram::find(own, at, 2000.).filter(|one| !taken.contains(&one.1))
}

/// Who of the others is not in a fight, as their own games have it. Whoever blocked and let go stands there as before, and not with its fists up.
static CALM: Mutex<Vec<(u64, Option<(usize, usize)>, u64)>> = Mutex::new(Vec::new());

pub fn calm(said: &Value) {
    let who: Vec<u64> = serde_json::from_value(said.clone()).unwrap_or_default();
    if let Ok(mut calm) = CALM.lock() {
        calm.retain(|one| who.contains(&one.0));
        for who in who {
            if !calm.iter().any(|one| one.0 == who) {
                calm.push((who, None, 0));
            }
        }
    }
}

unsafe fn calms(own: usize, now: u64) {
    let Ok(mut calm) = CALM.lock() else { return };
    let taken: Vec<usize> = calm.iter().filter_map(|one| one.1).map(|body| body.1).collect();
    for one in calm.iter_mut() {
        if one.1.is_none_or(|body| !things::is_there(body)) {
            if now < one.2 {
                continue;
            }
            one.2 = now + 900;
            one.1 = peers::place_of(one.0).and_then(|at| body_of(own, at, &taken));
        }
        if let Some(body) = one.1 {
            inside::calms(body.1);
        }
    }
}

unsafe fn place(body: usize, at: Vector, yaw: f32) {
    things::aloft(body, true);
    put(body, SPEED, [0f32; 3]);
    things::place_at(body, at);
    things::faces(body, [yaw.cos(), yaw.sin()]);
}

/// The game itself just moved somebody: if that one is followed, it is back where it should be at once.
pub unsafe fn again(body: usize) {
    let at = TRACKS.try_lock().ok().and_then(|tracks| tracks.iter().find(|track| track.body.is_some_and(|one| one.1 == body)).and_then(|track| track.at));
    if let Some((at, yaw)) = at {
        place(body, at, yaw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_evenly_through_what_came_unevenly() {
        // A swing, noted every 50 ms; the points come in heaps.
        let swing = |time: f64| -> Vector { [(time * 2000.) as f32, 300. * (time as f32 * 2.).sin(), 1000. - 800. * (time as f32 * 3.).sin()] };
        let points: VecDeque<Point> = (0..30).map(|n| f64::from(n) * 0.05).map(|time| (time, swing(time), (time * 2.) as f32)).collect();
        let mut last = way(&points, 0.1).unwrap().0;
        for n in 1..1200 {
            let time = 0.1 + f64::from(n) * 0.001;
            let (at, yaw) = way(&points, time).unwrap();
            assert!(far(at, swing(time)) < 2., "{time}: {at:?}");
            assert!((1.5..5.).contains(&far(at, last)), "{time}: {}", far(at, last));
            assert!((yaw - (time * 2.) as f32).abs() < 0.01);
            last = at;
        }
        // Nothing more is heard: a little farther, and no more.
        let end = points.back().unwrap().1;
        assert!(far(way(&points, 1.55).unwrap().0, end) > 50. && far(way(&points, 9.).unwrap().0, end) < 400.);
    }

    #[test]
    fn what_is_told_again_counts_once() {
        let said = |from: u32, to: u32, over: bool| json!([[7, over, (from..to).map(|n| json!([f64::from(n) * 0.05, [f64::from(n), 0., 0.], 0.])).collect::<Vec<_>>()]]);
        let all = || TRACKS.lock().unwrap().iter().find(|track| track.who == 7).map(|track| (track.points.len(), track.apart, track.over)).unwrap();
        hears(&said(0, 4, false), 10_000);
        hears(&said(1, 6, false), 10_100);
        hears(&said(1, 6, true), 10_200);
        let (many, apart, over) = all();
        assert_eq!((many, over), (6, true));
        assert!((apart - 9.85).abs() < 0.01, "{apart}");
    }
}
