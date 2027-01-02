//! Weather: how much it rains, how wet the ground is, where the wind blows, and when lightning strikes. `ps_weather` in
//! `shaders/effects.hlsl` draws it and `sound` lets it be heard.
//!
//! The host says what it does, for everybody (`clock::said`). "Changing" weather follows the clock, so everybody who plays has the same. Under a roof it stops: `seen` hears now and
//! then how much sky and distance there is in the picture. In Metropolis it rains half as often as in Gotham (`over`).
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// How long one kind of weather lasts when it changes by itself, in seconds.
const SPELL: f64 = 420.;

/// What the shader and the sound get.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Shown {
    pub rain: f32,
    pub wet: f32,
    /// Sideways, as a share of how fast rain falls, along the world's x and y.
    pub wind: [f32; 2],
    pub flash: f32,
    /// The bolt itself: which way it strikes (the world's x and y), what makes its shape, and how bright it is now.
    pub bolt: [f32; 3],
    pub strike: f32,
    /// How far the wind has carried things by now, in the game's units; last: the same for gusts of rain, as a turn.
    pub blown: [f32; 3],
    pub time: f32,
    /// The colour of the sky and of far haze, as light.
    pub sky: [f32; 3],
    /// 1 outside, 0 under a roof.
    pub outside: f32,
    /// Seconds since the last thunder began, for the sound.
    pub thunder: f32,
}

const CLEAR: u8 = 4;

struct Weather {
    now: Shown,
    /// When the next lightning strikes, and how far away.
    strikes: f32,
    away: f32,
    since: f32,
    out: f32,
}

static NOW: Mutex<Weather> = Mutex::new(Weather::NEW);
/// The hero is in Metropolis.
static BRIGHT_CITY: AtomicBool = AtomicBool::new(false);
/// Which way the camera looks: lightning strikes where it can be seen, or beside.
static LOOKS: Mutex<[f32; 2]> = Mutex::new([1., 0.]);

/// The map the hero is on, by its name in the game's files.
pub fn over(map: &str) {
    if let Ok(mut now) = MAP.lock() {
        if *now != map {
            *now = map.to_owned();
        }
    }
    BRIGHT_CITY.store(map.to_ascii_uppercase().contains("METROPOLIS"), Relaxed);
}

static MAP: Mutex<String> = Mutex::new(String::new());

/// The map the hero is on.
pub fn map() -> String {
    MAP.lock().map(|map| map.clone()).unwrap_or_default()
}

/// Somebody is about who brings a storm along.
static STORMS: AtomicBool = AtomicBool::new(false);

/// And how hard it blows then, in thousandths.
static GALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn gale(much: f32) {
    GALE.store((much.clamp(0., 1.) * 1000.) as u32, Relaxed);
}

pub fn storms(yes: bool) {
    STORMS.store(yes, Relaxed);
}

pub fn is_storm() -> bool {
    STORMS.load(Relaxed)
}

pub fn looking(ahead: [f32; 3]) {
    if let Ok(mut looks) = LOOKS.lock() {
        *looks = [ahead[0], ahead[1]];
    }
}

/// A number between 0 and 1 that is always the same for the same place.
fn chance(place: f64) -> f32 {
    let x = (place * 12.9898).sin() * 43758.5453;
    (x - x.floor()) as f32
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// How hard it rains at this time of the clock: mostly not at all, sometimes a storm. `half`: every second time it would
/// rain it does not.
fn by_the_clock(seconds: f64, half: bool) -> f32 {
    let of = |spell: f64| match chance(spell) {
        _ if half && chance(spell * 7. + 3.) < 0.5 => 0.,
        dice if dice < 0.45 => 0.,
        dice if dice < 0.62 => 0.3,
        dice if dice < 0.88 => 0.65,
        _ => 1.,
    };
    let (spell, share) = ((seconds / SPELL).floor(), (seconds / SPELL).fract() as f32);
    // One goes over into the next in the last fifth.
    of(spell) + (of(spell + 1.) - of(spell)) * soft((share - 0.8) / 0.2)
}

impl Weather {
    const NEW: Weather = Weather { now: Shown { rain: 0., wet: 0., wind: [0., 0.], flash: 0., bolt: [1., 0., 0.], strike: 0., blown: [0.; 3], time: 0., sky: [0.12, 0.14, 0.17], outside: 0., thunder: 1000. }, strikes: 9., away: 0., since: 1000., out: 0. };

    /// `kind`: 0 somebody wants to see no weather, 1 it changes, 2 rain, 3 storm, 4 clear: then what is wet dries.
    fn step(&mut self, kind: u8, clock: f64, seconds: f32, half: bool, looks: [f32; 2]) {
        let wanted = match kind {
            0 => 0.,
            1 => by_the_clock(clock, half),
            2 => 0.65,
            CLEAR => 0.,
            _ => 1.,
        };
        let now = &mut self.now;
        let toward = |from: f32, to: f32, pace: f32| from + (to - from) * (1. - (-pace * seconds).exp());
        now.outside = toward(now.outside, self.out, if self.out > now.outside { 1.2 } else { 0.9 });
        now.rain = toward(now.rain, wanted, 0.5);
        // The ground gets wet quickly and dries slowly; without weather at all it is dry at once.
        now.wet = if kind == 0 { toward(now.wet, 0., 1.5) } else { toward(now.wet, (wanted * 1.7).min(1.), if wanted * 1.7 > now.wet { 0.14 } else if kind == CLEAR { 0.05 } else { 0.012 }) };
        now.time = (now.time + seconds) % 3600.;
        let t = f64::from(now.time);
        // Gusts on top of a wind that turns slowly.
        let gust = (0.5 + 0.5 * (t * 0.37).sin()) * (0.6 + 0.4 * (t * 1.13 + 2.).sin()).max(0.);
        let (way, much) = (clock / 900., 0.05 + 0.42 * now.rain * now.rain + 0.55 * now.rain * gust as f32);
        // A boss brings a gale along, whatever else the weather does.
        let much = much + 1.1 * GALE.load(Relaxed) as f32 / 1000. * (0.7 + 0.3 * gust as f32);
        now.wind = [way.cos() as f32 * much, way.sin() as f32 * much];
        // Never back within an evening: what the wind carries would jump.
        for (blown, wind) in now.blown.iter_mut().zip([now.wind[0] * 1700., now.wind[1] * 1700., 0.25 + now.rain]) {
            *blown = (*blown + wind * seconds) % 4e6;
        }
        // In a storm it strikes again and again, in heavy rain now and then.
        self.strikes -= seconds * if now.rain > 0.85 { 1. } else if now.rain > 0.55 { 0.22 } else { 0. };
        self.since += seconds;
        if self.strikes <= 0. {
            self.strikes = 2.5 + 9. * chance(t);
            self.away = 0.15 + 2.6 * chance(t + 5.);
            self.since = 0.;
            let turn = f64::from(looks[1]).atan2(f64::from(looks[0])) + (f64::from(chance(t + 9.)) - 0.5) * 1.5;
            now.bolt = [turn.cos() as f32, turn.sin() as f32, 1. + 60. * chance(t + 13.)];
        }
        // Two flickers and an afterglow.
        let s = self.since;
        let flicker = (1. - (s / 0.09)).max(0.) + 0.8 * (1. - ((s - 0.16).abs() / 0.07)).max(0.);
        now.flash = (flicker + 0.25 * (-s * 5.).exp()) * (1. - 0.25 * self.away).max(0.2) * now.outside;
        // The bolt stays in the eye a little longer than its light.
        now.strike = (flicker + 0.55 * (-s * 6.).exp()).min(1.4);
        if s > 3. {
            (now.flash, now.strike) = (0., 0.);
        }
        now.thunder = s - self.away;
    }
}

/// Whether the weather is our own, or the host wants none: DCUO's rain in Gotham stays away then.
static OURS: AtomicBool = AtomicBool::new(false);

pub fn is_ours() -> bool {
    OURS.load(Relaxed)
}

/// Called once a picture. `kind`: whether the player wants to see it at all.
pub fn tick(kind: u8, seconds: f32) {
    // Rain or a storm that the host made is for everybody.
    let kind = if crate::clock::said().is_some_and(|said| said.weather >= 2) { kind.max(1) } else { kind };
    OURS.store(kind > 0 || crate::clock::said().is_some_and(|said| said.weather == 1), Relaxed);
    // Whoever wants no weather gets none by itself. Otherwise it is as the host has it, and a storm comes along with who brings one.
    let kind = match crate::clock::said().map_or(0, |said| said.weather) {
        _ if kind == 0 => 0,
        _ if STORMS.load(Relaxed) => 3,
        0 => 1,
        1 => CLEAR,
        other => other,
    };
    let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |since| since.as_secs_f64());
    if let Ok(mut now) = NOW.lock() {
        now.step(kind, clock, seconds, BRIGHT_CITY.load(Relaxed), LOOKS.lock().map_or([1., 0.], |looks| *looks));
    }
}

/// What a few places of the picture show: the colour of the sky or the haze, and the share of them that is sky or so far
/// away that this can be no room.
pub fn seen(sky: Option<[f32; 3]>, open: f32) {
    if let Ok(mut now) = NOW.lock() {
        if let Some(sky) = sky {
            for (old, new) in now.now.sky.iter_mut().zip(sky) {
                *old += (new - *old) * 0.12;
            }
        }
        // Looking at the ground shows no sky either, so a roof is only believed after a while.
        now.out = if open > 0.03 { 1. } else { (now.out - 0.035).max(0.) };
    }
}

pub fn now() -> Shown {
    // For the test program: "rain,wet,flash,time". With a flash comes a bolt ahead of its camera.
    static TEST: std::sync::LazyLock<Option<Shown>> = std::sync::LazyLock::new(|| {
        let said = std::env::var("DCUO_WEATHER").ok()?;
        let four: Vec<f32> = said.split(',').filter_map(|word| word.parse().ok()).collect();
        let [rain, wet, flash, time] = four[..] else { return None };
        Some(Shown { rain, wet, flash, time, wind: [0.55 * rain, 0.25 * rain], sky: [0.25, 0.32, 0.42], outside: 1., thunder: 100., bolt: [0.02, 0.9998, 23.], strike: flash.min(1.) * 1.2, blown: [time * 600., time * 300., time * 0.9] })
    });
    (*TEST).unwrap_or_else(|| NOW.lock().map(|now| now.now).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_rains_gets_wet_and_dries() {
        let mut weather = Weather::NEW;
        weather.out = 1.;
        let run = |weather: &mut Weather, kind: u8, seconds: u32| {
            let mut flashes = 0;
            for _ in 0..seconds * 30 {
                let before = weather.now.bolt;
                weather.step(kind, 1e9, 1. / 30., false, [0., 1.]);
                flashes += u32::from(before != weather.now.bolt);
            }
            flashes
        };
        run(&mut weather, 0, 20);
        assert!(weather.now.rain < 0.01 && weather.now.wet < 0.01);
        let some = run(&mut weather, 2, 120);
        assert!(weather.now.rain > 0.6 && weather.now.wet > 0.9);
        let many = run(&mut weather, 3, 120);
        assert!(some < 5 && many >= 10, "{some} {many}");
        assert!(weather.now.wind.iter().all(|wind| wind.abs() < 1.1) && weather.now.flash < 3.);
        // It strikes about where the camera looks.
        assert!(weather.now.bolt[1] > 0.7 && (weather.now.bolt[0].hypot(weather.now.bolt[1]) - 1.).abs() < 1e-3);
        // Dry again at once when somebody turns it off.
        run(&mut weather, 0, 12);
        assert!(weather.now.wet < 0.01 && weather.now.rain < 0.01);
    }

    #[test]
    fn the_clock_brings_all_kinds_of_weather_without_jumps() {
        let all: Vec<f32> = (0..200_000).map(|n| by_the_clock(1.79e9 + f64::from(n), false)).collect();
        let share = |of: &dyn Fn(f32) -> bool| all.iter().filter(|rain| of(**rain)).count() as f32 / all.len() as f32;
        assert!((0.25..0.65).contains(&share(&|rain| rain < 0.01)) && share(&|rain| rain > 0.95) > 0.03, "{} {}", share(&|rain| rain < 0.01), share(&|rain| rain > 0.95));
        assert!(all.windows(2).all(|two| (two[0] - two[1]).abs() < 0.05));
        // In Metropolis half of it, over months.
        let rains = |half: bool| (0..60_000).filter(|n| by_the_clock(1.79e9 + f64::from(*n) * SPELL, half) > 0.01).count() as f32;
        assert!((0.45..0.55).contains(&(rains(true) / rains(false))), "{} {}", rains(true), rains(false));
    }
}
