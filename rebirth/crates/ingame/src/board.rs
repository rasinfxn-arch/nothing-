//! A silver surfboard under whoever skims, in every game that sees them.
//!
//! DCUO's skimming puts a small disc of light under each foot, an effect that hangs on the foot itself. Where both are, and which way they
//! face, is where the board has to be. The moves of `tools/surf.py` stand wide on it; whoever picked another style for skimming has the feet
//! close together, and keeps the discs.
//!
//! The board is drawn over the finished picture, hidden by whatever is before it. That picture is older than what the game knows by then, and
//! at full speed that is a meter. So the last few moments are kept, each with where the game's camera was: the one whose camera is the
//! picture's is the right one.
use crate::inside::{read, CAMERA, CONTROLLER, WAY_NOW};
use crate::shade::Camera;
use crate::sprites::Corner;
use crate::things;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

type Vector = [f32; 3];

const DISC: &str = "FXGEN105_FX_SKIMMING_DISC";
/// `ParticleSystemComponent`: whose it is, how it stands in the world (three axes, then its place), and what it shows.
const OWNER: usize = 0x74;
const STANDS: usize = 0xa0;
const TEMPLATE: usize = 0x224;
/// Of anything that is seen: it is hidden, or not. "Yes" and "no" as DCUO's scripts write them.
const HIDE: usize = 0x33_15d0;
const YES: u8 = 0x27;
const NO: u8 = 0x28;
/// Of a body: where it is, and how it is turned (a whole turn is 65536).
const PLACE: usize = 0xd0;
const YAW: usize = 0xe0;
/// With its feet further apart than that somebody stands on a board. DCUO's own discs are 37 cm apart.
const APART: f32 = 52.;
/// So far under the discs its top is.
const UNDER: f32 = 1.5;
/// So many of the game's objects are looked at in one step.
const LOOKS_AT: usize = 9000;
const MOMENTS: usize = 8;

/// One foot's disc: its number among the game's objects, where it is, and whether it is hidden.
struct Disc {
    number: usize,
    object: usize,
    hidden: bool,
}

/// A board: its middle, and its three ways: to the left, ahead and up.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Lies {
    middle: Vector,
    left: Vector,
    ahead: Vector,
    up: Vector,
}

/// Where the game's camera was, and all boards then.
type Moment = (Vector, Vec<Lies>);

#[derive(Default)]
struct All {
    found: Vec<Disc>,
    looking: usize,
    steps: u32,
    class: usize,
    others: Vec<usize>,
    /// Which of what effects show is the disc.
    names: HashMap<usize, bool>,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);
static MOMENTS_: Mutex<VecDeque<Moment>> = Mutex::new(VecDeque::new());
/// The game's camera, and whose two discs are a board: for looking at them once more when the picture is drawn.
static LIVE: Mutex<(usize, Vec<([usize; 2], usize)>)> = Mutex::new((0, Vec::new()));

fn dot(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| a[n] * b[n]).sum()
}

fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: Vector) -> Vector {
    let long = dot(a, a).sqrt().max(1e-4);
    a.map(|part| part / long)
}

fn plus(a: Vector, b: Vector, much: f32) -> Vector {
    std::array::from_fn(|n| a[n] + b[n] * much)
}

/// The board under two feet. `ups`: which way is up for each of them; `looks`: which way the hero looks. None: that is nobody on a board.
fn under(feet: [Vector; 2], ups: [Vector; 2], looks: Vector) -> Option<Lies> {
    let way = plus(feet[0], feet[1], -1.);
    let far = dot(way, way).sqrt();
    if !(APART..400.).contains(&far) || !far.is_finite() {
        return None;
    }
    let ahead = unit(if dot(way, looks) < 0. { way.map(|part| -part) } else { way });
    let left = unit(cross(ahead, unit(plus(ups[0], ups[1], 1.))));
    // To the left hand, however the game counts its ways.
    let up = cross(left, ahead);
    let middle = plus(plus(feet[0], way, -0.5), up, -UNDER);
    Some(Lies { middle, left, ahead, up })
}

/// The board on two discs of somebody.
unsafe fn on(discs: [usize; 2], owner: usize) -> Option<Lies> {
    let [one, other] = discs.map(|disc| read::<[[f32; 4]; 4]>(disc, STANDS));
    let place = |stands: &[[f32; 4]; 4]| [stands[3][0], stands[3][1], stands[3][2]];
    // A disc lies face down on the sole.
    let up = |stands: &[[f32; 4]; 4]| unit([-stands[2][0], -stands[2][1], -stands[2][2]]);
    let yaw = read::<i32>(owner, YAW) as f32 / 65536. * std::f32::consts::TAU;
    under([place(&one), place(&other)], [up(&one), up(&other)], [yaw.cos(), yaw.sin(), 0.])
}

/// On the game's own time: finds the discs, hides them under a board, and keeps where the boards are. `body`: the player's own.
pub unsafe fn tick(body: usize) {
    let Ok(mut all) = ALL.lock() else { return };
    let all = all.get_or_insert_with(All::default);
    all.steps = all.steps.wrapping_add(1);
    let (objects, many) = things::objects();
    let All { found, looking, steps, class: burns, others, names } = all;
    let is_disc = |names: &HashMap<usize, bool>, object: usize| names.get(&read::<usize>(object, TEMPLATE)).copied().unwrap_or(false);
    found.retain(|disc| disc.number < many && read::<usize>(objects, 8 * disc.number) == disc.object && things::class(disc.object) == *burns && is_disc(names, disc.object));
    let end = (*looking + LOOKS_AT).min(many);
    for number in *looking..end {
        let object = read::<usize>(objects, 8 * number);
        if object == 0 {
            continue;
        }
        let class = things::class(object);
        if class != *burns {
            if *burns != 0 || class == 0 || others.contains(&class) {
                continue;
            }
            if things::text(class) != "ParticleSystemComponent" {
                others.push(class);
                continue;
            }
            *burns = class;
            others.clear();
        }
        let shows = read::<usize>(object, TEMPLATE);
        if shows != 0 && *names.entry(shows).or_insert_with(|| things::text(shows).to_uppercase() == DISC) && !found.iter().any(|disc| disc.object == object) {
            found.push(Disc { number, object, hidden: false });
        }
    }
    *looking = if end >= many { 0 } else { end };
    // Two of them on the same body are its feet.
    let (mut boards, mut live) = (Vec::new(), Vec::new());
    let mut owners: Vec<usize> = found.iter().map(|disc| read::<usize>(disc.object, OWNER)).filter(|owner| *owner != 0).collect();
    owners.sort_unstable();
    owners.dedup();
    for owner in owners {
        let at: Vector = read(owner, PLACE);
        // Whoever rode before may still have the discs of then, wherever that was: the two nearest are those of now.
        let away = |n: &usize| { let from = plus(read::<Vector>(found[*n].object, STANDS + 48), at, -1.); dot(from, from) };
        let mut feet: Vec<usize> = (0..found.len()).filter(|n| read::<usize>(found[*n].object, OWNER) == owner && away(n) < 400. * 400.).collect();
        feet.sort_by(|a, b| away(a).total_cmp(&away(b)));
        feet.truncate(2);
        let lies = match feet[..] {
            [a, b] => {
                let discs = [found[a].object, found[b].object];
                let lies = on(discs, owner);
                live.extend(lies.map(|_| (discs, owner)));
                lies
            }
            _ => None,
        };
        for n in feet {
            let disc = &mut found[n];
            if lies.is_some() && (!disc.hidden || *steps % 12 == 0) {
                things::call(HIDE, disc.object, &[YES]);
                disc.hidden = true;
            } else if lies.is_none() && disc.hidden {
                things::call(HIDE, disc.object, &[NO]);
                disc.hidden = false;
            }
        }
        boards.extend(lies);
    }
    // The controller hangs on the way a body moves, not on the body.
    let way = if body == 0 { 0 } else { read::<usize>(body, WAY_NOW) };
    let controller = if way == 0 { 0 } else { read::<usize>(way, CONTROLLER) };
    let camera = if controller == 0 { 0 } else { read::<usize>(controller, CAMERA) };
    let eye = eye(camera);
    if let Ok(mut now) = LIVE.lock() {
        *now = (camera, live);
    }
    if let Ok(mut moments) = MOMENTS_.lock() {
        moments.push_back((eye, boards));
        while moments.len() > MOMENTS {
            moments.pop_front();
        }
    }
}

/// Where a camera of the game sees from.
pub(crate) unsafe fn eye(camera: usize) -> Vector {
    if camera == 0 { [0.; 3] } else { read(camera, SEES_FROM) }
}

/// `DCPlayerCamera`, its `CameraCache`: from where it saw last.
const SEES_FROM: usize = 0x380;

/// Whether there is a board to draw.
pub fn any() -> bool {
    MOMENTS_.lock().is_ok_and(|moments| moments.back().is_some_and(|moment| !moment.1.is_empty()))
}

/// The board itself, as triangles: where each corner is, in centimeters (left, ahead, up), and which way the surface looks there.
fn shape() -> &'static Vec<[(Vector, Vector); 3]> {
    static SHAPE: OnceLock<Vec<[(Vector, Vector); 3]>> = OnceLock::new();
    SHAPE.get_or_init(|| file().unwrap_or_else(made))
}

/// The crew's own board (`tools/board.py`), if it is on this computer: six numbers a corner, three corners a triangle.
fn file() -> Option<Vec<[(Vector, Vector); 3]>> {
    let content = std::env::var_os("DCUO_CONTENT").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")))?;
    read_shape(&std::fs::read(content.join("VFX").join("BOARD.BIN")).ok()?)
}

fn read_shape(bytes: &[u8]) -> Option<Vec<[(Vector, Vector); 3]>> {
    let numbers: Vec<f32> = bytes.chunks_exact(4).map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]])).collect();
    let good = !numbers.is_empty() && numbers.len() % 18 == 0 && numbers.len() < 18 * 6000 && numbers.iter().all(|number| number.is_finite() && number.abs() < 400.);
    good.then(|| numbers.chunks_exact(18).map(|corners| std::array::from_fn(|n| { let c = &corners[6 * n..]; ([c[0], c[1], c[2]], unit([c[3], c[4], c[5]])) })).collect())
}

/// One like it, for whoever has none: a long oval, thick in the middle, thin at its edge.
fn made() -> Vec<[(Vector, Vector); 3]> {
    const AROUND: usize = 40;
    const RINGS: usize = 5;
    let at = |ring: usize, n: usize, side: f32| -> Vector {
        let (s, c) = (n as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
        let out = (ring as f32 / RINGS as f32).powf(0.7);
        let thick = 3.6 * (1. - out.powi(4)).max(0.).sqrt();
        [34.5 * out * c, 158. * out * s, -3.6 + side * thick + 5. * (out * s).powi(4)]
    };
    let mut out = Vec::new();
    for side in [1., -1.] {
        for ring in 0..RINGS {
            for n in 0..AROUND {
                let [a, b, c, d] = [at(ring, n, side), at(ring + 1, n, side), at(ring + 1, n + 1, side), at(ring, n + 1, side)];
                let looks = |p: Vector| unit([p[0] / 34.5 * 0.9, p[1] / 158. * 0.4, side]);
                for [x, y, z] in [[a, b, c], [a, c, d]] {
                    out.push([(x, looks(x)), (y, looks(y)), (z, looks(z))]);
                }
            }
        }
    }
    out
}

/// All boards as the camera sees them, as triangles for the graphics card. `bright`: how much light there is, 0 to 1.
pub fn shown(camera: &Camera, bright: f32) -> Vec<Corner> {
    let boards = {
        // When the graphics card is quick, the picture is done before the game goes on: then what it is made of is what there is right now.
        // Looked at first, so that nothing newer than the kept moments gets in.
        let now: Option<Moment> = LIVE.lock().ok().filter(|now| now.0 != 0).map(|now| unsafe { (eye(now.0), now.1.iter().filter_map(|(discs, owner)| on(*discs, *owner)).collect()) });
        let Ok(moments) = MOMENTS_.lock() else { return Vec::new() };
        let away = |moment: &&Moment| dot(plus(moment.0, camera.at, -1.), plus(moment.0, camera.at, -1.));
        let Some(moment) = moments.iter().chain(&now).min_by(|a, b| away(a).total_cmp(&away(b))) else { return Vec::new() };
        moment.1.clone()
    };
    let mut out = Vec::new();
    for lies in boards {
        let turned = |v: Vector| plus(plus(lies.left.map(|part| part * v[0]), lies.ahead, v[1]), lies.up, v[2]);
        let from = plus(lies.middle, camera.at, -1.);
        if dot(from, from) > 60_000. * 60_000. {
            continue;
        }
        for corners in shape() {
            let places = corners.map(|corner| plus(from, turned(corner.0), 1.));
            let seen = places.map(|place| [dot(place, camera.right) * camera.lens[0], dot(place, camera.up) * camera.lens[1], dot(place, camera.ahead)]);
            let looks = corners.map(|corner| turned(corner.1));
            // Only what looks this way: a board hides nothing of itself but its other side.
            let side = looks.iter().zip(&places).map(|(look, place)| dot(*look, *place)).sum::<f32>();
            if side >= 0. || seen.iter().any(|seen| seen[2] < 30.) || [0, 1].iter().any(|n| seen.iter().all(|seen| seen[*n] > seen[2]) || seen.iter().all(|seen| seen[*n] < -seen[2])) {
                continue;
            }
            out.extend(std::array::from_fn::<_, 3, _>(|n| Corner([seen[n][0], seen[n][1], seen[n][2], 0., 0., 1., 0., 0., bright, 0., 0., 0.9, looks[n][0], looks[n][1], looks[n][2], corners[n].0[1] / 160.])));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lies_under_both_feet() {
        // The left foot half a meter ahead of the right one, on a board whose nose is up.
        let feet = [[0., 50., 20.], [0., -50., 0.]];
        let up = unit([0., -0.2, 1.]);
        let lies = under(feet, [up; 2], [0., 1., 0.]).unwrap();
        assert!(lies.ahead[1] > 0.9 && lies.ahead[2] > 0.15 && lies.up[2] > 0.9 && dot(lies.up, lies.ahead).abs() < 1e-3);
        assert!((lies.middle[2] - 10.).abs() < 2. && lies.middle[1].abs() < 1.);
        // Whichever foot is told of first, it points where the hero looks.
        assert!(dot(under([feet[1], feet[0]], [up; 2], [0., 1., 0.]).unwrap().ahead, lies.ahead) > 0.99);
        assert_eq!(under([[0., 18., 0.], [0., -18., 0.]], [up; 2], [0., 1., 0.]), None, "that is somebody on DCUO's own discs");
    }

    #[test]
    fn the_right_moment_is_drawn() {
        let camera = Camera { at: [0., -300., 100.], ..Camera::USUAL };
        let lies = |y: f32| under([[0., y + 50., 0.], [0., y - 50., 0.]], [[0., 0., 1.]; 2], [0., 1., 0.]).unwrap();
        *MOMENTS_.lock().unwrap() = [([0., -900., 100.], vec![lies(-600.)]), ([0., -300., 100.], vec![lies(0.)]), ([0., 300., 100.], vec![lies(600.)])].into_iter().collect();
        assert!(any());
        let corners = shown(&camera, 1.);
        assert!(corners.len() > 300 && corners.len() % 3 == 0);
        let far = corners.iter().map(|corner| corner.0[2]).sum::<f32>() / corners.len() as f32;
        assert!((far - 300.).abs() < 60., "{far}");
        MOMENTS_.lock().unwrap().clear();
    }

    #[test]
    fn a_board_out_of_a_file_is_one() {
        let bytes = |numbers: &[f32]| numbers.iter().flat_map(|number| number.to_le_bytes()).collect::<Vec<u8>>();
        assert_eq!(read_shape(&bytes(&[1.; 36])).unwrap().len(), 2);
        assert!(read_shape(&bytes(&[1.; 20])).is_none() && read_shape(&[]).is_none() && read_shape(&bytes(&[f32::NAN; 18])).is_none());
        assert!(made().len() > 500 && made().iter().flatten().all(|corner| corner.0[0].abs() < 36. && corner.0[1].abs() < 165.));
    }
}
