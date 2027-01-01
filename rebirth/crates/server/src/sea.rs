//! The water of Metropolis and Gotham, for whoever goes under it (`ingame/src/water.rs`): where it is and how high it stands, how far it
//! is to land from anywhere in it, and that a hero swims there. DCUO only has the top of it, a sheet everybody walks on.
//!
//! Where it is comes from DCUO's own maps: every water there is a `DCWaterBorderActor` (Metropolis' in MMET101_WATERPLANE_001.MAP,
//! Gotham's in MGOT101.MAP), a flat mesh. Pools and tanks too small to swim in are left out. Where it ends at a beach comes from there as
//! well (`tools/sea.py`).
use crate::heights::City;
use serde_json::{json, Value as Json};
use std::collections::HashMap;

world! {
    /// Of each city the squares where the sheet of the sea dips under land: the number of the first one in a row, and how many.
    static BEACHES: HashMap<String, Vec<(usize, usize)>> = "beaches.json.gz";
}

/// A water: from where to where (x, y, x, y), how high it stands and how deep it is at most, in meters. Smaller ones come first. `bends`: it
/// only begins so much farther north than its south edge, the farther from the middle: the dam of Metropolis stands in a bow.
pub struct Water {
    part: [f64; 4],
    high: f64,
    deep: f64,
    bends: Option<(f64, f64)>,
}

const ALL: f64 = 40_000.;
const fn water(part: [f64; 4], high: f64, deep: f64) -> Water {
    Water { part, high, deep, bends: None }
}

const METROPOLIS: [Water; 5] = [
    // The lake in Centennial Park, and the two basins at the dam.
    water([191.5, 301.8, 818.3, 596.2], -11.7, 6.),
    water([190.6, 3386.9, 584.3, 3560.], -282.3, 7.),
    water([191.2, 3560., 584.8, 3902.8], -295.8, 7.),
    // The sea below the dam, and the one before it.
    Water { part: [-11_000., 2850., 11_000., ALL], high: -340.2, deep: 60., bends: Some((200., 450. / (1800. * 1800.))) },
    water([-ALL, -ALL, ALL, ALL], -29.3, 60.),
];
const GOTHAM: [Water; 2] = [
    // The stream in Robinson Park.
    water([-243.1, 372.4, 7.1, 712.8], -7.2, 4.),
    water([-ALL, -ALL, ALL, ALL], -13.1, 60.),
];

impl Water {
    fn is_at(&self, x: f64, y: f64) -> bool {
        let [x0, y0, x1, y1] = self.part;
        let from = y0 + self.bends.map_or(0., |(middle, much)| much * (x - middle) * (x - middle));
        (x0..=x1).contains(&x) && (from..=y1).contains(&y)
    }
}

pub fn waters(map: &str) -> &'static [Water] {
    match map.to_uppercase() {
        map if map.starts_with("METROPOLIS/MMET101") => &METROPOLIS,
        map if map.starts_with("GOTHAM/MGOT101") => &GOTHAM,
        _ => &[],
    }
}

/// How high the water stands there.
pub fn high(map: &str, x: f64, y: f64) -> Option<f64> {
    waters(map).iter().find(|water| water.is_at(x, y)).map(|water| water.high)
}

/// A square of the picture of the sea is so many of the city's, and so many meters are one step of how far it is to land.
const POINT: i64 = 4;
const SQUARE: f64 = 3.;
const STEP: f64 = 2.;
/// What is thinner than twice so many squares of the picture is a bridge or a buoy: the ground under the water doesn't care.
const THIN: i64 = 2;
/// The sand goes on under the water: so many squares from a beach it is too shallow to dive.
const SHALLOW: i64 = 3;

/// What the layer is told of a map: its waters, and a picture of how far it is to land: 0 is land, 1 is something that stands or lies in
/// the water there, and then two meters a step. `shallow`: rows of squares where nobody can dive.
pub fn said(map: &str, city: &City) -> Json {
    let [x0, y0, wide, tall] = city.size();
    let (x0, y0) = (x0 as f64, y0 as f64);
    let (across, along) = ((wide / POINT) as usize, (tall / POINT) as usize);
    let mut dry = vec![false; across * along];
    let mut rocks = dry.clone();
    for (at, (dry, rocks)) in dry.iter_mut().zip(&mut rocks).enumerate() {
        let (i, k) = ((at % across) as i64 * POINT, (at / across) as i64 * POINT);
        let (x, y) = (x0 + (i + POINT / 2) as f64 * SQUARE, y0 + (k + POINT / 2) as f64 * SQUARE);
        // In a park's lake the city around it is as high as the city is.
        let level = waters(map).iter().find(|water| water.is_at(x, y)).map_or(f64::MAX, |water| water.high);
        let tops = (0..POINT * POINT).filter_map(|n| city.top(x0 + ((i + n % POINT) as f64 + 0.5) * SQUARE, y0 + ((k + n / POINT) as f64 + 0.5) * SQUARE));
        let (mut over, mut under) = (0, 0);
        tops.for_each(|top| if top > level - 0.5 { over += 1 } else { under += 1 });
        (*dry, *rocks) = (over > POINT * POINT / 2, over + under > 0);
    }
    // Thin things go: what is left when everything is made so much smaller, made larger again.
    let around = |from: &[bool], yes: bool, at: usize, far: i64| {
        let (i, k) = ((at % across) as i64, (at / across) as i64);
        (-far..=far).flat_map(|a| (-far..=far).map(move |b| (i + a, k + b)))
            .filter(|(i, k)| (0..across as i64).contains(i) && (0..along as i64).contains(k) && from[*k as usize * across + *i as usize] == yes).count()
    };
    let grown = |from: &[bool], yes: bool, far: i64| -> Vec<bool> { (0..from.len()).map(|at| if around(from, yes, at, far) > 0 { yes } else { !yes }).collect() };
    let mut land = grown(&grown(&dry, false, THIN), true, THIN);
    // Of the ground nothing is known but where the sea ends at it.
    let mut sand = vec![false; land.len()];
    for (first, many) in BEACHES.get(map).into_iter().flatten() {
        for at in *first..(first + many).min(land.len()) {
            let (x, y) = (x0 + ((at % across) as f64 + 0.5) * SQUARE * POINT as f64, y0 + ((at / across) as f64 + 0.5) * SQUARE * POINT as f64);
            if waters(map).iter().find(|water| water.is_at(x, y)).is_some_and(|water| water.deep > 20.) {
                (sand[at], land[at]) = (!land[at] && !rocks[at], true);
            }
        }
    }
    // A square or two of it at a wall is no beach.
    let beach: Vec<bool> = (0..sand.len()).map(|at| sand[at] && around(&sand, true, at, 2) >= 9).collect();
    let shallow = grown(&beach, true, SHALLOW);
    // A pit or a tunnel in the middle of the city is no sea: that one comes in from the edge of the map.
    let mut sea = vec![false; land.len()];
    let mut next: Vec<usize> = (0..land.len()).filter(|at| !land[*at] && (at % across == 0 || at % across == across - 1 || at / across == 0 || at / across == along - 1)).collect();
    next.iter().for_each(|at| sea[*at] = true);
    while let Some(at) = next.pop() {
        let (i, k) = (at % across, at / across);
        for to in [(i > 0).then(|| at - 1), (i + 1 < across).then(|| at + 1), (k > 0).then(|| at - across), (k + 1 < along).then(|| at + across)].into_iter().flatten() {
            if !land[to] && !std::mem::replace(&mut sea[to], true) {
                next.push(to);
            }
        }
    }
    for at in 0..land.len() {
        let (x, y) = (x0 + ((at % across) as f64 + 0.5) * SQUARE * POINT as f64, y0 + ((at / across) as f64 + 0.5) * SQUARE * POINT as f64);
        land[at] |= !sea[at] && waters(map).iter().find(|water| water.is_at(x, y)).is_none_or(|water| water.deep > 20.);
    }
    // Rocks count where they lie at the land; a wreck or a buoy out there doesn't.
    let shore = grown(&land, true, THIN);
    let mut far: Vec<f32> = (0..dry.len()).map(|at| if land[at] || shore[at] && rocks[at] { 0. } else { 1e6 }).collect();
    // How far it is, in squares: over the picture once to and fro.
    const ASLANT: f32 = 1.414;
    let mut looks = |i: usize, k: usize, around: [(i64, i64, f32); 4]| {
        let best = around.iter().filter_map(|(a, b, more)| {
            let (x, y) = (i as i64 + a, k as i64 + b);
            ((0..across as i64).contains(&x) && (0..along as i64).contains(&y)).then(|| far[y as usize * across + x as usize] + more)
        }).fold(far[k * across + i], f32::min);
        far[k * across + i] = best;
    };
    for k in 0..along {
        (0..across).for_each(|i| looks(i, k, [(-1, 0, 1.), (0, -1, 1.), (-1, -1, ASLANT), (1, -1, ASLANT)]));
    }
    for k in (0..along).rev() {
        (0..across).rev().for_each(|i| looks(i, k, [(1, 0, 1.), (0, 1, 1.), (1, 1, ASLANT), (-1, 1, ASLANT)]));
    }
    let of: Vec<u8> = (0..far.len()).map(|at| match (land[at], far[at]) {
        (true, _) => 0,
        (_, 0.) => 1,
        (_, far) => (1. + f64::from(far) * SQUARE * POINT as f64 / STEP).min(255.) as u8,
    }).collect();
    let mut rows: Vec<(usize, usize)> = Vec::new();
    for at in (0..land.len()).filter(|at| shallow[*at] && !land[*at]) {
        match rows.last_mut() {
            Some((first, many)) if *first + *many == at => *many += 1,
            _ => rows.push((at, 1)),
        }
    }
    let waters: Vec<Json> = waters(map).iter().map(|water| json!([water.part, water.high, water.deep, water.bends])).collect();
    json!({"map": map, "waters": waters, "x": x0, "y": y0, "step": SQUARE * POINT as f64, "wide": across, "each": STEP, "shallow": rows, "of": crate::peers::hex(&of)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_is_around_the_cities_and_the_lake_in_the_park() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        let (metropolis, gotham) = ("METROPOLIS/MMET101/MMET101", "GOTHAM/MGOT101/MGOT101");
        assert_eq!((high(metropolis, -2500., 0.), high(metropolis, 500., 450.), high(metropolis, 200., 3400.), high(metropolis, -700., 3400.), high(metropolis, -2600., 3300.)), (Some(-29.3), Some(-11.7), Some(-282.3), Some(-340.2), Some(-29.3)));
        assert_eq!((high(gotham, 0., -1300.), high("HIDEOUTS/MHDT0120/MHDT0120", 0., 0.)), (Some(-13.1), None));
        for (map, streets, waters) in [(metropolis, [[-2020., 50.], [500., 1200.]], [[-1200., 0.], [1900., -2500.]]), (gotham, [[-700., 0.], [1700., 1500.]], [[-900., -1300.], [2700., -1200.]])] {
            let city = crate::heights::of(map).unwrap();
            let said = said(map, city);
            let (x0, y0, wide) = (said["x"].as_f64().unwrap(), said["y"].as_f64().unwrap(), said["wide"].as_u64().unwrap() as usize);
            let hex = said["of"].as_str().unwrap();
            let of: Vec<u8> = (0..hex.len() / 2).map(|n| u8::from_str_radix(&hex[2 * n..2 * n + 2], 16).unwrap()).collect();
            let far = |[x, y]: [f64; 2]| of[((y - y0) / 12.) as usize * wide + ((x - x0) / 12.) as usize];
            println!("{map}: {} squares, streets {:?}, waters {:?}", of.len(), streets.map(far), waters.map(far));
            assert!(streets.iter().all(|at| far(*at) == 0) && waters.iter().all(|at| far(*at) > 10), "{map}");
            // The beach of the island is land, in front of it it is shallow, and farther out it isn't.
            let shallow = |[x, y]: [f64; 2]| said["shallow"].as_array().unwrap().iter().any(|row| {
                let at = ((y - y0) / 12.) as usize * wide + ((x - x0) / 12.) as usize;
                (row[0].as_u64().unwrap() as usize..).take(row[1].as_u64().unwrap() as usize).any(|one| one == at)
            });
            if map == metropolis {
                assert!(far([-1845., -672.]) == 0 && !shallow([-1845., -672.]) && far([-1800., -665.]) > 0 && shallow([-1800., -665.]) && !shallow([-1740., -665.]) && far([-1740., -665.]) > 10);
            }
            assert!(waters.iter().all(|at| !shallow(*at)));
            // Next to land it is never far to it: no steps in the ground.
            assert!((1..of.len()).filter(|at| at % wide > 0).all(|at| of[at].abs_diff(of[at - 1]) <= 7));
            if let Some(path) = std::env::var_os("DCUO_SEA") {
                std::fs::write(std::path::Path::new(&path).join(format!("{}.json", &map[..3])), said.to_string()).unwrap();
            }
        }
    }
}
