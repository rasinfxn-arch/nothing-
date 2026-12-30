//! Work in the city besides fighting, for playing a role: parcels to bring somewhere in time, people who need first aid, and a race through
//! rings in the sky. One takes it up with the phone (the layer's `phone`), and it goes on, one after the other, until one has enough.
//!
//! Where: the benches of the city (`roles::SEATS`) are where people are, and how high everything is is known (`heights`).
use crate::arena::{self, Sort};
use crate::conn::Conn;
use crate::patrol::{self, far};
use crate::store::Store;
use crate::{clock, heights, roles};
use rusqlite::params;
use serde_json::{json, Value as Json};
use std::rc::Rc;

/// The best time of each hero for each city's race, in seconds, and how much was done.
const DONE: (&str, &str) = ("jobs_done", "(slot INTEGER NOT NULL, job TEXT NOT NULL, times INTEGER NOT NULL DEFAULT 0, best REAL, PRIMARY KEY (slot, job))");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Courier,
    Medic,
    Race,
}

/// (what the phone calls it, what it is called here)
pub const JOBS: [(Job, &str, &str); 3] = [(Job::Courier, "courier", "Courier"), (Job::Medic, "medic", "First Responder"), (Job::Race, "race", "Sky Race")];

/// Meters: how far away the next place is, and how near one has to get.
const AWAY: std::ops::Range<f64> = 90.0..420.;
const THERE: f64 = 4.5;
/// Rings: how many, how far apart, how wide, and how high over everything.
const RINGS: usize = 10;
const APART: std::ops::Range<f64> = 90.0..260.;
pub const RING: f64 = 11.;
const OVER: std::ops::Range<f64> = 14.0..48.;
/// Seconds one kneels beside somebody who is hurt.
const HELPS: f64 = 3.2;
/// How fast a parcel has to be, in meters a second as the crow flies, and seconds on top of that.
const PACE: f64 = 9.;
const SPARE: f64 = 22.;

enum Step {
    /// To a place, for a parcel.
    Fetch,
    /// And with it to another before then.
    Bring { until: f64, from: [f64; 3] },
    /// To somebody who lies there, by its number in the city; and since when the hero helps.
    Help { who: Option<i64>, since: Option<f64> },
    /// Through the rings, from when on; and which is next.
    Fly { began: Option<f64>, next: usize },
}

struct Now {
    job: Job,
    map: Vec<u8>,
    at: [f64; 3],
    step: Step,
    rings: Vec<[f64; 3]>,
}

pub struct Jobs {
    store: Rc<Store>,
    now: Option<Now>,
    note: Option<(String, f64)>,
    looked: f64,
    streak: i64,
}

/// What came of a tick.
#[derive(Default, PartialEq, Debug)]
pub struct Paid {
    pub cash: i64,
    pub might: i64,
    /// The hero makes this move (`roles::place`).
    pub pose: Option<&'static str>,
}

fn high(a: [f64; 3], b: [f64; 3]) -> f64 {
    far(a, b).hypot(a[2] - b[2])
}

/// One of some, another one every time.
fn any<T: Copy>(all: &[T]) -> Option<T> {
    (!all.is_empty()).then(|| all[(clock::roll() * all.len() as f64) as usize % all.len()])
}

/// Where people are on a map, so far from a place.
fn spots(map: &str, from: [f64; 3], away: std::ops::Range<f64>) -> Vec<[f64; 3]> {
    roles::SEATS.get(map).into_iter().flatten().map(patrol::before).filter(|spot| away.contains(&far(*spot, from))).collect()
}

/// The rings of a race that begins there: each over the roofs, and none straight back where one came from.
fn rings(map: &str, from: [f64; 3]) -> Vec<[f64; 3]> {
    let Some(city) = heights::of(map) else { return Vec::new() };
    let (mut out, mut last, mut way): (Vec<[f64; 3]>, [f64; 3], f64) = (Vec::new(), from, clock::roll() * std::f64::consts::TAU);
    for _ in 0..600 {
        if out.len() == RINGS {
            break;
        }
        let turn = way + (clock::roll() - 0.5) * 2.4;
        let goes = APART.start + (APART.end - APART.start) * clock::roll();
        let (x, y) = (last[0] + goes * turn.cos(), last[1] + goes * turn.sin());
        // Over the highest there is around it, or one could not fly through.
        let around = [(0., 0.), (12., 0.), (-12., 0.), (0., 12.), (0., -12.)].into_iter().map(|(a, b)| city.top(x + a, y + b)).collect::<Option<Vec<f64>>>();
        let Some(top) = around.map(|tops| tops.into_iter().fold(f64::MIN, f64::max)) else {
            // The edge of the city: turn round.
            way += 1.1;
            continue;
        };
        last = [x, y, top + OVER.start + (OVER.end - OVER.start) * clock::roll()];
        way = turn;
        out.push(last);
    }
    out
}

impl Jobs {
    pub fn new(store: Rc<Store>) -> Self {
        store.tables(&[DONE]);
        Self { store, now: None, note: None, looked: 0., streak: 0 }
    }

    fn tell(&mut self, what: String, seconds: f64) {
        self.note = Some((what, clock::now() + seconds));
    }

    fn here(conn: &Conn) -> Option<(Vec<u8>, String, [f64; 3])> {
        let location = conn.location.as_ref().filter(|_| conn.hero_sent)?;
        Some((location.map.clone(), String::from_utf8_lossy(&location.map).to_uppercase(), location.at.map(|bits| f64::from(f32::from_bits(bits)))))
    }

    /// Takes up a job, or none.
    pub fn take(&mut self, name: Option<&str>, conn: &Conn) -> Result<(), String> {
        self.leave();
        let Some(name) = name else {
            self.tell("You clock out.".into(), 3.);
            return Ok(());
        };
        let job = JOBS.iter().find(|job| job.1 == name).ok_or("there is no such job")?.0;
        self.streak = 0;
        self.next(job, conn)
    }

    fn leave(&mut self) {
        if let Some(Now { step: Step::Help { who: Some(who), .. }, .. }) = self.now.take() {
            patrol::remove(&self.store, who);
        }
    }

    fn next(&mut self, job: Job, conn: &Conn) -> Result<(), String> {
        let (map, name, at) = Self::here(conn).ok_or("nobody is in the world")?;
        let none = "there is no work here: go to Metropolis or Gotham";
        let (to, step, rings) = match job {
            Job::Race => {
                let rings = rings(&name, at);
                (*rings.first().filter(|_| rings.len() == RINGS).ok_or(none)?, Step::Fly { began: None, next: 0 }, rings)
            }
            _ => {
                let to = any(&spots(&name, at, AWAY)).or_else(|| any(&spots(&name, at, 25.0..1500.))).ok_or(none)?;
                (to, if job == Job::Courier { Step::Fetch } else { Step::Help { who: None, since: None } }, Vec::new())
            }
        };
        self.tell(match job {
            Job::Courier => "New order: pick up the parcel.",
            Job::Medic => "Emergency call: somebody is hurt!",
            Job::Race => "Fly through the first ring to start the clock!",
        }.into(), 5.);
        self.now = Some(Now { job, map, at: to, step, rings });
        Ok(())
    }

    fn done(&self, job: &str, best: Option<f64>) {
        self.store.run("INSERT INTO jobs_done VALUES (?,?,1,?) ON CONFLICT(slot,job) DO UPDATE SET times=times+1, best=CASE WHEN excluded.best IS NULL THEN best WHEN best IS NULL THEN excluded.best ELSE MIN(best,excluded.best) END", params![self.store.slot(), job, best]);
    }

    /// Ten times a second.
    pub fn tick(&mut self, conn: &Conn) -> Paid {
        let (now, mut paid) = (clock::now(), Paid::default());
        if now - self.looked < 0.09 {
            return paid;
        }
        self.looked = now;
        self.note = self.note.take().filter(|note| now < note.1);
        let Some((map, name, at)) = Self::here(conn) else { return paid };
        let Some(mut work) = self.now.take() else { return paid };
        if work.map != map {
            if let Step::Help { who: Some(who), .. } = work.step {
                patrol::remove(&self.store, who);
            }
            self.tell("You left the city, and the job.".into(), 4.);
            return paid;
        }
        let near = high(at, work.at) < THERE;
        let mut over = false;
        match &mut work.step {
            Step::Fetch if near => {
                let Some(to) = any(&spots(&name, at, AWAY)) else { return paid };
                let seconds = far(at, to) / PACE + SPARE;
                (work.at, work.step) = (to, Step::Bring { until: now + seconds, from: at });
                paid.pose = Some("gives");
                self.tell(format!("Got the parcel. You have {seconds:.0} seconds!"), 5.);
            }
            Step::Bring { until, from } => {
                if now > *until {
                    self.streak = 0;
                    self.tell("Too late: they sent it back.".into(), 5.);
                    over = true;
                } else if near {
                    self.streak += 1;
                    let left = *until - now;
                    paid.cash = 120 + (far(*from, work.at) * 0.9) as i64 + (left * 4.) as i64 + 40 * self.streak.min(10);
                    (paid.might, paid.pose) = (15, Some("gives"));
                    self.done("courier", None);
                    self.tell(format!("Delivered with {left:.0} s to spare! +${}{}", paid.cash, if self.streak > 1 { format!("  ({} in a row)", self.streak) } else { String::new() }), 5.);
                    over = true;
                }
            }
            Step::Help { who, since } => {
                // Whoever comes by the menu finds an empty street: everybody was sent away.
                *who = who.filter(|who| patrol::place(&self.store, *who).is_some());
                if who.is_none() && far(at, work.at) < 200. {
                    let angle = clock::roll() * std::f64::consts::TAU;
                    *who = patrol::somebody().and_then(|body| arena::place(&self.store, (body, 0), Sort::Dummy, 1, work.at, angle, "Hurt Citizen").ok());
                    // One of the city's people, and nobody's enemy.
                    if let Some(who) = who {
                        arena::flees(&self.store, *who);
                    }
                }
                match since {
                    None if near => {
                        *since = Some(now);
                        paid.pose = Some("arrest");
                        self.tell("Hold still, help is here...".into(), HELPS);
                    }
                    Some(_) if !near => *since = None,
                    Some(began) if now - *began > HELPS => {
                        (paid.cash, paid.might) = (260, 25);
                        if let Some(who) = who {
                            patrol::remove(&self.store, *who);
                        }
                        self.done("medic", None);
                        self.tell("\"Thank you, hero!\"  +$260".into(), 5.);
                        over = true;
                    }
                    _ => {}
                }
            }
            Step::Fly { began, next } if high(at, work.at) < RING => {
                if *next == 0 {
                    *began = Some(now);
                }
                *next += 1;
                match work.rings.get(*next) {
                    Some(ring) => work.at = *ring,
                    None => {
                        let took = now - began.unwrap_or(now);
                        let before = self.store.one::<(Option<f64>,)>("SELECT best FROM jobs_done WHERE slot=? AND job=?", params![self.store.slot(), format!("race {name}")]).and_then(|row| row.0);
                        let record = before.is_none_or(|before| took < before);
                        let long: f64 = work.rings.windows(2).map(|two| high(two[0], two[1])).sum();
                        paid.cash = 300 + ((long / took.max(1.)) * 12.) as i64 + if record { 250 } else { 0 };
                        paid.might = 40;
                        self.done(&format!("race {name}"), Some(took));
                        self.tell(format!("Finished in {took:.1} s! +${}{}", paid.cash, if record { "  NEW RECORD!" } else { "" }), 7.);
                        // One race is one race.
                        return paid;
                    }
                }
            }
            _ => {}
        }
        let job = work.job;
        self.now = Some(work);
        if over && self.next(job, conn).is_err() {
            self.now = None;
        } else if over {
            // What was just won is worth reading; the next order can be seen.
            self.note = self.note.take().map(|note| if paid.cash > 0 { (format!("+${}  {}", paid.cash, note.0), note.1) } else { note });
        }
        paid
    }

    /// What the layer shows: the job, what to do, where, whether that is a ring (then the one after it), and the seconds left or gone.
    pub fn said(&self) -> Json {
        let now = clock::now();
        let work = self.now.as_ref().map(|work| {
            let (what, clock, after) = match &work.step {
                Step::Fetch => ("Pick up the parcel".to_owned(), None, None),
                Step::Bring { until, .. } => ("Bring the parcel in time".to_owned(), Some((until - now).max(0.)), None),
                Step::Help { since, .. } => (if since.is_some() { "Stay with them" } else { "Get to the hurt citizen" }.to_owned(), None, None),
                Step::Fly { began, next } => (format!("Ring {} of {RINGS}", next + 1), began.map(|began| now - began), work.rings.get(next + 1)),
            };
            let name = JOBS.iter().find(|job| job.0 == work.job).map_or("", |job| job.2);
            json!([name, what, work.at, work.job == Job::Race, after, clock])
        });
        json!({"job": work, "note": self.note.as_ref().map(|note| &note.0)})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Location;

    #[test]
    fn a_day_at_work() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world.clone());
        if !world.join("baked/cast.json.gz").is_file() {
            return;
        }
        let path = std::env::temp_dir().join(format!("jobs-check-{}.sqlite3", std::process::id()));
        let store = Rc::new(Store::open(&path).unwrap());
        store.character(2);
        let (mut jobs, mut conn) = (Jobs::new(store.clone()), Conn::new(20904, 1, 0.));
        conn.hero_sent = true;
        let put = |conn: &mut Conn, map: &str, at: [f64; 3]| conn.location = Some(Location { map: map.as_bytes().to_vec(), at: at.map(|part| (part as f32).to_bits()), facing: [1f32.to_bits(), 0, 0] });
        let city = "METROPOLIS/MMET101/MMET101";
        put(&mut conn, "HIDEOUTS/MHDT0110/MHDT0110", [0.; 3]);
        assert!(jobs.take(Some("courier"), &conn).is_err() && jobs.take(Some("king"), &conn).is_err());
        let start = [571.5, -361.5, 0.2];
        put(&mut conn, city, start);
        let tick = |jobs: &mut Jobs, conn: &Conn| {
            jobs.looked = 0.;
            jobs.tick(conn)
        };
        // A parcel: fetched, and brought in time.
        jobs.take(Some("courier"), &conn).unwrap();
        let first = jobs.now.as_ref().unwrap().at;
        assert!(AWAY.contains(&far(first, start)) && tick(&mut jobs, &conn) == Paid::default());
        put(&mut conn, city, first);
        assert_eq!(tick(&mut jobs, &conn).pose, Some("gives"));
        let to = jobs.now.as_ref().unwrap().at;
        assert!(far(first, to) > 80. && jobs.said()["job"][5].as_f64().unwrap() > SPARE);
        put(&mut conn, city, to);
        let paid = tick(&mut jobs, &conn);
        assert!(paid.cash > 200 && paid.might > 0 && matches!(jobs.now.as_ref().unwrap().step, Step::Fetch), "{paid:?}");
        // The next one comes too late.
        let at = jobs.now.as_ref().unwrap().at;
        put(&mut conn, city, at);
        tick(&mut jobs, &conn);
        if let Step::Bring { until, .. } = &mut jobs.now.as_mut().unwrap().step {
            *until = 0.;
        }
        assert_eq!((tick(&mut jobs, &conn), jobs.streak), (Paid::default(), 0));
        // Somebody is hurt: it lies there once one is near, and is gone when it was helped.
        jobs.take(Some("medic"), &conn).unwrap();
        let at = jobs.now.as_ref().unwrap().at;
        put(&mut conn, city, at);
        assert_eq!(tick(&mut jobs, &conn).pose, Some("arrest"));
        let Step::Help { who: Some(who), since } = &mut jobs.now.as_mut().unwrap().step else { panic!("nobody is hurt") };
        let who = *who;
        *since = Some(0.);
        assert!(patrol::place(&store, who).is_some());
        assert_eq!(tick(&mut jobs, &conn).cash, 260);
        assert!(patrol::place(&store, who).is_none());
        // The race, in both cities: through every ring, none of them inside a house.
        for city in [city, "GOTHAM/MGOT101/MGOT101"] {
            let begin = if city.starts_with("G") { [345.8, 172.6, 0.35] } else { start };
            put(&mut conn, city, begin);
            jobs.take(Some("race"), &conn).unwrap();
            let rings = jobs.now.as_ref().unwrap().rings.clone();
            assert!(rings.len() == RINGS && rings.iter().all(|ring| heights::of(city).unwrap().top(ring[0], ring[1]).unwrap() + 10. < ring[2]), "{city}");
            let mut last = Paid::default();
            for ring in rings {
                put(&mut conn, city, ring);
                last = tick(&mut jobs, &conn);
            }
            assert!(last.cash >= 550 && jobs.now.is_none(), "{last:?}");
        }
        // Another map: that is the end of it.
        put(&mut conn, city, start);
        jobs.take(Some("courier"), &conn).unwrap();
        put(&mut conn, "GOTHAM/MGOT101/MGOT101", start);
        tick(&mut jobs, &conn);
        assert!(jobs.now.is_none() && jobs.said()["job"].is_null());
        drop((jobs, store));
        ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", path.display()))));
    }
}
