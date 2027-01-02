//! What is left of DCUO's own effects when an ability is over: boxing gloves, a fan, a ball of light would hang in the hero's hand for up
//! to ten more seconds, because their particles live that long. The server says which particles those are, and near whom; they are put
//! out with the game's own functions, here and in every other player's game.
use crate::inside::read;
use crate::things;
use std::collections::HashMap;
use std::sync::Mutex;

type Vector = [f32; 3];

/// `ParticleSystemComponent`: what it shows, and the middle of it in the world.
const TEMPLATE: usize = 0x224;
const MIDDLE: usize = 0x120;
/// Its functions: nothing new comes, and what there is goes.
const STOP: usize = 0x44_0350;
/// Of anything that is seen: it is hidden, or not. Other than what was ended, that can be there again later.
const HIDE: usize = 0x33_15d0;
/// "Yes" and "no" as DCUO's scripts write them.
const YES: u8 = 0x27;
const NO: u8 = 0x28;
const KILL: usize = 0x44_0390;
/// So many of the game's objects are looked at in one step; and how often all of them are.
const LOOKS_AT: usize = 14_000;
const ROUNDS: u8 = 2;

struct Out {
    who: u64,
    /// So far from that one's hero, in the game's units.
    radius: f32,
    names: Vec<String>,
    rounds: u8,
}

#[derive(Default)]
struct All {
    outs: Vec<Out>,
    seen: Vec<u64>,
    met: bool,
    own: u64,
    looking: usize,
    /// The class of what burns, once one was met, and the names of what those show.
    class: usize,
    others: Vec<usize>,
    names: HashMap<usize, String>,
    put_out: u32,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);

/// One word of the server: (number, whose, how near in meters, the particles).
pub fn told(said: &serde_json::Value) {
    let Ok(words) = serde_json::from_value::<Vec<(u64, u64, f32, Vec<String>)>>(said["gone"].clone()) else { return };
    let Ok(mut all) = ALL.lock() else { return };
    let all = all.get_or_insert_with(All::default);
    all.own = said["you"].as_u64().unwrap_or(1);
    // The first word is about what was before.
    let first = !std::mem::replace(&mut all.met, true);
    for (number, who, radius, names) in words {
        if all.seen.contains(&number) {
            continue;
        }
        all.seen.push(number);
        if !first {
            all.outs.push(Out { who, radius: radius * 100., names, rounds: ROUNDS });
        }
    }
    let much = all.seen.len().saturating_sub(400);
    all.seen.drain(..much);
}

fn far(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

/// DCUO lets it rain in Gotham all the time: an effect that hangs on the hero, one for standing and one for moving.
const RAIN: &str = "FXENVGEN111_FX_RAIN_PLAYER";
/// So many objects are looked at in one step for it.
const LOOKS_FOR_RAIN: usize = 5000;

#[derive(Default)]
struct Rain {
    /// Its number among the game's objects, where it is, and what it shows.
    found: Vec<(usize, usize, usize)>,
    looking: usize,
    steps: u32,
    class: usize,
    others: Vec<usize>,
    names: HashMap<usize, bool>,
    out: bool,
}

static WET: Mutex<Option<Rain>> = Mutex::new(None);

/// By day it is hidden, and in the evening it comes back.
unsafe fn rain() {
    let Ok(mut rain) = WET.lock() else { return };
    let rain = rain.get_or_insert_with(Rain::default);
    rain.steps = rain.steps.wrapping_add(1);
    // Asked now and then: it is no matter of a second.
    if rain.steps % 20 == 1 {
        let sunny = crate::clock::is_sunny() || crate::weather::is_ours();
        if rain.out && !sunny {
            let (objects, many) = things::objects();
            for (number, object, shows) in std::mem::take(&mut rain.found) {
                if number < many && read::<usize>(objects, 8 * number) == object && things::class(object) == rain.class && read::<usize>(object, TEMPLATE) == shows {
                    things::call(HIDE, object, &[NO]);
                }
            }
        }
        rain.out = sunny;
    }
    if !rain.out {
        return;
    }
    let (objects, many) = things::objects();
    let is_there = |class: usize, (number, object, shows): (usize, usize, usize)| number < many && read::<usize>(objects, 8 * number) == object && things::class(object) == class && read::<usize>(object, TEMPLATE) == shows;
    let class = rain.class;
    rain.found.retain(|one| is_there(class, *one));
    if rain.steps % 6 == 0 {
        for (_, object, _) in &rain.found {
            things::call(HIDE, *object, &[YES]);
        }
    }
    let end = (rain.looking + LOOKS_FOR_RAIN).min(many);
    for number in rain.looking..end {
        let object = read::<usize>(objects, 8 * number);
        if object == 0 {
            continue;
        }
        let class = things::class(object);
        if class != rain.class {
            if rain.class != 0 || class == 0 || rain.others.contains(&class) {
                continue;
            }
            if things::text(class) != "ParticleSystemComponent" {
                rain.others.push(class);
                continue;
            }
            rain.class = class;
            rain.others = Vec::new();
        }
        let shows = read::<usize>(object, TEMPLATE);
        if shows != 0 && *rain.names.entry(shows).or_insert_with(|| things::text(shows).to_uppercase().starts_with(RAIN)) && !rain.found.iter().any(|one| one.1 == object) {
            rain.found.push((number, object, shows));
        }
    }
    rain.looking = end;
    if end >= many {
        rain.looking = 0;
        rain.names.clear();
    }
}

/// On the game's own time.
pub unsafe fn tick(seconds: f32) {
    if seconds > 0. {
        rain();
    }
    let Ok(mut all) = ALL.lock() else { return };
    let Some(all) = all.as_mut().filter(|all| !all.outs.is_empty() && seconds > 0.) else { return };
    let (objects, many) = things::objects();
    let end = (all.looking + LOOKS_AT).min(many);
    let stand: Vec<Option<Vector>> = all.outs.iter().map(|out| crate::shots::stands(out.who, all.own)).collect();
    for number in all.looking..end {
        let object = read::<usize>(objects, 8 * number);
        if object == 0 {
            continue;
        }
        let class = things::class(object);
        if class != all.class {
            if all.class != 0 || class == 0 || all.others.contains(&class) {
                continue;
            }
            if things::text(class) != "ParticleSystemComponent" {
                all.others.push(class);
                continue;
            }
            all.class = class;
            all.others = Vec::new();
        }
        let shows = read::<usize>(object, TEMPLATE);
        if shows == 0 {
            continue;
        }
        // An object's place in memory can be another one's later: the names are only kept for as long as they are needed.
        let name = all.names.entry(shows).or_insert_with(|| things::text(shows).to_uppercase());
        let middle = read::<Vector>(object, MIDDLE);
        let goes = all.outs.iter().zip(&stand).any(|(out, at)| out.names.iter().any(|one| one == name) && at.is_none_or(|at| far(at, middle) < out.radius));
        if goes {
            things::call(STOP, object, &[]);
            things::call(KILL, object, &[]);
            all.put_out += 1;
        }
    }
    all.looking = end;
    if end >= many {
        all.looking = 0;
        all.outs.iter_mut().for_each(|out| out.rounds -= 1);
        all.outs.retain(|out| out.rounds > 0);
        if all.outs.is_empty() {
            all.names.clear();
        }
    }
}

/// For checks.
pub fn said() -> String {
    let wet = WET.lock().ok().and_then(|rain| rain.as_ref().map(|rain| format!("DCUO's rain: out {}, {} of it found", rain.out, rain.found.len()))).unwrap_or_default();
    wet + &ALL.lock().ok().and_then(|all| all.as_ref().map(|all| format!("; embers: {} put out, {} waiting, of {} objects", all.put_out, all.outs.len(), unsafe { things::objects().1 }))).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_is_over_is_put_out_once() {
        // What was before the game started is not its business.
        told(&json!({"you": 2, "gone": [[1, 2, 6., ["FX_OLD"]]]}));
        told(&json!({"you": 2, "gone": [[1, 2, 6., ["FX_OLD"]], [2, 1, 6., ["FX_LIGHT_FAN_GREEN"]]]}));
        told(&json!({"you": 2, "gone": [[2, 1, 6., ["FX_LIGHT_FAN_GREEN"]]]}));
        let all = ALL.lock().unwrap();
        let outs = &all.as_ref().unwrap().outs;
        assert!(outs.len() == 1 && outs[0].who == 1 && outs[0].radius == 600. && outs[0].names == ["FX_LIGHT_FAN_GREEN"]);
    }
}
