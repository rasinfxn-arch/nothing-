//! Crawling on walls, as a thing of our own: DCUO's climbing only runs, and lets go of a wall by itself. Who crawls is OFF away from the wall and
//! looks at it, as the moves have it (`tools/crawl.py`). Here is how it goes on from one place to the next: along the wall, around its corners
//! inside and outside, and over its upper edge. `asks` is `walls::cast`.
use crate::walls::Hit;

type Vector = [f32; 3];

/// From the middle of the body to the wall, as its hands and feet reach it (`WALL` there), for a body as large as DCUO's usual one (`size` 1).
pub const OFF: f32 = 69.;
/// How fast: a hand takes it 74 further while it holds, 0.56 of a round of 17 pictures (`STRIDE`, `HOLDS`, `WAYS`).
pub const FAST: f32 = 233.;
/// Where it feels for the wall, over its feet, and how big a ball it does that with.
const FEELS: [f32; 3] = [55., 110., 165.];
const BALL: f32 = 14.;
/// Where it feels for what sticks out of the wall: from so high over its feet, seven times so far apart, going up and going down; and from how much
/// further out. Deeper than that is a ceiling.
const LEDGES: [f32; 2] = [44., -16.];
const APART: f32 = 29.;
const DEEP: f32 = 110.;
/// How far behind the face of the wall it looks for what comes after a corner or an edge.
const BEHIND: f32 = 45.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// There, on a wall that looks that way.
    On(Vector, Vector),
    /// Around a corner: by way of, to, and which way the wall looks there.
    Around(Vector, Vector, Vector),
    /// Over the upper edge, onto what is there.
    Over(Vector),
    /// Nothing to hold on to.
    Gone,
}

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

fn up(at: Vector, much: f32) -> Vector {
    [at[0], at[1], at[2] + much]
}

/// Which way a wall looks over the ground; None: it isn't one.
fn flat(way: Vector) -> Option<Vector> {
    let long = way[0].hypot(way[1]);
    (way[2].abs() < 0.6 && long > 0.1).then(|| [way[0] / long, way[1] / long, 0.])
}

/// To the right, for whoever looks at the wall.
pub fn right(way: Vector) -> Vector {
    [way[1], -way[0], 0.]
}

/// At each height: how far the wall is, and which way it looks.
fn feels(at: Vector, way: Vector, off: f32, asks: &impl Fn(Vector, Vector, f32) -> Option<Hit>) -> [Option<(f32, Vector)>; 3] {
    FEELS.map(|high| {
        let from = up(at, high);
        let hit = asks(from, plus(from, way, -(off + DEEP + 25.)), BALL)?;
        let looks = flat(hit.way).filter(|looks| dot(*looks, way) > 0.5)?;
        Some((dot(plus(from, hit.at, -1.), way), looks))
    })
}

/// Whether there is enough of a wall to hold on to, for somebody who is at it: which way it looks.
pub fn holds(at: Vector, way: Vector, size: f32, asks: impl Fn(Vector, Vector, f32) -> Option<Hit>) -> Option<Vector> {
    let way = flat(way)?;
    let there = feels(at, way, OFF * size, &asks);
    (there.iter().flatten().count() >= 2).then(|| there[1].or(there[0]).map_or(way, |one| one.1))
}

/// From `at`, on a wall that looks `way`, so far to the right and up, for a body of that `size`.
pub fn step(at: Vector, way: Vector, [aside, high]: [f32; 2], size: f32, asks: impl Fn(Vector, Vector, f32) -> Option<Hit>) -> Step {
    let off = OFF * size;
    let (hand, chest) = (right(way).map(|part| part * if aside < 0. { -1. } else { 1. }), up(at, FEELS[1]));
    // Into a corner: it goes on on the other wall.
    if aside != 0. {
        if let Some(hit) = asks(chest, plus(chest, hand, off + aside.abs()), BALL) {
            if let Some(looks) = flat(hit.way).filter(|looks| dot(*looks, hand) < -0.6) {
                let gap = dot(plus(chest, hit.at, -1.), looks);
                if gap < off + aside.abs() {
                    return Step::On(plus(at, looks, (off - gap).clamp(-6., 6.)), looks);
                }
            }
        }
    }
    let to = up(plus(at, hand, aside.abs()), high);
    let there = feels(to, way, off, &asks);
    if there[1].is_none() && there[2].is_none() && high >= 0. && (high > 0. || there[0].is_some()) {
        // Its head is over the edge. What is there to stand on?
        let over = plus(up(at, FEELS[2] + 75.), way, -(off + BEHIND));
        let free = asks(up(at, FEELS[1]), up(at, FEELS[2] + 75.), 30.).is_none() && asks(up(at, FEELS[2] + 75.), over, 30.).is_none();
        if let Some(hit) = free.then(|| asks(over, up(over, -260.), BALL)).flatten().filter(|hit| hit.way[2] > 0.6) {
            if high > 0. {
                return Step::Over([over[0], over[1], hit.at[2]]);
            }
        }
        if there[0].is_some() && high > 0. {
            return Step::On(at, way);
        }
    }
    if let Some((near, _)) = there.iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0)) {
        // A ledge: out and around it, as far as the arms go.
        let near = (0..7).filter_map(|n| {
            let from = plus(up(to, LEDGES[usize::from(high < 0.)] + APART * n as f32), way, DEEP);
            let hit = asks(from, plus(from, way, -(DEEP + off)), BALL)?;
            Some(dot(plus(from, hit.at, -1.), way) - DEEP).filter(|gap| *gap > BALL + 4. - DEEP)
        }).fold(*near, f32::min);
        let looks = there[1].or(there[2]).or(there[0]).map_or(way, |one| one.1);
        // What sticks out of the wall it goes over, smoothly.
        return Step::On(plus(to, way, (off - near).clamp(-5., 5.)), looks);
    }
    if aside != 0. {
        // Around the corner.
        let from = up(plus(plus(to, hand, 60.), way, -(off + BEHIND)), FEELS[1]);
        if let Some(hit) = asks(from, plus(from, hand, -190.), BALL) {
            if let Some(looks) = flat(hit.way).filter(|looks| dot(*looks, hand) > 0.4) {
                let there = plus([hit.at[0], hit.at[1], at[2]], looks, off);
                let over = plus(there, way, off + BEHIND);
                let free = asks(chest, up(over, FEELS[1]), 30.).is_none() && asks(up(over, FEELS[1]), up(there, FEELS[1]), 30.).is_none();
                if free {
                    return Step::Around(over, there, looks);
                }
            }
        }
    }
    // It ends there: no further. And where it was, is there still something?
    if feels(at, way, off, &asks).iter().flatten().next().is_some() { Step::On(at, way) } else { Step::Gone }
}

/// Where somebody is at a share of its way around a corner.
pub fn around(from: Vector, over: Vector, to: Vector, share: f32) -> Vector {
    let (a, b, c) = ((1. - share) * (1. - share), 2. * share * (1. - share), share * share);
    std::array::from_fn(|n| a * from[n] + b * over[n] + c * to[n])
}

/// And over an edge: first up, then ahead.
pub fn over(from: Vector, to: Vector, share: f32) -> Vector {
    let soft = |x: f32| { let x = x.clamp(0., 1.); x * x * (3. - 2. * x) };
    let (goes, rises) = (soft((share - 0.34) / 0.66), soft(share / 0.56));
    let top = to[2].max(from[2]) + 14.;
    [from[0] + (to[0] - from[0]) * goes, from[1] + (to[1] - from[1]) * goes, from[2] + (top - from[2]) * rises + (to[2] - top) * soft((share - 0.66) / 0.34)]
}

/// Which of the eight ways that is (`way0` up, and on around to the right); None: nowhere.
pub fn which(aside: f32, high: f32, had: Option<u8>) -> Option<u8> {
    if aside.hypot(high) < 0.3 {
        return None;
    }
    let eighths = aside.atan2(high) / std::f32::consts::FRAC_PI_4;
    // A little over the border it stays as it was.
    if let Some(had) = had.filter(|had| ((eighths - f32::from(*had) + 4.).rem_euclid(8.) - 4.).abs() < 0.62) {
        return Some(had);
    }
    Some(eighths.round().rem_euclid(8.) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A house from x = 0 to 1000 and y = 0 to 1000, and so high. What a ball touches of it from outside.
    fn house(high: f32) -> impl Fn(Vector, Vector, f32) -> Option<Hit> {
        move |from, to, wide| {
            let (low, top) = ([-wide, -wide, -1e6], [1000. + wide, 1000. + wide, high + wide]);
            let (mut first, mut last, mut way) = (0f32, 1f32, [0.; 3]);
            for n in 0..3 {
                let goes = to[n] - from[n];
                if goes.abs() < 1e-6 {
                    if from[n] <= low[n] || from[n] >= top[n] { return None }
                    continue;
                }
                let (a, b) = ((low[n] - from[n]) / goes, (top[n] - from[n]) / goes);
                if a.min(b) > first {
                    first = a.min(b);
                    way = [0.; 3];
                    way[n] = -goes.signum();
                }
                last = last.min(a.max(b));
            }
            (first < last && way != [0.; 3]).then(|| Hit { at: plus(plus(from, plus(to, from, -1.), first), way, -wide), way })
        }
    }

    /// So many pictures with the stick that way.
    fn goes(mut at: Vector, mut way: Vector, aside: f32, high: f32, many: usize, tall: f32) -> (Vector, Vector, Option<Step>) {
        for _ in 0..many {
            match step(at, way, [aside * FAST / 60., high * FAST / 60.], 1., house(tall)) {
                Step::On(there, looks) => (at, way) = (there, looks),
                other => return (at, way, Some(other)),
            }
        }
        (at, way, None)
    }

    #[test]
    fn it_keeps_to_the_wall() {
        // At the side that looks back along x. It was a little too near.
        let (at, way, other) = goes([-42., 500., 300.], [-1., 0., 0.], 0., 1., 60, 5000.);
        assert!(other.is_none() && (at[0] + OFF).abs() < 0.5 && (at[2] - 300. - FAST).abs() < 1. && way == [-1., 0., 0.], "{at:?}");
        // Whoever looks along x has y on the right.
        assert!(goes(at, way, 1., 0., 60, 5000.).0[1] > 700.);
        assert!(holds([-60., 500., 300.], [-1., 0., 0.], 1., house(5000.)).is_some());
        assert!(holds([-60., 500., 300.], [-1., 0., 0.], 1., house(340.)).is_none());
    }

    #[test]
    fn it_climbs_around_a_ledge() {
        // A ledge nearly a meter deep, from 600 to 640, on that same wall.
        let wall = house(5000.);
        let ledge = |from: Vector, to: Vector, wide: f32| {
            let moved = |at: Vector| [at[0] + 85., at[1], at[2] - 640.];
            let top = house(0.)(moved(from), moved(to), wide).filter(|hit| hit.at[2] > -40.).map(|hit| Hit { at: [hit.at[0] - 85., hit.at[1], hit.at[2] + 640.], way: hit.way });
            let far = |hit: &Hit| (0..3).map(|n| (hit.at[n] - from[n]).powi(2)).sum::<f32>();
            [top, wall(from, to, wide)].into_iter().flatten().min_by(|a, b| far(a).total_cmp(&far(b)))
        };
        let (mut at, mut out) = ([-OFF, 500., 200.], 0f32);
        for _ in 0..400 {
            let Step::On(there, way) = step(at, [-1., 0., 0.], [0., FAST / 60.], 1., ledge) else { panic!("{at:?}") };
            assert_eq!(way, [-1., 0., 0.]);
            at = there;
            out = out.min(at[0]);
        }
        assert!((out + OFF + 85.).abs() < 3. && at[2] > 1500. && (at[0] + OFF).abs() < 1., "{out} {at:?}");
    }

    #[test]
    fn it_goes_around_a_corner_and_over_the_edge() {
        let (at, _, other) = goes([-OFF, 900., 300.], [-1., 0., 0.], 1., 0., 200, 5000.);
        let Some(Step::Around(over, to, way)) = other else { panic!("{other:?}") };
        assert!(at[1] > 950. && at[1] < 1080. && way == [0., 1., 0.] && (to[1] - 1000. - OFF).abs() < 1. && to[0] > 0., "{at:?} {to:?}");
        assert!((around(at, over, to, 1.)[0] - to[0]).abs() < 0.1 && holds(to, way, 1., house(5000.)).is_some());
        let (at, _, other) = goes([-OFF, 500., 300.], [-1., 0., 0.], 0., 1., 400, 900.);
        let Some(Step::Over(to)) = other else { panic!("{other:?}") };
        assert!((to[2] - 900.).abs() < 1. && to[0] > 20., "{at:?} {to:?}");
        // Never through the edge.
        for n in 0..=100 {
            let there = super::over(at, to, n as f32 / 100.);
            assert!(there[0] < -20. || there[2] > 899., "{n} {there:?}");
        }
    }

    #[test]
    fn eight_ways() {
        assert_eq!([(0., 1.), (1., 1.), (1., 0.), (0., -1.), (-1., 0.), (0.1, 0.1)].map(|(a, b)| which(a, b, None)), [Some(0), Some(1), Some(2), Some(4), Some(6), None]);
        // Near the border it doesn't go to and fro.
        assert_eq!(which(0.5, 1., Some(0)), Some(0));
        assert_eq!(which(0.5, 1., Some(1)), Some(1));
    }
}
