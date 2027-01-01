//! How high everything is around whoever the hero carries or has thrown, from the server's map of the city (`heights` there), and what
//! somebody who flies there meets: a wall, or a roof or street to lie on. The game itself can't be asked: its own functions that look
//! for walls don't see the houses. The map doesn't say what is a house and what is a tree; but roofs are flat.
use serde_json::Value;

type Vector = [f32; 3];

/// How wide a square of the map is, in the game's units, and what stands for nothing there.
const SQUARE: f32 = 300.;
const NOTHING: i16 = i16::MIN;
/// What is only so much higher than somebody is no wall: one lies down on it.
const STEP: f32 = 150.;
/// What is so much higher than somebody can be a building.
const TALL: f32 = 350.;
/// Of a square and the eight around it so many are as high as it on a roof, to so many units. What is higher than that is no tree.
const FLAT: (usize, f32) = (6, 45.);
const TOWERS: f32 = 3000.;
/// Benches, umbrellas and cars: somebody can lie on those.
const LOW: f32 = 400.;
/// Looked at every so many units.
const EVERY: f32 = 90.;

pub struct City {
    x: i64,
    y: i64,
    wide: usize,
    /// Of every square the highest thing in it, in tenths of a meter.
    high: Vec<i16>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Met {
    /// Where one is stopped by a wall, and where one lies.
    Wall(Vector),
    Ground(Vector),
}

impl City {
    pub fn read(said: &Value) -> Option<Self> {
        let (x, y, wide, high) = serde_json::from_value::<(i64, i64, usize, Vec<i16>)>(said.clone()).ok()?;
        (wide > 0 && high.len() % wide == 0).then_some(Self { x, y, wide, high })
    }

    /// How high the highest thing at a place is.
    fn top(&self, x: f32, y: f32) -> Option<f32> {
        let (i, k) = ((x / SQUARE).floor() as i64 - self.x, (y / SQUARE).floor() as i64 - self.y);
        let at = (0..self.wide as i64).contains(&i).then(|| usize::try_from(k).ok()).flatten()? * self.wide + i as usize;
        self.high.get(at).filter(|high| **high != NOTHING).map(|high| f32::from(*high) * 10.)
    }

    /// Whether something there is higher than that: a house, a tree, a bridge over the street.
    pub fn within(&self, at: Vector) -> bool {
        self.top(at[0], at[1]).is_some_and(|top| top > at[2])
    }

    /// Nothing around there is lower than that.
    pub fn lowest(&self, at: Vector) -> Option<f32> {
        self.street(at)
    }

    /// How high the highest building is around a place.
    pub fn tops(&self, at: Vector, reach: f32) -> Option<f32> {
        let many = (reach / (2. * SQUARE)).ceil() as i32;
        let around = (-many..=many).flat_map(|n| (-many..=many).map(move |k| [at[0] + n as f32 * 2. * SQUARE, at[1] + k as f32 * 2. * SQUARE, 0.]));
        around.filter_map(|at| self.top(at[0], at[1])).max_by(f32::total_cmp)
    }

    /// How high the street is there, also next to a house or under a tree: the lowest there is fifteen meters around.
    fn street(&self, at: Vector) -> Option<f32> {
        let around = |n: i32| (-5..=5).map(move |k| (n as f32 * SQUARE, k as f32 * SQUARE));
        (-5..=5).flat_map(around).filter_map(|(x, y)| self.top(at[0] + x, at[1] + y)).min_by(f32::total_cmp)
    }

    /// Whether what is there is a building.
    fn is_house(&self, at: Vector) -> bool {
        let Some(top) = self.top(at[0], at[1]) else { return false };
        let around = (-1..=1).flat_map(|n| (-1..=1).map(move |k| (n as f32 * SQUARE, k as f32 * SQUARE)));
        let same = around.filter(|(x, y)| self.top(at[0] + x, at[1] + y).is_some_and(|other| (other - top).abs() < FLAT.1)).count();
        same >= FLAT.0 || self.street(at).is_some_and(|low| top - low > TOWERS)
    }

    /// Whether somebody there, on its way that way (one long, level), is in a building. The outermost square of one is often no more
    /// than a ledge, so the next one counts too.
    fn is_in_house(&self, at: Vector, way: [f32; 2]) -> bool {
        self.within(at) && [0., 1.45 * SQUARE].into_iter().map(|far| [at[0] + way[0] * far, at[1] + way[1] * far, at[2]]).any(|at| self.within(at) && self.is_house(at))
    }

    /// What somebody has under the feet there: a roof or the street.
    pub fn under(&self, at: Vector) -> Option<f32> {
        self.top(at[0], at[1]).filter(|top| *top <= at[2] + STEP).or_else(|| self.street(at)).filter(|low| *low <= at[2] + STEP)
    }

    /// Somebody flies from there to there. Trees and lamps are passed, and whoever is in a building already goes on until it is out of
    /// it.
    pub fn meets(&self, from: Vector, to: Vector) -> Option<Met> {
        let goes: Vector = std::array::from_fn(|n| to[n] - from[n]);
        let far = goes.iter().map(|part| part * part).sum::<f32>().sqrt();
        let level = goes[0].hypot(goes[1]).max(0.01);
        let way = [goes[0] / level, goes[1] / level];
        let steps = (far / EVERY).ceil().max(1.);
        let (mut last, mut was) = (from, self.is_in_house(from, way));
        for n in 1..=steps as usize {
            let at: Vector = std::array::from_fn(|part| from[part] + goes[part] * n as f32 / steps);
            let now = self.is_in_house(at, way);
            if let Some(top) = self.top(at[0], at[1]).filter(|top| *top > at[2]) {
                if let Some(low) = self.street(at).filter(|low| at[2] < *low && low - at[2] <= STEP) {
                    return Some(Met::Ground([at[0], at[1], low]));
                }
                let above = last[2] >= top;
                if now && !was && !above && top > last[2] + STEP {
                    return Some(Met::Wall(last));
                }
                if (above || now && !was) && (now || self.street(at).is_none_or(|low| top - low < LOW)) {
                    return Some(Met::Ground([at[0], at[1], top]));
                }
            }
            (last, was) = (at, now);
        }
        None
    }

    /// Whether a building is so close before somebody that it can have stopped it. What is no higher than a bench is none.
    pub fn stops(&self, at: Vector, way: Vector) -> bool {
        let level = way[0].hypot(way[1]);
        let way = [way[0] / level.max(0.01), way[1] / level.max(0.01)];
        level > 0.2 && (0..=8).map(|n| n as f32 * EVERY).any(|far| self.is_in_house([at[0] + way[0] * far, at[1] + way[1] * far, at[2] + TALL], way))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A street, a house of thirty meters that is twenty high, a lamp, and a tree.
    fn city() -> City {
        let row = |k: usize| (0..60).map(move |n| match n { 20..30 => 200, 40 => 60 * i16::from(k == 5), 50..53 if (4..7).contains(&k) => 90 + 9 * (n - 50) as i16 - 22 * (k - 4) as i16, _ => 0 });
        City::read(&json!([0, 0, 60, (0..12).flat_map(row).collect::<Vec<i16>>()])).unwrap()
    }

    #[test]
    fn walls_stop_and_streets_and_roofs_hold() {
        let city = city();
        let Some(Met::Wall(at)) = city.meets([5000., 1600., 1000.], [7000., 1600., 900.]) else { panic!() };
        assert!((5890. ..6000.).contains(&at[0]) && city.stops([5900., 1600., 1000.], [1., 0., 0.]) && !city.stops([4000., 1600., 1000.], [1., 0., 0.]));
        // Nor is something just as high as the hero is, a lamp, or what is below.
        assert!(!city.stops([5900., 1600., 1700.], [1., 0., 0.]) && !city.stops([11_900., 1600., 100.], [1., 0., 0.]) && !city.stops([5900., 1600., 100.], [0., 0., -1.]));
        // Over it there is nothing, and from above one lies on the roof.
        assert_eq!(city.meets([5000., 1600., 2100.], [7000., 1600., 2050.]), None);
        assert!(matches!(city.meets([7000., 1600., 2100.], [7100., 1600., 1900.]), Some(Met::Ground([_, _, z])) if z == 2000.));
        assert!(matches!(city.meets([3000., 1600., 100.], [3100., 1600., -60.]), Some(Met::Ground([_, _, z])) if z == 0.));
        assert_eq!((city.under([7000., 1600., 2100.]), city.under([6100., 1600., 60.]), city.under([3000., 1600., 100.])), (Some(2000.), Some(0.), Some(0.)));
    }

    #[test]
    fn lamps_are_passed_and_under_a_tree_there_is_a_street() {
        let city = city();
        assert_eq!(city.meets([11_000., 1600., 300.], [13_000., 1600., 200.]), None);
        // It falls next to the lamp, in its square, and doesn't go through the street.
        let mut at = [11_900., 1600., 320.];
        let there = (0..40).find_map(|_| { let to = [at[0] + 12., at[1], at[2] - 20.]; let met = city.meets(at, to); at = to; met });
        assert!(matches!(there, Some(Met::Ground([_, _, z])) if z == 0.), "{there:?}");
        // Out from under the tree, and down below it.
        assert_eq!(city.meets([15_200., 1600., 300.], [16_500., 1600., 200.]), None);
        assert!(matches!(city.meets([15_200., 1600., 100.], [15_250., 1600., -50.]), Some(Met::Ground([_, _, z])) if z == 0.));
        // Through its leaves, from above too, and whoever flies against it isn't stopped by a building.
        assert_eq!(city.meets([14_000., 1600., 300.], [16_500., 1600., 200.]), None);
        assert!(matches!(city.meets([15_300., 1600., 9000.], [15_310., 1600., -50.]), Some(Met::Ground([_, _, z])) if z == 0.) && !city.stops([14_800., 1600., 100.], [1., 0., 0.]));
        // Outside of the map there is nothing.
        assert_eq!(city.meets([-900., 1600., 100.], [-800., 1600., -500.]), None);
    }
}
