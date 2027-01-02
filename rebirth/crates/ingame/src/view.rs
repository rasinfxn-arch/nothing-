//! A camera of our own. DCUO's comes after the hero too slowly for a car. Its scripts ask `DCPlayerCamera.UpdateViewTarget` once a picture from where it
//! is to be seen; here that is asked first, and what it found is changed after: for who drives, and for the free camera. Nothing else of it is touched.

use crate::inside::{self, read};
use crate::things::{self, BASE};
use crate::{walls, ways};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

type Vector = [f32; 3];
const WHOLE: f32 = 65_536. / TAU;
/// What the camera found lies in itself, somewhere there: a place, three turns and how wide it sees.
const LIES: std::ops::Range<usize> = 0x200..0x600;
/// What the picture is really made from: `vEyePosition`, `rEyeRotation`, `vDefaultUp`, `vEmergencyUp`, and up, right and ahead two times.
const EYE: usize = 0x63c;
const TURN: usize = EYE + 12;
const WAYS: [usize; 2] = [EYE + 48, EYE + 84];
/// The eye once more, in what all its cameras share.
const SHARED: usize = 0x804;

/// A car to come after: where it is, how it is turned, how fast it is.
#[derive(Clone, Copy)]
struct Car {
    at: Vector,
    yaw: f32,
    speed: f32,
    heard: u64,
}

#[derive(Default)]
struct View {
    car: Option<Car>,
    free: bool,
    stick: [f32; 2],
    /// Where the free one is.
    at: Option<Vector>,
    /// And how it is turned: up, and around. The game's own stays behind the hero, who stands still.
    turn: Option<[f32; 2]>,
    /// How the one behind the car is turned and how far away it is, and how the player turned it beside that, and when.
    yaw: Option<f32>,
    away: f32,
    beside: [f32; 2],
    touched: u64,
    /// How far the mouse went since the last picture, and how the right stick is held.
    mouse: [f32; 2],
    right: [f32; 2],
    then: u64,
    noted: bool,
    /// What the game had where ours is now: it gets that back before it goes on.
    theirs: Vec<(usize, [u8; 12], [u8; 12])>,
    /// Whose that is.
    camera: usize,
    /// Where somebody sits that isn't seen: no wall.
    sit: Vec<Vector>,
    /// How wide it sees for as long as somebody rides, and since when a wall is behind the car.
    wide: Option<f32>,
    /// How far from the hero it is around our houses.
    near: Option<f32>,
    /// How far behind the hero it hangs on a web, and where the hero was.
    lags: Vector,
    hero: Option<Vector>,
    /// Where in the camera what it found lies, and which of the two eyes there are.
    lies: Vec<usize>,
    eyes: Vec<usize>,
    blocked: Option<u64>,
}

static NOW: Mutex<Option<View>> = Mutex::new(None);
/// How near to the camera our walls are left out, because it stands behind one of them.
static CUT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The game's own camera stays at least so far from the hero.
const NEAR: f32 = 320.;

pub fn cut() -> f32 {
    f32::from_bits(CUT.load(Relaxed))
}

static FREE: AtomicBool = AtomicBool::new(false);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

fn with<T>(work: impl FnOnce(&mut View) -> T) -> Option<T> {
    NOW.lock().ok().map(|mut now| work(now.get_or_insert_default()))
}

/// Once for every move of the hero who drives or rides along. None: it got out.
pub fn follows(car: Option<(Vector, f32, f32)>) {
    with(|view| {
        if car.is_none() {
            (view.car, view.yaw, view.beside, view.wide, view.away, view.blocked) = (None, None, [0.; 2], None, 0., None);
        }
        if let Some((at, yaw, speed)) = car {
            view.car = Some(Car { at, yaw, speed, heard: inside::now() });
        }
    });
}

/// Where the hidden bodies of all who ride are.
pub fn sits(all: Vec<Vector>) {
    with(|view| view.sit = all);
}

/// The first wall from there to there, through whoever rides.
unsafe fn wall(from: Vector, to: Vector, sit: &[Vector]) -> Option<Vector> {
    let way: Vector = std::array::from_fn(|n| to[n] - from[n]);
    let long = way.iter().map(|part| part * part).sum::<f32>().sqrt().max(1.);
    let mut from = from;
    for _ in 0..4 {
        let hit = walls::cast(from, to, 14.)?.at;
        if !sit.iter().any(|one| (one[0] - hit[0]).hypot(one[1] - hit[1]) < 130. && (-280. ..300.).contains(&(hit[2] - one[2]))) {
            return Some(hit);
        }
        from = std::array::from_fn(|n| hit[n] + way[n] / long * 110.);
        if (0..3).map(|n| (to[n] - from[n]) * way[n]).sum::<f32>() <= 0. {
            return None;
        }
    }
    None
}

/// The free camera, on or off.
pub fn frees(yes: bool) {
    FREE.store(yes, Relaxed);
    with(|view| (view.free, view.at, view.stick, view.turn, view.mouse) = (yes, None, [0.; 2], None, [0.; 2]));
}

pub fn is_free() -> bool {
    FREE.load(Relaxed)
}

/// How the stick is held, for the free one.
pub fn moves(stick: [f32; 2]) {
    with(|view| view.stick = stick);
}

pub fn mouse(x: i32, y: i32) {
    if x != 0 || y != 0 {
        with(|view| view.mouse = [view.mouse[0] + x as f32, view.mouse[1] + y as f32]);
    }
}

/// How the right stick is held, from -1 to 1.
pub fn right(x: i16, y: i16) {
    let part = |way: i16| if way.unsigned_abs() > 7000 { f32::from(way) / 32_768. } else { 0. };
    with(|view| view.right = [part(x), part(y)]);
}

/// Looks for the game's function once, and comes in between.
pub unsafe fn finds(objects: usize, many: usize) {
    static LOOKED: AtomicBool = AtomicBool::new(false);
    if LOOKED.swap(true, Relaxed) {
        return;
    }
    let Some(there) = things::native("intADCPlayerCameraexecUpdateViewTarget").map(|there| there + BASE.load(Relaxed)) else {
        return crate::graphics::note("our camera: the game has no such function");
    };
    let mut found = 0;
    for number in 0..many {
        let object = read::<usize>(objects, 8 * number);
        if object == 0 || things::class(object) == 0 || things::text(object) != "UpdateViewTarget" || things::text(things::class(object)) != "Function" {
            continue;
        }
        for place in (0x60..0x130).step_by(4) {
            if read::<usize>(object, place) == there {
                ORIGINAL.store(there, Relaxed);
                ((object + place) as *mut usize).write_unaligned(between as usize);
                found += 1;
            }
        }
    }
    crate::graphics::note(&format!("our camera: in {found} place(s)"));
}

unsafe extern "system" fn between(camera: usize, frame: usize, answer: usize) {
    with(|view| {
        for (place, was, ours) in view.theirs.drain(..) {
            // What the game has put there since is newer than what it gets back.
            if view.camera == camera && read::<[u8; 12]>(camera, place) == ours {
                ((camera + place) as *mut [u8; 12]).write_unaligned(was);
            }
        }
    });
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, usize)>(ORIGINAL.load(Relaxed))(camera, frame, answer);
    let Some(hero) = crate::swing::place().or_else(ways::place) else { return };
    let now = inside::now();
    with(|view| {
        let plain = !view.free && view.car.is_none();
        CUT.store(0, Relaxed);
        if plain {
            view.mouse = [0.; 2];
            // Once it is ours it is that until the game's own has come back.
            let eye: Vector = read(camera, EYE);
            let back = view.near.is_none_or(|near| (far(eye, hero) - near).abs() < 400.);
            if !crate::solid::any() && !crate::swing::goes_on() && !crate::swing::is_just_over() && back {
                (view.then, view.near, view.lags, view.hero) = (now, None, [0.; 3], None);
                return;
            }
        }
        let found: Vec<usize> = LIES.step_by(4).filter(|place| is_view(read(camera, *place), read(camera, place + 12), read(camera, place + 24), hero)).collect();
        if !found.is_empty() && !view.noted {
            view.noted = true;
            crate::graphics::note(&format!("our camera: what it found lies at {found:x?}"));
        }
        // Left behind far away it is no view any more, but it still lies there.
        if view.camera != camera || found.len() > view.lies.len() {
            view.lies = found;
        }
        let places = view.lies.clone();
        let Some(first) = places.first() else { view.camera = camera; return };
        // The first of those can be an old one that nobody turns any more: what the picture is made from is always the game's newest.
        let (eye, turn): (Vector, [i32; 3]) = (read(camera, EYE), read(camera, TURN));
        let wide: f32 = read(camera, first + 24);
        let game = if is_view(eye, turn, wide, hero) { (eye, turn, wide) } else { (read(camera, *first), read(camera, first + 12), wide) };
        let seconds = (now.saturating_sub(view.then) as f32 / 1000.).clamp(0.001, 0.1);
        view.then = now;
        let sit: Vec<Vector> = view.sit.iter().copied().chain([hero]).collect();
        let seen = if plain {
            // Around our houses and on our land the game's own one stands still wherever it was, and the hero leaves. So there it is ours,
            // turned as the game's is, and as far away as the player wants.
            let room = crate::solid::in_room();
            let wants = Some(read::<f32>(camera, crate::camera::WANTS)).filter(|far| far.is_finite()).unwrap_or(600.).clamp(150., if room { 520. } else { 36_000. });
            let to = ahead(game.1[1] as f32 / WHOLE, game.1[0] as f32 / WHOLE);
            // On a web it hangs back a little, and catches up: that is what makes it feel fast.
            let swings = crate::swing::goes_on();
            let went = view.hero.replace(hero).map_or([0.; 3], |was| std::array::from_fn(|n| hero[n] - was[n]));
            if swings && went.iter().all(|part| part.abs() < 1000.) {
                view.lags = std::array::from_fn(|n| view.lags[n] - went[n]);
            }
            let takes = if swings { 0.09 } else { 0.06 };
            view.lags = view.lags.map(|part| (part * (-seconds / takes).exp()).clamp(-330., 330.));
            let (on, way) = (plus([hero[0], hero[1], hero[2] + 160.], view.lags), to.map(|part| -part * wants));
            let open = crate::solid::behind(on, plus(on, way)) * wants - 6.;
            // Something real in the way, or things of ours: in front of that, however near.
            let real = wall(on, plus(on, way), &sit).map_or(f32::MAX, |hit| far(hit, on) - 20.);
            let free = if real < open - 30. { real.max(60.) } else { open.max(NEAR.min(wants)).min(wants) };
            let was = view.near.unwrap_or_else(|| far(game.0, on).clamp(60., wants));
            let much = if free < was { free } else { was + (free - was) * (1. - (-seconds * 5.).exp()) };
            view.near = Some(much);
            if much > open + 8. && open < wants - 7. {
                // Nearer there is no room: what is between it and the hero isn't drawn.
                CUT.store((much - 30.).max(0.).to_bits(), Relaxed);
            }
            let mut at = plus(on, way.map(|part| part / wants * much));
            if room {
                at[2] = at[2].max(hero[2] + 30.);
            }
            Some((at, game.1, game.2))
        } else {
            sees(view, game, now, seconds, |from, to| wall(from, to, &sit))
        };
        let Some((at, turn, wide)) = seen else { return };
        let (yaw, pitch) = (turn[1] as f32 / WHOLE, turn[0] as f32 / WHOLE);
        let (on, right) = (ahead(yaw, pitch), [-yaw.sin(), yaw.cos(), 0.]);
        let up = [-yaw.cos() * pitch.sin(), -yaw.sin() * pitch.sin(), pitch.cos()];
        let bytes = |part: [f32; 3]| -> [u8; 12] { std::mem::transmute(part) };
        let mut ours: Vec<(usize, [u8; 12])> = vec![];
        for place in places {
            ours.extend([(place, bytes(at)), (place + 12, std::mem::transmute::<[i32; 3], [u8; 12]>(turn))]);
            // How wide, and the two numbers behind that as they are.
            let mut behind: [f32; 3] = read(camera, place + 24);
            behind[0] = wide;
            ours.push((place + 24, bytes(behind)));
        }
        // Only if it is the eye: another build of the game could have something else there.
        for place in [EYE, SHARED] {
            let there: Vector = read(camera, place);
            if !view.eyes.contains(&place) && (0..3).all(|n| (there[n] - hero[n]).abs() < 12_000.) {
                view.eyes.push(place);
            }
            if view.eyes.contains(&place) {
                ours.push((place, bytes(at)));
                if place == EYE {
                    ours.push((TURN, std::mem::transmute::<[i32; 3], [u8; 12]>(turn)));
                    ours.extend(WAYS.iter().flat_map(|place| [(*place, bytes(up)), (place + 12, bytes(right)), (place + 24, bytes(on))]));
                }
            }
        }
        view.camera = camera;
        for (place, what) in ours {
            view.theirs.push((place, read(camera, place), what));
            ((camera + place) as *mut [u8; 12]).write_unaligned(what);
        }
    });
}

fn is_view(at: Vector, turn: [i32; 3], wide: f32, hero: Vector) -> bool {
    at.iter().all(|part| part.is_finite()) && at.iter().zip(hero).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt() < 7000. && at.iter().any(|part| part.abs() > 1.) && (20. ..130.).contains(&wide) && turn.iter().all(|part| part.abs() < 1 << 22) && turn != [0; 3]
}

fn far(a: Vector, b: Vector) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

fn plus(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|n| a[n] + b[n])
}

fn ahead(yaw: f32, pitch: f32) -> Vector {
    [yaw.cos() * pitch.cos(), yaw.sin() * pitch.cos(), pitch.sin()]
}

/// From where it is seen now: the place, the turns, and how wide. `hits`: the first wall on a way.
fn sees(view: &mut View, (eye, turn, wide): (Vector, [i32; 3], f32), now: u64, seconds: f32, hits: impl Fn(Vector, Vector) -> Option<Vector>) -> Option<(Vector, [i32; 3], f32)> {
    if view.free {
        let mouse = std::mem::take(&mut view.mouse);
        // (The game counts a turn up or down from 0 to a whole one.)
        let from = [((turn[0] as i16) as f32 / WHOLE).clamp(-1.45, 1.45), turn[1] as f32 / WHOLE];
        let [pitch, yaw] = view.turn.get_or_insert(from);
        *pitch = (*pitch - mouse[1] * 0.0022 + view.right[1] * 1.8 * seconds).clamp(-1.45, 1.45);
        *yaw = (*yaw + mouse[0] * 0.0022 + view.right[0] * 2.6 * seconds).rem_euclid(TAU);
        let (yaw, pitch) = (*yaw, *pitch);
        let (way, [aside, on]) = (ahead(yaw, pitch), view.stick);
        let fast = 1400. * seconds * if unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) } < 0 { 4. } else { 1. };
        let at = view.at.get_or_insert(eye);
        *at = [at[0] + (way[0] * on - yaw.sin() * aside) * fast, at[1] + (way[1] * on + yaw.cos() * aside) * fast, at[2] + way[2] * on * fast];
        return Some((*at, [(pitch * WHOLE) as i32, (yaw * WHOLE) as i32, 0], wide));
    }
    let car = view.car.filter(|car| now < car.heard + 1500)?;
    // Only the player's own mouse or right stick turns it away from the car: the game's camera also turns by itself.
    let mouse = std::mem::take(&mut view.mouse);
    let by = [-mouse[1] * 0.0022 + view.right[1] * 2.2 * seconds, mouse[0] * 0.0022 + view.right[0] * 2.8 * seconds];
    if by.iter().any(|part| part.abs() > 0.0005) {
        view.touched = now;
        view.beside = [(view.beside[0] + by[0]).clamp(-0.9, 0.5), view.beside[1] + by[1]];
    } else if now > view.touched + 1100 {
        let back = (-seconds * 3.5).exp();
        view.beside[1] = (view.beside[1] + TAU / 2.).rem_euclid(TAU) - TAU / 2.;
        view.beside = view.beside.map(|part| part * back);
    }
    let yaw = view.yaw.get_or_insert(car.yaw);
    let left = (car.yaw - *yaw + TAU / 2.).rem_euclid(TAU) - TAU / 2.;
    *yaw += left * (1. - (-seconds * 7.).exp());
    let (yaw, pitch) = (*yaw + view.beside[1], -0.19 + view.beside[0]);
    let way = ahead(yaw, pitch);
    let on = [car.at[0], car.at[1], car.at[2] + 175.];
    // As far away and as wide however fast it is.
    let most = 800.;
    let wide = *view.wide.get_or_insert(wide);
    let to = std::array::from_fn(|n| on[n] - way[n] * most);
    // Whoever sits in the car has a body there, which is no wall.
    let clear = std::array::from_fn(|n| on[n] - way[n] * 290.);
    // Only what stays behind the car brings it nearer, and it glides there: lamps and trees it passes don't.
    let wall = hits(clear, to).map(|hit| (0..3).map(|n| (hit[n] - on[n]).powi(2)).sum::<f32>().sqrt().max(450.));
    view.blocked = wall.and(view.blocked.or(Some(now)));
    let room = wall.filter(|_| view.blocked.is_some_and(|since| now > since + 350)).unwrap_or(most);
    view.away = if view.away == 0. { most } else { view.away + (room - view.away) * (1. - (-seconds * 4.).exp()) };
    Some((std::array::from_fn(|n| on[n] - way[n] * view.away), [(pitch * WHOLE) as i32, (yaw * WHOLE) as i32, 0], wide))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_behind_a_car_however_fast() {
        let mut view = View { car: Some(Car { at: [0.; 3], yaw: 0., speed: 6000., heard: 0 }), ..Default::default() };
        let game = ([0.; 3], [0, 100, 0], 60.);
        for step in 0..120u64 {
            let at = [100. * step as f32, 0., 0.];
            view.car = Some(Car { at, yaw: 0., speed: 6000., heard: step * 16 });
            let (eye, turn, wide) = sees(&mut view, game, step * 16, 0.016, |_, _| None).unwrap();
            assert!((eye[0] - at[0] + 786.).abs() < 3. && eye[1].abs() < 1. && turn[1] == 0 && wide == 60.);
        }
        // Something it only passes changes nothing; a wall that stays brings it nearer.
        let near = |on: Vector, _: Vector| Some([on[0] - 20., on[1], on[2]]);
        let (eye, ..) = sees(&mut view, game, 1910, 0.016, near).unwrap();
        assert!((eye[0] - 11_900. + 786.).abs() < 3.);
        let eye = (0..90).map(|n| sees(&mut view, game, 1910 + n * 16, 0.016, near).unwrap().0).last().unwrap();
        assert!((eye[0] - 11_900.).abs() < 470.);
        // It turned: ours comes round in less than a second.
        for step in 0..60u64 {
            view.car = Some(Car { at: [0.; 3], yaw: 1.5, speed: 3000., heard: 4000 + step * 16 });
            sees(&mut view, game, 4000 + step * 16, 0.016, |_, _| None);
        }
        assert!((view.yaw.unwrap() - 1.5).abs() < 0.02);
    }

    #[test]
    fn the_free_one_goes_where_it_looks() {
        let mut view = View { free: true, stick: [0., 1.], ..Default::default() };
        let game = ([10., 0., 0.], [0, 16_384, 0], 60.);
        let at = (0..10).map(|n| sees(&mut view, game, n, 0.1, |_, _| None).unwrap().0).last().unwrap();
        assert!((at[0] - 10.).abs() < 1. && at[1] > 1300.);
        // The mouse and the right stick turn it, however the game's own is turned.
        let mut view = View { free: true, mouse: [200., 100.], ..Default::default() };
        let (_, turn, _) = sees(&mut view, game, 0, 0.1, |_, _| None).unwrap();
        assert!(turn[1] > 16_384 + 4000 && turn[0] < -2000);
        view.right = [-1., 0.];
        assert!(sees(&mut view, game, 1, 0.1, |_, _| None).unwrap().1[1] < turn[1]);
        assert!(is_view([500., 0., 90.], [0, 5, 0], 60., [0.; 3]) && !is_view([500., 0., 90.], [0, 5, 0], 0., [0.; 3]));
    }
}
