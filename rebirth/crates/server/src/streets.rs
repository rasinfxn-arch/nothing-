//! Where in the two cities people walk and cars drive, worked out from how high everything is (`heights`): a sidewalk lies a hand's breadth
//! over the road beside it, and a road lies between two of them. So nobody has to draw a map of them.
use crate::heights::{self, City};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Meters a square is wide, as in `heights`.
const SQUARE: f64 = 3.;
const NOTHING: i16 = i16::MIN;
/// Tenths of a meter from one square to the next that are still the same ground, and how many squares hang together at least: a
/// smaller one is the top of something.
const STEP: i16 = 4;
const WIDE: usize = 150;
/// Higher than that, in tenths of a meter, no street of the cities is.
const ROOFS: i16 = 80;
/// How much higher than the road a sidewalk is, in tenths of a meter.
const CURB: std::ops::RangeInclusive<i16> = 2..=4;
/// The walks along the water lie lower than every street, and no car comes there.
const PIERS: std::ops::RangeInclusive<i16> = -22..=-19;
/// So many squares of a sidewalk may be under a tree, a lamp or a sign.
const UNDER: i64 = 3;
/// Squares a road is wide, how far apart its two parts on both sides of a crossing may be, and how long it is at least.
const ROAD: std::ops::RangeInclusive<usize> = 3..=14;
const CROSSING: usize = 16;
const LONG: usize = 30;
/// A car fits under what hangs that high over the road, in tenths of a meter; what is lower stands in its way.
const HANGS: i16 = 45;
/// Meters from the middle of the road to the middle of the first lane, and from there to the next.
const LANE: (f64, f64) = (2.2, 3.5);

/// One way along a road, for cars one behind the other.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    /// It runs along x, or along y; up the numbers or down.
    pub along_x: bool,
    pub up: bool,
    /// What the other of the two is, in meters.
    pub side: f64,
    /// From where to where, in meters, the lower number first.
    pub from: f64,
    pub to: f64,
    /// How high it is in every square of it.
    high: Vec<f32>,
}

impl Lane {
    /// The place so many meters up the numbers.
    pub fn at(&self, s: f64) -> [f64; 3] {
        let n = ((s - self.from) / SQUARE - 0.5).clamp(0., self.high.len() as f64 - 1.);
        let (low, part) = (n as usize, n.fract());
        let next = (low + 1).min(self.high.len() - 1);
        let z = f64::from(self.high[low]) * (1. - part) + f64::from(self.high[next]) * part;
        if self.along_x { [s, self.side, z] } else { [self.side, s, z] }
    }
}

pub struct Streets {
    x: i64,
    y: i64,
    wide: usize,
    tall: usize,
    /// Where one walks, and how high it is there in tenths of a meter.
    walks: Vec<i16>,
    /// All ground, roads and yards as well.
    ground: Vec<i16>,
    pub lanes: Vec<Lane>,
}

/// The streets of a map. None: there are none that we know.
pub fn of(map: &str) -> Option<&'static Streets> {
    static ALL: OnceLock<HashMap<String, OnceLock<Streets>>> = OnceLock::new();
    let city = heights::of(map)?;
    Some(ALL.get_or_init(|| heights::names().map(|name| (name.to_owned(), OnceLock::new())).collect()).get(map)?.get_or_init(|| Streets::new(city)))
}

impl Streets {
    fn new(city: &City) -> Self {
        let (high, [x, y, wide]) = city.squares_of_all();
        let wide = wide as usize;
        let tall = high.len() / wide;
        let ground = ground(high, wide);
        let mut walks = sidewalks(&ground, wide, tall);
        under_things(&mut walks, high, wide, tall);
        let lanes = lanes(high, &ground, &walks, wide, tall, [x, y]);
        Self { x, y, wide, tall, walks, ground, lanes }
    }

    fn of_square(&self, all: &[i16], x: f64, y: f64) -> Option<i16> {
        let (i, k) = ((x / SQUARE).floor() as i64 - self.x, (y / SQUARE).floor() as i64 - self.y);
        let inside = (0..self.wide as i64).contains(&i) && (0..self.tall as i64).contains(&k);
        inside.then(|| all[k as usize * self.wide + i as usize]).filter(|high| *high != NOTHING)
    }

    /// How high one stands on a slope: a square has the height of its highest edge, so what lies around it says the rest.
    fn stands(&self, all: &[i16], x: f64, y: f64) -> Option<f64> {
        let here = self.of_square(all, x, y)?;
        let (fx, fy) = (x / SQUARE - 0.5, y / SQUARE - 0.5);
        let (mut sum, mut much) = (0., 0.);
        for (i, k) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.)] {
            let (i, k) = (fx.floor() + i, fy.floor() + k);
            let share = (1. - (fx - i).abs()) * (1. - (fy - k).abs());
            if let Some(high) = self.of_square(all, (i + 0.5) * SQUARE, (k + 0.5) * SQUARE).filter(|high| (high - here).abs() <= STEP) {
                (sum, much) = (sum + share * f64::from(high), much + share);
            }
        }
        Some(if much > 0.01 { sum / much } else { f64::from(here) } / 10.)
    }

    /// The sidewalk, the walk by the water: how high it is there. None: that is none.
    pub fn walk(&self, x: f64, y: f64) -> Option<f64> {
        self.stands(&self.walks, x, y)
    }

    /// Any ground out in the open.
    pub fn open(&self, x: f64, y: f64) -> Option<f64> {
        self.walk(x, y).or_else(|| self.stands(&self.ground, x, y))
    }

    /// How far one can walk from there in that direction, up to `far` meters.
    pub fn free(&self, x: f64, y: f64, way: f64, far: f64) -> f64 {
        let steps = (far / 1.5).ceil() as usize;
        let mut was = self.walk(x, y);
        for n in 1..=steps {
            let long = n as f64 * 1.5;
            let now = self.walk(x + long * way.cos(), y + long * way.sin());
            if now.is_none() || was.zip(now).is_some_and(|(was, now)| (was - now).abs() > 0.5) {
                return long - 1.5;
            }
            was = now;
        }
        far
    }

    /// The nearest sidewalk within so many meters: its middle there.
    pub fn nearest(&self, x: f64, y: f64, far: f64) -> Option<[f64; 2]> {
        let reach = (far / SQUARE) as i64;
        let middle = [x, y].map(|part| (part / SQUARE).floor());
        let all = (-reach..=reach).flat_map(|i| (-reach..=reach).map(move |k| [(middle[0] + i as f64 + 0.5) * SQUARE, (middle[1] + k as f64 + 0.5) * SQUARE]));
        all.filter(|at| self.of_square(&self.walks, at[0], at[1]).is_some()).min_by(|a, b| (a[0] - x).hypot(a[1] - y).total_cmp(&(b[0] - x).hypot(b[1] - y))).filter(|at| (at[0] - x).hypot(at[1] - y) <= far)
    }
}

/// What of it all is ground: squares as high as their neighbours, many of them together, and not up on the roofs.
fn ground(high: &[i16], wide: usize) -> Vec<i16> {
    let mut out = vec![NOTHING; high.len()];
    let mut seen = vec![false; high.len()];
    let mut some = Vec::new();
    for begin in 0..high.len() {
        if seen[begin] || high[begin] == NOTHING {
            continue;
        }
        some.clear();
        some.push(begin);
        seen[begin] = true;
        let mut next = 0;
        while let Some(at) = some.get(next).copied() {
            next += 1;
            let column = at % wide;
            for other in [(column > 0).then(|| at.wrapping_sub(1)), (column + 1 < wide).then_some(at + 1), at.checked_sub(wide), Some(at + wide)].into_iter().flatten() {
                if other < high.len() && !seen[other] && high[other] != NOTHING && (high[other] - high[at]).abs() <= STEP {
                    seen[other] = true;
                    some.push(other);
                }
            }
        }
        if some.len() >= WIDE {
            some.iter().filter(|at| high[**at] < ROOFS).for_each(|at| out[*at] = high[*at]);
        }
    }
    out
}

/// The sidewalks: ground with a road beside it that is a curb lower, and nothing of that kind above.
fn sidewalks(ground: &[i16], wide: usize, tall: usize) -> Vec<i16> {
    (0..ground.len()).map(|at| {
        let here = ground[at];
        if here == NOTHING || PIERS.contains(&here) {
            return here;
        }
        let (i, k) = ((at % wide) as i64, (at / wide) as i64);
        let (mut lower, mut higher) = (0, 0);
        for (i, k) in (-2..=2).flat_map(|a| (-2..=2).map(move |b| (i + a, k + b))).filter(|(i, k)| (0..wide as i64).contains(i) && (0..tall as i64).contains(k)) {
            let other = ground[k as usize * wide + i as usize];
            if other != NOTHING {
                lower += usize::from(CURB.contains(&(here - other)));
                higher += usize::from(CURB.contains(&(other - here)));
            }
        }
        // On a ramp there is as much above as below.
        if lower >= 2 && higher < 4 { here } else { NOTHING }
    }).collect()
}

/// A sidewalk goes on under a tree and beside a lamp, where the highest thing is not the ground.
fn under_things(walks: &mut [i16], high: &[i16], wide: usize, tall: usize) {
    let was = walks.to_vec();
    for k in 0..tall as i64 {
        for i in 0..wide as i64 {
            let at = k as usize * wide + i as usize;
            if was[at] != NOTHING || high[at] == NOTHING {
                continue;
            }
            let of = |i: i64, k: i64| ((0..wide as i64).contains(&i) && (0..tall as i64).contains(&k)).then(|| was[k as usize * wide + i as usize]).filter(|high| *high != NOTHING);
            for (a, b) in [(1, 0), (0, 1)] {
                let find = |turn: i64| (1..=UNDER).find_map(|n| of(i + a * n * turn, k + b * n * turn).map(|high| (n, high)));
                if let (Some(one), Some(other)) = (find(1), find(-1)) {
                    if one.0 + other.0 <= UNDER + 1 && (one.1 - other.1).abs() <= STEP && high[at] > one.1.max(other.1) + 4 {
                        walks[at] = (one.1 + other.1) / 2;
                        break;
                    }
                }
            }
        }
    }
}

/// A road while it is put together: its squares across in every row along it.
struct Road {
    from: usize,
    /// (first square across, last one), and None at a crossing.
    rows: Vec<Option<(usize, usize)>>,
}

fn lanes(high: &[i16], ground: &[i16], walks: &[i16], wide: usize, tall: usize, [x, y]: [i64; 2]) -> Vec<Lane> {
    let mut out = Vec::new();
    for along_x in [true, false] {
        let (long, across) = if along_x { (wide, tall) } else { (tall, wide) };
        let at = |n: usize, m: usize| if along_x { m * wide + n } else { n * wide + m };
        let (mut open, mut done): (Vec<Road>, Vec<Road>) = (Vec::new(), Vec::new());
        for n in 0..long {
            let mut m = 0;
            while m < across {
                // From one sidewalk to the next, and all in between a curb lower than both.
                let here = walks[at(n, m)];
                let curb = |other: i16| other != NOTHING && CURB.contains(&(here - other));
                if here == NOTHING || m + 1 >= across || !curb(ground[at(n, m + 1)]) {
                    m += 1;
                    continue;
                }
                let first = m + 1;
                let mut end = first;
                while end < across && end - first <= *ROAD.end() && walks[at(n, end)] == NOTHING {
                    end += 1;
                }
                let some = (first..end).filter(|m| curb(ground[at(n, *m)])).count();
                if end < across && ROAD.contains(&(end - first)) && walks[at(n, end)] != NOTHING && curb(ground[at(n, end - 1)]) && some * 10 >= (end - first) * 6 {
                    let near = |road: &&mut Road| {
                        let last = road.rows.iter().flatten().next_back().expect("a road begins with a row");
                        (last.0 + last.1).abs_diff(first + end - 1) <= 2 && (last.1 - last.0).abs_diff(end - 1 - first) <= 3 && road.from + road.rows.len() <= n
                    };
                    match open.iter_mut().find(near) {
                        Some(road) => {
                            road.rows.resize(n - road.from, None);
                            road.rows.push(Some((first, end - 1)));
                        }
                        None => open.push(Road { from: n, rows: vec![Some((first, end - 1))] }),
                    }
                }
                m = end;
            }
            let (over, goes): (Vec<Road>, Vec<Road>) = open.into_iter().partition(|road| road.from + road.rows.len() + CROSSING < n);
            done.extend(over);
            open = goes;
        }
        done.extend(open);
        for road in done.into_iter().filter(|road| road.rows.len() >= LONG) {
            let some: Vec<(usize, usize)> = road.rows.iter().flatten().copied().collect();
            let mut middles: Vec<usize> = some.iter().map(|row| row.0 + row.1 + 1).collect();
            let mut wides: Vec<usize> = some.iter().map(|row| row.1 + 1 - row.0).collect();
            middles.sort_unstable();
            wides.sort_unstable();
            // In meters, from the edge of the map.
            let middle = middles[middles.len() / 2] as f64 / 2. * SQUARE;
            let half = wides[wides.len() / 2] as f64 / 2. * SQUARE;
            let many = (((half - LANE.0 - 1.) / LANE.1).floor() as usize + 1).clamp(1, 2);
            for (up, lane) in [true, false].into_iter().flat_map(|up| (0..many).map(move |lane| (up, lane))) {
                // One drives on the right, and that is where y grows for whoever looks along x.
                let out_by = if half < LANE.0 + 1.2 { half / 2. } else { LANE.0 + LANE.1 * lane as f64 };
                let side = middle + if up == along_x { out_by } else { -out_by };
                let m = (side / SQUARE) as usize;
                let mut piece: Option<(usize, Vec<Option<i16>>)> = None;
                let mut pieces = Vec::new();
                let rows = road.rows.len();
                for n in road.from..=road.from + rows {
                    let here = if n < road.from + rows { at(n, m) } else { usize::MAX };
                    let level = ground.get(here).copied().filter(|high| *high != NOTHING);
                    // Something over the road is no hindrance. What stands on it is, and a hole.
                    let street = piece.as_ref().and_then(|piece| piece.1.iter().flatten().next_back().copied());
                    let free = match (level, high.get(here)) {
                        (Some(level), _) => street.is_none_or(|street| (level - street).abs() <= 2 * STEP),
                        (None, Some(high)) => *high != NOTHING && street.is_some_and(|street| *high > street + HANGS),
                        _ => false,
                    };
                    if free {
                        piece.get_or_insert((n, Vec::new())).1.push(level);
                    } else {
                        pieces.extend(piece.take());
                    }
                }
                for (from, mut high) in pieces {
                    while high.last().is_some_and(Option::is_none) {
                        high.pop();
                    }
                    if high.len() < LONG {
                        continue;
                    }
                    let begins = (from as i64 + if along_x { x } else { y }) as f64 * SQUARE;
                    out.push(Lane { along_x, up, side: side + if along_x { y } else { x } as f64 * SQUARE, from: begins, to: begins + high.len() as f64 * SQUARE, high: filled(&high) });
                }
            }
        }
    }
    out
}

/// Heights with what is missing in between, in meters.
fn filled(high: &[Option<i16>]) -> Vec<f32> {
    let mut out = vec![0f32; high.len()];
    let mut last: Option<(usize, f32)> = None;
    for (n, high) in high.iter().enumerate() {
        let Some(high) = high.map(|high| f32::from(high) / 10.) else { continue };
        let (from, was) = last.unwrap_or((n, high));
        for between in from..=n {
            out[between] = if n == from { high } else { was + (high - was) * (between - from) as f32 / (n - from) as f32 };
        }
        last = Some((n, high));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_have_sidewalks_and_cars_have_roads() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        for (map, hero) in [("METROPOLIS/MMET101/MMET101", [1120., -770.]), ("GOTHAM/MGOT101/MGOT101", [475., 750.])] {
            let begun = std::time::Instant::now();
            let streets = of(map).unwrap();
            let long: f64 = streets.lanes.iter().map(|lane| lane.to - lane.from).sum();
            println!("{map}: {:?}, {} squares to walk on, {} lanes of {long:.0} m", begun.elapsed(), streets.walks.iter().filter(|high| **high != NOTHING).count(), streets.lanes.len());
            if let Some(folder) = std::env::var_os("DCUO_STREETS") {
                streets.draw(&std::path::Path::new(&folder).join(format!("{}.ppm", &map[..3])), hero, 130);
            }
            assert!(streets.lanes.len() > 40 && long > 15_000.);
            let city = heights::of(map).unwrap();
            for lane in &streets.lanes {
                for n in 0..((lane.to - lane.from) / SQUARE) as usize {
                    let at = lane.at(lane.from + (n as f64 + 0.5) * SQUARE);
                    // On the street, or something high hangs over it.
                    assert!(city.top(at[0], at[1]).is_some_and(|top| (top - at[2]).abs() < 0.05 || top > at[2] + 3.9), "{at:?} {:?}", city.top(at[0], at[1]));
                }
            }
            // There is a sidewalk near every road, and it leads somewhere.
            let [x, y] = streets.nearest(hero[0], hero[1], 60.).unwrap();
            assert!(streets.walk(x, y).is_some() && (0..16).any(|n| streets.free(x, y, f64::from(n) * 0.3927, 12.) > 5.));
        }
        assert!(of("SOMEWHERE/ELSE").is_none());
    }

    impl Streets {
        fn draw(&self, file: &std::path::Path, at: [f64; 2], reach: i64) {
            let middle = [(at[0] / SQUARE) as i64 - self.x, (at[1] / SQUARE) as i64 - self.y];
            let mut out = format!("P6 {0} {0} 255\n", 2 * reach * 3).into_bytes();
            for k in (-reach * 3..reach * 3).rev() {
                for i in -reach * 3..reach * 3 {
                    let [x, y] = [(middle[0] + self.x) as f64 * SQUARE + i as f64, (middle[1] + self.y) as f64 * SQUARE + k as f64];
                    let lane = self.lanes.iter().find(|lane| { let (s, side) = if lane.along_x { (x, y) } else { (y, x) }; (lane.from..lane.to).contains(&s) && (side - lane.side).abs() < 0.8 });
                    out.extend(if let Some(lane) = lane { if lane.up { [255, 210, 40] } else { [255, 110, 60] } } else if self.walk(x, y).is_some() { [60, 210, 90] } else if self.open(x, y).is_some() { [110, 110, 116] } else { [46, 40, 52] });
                }
            }
            std::fs::write(file, out).unwrap();
        }
    }
}
