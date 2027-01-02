//! The game's own time, as the server says it (`server/src/daytime.rs`): a day lasts two hours, everybody who plays has the same hour, and
//! the host can change it in either city. It gets dark over Metropolis, and light over Gotham: `ps_night` and `ps_day` in `shaders/effects.hlsl` do that, with the
//! lamps that really stand there (`tools/lamps.py`) and two skies (`tools/skies.py`).
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// How long a day lasts, in seconds.
const DAY: f64 = 120. * 60.;
pub const LAMPS: usize = 16;

/// Whether the light follows it, as the player set it: 0 it does, and as DCUO has it (always evening over Metropolis, always night over Gotham).
pub const CYCLE: u8 = 0;
pub const DCUOS: u8 = 3;

/// What the server said last: hour and whether time stands still, for Metropolis and Gotham; whether this player may change it; and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub cities: [(f32, bool); 2],
    pub host: bool,
    /// The weather for everybody: 0 it changes by itself, 1 clear, 2 rain, 3 a storm.
    pub weather: u8,
    when: u64,
}

static SAID: Mutex<Option<Said>> = Mutex::new(None);

pub fn told(said: &serde_json::Value) {
    let city = |n: usize| Some((said[n].as_f64()? as f32, said[n + 1].as_bool()?));
    if let (Some(one), Some(two), Ok(mut now)) = (city(0), city(2), SAID.lock()) {
        *now = Some(Said { cities: [one, two], host: said[4].as_bool().unwrap_or(false), weather: said[5].as_u64().unwrap_or(0).min(3) as u8, when: crate::inside::now() });
    }
}

pub fn said() -> Option<Said> {
    SAID.lock().ok().and_then(|said| *said)
}

/// Which city a map belongs to.
fn city(map: &str) -> Option<usize> {
    let map = map.to_ascii_uppercase();
    if map.starts_with("METROPOLIS/") { Some(0) } else if map.starts_with("GOTHAM/") { Some(1) } else { None }
}

/// The hour in that city, 0 to 24. Between two words of the server it goes on by itself.
pub fn hour_in(city: usize) -> f32 {
    if let Some(hour) = crate::snap::hour() {
        return hour;
    }
    said().map_or(12., |said| {
        let (hour, stands) = said.cities[city.min(1)];
        if stands { hour } else { (hour + (crate::inside::now().saturating_sub(said.when) as f64 / 1000. / DAY * 24.) as f32) % 24. }
    })
}

/// The hour where the hero is.
pub fn hour() -> f32 {
    hour_in(city(&crate::weather::map()).unwrap_or(0))
}

/// Hours and minutes, as a clock shows them.
pub fn now() -> (u32, u32) {
    let hour = hour();
    (hour as u32 % 24, (hour.fract() * 60.) as u32)
}

fn soft(from: f32, to: f32, x: f32) -> f32 {
    let x = ((x - from) / (to - from)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// How much of the day is there: 0 at night, 1 from morning to evening.
pub fn light(hour: f32) -> f32 {
    soft(5.2, 7., hour) * (1. - soft(18.4, 20.2, hour))
}

/// What the shader gets.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// Night over Metropolis; otherwise day over Gotham. And how much of it: none is night in Gotham, with lit windows.
    pub night: bool,
    pub much: f32,
    /// By day over Metropolis: how much of noon is there, and how much of the morning. Otherwise it is as DCUO has it.
    pub hours: Option<[f32; 2]>,
    /// How low the sun is, 0 to 1.
    pub low: f32,
    /// Whether there is a map of its houses.
    pub houses: bool,
    /// How far the sky has turned, in radians.
    pub turn: f32,
    /// Where the moon or the sun is, and how much light it gives.
    pub from: [f32; 4],
    /// The lamps near the camera, seen from there.
    pub lamps: [[f32; 4]; LAMPS],
}

/// Whether the sun shines over Gotham where the hero is, and the player sees it. DCUO's own rain stops then (`embers`).
pub fn is_sunny() -> bool {
    city(&crate::weather::map()) == Some(1) && crate::graphics::set().look.time != DCUOS && crate::graphics::set().on && light(hour()) > 0.35
}

/// How the sky of the night is turned, and where its moon is, in radians.
const NIGHT: f32 = 0.86;
const MOON: f32 = 3.63;

/// Where the sun is in its picture, around, in radians. That stands still as well.
const SUN: f32 = 0.612;

/// How high it is, in radians: as over Dakota at noon, low in the morning and in the evening.
fn sun_high(hour: f32) -> f32 {
    0.24 + 0.77 * ((hour - 5.) / 15.5 * std::f32::consts::PI).sin().max(0.)
}

type Lamps = HashMap<String, Vec<[f32; 4]>>;
static ALL: LazyLock<Lamps> = LazyLock::new(|| serde_json::from_str(include_str!("../../../server/world/lamps.json")).unwrap_or_default());

/// The nearest ones, seen from the camera. The last of them are faint, so that none comes or goes all at once.
fn near(all: &[[f32; 4]], camera: [f32; 3], ahead: [f32; 3]) -> [[f32; 4]; LAMPS] {
    // Those ahead count most.
    let centre: [f32; 3] = std::array::from_fn(|n| camera[n] / 100. + ahead[n] * 14.);
    let far = |lamp: &[f32; 4]| (0..3).map(|n| (lamp[n] - centre[n]).powi(2)).sum::<f32>().sqrt();
    let mut some: Vec<(f32, &[f32; 4])> = all.iter().map(|lamp| (far(lamp), lamp)).filter(|lamp| lamp.0 < 160.).collect();
    some.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = some.get(LAMPS).map_or(160., |lamp| lamp.0);
    let mut out = [[0., 0., -1e6, 0.]; LAMPS];
    for (to, (far, lamp)) in out.iter_mut().zip(&some) {
        let strong = ((last - far) / (0.22 * last)).clamp(0., 1.);
        *to = [lamp[0] * 100. - camera[0], lamp[1] * 100. - camera[1], lamp[2] * 100. - camera[2], if lamp[3] == 1. { -0.75 * strong } else { strong }];
    }
    out
}

/// What there is to change on this map at this hour. None: DCUO's own picture is right.
pub fn shown(map: &str, kind: u8, camera: [f32; 3], ahead: [f32; 3]) -> Option<Shown> {
    let city = city(map).filter(|_| kind != DCUOS)?;
    at(map, city == 0, hour_in(city), camera, ahead)
}

fn at(map: &str, night: bool, hour: f32, camera: [f32; 3], ahead: [f32; 3]) -> Option<Shown> {
    let day = light(hour);
    // By day Metropolis is as DCUO has it. At night Gotham is, but for the windows.
    let much = if night { 1. - day } else { day };
    let noon = soft(8.8, 10.5, hour) * (1. - soft(15., 17., hour));
    let morning = soft(7., 7.4, hour) * (1. - soft(8.8, 10.5, hour));
    let hours = (night && much < 0.004).then_some([noon, morning]);
    if hours.is_some_and(|[noon, morning]| noon + morning < 0.004) {
        return None;
    }
    // The sky of the night stands still, and the moon in it, as on a dome: one saw it slide.
    let (way, high) = if night { (MOON, 0.894) } else { (SUN, sun_high(hour)) };
    let ((s, c), (up, flat)) = (way.sin_cos(), high.sin_cos());
    let lamps = if night { ALL.get(&map.to_ascii_uppercase()).map_or([[0., 0., -1e6, 0.]; LAMPS], |all| near(all, camera, ahead)) } else { [[0., 0., -1e6, 0.]; LAMPS] };
    // The map of houses is of the first of Metropolis' maps.
    Some(Shown { night: night && hours.is_none(), much, hours, low: 1. - soft(0.35, 0.80, high), houses: night && map.to_ascii_uppercase().starts_with("METROPOLIS/MMET101"), turn: if night && hours.is_none() { NIGHT } else { 0. }, from: [c * flat, s * flat, up, 1.], lamps })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gets_dark_in_the_evening_and_light_in_the_morning() {
        assert_eq!([0., 3., 5., 12., 18., 20.5, 24.].map(light), [0., 0., 0., 1., 1., 0., 0.]);
        assert!((0.2..0.8).contains(&light(6.)) && (0.2..0.8).contains(&light(19.3)));
        // As the server says it, and a little later.
        told(&serde_json::json!([23.5, false, 12.0, true, true]));
        assert!((hour_in(0) - 23.5).abs() < 0.05 && hour_in(1) == 12. && said().unwrap().host);
    }

    #[test]
    fn each_city_has_its_other_half_of_the_day() {
        let on = |map: &str, night: bool, hour: f32| at(map, night, hour, [0.; 3], [1., 0., 0.]);
        let hours = |hour| on("METROPOLIS/MMET101/MMET101", true, hour).and_then(|shown| shown.hours);
        assert!(hours(13.) == Some([1., 0.]) && hours(7.5) == Some([0., 1.]) && on("METROPOLIS/MMET101/MMET101", true, 17.6).is_none() && on("GOTHAM/MGOT101/MGOT101", false, 23.).is_some_and(|night| night.much == 0.));
        let (night, day) = (on("METROPOLIS/MMET101/MMET101", true, 23.).unwrap(), on("Gotham/MGOT101/MGOT101", false, 13.).unwrap());
        assert!(night.night && night.much == 1. && !day.night && day.much == 1.);
        assert!([night.from, day.from].iter().all(|from| ((from[0] * from[0] + from[1] * from[1] + from[2] * from[2]).sqrt() - 1.).abs() < 1e-4 && from[2] > 0.4));
        // The night's sky stands still.
        let later = on("METROPOLIS/MMET101/MMET101", true, 2.).unwrap();
        assert!(on("GOTHAM/MGOT101/MGOT101", false, 7.5).unwrap().low > day.low + 0.3, "the morning is not the noon");
        assert!(night.houses && later.turn == night.turn && later.from == night.from);
        assert!(shown("METROPOLIS/MMET101/MMET101", DCUOS, [0.; 3], [1., 0., 0.]).is_none() && shown("INSTANCES/X/X", CYCLE, [0.; 3], [1., 0., 0.]).is_none());
        assert_eq!((city("Gotham/MGOT101/MGOT101"), city("METROPOLIS/X/X"), city("ELSEWHERE/METROPOLIS/X")), (Some(1), Some(0), None));
    }

    #[test]
    fn the_lamps_of_metropolis_are_there_and_the_nearest_shine() {
        let all = &ALL["METROPOLIS/MMET101/MMET101"];
        assert!(all.len() > 2000, "{}", all.len());
        let one = all[1000];
        let camera = [one[0] * 100. - 1400., one[1] * 100., one[2] * 100.];
        let some = near(all, camera, [1., 0., 0.]);
        assert!((some[0][0] - 1400.).abs() < 1. && some[0][1].abs() < 1. && some[0][3].abs() > 0.7, "{:?}", some[0]);
        assert!(some[LAMPS - 1][3].abs() < 0.6);
    }
}
