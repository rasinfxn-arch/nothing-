//! What the energy power sounds like (`energy`, played by `sound`): made here out of noise and tones when the game starts, both sides,
//! and three of each so that no blow sounds just like the one before. Nobody needs a file for it.
use std::f32::consts::TAU;
use std::sync::OnceLock;

const RATE: f32 = 44_100.;
pub type Sound = Vec<[f32; 2]>;
/// So many of each.
pub const KINDS: usize = 3;
pub const MANY: usize = 25;

static ALL: OnceLock<Vec<Sound>> = OnceLock::new();

/// Begins to make them, aside of everything else.
pub fn begin() {
    static BEGAN: std::sync::Once = std::sync::Once::new();
    BEGAN.call_once(|| drop(std::thread::Builder::new().name("energy sounds".into()).spawn(|| ALL.get_or_init(all))));
}

/// One of them. None: they aren't made yet.
pub fn get(which: usize, kind: usize) -> Option<&'static Sound> {
    ALL.get()?.get(which * KINDS + kind % KINDS)
}

fn all() -> Vec<Sound> {
    (0..MANY * KINDS).map(|n| made(n / KINDS, n % KINDS)).collect()
}

// ---- what they are made of

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2. - 1.
    }
}

/// Lets only what is around one pitch through; that pitch may move all the time.
#[derive(Default, Clone, Copy)]
struct Filter(f32, f32);
impl Filter {
    /// What is lower, around, and higher. `sharp`: 0.5 broad, 8 nearly a tone.
    fn all(&mut self, value: f32, pitch: f32, sharp: f32) -> [f32; 3] {
        let g = (std::f32::consts::PI * pitch.clamp(15., 18_000.) / RATE).tan();
        let k = 1. / sharp;
        let a = 1. / (1. + g * (g + k));
        let v3 = value - self.1;
        let v1 = a * self.0 + a * g * v3;
        let v2 = self.1 + g * v1;
        (self.0, self.1) = (2. * v1 - self.0, 2. * v2 - self.1);
        [v2, k * v1, value - k * v1 - v2]
    }
    fn low(&mut self, value: f32, pitch: f32) -> f32 {
        self.all(value, pitch, 0.7)[0]
    }
    fn band(&mut self, value: f32, pitch: f32, sharp: f32) -> f32 {
        self.all(value, pitch, sharp)[1]
    }
    fn high(&mut self, value: f32, pitch: f32) -> f32 {
        self.all(value, pitch, 0.7)[2]
    }
}

/// A tone that may change its pitch.
#[derive(Default, Clone, Copy)]
struct Tone(f32);
impl Tone {
    /// `bent`: another tone that shakes this one, which makes it rough.
    fn next(&mut self, pitch: f32, bent: f32) -> f32 {
        self.0 = (self.0 + pitch / RATE).fract();
        (self.0 * TAU + bent).sin()
    }
}

/// The deep hum that all of it has in common: two tones that beat against each other, rough with their own overtones.
#[derive(Default, Clone, Copy)]
struct Hum {
    tones: [Tone; 5],
}
impl Hum {
    fn next(&mut self, pitch: f32, rough: f32) -> f32 {
        let [a, b, c, d, e] = &mut self.tones;
        let shakes = c.next(pitch * 2.003, 0.) * rough;
        0.55 * a.next(pitch, shakes) + 0.45 * b.next(pitch * 1.008, shakes * 0.8) + 0.22 * d.next(pitch * 3.01, shakes) + 0.35 * e.next(pitch * 0.5, 0.)
    }
}

/// It is there at once and fades: half of it is gone after so many seconds.
fn fades(t: f32, half: f32) -> f32 {
    if t < 0. { 0. } else { (t / 0.0015).min(1.) * (-t * std::f32::consts::LN_2 / half).exp() }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// It comes and goes, loudest at `at`.
fn swells(t: f32, at: f32, ends: f32) -> f32 {
    if t < at { smooth(0., at, t) } else { smooth(ends, at, t) }
}

/// Between two pitches, as the ear hears it.
fn glides(from: f32, to: f32, share: f32) -> f32 {
    from * (to / from).powf(share.clamp(0., 1.))
}

/// Sparks: cracks at random, `often` of them a second.
#[derive(Default, Clone, Copy)]
struct Sparks {
    now: f32,
    filter: Filter,
}
impl Sparks {
    fn next(&mut self, noise: &mut Noise, often: f32) -> f32 {
        if noise.next() * 0.5 + 0.5 < often / RATE {
            self.now = 0.4 + 0.6 * noise.next().abs();
        }
        self.now *= 0.9935;
        self.filter.high(noise.next() * self.now, 1800.)
    }
}

/// The room around it: some echoes that grow into each other, another set for each side.
fn room(dry: Sound, much: f32, long: f32, dark: f32) -> Sound {
    const COMBS: [usize; 6] = [1557, 1617, 1491, 1422, 1277, 1356];
    let mut out = dry.clone();
    for side in 0..2 {
        let mut combs: Vec<(Vec<f32>, usize, f32)> = COMBS.iter().map(|size| (vec![0.; size + 37 * side], 0, 0.)).collect();
        let mut spread: Vec<(Vec<f32>, usize)> = [556, 341, 225].iter().map(|size| (vec![0.; size + 23 * side], 0)).collect();
        for (n, dot) in out.iter_mut().enumerate() {
            // The other side is in it too.
            let from = 0.7 * dry[n][side] + 0.3 * dry[n][1 - side];
            let mut wet = 0.;
            for (line, at, slow) in &mut combs {
                let back = line[*at];
                *slow += (back - *slow) * dark;
                line[*at] = from + *slow * 0.001f32.powf(line.len() as f32 / RATE / long);
                *at = (*at + 1) % line.len();
                wet += back;
            }
            for (line, at) in &mut spread {
                let back = line[*at];
                let new = wet + back * 0.5;
                line[*at] = new;
                wet = back - new * 0.5;
                *at = (*at + 1) % line.len();
            }
            dot[side] += wet * much / 6.;
        }
    }
    out
}

/// Every sound: how long, and what is heard at each moment on both sides.
fn plays(seconds: f32, mut at: impl FnMut(f32) -> [f32; 2]) -> Sound {
    (0..(seconds * RATE) as usize).map(|n| at(n as f32 / RATE)).collect()
}

fn made(which: usize, kind: usize) -> Sound {
    // Each of the three a little higher or lower, and out of other noise.
    let p = [1., 1.09, 0.93][kind];
    let mut noises = [Noise(0x9e37_79b9 ^ (which * 7919 + kind * 104_729 + 1) as u32), Noise(0x51f1_5eed ^ (which * 6151 + kind * 49_157 + 3) as u32)];
    let mut f = [[Filter::default(); 5]; 2];
    let (mut hum, mut sub, mut ring, mut more) = (Hum::default(), Tone::default(), [Tone::default(); 6], Hum::default());
    let mut sparks = [Sparks::default(); 2];
    // The same on both sides, and what each of them has for itself.
    let (seconds, wet, long, dark, loud) = [
        (0.85, 0.25, 0.5, 0.5, 0.85), (0.46, 0.10, 0.3, 0.5, 0.75), (0.60, 0.22, 0.5, 0.6, 0.95), (0.80, 0.18, 0.4, 0.5, 0.80), (0.85, 0.30, 0.7, 0.5, 1.0), (2.20, 0.40, 1.5, 0.35, 1.0),
        (3.40, 0.20, 0.6, 0.5, 0.85), (1.90, 0.45, 1.4, 0.6, 0.85), (1.75, 0.22, 0.6, 0.5, 0.85), (4.20, 0.50, 2.4, 0.3, 1.0), (0.80, 0.25, 0.6, 0.5, 0.70), (2.60, 0.55, 2.0, 0.55, 0.75),
        // Lanterns Light: it forms, a fist, a hammer, the gun, chains, the cage, the battery, jets, the train, and it breaks.
        (0.75, 0.40, 1.1, 0.6, 0.70), (0.70, 0.22, 0.5, 0.5, 0.95), (1.90, 0.40, 1.3, 0.35, 1.0), (3.60, 0.16, 0.4, 0.5, 0.80), (1.50, 0.25, 0.7, 0.6, 0.85), (1.90, 0.45, 1.5, 0.6, 0.90), (3.20, 0.55, 2.2, 0.5, 0.85),
        (2.60, 0.30, 1.2, 0.4, 0.95), (3.60, 0.40, 1.6, 0.4, 1.0), (0.95, 0.35, 1.0, 0.7, 0.70),
        // A car that is hit (`cars`).
        (1.70, 0.28, 0.9, 0.5, 1.0),
        // A web that shoots out of a wrist, and the air somebody swings through (`webs`, `swing`).
        (0.42, 0.20, 0.45, 0.45, 0.80), (1.70, 0.12, 0.5, 0.6, 0.80),
    ][which.min(MANY - 1)];
    let dry = plays(seconds, |t| {
        let mut one = |by: &mut dyn FnMut(usize, &mut Noise, &mut [Filter; 5], &mut Sparks) -> f32| -> [f32; 2] { std::array::from_fn(|side| by(side, &mut noises[side], &mut f[side], &mut sparks[side])) };
        let both = |middle: f32, sides: [f32; 2]| sides.map(|side| middle + side);
        match which {
            // The blade shoots out: a crack, air that rises, and the hum settles.
            0 => {
                let up = smooth(0., 0.16, t);
                let middle = 0.62 * hum.next(p * (58. + 44. * up + 16. * fades(t - 0.10, 0.06)), 0.5 + 1.8 * fades(t, 0.10)) * smooth(0., 0.05, t) * (0.35 * smooth(0.85, 0.25, t) + 0.65 * fades(t - 0.02, 0.17));
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].high(white, 2500.) * 0.55 * fades(t, 0.012) + f[1].band(white, p * glides(500., 4600., t / 0.20), 1.6) * 1.2 * swells(t, 0.12, 0.42) + s.next(n, 320. * fades(t, 0.12)) * 0.8
                }))
            }
            // Through the air: it comes by, so its pitch rises and falls.
            1 => {
                let by = swells(t, 0.15, 0.42);
                let middle = 0.60 * hum.next(p * (92. + 62. * by - 30. * smooth(0.15, 0.4, t)), 0.8 + 0.9 * by) * by.powf(1.3);
                both(middle, one(&mut |side, n, f, _| {
                    // From one side to the other.
                    let over = if side == kind % 2 { 1.25 - smooth(0.05, 0.30, t) } else { 0.25 + smooth(0.05, 0.30, t) };
                    let white = n.next();
                    (f[0].band(white, p * glides(420., 2300., by), 1.3) * 1.3 + f[1].band(white, p * glides(1500., 5200., by), 1.5) * 0.35) * by.powf(1.6) * over
                }))
            }
            // It cuts: a hard crack, sparks that fly off, and a blow under it.
            2 => {
                let middle = sub.next(p * (52. + 170. * fades(t, 0.022)), 0.) * 0.95 * fades(t, 0.055) + 0.35 * hum.next(p * 150. * (1. - 0.4 * smooth(0., 0.3, t)), 2.6) * fades(t, 0.07);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].high(white, 1600.) * 0.9 * fades(t, 0.014) + f[1].band(white, p * glides(5200., 1500., t / 0.25), 2.2) * 0.8 * fades(t, 0.05) + s.next(n, 700. * fades(t, 0.10)) * 1.1
                }))
            }
            // It gathers in the hand, higher and higher.
            3 => {
                let up = smooth(0., 0.74, t).powf(1.4);
                let beats = 0.75 + 0.25 * (TAU * t * (9. + 26. * up)).sin();
                let middle = (0.60 * hum.next(p * glides(55., 205., up), 0.4 + 1.6 * up) + 0.16 * ring[0].next(p * glides(330., 1240., up), 0.) * up) * beats * (0.25 + 0.75 * up) * smooth(0.79, 0.73, t);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    (f[0].band(white, p * glides(260., 3600., up), 2.) * 0.9 * up + s.next(n, 30. + 260. * up) * 0.7 * (0.3 + up)) * smooth(0.79, 0.73, t)
                }))
            }
            // Off it goes: a punch, and a tone that falls behind it.
            4 => {
                let middle = sub.next(p * (46. + 260. * fades(t, 0.030)), 0.) * 1.15 * fades(t, 0.10) + 0.55 * hum.next(p * glides(520., 70., (t / 0.28).powf(0.6)), 2.2 * fades(t, 0.10)) * fades(t, 0.085);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].high(white, 1200.) * 0.75 * fades(t, 0.018) + f[1].band(white, p * glides(3800., 380., t / 0.45), 1.2) * 1.2 * fades(t, 0.085) + s.next(n, 260. * fades(t, 0.12)) * 0.8
                }))
            }
            // It goes off: the crack, the blow in the stomach, a roar that gets darker, and what still crackles.
            5 => {
                let middle = sub.next(p * (33. + 95. * fades(t, 0.045)), 0.) * 0.85 * fades(t, 0.24) + 0.32 * hum.next(p * glides(210., 44., t / 0.6), 3. * fades(t, 0.2)) * fades(t, 0.16);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    let shakes = 0.8 + 0.2 * f[3].low(n.next(), 14.) * 14.;
                    f[0].high(white, 900.) * 0.8 * fades(t, 0.020) + f[1].low(white, p * glides(6500., 240., (t / 1.0).powf(0.6))) * 2.2 * fades(t - 0.004, 0.19) * shakes + f[2].band(white, p * glides(3400., 700., t / 0.7), 0.9) * 0.9 * fades(t - 0.01, 0.11) + s.next(n, 240. * fades(t - 0.05, 0.30)) * 1.1
                }))
            }
            // The beam: it breaks out, and stands. `sound` ends it.
            6 => {
                let on = smooth(0., 0.03, t) * smooth(3.38, 3.05, t);
                let beats = 0.88 + 0.12 * (TAU * 13. * t).sin();
                let middle = (0.62 * hum.next(p * (66. + 40. * fades(t, 0.10)), 1.9 + 0.5 * (TAU * 5.3 * t).sin()) + 0.24 * more.next(p * 198.5, 1.5 + 0.8 * (TAU * 3.1 * t).sin())) * on * beats + sub.next(p * (40. + 180. * fades(t, 0.03)), 0.) * 0.9 * fades(t, 0.12);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    let tears = (1. + f[3].low(n.next(), 11.) * 13.).clamp(0.3, 1.9);
                    f[0].high(white, 1500.) * 0.6 * fades(t, 0.03) + (f[1].band(white, p * (820. + 1500. * fades(t, 0.12)), 0.8) * 1.0 * tears + f[2].band(white, p * 2900., 1.1) * 0.45 * tears + s.next(n, 85.) * 0.75) * on
                }))
            }
            // The shield closes: it opens with a deep breath, and rings like glass.
            7 => {
                let opens = smooth(0., 0.30, t);
                let bells: f32 = [(220., 1.), (331.2, 0.8), (440.9, 0.7), (663.5, 0.5), (884., 0.35), (1322., 0.2)].iter().zip(&mut ring).enumerate().map(|(k, ((pitch, much), tone))| {
                    tone.next(p * pitch * (1. + 0.0025 * (TAU * (4. + k as f32) * t).sin()), 0.) * much * fades(t - 0.05 - 0.025 * k as f32, 0.42 - 0.04 * k as f32)
                }).sum();
                let middle = 0.17 * bells + 0.50 * hum.next(p * glides(48., 98., opens), 0.8) * swells(t, 0.22, 1.1) + sub.next(p * (44. + 60. * fades(t - 0.06, 0.05)), 0.) * 0.8 * fades(t - 0.06, 0.16);
                both(middle, one(&mut |_, n, f, s| {
                    f[0].band(n.next(), p * glides(300., 3000., opens), 1.3) * 0.95 * swells(t, 0.20, 0.75) + s.next(n, 150. * fades(t - 0.05, 0.25)) * 0.5
                }))
            }
            // The star grows over the hero, until it can't be held any more.
            8 => {
                let up = (t / 1.62).min(1.).powf(1.5);
                let beats = 0.68 + 0.32 * (TAU * t * (4. + 13. * up)).sin();
                let ends = smooth(1.74, 1.62, t) * smooth(0., 0.10, t);
                let middle = (0.62 * hum.next(p * glides(38., 172., up), 0.5 + 2.3 * up) + 0.20 * more.next(p * glides(114., 1030., up), 0.8) * up) * beats * (0.3 + 0.7 * up) * ends;
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    (f[0].band(white, p * glides(170., 4200., up), 1.5) * 1.0 * up.powf(0.8) + s.next(n, 25. + 420. * up) * 0.8 * (0.35 + 0.65 * up)) * ends
                }))
            }
            // And goes out over everything: silence would be the only thing louder.
            9 => {
                let middle = sub.next(p * (25. + 120. * fades(t, 0.06)), 0.) * 0.85 * fades(t, 0.50) + 0.45 * hum.next(p * glides(190., 31., (t / 1.3).powf(0.7)), 3.4 * fades(t, 0.4)) * fades(t, 0.38);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    let shakes = (1. + f[3].low(n.next(), 9.) * 15.).clamp(0.3, 1.9);
                    f[0].high(white, 700.) * 0.95 * (fades(t, 0.028) + 0.6 * fades(t - 0.07, 0.03)) + f[1].low(white, p * glides(8000., 190., (t / 2.0).powf(0.6))) * 2.4 * fades(t - 0.004, 0.42) * shakes
                        + f[2].band(white, p * glides(3600., 500., t / 1.4), 0.9) * 1.3 * swells(t, 0.12, 1.5) + s.next(n, 300. * fades(t - 0.1, 0.55)) * 1.1
                }))
            }
            // It heals: breath that flows in, then a chord of glass that climbs, one note after the other.
            11 => {
                let bells: f32 = [(293.7, 1.), (440., 0.85), (587.3, 0.75), (740., 0.6), (880., 0.45), (1174.7, 0.3)].iter().zip(&mut ring).enumerate().map(|(k, ((pitch, much), tone))| {
                    let from = 0.46 + 0.085 * k as f32;
                    tone.next(p * pitch * (1. + 0.002 * (TAU * (3. + 0.7 * k as f32) * t).sin()), 0.) * much * smooth(from, from + 0.03, t) * fades(t - from, 0.55 - 0.03 * k as f32)
                }).sum();
                let warm = swells(t, 0.62, 2.3);
                let middle = 0.20 * bells + 0.26 * hum.next(p * glides(73.4, 146.8, smooth(0., 0.6, t)), 0.35) * warm + sub.next(p * 73.4, 0.) * 0.35 * fades(t - 0.48, 0.30) * smooth(0.44, 0.50, t);
                both(middle, one(&mut |_, n, f, s| {
                    f[0].band(n.next(), p * glides(350., 2600., smooth(0., 0.5, t)), 1.4) * 0.75 * swells(t, 0.44, 1.1) + s.next(n, 60. * fades(t - 0.5, 0.5)) * 0.22
                }))
            }
            // Something forms out of light: a clear note that climbs into two, and a breath.
            12 => {
                let up = smooth(0., 0.22, t);
                let bells: f32 = [(392., 1.), (587.3, 0.8), (784., 0.6), (1174.7, 0.3)].iter().zip(&mut ring).enumerate().map(|(k, ((pitch, much), tone))| tone.next(p * pitch * (0.5 + 0.5 * up), 0.) * much * fades(t - 0.03 * k as f32, 0.15)).sum();
                let middle = 0.24 * bells + 0.40 * hum.next(p * glides(60., 120., up), 0.6) * swells(t, 0.12, 0.6);
                both(middle, one(&mut |_, n, f, s| f[0].band(n.next(), p * glides(700., 5200., up), 2.) * 0.8 * swells(t, 0.10, 0.42) + s.next(n, 130. * fades(t, 0.15)) * 0.5))
            }
            // A fist of light: a blow one feels, and glass that rings behind it.
            13 => {
                let bells: f32 = [(311., 1.), (523., 0.7), (932., 0.5)].iter().zip(&mut ring).map(|((pitch, much), tone)| tone.next(p * pitch, 0.) * much).sum::<f32>() * fades(t, 0.11);
                let middle = sub.next(p * (48. + 210. * fades(t, 0.022)), 0.) * 1.2 * fades(t, 0.10) + 0.16 * bells + 0.30 * hum.next(p * 96., 2.4) * fades(t, 0.06);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].high(white, 1100.) * 0.9 * fades(t, 0.013) + f[1].low(white, p * glides(3600., 300., t / 0.25)) * 1.7 * fades(t, 0.055) + s.next(n, 380. * fades(t, 0.10)) * 0.8
                }))
            }
            // The hammer: an anvil as large as a house, and the ground that gives way.
            14 => {
                let bells: f32 = [(146.8, 1.), (233., 0.8), (391.3, 0.65), (617., 0.5), (985., 0.3), (1493., 0.2)].iter().zip(&mut ring).enumerate().map(|(k, ((pitch, much), tone))| tone.next(p * pitch, 0.) * much * fades(t, 0.42 - 0.055 * k as f32)).sum();
                let middle = sub.next(p * (30. + 130. * fades(t, 0.04)), 0.) * 1.05 * fades(t, 0.26) + 0.19 * bells;
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    let rolls = (1. + f[3].low(n.next(), 17.) * 12.).clamp(0.2, 1.8);
                    f[0].high(white, 900.) * 0.9 * fades(t, 0.018) + f[1].low(white, p * glides(4200., 160., (t / 0.8).powf(0.6))) * 2.1 * fades(t - 0.004, 0.17) * rolls + s.next(n, 200. * fades(t - 0.06, 0.25)) * 0.9
                }))
            }
            // The gun: it spins up, and then shot after shot. `sound` ends it.
            15 => {
                let every = 0.042;
                let (shot, on) = ((t % every) / every * every, smooth(0., 0.02, t) * smooth(3.58, 3.45, t));
                let beats = 0.85 + 0.15 * (TAU * 5.9 * t).sin();
                let middle = on * beats * (sub.next(p * (64. + 210. * fades(shot, 0.006)), 0.) * 0.95 * fades(shot, 0.011) + 0.30 * hum.next(p * 190., 2.2) * (0.35 + 0.65 * fades(shot, 0.010)) + 0.16 * more.next(p * 372., 0.7));
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    on * (f[0].high(white, 1500.) * 0.85 * fades(shot, 0.0045) + f[1].band(white, p * 950., 0.9) * 1.1 * fades(shot, 0.012) + s.next(n, 55.) * 0.6)
                }))
            }
            // Chains: they shoot out with a hiss, and every link strikes the next; then they pull tight.
            16 => {
                let mut links = 0.;
                for k in 0..16 {
                    let at = 0.012 + 0.030 * k as f32 + 0.004 * ((k * 7 + kind * 3) % 5) as f32 + if k > 8 { 0.16 } else { 0. };
                    links += fades(t - at, 0.016) * (0.5 + 0.1 * ((k * 5 + kind) % 6) as f32);
                }
                let bells: f32 = [(1180., 1.), (1873., 0.8), (2791., 0.6), (4102., 0.35)].iter().zip(&mut ring).map(|((pitch, much), tone)| tone.next(p * pitch * (1. + 0.05 * (t * 61.).sin()), 0.) * much).sum::<f32>() * links;
                let middle = 0.17 * bells + 0.5 * hum.next(p * glides(82., 128., smooth(0.25, 0.9, t)), 1.6) * swells(t, 0.45, 1.25) + sub.next(p * (52. + 120. * fades(t - 0.26, 0.03)), 0.) * 0.9 * fades(t - 0.26, 0.10);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].band(white, p * glides(1400., 5200., t / 0.16), 1.4) * 1.1 * swells(t, 0.07, 0.24) + f[1].high(white, 3200.) * 0.35 * links + s.next(n, 90. * fades(t, 0.3)) * 0.5
                }))
            }
            // The cage comes down: bars that lock, one deep and all of them clear.
            17 => {
                let bells: f32 = [(174.6, 1.), (261.6, 0.9), (349.2, 0.8), (523.3, 0.55), (698.5, 0.4), (1046.5, 0.25)].iter().zip(&mut ring).enumerate().map(|(k, ((pitch, much), tone))| tone.next(p * pitch * (1. + 0.002 * (TAU * 5. * t).sin()), 0.) * much * fades(t - 0.16 - 0.018 * k as f32, 0.36)).sum();
                let middle = 0.20 * bells + sub.next(p * (41. + 140. * fades(t - 0.16, 0.03)), 0.) * 1.0 * fades(t - 0.16, 0.16) + 0.30 * hum.next(p * 87.3, 0.9) * swells(t, 0.3, 1.7);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].band(white, p * glides(4800., 500., t / 0.17), 1.5) * 1.0 * swells(t, 0.13, 0.20) + f[1].high(white, 1300.) * 0.85 * fades(t - 0.16, 0.016) + s.next(n, 170. * fades(t - 0.17, 0.2)) * 0.6
                }))
            }
            // The battery: a deep breath of light, and a chord as in a great hall that opens when the ring is full.
            18 => {
                let opens = smooth(0.55, 0.85, t);
                let chord: f32 = [(146.8, 1.), (220., 0.9), (293.7, 0.85), (370., 0.7), (440., 0.5), (587.3, 0.4)].iter().zip(&mut ring).enumerate().map(|(k, ((pitch, much), tone))| {
                    let shakes = 0.9 * (0.3 + 0.7 * opens) * (TAU * (4.6 + 0.3 * k as f32) * t).sin();
                    tone.next(p * pitch, shakes) * much
                }).sum::<f32>() * (0.20 * smooth(0., 0.5, t) + 0.80 * opens) * smooth(3.15, 1.1, t);
                let middle = 0.17 * chord + 0.40 * hum.next(p * glides(36.7, 73.4, smooth(0., 0.7, t)), 0.7) * swells(t, 0.72, 2.8) + sub.next(p * (36.7 + 50. * fades(t - 0.70, 0.06)), 0.) * 0.7 * fades(t - 0.70, 0.28);
                both(middle, one(&mut |_, n, f, s| {
                    f[0].band(n.next(), p * glides(220., 3400., smooth(0., 0.7, t)), 1.5) * 0.7 * swells(t, 0.68, 1.5) + s.next(n, 70. * swells(t, 0.7, 2.2)) * 0.35
                }))
            }
            // Three jets come down: a roar whose pitch falls as they go by.
            19 => {
                let by = (-((t - 1.05) / 0.42).powi(2)).exp();
                let falls = glides(1.35, 0.72, smooth(0.7, 1.5, t));
                let middle = 0.42 * hum.next(p * 118. * falls, 2.6) * (0.15 + by) * smooth(0., 0.2, t) * smooth(2.58, 1.5, t) + 0.18 * more.next(p * 890. * falls, 0.9) * by;
                both(middle, one(&mut |side, n, f, _| {
                    let white = n.next();
                    let over = if side == kind % 2 { 1.25 - 0.9 * smooth(0.7, 1.5, t) } else { 0.35 + 0.9 * smooth(0.7, 1.5, t) };
                    let tears = (1. + f[3].low(n.next(), 23.) * 9.).clamp(0.3, 1.8);
                    (f[0].low(white, p * (420. + 2600. * by) * falls) * 1.9 * tears + f[1].band(white, p * 3300. * falls, 1.4) * 0.5) * (0.10 + by) * over * smooth(0., 0.15, t) * smooth(2.58, 1.6, t)
                }))
            }
            // The train: its whistle, two notes at once, wheels that hammer, steam; it comes and is gone.
            20 => {
                let near = swells(t, 1.15, 3.4);
                let blows = smooth(0.02, 0.10, t) * smooth(0.95, 0.75, t) + 0.8 * smooth(1.0, 1.06, t) * smooth(1.75, 1.5, t);
                let whistle: f32 = [(466.2, 1.), (587.3, 0.9), (698.5, 0.7), (932.3, 0.35)].iter().zip(&mut ring).map(|((pitch, much), tone)| tone.next(p * pitch * (1. + 0.006 * (TAU * 6.1 * t).sin()) * glides(1., 0.90, smooth(1.2, 1.8, t)), 0.25) * much).sum::<f32>() * blows;
                let beat = (t * 9.5).fract() / 9.5;
                let middle = 0.17 * whistle + (sub.next(p * (44. + 90. * fades(beat, 0.012)), 0.) * 0.95 * fades(beat, 0.030) + 0.28 * hum.next(p * 62., 2.) ) * near;
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].band(white, p * 1100., 0.7) * (0.35 + 1.5 * fades(beat, 0.030)) * near * 0.9 + f[1].low(white, 210.) * 1.5 * near + f[2].high(white, 2600.) * 0.10 * blows + s.next(n, 70.) * 0.6 * near
                }))
            }
            // It breaks to pieces: glass, that falls.
            21 => {
                let mut falls = 0.;
                for k in 0..9 {
                    falls += fades(t - 0.02 - 0.045 * k as f32 - 0.012 * ((k * 3 + kind) % 4) as f32, 0.030) * (0.9 - 0.07 * k as f32);
                }
                let bells: f32 = [(1568., 1.), (2349., 0.8), (3136., 0.6), (4186., 0.4)].iter().zip(&mut ring).map(|((pitch, much), tone)| tone.next(p * pitch * (1. + 0.12 * (t * 47.).sin()), 0.) * much).sum::<f32>() * falls;
                both(0.15 * bells + sub.next(p * 120., 0.) * 0.35 * fades(t, 0.03), one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].high(white, 2600.) * 0.9 * fades(t, 0.020) + f[1].band(white, p * 5600., 2.) * 0.55 * falls + s.next(n, 420. * fades(t, 0.14)) * 0.8
                }))
            }
            // A car is hit: the blow, its metal gives way in some steps and rings, and the windows rain down.
            22 => {
                let folds: f32 = (0..6).map(|k| fades(t - [0., 0.045, 0.085, 0.15, 0.24, 0.37][k] * p, 0.035) * [1., 0.75, 0.9, 0.55, 0.45, 0.3][k]).sum();
                let rings: f32 = [(211., 1.), (347., 0.8), (523., 0.7), (811., 0.5), (1289., 0.35), (1933., 0.25)].iter().zip(&mut ring).map(|((pitch, much), tone)| tone.next(p * pitch * (1. + 0.02 * folds), 0.) * much).sum::<f32>();
                let glass = smooth(0.03, 0.08, t) * fades(t - 0.08, 0.22);
                both(sub.next(p * glides(95., 38., smooth(0., 0.25, t)), 0.) * 1.3 * fades(t, 0.10) + 0.16 * rings * (folds + 0.5 * fades(t, 0.20)), one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].low(white, 420.) * 1.6 * fades(t, 0.05) + f[1].band(white, p * 950., 1.1) * 1.3 * folds + f[2].band(white, p * 2700., 1.6) * 0.6 * folds + f[3].high(white, 5200.) * 0.35 * glass + s.next(n, 380. * glass) * 0.9
                }))
            }
            // A web: the wrist snaps, the line hisses out, higher and thinner, and slaps on.
            23 => {
                let out_ = (t / 0.13).min(1.);
                let middle = sub.next(p * (190. + 520. * fades(t, 0.010)), 0.) * 0.55 * fades(t, 0.016) + 0.22 * ring[0].next(p * glides(900., 3300., out_), 1.2) * swells(t, 0.05, 0.14);
                both(middle, one(&mut |_, n, f, s| {
                    let white = n.next();
                    f[0].high(white, 2200.) * 0.85 * fades(t, 0.008) + f[1].band(white, p * glides(1500., 7800., out_), 2.4) * 1.9 * swells(t, 0.055, 0.17) + f[2].band(white, p * 2300., 1.5) * 0.75 * fades(t - 0.135, 0.014) + s.next(n, 260. * fades(t - 0.02, 0.05)) * 0.3
                }))
            }
            // The air: it grows until the lowest point, and is gone at the top.
            24 => {
                let by = (-((t - 0.78) / 0.36).powi(2)).exp() * smooth(0., 0.25, t) * smooth(1.68, 1.3, t);
                both(0., one(&mut |side, n, f, _| {
                    let white = n.next();
                    let gusts = (1. + f[3].low(n.next(), 7.) * 14.).clamp(0.45, 1.6);
                    let over = 1. + 0.25 * if side == kind % 2 { smooth(0.4, 1.2, t) } else { smooth(1.2, 0.4, t) };
                    (f[0].low(white, p * (180. + 900. * by)) * 1.7 + f[1].band(white, p * glides(380., 1500., by), 1.1) * 0.9 + f[2].band(white, p * 3600., 1.2) * 0.14 * by) * by * gusts * over
                }))
            }
            // It goes out: the hum falls, and air closes.
            _ => {
                let down = smooth(0., 0.42, t);
                let middle = 0.62 * hum.next(p * glides(150., 38., down), 1.4 * (1. - down)) * smooth(0.50, 0.05, t) * smooth(0., 0.01, t);
                both(middle, one(&mut |_, n, f, s| {
                    f[0].band(n.next(), p * glides(3400., 300., down), 1.6) * 0.95 * smooth(0.50, 0., t).powf(1.4) + s.next(n, 170. * (1. - down)) * 0.7
                }))
            }
        }
    });
    // Nothing below what one can hear, softly bent where it is too much, and all of them as loud as said.
    let mut out = room(dry, wet, long, dark);
    let (mut slow, size) = ([0f32; 2], out.len() as f32);
    for dot in &mut out {
        for side in 0..2 {
            slow[side] += (dot[side] - slow[side]) * 0.0022;
            dot[side] = ((dot[side] - slow[side]) * 1.25).tanh();
        }
    }
    let most = out.iter().flatten().fold(1e-4f32, |most, value| most.max(value.abs()));
    for (n, dot) in out.iter_mut().enumerate() {
        let ends = ((size - n as f32) / (0.06 * RATE)).min(1.);
        *dot = dot.map(|value| value / most * 0.95 * loud * ends);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_them_are_heard_and_none_clicks() {
        let began = std::time::Instant::now();
        let all = all();
        println!("energy sounds: {:.2} s", began.elapsed().as_secs_f32());
        assert!(all.len() == MANY * KINDS);
        for (n, sound) in all.iter().enumerate() {
            let most = sound.iter().flatten().fold(0f32, |most, value| most.max(value.abs()));
            let strength = (sound.iter().flatten().map(|value| value * value).sum::<f32>() / sound.len() as f32 / 2.).sqrt();
            let middle = sound.iter().flatten().sum::<f32>() / sound.len() as f32 / 2.;
            assert!(sound.iter().flatten().all(|value| value.is_finite()) && (0.6..=0.96).contains(&most) && strength > 0.03 && middle.abs() < 0.01, "{n}: {most} {strength} {middle}");
            // It begins and ends in silence.
            assert!(sound[0].iter().chain(&sound[sound.len() - 1]).all(|value| value.abs() < 0.08), "{n} clicks");
            assert!(n % KINDS == 0 || sound[2000..2100] != all[n - 1][2000..2100], "{n} is the same again");
        }
        if let Some(folder) = std::env::var_os("DCUO_ENERGY_FRAMES").map(std::path::PathBuf::from) {
            for (n, sound) in all.iter().enumerate() {
                let raw: Vec<u8> = sound.iter().flatten().flat_map(|value| ((value * 32767.) as i16).to_le_bytes()).collect();
                std::fs::write(folder.join(format!("sound {:02} {}.pcm", n / KINDS, n % KINDS)), raw).unwrap();
            }
        }
    }
}
