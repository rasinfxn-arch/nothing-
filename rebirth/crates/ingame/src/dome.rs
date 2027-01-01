//! Two skies of DCUO: a cloudy night with a full moon, for Metropolis, and that of Dakota, for the days of Gotham. They are DCUO's own pictures, so
//! none of them is in here: every player's layer takes them out of that player's own game, where they lie packed in the texture cache. Where one
//! isn't found the painted sky stays (`tools/skies.py`).
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// How they are known: nothing else in there is as long, packed and unpacked. 2048 dots each way, as DXT1. The night comes first.
const PACKED: [u32; 2] = [1_192_935, 1_518_756];
const WHOLE: u32 = 2_097_152;
const MARK: u32 = 0x9E2A_83C1;
/// Everything in a cache begins on a page of its own.
const PAGE: usize = 4096;
pub const SIDE: u32 = 2048;

static DOMES: OnceLock<[Option<Vec<u8>>; 2]> = OnceLock::new();

/// One of them (0 the night, 1 Dakota), once they were read: asking the first time begins with that, aside from the game. None: not yet; or
/// that it isn't there.
pub fn picture(which: usize) -> Option<Option<&'static [u8]>> {
    static BEGINS: std::sync::Once = std::sync::Once::new();
    BEGINS.call_once(|| {
        std::thread::spawn(|| {
            let found = folder().map_or([None, None], |folder| read(&folder));
            crate::graphics::note(&format!("DCUO's own skies: night {}, Dakota {}", found[0].is_some(), found[1].is_some()));
            let _ = DOMES.set(found);
        });
    });
    Some(DOMES.get()?[which].as_deref())
}

fn folder() -> Option<PathBuf> {
    // The game is in UNREAL3/BINARIES/WIN64.
    Some(std::env::current_exe().ok()?.ancestors().nth(3)?.join("DCGAME").join("COOKEDPC").join("TEXTUREFILECACHE"))
}

fn read(folder: &Path) -> [Option<Vec<u8>>; 2] {
    let mut out = [None, None];
    for file in ["SKYBOX.TFC", "SKYBOX1.TFC", "SKYBOX2.TFC"].iter().filter_map(|name| std::fs::read(folder.join(name)).ok()) {
        for (one, packed) in out.iter_mut().zip(PACKED).filter(|(one, _)| one.is_none()) {
            *one = find(&file, packed);
        }
    }
    out
}

fn number(file: &[u8], at: usize) -> u32 {
    file.get(at..at + 4).map_or(0, |four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]))
}

fn find(file: &[u8], packed: u32) -> Option<Vec<u8>> {
    let at = (0..file.len()).step_by(PAGE).find(|at| number(file, *at) == MARK && number(file, at + 8) == packed && number(file, at + 12) == WHOLE)?;
    let many = WHOLE.div_ceil(number(file, at + 4).max(1)) as usize;
    let mut from = at + 16 + 8 * many;
    let mut out = Vec::with_capacity(WHOLE as usize);
    for n in 0..many {
        let (small, big) = (number(file, at + 16 + 8 * n) as usize, number(file, at + 20 + 8 * n) as usize);
        unpack(file.get(from..from + small)?, big.min(WHOLE as usize), &mut out)?;
        from += small;
    }
    (out.len() == WHOLE as usize).then_some(out)
}

/// A block of LZO1X behind what is there already (`tools/lzo.cpp` is the same). None: it is damaged.
fn unpack(block: &[u8], size: usize, out: &mut Vec<u8>) -> Option<()> {
    let (begin, mut at) = (out.len(), 0usize);
    let more = |at: &mut usize, base: usize| {
        let mut length = base;
        while *block.get(*at)? == 0 {
            length += 255;
            *at += 1;
        }
        length += usize::from(block[*at]);
        *at += 1;
        Some(length)
    };
    // How many bytes were copied as they are just before this (4: many).
    let mut state = 0;
    let first = usize::from(*block.first()?);
    if first > 17 {
        let many = first - 17;
        out.extend_from_slice(block.get(1..1 + many)?);
        at = 1 + many;
        state = many.min(4);
    }
    loop {
        let t = usize::from(*block.get(at)?);
        at += 1;
        let (length, back);
        if t < 16 {
            if state == 0 {
                let many = 3 + if t == 0 { more(&mut at, 15)? } else { t };
                out.extend_from_slice(block.get(at..at + many)?);
                at += many;
                state = 4;
                continue;
            }
            let next = usize::from(*block.get(at)?) << 2;
            at += 1;
            (length, back) = if state == 4 { (3, 1 + 0x800 + (t >> 2) + next) } else { (2, 1 + (t >> 2) + next) };
        } else if t >= 64 {
            back = 1 + ((t >> 2) & 7) + (usize::from(*block.get(at)?) << 3);
            at += 1;
            length = (t >> 5) + 1;
        } else {
            let (mask, far) = if t >= 32 { (31, 1) } else { (7, (t & 8) << 11) };
            length = 2 + if t & mask == 0 { more(&mut at, mask)? } else { t & mask };
            let two = block.get(at..at + 2)?;
            let near = usize::from(two[0]) >> 2 | usize::from(two[1]) << 6;
            at += 2;
            if t < 32 && far + near == 0 {
                return (out.len() - begin == size).then_some(());
            }
            back = far + near + if t < 32 { 0x4000 } else { 0 };
        }
        if out.len() - begin < back || out.len() - begin + length > size {
            return None;
        }
        for _ in 0..length {
            out.push(out[out.len() - back]);
        }
        state = usize::from(block[at - 2] & 3);
        out.extend_from_slice(block.get(at..at + state)?);
        at += state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packed_block_comes_out_whole() {
        // Four bytes as they are, sixteen times more of them from before, the end.
        let block = [17 + 4, b'a', b'b', b'c', b'd', 32 + 14, 3 << 2, 0, 17, 0, 0];
        let mut out = Vec::new();
        assert!(unpack(&block, 20, &mut out).is_some());
        assert_eq!(out, b"abcdabcdabcdabcdabcd");
        assert!(unpack(&block[..6], 20, &mut Vec::new()).is_none() && unpack(&block, 19, &mut Vec::new()).is_none());
        assert!(find(&[0; 9000], PACKED[0]).is_none());
    }

    /// With DCUO_SKIES set to a texture cache folder: both are in there.
    #[test]
    fn they_are_in_the_players_own_game() {
        let Some(folder) = std::env::var_os("DCUO_SKIES") else { return };
        assert!(read(Path::new(&folder)).iter().all(|one| one.as_ref().is_some_and(|picture| picture.len() == WHOLE as usize)));
    }
}
