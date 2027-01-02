//! How far the camera goes back: as far as the player likes. DCUO stops at three times its usual six meters; the limit is a number in its
//! camera, next to the distance the player wants (`sharedCameramanData` of `DCPlayerCamera`). Who becomes a boss sees all of it at once.
//! While the Wardrobe is open the camera comes nearer, and the hero looks into it and turns as the player drags it.
use crate::inside::{read, CAMERA, CONTROLLER, FORWARD, PHYSICS, SPEED, YAW};
use crate::things;
use std::sync::Mutex;

/// In `DCPlayerCamera`: the distance the player wants, and how many times the usual one that can be at most.
pub const WANTS: usize = 2028;
const MOST: usize = 2032;
/// Sixty times: 360 meters.
const FAR: f32 = 60.;
/// The distance DCUO begins with, in its units.
const USUAL: f32 = 602.8;
/// So many of the game's objects are looked at in one step until the camera is found.
const LOOKS_AT: usize = 6000;

#[derive(Default)]
struct Eye {
    /// Its number among the game's objects, and where it is.
    found: Option<(usize, usize)>,
    looking: usize,
    class: usize,
    /// How large the body was that it was set for, and what the player wanted before.
    large: f32,
    before: Option<f32>,
}

static EYE: Mutex<Option<Eye>> = Mutex::new(None);

/// In the Wardrobe one sees the hero from there.
const DRESSES: f32 = 430.;
const NEAREST: f32 = 140.;
const FARTHEST: f32 = 1800.;
/// Walks: only on its feet the hero stands as one turns it.
const WALKS: u8 = 1;

/// The Wardrobe is open.
#[derive(Clone, Copy)]
struct Dressing {
    /// By how much of a circle the hero is turned away from the camera.
    turned: f32,
    /// How far away it is seen from.
    far: f32,
    /// What the player wanted before, once that was read.
    before: Option<f32>,
    over: bool,
}

static DRESSING: Mutex<Option<Dressing>> = Mutex::new(None);

pub fn dresses(yes: bool) {
    if let Ok(mut dressing) = DRESSING.lock() {
        match &mut *dressing {
            Some(dressing) => dressing.over = !yes,
            None if yes => *dressing = Some(Dressing { turned: 0., far: DRESSES, before: None, over: false }),
            None => {}
        }
    }
}

/// By how much of a circle, and how many times as far away.
pub fn turns(by: f32, far: f32) {
    if let Ok(mut dressing) = DRESSING.lock() {
        if let Some(dressing) = dressing.as_mut() {
            (dressing.turned, dressing.far) = ((dressing.turned + by).rem_euclid(1.), (dressing.far * far).clamp(NEAREST, FARTHEST));
        }
    }
}

/// How far it still has to turn, the short way, both in the game's 65536ths of a circle.
fn short(from: i32, to: i32) -> i32 {
    i32::from(to.wrapping_sub(from) as i16)
}

/// What the camera is told while the hero dresses: how far away it wants to be. None: it is over, and this is what it was.
unsafe fn dressing(way: usize, body: usize, wants: *mut f32, seconds: f32) {
    let Ok(mut now) = DRESSING.lock() else { return };
    let Some(dressing) = now.as_mut() else { return };
    let is = wants.read_unaligned();
    let before = *dressing.before.get_or_insert(is);
    let to = if dressing.over { before } else { dressing.far };
    // It glides there.
    let next = is + (to - is) * (seconds * 9.).min(1.);
    wants.write_unaligned(if (to - next).abs() < 1. { to } else { next });
    if dressing.over {
        if (to - next).abs() < 1. {
            *now = None;
        }
        return;
    }
    let speed: [f32; 3] = read(body, SPEED);
    let controller = read::<usize>(way, CONTROLLER);
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    if camera == 0 || read::<u8>(body, PHYSICS) != WALKS || speed.iter().any(|part| part.abs() > 20.) {
        return;
    }
    let seen: [f32; 3] = read(camera, FORWARD);
    if seen[0].hypot(seen[1]) < 0.05 {
        return;
    }
    let looks = ((-seen[1]).atan2(-seen[0]) / std::f32::consts::TAU + dressing.turned) * 65_536.;
    let yaw = read::<i32>(body, YAW);
    let left = short(yaw, looks as i32);
    if left.abs() > 60 {
        things::turn_to(body, [0, yaw.wrapping_add((left as f32 * (seconds * 12.).min(1.)) as i32), 0]);
    }
}

/// Near the surface the camera comes closer when it looks down, or it would be out of the water; then it goes back to where it was.
unsafe fn under_water(way: usize, body: usize, wants: *mut f32) {
    static BEFORE: Mutex<Option<f32>> = Mutex::new(None);
    let Ok(mut before) = BEFORE.lock() else { return };
    let is = wants.read_unaligned();
    match (crate::water::nearer(way, body), *before) {
        (Some(most), wanted) if most < wanted.unwrap_or(is) => {
            *before = Some(wanted.unwrap_or(is));
            wants.write_unaligned(most);
        }
        (_, Some(wanted)) => {
            *before = None;
            wants.write_unaligned(wanted);
        }
        _ => {}
    }
}

/// How far away a body of that size is seen well.
fn suits(large: f32) -> f32 {
    USUAL * (0.35 + 0.85 * large)
}

/// On the game's own time.
pub unsafe fn tick(way: usize, body: usize, seconds: f32) {
    let Ok(mut eye) = EYE.lock() else { return };
    let eye = eye.get_or_insert_with(Eye::default);
    let (objects, many) = things::objects();
    eye.found = eye.found.filter(|(number, object)| *number < many && read::<usize>(objects, 8 * number) == *object && things::class(*object) == eye.class);
    let Some((_, camera)) = eye.found else {
        let end = (eye.looking + LOOKS_AT).min(many);
        for number in eye.looking..end {
            let object = read::<usize>(objects, 8 * number);
            if object == 0 {
                continue;
            }
            let class = things::class(object);
            if class == 0 || eye.class != 0 && class != eye.class || eye.class == 0 && things::text(class) != "DCPlayerCamera" {
                continue;
            }
            eye.class = class;
            // Every class has one of its kind that is only a pattern.
            if !things::text(object).to_ascii_uppercase().starts_with("DEFAULT__") {
                eye.found = Some((number, object));
                break;
            }
        }
        eye.looking = if end >= many { 0 } else { end };
        return;
    };
    let (wants, most) = ((camera + WANTS) as *mut f32, (camera + MOST) as *mut f32);
    if !(0.5..FAR).contains(&most.read_unaligned()) || !(1. ..1e6).contains(&wants.read_unaligned()) {
        // It is that already, or this is no camera as this was written for.
        if most.read_unaligned() != FAR {
            return;
        }
    } else {
        most.write_unaligned(FAR);
    }
    crate::view::finds(objects, many);
    dressing(way, body, wants, seconds.clamp(0., 0.1));
    under_water(way, body, wants);
    let large = crate::form::now().map_or(1., |form| form.large);
    if (large - eye.large).abs() > 0.01 {
        let first = std::mem::replace(&mut eye.large, large) == 0.;
        if large > 1. {
            let now = wants.read_unaligned();
            eye.before = eye.before.or(Some(now));
            wants.write_unaligned(suits(large).max(now));
        } else if let Some(before) = eye.before.take().filter(|_| !first) {
            wants.write_unaligned(before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hero_turns_the_short_way() {
        assert_eq!((short(0, 100), short(65_500, 65_636), short(100, 65_500), short(-20, 65_516)), (100, 136, -136, 0));
        dresses(true);
        turns(0.75, 0.5);
        turns(0.5, 0.001);
        let now = DRESSING.lock().unwrap().take().unwrap();
        assert!((now.turned - 0.25).abs() < 1e-5 && now.far == NEAREST);
    }

    #[test]
    fn a_giant_is_seen_from_farther_away() {
        assert!((suits(1.) - USUAL * 1.2).abs() < 0.1 && suits(4.) > 2200. && suits(4.) < 2500.);
    }
}
