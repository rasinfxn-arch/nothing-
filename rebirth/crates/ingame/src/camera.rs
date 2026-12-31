//! How far the camera goes back: as far as the player likes. DCUO stops at three times its usual six meters; the limit is a number in its
//! camera, next to the distance the player wants (`sharedCameramanData` of `DCPlayerCamera`). Who becomes a boss sees all of it at once.
use crate::inside::read;
use crate::things;
use std::sync::Mutex;

/// In `DCPlayerCamera`: the distance the player wants, and how many times the usual one that can be at most.
const WANTS: usize = 2028;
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

/// How far away a body of that size is seen well.
fn suits(large: f32) -> f32 {
    USUAL * (0.35 + 0.85 * large)
}

/// On the game's own time.
pub unsafe fn tick() {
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
    fn a_giant_is_seen_from_farther_away() {
        assert!((suits(1.) - USUAL * 1.2).abs() < 0.1 && suits(4.) > 2200. && suits(4.) < 2500.);
    }
}
