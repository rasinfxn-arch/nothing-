//! The world smears a little whenever the camera turns or moves, as in a film (`ps_motion` in `shaders/effects.hlsl`). Where everything in the
//! picture was a picture ago comes from its distance and from how the camera stood then, so what is near smears more than what is far, and the
//! hero in the middle stays sharp. Who flies, runs fast or skims has the blur of speed (`rush`) already: this one steps aside then.
use crate::shade::Camera;
use std::sync::Mutex;
use std::time::Instant;

/// How long the shutter is open, as a share of a sixtieth of a second: the same smear at any number of pictures a second.
const OPEN: f32 = 0.62;
/// From this much of the blur of speed on there is none of this one.
const ENOUGH: f32 = 0.10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shown {
    /// How the camera stood before, how far it has come since, and how much of that is smeared.
    pub before: Camera,
    pub gone: [f32; 3],
    pub much: f32,
}

fn between(before: &Camera, now: &Camera, seconds: f32, strength: f32, rush: f32) -> Option<Shown> {
    let aside = 1. - (rush / ENOUGH).clamp(0., 1.);
    let gone: [f32; 3] = std::array::from_fn(|n| now.at[n] - before.at[n]);
    let (far, turned) = (gone.iter().map(|v| v * v).sum::<f32>().sqrt(), (0..3).map(|n| before.ahead[n] * now.ahead[n]).sum::<f32>());
    // Another place or another view all at once is a cut, and after a long wait nobody knows.
    if strength * aside < 0.01 || !(0.001..0.2).contains(&seconds) || far > 400. || turned < 0.80 || far < 0.01 && turned > 0.999_999_9 {
        return None;
    }
    Some(Shown { before: *before, gone, much: (strength * aside * OPEN / (60. * seconds)).min(1.5) })
}

pub fn shown(camera: &Camera, strength: f32) -> Option<Shown> {
    static LAST: Mutex<Option<(Instant, Camera)>> = Mutex::new(None);
    let before = LAST.lock().ok()?.replace((Instant::now(), *camera))?;
    between(&before.1, camera, before.0.elapsed().as_secs_f32(), strength, crate::rush::level())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_smears_what_moves_but_neither_a_cut_nor_speed() {
        let was = Camera::USUAL;
        let (s, c) = 0.03f32.sin_cos();
        let now = Camera { right: [c, -s, 0.], ahead: [s, c, 0.], ..was };
        let some = between(&was, &now, 1. / 60., 1., 0.).unwrap();
        // With half as many pictures each of them shows twice the way: the smear stays as long.
        let slow = between(&was, &now, 1. / 30., 1., 0.).unwrap();
        assert!((some.much - OPEN).abs() < 0.001 && (slow.much - OPEN / 2.).abs() < 0.001);
        assert!(between(&was, &was, 1. / 60., 1., 0.).is_none() && between(&was, &now, 1. / 60., 0., 0.).is_none());
        // Flying, running and skimming have their own.
        assert!(between(&was, &now, 1. / 60., 1., 0.3).is_none() && between(&was, &now, 1. / 60., 1., 0.05).unwrap().much < some.much);
        assert!(between(&was, &Camera { at: [900., 0., 0.], ..was }, 1. / 60., 1., 0.).is_none() && between(&was, &Camera { ahead: [1., 0., 0.], ..was }, 1. / 60., 1., 0.).is_none());
    }
}
