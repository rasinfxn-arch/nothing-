//! What the weather and speed sound like. Everything is made here out of noise, there are no recordings: rain, wind that
//! gets louder with speed, and thunder some time after its lightning.
use crate::{hooks, rush, weather};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;
use windows_sys::Win32::Media::Audio::{waveOutOpen, waveOutPrepareHeader, waveOutWrite, CALLBACK_NULL, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const RATE: u32 = 44_100;
const PIECE: usize = 1764;
const PIECES: usize = 4;
static VOLUME: AtomicU32 = AtomicU32::new(0);

/// How loud, from the menu. The first time it is more than nothing, the sound begins.
pub fn volume(loud: f32) {
    static BEGAN: AtomicBool = AtomicBool::new(false);
    VOLUME.store(loud.to_bits(), Relaxed);
    if loud > 0. && !BEGAN.swap(true, Relaxed) {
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
            let loud = if here { f32::from_bits(VOLUME.load(Relaxed)) } else { 0. };
            voice.fill(&mut buffers[n], &weather::now(), rush::level(), loud);
            head.dwFlags &= !WHDR_DONE;
            if waveOutWrite(out, head, size) != 0 {
                return;
            }
        }
    }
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
    sides: [Side; 2],
    time: f32,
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
}

impl Voice {
    fn new() -> Self {
        Self { dice: 0x9e37_79b9, loud: Slow(0.), rain: Slow(0.), rush: Slow(0.), boom: Slow(0.), sides: [Side::default(); 2], time: 0. }
    }

    fn noise(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        self.dice as f32 / u32::MAX as f32 * 2. - 1.
    }

    fn fill(&mut self, out: &mut [i16], sky: &weather::Shown, fast: f32, loud: f32) {
        let out_there = 0.12 + 0.88 * sky.outside;
        // Thunder: a crack when it is near, then a long roll.
        let since = sky.thunder;
        let boom = if (0. ..9.).contains(&since) { (since / 0.05).min(1.) * ((-since * 0.55).exp() + 1.2 * (-since * 5.).exp()) * (0.7 + 0.3 * (since * 7.).sin()) } else { 0. };
        let wind = (sky.wind[0].hypot(sky.wind[1]) * 1.6 * sky.rain.max(0.15) * sky.outside).min(1.);
        for two in out.chunks_exact_mut(2) {
            self.time = (self.time + 1. / RATE as f32) % 1000.;
            // Nothing may jump, or it would click.
            let (loud, rain, rush, boom) = (self.loud.keep(loud, 0.0006), self.rain.keep(sky.rain * out_there, 0.0004), self.rush.keep(fast, 0.0008), self.boom.keep(boom * out_there, 0.004));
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
                let air = side.wind[1].keep(first, share * 1.6) * 7. * much / (1. + 4. * rush);
                let deep = side.deep[0].keep(white, 0.012);
                let roll = side.deep[1].keep(deep, 0.02) * 26. * boom + side.far.keep(white, 0.2) * 0.5 * (boom - 1.).max(0.);
                let all = loud * (hiss * 0.34 * rain + drop * 0.35 * rain + air + roll);
                two[n] = (all.tanh() * 0.62 * 32767.) as i16;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_silent_and_nothing_is_too_loud() {
        let strength = |sky: weather::Shown, fast: f32, loud: f32| {
            let (mut voice, mut out) = (Voice::new(), vec![0i16; RATE as usize * 2]);
            voice.fill(&mut out, &sky, fast, loud);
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
