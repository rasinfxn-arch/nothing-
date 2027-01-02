//! How high everything in Metropolis and Gotham is (`tools/heights.py`), and what follows from it: where the ground is flat and free,
//! and which way somebody can be thrown across the city without ending at the next wall.
use serde::Deserialize;
use std::collections::HashMap;

/// Meters a square of the map is wide, and what stands for nothing there.
const SQUARE: f64 = 3.;
const NOTHING: i16 = i16::MIN;

#[derive(Deserialize)]
pub struct City {
    x: i64,
    y: i64,
    wide: usize,
    /// Of every square the highest thing in it, in tenths of a meter.
    high: Vec<i16>,
}

world! {
    static CITIES: HashMap<String, City> = "heights.json.gz";
}

/// The map of a city. None: there is none of that one.
pub fn of(map: &str) -> Option<&'static City> {
    CITIES.get(map)
}

/// The maps of all cities we have.
pub fn names() -> impl Iterator<Item = &'static str> {
    CITIES.keys().map(String::as_str)
}

/// A way through the air: from where to where, how much higher than straight on in the middle, and how many seconds it takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub up: f64,
    pub seconds: f64,
}

impl Arc {
    /// Where one is after so much of it, 0 to 1. The game's layer has the same (`toss`).
    fn at(&self, share: f64) -> [f64; 3] {
        std::array::from_fn(|n| self.from[n] + (self.to[n] - self.from[n]) * share + if n == 2 { 4. * self.up * share * (1. - share) } else { 0. })
    }
}

/// Ways to throw somebody: how high it goes, the lowest first; and how much of the meters it should be it may be.
const UPS: [f64; 7] = [26., 38., 55., 80., 110., 145., 185.];
/// The same for a short one, up to so many meters: knocked off, not thrown across the city.
const LOW: [f64; 7] = [7., 10., 14., 20., 28., 40., 60.];
const SHORT: f64 = 90.;
const SHARES: [f64; 13] = [1., 0.95, 0.9, 0.85, 0.8, 0.75, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.12];
/// So many meters of a building somebody gets through.
const THICKEST: i32 = 170;
/// So much room is needed where one comes down, and that much higher or lower it may be there.
const LANDS: f64 = 8.;
const LEVEL: f64 = 6.;
/// Meters at both ends where nothing is in the way, and how far above everything one has to be in between.
const ENDS: (f64, f64) = (7., 6.);
const OVER: f64 = 1.2;

/// So many squares in a row are one point of the city's picture.
const POINT: usize = 4;

impl City {
    /// The city from above: how high everything is, a byte a point, 0 where nothing is. Along x first; `x`, `y` and `step` in meters.
    pub fn picture(&self) -> serde_json::Value {
        let tall = self.high.len() / self.wide;
        let (wide, long) = (self.wide / POINT, tall / POINT);
        let of: Vec<u8> = (0..long * wide).map(|at| {
            let (i, k) = (at % wide * POINT, at / wide * POINT);
            let some = (0..POINT * POINT).filter_map(|n| self.high.get((k + n / POINT) * self.wide + i + n % POINT)).filter(|high| **high != NOTHING);
            some.max().map_or(0, |high| 1 + (((f64::from(*high) / 10. + 25.) / 325.).clamp(0., 1.).sqrt() * 254.) as u8)
        }).collect();
        serde_json::json!({"x": self.x as f64 * SQUARE, "y": self.y as f64 * SQUARE, "step": SQUARE * POINT as f64, "wide": wide, "of": crate::peers::hex(&of)})
    }

    /// What is around a place, for the small map: a byte a square of how high it is in meters over the lowest there, from one on; 0 where
    /// nothing is. Along x first.
    pub fn around(&self, at: [f64; 3], squares: i64) -> serde_json::Value {
        let (i0, k0) = ((at[0] / SQUARE).floor() as i64 - self.x - squares / 2, (at[1] / SQUARE).floor() as i64 - self.y - squares / 2);
        let tall = (self.high.len() / self.wide) as i64;
        let of: Vec<Option<i16>> = (0..squares * squares).map(|n| {
            let (i, k) = (i0 + n % squares, k0 + n / squares);
            ((0..self.wide as i64).contains(&i) && (0..tall).contains(&k)).then(|| self.high[k as usize * self.wide + i as usize]).filter(|high| *high != NOTHING)
        }).collect();
        let lowest = of.iter().flatten().min().copied().unwrap_or(0);
        let bytes: Vec<u8> = of.iter().map(|high| high.map_or(0, |high| 1 + ((i32::from(high) - i32::from(lowest)) / 10).min(254) as u8)).collect();
        serde_json::json!({"x": (i0 + self.x) as f64 * SQUARE, "y": (k0 + self.y) as f64 * SQUARE, "step": SQUARE, "wide": squares, "of": crate::peers::hex(&bytes)})
    }

    /// Where it begins, in meters, and how many squares it is wide and long.
    pub fn size(&self) -> [i64; 4] {
        [self.x * SQUARE as i64, self.y * SQUARE as i64, self.wide as i64, (self.high.len() / self.wide) as i64]
    }

    /// All of its squares, in tenths of a meter, and where the first one is and how many are in a row.
    pub fn squares_of_all(&self) -> (&[i16], [i64; 3]) {
        (&self.high, [self.x, self.y, self.wide as i64])
    }

    /// How high the highest thing at a place is.
    pub fn top(&self, x: f64, y: f64) -> Option<f64> {
        let (i, k) = ((x / SQUARE).floor() as i64 - self.x, (y / SQUARE).floor() as i64 - self.y);
        let at = (0..self.wide as i64).contains(&i).then(|| usize::try_from(k).ok()).flatten()? * self.wide + i as usize;
        self.high.get(at).filter(|high| **high != NOTHING).map(|high| f64::from(*high) / 10.)
    }

    /// The squares around a place, for the game's layer: the first one, how many are in a row, and how high each is in tenths of a meter.
    pub fn squares(&self, at: [f64; 2], reach: f64) -> serde_json::Value {
        let first = at.map(|part| ((part - reach) / SQUARE).floor() as i64);
        let wide = (2. * reach / SQUARE) as i64 + 1;
        let high: Vec<i16> = (0..wide).flat_map(|k| (0..wide).map(move |i| (i + first[0], k + first[1]))).map(|(x, y)| {
            let (i, k) = (x - self.x, y - self.y);
            let inside = (0..self.wide as i64).contains(&i) && k >= 0;
            inside.then(|| self.high.get(k as usize * self.wide + i as usize)).flatten().copied().unwrap_or(NOTHING)
        }).collect();
        serde_json::json!([first[0], first[1], wide, high])
    }

    /// The ground at a place, for somebody who is about as high as that: None where something stands, or nothing is.
    pub fn ground(&self, at: [f64; 3], about: f64) -> Option<f64> {
        self.top(at[0], at[1]).filter(|high| (high - at[2]).abs() < about)
    }

    /// The same if it is flat and free for so many meters around.
    fn free(&self, x: f64, y: f64, room: f64) -> Option<f64> {
        let (high, reach) = (self.top(x, y)?, (room / SQUARE) as i64);
        (-reach..=reach).flat_map(|i| (-reach..=reach).map(move |k| (i as f64 * SQUARE, k as f64 * SQUARE))).filter(|(i, k)| i.hypot(*k) <= room)
            .all(|(i, k)| self.top(x + i, y + k).is_some_and(|other| (other - high).abs() < 0.6)).then_some(high)
    }

    fn clear(&self, arc: &Arc) -> bool {
        let far = (arc.to[0] - arc.from[0]).hypot(arc.to[1] - arc.from[1]);
        let steps = (far / 1.5).ceil() as usize;
        (1..steps).map(|n| n as f64 / steps as f64).filter(|share| share * far > ENDS.0 && (1. - share) * far > ENDS.1).all(|share| {
            let at = arc.at(share);
            self.top(at[0], at[1]).is_none_or(|top| top + OVER < at[2])
        })
    }

    /// Somebody flies that way into something. None: there is nothing. Otherwise whether it has another side within reach: where that
    /// is, and where one is well out of it.
    pub fn pierce(&self, at: [f64; 3], speed: [f64; 3]) -> Option<Option<([f64; 3], [f64; 3])>> {
        let level = speed[0].hypot(speed[1]);
        if level < 1. {
            return None;
        }
        // Up on its way, but not much: buildings are tall and streets are not. And never down: that went under the street.
        let way = [speed[0] / level, speed[1] / level, (speed[2] / level).clamp(0., 0.5)];
        let place = |far: f64| -> [f64; 3] { std::array::from_fn(|n| at[n] + way[n] * far) };
        let within = |far: f64| {
            let at = place(far);
            self.top(at[0], at[1]).is_some_and(|top| top > at[2] - 0.6)
        };
        let begins = (0..12).map(f64::from).find(|far| within(*far))?;
        let ends = (1..THICKEST).map(|n| begins + f64::from(n)).find(|far| (0..8).all(|more| !within(far + f64::from(more))));
        Some(ends.map(|far| (place(far), place(far + 4.5))))
    }

    /// Something holds somebody there that wants to go that way, though by this map nothing is there that could, or only something low:
    /// where it goes on. None: there is a wall, or nobody knows what is there.
    pub fn past(&self, at: [f64; 3], way: [f64; 3], flies: bool) -> Option<[f64; 3]> {
        let level = way[0].hypot(way[1]);
        if level < 0.3 {
            return None;
        }
        let way = [way[0] / level, way[1] / level];
        let (far, over) = if flies { (5., 2.4) } else { (3., 1.) };
        let tops: Vec<f64> = (0..=(far as usize + 1) * 2).map(|n| n as f64 / 2.).map(|far| self.top(at[0] + way[0] * far, at[1] + way[1] * far)).collect::<Option<_>>()?;
        let most = tops.iter().copied().fold(f64::MIN, f64::max);
        let (x, y) = (at[0] + way[0] * far, at[1] + way[1] * far);
        if most > at[2] + over {
            return None;
        }
        // On foot there has to be a ground to stand on.
        let up = if flies { at[2].max(most + 0.5) } else { self.ground([x, y, at[2]], over)? + 0.1 };
        Some([x, y, up])
    }

    #[cfg(test)]
    pub fn made(x: i64, y: i64, wide: usize, high: Vec<i16>) -> City {
        City { x, y, wide, high }
    }

    /// Somebody falls there and is below everything there is around: the nearest place to stand.
    pub fn up_again(&self, at: [f64; 3]) -> Option<[f64; 3]> {
        let around = (-5..=5).flat_map(|i| (-5..=5).map(move |k| (f64::from(i) * SQUARE, f64::from(k) * SQUARE)));
        let low = around.filter_map(|(x, y)| self.top(at[0] + x, at[1] + y)).min_by(f64::total_cmp)?;
        if at[2] > low - 12. {
            return None;
        }
        (0..900).map(f64::from).map(|n| (n * 2.399_963, 2.5 * n.sqrt())).find_map(|(turn, far)| {
            let (x, y) = (at[0] + far * turn.cos(), at[1] + far * turn.sin());
            self.free(x, y, 3.).map(|z| [x, y, z + 0.5])
        })
    }

    /// Where it burns around a fight: [x, y, z, how high the flames are], in the streets near it and on the roofs further off, by
    /// turns; always the same for the same place.
    pub fn burns(&self, base: [f64; 3]) -> Vec<[f64; 4]> {
        let (mut near, mut roofs) = (Vec::new(), Vec::new());
        for n in 1..400u32 {
            let (turn, share) = (f64::from(n) * 2.399_963, (f64::from(n) * 0.618_034).fract());
            let size = (f64::from(n) * 0.754_878).fract();
            let place = |far: f64| (base[0] + far * turn.cos(), base[1] + far * turn.sin());
            let (x, y) = place(17. + 34. * share);
            if let Some(z) = self.free(x, y, 3.).filter(|z| near.len() < 14 && (z - base[2]).abs() < 3.) {
                near.push([x, y, z, 2. + 2.4 * size]);
            }
            let (x, y) = place(55. + 260. * share);
            if let Some(z) = self.top(x, y).filter(|z| roofs.len() < 28 && *z > base[2] + 7.) {
                roofs.push([x, y, z - 0.5, 8. + 11. * size]);
            }
        }
        // One in the street for every two on the roofs.
        let (mut near, mut roofs, mut out) = (near.into_iter(), roofs.into_iter(), Vec::new());
        loop {
            let some: Vec<[f64; 4]> = near.next().into_iter().chain(roofs.by_ref().take(2)).collect();
            if some.is_empty() {
                return out;
            }
            out.extend(some.into_iter().map(|one| one.map(|part| (part * 10.).round() / 10.)));
        }
    }

    /// Throws somebody that way, as far as that if it can be: over open ground or over the roofs, and down again where there is room.
    pub fn throw(&self, from: [f64; 3], way: f64, far: f64) -> Option<Arc> {
        let mut best: Option<(f64, Arc)> = None;
        for share in SHARES {
            for turn in (0..60).map(|n| f64::from(n * 6 - 177).to_radians()) {
                let (long, way) = (share * far, way + turn);
                let (x, y) = (from[0] + long * way.cos(), from[1] + long * way.sin());
                // Far is best, then straight on, then low.
                let worth = share - 0.12 * turn.abs();
                if best.as_ref().is_some_and(|best| best.0 >= worth) {
                    continue;
                }
                let Some(z) = self.free(x, y, LANDS).filter(|z| (z - from[2]).abs() < LEVEL) else { continue };
                for up in if far <= SHORT { LOW } else { UPS } {
                    let worth = worth - 0.0012 * up;
                    let arc = Arc { from, to: [x, y, z], up, seconds: 1. + long / 180. + up / 70. };
                    if best.as_ref().is_none_or(|best| best.0 < worth) && self.clear(&arc) {
                        best = Some((worth, arc));
                        break;
                    }
                }
            }
        }
        best.map(|best| best.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_what_nobody_sees_and_up_again() {
        // A street, a bench in it, and a house.
        let high: Vec<i16> = (0..2000).map(|n| match n % 50 { 10 => 7, 30.. => 200, _ => 0 }).collect();
        let city = City { x: 0, y: 0, wide: 50, high };
        let ahead = [1., 0., 0.];
        // Nothing is there: on. The bench: over it. The house holds, and so does what nobody knows.
        assert_eq!(city.past([50., 60., 0.1], ahead, false), Some([53., 60., 0.1]));
        assert_eq!(city.past([28., 60., 0.3], ahead, true), Some([33., 60., 1.2]));
        assert!(city.past([88., 60., 0.1], ahead, false).is_none() && city.past([88., 60., 3.], ahead, true).is_none() && city.past([1., 60., 0.1], [-1., 0., 0.], true).is_none());
        // Above the roof there is nothing either.
        assert!(city.past([88., 60., 21.], ahead, true).is_some());
        assert!(city.up_again([60., 60., -5.]).is_none());
        let up = city.up_again([60., 60., -40.]).unwrap();
        assert!(up[2] == 0.5 && (up[0] - 60.).hypot(up[1] - 60.) < 12., "{up:?}");
    }

    #[test]
    fn through_a_house_and_out_of_it() {
        // A street, a house of thirty meters that is twenty high, and the street behind it.
        let high: Vec<i16> = (0..100).map(|n| if (20..30).contains(&(n % 50)) { 200 } else { 0 }).collect();
        let city = City { x: 0, y: 0, wide: 50, high };
        let (out, to) = city.pierce([58., 2., 10.], [70., 0., 0.]).unwrap().unwrap();
        assert!((90. ..92.).contains(&out[0]) && to[0] > out[0] + 4. && to[2] == 10.);
        // Over it, away from it, and along the street there is nothing in the way.
        assert!(city.pierce([58., 2., 25.], [70., 0., 0.]).is_none() && city.pierce([58., 2., 10.], [-70., 0., 0.]).is_none() && city.pierce([5., 2., 10.], [70., 0., 0.]).is_none());
        // What the layer is told of it: the same, and nothing where the map ends.
        let (x, y, wide, high): (i64, i64, usize, Vec<i16>) = serde_json::from_value(city.squares([58., 2.], 9.)).unwrap();
        assert!((x, y, wide, high.len()) == (16, -3, 7, 49) && high[..21].iter().all(|high| *high == NOTHING) && high[21..28] == [0, 0, 0, 0, 200, 200, 200] && high[28..35] == high[21..28]);
        // Longways it is too much.
        let wall = City { x: 0, y: 0, wide: 100, high: vec![900; 100] };
        assert_eq!(wall.pierce([1., 1., 10.], [70., 0., 0.]), Some(None));
    }

    #[test]
    fn from_everywhere_one_is_thrown_far_and_lands_on_the_street() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world");
        crate::data::set_folder(world);
        let arenas: HashMap<String, Vec<[f64; 3]>> = crate::data::json("arenas.json");
        for (map, places) in arenas {
            let city = of(&map).unwrap();
            let mut far = Vec::new();
            for (n, place) in places.iter().enumerate() {
                // A boss has room where it lives.
                assert!(city.free(place[0], place[1], 7.).is_some_and(|high| (high - place[2]).abs() < 0.3), "{map} {place:?}");
                let arc = city.throw(*place, n as f64, 260.).unwrap_or_else(|| panic!("{map}: nobody can be thrown from {place:?}"));
                assert!(city.ground(arc.to, 0.3).is_some() && city.clear(&arc) && (1.5..6.).contains(&arc.seconds), "{arc:?}");
                assert!(city.burns(*place).len() >= 20, "{map}: hardly anything burns around {place:?}");
                far.push((arc.to[0] - place[0]).hypot(arc.to[1] - place[1]));
            }
            far.sort_by(f64::total_cmp);
            println!("{map}: thrown {:.0} to {:.0} m of 260, {:.0} in the middle", far[0], far[far.len() - 1], far[far.len() / 2]);
            assert!(far[far.len() / 2] > 180. && far[0] > 30., "{map} {far:?}");
        }
    }
}
