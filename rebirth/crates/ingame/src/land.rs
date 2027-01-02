//! Land of our own outside the city, and solid for the game itself: every question for the ground that DCUO sends to Havok ends in one function
//! (`walls::CAST`). Ours stands before it and knows our land too. What it says about it, it takes from a real piece of street.
use crate::inside::{self, read, PHYSICS, PLACE, SPEED};
use crate::things;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::RwLock;
use windows_sys::Win32::System::Diagnostics::Debug::{FlushInstructionCache};
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

type Vector = [f32; 3];
pub type Cast = unsafe extern "system" fn(*mut Vector, *mut Vector, *const Vector, *const Vector, u8, *const Vector, *mut u8, i32) -> usize;

/// Flat pieces: from there to there (x, y, x, y), and how high they lie. From the server's list (`tools/venues.py`).
static LAND: RwLock<Vec<([f32; 4], f32)>> = RwLock::new(Vec::new());
/// In a body: what Havok moves for it; in that its speed and its shape, and in the shape where it is.
pub const PROXY: usize = 0x4ec;
const FALLING: usize = 0x60;
const GHOST: usize = 0x80;
const GHOST_PLACE: usize = 0x120;
/// How a body moves: on its feet, or through the air.
const WALKS: u8 = 1;
const FALLS: u8 = 2;
/// Real, flat and empty street.
const STREET: [f32; 2] = [25_800., -141_000.];

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// Where a ball going from there to there touches the land, and after which part of its way.
fn touches(from: Vector, to: Vector, wide: f32) -> Option<(f32, Vector)> {
    let falls = from[2] - to[2];
    if falls <= 0. {
        return None;
    }
    LAND.read().ok()?.iter().find_map(|(piece, high)| {
        let starts = from[2] - wide - high;
        if starts > falls || starts < -60. {
            return None;
        }
        let part = (starts / falls).max(0.);
        let at = [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part, *high];
        is_on(piece, at).then_some((part, at))
    })
}

unsafe extern "system" fn asked(at: *mut Vector, way: *mut Vector, to: *const Vector, from: *const Vector, actors: u8, size: *const Vector, more: *mut u8, flags: i32) -> usize {
    let original: Cast = std::mem::transmute(ORIGINAL.load(Relaxed));
    let (a, b) = (from.read_unaligned(), to.read_unaligned());
    let wide = if size.is_null() { 0. } else { size.read_unaligned().iter().map(|part| part * part).sum::<f32>().sqrt() };
    let said = original(at, way, to, from, actors, size, more, flags);
    let land = touches(a, b, wide).map(|(part, on)| (part, on, [0., 0., 1.]));
    // And our houses, from wherever one comes.
    // (Not on a way across the city: that is somebody being taken there.)
    let house = if (0..3).any(|n| (a[n] - b[n]).abs() > 30_000.) { None } else { crate::solid::cast(a, b, wide, crate::solid::in_room(), &|_| true) };
    let Some((part, on, ours)) = land.into_iter().chain(house).min_by(|a, b| a.0.total_cmp(&b.0)) else { return said };
    // Something real may be before it.
    if !at.is_null() && !way.is_null() {
        let (hit, looks) = (at.read_unaligned(), way.read_unaligned());
        let far = |to: Vector| (0..3).map(|n| (to[n] - a[n]).powi(2)).sum::<f32>();
        if looks.iter().map(|part| part * part).sum::<f32>() > 0.25 && hit.iter().all(|part| part.is_finite()) && far(hit) < far(std::array::from_fn(|n| a[n] + (b[n] - a[n]) * part)) {
            return said;
        }
    }
    let (a, b) = ([STREET[0], STREET[1], wide + 40.], [STREET[0], STREET[1], -60.]);
    let said = original(at, way, &b, &a, actors, size, more, flags);
    if !at.is_null() {
        at.write_unaligned(on);
    }
    if !way.is_null() {
        way.write_unaligned(ours);
    }
    said
}

fn is_on(piece: &[f32; 4], at: Vector) -> bool {
    (piece[0]..piece[2]).contains(&at[0]) && (piece[1]..piece[3]).contains(&at[1])
}

/// All the land of this map.
pub fn knows(all: Vec<([f32; 4], f32)>) {
    if let Ok(mut land) = LAND.write() {
        *land = all;
    }
}

/// How high our land lies there.
pub fn under(at: Vector) -> Option<f32> {
    LAND.read().ok()?.iter().find(|(piece, _)| is_on(piece, at)).map(|one| one.1)
}

/// DCUO's walking asks Havok in another way, which doesn't know our land: who would fall through it stands on it instead. After every step the game made.
pub unsafe fn holds(body: usize) {
    if crate::solid::works() {
        return;
    }
    let at: Vector = read(body, PLACE);
    let Some(high) = under(at) else { return };
    let (on, speed) = (read::<u8>(body, PHYSICS), read::<Vector>(body, SPEED));
    if at[2] > high + 3. || at[2] < high - 1200. || (on == FALLS && speed[2] > 0.) {
        return;
    }
    stops(body, at);
    if at[2] < high - 0.5 {
        things::place_at(body, [at[0], at[1], high]);
    }
    if on == FALLS {
        inside::put(body, SPEED, [speed[0], speed[1], 0.]);
        inside::put(body, PHYSICS, WALKS);
    }
}

/// Whether Havok's own body is somewhere else than it should be: the server hears of that one. Only `things::place_at` takes it along.
pub unsafe fn strays(body: usize, to: Vector) -> bool {
    let proxy = read::<usize>(body, PROXY);
    let ghost = if proxy == 0 { 0 } else { read::<usize>(proxy, GHOST) };
    ghost != 0 && {
        let there: Vector = read(ghost, GHOST_PLACE);
        (0..3).any(|n| (there[n] * 100. - to[n]).abs() > 15.)
    }
}

/// Havok has a body of its own for everybody, which goes on falling by itself: that stops too.
pub unsafe fn stops(body: usize, at: Vector) {
    let proxy = read::<usize>(body, PROXY);
    let ghost = if proxy == 0 { 0 } else { read::<usize>(proxy, GHOST) };
    if ghost == 0 {
        return;
    }
    // In meters. Only if it is what it should be.
    let there: Vector = read(ghost, GHOST_PLACE);
    let speed: Vector = read(proxy, FALLING);
    if (0..2).all(|n| (there[n] * 100. - at[n]).abs() < 300.) && speed[2].is_finite() && speed[2] < 0. {
        inside::put(proxy, FALLING + 8, 0f32);
    }
}

/// Puts ours before it. Its first instruction is as long as the jump to ours.
pub unsafe fn install(base: usize, cast: usize) {
    crate::solid::install(base);
    let Some(page) = crate::prompts::near(base) else { return };
    let jump = |to: usize| [&[0x48u8, 0xb8][..], &to.to_le_bytes(), &[0xff, 0xe0]].concat();
    let back = [std::slice::from_raw_parts(cast as *const u8, 5), &[0xff, 0x25, 0, 0, 0, 0], &(cast + 5).to_le_bytes()].concat();
    std::ptr::copy_nonoverlapping(jump(asked as *const () as usize).as_ptr(), page, 12);
    std::ptr::copy_nonoverlapping(back.as_ptr(), page.add(32), back.len());
    ORIGINAL.store(page as usize + 32, Relaxed);
    let mut old = 0;
    if VirtualProtect(cast as *const _, 8, PAGE_EXECUTE_READWRITE, &mut old) != 0 {
        let far = (page as isize - (cast + 5) as isize) as i32;
        let whole = (cast as *const u64).read_unaligned().to_le_bytes();
        let d = far.to_le_bytes();
        // All at once: another thread may be on its way in.
        (cast as *mut u64).write_unaligned(u64::from_le_bytes([0xe9, d[0], d[1], d[2], d[3], whole[5], whole[6], whole[7]]));
        VirtualProtect(cast as *const _, 8, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), std::ptr::null(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_lands_on_our_land_and_beside_it_on_nothing() {
        knows(vec![([0., 0., 1000., 1000.], 34.)]);
        assert_eq!(touches([500., 500., 134.], [500., 500., -66.], 0.), Some((0.5, [500., 500., 34.])));
        assert_eq!(touches([500., 500., 134.], [500., 500., -66.], 50.).unwrap().0, 0.25);
        assert!(touches([1500., 500., 134.], [1500., 500., -66.], 0.).is_none() && touches([500., 500., -500.], [500., 500., -900.], 0.).is_none() && touches([500., 500., 0.], [500., 500., 90.], 0.).is_none());
        assert_eq!((under([1., 1., 0.]), under([-1., 1., 0.])), (Some(34.), None));
        knows(vec![]);
    }
}
