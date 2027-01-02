//! What the weather and speed sound like. Everything is made here out of noise, there are no recordings: rain, wind that
//! gets louder with speed, and thunder some time after its lightning.
use crate::{energy_sounds, hooks, rush, water, weather};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;
use windows_sys::Win32::Media::Audio::{waveOutOpen, waveOutPrepareHeader, waveOutWrite, CALLBACK_NULL, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const RATE: u32 = 44_100;
const PIECE: usize = 1764;
const PIECES: usize = 4;
static VOLUME: AtomicU32 = AtomicU32::new(0);
/// The same for powers that are heard from here (`energy`).
static POWERS: AtomicU32 = AtomicU32::new(0);

/// How loud, from the menu. The first time it is more than nothing, the sound begins.
pub fn volume(loud: f32, powers: f32) {
    static BEGAN: AtomicBool = AtomicBool::new(false);
    VOLUME.store(loud.to_bits(), Relaxed);
    POWERS.store(powers.to_bits(), Relaxed);
    if loud.max(powers) > 0. && !BEGAN.swap(true, Relaxed) {
        // Without a sound card there is just none.
        std::thread::spawn(|| unsafe { play() });
    }
}

unsafe fn play() {
    let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
    let mut out: HWAVEOUT = std::mem::zeroed();
    if waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) != 0 {
        return;
    }
    // They stay for as long as the game runs: the sound card reads them.
    let buffers: &'static mut [[i16; PIECE * 2]; PIECES] = Box::leak(Box::new([[0; PIECE * 2]; PIECES]));
    let heads: &'static mut [WAVEHDR; PIECES] = Box::leak(Box::new(std::mem::zeroed()));
    let size = size_of::<WAVEHDR>() as u32;
    for (head, buffer) in heads.iter_mut().zip(buffers.iter_mut()) {
        (head.lpData, head.dwBufferLength) = (buffer.as_mut_ptr().cast(), (PIECE * 4) as u32);
        if waveOutPrepareHeader(out, head, size) != 0 {
            return;
        }
        head.dwFlags |= WHDR_DONE;
    }
    let mut voice = Voice::new();
    loop {
        for (n, head) in heads.iter_mut().enumerate() {
            while (&raw const head.dwFlags).read_unaligned() & WHDR_DONE == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
            let window = hooks::WINDOW.load(Relaxed);
            // Silent while somebody does something else, like the game itself.
            let here = window != 0 && GetForegroundWindow() as isize == window;
            let [loud, powers] = [&VOLUME, &POWERS].map(|much| if here { f32::from_bits(much.load(Relaxed)) } else { 0. });
            voice.fill(&mut buffers[n], &weather::now(), rush::level(), loud, powers);
            head.dwFlags &= !WHDR_DONE;
            if waveOutWrite(out, head, size) != 0 {
                return;
            }
        }
    }
}

/// So many sonic booms there were: each new one is heard from its beginning.
static BOOMS: AtomicU32 = AtomicU32::new(0);

/// The hero breaks the limit (`force`).
pub fn boom() {
    BOOMS.fetch_add(1, Relaxed);
}

/// What the energy power sounds like (`energy_sounds`), by number.
pub const IGNITES: usize = 0;
pub const SWINGS: usize = 1;
pub const CUTS: usize = 2;
pub const CHARGES: usize = 3;
pub const SHOOTS: usize = 4;
pub const BLASTS: usize = 5;
pub const BEAMS: usize = 6;
pub const SHIELD: usize = 7;
pub const GATHERS_LIGHT: usize = 8;
pub const NOVA: usize = 9;
pub const ENDS: usize = 10;
pub const HEALS: usize = 11;
pub const FORMS: usize = 12;
pub const PUNCHES: usize = 13;
pub const SLAMS: usize = 14;
pub const FIRES: usize = 15;
pub const CHAINS: usize = 16;
pub const CAGES: usize = 17;
pub const OATH: usize = 18;
pub const JETS: usize = 19;
pub const TRAIN: usize = 20;
pub const SHATTERS: usize = 21;
/// A car is hit (`cars`).
pub const CRASHES: usize = 22;
/// A web shoots out of a wrist (`webs`), and the air somebody swings through (`swing`).
pub const WEB: usize = 23;
pub const AIRS: usize = 24;
/// So many at once at most.
const VOICES: usize = 18;

/// One that is heard: its number, which, how loud on both sides, how far it is; and since it has to end, how much of it is left.
struct Heard {
    number: u32,
    sound: &'static energy_sounds::Sound,
    loud: [f32; 2],
    at: usize,
    ends: Option<f32>,
}

/// Those that begin, and the numbers of those that have to end.
static ONCE: std::sync::Mutex<(Vec<Heard>, Vec<u32>)> = std::sync::Mutex::new((Vec::new(), Vec::new()));

/// One of those is to be heard once: so loud, and from there: -1 is left, 1 is right. The answer is its number, for `ends`; 0: it isn't.
pub fn plays(which: usize, loud: f32, aside: f32) -> u32 {
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    let number = NUMBER.fetch_add(1, Relaxed).wrapping_add(1).max(1);
    let (Some(sound), Ok(mut once)) = (energy_sounds::get(which, number as usize), ONCE.lock()) else { return 0 };
    if once.0.len() >= VOICES {
        return 0;
    }
    once.0.push(Heard { number, sound, loud: [1. - aside.max(0.), 1. + aside.min(0.)].map(|side| side * loud), at: 0, ends: None });
    number
}

/// That one is over before its time: it goes out within a moment.
pub fn ends(number: u32) {
    if number != 0 {
        if let Ok(mut once) = ONCE.lock() {
            once.1.push(number);
        }
    }
}

/// How much the hero has gathered for running off (`launch`), 0 to 1.
static GATHERS: AtomicU32 = AtomicU32::new(0);

pub fn gathers(much: f32) {
    GATHERS.store(much.to_bits(), Relaxed);
}

/// A sonic boom, both sides: the two hard cracks a pressure wave makes when it passes, a blow in the stomach, air that tears, and
/// what rolls back from the houses.
fn sonic() -> Vec<[f32; 2]> {
    let mut dice = 0x51f1_5eedu32;
    let mut noise = move || {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        dice as f32 / u32::MAX as f32 * 2. - 1.
    };
    let mut sides = [[Slow(0.); 5]; 2];
    let mut turn = 0f32;
    (0..RATE as usize * 3).map(|n| {
        let t = n as f32 / RATE as f32;
        let since = |from: f32, fades: f32| if t < from { 0. } else { (-(t - from) * fades).exp() * ((t - from) / 0.0008).min(1.) };
        // The blow: low, and lower while it goes.
        turn = (turn + (30. + 75. * (-t * 9.).exp()) / RATE as f32) % 1.;
        let blow = (turn * std::f32::consts::TAU).sin() * (since(0., 3.6) + 0.55 * since(0.085, 3.2));
        let ends = ((3. - t) / 0.5).clamp(0., 1.);
        std::array::from_fn(|side| {
            let white = noise();
            let [bright, air, airy, deep, deeper] = &mut sides[side];
            let crack = (white - 0.4 * bright.keep(white, 0.5)) * (since(0., 55.) + 0.8 * since(0.085, 42.));
            // Air: it opens and closes.
            let torn = airy.keep(air.keep(white, 0.05 + 0.24 * (-t * 5.).exp()), 0.5) * (since(0.01, 4.2) * 2.4);
            let echo = 0.65 + 0.35 * (t * (5.3 + side as f32 * 0.7) + side as f32).sin();
            let roll = deeper.keep(deep.keep(white, 0.016), 0.03) * 26. * since(0.03, 1.25) * echo;
            (1.15 * crack + 1.1 * blow + torn + roll) * ends
        })
    }).collect()
}

/// Somebody goes through the surface of the water (`water`), both sides: a slap, the hole that closes with a gulp, and spray that comes
/// down again.
fn splash() -> Vec<[f32; 2]> {
    let mut dice = 0x1b87_3593u32;
    let mut noise = move || {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        dice as f32 / u32::MAX as f32 * 2. - 1.
    };
    let mut sides = [([Slow(0.); 5], 0f32); 2];
    let mut turn = 0f32;
    (0..RATE as usize * 2).map(|n| {
        let t = n as f32 / RATE as f32;
        let bell = |middle: f32, wide: f32| (-((t - middle) / wide).powi(2)).exp();
        turn = (turn + (62. + 120. * bell(0.19, 0.09)) / RATE as f32) % 1.;
        let gulp = (turn * std::f32::consts::TAU).sin() * (0.8 * (-t * 13.).exp() + 0.55 * bell(0.2, 0.07));
        let ends = ((2. - t) / 0.6).clamp(0., 1.);
        std::array::from_fn(|side| {
            let (white, chance) = (noise(), noise());
            let ([bright, body, fuller, fine, finer], drop) = &mut sides[side];
            let slap = (white - 0.7 * bright.keep(white, 0.35)) * (-t * 34.).exp() * (t / 0.002).min(1.);
            let full = fuller.keep(body.keep(white, 0.10 + 0.25 * (-t * 6.).exp()), 0.3) * ((t / 0.02).min(1.) * (-t * 5.2).exp() + 0.5 * bell(0.33, 0.12)) * 3.0;
            if chance > 1. - 0.010 * bell(0.55, 0.4) {
                *drop = 0.8;
            }
            *drop *= 0.985;
            let spray = (fine.keep(white, 0.5) - finer.keep(white, 0.16)) * (0.55 * bell(0.45, 0.3) + *drop * 0.7);
            (0.9 * slap + 1.1 * gulp + full + spray) * ends
        })
    }).collect()
}

/// Keeps what is slow enough, or takes it away.
#[derive(Default, Clone, Copy)]
struct Slow(f32);
impl Slow {
    fn keep(&mut self, value: f32, share: f32) -> f32 {
        self.0 += (value - self.0) * share;
        self.0
    }
}

struct Voice {
    dice: u32,
    loud: Slow,
    rain: Slow,
    rush: Slow,
    boom: Slow,
    /// The sonic boom, how many there were, and how far this one is.
    sonic: Vec<[f32; 2]>,
    sonics: (u32, usize),
    /// The same for a splash; and how much under water one is.
    splash: Vec<[f32; 2]>,
    splashes: (u32, usize),
    under: Slow,
    /// How much is gathered, and how far the hum of that has turned.
    gathers: Slow,
    hum: f32,
    sides: [Side; 2],
    time: f32,
    /// How loud powers are, and those of them that are heard now.
    powers: Slow,
    once: Vec<Heard>,
}

#[derive(Default, Clone, Copy)]
struct Side {
    high: Slow,
    low: Slow,
    far: Slow,
    wind: [Slow; 2],
    deep: [Slow; 2],
    drop: f32,
    tone: Slow,
    /// A spark, how bright it is, and what it is made of; and the air that rises.
    spark: f32,
    hard: Slow,
    rises: [Slow; 2],
    /// Under water: the deep around one, a bubble (how far it has turned, how high it sounds, how loud), and what dampens everything.
    around: [Slow; 2],
    bubble: [f32; 3],
    dull: [Slow; 2],
}

impl Voice {
    fn new() -> Self {
        // Made now, and not while something is to be heard.
        energy_sounds::begin();
        Self { dice: 0x9e37_79b9, loud: Slow(0.), rain: Slow(0.), rush: Slow(0.), boom: Slow(0.), sonic: sonic(), sonics: (BOOMS.load(Relaxed), usize::MAX), splash: splash(), splashes: (water::sounds().1, usize::MAX), under: Slow(0.), gathers: Slow(0.), hum: 0., sides: [Side::default(); 2], time: 0., powers: Slow(0.), once: Vec::new() }
    }

    fn noise(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        self.dice as f32 / u32::MAX as f32 * 2. - 1.
    }

    fn fill(&mut self, out: &mut [i16], sky: &weather::Shown, fast: f32, loud: f32, powers: f32) {
        let out_there = 0.12 + 0.88 * sky.outside;
        // Thunder: a crack when it is near, then a long roll.
        let since = sky.thunder;
        let boom = if (0. ..9.).contains(&since) { (since / 0.05).min(1.) * ((-since * 0.55).exp() + 1.2 * (-since * 5.).exp()) * (0.7 + 0.3 * (since * 7.).sin()) } else { 0. };
        let wind = (sky.wind[0].hypot(sky.wind[1]) * 1.6 * sky.rain.max(0.15) * sky.outside).min(1.);
        let booms = BOOMS.load(Relaxed);
        if self.sonics.0 != booms {
            self.sonics = (booms, 0);
        }
        let (wet, splashes) = water::sounds();
        if self.splashes.0 != splashes {
            self.splashes = (splashes, 0);
        }
        let (new, over) = ONCE.lock().map(|mut once| std::mem::take(&mut *once)).unwrap_or_default();
        self.once.extend(new);
        self.once.iter_mut().filter(|one| over.contains(&one.number)).for_each(|one| one.ends = one.ends.or(Some(1.)));
        let many = self.once.len();
        self.once.drain(..many.saturating_sub(VOICES));
        for two in out.chunks_exact_mut(2) {
            let mut sample = [0f32; 2];
            for one in &mut self.once {
                let much = one.ends.as_mut().map_or(1., |left| {
                    *left = (*left - 1. / (0.16 * RATE as f32)).max(0.);
                    *left
                });
                if let Some(now) = one.sound.get(one.at) {
                    (0..2).for_each(|n| sample[n] += now[n] * one.loud[n] * much);
                    one.at += 1;
                }
            }
            let powers = self.powers.keep(powers, 0.002);
            let sonic = self.sonic.get(self.sonics.1).copied().unwrap_or_default();
            self.sonics.1 = self.sonics.1.saturating_add(1);
            let splash = self.splash.get(self.splashes.1).copied().unwrap_or_default();
            self.splashes.1 = self.splashes.1.saturating_add(1);
            let under = self.under.keep(f32::from(wet), 0.0003);
            let swells = 0.7 + 0.3 * (self.time * 0.8).sin() * (self.time * 0.31 + 2.).cos();
            self.time = (self.time + 1. / RATE as f32) % 1000.;
            // Nothing may jump, or it would click.
            let (loud, rain, rush, boom) = (self.loud.keep(loud, 0.0006), self.rain.keep(sky.rain * out_there, 0.0004), self.rush.keep(fast, 0.0008), self.boom.keep(boom * out_there, 0.004));
            // Electricity: a hum that climbs, and shakes the more the faster.
            let gathered = self.gathers.keep(f32::from_bits(GATHERS.load(Relaxed)), 0.0009);
            self.hum = (self.hum + (48. + 150. * gathered * gathered) / RATE as f32) % 1.;
            let turn = self.hum * std::f32::consts::TAU;
            let shakes = 0.62 + 0.38 * (self.time * (30. + 60. * gathered)).sin();
            let hum = if gathered > 0.0005 { (turn.sin() + 0.6 * (2. * turn).sin() + 0.45 * (3. * turn + 0.7).sin() + 0.3 * (6. * turn).sin()) * shakes * gathered.sqrt() * 0.30 } else { 0. };
            let howl = 0.5 + 0.5 * (self.time * 0.9).sin() * (self.time * 0.37 + 1.).cos();
            for n in 0..2 {
                let (white, dice) = (self.noise(), self.noise());
                let side = &mut self.sides[n];
                // Rain: a hiss without its lowest part, and single drops nearby.
                let hiss = side.high.keep(white, 0.42) - side.low.keep(white, 0.10);
                if dice > 1. - 0.0014 * rain {
                    side.drop = 0.7;
                }
                side.drop *= 0.986;
                let drop = side.tone.keep(white * side.drop, 0.55);
                // Wind and speed: the same noise, darker, and brighter the faster.
                let much = (0.55 * wind * (0.4 + 0.6 * howl) + 1.15 * rush).min(1.4);
                let share = 0.010 + 0.05 * rush + 0.012 * wind * howl;
                let first = side.wind[0].keep(white, share);
                let air = side.wind[1].keep(first, share * 1.6) * 7. * much / (1. + 4. * rush) * (1. - 0.6 * under);
                let deep = side.deep[0].keep(white, 0.012);
                let roll = side.deep[1].keep(deep, 0.02) * 26. * boom + side.far.keep(white, 0.2) * 0.5 * (boom - 1.).max(0.);
                // Sparks crack, few at first and then all the time.
                let (chance, bright) = (self.noise(), self.noise());
                let side = &mut self.sides[n];
                if chance > 1. - 0.0045 * gathered * gathered - 0.0005 * gathered.sqrt() && gathered > 0.005 {
                    side.spark = side.spark.max(0.35 + 0.65 * bright.abs());
                }
                side.spark *= 0.9958;
                let crack = (white - side.hard.keep(white, 0.22)) * side.spark * (0.45 + 0.55 * gathered);
                let share = 0.03 + 0.30 * gathered * gathered;
                let low = side.rises[0].keep(white, share * 0.4);
                let rise = side.rises[1].keep(white - low, share) * gathered * gathered * 0.55;
                // Under water: a deep sound around one, and bubbles that ring higher while they rise.
                let mut water = 0.;
                if under > 0.001 {
                    let around = side.around[0].keep(white, 0.022);
                    let [turn, high, much] = &mut side.bubble;
                    if chance < -1. + 0.00035 * (1. + 2. * rush) {
                        (*high, *much) = (330. + 640. * bright.abs(), 0.10 + 0.16 * bright.abs());
                    }
                    *high *= 1.00004;
                    *much *= 0.99925;
                    *turn = (*turn + *high / RATE as f32) % 1.;
                    water = under * (side.around[1].keep(around, 0.03) * 9. * swells * (0.55 + 0.5 * rush) + (*turn * std::f32::consts::TAU).sin() * *much);
                }
                let all = loud * (hum + crack + rise + hiss * 0.12 * rain + drop * 0.15 * rain + air + roll + 1.35 * sonic[n]) + 1.5 * powers * sample[n];
                // Everything else is dull down there.
                let share = 1. - 0.90 * under;
                let half = side.dull[0].keep(all, share);
                let dull = side.dull[1].keep(half, share);
                let all = all + (dull - all) * under + loud * (water + (1.15 - 0.35 * under) * splash[n]);
                two[n] = (all.tanh() * 0.62 * 32767.) as i16;
            }
        }
        self.once.retain(|one| one.at < one.sound.len() && one.ends != Some(0.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_silent_and_nothing_is_too_loud() {
        let strength = |sky: weather::Shown, fast: f32, loud: f32| {
            let (mut voice, mut out) = (Voice::new(), vec![0i16; RATE as usize * 2]);
            voice.fill(&mut out, &sky, fast, loud, 0.);
            // The second half, when it has come up.
            let late = &out[RATE as usize..];
            assert!(late.windows(4).all(|some| (i32::from(some[0]) - i32::from(some[2])).abs() < 30_000));
            (late.iter().map(|value| f64::from(*value).powi(2)).sum::<f64>() / late.len() as f64).sqrt()
        };
        let sky = |rain: f32| weather::Shown { rain, outside: 1., thunder: 1000., ..Default::default() };
        assert_eq!(strength(sky(1.), 1., 0.), 0.);
        let (none, soft, hard, fast) = (strength(sky(0.), 0., 1.), strength(sky(0.3), 0., 1.), strength(sky(1.), 0., 1.), strength(sky(0.), 1., 1.));
        println!("sound: none {none:.0}, light rain {soft:.0}, storm {hard:.0}, speed {fast:.0}");
        assert!(none < 5. && soft > 60. && hard > soft * 2. && hard < 9000. && (200. ..9000.).contains(&fast));
        let thunder = strength(weather::Shown { thunder: 0.3, ..sky(0.) }, 0., 1.);
        assert!((200. ..14000.).contains(&thunder), "{thunder}");
    }
}
