//! Gives a shader of the game one more step at its end: the colour that comes out of it is swapped for another one, as bright as it
//! was. This works on the finished shader (Direct3D 9, model 3), so it fits every effect there is without knowing any of them.
//!
//! Every place that writes the colour writes into a free register instead. Behind the last instruction the brightest and the darkest
//! of red, green and blue are taken: what lies between them is colour and gets ours, the rest is white and stays so as far as wanted.

const MODEL: u32 = 0xffff_0300;
const END: u32 = 0x0000_ffff;
const COMMENT: u32 = 0xfffe;
const DCL: u32 = 31;
const DEFS: [u32; 3] = [81, 47, 48];
const TEMP: u32 = 0;
const CONST: u32 = 2;
const COLOUR: u32 = 8;
/// So many registers a shader of this model has.
const TEMPS: u32 = 32;
const CONSTS: u32 = 224;

fn kind(token: u32) -> u32 {
    token >> 28 & 7 | (token >> 11 & 3) << 3
}

fn register(kind: u32, number: u32) -> u32 {
    1 << 31 | (kind & 7) << 28 | (kind >> 3 & 3) << 11 | number
}

const XYZW: u32 = 0b1110_0100;

fn from(kind: u32, number: u32, swizzle: u32) -> u32 {
    register(kind, number) | swizzle << 16
}

fn to(number: u32, mask: u32) -> u32 {
    register(TEMP, number) | mask << 16
}

/// The same shader with that step, and the first of the two registers it wants its numbers in: the colour, then (how much white is
/// coloured too, one minus that). None: it is of another kind, or has no room.
pub fn dyed(code: &[u32]) -> Option<(Vec<u32>, u32)> {
    if code.first() != Some(&MODEL) {
        return None;
    }
    let (mut temps, mut consts) = ([false; TEMPS as usize], [false; CONSTS as usize]);
    let (mut places, mut at) = (Vec::new(), 1);
    loop {
        let word = *code.get(at)?;
        if word == END {
            break;
        }
        let (what, long) = (word & 0xffff, if word & 0xffff == COMMENT { word >> 16 & 0x7fff } else { word >> 24 & 0xf } as usize);
        let told = code.get(at + 1..at + 1 + long)?;
        let skip = match what {
            COMMENT => long,
            DCL => 1,
            _ => 0,
        };
        for (n, token) in told.iter().enumerate().skip(skip) {
            if DEFS.contains(&what) && n > 0 || token >> 31 == 0 {
                continue;
            }
            let number = token & 0x7ff;
            match kind(*token) {
                TEMP => *temps.get_mut(number as usize)? = true,
                CONST => *consts.get_mut(number as usize)? = true,
                // The first picture it draws into; what goes into others is no colour.
                COLOUR if number == 0 => places.push(at + 1 + n),
                COLOUR => return None,
                _ => {}
            }
        }
        at += 1 + long;
    }
    if places.is_empty() {
        return None;
    }
    let mut free = (0..TEMPS).rev().filter(|n| !temps[*n as usize]);
    let (colour, work) = (free.next()?, free.next()?);
    let first = (0..CONSTS - 1).rev().find(|n| !consts[*n as usize] && !consts[*n as usize + 1])?;
    let mut out = code[..at].to_vec();
    for place in places {
        // Only the register is another one: which parts are written, and how, stays.
        out[place] = out[place] & !(7 << 28 | 3 << 11 | 0x7ff) | register(TEMP, colour);
    }
    const X: u32 = 0;
    const Y: u32 = 0x55;
    const Z: u32 = 0xaa;
    let (seen, own, tint, white) = (|part| from(TEMP, colour, part), |part| from(TEMP, work, part), from(CONST, first, XYZW), |part| from(CONST, first + 1, part));
    let mut say = |what: u32, told: &[u32]| {
        out.push(what | (told.len() as u32) << 24);
        out.extend(told);
    };
    let (mov, add, mad, mul, min, max) = (1, 2, 4, 5, 10, 11);
    say(max, &[to(work, 1), seen(X), seen(Y)]);
    say(max, &[to(work, 1), own(X), seen(Z)]);
    say(min, &[to(work, 2), seen(X), seen(Y)]);
    say(min, &[to(work, 2), own(Y), seen(Z)]);
    // How much colour there is, and with it as much of the white as is wanted.
    say(add, &[to(work, 4), own(X), own(Y) | 1 << 24]);
    say(mad, &[to(work, 4), own(Y), white(X), own(Z)]);
    say(mul, &[to(work, 2), own(Y), white(Y)]);
    say(mad, &[to(colour, 7), tint, own(Z), own(Y)]);
    say(mov, &[register(COLOUR, 0) | 15 << 16, from(TEMP, colour, XYZW)]);
    out.push(END);
    Some((out, first))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shader that writes a constant: def c0; mov oC0, c0.
    fn plain() -> Vec<u32> {
        let mut code = vec![MODEL, DEFS[0] | 5 << 24, register(CONST, 0) | 15 << 16];
        code.extend([0.1f32, 0.9, 0.2, 0.5].map(f32::to_bits));
        code.extend([1 | 2 << 24, register(COLOUR, 0) | 15 << 16, from(CONST, 0, XYZW), END]);
        code
    }

    /// Runs the few instructions this file writes.
    fn run(code: &[u32], numbers: &[(u32, [f32; 4])]) -> [f32; 4] {
        let mut temps = [[f32::NAN; 4]; 32];
        let mut consts = std::collections::HashMap::<u32, [f32; 4]>::from_iter(numbers.iter().copied());
        let (mut out, mut at) = ([f32::NAN; 4], 1);
        while code[at] != END {
            let (what, long) = (code[at] & 0xffff, (code[at] >> 24 & 15) as usize);
            let told = &code[at + 1..at + 1 + long];
            at += 1 + long;
            if what == DEFS[0] {
                consts.insert(told[0] & 0x7ff, std::array::from_fn(|n| f32::from_bits(told[1 + n])));
                continue;
            }
            let read: Vec<[f32; 4]> = told[1..].iter().map(|token| {
                let whole = if kind(*token) == TEMP { temps[(token & 0x7ff) as usize] } else { consts[&(token & 0x7ff)] };
                std::array::from_fn(|n| whole[(token >> (16 + 2 * n) & 3) as usize] * if token >> 24 & 15 == 1 { -1. } else { 1. })
            }).collect();
            let done: [f32; 4] = std::array::from_fn(|n| match what {
                1 => read[0][n], 2 => read[0][n] + read[1][n], 4 => read[0][n] * read[1][n] + read[2][n], 5 => read[0][n] * read[1][n],
                10 => read[0][n].min(read[1][n]), 11 => read[0][n].max(read[1][n]), _ => panic!("{what}"),
            });
            let to = if kind(told[0]) == COLOUR { &mut out } else { &mut temps[(told[0] & 0x7ff) as usize] };
            (0..4).filter(|n| told[0] >> (16 + n) & 1 == 1).for_each(|n| to[n] = done[n]);
        }
        out
    }

    #[test]
    fn green_turns_yellow_and_white_stays() {
        let (code, first) = dyed(&plain()).unwrap();
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        let yellow = [(first, [1., 0.8, 0., 0.]), (first + 1, [0., 1., 0., 0.])];
        assert!(near(run(&code, &yellow), [0.9, 0.74, 0.1, 0.5]));
        let mut white = plain();
        white[3..6].copy_from_slice(&[0.7f32.to_bits(); 3]);
        let (code, first) = dyed(&white).unwrap();
        assert!(near(run(&code, &[(first, [1., 0., 0., 0.]), (first + 1, [0., 1., 0., 0.])]), [0.7, 0.7, 0.7, 0.5]));
        assert!(near(run(&code, &[(first, [1., 0., 0., 0.]), (first + 1, [1., 0., 0., 0.])]), [0.7, 0., 0., 0.5]));
    }

    #[test]
    fn real_shaders_can_be_dyed() {
        let mut some = 0;
        for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders")).unwrap().flatten().filter(|file| file.file_name().to_string_lossy().starts_with("ps_")) {
            let code: Vec<u32> = std::fs::read(file.path()).unwrap().chunks_exact(4).map(|four| u32::from_le_bytes(four.try_into().unwrap())).collect();
            if let Some((new, first)) = dyed(&code) {
                some += 1;
                assert!(first < 223 && new.len() > code.len() && *new.last().unwrap() == END);
                assert_eq!(new.iter().filter(|word| **word == register(COLOUR, 0) | 15 << 16).count(), 1, "{:?}", file.path());
            }
        }
        assert!(some > 10, "{some}");
    }

    #[test]
    fn what_it_does_not_know_is_left_alone() {
        assert!(dyed(&[0xffff_0200, END]).is_none() && dyed(&[MODEL, END]).is_none() && dyed(&[MODEL, 1 | 2 << 24]).is_none() && dyed(&[]).is_none());
    }
}
