//! What time it is in the two cities, and whether it rains. The host's server has it: a day lasts two hours, the host can make it any hour in either city,
//! let time stand still there, and say what the weather does for everybody. The servers of the others hear it from the host's (`peers`), and every layer shows what its server says.
use crate::store::Store;
use crate::{clock, peers};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// How long a day lasts, in seconds.
pub const DAY: f64 = 120. * 60.;
/// What the host can make of the weather: it changes by itself, it is clear, it rains, a storm.
pub const WEATHERS: u8 = 4;
pub const CITIES: [&str; 2] = ["Metropolis", "Gotham"];
/// The first player owns the server.
const HOST: u8 = 1;

/// The hour it was in a city at some moment of the server's clock, and whether time stands still there.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug, Default)]
pub struct City {
    pub hour: f64,
    pub since: f64,
    pub stands: bool,
}

pub type Time = [City; 2];

impl City {
    /// The hour it is there now, 0 to 24.
    pub fn now(&self, now: f64) -> f64 {
        if self.stands { self.hour } else { (self.hour + (now - self.since) / DAY * 24.).rem_euclid(24.) }
    }
}

pub fn is_host() -> bool {
    peers::who() == HOST
}

/// What this server itself knows. Both cities have the same time until somebody changes one.
pub fn own(store: &Store) -> Time {
    let mut out = Time::default();
    for (city, hour, since, stands) in store.rows::<(i64, f64, f64, bool)>("SELECT city,hour,since,stands FROM day_time", []) {
        if let Some(one) = usize::try_from(city).ok().and_then(|city| out.get_mut(city)) {
            *one = City { hour, since, stands };
        }
    }
    out
}

/// What counts: the host's.
pub fn now(store: &Store) -> Time {
    if is_host() { own(store) } else { peers::time_of(HOST).unwrap_or_else(|| own(store)) }
}

/// For the layer: hour and whether it stands still, for both cities; and whether this player may change it.
pub fn said(store: &Store) -> Value {
    let now_ = clock::now();
    let [one, two] = now(store).map(|city| ((city.now(now_) * 1000.).round() / 1000., city.stands));
    json!([one.0, one.1, two.0, two.1, is_host(), weather(store)])
}

/// The weather as this server itself has it.
pub fn own_weather(store: &Store) -> u8 {
    store.rows::<(i64,)>("SELECT kind FROM day_weather WHERE id=1", []).first().map_or(0, |one| one.0.clamp(0, i64::from(WEATHERS) - 1) as u8)
}

/// What counts: the host's.
pub fn weather(store: &Store) -> u8 {
    if is_host() { own_weather(store) } else { peers::weather_of(HOST).unwrap_or_else(|| own_weather(store)) }
}

/// The host lets it rain for everybody, or stops it.
pub fn change_weather(store: &Store, kind: u8) -> Result<(), String> {
    if !is_host() {
        return Err("only the host can change the weather".into());
    }
    if kind >= WEATHERS {
        return Err("there is no such weather".into());
    }
    store.run("INSERT OR REPLACE INTO day_weather VALUES (1,?)", rusqlite::params![kind]);
    Ok(())
}

/// The host makes it another hour there, or stops time, or lets it go on.
pub fn change(store: &Store, city: usize, hour: Option<f64>, stands: Option<bool>) -> Result<(), String> {
    if !is_host() {
        return Err("only the host can change the time".into());
    }
    let (time, now) = (own(store), clock::now());
    let was = time.get(city).ok_or("there is no such city")?;
    let hour = hour.filter(|hour| hour.is_finite()).map_or_else(|| was.now(now), |hour| hour.rem_euclid(24.));
    store.run("INSERT OR REPLACE INTO day_time VALUES (?,?,?,?)", rusqlite::params![city as i64, hour, now, stands.unwrap_or(was.stands)]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_sets_the_hour_of_either_city() {
        let store = Store::open(std::path::Path::new(":memory:")).unwrap();
        let hours = || now(&store).map(|city| city.now(clock::now()));
        let [one, two] = hours();
        assert!((one - two).abs() < 0.01 && (0. ..24.).contains(&one), "both cities begin with the same time");
        change(&store, 1, Some(23.), None).unwrap();
        let [same, late] = hours();
        assert!((late - 23.).abs() < 0.05 && ((same - one).rem_euclid(24.)) < 0.05);
        // It stands still at noon, and goes on from there.
        change(&store, 0, Some(12.), Some(true)).unwrap();
        let time = now(&store)[0];
        assert_eq!((time.now(clock::now() + 5000.), time.stands), (12., true));
        change(&store, 0, None, Some(false)).unwrap();
        let time = now(&store)[0];
        assert!((time.now(time.since + DAY / 4.) - 18.).abs() < 1e-6);
        assert!((City { hour: 23., since: 0., stands: false }.now(DAY / 12.) - 1.).abs() < 1e-6, "past midnight");
        assert!(change(&store, 2, Some(1.), None).is_err());
        let said = said(&store);
        assert_eq!((said.as_array().unwrap().len(), said[4].as_bool(), said[5].as_u64()), (6, Some(true), Some(0)));
        change_weather(&store, 2).unwrap();
        assert!(weather(&store) == 2 && change_weather(&store, 9).is_err());
    }
}
